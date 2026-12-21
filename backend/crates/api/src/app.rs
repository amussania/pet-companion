//! The router: routes, a small body limit and security headers on every response.

use crate::error::ApiError;
use crate::routes::{account, age_gate, consent, health, sessions};
use crate::state::AppState;
use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::{HeaderName, HeaderValue, header};
use axum::routing::{delete, get, post};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

/// Largest request body accepted. Every M2 request is a few small JSON fields.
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
        .fallback(|| async { ApiError::NotFound })
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        // Logs method, path, status and latency at INFO for every request (a record of sign-in
        // attempts), never headers or bodies, so no tokens or personal data. Paths carry at most a
        // consent request id, which is not personal data.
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
    security_headers(routes)
}
