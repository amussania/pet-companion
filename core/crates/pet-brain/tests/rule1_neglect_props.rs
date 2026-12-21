//! Rule 1 property tests: the pet never reaches a state of illness, injury, starvation, running
//! away or death. Long neglect only leads to sleepy (or sulky in Home mode), and one interaction
//! from any reachable state makes it happy again.

mod common;

use common::*;
use pet_brain::{Brain, Event, Interaction};
use pet_model::{Behaviour, Mode, Mood, Timestamp};
use proptest::prelude::*;
use rules::pet_state::check_name;

/// Words that must never appear in any reachable mood or behaviour (rule 1). Also checked
/// against the rules crate's full list through `check_name`.
const NEVER: [&str; 8] = [
    "sick", "dead", "gone", "starving", "dying", "injured", "runaway", "hungry",
];

fn assert_clean(mood: Mood, behaviour: Behaviour) -> Result<(), TestCaseError> {
    for name in [mood.code(), behaviour.code()] {
        prop_assert!(check_name(name).is_ok(), "forbidden name reached: {name}");
        for word in NEVER {
            prop_assert!(!name.contains(word), "{name} contains {word}");
        }
    }
    prop_assert!(Mood::ALL.contains(&mood));
    prop_assert!(Behaviour::ALL.contains(&behaviour));
    Ok(())
}

/// Runs `steps` from a fresh brain and returns it with the latest time it has seen (the brain
/// ignores a clock that moves backwards, so later steps must start from the furthest point).
fn run(
    mode: Mode,
    traits: pet_model::Traits,
    seed: u64,
    steps: &[(i64, Event, u16)],
) -> (Brain, i64) {
    let mut now: i64 = 1_800_000_000;
    let mut latest = now;
    let mut brain = Brain::new(mode, traits, Timestamp(now), seed);
    for &(gap, event, minute) in steps {
        now = now.saturating_add(gap);
        latest = latest.max(now);
        brain.step(input(now, event, minute));
    }
    (brain, latest)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn every_reachable_state_is_clean(mode in any_mode(), traits in any_traits(), seed in any::<u64>(), steps in steps()) {
        let mut now: i64 = 1_800_000_000;
        let mut brain = Brain::new(mode, traits, Timestamp(now), seed);
        for (gap, event, minute) in steps {
            now = now.saturating_add(gap);
            let b = brain.step(input(now, event, minute));
            assert_clean(brain.mood(), b)?;
        }
    }

    #[test]
    fn long_neglect_only_leads_to_sleepy_or_sulky(
        mode in any_mode(), traits in any_traits(), seed in any::<u64>(), steps in steps(),
        away_days in 1i64..3650, ticks in 1usize..40, minute in 0u16..1440,
    ) {
        let (mut brain, mut now) = run(mode, traits, seed, &steps);
        // The person leaves; only time passes, in uneven chunks, for a day up to ten years.
        let chunk = (away_days * 86_400) / ticks as i64;
        for _ in 0..ticks {
            now = now.saturating_add(chunk.max(86_400));
            let b = brain.step(input(now, Event::Tick, minute));
            assert_clean(brain.mood(), b)?;
            match mode {
                Mode::Home => prop_assert!(matches!(brain.mood(), Mood::Sleepy | Mood::Sulky), "{}", brain.mood()),
                Mode::Forever => prop_assert_eq!(brain.mood(), Mood::Sleepy),
            }
            prop_assert!(
                matches!(b, Behaviour::Nap | Behaviour::NapInFavouriteSpot | Behaviour::Yawn | Behaviour::Stretch | Behaviour::SulkyTurnAway | Behaviour::IdleSit),
                "neglect produced {}", b
            );
        }
    }

    #[test]
    fn one_interaction_from_any_reachable_state_makes_it_happy(
        mode in any_mode(), traits in any_traits(), seed in any::<u64>(), steps in steps(),
        gap in any_gap(), minute in 0u16..1440,
        event in prop_oneof![Just(Event::Tap), Just(Event::PersonReturned), prop::sample::select(Interaction::ALL).prop_map(Event::Interaction)],
    ) {
        let (mut brain, now) = run(mode, traits, seed, &steps);
        let b = brain.step(input(now.saturating_add(gap), event, minute));
        prop_assert_eq!(brain.mood(), Mood::Happy);
        prop_assert!(!matches!(b, Behaviour::SulkyTurnAway | Behaviour::Nap | Behaviour::NapInFavouriteSpot), "greeted with {}", b);
    }
}

#[test]
fn returning_after_a_long_absence_is_a_happy_greeting_without_any_touch() {
    for mode in Mode::ALL {
        let mut brain = Brain::new(*mode, pet_model::Traits::NEUTRAL, Timestamp(0), 9);
        // A week away; the app wakes up and ticks before the person does anything.
        brain.step(input(7 * 86_400, Event::Tick, 600));
        assert_ne!(brain.mood(), Mood::Happy);
        let b = brain.step(input(7 * 86_400 + 1, Event::PersonReturned, 600));
        assert_eq!(brain.mood(), Mood::Happy);
        assert_eq!(b, Behaviour::HappyWiggle);
        // The next idle moment stays happy, not sleepy or sulky.
        let next = brain.step(input(7 * 86_400 + 60, Event::Tick, 600));
        assert_eq!(brain.mood(), Mood::Happy);
        assert_ne!(next, Behaviour::SulkyTurnAway);
    }
}

#[test]
fn a_backwards_clock_counts_as_no_time() {
    let mut brain = Brain::new(
        Mode::Home,
        pet_model::Traits::NEUTRAL,
        Timestamp(1_000_000),
        7,
    );
    brain.step(input(1_000_000 + 40 * 3600, Event::Tick, 600));
    assert_eq!(brain.mood(), Mood::Sulky);
    brain.step(input(
        1_000_000 + 40 * 3600,
        Event::Interaction(Interaction::Pet),
        600,
    ));
    assert_eq!(brain.mood(), Mood::Happy);
    // The clock jumps back a whole year: no idle time is counted.
    brain.step(input(1_000_000 - 365 * 86_400, Event::Tick, 600));
    assert_eq!(brain.mood(), Mood::Happy);
}

#[test]
fn extreme_timestamps_do_not_panic() {
    for start in [i64::MIN, -1, 0, i64::MAX] {
        let mut brain = Brain::new(Mode::Home, pet_model::Traits::NEUTRAL, Timestamp(start), 1);
        for now in [i64::MIN, 0, i64::MAX] {
            brain.step(input(now, Event::Tick, 0));
            brain.step(input(now, Event::Tap, 0));
        }
    }
}
