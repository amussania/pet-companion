//! Time values. Instants are stored in UTC; local days and minutes follow the device time zone.

/// An instant in UTC, in whole seconds since the Unix epoch. Always stored in UTC (CLAUDE.md s6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Timestamp(pub i64);

impl Timestamp {
    /// Seconds from `earlier` to `self`, or zero if `earlier` is later (a clock that moved back).
    pub const fn seconds_since(self, earlier: Timestamp) -> u64 {
        if self.0 <= earlier.0 {
            0
        } else {
            self.0.abs_diff(earlier.0)
        }
    }
}

const SECONDS_PER_DAY: i64 = 86_400;
const MINUTES_PER_DAY: i64 = 1_440;

/// A calendar day in the device's local time zone, counted in days since 1970-01-01.
///
/// Days together (F-19, rule 2) counts distinct local days with any interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalDay(pub i32);

impl LocalDay {
    /// The local day containing `at`, for a device whose UTC offset is `utc_offset_seconds`.
    pub fn from_utc(at: Timestamp, utc_offset_seconds: i32) -> Self {
        let local = at.0.saturating_add(i64::from(utc_offset_seconds));
        let day = local.div_euclid(SECONDS_PER_DAY);
        Self(i32::try_from(day).unwrap_or(if day < 0 { i32::MIN } else { i32::MAX }))
    }
}

/// Minute of the local day, 0 to 1439, in the device's time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LocalMinute(u16);

impl LocalMinute {
    /// Builds a minute of the day, wrapping values of 1440 and above into the day.
    pub fn new(minute: u16) -> Self {
        Self(minute % 1_440)
    }

    /// The minute of the local day containing `at`, for UTC offset `utc_offset_seconds`.
    pub fn from_utc(at: Timestamp, utc_offset_seconds: i32) -> Self {
        let local = at.0.saturating_add(i64::from(utc_offset_seconds));
        let minute = local.div_euclid(60).rem_euclid(MINUTES_PER_DAY);
        Self(u16::try_from(minute).unwrap_or(0))
    }

    /// The minute value, 0 to 1439.
    pub const fn get(self) -> u16 {
        self.0
    }
}
