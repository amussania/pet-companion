//! How mood drifts while the person is away (rule 1).
//!
//! Neglect only ever leads to sleepy, or in Home mode a little sulky. There is no other place
//! for it to go: the model has no worse mood. Any interaction resets the mood to happy, which
//! the brain does in `Brain::step`.

use crate::tuning::{SETTLE_AFTER_SECS, SLEEPY_AFTER_SECS, SULKY_AFTER_SECS};
use pet_model::{Mode, Mood};

// QC-NOTE: Forever pets never go sulky, only sleepy. Rule 1 allows "a little sulky", but the
// feature list says nothing in Forever mode should look sad because of the person; asked AV.
/// The mood after `idle_secs` without an interaction, starting from `current` (rule 1).
pub const fn after_idle(current: Mood, idle_secs: u64, mode: Mode) -> Mood {
    if idle_secs >= SULKY_AFTER_SECS {
        match mode {
            Mode::Home => Mood::Sulky,
            Mode::Forever => Mood::Sleepy,
        }
    } else if idle_secs >= SLEEPY_AFTER_SECS {
        Mood::Sleepy
    } else if idle_secs >= SETTLE_AFTER_SECS {
        Mood::Content
    } else {
        current
    }
}
