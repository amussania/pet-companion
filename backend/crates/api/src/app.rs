//! The router: routes, a small body limit and security headers on every response.

use crate::error::ApiError;
use crate::routes::{
    account, age_gate, artist, consent, family, health, local_media, sessions, studio,
};
use crate::state::AppState;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderName, HeaderValue, header};
use axum::routing::{delete, get, post, put};
use pet_studio::local_media::LocalMedia;
use std::sync::Arc;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

/// Largest request body accepted, except the two image upload routes (their own limits).
pub const MAX_BODY_BYTES: usize = 16 * 1024;

fn security_headers(router: Router) -> Router {
    let headers: [(HeaderName, &'static str); 5] = [
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; frame-ancestors 'none'",
        ),
    ];
    headers.into_iter().fold(router, |r, (name, value)| {
        r.layer(SetResponseHeaderLayer::overriding(
            name,
            HeaderValue::from_static(value),
        ))
    })
}

/// Builds the service router.
pub fn router(state: AppState) -> Router {
    router_with_local_media(state, None)
}

/// Builds the service router, with the signed-link stand-in route when `media` is given (local
/// mode only, [`crate::local`]).
pub fn router_with_local_media(state: AppState, media: Option<Arc<LocalMedia>>) -> Router {
    // Image uploads are the only large bodies: the photo limit from config (plus a little room so
    // the studio, not the framework, answers "too large"), and the artist fix limit.
    let photo_limit = DefaultBodyLimit::max(state.studio.config().max_photo_bytes + 1);
    let fix_limit = DefaultBodyLimit::max(pet_studio::worker::MAX_ART_BYTES + 1);
    let routes = Router::new()
        .route("/healthz", get(health::healthz))
        .route("/v1/age-gate", post(age_gate::check))
        .route("/v1/parental-consent/requests", post(consent::open))
        .route(
            "/v1/parental-consent/{request_id}/consent",
            post(consent::give),
        )
        .route("/v1/accounts", post(account::sign_up))
        .route("/v1/account/export", get(account::export))
        .route("/v1/account", delete(account::delete))
        .route(
            "/v1/sessions",
            post(sessions::login).delete(sessions::logout_everywhere),
        )
        .route("/v1/sessions/current", delete(sessions::logout))
        .route(
            "/v1/studio/pets/{pet_id}/photos",
            post(studio::upload_photo).layer(photo_limit),
        )
        .route(
            "/v1/studio/photos/{photo_id}",
            get(studio::photo).delete(studio::delete_photo),
        )
        .route(
            "/v1/studio/pets/{pet_id}/paintings",
            post(studio::start_painting),
        )
        .route(
            "/v1/studio/jobs/{job_id}",
            get(studio::job).delete(studio::delete_job),
        )
        .route("/v1/studio/jobs/{job_id}/answer", post(studio::answer))
        .route("/v1/studio/jobs/{job_id}/retry", post(studio::retry))
        .route(
            "/v1/studio/jobs/{job_id}/likeness-check",
            post(studio::request_likeness),
        )
        .route(
            "/v1/family/circles",
            get(family::circles).post(family::open_circle),
        )
        .route(
            "/v1/family/circles/{circle_id}",
            delete(family::close_circle),
        )
        .route(
            "/v1/family/circles/{circle_id}/invites",
            post(family::invite),
        )
        .route(
            "/v1/family/circles/{circle_id}/care",
            post(family::give_care),
        )
        .route("/v1/family/circles/{circle_id}/feed", get(family::feed))
        .route("/v1/family/invites/look", post(family::look))
        .route("/v1/family/invites/accept", post(family::accept))
        .route(
            "/v1/family/invites/{invite_id}/approve",
            post(family::approve),
        )
        .route(
            "/v1/family/invites/{invite_id}",
            delete(family::cancel_invite),
        )
        .route(
            "/v1/family/members/{member_id}",
            delete(family::remove_member),
        )
        // The internal review page (F-04): off the public /v1 path, artist role required.
        .route("/internal/studio/queue", get(artist::queue))
        .route("/internal/studio/queue/claim", post(artist::claim))
        .route("/internal/studio/jobs/{job_id}", get(artist::job))
        .route(
            "/internal/studio/jobs/{job_id}/fix",
            put(artist::upload_fix).layer(fix_limit),
        )
        .route(
            "/internal/studio/jobs/{job_id}/release",
            post(artist::release),
        )
        .route(
            "/internal/studio/jobs/{job_id}/return",
            post(artist::return_check),
        )
        .fallback(|| async { ApiError::NotFound })
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        // Logs method, path, status and latency at INFO for every request (a record of sign-in
        // attempts), never headers or bodies, so no tokens, photos or personal data. Paths carry at
        // most random ids (consent request, pet, photo, job, circle, invite, member), which are not
        // personal data; signed media links and invite codes are only ever in bodies, never logged.
        // QC-NOTE: so the log shows that some care was sent to a circle id and when, as for every
        // request, but never who sent it, what it was or the line it became (tests/x11_care_feed.rs).
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(
                    DefaultMakeSpan::new()
                        .level(Level::INFO)
                        .include_headers(false),
                )
                .on_response(
                    DefaultOnResponse::new()
                        .level(Level::INFO)
                        .include_headers(false),
                ),
        )
        .with_state(state);
    // Merged after the request log above, so it is not logged: its path holds the link's token.
    let routes = match media {
        Some(media) => routes.merge(local_media::routes(media)),
        None => routes,
    };
    security_headers(routes)
}
