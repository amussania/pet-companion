//! `POST /v1/age-gate` (rule 11, X-01): tells the app whether parental consent is needed
//! before it collects anything else. Stores nothing and logs nothing about the request.

use super::parse_date;
use crate::error::ApiError;
use crate::extract::ValidJson;
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use pet_accounts::MinorSignups;
use pet_accounts::age_gate::AgeBand;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AgeGateRequest {
    birth_date: String,
}

#[derive(Serialize)]
pub(crate) struct AgeGateResponse {
    /// `adult` or `minor`.
    band: &'static str,
    /// True when a verified parent must consent before sign-up.
    parental_consent_required: bool,
    /// False when under-18 sign-up is switched off in this deployment.
    signup_open: bool,
}

/// Runs the age gate for a birth date.
pub(crate) async fn check(
    State(state): State<AppState>,
    ValidJson(req): ValidJson<AgeGateRequest>,
) -> Result<Json<AgeGateResponse>, ApiError> {
    let birth = parse_date(&req.birth_date, "birth_date")?;
    let band = state
        .accounts
        .age_gate(birth)
        .map_err(|_| ApiError::InvalidRequest(Some("birth_date")))?;
    Ok(Json(match band {
        AgeBand::Adult => AgeGateResponse {
            band: "adult",
            parental_consent_required: false,
            signup_open: true,
        },
        AgeBand::Minor { .. } => AgeGateResponse {
            band: "minor",
            parental_consent_required: true,
            signup_open: state.accounts.config().minor_signups == MinorSignups::Enabled,
        },
    }))
}
