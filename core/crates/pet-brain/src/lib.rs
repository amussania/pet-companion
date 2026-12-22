//! The pet brain (CLAUDE.md s3): mood and behaviour state machine, and the quirk quiz mapping.
//!
//! - `Brain::step` turns an input (event, UTC time, local minute) into a behaviour name for the
//!   shell's Rive state machine. Shells hold no pet logic; they ask the brain.
//! - Rule 1: neglect only leads to sleepy, or a little sulky in Home mode, and any interaction
//!   makes the pet happy again.
//! - Rule 7 and X-04: every output passes `rules::forever::shape_behaviour` for the brain's mode.
//! - F-02: `quiz::traits_from_quiz` maps quiz answers to traits, which weight the choices.
//!
//! - `reminders`, `meeting` and `spots` hold the M4 choices around the state machine: which
//!   reminder is due (F-20), the first meeting (F-01) and where things happen (F-06).

mod brain;
pub mod cues;
mod input;
pub mod meeting;
mod mood;
pub mod quiz;
pub mod reminders;
mod rng;
mod select;
pub mod spots;
mod state;
pub mod tuning;

pub use brain::Brain;
pub use input::{Event, Input, Interaction};
pub use mood::after_idle;
pub use rng::SeededRng;
pub use select::in_dinner_window;
pub use state::BrainState;
