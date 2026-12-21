//! Request extractors that turn framework rejections into our own error body, so every
//! user-facing message comes from `docs/copy/`.

use crate::error::ApiError;
use axum::extract::{FromRequest, Request};
use serde::de::DeserializeOwned;

/// JSON body with strict validation: unknown fields are refused by each request type
/// (`#[serde(deny_unknown_fields)]`), and any parse failure is a plain `invalid_request`.
pub(crate) struct ValidJson<T>(pub T);

impl<S, T> FromRequest<S> for ValidJson<T>
where
    T: DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        axum::Json::<T>::from_request(req, state)
            .await
            .map(|axum::Json(v)| Self(v))
            .map_err(|_| ApiError::InvalidRequest(None))
    }
}
