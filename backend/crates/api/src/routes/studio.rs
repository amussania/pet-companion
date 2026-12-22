//! Pet studio routes for owners (F-03, and the F-04 opt-in). All need a signed-in account and
//! only ever touch that account's photos and paintings (anything else is "not found").
//!
//! - `POST /v1/studio/pets/{pet_id}/photos?mode=home|forever`: raw image body (JPEG, PNG or
//!   WebP, checked from the bytes). The reply says plainly who will see the photo.
//! - `GET` and `DELETE /v1/studio/photos/{photo_id}`: a short-lived signed link, or deletion.
//! - `POST /v1/studio/pets/{pet_id}/paintings`: the first painting; runs in the background (202).
//! - `GET` and `DELETE /v1/studio/jobs/{job_id}`: status, signed links, the tweak question; or
//!   delete the painting.
//! - `POST /v1/studio/jobs/{job_id}/answer`: "does this look like them?".
//! - `POST /v1/studio/jobs/{job_id}/retry`: try a failed painting again.
//! - `POST /v1/studio/jobs/{job_id}/likeness-check`: opt in to the artist likeness check.
//!
//! Text in replies comes from `docs/copy/` with a `{pet_name}` placeholder the device fills in
//! (the backend does not store the pet's name). No reply names a price or a turnaround time.

use super::rfc3339;
use crate::auth::Authed;
use crate::copy;
use crate::error::ApiError;
use crate::extract::{ValidJson, ValidPath, ValidQuery};
use crate::state::AppState;
use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::{HeaderMap, StatusCode, header};
use pet_studio::PetMode;
use pet_studio::templates::{SizeHint, Species};
use pet_studio::tweaks::Tweaks;
use pet_studio::{Answer, JobView, NewPainting, StudioError};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Copy key with the mode's suffix.
fn moded(base: &str, mode: PetMode) -> &'static str {
    let key = format!("{base}.{}", mode.as_str());
    copy::text(&key)
}

/// A raw upload body; an oversized body is "too large" in our own words.
pub(crate) fn raw_body(body: Result<Bytes, BytesRejection>) -> Result<Vec<u8>, ApiError> {
    match body {
        Ok(b) => Ok(b.to_vec()),
        Err(r) if r.status() == StatusCode::PAYLOAD_TOO_LARGE => {
            Err(StudioError::PhotoTooLarge.into())
        }
        Err(_) => Err(ApiError::InvalidRequest(None)),
    }
}

/// The declared `Content-Type`, if readable.
pub(crate) fn content_type(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ModeQuery {
    mode: PetMode,
}

#[derive(Serialize)]
pub(crate) struct PhotoOut {
    photo_id: Uuid,
    content_type: &'static str,
    byte_size: usize,
    privacy: &'static str,
}

/// Uploads a photo of a pet.
pub(crate) async fn upload_photo(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(pet_id): ValidPath<Uuid>,
    ValidQuery(q): ValidQuery<ModeQuery>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<(StatusCode, Json<PhotoOut>), ApiError> {
    let bytes = raw_body(body)?;
    let photo = state
        .studio
        .upload_photo(session.account_id, pet_id, content_type(&headers), bytes)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(PhotoOut {
            photo_id: photo.photo_id,
            content_type: photo.content_type,
            byte_size: photo.byte_size,
            privacy: moded("studio.photos.privacy", q.mode),
        }),
    ))
}

#[derive(Serialize)]
pub(crate) struct PhotoViewOut {
    photo_id: Uuid,
    pet_id: Uuid,
    content_type: String,
    byte_size: i32,
    uploaded_at: String,
    url: String,
    url_expires_in_seconds: i64,
}

/// A photo with a short-lived signed link.
pub(crate) async fn photo(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(photo_id): ValidPath<Uuid>,
) -> Result<Json<PhotoViewOut>, ApiError> {
    let p = state.studio.photo(session.account_id, photo_id).await?;
    Ok(Json(PhotoViewOut {
        photo_id: p.photo_id,
        pet_id: p.pet_id,
        content_type: p.content_type,
        byte_size: p.byte_size,
        uploaded_at: rfc3339(p.uploaded_at),
        url: p.url,
        url_expires_in_seconds: state.studio.config().signed_url_ttl.whole_seconds(),
    }))
}

/// Deletes a photo.
pub(crate) async fn delete_photo(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(photo_id): ValidPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .studio
        .delete_photo(session.account_id, photo_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PaintingIn {
    photo_id: Uuid,
    mode: PetMode,
    species: Species,
    #[serde(default)]
    size: Option<SizeHint>,
}

#[derive(Serialize)]
pub(crate) struct StartedOut {
    job_id: Uuid,
    status: &'static str,
    message: &'static str,
}

/// Starts a pet's first painting.
pub(crate) async fn start_painting(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(pet_id): ValidPath<Uuid>,
    ValidJson(req): ValidJson<PaintingIn>,
) -> Result<(StatusCode, Json<StartedOut>), ApiError> {
    let job_id = state
        .studio
        .start_first_painting(
            session.account_id,
            NewPainting {
                pet_id,
                photo_id: req.photo_id,
                mode: req.mode,
                species: req.species,
                size: req.size,
            },
        )
        .await?;
    Ok((
        StatusCode::ACCEPTED,
        Json(StartedOut {
            job_id,
            status: "queued",
            message: moded("studio.painting.started", req.mode),
        }),
    ))
}

#[derive(Serialize)]
struct LikenessOut {
    status: String,
    fixed_art_url: Option<String>,
    message: &'static str,
}

#[derive(Serialize)]
pub(crate) struct JobOut {
    job_id: Uuid,
    pet_id: Uuid,
    photo_id: Option<Uuid>,
    parent_job_id: Option<Uuid>,
    kind: String,
    mode: PetMode,
    status: String,
    template: Option<String>,
    template_source: Option<String>,
    art_url: Option<String>,
    url_expires_in_seconds: i64,
    failure_code: Option<String>,
    can_retry: bool,
    tweaks: Tweaks,
    owner_answer: Option<String>,
    adjustments: Tweaks,
    created_at: String,
    /// What to show: progress, the tweak question, or a gentle failure line.
    message: &'static str,
    /// Shown with the tweak question: easy fixes are always on offer (F-03 grief note).
    fixes: Option<&'static str>,
    likeness: Option<LikenessOut>,
}

fn job_out(j: JobView, ttl: i64) -> JobOut {
    let message = match j.status.as_str() {
        "done" => moded("studio.tweak.question", j.mode),
        "failed" => moded("studio.painting.failed", j.mode),
        _ => moded("studio.painting.in_progress", j.mode),
    };
    let fixes = (j.status == "done").then(|| moded("studio.tweak.fixes", j.mode));
    let likeness = j.likeness.map(|l| LikenessOut {
        message: match l.status.as_str() {
            "returned" => moded("studio.likeness.returned", j.mode),
            "claimed" => moded("studio.likeness.in_progress", j.mode),
            _ => moded("studio.likeness.requested", j.mode),
        },
        status: l.status,
        fixed_art_url: l.fixed_art_url,
    });
    JobOut {
        job_id: j.job_id,
        pet_id: j.pet_id,
        photo_id: j.photo_id,
        parent_job_id: j.parent_job_id,
        kind: j.kind,
        mode: j.mode,
        status: j.status,
        template: j.template,
        template_source: j.template_source,
        art_url: j.art_url,
        url_expires_in_seconds: ttl,
        failure_code: j.failure_code,
        can_retry: j.can_retry,
        tweaks: j.tweaks,
        owner_answer: j.owner_answer,
        adjustments: j.adjustments,
        created_at: rfc3339(j.created_at),
        message,
        fixes,
        likeness,
    }
}

/// A painting job: status, links and the tweak question.
pub(crate) async fn job(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
) -> Result<Json<JobOut>, ApiError> {
    let j = state.studio.job(session.account_id, job_id).await?;
    Ok(Json(job_out(
        j,
        state.studio.config().signed_url_ttl.whole_seconds(),
    )))
}

/// Deletes a painting.
pub(crate) async fn delete_job(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.studio.delete_job(session.account_id, job_id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum AnswerIn {
    LooksRight {},
    Adjust {
        adjustments: Tweaks,
    },
    Repaint {
        #[serde(default)]
        tweaks: Tweaks,
    },
}

#[derive(Serialize)]
pub(crate) struct AnswerOut {
    recorded: &'static str,
    new_job_id: Option<Uuid>,
    message: &'static str,
}

/// The tweak step: "does this look like them?".
pub(crate) async fn answer(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
    ValidJson(req): ValidJson<AnswerIn>,
) -> Result<Json<AnswerOut>, ApiError> {
    let (answer, recorded, key) = match req {
        AnswerIn::LooksRight {} => (
            Answer::LooksRight,
            "looks_right",
            "studio.tweak.looks_right",
        ),
        AnswerIn::Adjust { adjustments } => (
            Answer::Adjust(adjustments),
            "adjusted",
            "studio.tweak.saved",
        ),
        AnswerIn::Repaint { tweaks } => (
            Answer::Repaint(tweaks),
            "repaint_requested",
            "studio.tweak.repainting",
        ),
    };
    let done = state
        .studio
        .answer(session.account_id, job_id, answer)
        .await?;
    Ok(Json(AnswerOut {
        recorded,
        new_job_id: done.new_job_id,
        message: moded(key, done.mode),
    }))
}

/// Tries a failed painting again.
pub(crate) async fn retry(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state.studio.retry(session.account_id, job_id).await?;
    Ok(StatusCode::ACCEPTED)
}

#[derive(Serialize)]
pub(crate) struct LikenessRequestedOut {
    entry_id: Uuid,
    status: &'static str,
    who_sees: &'static str,
    message: &'static str,
}

/// Opts a finished painting in to the artist likeness check.
pub(crate) async fn request_likeness(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(job_id): ValidPath<Uuid>,
) -> Result<(StatusCode, Json<LikenessRequestedOut>), ApiError> {
    let requested = state
        .studio
        .request_likeness_check(session.account_id, job_id)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(LikenessRequestedOut {
            entry_id: requested.entry_id,
            status: "waiting",
            who_sees: moded("studio.likeness.who_sees", requested.mode),
            message: moded("studio.likeness.requested", requested.mode),
        }),
    ))
}
