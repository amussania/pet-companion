//! The internal review page's routes for likeness artists (F-04), under `/internal/studio`, off
//! the public `/v1` API.
//!
//! Every route needs a signed-in account that holds the artist role (403 otherwise; 401 without
//! a session). Every view and change is written to the audit log by the studio in the same
//! transaction. An artist sees only the job they hold the claim on.
//!
// QC-NOTE: these routes answer JSON for the artists' page; the browser page itself (and how
// artists sign in to it, cookie session with CSRF protection or a separate internal host) is
// open for AV (docs/OPEN_QUESTIONS.md 2026-12-22). The public load balancer answers 404 for
// /internal/* (infra/alb.tf, aws_lb_listener_rule.no_internal_routes), so these routes are not
// reachable from the internet until AV picks how artists reach them.

use super::rfc3339;
use super::studio::{content_type, raw_body};
use crate::auth::Authed;
use crate::error::ApiError;
use crate::extract::ValidPath;
use crate::state::AppState;
use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::{HeaderMap, StatusCode};
use pet_studio::tweaks::Tweaks;
use pet_studio::{ArtistJobView, QueueEntry};
use serde::Serialize;
use uuid::Uuid;

#[derive(Serialize)]
pub(crate) struct EntryOut {
    entry_id: Uuid,
    job_id: Uuid,
    status: String,
    queued_at: String,
    claimed_at: Option<String>,
}

impl From<QueueEntry> for EntryOut {
    fn from(e: QueueEntry) -> Self {
        Self {
            entry_id: e.entry_id,
            job_id: e.job_id,
            status: e.status,
            queued_at: rfc3339(e.queued_at),
            claimed_at: e.claimed_at.map(rfc3339),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct QueueOut {
    entries: Vec<EntryOut>,
}

/// The queue: waiting entries, oldest first, and this artist's claims.
pub(crate) async fn queue(
    State(state): State<AppState>,
    Authed(session): Authed,
) -> Result<Json<QueueOut>, ApiError> {
    let entries = state.studio.artist_queue(session.account_id).await?;
    Ok(Json(QueueOut {
        entries: entries.into_iter().map(EntryOut::from).collect(),
    }))
}

/// Claims the oldest waiting entry.
pub(crate) async fn claim(
    State(state): State<AppState>,
    Authed(session): Authed,
) -> Result<Json<EntryOut>, ApiError> {
    Ok(Json(
        state.studio.claim_next(session.account_id).await?.into(),
    ))
}

#[derive(Serialize)]
pub(crate) struct ArtistJobOut {
    job_id: Uuid,
    species: String,
    size_hint: Option<String>,
    template: Option<String>,
    tweaks: Tweaks,
    adjustments: Tweaks,
    photo_url: Option<String>,
    art_url: Option<String>,
    fixed_art_url: Option<String>,
    url_expires_in_seconds: i64,
}

fn artist_job_out(v: ArtistJobView, ttl: i64) -> ArtistJobOut {
    ArtistJobOut {
        job_id: v.job_id,
        species: v.species,
        size_hint: v.size_hint,
        template: v.template,
        tweaks: v.tweaks,
        adjustments: v.adjustments,
        photo_url: v.photo_url,
        art_url: v.art_url,
        fixed_art_url: v.fixed_art_url,
        url_expires_in_seconds: ttl,
    }
}

/// The claimed job's photo, paintings and the owner's fixed choices.
pub(crate) async fn job(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
) -> Result<Json<ArtistJobOut>, ApiError> {
    let v = state.studio.artist_view(session.account_id, job_id).await?;
    Ok(Json(artist_job_out(
        v,
        state.studio.config().signed_url_ttl.whole_seconds(),
    )))
}

/// Uploads the fixed painting (raw image body).
pub(crate) async fn upload_fix(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<StatusCode, ApiError> {
    let bytes = raw_body(body)?;
    state
        .studio
        .upload_fix(session.account_id, job_id, content_type(&headers), bytes)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Gives the claim back to the queue.
pub(crate) async fn release(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.studio.release(session.account_id, job_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Returns the check, with the fix, to the owner.
pub(crate) async fn return_check(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .studio
        .return_check(session.account_id, job_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
