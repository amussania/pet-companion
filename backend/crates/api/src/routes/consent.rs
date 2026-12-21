//! Parental consent routes (rule 11, X-01).
//!
//! - `POST /v1/parental-consent/requests`: from the child's device after the age gate; emails
//!   the parent and returns the claim secret the device keeps for sign-up.
//! - `POST /v1/parental-consent/{request_id}/consent`: the parent's side, with the emailed
//!   token and the identity provider's evidence; records who consented, how and when.

use super::rfc3339;
use crate::error::ApiError;
use crate::extract::ValidJson;
use crate::state::AppState;
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpenRequest {
    parent_email: String,
}

#[derive(Serialize)]
pub(crate) struct Opened {
    request_id: Uuid,
    claim_secret: String,
    expires_at: String,
}

/// Opens a consent request and emails the parent.
pub(crate) async fn open(
    State(state): State<AppState>,
    ValidJson(req): ValidJson<OpenRequest>,
) -> Result<(StatusCode, Json<Opened>), ApiError> {
    let created = state
        .accounts
        .request_parental_consent(&req.parent_email)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(Opened {
            request_id: created.request_id,
            claim_secret: created.claim_secret,
            expires_at: rfc3339(created.expires_at),
        }),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct GiveConsent {
    email_token: String,
    identity_evidence: String,
}

#[derive(Serialize)]
pub(crate) struct Given {
    consent_id: Uuid,
    given_at: String,
}

/// Records the parent's verified consent.
pub(crate) async fn give(
    State(state): State<AppState>,
    Path(request_id): Path<Uuid>,
    ValidJson(req): ValidJson<GiveConsent>,
) -> Result<(StatusCode, Json<Given>), ApiError> {
    let given = state
        .accounts
        .give_parental_consent(request_id, &req.email_token, &req.identity_evidence)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(Given {
            consent_id: given.consent_id,
            given_at: rfc3339(given.given_at),
        }),
    ))
}
