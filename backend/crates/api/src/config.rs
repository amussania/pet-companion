//! Service configuration from environment variables. Secrets (the database URL) come from the
//! environment, filled from AWS Secrets Manager in staging; nothing secret is in code or files.

use pet_accounts::{AccountsConfig, MinorSignups};
use pet_family::FamilyConfig;
use pet_studio::StudioConfig;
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
    /// Pet studio settings (M3). Limits only; never a price.
    pub studio: StudioConfig,
    /// Family settings (M5). Limits only; never a price.
    pub family: FamilyConfig,
}

/// Plan ids that exist (CLAUDE.md section 1). `STUDIO_REPAINT_PLANS` and
/// `FAMILY_CIRCLE_SIZES` may name only these.
pub const PLAN_IDS: &[&str] = &["companion", "family", "forever_smart"];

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
        let studio = studio_from_env(&get)?;
        Ok(Self {
            studio,
            family: family_from_env(&get)?,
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

fn bounded<T>(
    get: &impl Fn(&str) -> Option<String>,
    name: &'static str,
    default: T,
    range: std::ops::RangeInclusive<T>,
) -> Result<T, ConfigError>
where
    T: std::str::FromStr + PartialOrd,
{
    let v = parse_or(get, name, default)?;
    if !range.contains(&v) {
        return Err(ConfigError::Invalid(name));
    }
    Ok(v)
}

/// Pet studio settings. Every value is a builder default until AV confirms it
/// (docs/OPEN_QUESTIONS.md 2026-12-22); none is a price.
fn studio_from_env(get: &impl Fn(&str) -> Option<String>) -> Result<StudioConfig, ConfigError> {
    let plans_raw = get("STUDIO_REPAINT_PLANS").unwrap_or_else(|| "family,forever_smart".into());
    let repaint_plans: Vec<String> = plans_raw
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect();
    if repaint_plans
        .iter()
        .any(|p| !PLAN_IDS.contains(&p.as_str()))
    {
        return Err(ConfigError::Invalid("STUDIO_REPAINT_PLANS"));
    }
    let signed_url_secs: i64 = bounded(get, "STUDIO_SIGNED_URL_TTL_SECONDS", 600, 30..=3600)?;
    let export_link_hours: i64 = bounded(get, "STUDIO_EXPORT_LINK_TTL_HOURS", 24, 1..=168)?;
    Ok(StudioConfig {
        // QC-NOTE: 10 MiB photos, 10 photos per pet, 3 painted pets per account, 2 included tweak
        // repaints, 3 plan repaints per 30 days and 3 attempts per job are builder defaults, not
        // AV decisions.
        max_photo_bytes: bounded(
            get,
            "STUDIO_MAX_PHOTO_BYTES",
            10 * 1024 * 1024,
            1024..=15 * 1024 * 1024,
        )?,
        max_photos_per_pet: bounded(get, "STUDIO_MAX_PHOTOS_PER_PET", 10, 1..=50)?,
        max_pets_painted: bounded(get, "STUDIO_MAX_PETS_PAINTED", 3, 1..=50)?,
        tweak_repaints_included: bounded(get, "STUDIO_TWEAK_REPAINTS_INCLUDED", 2, 0..=20)?,
        repaint_plans,
        repaints_per_30_days: bounded(get, "STUDIO_REPAINTS_PER_30_DAYS", 3, 0..=100)?,
        max_generation_attempts: bounded(get, "STUDIO_MAX_GENERATION_ATTEMPTS", 3, 1..=10)?,
        signed_url_ttl: time::Duration::seconds(signed_url_secs),
        export_link_ttl: time::Duration::hours(export_link_hours),
    })
}

/// Family settings. `FAMILY_CIRCLE_SIZES` says how many people, the owner included, fit in a
/// circle on each plan, for example `family=5`. Unset or empty means no plan has a circle: the
/// feature list's "up to 5 on Family" is set by whoever deploys, never assumed here.
fn family_from_env(get: &impl Fn(&str) -> Option<String>) -> Result<FamilyConfig, ConfigError> {
    const SIZES: &str = "FAMILY_CIRCLE_SIZES";
    let mut circle_sizes: Vec<(String, i64)> = Vec::new();
    let raw = get(SIZES).unwrap_or_default();
    for entry in raw.split(',').map(str::trim).filter(|e| !e.is_empty()) {
        let (plan, size) = entry
            .split_once('=')
            .and_then(|(p, n)| Some((p.trim(), n.trim().parse::<i64>().ok()?)))
            .ok_or(ConfigError::Invalid(SIZES))?;
        let known = PLAN_IDS.contains(&plan) && !circle_sizes.iter().any(|(p, _)| p == plan);
        // One person is not a circle, and a large number is a typing slip.
        if !known || !(2..=20).contains(&size) {
            return Err(ConfigError::Invalid(SIZES));
        }
        circle_sizes.push((plan.to_owned(), size));
    }
    Ok(FamilyConfig {
        circle_sizes,
        // QC-NOTE: 72 hours, 50 lines a person a day and 50 lines a read are builder defaults, not
        // AV decisions.
        invite_ttl: time::Duration::hours(bounded(get, "FAMILY_INVITE_TTL_HOURS", 72, 1..=720)?),
        care_lines_per_day: bounded(get, "FAMILY_CARE_LINES_PER_DAY", 50, 1..=1000)?,
        feed_lines: bounded(get, "FAMILY_FEED_LINES", 50, 1..=200)?,
    })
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
    fn studio_limits_default_and_refuse_unknown_plans_and_bad_bounds() {
        let base = [
            ("DATABASE_URL", "postgres://x"),
            ("MINOR_SIGNUPS", "enabled"),
        ];
        let c = ApiConfig::from_env(env(&base)).expect("valid");
        assert_eq!(c.studio.repaint_plans, ["family", "forever_smart"]);
        assert_eq!(c.studio.max_photo_bytes, 10 * 1024 * 1024);
        assert_eq!(c.studio.signed_url_ttl, time::Duration::minutes(10));
        for (k, v) in [
            ("STUDIO_REPAINT_PLANS", "family,gold"),
            ("STUDIO_SIGNED_URL_TTL_SECONDS", "86400"),
            ("STUDIO_MAX_PHOTO_BYTES", "0"),
            ("STUDIO_MAX_GENERATION_ATTEMPTS", "0"),
        ] {
            let mut pairs = base.to_vec();
            pairs.push((k, v));
            assert!(
                matches!(ApiConfig::from_env(env(&pairs)), Err(ConfigError::Invalid(n)) if n == k),
                "{k}={v} must be refused"
            );
        }
    }

    #[test]
    fn family_circles_are_closed_until_config_opens_them() {
        let base = [
            ("DATABASE_URL", "postgres://x"),
            ("MINOR_SIGNUPS", "enabled"),
        ];
        let with = |sizes: &str| {
            let mut pairs = base.to_vec();
            pairs.push(("FAMILY_CIRCLE_SIZES", sizes));
            ApiConfig::from_env(env(&pairs)).map(|c| c.family)
        };
        let unset = ApiConfig::from_env(env(&base)).expect("valid").family;
        for plan in [None, Some("companion"), Some("family"), Some("gold")] {
            assert_eq!(unset.circle_size(plan), 0, "{plan:?}");
        }
        let set = with("family=5, forever_smart=7").expect("valid");
        assert_eq!(set.circle_size(Some("family")), 5);
        assert_eq!(set.circle_size(Some("forever_smart")), 7);
        assert_eq!(set.circle_size(Some("companion")), 0);
        assert_eq!(set.circle_size(None), 0);
        for bad in [
            "5",
            "family",
            "family=",
            "family=five",
            "family=1",
            "family=0",
            "family=-5",
            "family=21",
            "gold=5",
            "family=5,family=6",
        ] {
            assert!(
                matches!(with(bad), Err(ConfigError::Invalid("FAMILY_CIRCLE_SIZES"))),
                "{bad} must be refused"
            );
        }
    }

    #[test]
    fn the_api_config_never_reads_the_gemini_key() {
        // The key is read once, separately, in main (pet_studio::gemini::GeminiApiKey::from_env),
        // so it can never end up in this Debug-printable, cloneable config.
        let asked = std::cell::RefCell::new(Vec::new());
        let _ = ApiConfig::from_env(|k| {
            asked.borrow_mut().push(k.to_owned());
            match k {
                "DATABASE_URL" => Some("postgres://x".into()),
                "MINOR_SIGNUPS" => Some("enabled".into()),
                _ => None,
            }
        });
        assert!(!asked.borrow().iter().any(|k| k.contains("GEMINI")));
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
