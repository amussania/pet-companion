//! Timing and weighting constants for the brain. Tuning values, not product decisions.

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
// QC-NOTE: the dinner window for post-dinner zoomies (19:00 to 22:00 local) is a guess; AV or
// the designer may tune it. The brain only reads the device's local minute, never a time zone.
/// Start of the local dinner window, in minutes after midnight (19:00).
pub const DINNER_START_MINUTE: u16 = 19 * 60;
/// End of the local dinner window, in minutes after midnight (22:00), exclusive.
pub const DINNER_END_MINUTE: u16 = 22 * 60;
