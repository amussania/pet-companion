//! The pet brain: a state machine from (state, input, seed) to a behaviour.
//!
//! Pure: no wall clock, no system random source, no I/O. Time comes in through `Input`, and a
//! clock that moves backwards counts as no time passing. Every output goes through the rules
//! crate's Forever-mode choke point (rule 7) and the mood through `shape_mood`.

use crate::input::{Event, Input, Interaction};
use crate::mood::after_idle;
use crate::rng::SeededRng;
use crate::select::{self, IdleContext};
use crate::state::BrainState;
use crate::tuning::{
    GRUMBLE_HOLD_SECS, GRUMBLE_TAPS, HELD_AT_MOST_SECS, MORNING_START_MINUTE, PECKISH_AFTER_SECS,
    SURPRISE_GAP_SECS, SURPRISE_ONE_IN, TAP_GAP_SECS, awake_all_day_routine,
};
use pet_model::{
    Away, AwayKind, Behaviour, LocalDay, LocalMinute, Mode, Mood, Routine, Species, Timestamp,
    Traits,
};
use rules::forever::{shape_behaviour, shape_mood};

/// One pet's brain. Built with an explicit mode (X-04).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Brain {
    mode: Mode,
    traits: Traits,
    species: Species,
    routine: Routine,
    do_not_disturb: bool,
    mood: Mood,
    clock: Timestamp,
    last_interaction: Timestamp,
    last_fed: Timestamp,
    hello_day: Option<LocalDay>,
    away: Option<Away>,
    last_tap: Timestamp,
    taps: u8,
    grumbled_at: Option<Timestamp>,
    held_since: Option<Timestamp>,
    last_surprise: Timestamp,
    feeding: bool,
    rng: SeededRng,
}

/// A rest or pause as seen at `now`. If it seems to start later, the clock was ahead when it was
/// chosen: it starts now and keeps its full length (F-33).
fn started_by(away: Away, now: Timestamp) -> Away {
    let ahead = away.since.0.saturating_sub(now.0).max(0);
    Away {
        since: Timestamp(away.since.0.saturating_sub(ahead)),
        until: away.until.map(|t| Timestamp(t.0.saturating_sub(ahead))),
        ..away
    }
}

impl Brain {
    /// A new brain for a pet just met at `now`: happy, in the given mode, with a seeded source.
    /// It has no bedtime until a routine is set with `with_routine`.
    pub fn new(mode: Mode, traits: Traits, now: Timestamp, seed: u64) -> Self {
        Self {
            mode,
            traits,
            species: Species::Dog,
            routine: awake_all_day_routine(),
            do_not_disturb: false,
            mood: Mood::Happy,
            clock: now,
            last_interaction: now,
            last_fed: now,
            hello_day: None,
            away: None,
            last_tap: now,
            taps: 0,
            grumbled_at: None,
            held_since: None,
            last_surprise: now,
            feeding: true,
            rng: SeededRng::new(seed),
        }
    }

    /// Rebuilds a brain from its saved state at `now`. Times saved by a clock that was ahead
    /// are pulled back to `now`, and the mood is one the mode allows (rule 7).
    pub fn restore(
        mode: Mode,
        traits: Traits,
        state: BrainState,
        now: Timestamp,
        seed: u64,
    ) -> Self {
        let mut brain = Self::new(mode, traits, now, seed);
        brain.mood = shape_mood(state.mood, mode);
        brain.last_interaction = state.last_interaction.min(now);
        brain.last_fed = state.last_fed.min(now);
        brain.hello_day = state.hello_day;
        brain.away = state.away.map(|a| started_by(a, now));
        brain
    }

    /// Sets the species, which only decides whether petting ends in a purr or a wag (F-14).
    #[must_use]
    pub fn with_species(mut self, species: Species) -> Self {
        self.species = species;
        self
    }

    /// Sets the person's routine: dinner time and bedtime.
    #[must_use]
    pub fn with_routine(mut self, routine: Routine) -> Self {
        self.routine = routine;
        self
    }

    /// Turns the bowl cues on or off (F-13). Off, the pet is never peckish and never sits by its
    /// bowl; a treat is still welcome.
    pub fn set_feeding(&mut self, on: bool) {
        self.feeding = on;
    }

    /// Catches up with the time without anything happening: a rest or pause whose time is up
    /// ends (F-33). Used when the app looks at the pet before any event.
    pub fn settle(&mut self, now: Timestamp) {
        let now = self.advance(now);
        self.end_expired(now);
    }

    /// Changes the routine of a running brain, from settings.
    pub fn set_routine(&mut self, routine: Routine) {
        self.routine = routine;
    }

    /// Tells the brain whether the device is on do not disturb. While it is, an idle pet only
    /// sits or naps: no roaming, no surprises (F-16).
    pub fn set_do_not_disturb(&mut self, on: bool) {
        self.do_not_disturb = on;
    }

    /// The state to keep on the device.
    pub fn state(&self) -> BrainState {
        BrainState {
            mood: self.mood,
            last_interaction: self.last_interaction,
            last_fed: self.last_fed,
            hello_day: self.hello_day,
            away: self.away,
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

    /// The rest or pause in progress, if any (F-33).
    pub fn away(&self) -> Option<Away> {
        self.away
    }

    /// Whether the pet would like a snack. A cue only: it changes no mood and harms nothing,
    /// however long it lasts (F-13, rule 1). Never while the pet rests.
    pub fn is_peckish(&self) -> bool {
        self.feeding
            && self.away.is_none()
            && self.clock.seconds_since(self.last_fed) >= PECKISH_AFTER_SECS
    }

    /// Starts a rest or pause (F-33). Nothing about the pet changes until it ends.
    pub fn begin_away(&mut self, kind: AwayKind, now: Timestamp, until: Option<Timestamp>) {
        let now = self.advance(now);
        self.end_expired(now);
        // Going from rest to pause keeps the first start, so none of the time away is counted.
        let since = self.away.map_or(now, |a| a.since);
        self.held_since = None;
        self.grumbled_at = None;
        self.taps = 0;
        self.away = Some(Away { kind, since, until });
    }

    /// Ends a rest or pause (F-33). The time away is not counted: the pet is no more peckish
    /// than before, and never sleepy or sulky about it (rule 1).
    pub fn end_away(&mut self, now: Timestamp) {
        let now = self.advance(now);
        let Some(away) = self.away.take() else {
            return;
        };
        let before = away.since.seconds_since(self.last_fed);
        let before = i64::try_from(before).unwrap_or(i64::MAX);
        self.last_fed = Timestamp(now.0.saturating_sub(before));
        self.last_interaction = now;
        self.last_surprise = now;
        self.mood = match self.mood {
            Mood::Sulky | Mood::Sleepy => Mood::Content,
            Mood::Happy | Mood::Content | Mood::Playful => self.mood,
        };
    }

    /// Advances the brain by one input and returns the behaviour to play (rules 1 and 7).
    ///
    /// Neglect can only make the pet sleepy, or in Home mode a little sulky; the person
    /// returning, any interaction or a tap makes it happy again at once (rule 1). While the pet
    /// rests or is paused nothing changes and it simply sleeps (F-33). The returned behaviour is
    /// always allowed in the brain's mode (rule 7).
    pub fn step(&mut self, input: Input) -> Behaviour {
        let now = self.advance(input.now);
        self.end_expired(now);
        if self.away.is_some() {
            return shape_behaviour(Behaviour::SleepCurled, self.mode);
        }
        if input.event != Event::Tick {
            self.held_since = None;
        }
        let raw = match input.event {
            Event::Tick => self.idle(now, input.local_minute),
            Event::Interaction(kind) => self.interact(kind, now, input),
            Event::Tap => self.tap(now),
            Event::PersonReturned => {
                if self.greet(now) {
                    Behaviour::HappyWiggle
                } else {
                    Behaviour::Wag
                }
            }
            Event::Unlocked(day) => self.unlocked(day, now, input.local_minute),
            Event::PickedUp => {
                self.greet(now);
                self.held_since = Some(now);
                Behaviour::HeldUp
            }
            Event::Dropped => {
                self.greet(now);
                Behaviour::ShakeOff
            }
            Event::BallThrown => {
                self.greet(now);
                Behaviour::ChaseBall
            }
            Event::BallReached => Behaviour::BringBall,
            Event::NudgeDone => {
                self.greet(now);
                Behaviour::HappySpin
            }
        };
        self.mood = shape_mood(self.mood, self.mode);
        shape_behaviour(raw, self.mode)
    }

    /// Moves the brain's clock to `now`. If the device's clock was ahead and has been put right,
    /// everything that happened "later than now" counts as happening now: no time has passed,
    /// and time runs on normally from here.
    fn advance(&mut self, now: Timestamp) -> Timestamp {
        if now < self.clock {
            for t in [
                &mut self.last_interaction,
                &mut self.last_fed,
                &mut self.last_tap,
                &mut self.last_surprise,
            ] {
                *t = (*t).min(now);
            }
            self.grumbled_at = self.grumbled_at.map(|t| t.min(now));
            self.held_since = self.held_since.map(|t| t.min(now));
            self.away = self.away.map(|a| started_by(a, now));
        }
        self.clock = now;
        now
    }

    /// Ends a rest or pause whose chosen time is up.
    fn end_expired(&mut self, now: Timestamp) {
        if self
            .away
            .and_then(|a| a.until)
            .is_some_and(|until| until <= now)
        {
            self.end_away(now);
        }
    }

    fn in_sleep(&self, minute: LocalMinute) -> bool {
        self.routine.sleep.is_some_and(|s| s.contains(minute))
    }

    /// Time passed with nothing from the person.
    fn idle(&mut self, now: Timestamp, minute: LocalMinute) -> Behaviour {
        let idle_secs = now.seconds_since(self.last_interaction);
        self.mood = after_idle(self.mood, idle_secs, self.mode);
        if let Some(since) = self.held_since {
            if now.seconds_since(since) <= HELD_AT_MOST_SECS {
                return Behaviour::HeldUp;
            }
            self.held_since = None;
        }
        if let Some(at) = self.grumbled_at {
            if now.seconds_since(at) <= GRUMBLE_HOLD_SECS {
                // Off to the edge with its back turned. Forever mode just sits (rule 7).
                return Behaviour::SulkyTurnAway;
            }
            self.grumbled_at = None;
        }
        let ctx = IdleContext {
            traits: self.traits,
            minute,
            routine: self.routine,
            idle_secs,
            peckish: self.is_peckish(),
        };
        if self.in_sleep(minute) {
            return select::at_night(&ctx);
        }
        if self.do_not_disturb {
            return select::quiet(self.mood, &ctx, &mut self.rng);
        }
        if self.surprise_due(now) {
            self.last_surprise = now;
            return select::surprise(self.traits, &mut self.rng);
        }
        select::idle(self.mood, &ctx, &mut self.rng)
    }

    /// Little surprises (F-18): now and then, only while awake, at an unplanned moment.
    fn surprise_due(&mut self, now: Timestamp) -> bool {
        matches!(self.mood, Mood::Happy | Mood::Content | Mood::Playful)
            && now.seconds_since(self.last_surprise) >= SURPRISE_GAP_SECS
            && self.rng.below(SURPRISE_ONE_IN) == 0
    }

    /// The device was unlocked. The first time each morning is the morning hello (F-12); in the
    /// night the pet stays asleep.
    fn unlocked(&mut self, day: LocalDay, now: Timestamp, minute: LocalMinute) -> Behaviour {
        let reunion = self.greet(now);
        if self.in_sleep(minute) {
            return Behaviour::SleepCurled;
        }
        // With a bedtime after midnight, the late evening is not yet morning.
        let morning_starts = self
            .routine
            .sleep
            .map_or(MORNING_START_MINUTE, |s| s.end.get());
        let morning_has_come = minute.get() >= morning_starts;
        if morning_has_come && self.hello_day != Some(day) {
            self.hello_day = Some(day);
            Behaviour::MorningHello
        } else if reunion {
            Behaviour::HappyWiggle
        } else {
            Behaviour::Wag
        }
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
        // A pet or a treat wins it back after the grumble, at once (F-15).
        let won_back = self.grumbled_at.take().is_some();
        let reunion = self.greet(now) || won_back;
        let peckish = self.is_peckish();
        if kind == Interaction::Feed {
            self.last_fed = now;
        }
        select::interaction(
            kind,
            reunion,
            peckish,
            self.traits,
            self.species,
            self.routine.dinner.contains(input.local_minute),
            &mut self.rng,
        )
    }

    /// A tap. The first is the pet answering to its name (F-05). Five quick taps in a row give
    /// the comic huff and turned back (F-15, rule 7).
    fn tap(&mut self, now: Timestamp) -> Behaviour {
        if self.taps > 0 && now.seconds_since(self.last_tap) > TAP_GAP_SECS {
            self.taps = 0;
        }
        self.taps = self.taps.saturating_add(1);
        self.last_tap = now;
        self.grumbled_at = None;
        let reunion = self.greet(now);
        if self.taps >= GRUMBLE_TAPS {
            self.taps = 0;
            self.grumbled_at = Some(now);
            return Behaviour::ComicHuff;
        }
        if reunion {
            return Behaviour::HappyWiggle;
        }
        if self.taps == 1 {
            return select::answers_to_name(self.traits);
        }
        Behaviour::EarPerk
    }
}
