//! Rule 3 for the pet's own reminders (F-20): at most 2 a day, never in quiet hours, never while
//! the phone is on do not disturb, never while the pet rests or is paused.
//!
//! This is the only place that says yes. The caller must record a reminder in the same step as
//! it is allowed, so a restart can never lose count (the store does this in one transaction).

use pet_model::{LocalMinute, MinuteWindow};

/// The most reminders a pet may start in one local day (rule 3).
pub const MAX_PET_REMINDERS_PER_DAY: u32 = 2;

/// Why a reminder is held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hold {
    /// The person switched pet reminders off.
    SwitchedOff,
    /// The pet is resting or paused (F-33).
    Away,
    /// The device is on do not disturb.
    DoNotDisturb,
    /// It is inside the person's quiet hours.
    QuietHours,
    /// Today's reminders have all been used.
    DailyCap,
}

/// Everything the rule needs to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReminderCheck {
    /// Whether the person has pet reminders on.
    pub enabled: bool,
    /// Whether the pet is resting or paused.
    pub away: bool,
    /// Whether the device is on do not disturb.
    pub do_not_disturb: bool,
    /// The minute of the day on the device.
    pub minute: LocalMinute,
    /// The person's quiet hours.
    pub quiet: MinuteWindow,
    /// Reminders already sent on this local day, read from storage.
    pub sent_today: u32,
}

/// Whether the pet may send a reminder now (rule 3).
pub fn may_send(check: &ReminderCheck) -> Result<(), Hold> {
    if !check.enabled {
        Err(Hold::SwitchedOff)
    } else if check.away {
        Err(Hold::Away)
    } else if check.do_not_disturb {
        Err(Hold::DoNotDisturb)
    } else if check.quiet.contains(check.minute) {
        Err(Hold::QuietHours)
    } else if check.sent_today >= MAX_PET_REMINDERS_PER_DAY {
        Err(Hold::DailyCap)
    } else {
        Ok(())
    }
}
