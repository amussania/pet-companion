//! Route handlers, one file per area. Request types refuse unknown fields; responses carry no
//! secrets beyond the one-time tokens a client must receive.

pub(crate) mod account;
pub(crate) mod age_gate;
pub(crate) mod artist;
pub(crate) mod consent;
pub(crate) mod family;
pub(crate) mod health;
pub(crate) mod local_media;
pub(crate) mod sessions;
pub(crate) mod studio;

use crate::error::ApiError;
use time::Date;
use time::macros::format_description;

/// Parses a calendar date written `YYYY-MM-DD`.
pub(crate) fn parse_date(raw: &str, field: &'static str) -> Result<Date, ApiError> {
    Date::parse(raw, format_description!("[year]-[month]-[day]"))
        .map_err(|_| ApiError::InvalidRequest(Some(field)))
}

/// RFC 3339 for response timestamps (always UTC).
pub(crate) fn rfc3339(t: time::OffsetDateTime) -> String {
    t.format(&time::format_description::well_known::Rfc3339)
        .unwrap_or_default()
}
