//! Sign in and sign out.
//!
//! - `POST /v1/sessions`: email and password, returns a bearer token with its expiry.
//! - `DELETE /v1/sessions/current`: revokes the presented token.
//! - `DELETE /v1/sessions`: revokes every token of the account.

use super::rfc3339;
use crate::auth::Authed;
use crate::error::ApiError;
use crate::extract::ValidJson;
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use pet_accounts::IssuedSession;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Login {
    email: String,
    password: String,
}

/// A session handed to the client.
#[derive(Serialize)]
pub(crate) struct SessionOut {
    account_id: Uuid,
    token: String,
    token_type: &'static str,
    expires_at: String,
}

impl From<IssuedSession> for SessionOut {
    fn from(s: IssuedSession) -> Self {
        Self {
            account_id: s.account_id,
            token: s.token,
            token_type: "Bearer",
            expires_at: rfc3339(s.expires_at),
        }
    }
}

/// Signs in.
pub(crate) async fn login(
    State(state): State<AppState>,
    ValidJson(req): ValidJson<Login>,
) -> Result<(StatusCode, Json<SessionOut>), ApiError> {
    let session = state.accounts.login(&req.email, &req.password).await?;
    Ok((StatusCode::CREATED, Json(session.into())))
}

/// Signs out this session.
pub(crate) async fn logout(
    State(state): State<AppState>,
    Authed(session): Authed,
) -> Result<StatusCode, ApiError> {
    state.accounts.logout(session).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub(crate) struct Revoked {
    revoked: u64,
}

/// Signs out everywhere.
pub(crate) async fn logout_everywhere(
    State(state): State<AppState>,
    Authed(session): Authed,
) -> Result<Json<Revoked>, ApiError> {
    let revoked = state.accounts.logout_everywhere(session).await?;
    Ok(Json(Revoked { revoked }))
}
