//! The part of the brain that is kept on the device, so a restart of the app (Android restarts
//! background services at will) never changes how the pet feels or repeats the morning hello.

use pet_model::{Away, LocalDay, Mood, Timestamp};

/// What the store keeps for a pet between runs. Rule 1: a mood, some times and a rest, and no
/// field for health, weight or anything that could run out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrainState {
    /// The mood when it was saved.
    pub mood: Mood,
    /// The last time the person was with the pet.
    pub last_interaction: Timestamp,
    /// The last time the pet was fed.
    pub last_fed: Timestamp,
    /// The local day of the last morning hello (F-12).
    pub hello_day: Option<LocalDay>,
    /// A rest or pause in progress (F-33).
    pub away: Option<Away>,
}

impl BrainState {
    /// The state of a pet met at `now`: happy, just fed, and already greeted today.
    pub const fn just_met(now: Timestamp, today: LocalDay) -> Self {
        Self {
            mood: Mood::Happy,
            last_interaction: now,
            last_fed: now,
            hello_day: Some(today),
            away: None,
        }
    }
}
