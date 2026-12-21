//! The pet brain: a state machine from (state, input, seed) to a behaviour.
//!
//! Pure: no wall clock, no system random source, no I/O. Time comes in through `Input`, and a
//! clock that moves backwards counts as no time passing. Every output goes through the rules
//! crate's Forever-mode choke point (rule 7) and the mood through `shape_mood`.

use crate::input::{Event, Input, Interaction};
use crate::mood::after_idle;
use crate::rng::SeededRng;
use crate::select;
use crate::tuning::{GRUMBLE_TAPS, TAP_GAP_SECS};
use pet_model::{Behaviour, Mode, Mood, Timestamp, Traits};
use rules::forever::{shape_behaviour, shape_mood};

/// One pet's brain. Built with an explicit mode (X-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brain {
    mode: Mode,
    traits: Traits,
    mood: Mood,
    clock: Timestamp,
    last_interaction: Timestamp,
    last_tap: Timestamp,
    taps: u8,
    rng: SeededRng,
}

impl Brain {
    /// A new brain for a pet just met at `now`: happy, in the given mode, with a seeded source.
    pub fn new(mode: Mode, traits: Traits, now: Timestamp, seed: u64) -> Self {
        Self {
            mode,
            traits,
            mood: Mood::Happy,
            clock: now,
            last_interaction: now,
            last_tap: now,
            taps: 0,
            rng: SeededRng::new(seed),
        }
    }

    /// Home or Forever (X-04).
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The current mood. Never sulky in Forever mode (rule 7).
    pub fn mood(&self) -> Mood {
        self.mood
    }

    /// The traits this brain was built with.
    pub fn traits(&self) -> Traits {
        self.traits
    }

    /// Advances the brain by one input and returns the behaviour to play (rules 1 and 7).
    ///
    /// Neglect can only make the pet sleepy, or in Home mode a little sulky; the person
    /// returning, any interaction or a tap makes it happy again at once (rule 1). The returned behaviour is always allowed
    /// in the brain's mode (rule 7).
    pub fn step(&mut self, input: Input) -> Behaviour {
        let now = if input.now > self.clock {
            input.now
        } else {
            self.clock
        };
        self.clock = now;
        let raw = match input.event {
            Event::Tick => {
                let idle_secs = now.seconds_since(self.last_interaction);
                self.mood = after_idle(self.mood, idle_secs, self.mode);
                select::idle(self.mood, self.traits, input.local_minute, &mut self.rng)
            }
            Event::Interaction(kind) => self.interact(kind, now, input),
            Event::Tap => self.tap(now),
            Event::PersonReturned => {
                if self.greet(now) {
                    Behaviour::HappyWiggle
                } else {
                    Behaviour::Wag
                }
            }
        };
        self.mood = shape_mood(self.mood, self.mode);
        shape_behaviour(raw, self.mode)
    }

    /// Marks the person as present. Returns true if the pet was sleepy or sulky (a reunion).
    fn greet(&mut self, now: Timestamp) -> bool {
        let reunion = matches!(self.mood, Mood::Sleepy | Mood::Sulky);
        self.mood = Mood::Happy;
        self.last_interaction = now;
        reunion
    }

    fn interact(&mut self, kind: Interaction, now: Timestamp, input: Input) -> Behaviour {
        self.taps = 0;
        let reunion = self.greet(now);
        select::interaction(
            kind,
            reunion,
            self.traits,
            input.local_minute,
            &mut self.rng,
        )
    }

    /// A tap. Five quick taps in a row give the comic huff and turned back (F-15, rule 7).
    fn tap(&mut self, now: Timestamp) -> Behaviour {
        if self.taps > 0 && now.seconds_since(self.last_tap) > TAP_GAP_SECS {
            self.taps = 0;
        }
        self.taps = self.taps.saturating_add(1);
        self.last_tap = now;
        let reunion = self.greet(now);
        if self.taps >= GRUMBLE_TAPS {
            self.taps = 0;
            return Behaviour::ComicHuff;
        }
        if reunion {
            return Behaviour::HappyWiggle;
        }
        Behaviour::EarPerk
    }
}
