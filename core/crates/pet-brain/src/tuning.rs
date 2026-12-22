//! Timing and weighting constants for the brain. Tuning values, not product decisions.

use pet_model::{MinuteWindow, Routine};

/// After this long without an interaction, a happy or playful pet settles to content.
pub const SETTLE_AFTER_SECS: u64 = 30 * 60;
/// After this long without an interaction, the pet gets sleepy (both modes, rule 1).
pub const SLEEPY_AFTER_SECS: u64 = 3 * 60 * 60;
/// After this long without an interaction, a Home pet gets a little sulky (rule 1: never worse).
/// Forever pets stay sleepy instead (rule 7).
pub const SULKY_AFTER_SECS: u64 = 24 * 60 * 60;
/// Taps further apart than this start a new count for the five-tap grumble.
pub const TAP_GAP_SECS: u64 = 2;
/// Taps in a row that set off the five-tap grumble (F-15).
pub const GRUMBLE_TAPS: u8 = 5;
// Decision (AV, 2026-12-21): the dinner window for post-dinner zoomies is 19:30 to 22:30 local,
// because many Indian homes eat late. The person can change it in settings (`Routine`); these
// are the defaults. The brain only reads the device's local minute, never a time zone.
/// Start of the local dinner window, in minutes after midnight (19:30), inclusive.
pub const DINNER_START_MINUTE: u16 = 19 * 60 + 30;
/// End of the local dinner window, in minutes after midnight (22:30), exclusive.
pub const DINNER_END_MINUTE: u16 = 22 * 60 + 30;

// QC-NOTE: the values below are builder defaults for AV to confirm (docs/OPEN_QUESTIONS.md,
// 2026-12-22). Bedtime, wake time, dinner and quiet hours can all be changed in settings.
/// Default bedtime (22:30).
pub const BEDTIME_MINUTE: u16 = 22 * 60 + 30;
/// Default wake time (07:00).
pub const WAKE_MINUTE: u16 = 7 * 60;
/// Default start of quiet hours (23:00), half an hour after bedtime.
pub const QUIET_START_MINUTE: u16 = 23 * 60;
/// Default end of quiet hours (08:00).
pub const QUIET_END_MINUTE: u16 = 8 * 60;
/// The pet yawns, and may bring the bedtime reminder, in this long before bedtime.
pub const BEDTIME_LEAD_MINUTES: u16 = 30;
/// With no bedtime set, a morning hello waits until this minute (04:00).
pub const MORNING_START_MINUTE: u16 = 4 * 60;
/// At night the pet goes back to sleep this long after the person was with it.
pub const SETTLE_AT_NIGHT_SECS: u64 = 2 * 60;
/// After this long without food the pet may sit by its bowl (F-13). A cue, never a harm.
pub const PECKISH_AFTER_SECS: u64 = 5 * 60 * 60;
/// How long the comic grumble's turned back lasts if nobody wins the pet back (F-15).
pub const GRUMBLE_HOLD_SECS: u64 = 30;
/// A picked-up pet is put down after this long even if the drop was never reported.
pub const HELD_AT_MOST_SECS: u64 = 60;
/// At least this long between two little surprises (F-18).
pub const SURPRISE_GAP_SECS: u64 = 45 * 60;
/// Once that long has passed, an idle moment is a surprise one time in this many.
pub const SURPRISE_ONE_IN: u64 = 8;
/// The water reminder's window (10:30 to 13:00).
pub const WATER_START_MINUTE: u16 = 10 * 60 + 30;
/// End of the water reminder's window.
pub const WATER_END_MINUTE: u16 = 13 * 60;
/// The stretch reminder's window (15:30 to 18:00).
pub const STRETCH_START_MINUTE: u16 = 15 * 60 + 30;
/// End of the stretch reminder's window.
pub const STRETCH_END_MINUTE: u16 = 18 * 60;
/// How soon to look again when a due reminder was held back. Much shorter than the shortest
/// window, so a reminder held back at its start still has its chance.
pub const REMINDER_RETRY_SECS: i64 = 10 * 60;

/// The routine a new pet starts with, until the person changes it in settings.
pub fn default_routine() -> Routine {
    Routine {
        sleep: Some(MinuteWindow::new(BEDTIME_MINUTE, WAKE_MINUTE)),
        ..awake_all_day_routine()
    }
}

/// The default routine with no bedtime.
pub fn awake_all_day_routine() -> Routine {
    Routine {
        dinner: MinuteWindow::new(DINNER_START_MINUTE, DINNER_END_MINUTE),
        sleep: None,
        quiet: MinuteWindow::new(QUIET_START_MINUTE, QUIET_END_MINUTE),
    }
}
