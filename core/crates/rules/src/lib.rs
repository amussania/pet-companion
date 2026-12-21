//! CLAUDE.md section 2 hard rules as checkable code (CLAUDE.md s5: `core/crates/rules`).
//!
//! - `pet_state`: rule 1 (no state, mood or behaviour name may describe illness, injury,
//!   starvation, running away or the end of life).
//! - `days_together`: rule 2 (the count never goes down).
//! - `forever`: rule 7 (Forever mode shows only calm, playful and comic behaviours) and the
//!   single choke point every brain output passes through. Also serves X-04.
//! - `copy_guard`: X-03 (every copy file and language is scanned at build time).
//!
//! Notification caps and quiet hours (rule 3) are added with pet reminders in M4.

pub mod copy_guard;
pub mod days_together;
mod error;
pub mod forever;
pub mod pet_state;
mod word_list;

pub use error::{CopyGuardError, CopyViolation, RuleViolation};
pub use word_list::{banned_copy, forbidden_state_words, notification_only_banned};
