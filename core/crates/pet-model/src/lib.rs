//! Plain data types for the pet core (CLAUDE.md s3 and s5): Pet, Traits, Mode, Mood,
//! Behaviour, Memory, Nudge, Plan and the quirk quiz answers.
//!
//! This crate holds no logic beyond construction and parsing. Rule 1 is enforced by what is
//! absent: no type here can represent illness, injury, starvation, weight loss, running away
//! or the end of the pet's life. Rule 2 is enforced by `DaysTogether`, which cannot go down.
//! X-04 is enforced by `Mode`, which has no default.

mod away;
mod behaviour;
mod days;
mod error;
mod ids;
mod look;
mod memory;
mod mode;
mod mood;
mod named_enum;
mod nudge;
mod pet;
mod plan;
mod quiz;
mod routine;
mod time;
mod traits;

pub use away::{Away, AwayKind};
pub use behaviour::{Behaviour, Tone};
pub use days::DaysTogether;
pub use error::{ModelError, ParseError};
pub use ids::{MemberId, MemoryId, NudgeId, PetId};
pub use look::{Place, ScreenSpot, Species, TemplateId, Treat};
pub use memory::{Memory, MemoryKind};
pub use mode::Mode;
pub use mood::Mood;
pub use nudge::{Nudge, NudgeKind, NudgeSource};
pub use pet::Pet;
pub use plan::Plan;
pub use quiz::{CuddleAnswer, EnergyAnswer, QuizAnswers};
pub use routine::Routine;
pub use time::{LocalDay, LocalMinute, MinuteWindow, Timestamp};
pub use traits::{Level, SleepSpot, Toy, Traits};
