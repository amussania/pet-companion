//! API errors: each maps to an HTTP status, a stable machine code and kind, specific text from
//! `docs/copy/`. Internal details are logged without personal data and never sent to clients.

use crate::copy;
use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use pet_accounts::AccountsError;
use serde::Serialize;

/// An error response.
#[derive(Debug)]
pub enum ApiError {
    /// The body or a field did not validate. `field` names the field when known.
    InvalidRequest(Option<&'static str>),
    /// No such route.
    NotFound,
    /// From the accounts module.
    Accounts(AccountsError),
}

impl From<AccountsError> for ApiError {
    fn from(e: AccountsError) -> Self {
        match e {
            AccountsError::Invalid(field) => Self::InvalidRequest(Some(field)),
            other => Self::Accounts(other),
        }
    }
}

#[derive(Serialize)]
struct Body {
    error: Detail,
}

#[derive(Serialize)]
struct Detail {
    code: &'static str,
    message: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<&'static str>,
}

impl ApiError {
    fn parts(&self) -> (StatusCode, &'static str, &'static str) {
        use AccountsError as E;
        match self {
            Self::InvalidRequest(_) => (
                StatusCode::BAD_REQUEST,
                "invalid_request",
                "error.invalid_request",
            ),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "error.not_found"),
            Self::Accounts(e) => match e {
                E::Invalid(_) => (
                    StatusCode::BAD_REQUEST,
                    "invalid_request",
                    "error.invalid_request",
                ),
                E::ConsentRequired => (
                    StatusCode::FORBIDDEN,
                    "consent_required",
                    "error.consent_required",
                ),
                E::MinorSignupsDisabled => (
                    StatusCode::FORBIDDEN,
                    "minor_signups_closed",
                    "error.minor_signups_closed",
                ),
                E::ConsentInvalid => (
                    StatusCode::FORBIDDEN,
                    "consent_invalid",
                    "error.consent_invalid",
                ),
                E::ConsentRequestInvalid => (
                    StatusCode::NOT_FOUND,
                    "consent_request_invalid",
                    "error.consent_request_invalid",
                ),
                E::ParentNotVerified => (
                    StatusCode::FORBIDDEN,
                    "parent_not_verified",
                    "error.parent_not_verified",
                ),
                E::EmailTaken => (StatusCode::CONFLICT, "email_taken", "error.email_taken"),
                E::LoginFailed => (
                    StatusCode::UNAUTHORIZED,
                    "login_failed",
                    "error.login_failed",
                ),
                E::PasswordMismatch => (
                    StatusCode::FORBIDDEN,
                    "password_mismatch",
                    "error.password_mismatch",
                ),
                E::Locked => (StatusCode::TOO_MANY_REQUESTS, "locked", "error.locked"),
                E::TooManyConsentRequests => (
                    StatusCode::TOO_MANY_REQUESTS,
                    "too_many_consent_requests",
                    "error.too_many_consent_requests",
                ),
                E::Unauthorized => (
                    StatusCode::UNAUTHORIZED,
                    "unauthorized",
                    "error.unauthorized",
                ),
                E::Unavailable(_) | E::Busy | E::Port { .. } => (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "unavailable",
                    "error.unavailable",
                ),
                E::Randomness | E::Hashing | E::Storage(_) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "server_error",
                    "error.server",
                ),
            },
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, key) = self.parts();
        if status.is_server_error() {
            // Display strings carry no personal data (see AccountsError); nothing from the request is logged.
            if let Self::Accounts(e) = &self {
                tracing::error!(code, error = %e, "request failed");
            }
        }
        let field = match &self {
            Self::InvalidRequest(f) => *f,
            _ => None,
        };
        let mut res = (
            status,
            Json(Body {
                error: Detail {
                    code,
                    message: copy::text(key),
                    field,
                },
            }),
        )
            .into_response();
        if status == StatusCode::UNAUTHORIZED {
            res.headers_mut()
                .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        res
    }
}
