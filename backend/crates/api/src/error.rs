//! API errors: each maps to an HTTP status, a stable machine code and kind, specific text from
//! `docs/copy/`. Internal details are logged without personal data and never sent to clients.

use crate::copy;
use axum::Json;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use pet_accounts::AccountsError;
use pet_family::FamilyError;
use pet_studio::StudioError;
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
    /// From the pet studio.
    Studio(StudioError),
    /// From the family module.
    Family(FamilyError),
}

impl From<StudioError> for ApiError {
    fn from(e: StudioError) -> Self {
        match e {
            StudioError::Invalid(field) => Self::InvalidRequest(Some(field)),
            other => Self::Studio(other),
        }
    }
}

impl From<FamilyError> for ApiError {
    fn from(e: FamilyError) -> Self {
        match e {
            FamilyError::Invalid(field) => Self::InvalidRequest(Some(field)),
            other => Self::Family(other),
        }
    }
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
            Self::Studio(e) => studio_parts(e),
            Self::Family(e) => family_parts(e),
        }
    }
}

fn studio_parts(e: &StudioError) -> (StatusCode, &'static str, &'static str) {
    use StudioError as S;
    match e {
        S::Invalid(_) => (
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "error.invalid_request",
        ),
        S::NotFound => (StatusCode::NOT_FOUND, "not_found", "error.not_found"),
        S::PhotoTooLarge => (
            StatusCode::PAYLOAD_TOO_LARGE,
            "photo_too_large",
            "error.photo_too_large",
        ),
        S::UnsupportedImage => (
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "photo_type",
            "error.photo_type",
        ),
        S::TooManyPhotos => (
            StatusCode::CONFLICT,
            "too_many_photos",
            "error.too_many_photos",
        ),
        S::PetLimitReached => (
            StatusCode::CONFLICT,
            "pet_paintings_limit",
            "error.pet_paintings_limit",
        ),
        S::FirstPaintingUsed => (
            StatusCode::CONFLICT,
            "first_painting_made",
            "error.first_painting_made",
        ),
        S::TweakRepaintsUsed => (
            StatusCode::CONFLICT,
            "tweak_repaints_used",
            "error.tweak_repaints_used",
        ),
        S::RepaintLimitReached => (StatusCode::CONFLICT, "repaint_limit", "error.repaint_limit"),
        S::NotReady => (
            StatusCode::CONFLICT,
            "painting_not_ready",
            "error.painting_not_ready",
        ),
        S::AlreadyAnswered => (
            StatusCode::CONFLICT,
            "already_answered",
            "error.already_answered",
        ),
        S::CannotRetry => (StatusCode::CONFLICT, "cannot_retry", "error.cannot_retry"),
        S::LikenessAlreadyRequested => (
            StatusCode::CONFLICT,
            "likeness_already_requested",
            "error.likeness_already_requested",
        ),
        S::LikenessNotUnlocked => (
            StatusCode::FORBIDDEN,
            "likeness_not_unlocked",
            "error.likeness_not_unlocked",
        ),
        S::PhotoDeleted => (StatusCode::CONFLICT, "photo_deleted", "error.photo_deleted"),
        S::NotArtist => (StatusCode::FORBIDDEN, "forbidden", "error.forbidden"),
        S::QueueEmpty => (StatusCode::NOT_FOUND, "queue_empty", "error.queue_empty"),
        S::NotClaimed => (StatusCode::CONFLICT, "not_claimed", "error.not_claimed"),
        S::NoFixUploaded => (
            StatusCode::CONFLICT,
            "no_fix_uploaded",
            "error.no_fix_uploaded",
        ),
        S::Unavailable(_) | S::Port { .. } => (
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "error.unavailable",
        ),
        S::Storage(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "server_error",
            "error.server",
        ),
    }
}

fn family_parts(e: &FamilyError) -> (StatusCode, &'static str, &'static str) {
    use FamilyError as F;
    match e {
        F::Invalid(_) => (
            StatusCode::BAD_REQUEST,
            "invalid_request",
            "error.invalid_request",
        ),
        F::NotFound => (StatusCode::NOT_FOUND, "not_found", "error.not_found"),
        F::NotInPlan => (
            StatusCode::FORBIDDEN,
            "family_not_in_plan",
            "error.family_not_in_plan",
        ),
        F::CircleExists => (
            StatusCode::CONFLICT,
            "family_circle_exists",
            "error.family_circle_exists",
        ),
        F::CircleFull => (
            StatusCode::CONFLICT,
            "family_circle_full",
            "error.family_circle_full",
        ),
        F::InviteInvalid => (
            StatusCode::NOT_FOUND,
            "family_invite_invalid",
            "error.family_invite_invalid",
        ),
        F::AlreadyMember => (
            StatusCode::CONFLICT,
            "family_already_member",
            "error.family_already_member",
        ),
        F::NameTaken => (
            StatusCode::CONFLICT,
            "family_name_taken",
            "error.family_name_taken",
        ),
        F::Unavailable(_) | F::Port { .. } => (
            StatusCode::SERVICE_UNAVAILABLE,
            "unavailable",
            "error.unavailable",
        ),
        F::Storage(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            "server_error",
            "error.server",
        ),
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, key) = self.parts();
        if status.is_server_error() {
            // Display strings carry no personal data (see AccountsError); nothing from the request is logged.
            // Studio errors carry no personal data, photo contents, URLs or keys either (see StudioError).
            match &self {
                Self::Accounts(e) => tracing::error!(code, error = %e, "request failed"),
                Self::Studio(e) => tracing::error!(code, error = %e, "request failed"),
                // Nor a name, an invite code or what anyone did (see FamilyError).
                Self::Family(e) => tracing::error!(code, error = %e, "request failed"),
                _ => {}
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
