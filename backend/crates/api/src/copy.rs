//! User-facing text for API responses, read from `docs/copy/` at build time (CLAUDE.md
//! section 6). The same files are scanned by the copy guard, so nothing here bypasses it.
//!
//! Launch languages are English and Hindi (AV, 2026-12-21). Only the English file exists until
//! AV's copywriter supplies Hindi; every lookup falls back to English.

use std::collections::HashMap;
use std::sync::LazyLock;

const EN_JSON: &str = include_str!("../../../../docs/copy/strings.en.json");

/// Every copy key the API uses. Startup fails if any is missing or empty.
pub const REQUIRED_KEYS: &[&str] = &[
    "account.deleted",
    "account.export.about",
    "error.invalid_request",
    "error.not_found",
    "error.unauthorized",
    "error.consent_required",
    "error.minor_signups_closed",
    "error.consent_invalid",
    "error.consent_request_invalid",
    "error.parent_not_verified",
    "error.email_taken",
    "error.login_failed",
    "error.password_mismatch",
    "error.locked",
    "error.too_many_consent_requests",
    "error.unavailable",
    "error.server",
    "studio.photos.privacy.home",
    "studio.photos.privacy.forever",
    "studio.painting.started.home",
    "studio.painting.started.forever",
    "studio.painting.in_progress.home",
    "studio.painting.in_progress.forever",
    "studio.painting.failed.home",
    "studio.painting.failed.forever",
    "studio.tweak.question.home",
    "studio.tweak.question.forever",
    "studio.tweak.fixes.home",
    "studio.tweak.fixes.forever",
    "studio.tweak.saved.home",
    "studio.tweak.saved.forever",
    "studio.tweak.looks_right.home",
    "studio.tweak.looks_right.forever",
    "studio.tweak.repainting.home",
    "studio.tweak.repainting.forever",
    "studio.likeness.about",
    "studio.likeness.who_sees.home",
    "studio.likeness.who_sees.forever",
    "studio.likeness.requested.home",
    "studio.likeness.requested.forever",
    "studio.likeness.in_progress.home",
    "studio.likeness.in_progress.forever",
    "studio.likeness.returned.home",
    "studio.likeness.returned.forever",
    "error.photo_too_large",
    "error.photo_type",
    "error.too_many_photos",
    "error.first_painting_made",
    "error.pet_paintings_limit",
    "error.tweak_repaints_used",
    "error.repaint_limit",
    "error.painting_not_ready",
    "error.already_answered",
    "error.cannot_retry",
    "error.likeness_already_requested",
    "error.likeness_not_unlocked",
    "error.photo_deleted",
    "error.forbidden",
    "error.queue_empty",
    "error.not_claimed",
    "error.no_fix_uploaded",
    "error.family_not_in_plan",
    "family.care.biscuit.home",
    "family.care.biscuit.forever",
    "family.care.curd_rice.home",
    "family.care.curd_rice.forever",
    "family.care.petting.home",
    "family.care.petting.forever",
    "error.family_circle_exists",
    "error.family_circle_full",
    "error.family_invite_invalid",
    "error.family_already_member",
    "error.family_name_taken",
];

/// The pet studio's error keys (M3), checked by its grief-safe copy test.
pub const STUDIO_ERROR_KEYS: &[&str] = &[
    "error.photo_too_large",
    "error.photo_type",
    "error.too_many_photos",
    "error.first_painting_made",
    "error.pet_paintings_limit",
    "error.tweak_repaints_used",
    "error.repaint_limit",
    "error.painting_not_ready",
    "error.already_answered",
    "error.cannot_retry",
    "error.likeness_already_requested",
    "error.likeness_not_unlocked",
    "error.photo_deleted",
    "error.forbidden",
    "error.queue_empty",
    "error.not_claimed",
    "error.no_fix_uploaded",
];

/// Why the copy file could not be used.
#[derive(Debug, thiserror::Error)]
pub enum CopyError {
    /// The JSON did not parse.
    #[error("docs/copy/strings.en.json does not parse: {0}")]
    Parse(String),
    /// A required key is missing or empty.
    #[error("docs/copy/strings.en.json has no text for {0}")]
    Missing(&'static str),
}

/// Loaded copy.
#[derive(Debug)]
pub struct Copy {
    en: HashMap<String, String>,
}

impl Copy {
    /// Parses the English file and checks every required key.
    pub fn load() -> Result<Self, CopyError> {
        let raw: HashMap<String, serde_json::Value> =
            serde_json::from_str(EN_JSON).map_err(|e| CopyError::Parse(e.to_string()))?;
        let en: HashMap<String, String> = raw
            .into_iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k, s.to_owned())))
            .collect();
        for key in REQUIRED_KEYS {
            if en.get(*key).is_none_or(|s| s.trim().is_empty()) {
                return Err(CopyError::Missing(key));
            }
        }
        Ok(Self { en })
    }

    /// The text for `key`. Required keys always exist once [`Copy::load`] has succeeded.
    pub fn text(&self, key: &str) -> &str {
        self.en.get(key).map(String::as_str).unwrap_or_default()
    }
}

static COPY: LazyLock<Result<Copy, CopyError>> = LazyLock::new(Copy::load);

/// The process-wide copy. `main` checks [`Copy::load`] before serving, so this cannot be empty
/// in a running service.
pub fn text(key: &str) -> &'static str {
    match &*COPY {
        Ok(copy) => copy.text(key),
        Err(_) => "",
    }
}

/// Checks the process-wide copy loaded; called once at startup.
pub fn check() -> Result<(), &'static CopyError> {
    COPY.as_ref().map(|_| ())
}
