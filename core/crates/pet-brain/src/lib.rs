//! The pet brain (CLAUDE.md s3): mood and behaviour state machine, and the quirk quiz mapping.
//!
//! - `Brain::step` turns an input (event, UTC time, local minute) into a behaviour name for the
//!   shell's Rive state machine. Shells hold no pet logic; they ask the brain.
//! - Rule 1: neglect only leads to sleepy, or a little sulky in Home mode, and any interaction
//!   makes the pet happy again.
//! - Rule 7 and X-04: every output passes `rules::forever::shape_behaviour` for the brain's mode.
//! - F-02: `quiz::traits_from_quiz` maps quiz answers to traits, which weight the choices.
//!
//! Feeding cues, bedtime, surprises and reminders are built on this in M4.

mod brain;
mod input;
mod mood;
pub mod quiz;
mod rng;
mod select;
pub mod tuning;

pub use brain::Brain;
pub use input::{Event, Input, Interaction};
pub use mood::after_idle;
pub use rng::SeededRng;
pub use select::in_dinner_window;
