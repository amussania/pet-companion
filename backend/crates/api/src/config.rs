//! Service configuration from environment variables. Secrets (the database URL) come from the
//! environment, filled from AWS Secrets Manager in staging; nothing secret is in code or files.

use pet_accounts::{AccountsConfig, MinorSignups};
use std::net::SocketAddr;

/// Everything the service reads at startup.
#[derive(Debug, Clone)]
pub struct ApiConfig {
    /// Postgres URL (`DATABASE_URL`). Secret.
    pub database_url: String,
    /// Listen address (`BIND_ADDR`, default 127.0.0.1:8080; the container sets 0.0.0.0:8080).
    pub bind_addr: SocketAddr,
    /// Pool size (`DB_MAX_CONNECTIONS`, default 10).
    pub db_max_connections: u32,
    /// Accounts settings.
    pub accounts: AccountsConfig,
}

/// A problem with the environment. Names the variable, never its value.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// A required variable is not set.
    #[error("{0} must be set")]
    Missing(&'static str),
    /// A variable is set but not usable.
    #[error("{0} has an invalid value")]
    Invalid(&'static str),
}

fn parse_or<T: std::str::FromStr>(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: T,
) -> Result<T, ConfigError> {
    match get(name) {
        Some(v) => v.parse().map_err(|_| ConfigError::Invalid(name)),
        None => Ok(default),
    }
}

fn positive_hours(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: i64,
) -> Result<time::Duration, ConfigError> {
    let hours: i64 = parse_or(get, name, default)?;
    if !(1..=24 * 366).contains(&hours) {
        return Err(ConfigError::Invalid(name));
    }
    Ok(time::Duration::hours(hours))
}

impl ApiConfig {
    /// Reads the configuration through `get` (the process environment in `main`).
    ///
    /// `MINOR_SIGNUPS` has no default: whether under-18s are in scope at launch is AV's open
    /// decision, so the service will not start until it is set to `enabled` or `disabled`.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let database_url = get("DATABASE_URL")
            .filter(|s| !s.is_empty())
            .ok_or(ConfigError::Missing("DATABASE_URL"))?;
        let minor_signups = get("MINOR_SIGNUPS")
            .ok_or(ConfigError::Missing("MINOR_SIGNUPS"))?
            .parse::<MinorSignups>()
            .map_err(|()| ConfigError::Invalid("MINOR_SIGNUPS"))?;
        let bind_addr = parse_or(&get, "BIND_ADDR", SocketAddr::from(([127, 0, 0, 1], 8080)))?;
        let db_max_connections: u32 = parse_or(&get, "DB_MAX_CONNECTIONS", 10)?;
        if db_max_connections == 0 {
            return Err(ConfigError::Invalid("DB_MAX_CONNECTIONS"));
        }
        let max_failed_logins: i32 = parse_or(&get, "MAX_FAILED_LOGINS", 10)?;
        if max_failed_logins < 1 {
            return Err(ConfigError::Invalid("MAX_FAILED_LOGINS"));
        }
        let max_concurrent_password_checks: usize =
            parse_or(&get, "PASSWORD_CHECK_CONCURRENCY", 4)?;
        if !(1..=64).contains(&max_concurrent_password_checks) {
            return Err(ConfigError::Invalid("PASSWORD_CHECK_CONCURRENCY"));
        }
        let password_check_wait_ms: u64 = parse_or(&get, "PASSWORD_CHECK_WAIT_MS", 3000)?;
        if !(1..=60_000).contains(&password_check_wait_ms) {
            return Err(ConfigError::Invalid("PASSWORD_CHECK_WAIT_MS"));
        }
        let lockout_minutes: i64 = parse_or(&get, "LOGIN_LOCKOUT_MINUTES", 15)?;
        if !(1..=24 * 60).contains(&lockout_minutes) {
            return Err(ConfigError::Invalid("LOGIN_LOCKOUT_MINUTES"));
        }
        Ok(Self {
            database_url,
            bind_addr,
            db_max_connections,
            accounts: AccountsConfig {
                // QC-NOTE: 30-day sessions and 72-hour consent requests are builder defaults, not AV
                // decisions; both are environment-configurable (infra/variables.tf mirrors them).
                session_ttl: positive_hours(&get, "SESSION_TTL_HOURS", 24 * 30)?,
                consent_request_ttl: positive_hours(&get, "CONSENT_REQUEST_TTL_HOURS", 72)?,
                minor_signups,
                max_failed_logins,
                lockout: time::Duration::minutes(lockout_minutes),
                // QC-NOTE: 4 concurrent Argon2id checks (about 76 MiB) suits the 512 MiB staging
                // task; raise it with the task's memory. A builder default, not an AV decision.
                max_concurrent_password_checks,
                password_check_wait: std::time::Duration::from_millis(password_check_wait_ms),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |k| map.get(k).cloned()
    }

    #[test]
    fn minor_signups_has_no_default() {
        let err =
            ApiConfig::from_env(env(&[("DATABASE_URL", "postgres://x")])).expect_err("must refuse");
        assert!(matches!(err, ConfigError::Missing("MINOR_SIGNUPS")));
        let err = ApiConfig::from_env(env(&[
            ("DATABASE_URL", "postgres://x"),
            ("MINOR_SIGNUPS", "maybe"),
        ]))
        .expect_err("must refuse");
        assert!(matches!(err, ConfigError::Invalid("MINOR_SIGNUPS")));
    }

    #[test]
    fn both_minor_settings_parse_and_defaults_apply() {
        for (raw, want) in [
            ("enabled", MinorSignups::Enabled),
            ("disabled", MinorSignups::Disabled),
        ] {
            let c = ApiConfig::from_env(env(&[
                ("DATABASE_URL", "postgres://x"),
                ("MINOR_SIGNUPS", raw),
            ]))
            .expect("valid");
            assert_eq!(c.accounts.minor_signups, want);
            assert_eq!(c.accounts.session_ttl, time::Duration::hours(720));
            assert_eq!(c.accounts.consent_request_ttl, time::Duration::hours(72));
            assert_eq!(c.bind_addr.to_string(), "127.0.0.1:8080");
        }
    }

    #[test]
    fn database_url_is_required_and_bad_numbers_are_refused() {
        assert!(matches!(
            ApiConfig::from_env(env(&[("MINOR_SIGNUPS", "enabled")])),
            Err(ConfigError::Missing("DATABASE_URL"))
        ));
        let bad = env(&[
            ("DATABASE_URL", "postgres://x"),
            ("MINOR_SIGNUPS", "enabled"),
            ("SESSION_TTL_HOURS", "0"),
        ]);
        assert!(matches!(
            ApiConfig::from_env(bad),
            Err(ConfigError::Invalid("SESSION_TTL_HOURS"))
        ));
    }
}
