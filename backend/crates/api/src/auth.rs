//! Bearer-token authentication. The token is checked against the stored hash on every request,
//! so a revoked or expired session stops working at once.

use crate::error::ApiError;
use crate::state::AppState;
use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;
use pet_accounts::{AccountsError, AuthedSession};

/// A request from a signed-in account.
pub struct Authed(pub AuthedSession);

impl FromRequestParts<AppState> for Authed {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let token = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .ok_or(ApiError::Accounts(AccountsError::Unauthorized))?;
        let session = state.accounts.authenticate(token).await?;
        Ok(Self(session))
    }
}
