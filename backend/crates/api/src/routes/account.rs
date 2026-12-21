//! Account routes.
//!
//! - `POST /v1/accounts`: sign-up behind the age gate (rule 11).
//! - `GET /v1/account/export`: everything stored about the account (rule 10).
//! - `DELETE /v1/account`: permanent deletion after a password re-check (rule 10). The response
//!   says plainly that it cannot be undone; the device shows that confirmation first (M4).

use super::sessions::SessionOut;
use super::{parse_date, rfc3339};
use crate::auth::Authed;
use crate::copy;
use crate::error::ApiError;
use crate::extract::ValidJson;
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use pet_accounts::{ConsentClaim, SignUp};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ConsentIn {
    request_id: Uuid,
    claim_secret: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignUpIn {
    email: String,
    password: String,
    birth_date: String,
    #[serde(default)]
    parental_consent: Option<ConsentIn>,
}

/// Creates an account and signs it in.
pub(crate) async fn sign_up(
    State(state): State<AppState>,
    ValidJson(req): ValidJson<SignUpIn>,
) -> Result<(StatusCode, Json<SessionOut>), ApiError> {
    let birth_date = parse_date(&req.birth_date, "birth_date")?;
    let session = state
        .accounts
        .sign_up(SignUp {
            email: req.email,
            password: req.password,
            birth_date,
            consent: req.parental_consent.map(|c| ConsentClaim {
                request_id: c.request_id,
                claim_secret: c.claim_secret,
            }),
        })
        .await?;
    Ok((StatusCode::CREATED, Json(session.into())))
}

#[derive(Serialize)]
struct ExportOut {
    about: &'static str,
    #[serde(flatten)]
    export: pet_accounts::AccountExport,
}

/// Exports everything stored about the account as a downloadable JSON file.
pub(crate) async fn export(
    State(state): State<AppState>,
    Authed(session): Authed,
) -> Result<Response, ApiError> {
    let export = state.accounts.export(session.account_id).await?;
    let mut res = Json(ExportOut {
        about: copy::text("account.export.about"),
        export,
    })
    .into_response();
    res.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=\"account-export.json\""),
    );
    Ok(res)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DeleteIn {
    password: String,
}

#[derive(Serialize)]
pub(crate) struct Deleted {
    deleted: bool,
    permanent: bool,
    receipt_id: Uuid,
    deleted_at: String,
    message: &'static str,
}

/// Permanently deletes the account and everything it owns.
pub(crate) async fn delete(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidJson(req): ValidJson<DeleteIn>,
) -> Result<Json<Deleted>, ApiError> {
    let receipt = state
        .accounts
        .delete_account(session, &req.password)
        .await?;
    Ok(Json(Deleted {
        deleted: true,
        permanent: receipt.permanent,
        receipt_id: receipt.receipt_id,
        deleted_at: rfc3339(receipt.deleted_at),
        message: copy::text("account.deleted"),
    }))
}
