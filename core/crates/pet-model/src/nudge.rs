//! Nudges: small care reminders carried by the pet. Scheduling, caps and quiet hours are M4/M5.
//!
//! A nudge holds a kind, never inline text from the app: what the pet shows is looked up in
//! docs/copy/ (CLAUDE.md s6). A family note's own words are the sender's, not the app's.

use crate::ids::{MemberId, NudgeId, PetId};
use crate::time::Timestamp;

crate::named_enum! {
    /// What the nudge asks the person to do.
    pub enum NudgeKind {
        /// Drink some water.
        Water => "water",
        /// Take a stretch break.
        Stretch => "stretch",
        /// Time for bed.
        Bedtime => "bedtime",
        /// A free-text note from a family member.
        FamilyNote => "family_note",
    }
}

/// Who started the nudge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NudgeSource {
    /// The pet's own reminder (F-20). Capped at 2 a day by the rules (rule 3, built in M4).
    Pet,
    /// A family member (F-23, built in M5).
    Family(MemberId),
}

/// A nudge for one pet's person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nudge {
    /// The nudge's identifier.
    pub id: NudgeId,
    /// The pet that carries it.
    pub pet_id: PetId,
    /// Who started it.
    pub source: NudgeSource,
    /// What it asks.
    pub kind: NudgeKind,
    /// The sender's own words, for a family note only.
    pub note: Option<String>,
    /// When it was created, in UTC.
    pub created_at: Timestamp,
}
