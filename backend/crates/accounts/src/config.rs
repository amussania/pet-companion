//! Accounts configuration. Values come from the environment through the api crate; nothing
//! here is a price, plan limit or currency.

use std::str::FromStr;
use time::Duration;

/// Whether people under 18 may sign up (with verified parental consent).
///
/// There is deliberately no default: whether under-18s are in scope at launch is AV's open
/// decision (CLAUDE.md section 11), so the service refuses to start until it is set. The consent
/// flow is built and tested either way (rule 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinorSignups {
    /// Under-18 sign-up works, but only with a verified parental consent record.
    Enabled,
    /// Under-18 sign-up is refused, with or without consent.
    Disabled,
}

impl FromStr for MinorSignups {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "enabled" => Ok(Self::Enabled),
            "disabled" => Ok(Self::Disabled),
            _ => Err(()),
        }
    }
}

/// Settings for the accounts module.
#[derive(Debug, Clone)]
pub struct AccountsConfig {
    /// How long a sign-in session lasts before it expires.
    pub session_ttl: Duration,
    /// How long a parent has to verify, and the child to finish sign-up, after a consent request.
    pub consent_request_ttl: Duration,
    /// Under-18 sign-up switch (rule 11). No default; see [`MinorSignups`].
    pub minor_signups: MinorSignups,
    /// Failed sign-ins in a row before a short lock.
    pub max_failed_logins: i32,
    /// How long that lock lasts.
    pub lockout: Duration,
    /// Most Argon2id hashes or checks running at once (each holds about 19 MiB).
    pub max_concurrent_password_checks: usize,
    /// How long a request waits for a free password-check slot before it is refused as busy.
    pub password_check_wait: std::time::Duration,
}
