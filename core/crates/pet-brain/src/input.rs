//! What the shells tell the brain: an event, the time in UTC and the device's local minute.

use pet_model::{LocalDay, LocalMinute, Timestamp};

pet_model::named_enum! {
    /// A deliberate interaction from the person. Every one makes the pet happy (rule 1).
    pub enum Interaction {
        /// Petting or stroking.
        Pet => "pet",
        /// Feeding a meal or a treat.
        Feed => "feed",
        /// Starting a game.
        Play => "play",
        /// Calling the pet by name (tap on phones, voice on Windows).
        CallName => "call_name",
    }
}

/// Something that happened since the last step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Event {
    /// Time passed with nothing from the person. The pet picks an idle behaviour.
    Tick,
    /// The person did something with the pet.
    Interaction(Interaction),
    /// A single tap on the pet. Five quick taps set off the comic grumble (F-15).
    Tap,
    /// The person is back: the app came to the front or the device was unlocked. The pet is
    /// happy at once, without the person having to touch it (rule 1).
    PersonReturned,
    /// The device was unlocked, on this local day. The first of the day is the morning hello
    /// (F-12). Not counted as an interaction for days together.
    Unlocked(LocalDay),
    /// The person pressed, held and lifted the pet (F-10).
    PickedUp,
    /// The person let go. Home shakes itself off, Forever lands softly (F-10, rule 7).
    Dropped,
    /// The person threw the ball (F-17).
    BallThrown,
    /// The pet reached the ball (F-17).
    BallReached,
    /// The person finished a nudge: the pet celebrates them (F-21).
    NudgeDone,
}

/// One step of input to the brain.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Input {
    /// Now, in UTC. A value earlier than the last one seen is treated as no time passing.
    pub now: Timestamp,
    /// The minute of the day on the device, in its own time zone.
    pub local_minute: LocalMinute,
    /// What happened.
    pub event: Event,
}
