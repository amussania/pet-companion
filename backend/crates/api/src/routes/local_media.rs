//! `GET /v1/local/media/{token}`: the signed-link stand-in for local mode ([`crate::local`]).
//!
//! No session: the token is the permission, as in the CloudFront links it stands in for. An
//! unknown, expired or malformed token, and an object that is gone, all get the same "not found"
//! as any unknown address, so nothing can be learned from the answer.

use crate::error::ApiError;
use axum::Router;
use axum::extract::{Path, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use pet_studio::local_media::{LINK_PATH, LocalMedia};
use std::sync::Arc;

/// The route on its own. The caller must add it outside the request log, because the path holds
/// the token. The wildcard keeps malformed links here too, instead of in the logged fallback.
pub(crate) fn routes(media: Arc<LocalMedia>) -> Router {
    Router::new()
        .route(
            &format!("{LINK_PATH}/{{*token}}"),
            get(open).fallback(|| async { ApiError::NotFound }),
        )
        .with_state(media)
}

async fn open(
    State(media): State<Arc<LocalMedia>>,
    Path(token): Path<String>,
) -> Result<Response, ApiError> {
    let image = media.open_link(&token).await.ok_or(ApiError::NotFound)?;
    Ok(([(header::CONTENT_TYPE, image.content_type)], image.bytes).into_response())
}
