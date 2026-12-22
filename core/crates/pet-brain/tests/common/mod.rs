//! Shared proptest strategies for the brain tests.

#![allow(dead_code)]

use pet_brain::{Event, Input, Interaction};
use pet_model::{
    Level, LocalDay, LocalMinute, Mode, Routine, SleepSpot, Species, Timestamp, Toy, Traits,
};
use proptest::prelude::*;

pub fn any_mode() -> impl Strategy<Value = Mode> {
    prop::sample::select(Mode::ALL)
}

pub fn any_traits() -> impl Strategy<Value = Traits> {
    (
        prop::sample::select(Level::ALL),
        prop::sample::select(Level::ALL),
        prop::sample::select(SleepSpot::ALL),
        prop::option::of(prop::sample::select(Toy::ALL)),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(
                energy,
                affection,
                sleep_spot,
                favourite_toy,
                head_tilt,
                whistle_reaction,
                zoomies_after_dinner,
            )| Traits {
                energy,
                affection,
                sleep_spot,
                favourite_toy,
                head_tilt,
                whistle_reaction,
                zoomies_after_dinner,
            },
        )
}

pub fn any_event() -> impl Strategy<Value = Event> {
    prop_oneof![
        3 => Just(Event::Tick),
        2 => Just(Event::Tap),
        1 => Just(Event::PersonReturned),
        2 => prop::sample::select(Interaction::ALL).prop_map(Event::Interaction),
        // M4: unlocks on any local day, pick up and drop, fetch and finished nudges.
        1 => (0i32..60_000).prop_map(|d| Event::Unlocked(LocalDay(d))),
        2 => prop::sample::select(&M4_EVENTS[..]),
    ]
}

/// The M4 events that carry no data.
pub const M4_EVENTS: [Event; 5] = [
    Event::PickedUp,
    Event::Dropped,
    Event::BallThrown,
    Event::BallReached,
    Event::NudgeDone,
];

pub fn any_species() -> impl Strategy<Value = Species> {
    prop::sample::select(Species::ALL)
}

/// Any routine a person could set, including no bedtime and windows across midnight.
pub fn any_routine() -> impl Strategy<Value = Routine> {
    let w = || (0u16..1440, 0u16..1440).prop_map(|(a, b)| pet_model::MinuteWindow::new(a, b));
    (w(), prop::option::of(w()), w()).prop_map(|(dinner, sleep, quiet)| Routine {
        dinner,
        sleep,
        quiet,
    })
}

/// Seconds to move the clock by: mostly short, sometimes days or years, sometimes backwards.
pub fn any_gap() -> impl Strategy<Value = i64> {
    prop_oneof![
        4 => 0i64..10,
        3 => 0i64..(6 * 3600),
        2 => 0i64..(90 * 86_400),
        1 => -86_400i64..0,
        // A century away. (Saturating clocks at the i64 limits are covered in extreme_timestamps_do_not_panic.)
        1 => Just(100 * 365 * 86_400),
    ]
}

pub fn steps() -> impl Strategy<Value = Vec<(i64, Event, u16)>> {
    prop::collection::vec((any_gap(), any_event(), 0u16..1440), 0..120)
}

pub fn input(now: i64, event: Event, minute: u16) -> Input {
    Input {
        now: Timestamp(now),
        local_minute: LocalMinute::new(minute),
        event,
    }
}
