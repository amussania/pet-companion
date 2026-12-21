//! The age gate (rule 11, X-01). Pure functions: nothing is stored to run it.
//!
//! The service calls [`evaluate`] at the very start of sign-up, before the password is hashed or
//! any row is written, and the api exposes it on its own so the app can ask before collecting
//! anything else.

use time::macros::offset;
use time::{Date, Month, OffsetDateTime, UtcOffset};

/// Age at which a person no longer needs parental consent (India DPDP rules).
pub const ADULT_AGE_YEARS: i32 = 18;

/// The oldest birth date the gate accepts as plausible, in years before today.
// QC-NOTE: a coarse year-only sanity bound, not an age check. The apps (M4 onward) should
// remember an "under 18" answer on the device and not offer an easy retry (neutral age screen).
const MAX_PLAUSIBLE_AGE_YEARS: i32 = 130;

/// India Standard Time. Launch is India only; ages are judged on the Indian calendar date.
// QC-NOTE: when a second market launches, the offset should follow the person's market, not a constant.
pub const INDIA_OFFSET: UtcOffset = offset!(+5:30);

/// Result of the age gate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeBand {
    /// 18 or older today.
    Adult,
    /// Under 18 today; needs verified parental consent. `adult_from` is the 18th birthday.
    Minor {
        /// The first day the person counts as an adult.
        adult_from: Date,
    },
}

/// Why a birth date was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgeGateError {
    /// The birth date is after today.
    InFuture,
    /// The birth date is more than 130 years ago.
    Implausible,
}

/// Today's calendar date in India for a UTC instant.
pub fn today_in_india(now: OffsetDateTime) -> Date {
    now.to_offset(INDIA_OFFSET).date()
}

/// The date of the 18th birthday. Someone born on 29 February turns 18 on 1 March in a
/// non-leap year.
pub fn adult_from(birth: Date) -> Date {
    let year = birth.year() + ADULT_AGE_YEARS;
    Date::from_calendar_date(year, birth.month(), birth.day())
        .or_else(|_| Date::from_calendar_date(year, Month::March, 1))
        .unwrap_or(Date::MAX)
}

/// Runs the age gate for `birth` on the Indian calendar day `today` (rule 11).
pub fn evaluate(birth: Date, today: Date) -> Result<AgeBand, AgeGateError> {
    if birth > today {
        return Err(AgeGateError::InFuture);
    }
    if today.year() - birth.year() > MAX_PLAUSIBLE_AGE_YEARS {
        return Err(AgeGateError::Implausible);
    }
    let adult_from = adult_from(birth);
    if today >= adult_from {
        Ok(AgeBand::Adult)
    } else {
        Ok(AgeBand::Minor { adult_from })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, datetime};

    #[test]
    fn eighteenth_birthday_is_the_first_adult_day() {
        let today = date!(2026 - 12 - 21);
        assert_eq!(evaluate(date!(2008 - 12 - 21), today), Ok(AgeBand::Adult));
        assert_eq!(
            evaluate(date!(2008 - 12 - 22), today),
            Ok(AgeBand::Minor {
                adult_from: date!(2026 - 12 - 22)
            })
        );
    }

    #[test]
    fn leap_day_birthdays_turn_18_on_1_march_in_common_years() {
        assert_eq!(adult_from(date!(2008 - 02 - 29)), date!(2026 - 03 - 01));
        assert_eq!(adult_from(date!(2004 - 02 - 29)), date!(2022 - 03 - 01));
        assert_eq!(adult_from(date!(2006 - 02 - 28)), date!(2024 - 02 - 28));
    }

    #[test]
    fn future_and_implausible_birth_dates_are_refused() {
        let today = date!(2026 - 12 - 21);
        assert_eq!(
            evaluate(date!(2026 - 12 - 22), today),
            Err(AgeGateError::InFuture)
        );
        assert_eq!(
            evaluate(date!(1890 - 01 - 01), today),
            Err(AgeGateError::Implausible)
        );
        assert!(evaluate(date!(2026 - 12 - 21), today).is_ok());
    }

    #[test]
    fn the_calendar_day_is_indian_not_utc() {
        // 20:00 UTC on 20 Dec is 01:30 IST on 21 Dec.
        assert_eq!(
            today_in_india(datetime!(2026-12-20 20:00 UTC)),
            date!(2026 - 12 - 21)
        );
        assert_eq!(
            today_in_india(datetime!(2026-12-20 18:00 UTC)),
            date!(2026 - 12 - 20)
        );
    }
}
