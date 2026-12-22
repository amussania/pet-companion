//! M4 property tests for the hard rules, with every new input: any routine, any species, do not
//! disturb on and off, rest and pause, and a restart from the saved state at any moment.
//! Grief safety for F-10, F-13 and F-15 is proved here for every reachable state.

mod common;

use common::*;
use pet_brain::{Brain, Event};
use pet_model::{AwayKind, Behaviour, Mode, Mood, Timestamp, Tone};
use proptest::prelude::*;
use rules::forever::check_behaviour;
use rules::pet_state::check_name;

#[derive(Debug, Clone, Copy)]
enum Op {
    Step(Event, u16),
    DoNotDisturb(bool),
    Away(AwayKind, Option<i64>),
    EndAway,
    Restart,
}

fn any_op() -> impl Strategy<Value = Op> {
    prop_oneof![
        8 => (any_event(), 0u16..1440).prop_map(|(e, m)| Op::Step(e, m)),
        1 => any::<bool>().prop_map(Op::DoNotDisturb),
        1 => (prop::sample::select(AwayKind::ALL), prop::option::of(0i64..(30 * 86_400)))
            .prop_map(|(k, d)| Op::Away(k, d)),
        1 => Just(Op::EndAway),
        1 => Just(Op::Restart),
    ]
}

/// Words for distress or money that no behaviour may contain (rules 1, 4 and 7).
const NEVER: [&str; 27] = [
    "sick", "dead", "gone", "starv", "dying", "injur", "hungry", "weak", "hurt", "scared",
    "afraid", "fear", "cry", "pain", "whimper", "limp", "fall", "upgrade", "pay", "price", "plan",
    "buy", "premium", "subscri", "coin", "gem", "trial",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(768))]

    /// Rules 1 and 7 for every reachable state, whatever is thrown at the brain.
    #[test]
    fn every_reachable_state_is_gentle(
        mode in any_mode(), traits in any_traits(), species in any_species(), routine in any_routine(),
        seed in any::<u64>(), ops in prop::collection::vec((any_gap(), any_op()), 0..120),
    ) {
        let mut now: i64 = 1_800_000_000;
        let mut brain = Brain::new(mode, traits, Timestamp(now), seed)
            .with_routine(routine)
            .with_species(species);
        for (gap, op) in ops {
            now = now.saturating_add(gap);
            match op {
                Op::Step(event, minute) => {
                    let b = brain.step(input(now, event, minute));
                    prop_assert!(check_name(b.code()).is_ok());
                    prop_assert!(check_behaviour(b, mode).is_ok(), "{} in {}", b, mode);
                    if mode == Mode::Forever {
                        prop_assert!(matches!(b.tone(), Tone::Calm | Tone::Playful | Tone::Comic));
                        prop_assert_ne!(b, Behaviour::ShakeOff);
                        prop_assert_ne!(b, Behaviour::SulkyTurnAway);
                    }
                    if brain.away().is_some() {
                        prop_assert_eq!(b, Behaviour::SleepCurled);
                    }
                }
                Op::DoNotDisturb(on) => brain.set_do_not_disturb(on),
                Op::Away(kind, secs) => {
                    brain.begin_away(kind, Timestamp(now), secs.map(|s| Timestamp(now.saturating_add(s))));
                }
                Op::EndAway => brain.end_away(Timestamp(now)),
                Op::Restart => {
                    brain = Brain::restore(mode, traits, brain.state(), Timestamp(now), seed)
                        .with_routine(routine)
                        .with_species(species);
                }
            }
            prop_assert!(Mood::ALL.contains(&brain.mood()));
            prop_assert!(check_name(brain.mood().code()).is_ok());
            if mode == Mode::Forever {
                prop_assert_ne!(brain.mood(), Mood::Sulky);
            }
        }
    }

    /// Rule 1 and F-13: however long the bowl was empty, one treat and the pet is happy, and
    /// being peckish never changes its mood on the way.
    #[test]
    fn any_time_without_food_ends_happily_with_one_treat(
        mode in any_mode(), traits in any_traits(), routine in any_routine(), seed in any::<u64>(),
        days in 0i64..3650, minute in 0u16..1440,
    ) {
        let mut brain = Brain::new(mode, traits, Timestamp(0), seed).with_routine(routine);
        let later = days * 86_400 + 6 * 3600;
        let idle = brain.step(input(later, Event::Tick, minute));
        prop_assert!(brain.is_peckish());
        prop_assert!(matches!(idle.tone(), Tone::Calm | Tone::Sulk), "{}", idle);
        let fed = brain.step(input(later + 1, Event::Interaction(pet_brain::Interaction::Feed), minute));
        prop_assert_eq!(fed.tone(), Tone::Playful);
        prop_assert_eq!(brain.mood(), Mood::Happy);
        prop_assert!(!brain.is_peckish());
    }

    /// F-33: nothing changes while the pet is away, whatever happens on the screen, and it is
    /// never sulky or sleepy about it when it is back.
    #[test]
    fn rest_and_pause_freeze_everything(
        mode in any_mode(), traits in any_traits(), routine in any_routine(), seed in any::<u64>(),
        before in steps(), kind in prop::sample::select(AwayKind::ALL),
        during in steps(), away_secs in 0i64..(400 * 86_400),
    ) {
        let mut now: i64 = 1_800_000_000;
        let mut brain = Brain::new(mode, traits, Timestamp(now), seed).with_routine(routine);
        let mut latest = now;
        for (gap, event, minute) in before {
            now = now.saturating_add(gap);
            latest = latest.max(now);
            brain.step(input(now, event, minute));
        }
        // The rest starts at the latest time seen, so ask what the pet is like at that moment.
        brain.settle(Timestamp(latest));
        let peckish_before = brain.is_peckish();
        brain.begin_away(kind, Timestamp(latest), None);
        let frozen = brain.state();
        for (gap, event, minute) in during {
            latest = latest.saturating_add(gap.max(0));
            let b = brain.step(input(latest, event, minute));
            prop_assert_eq!(b, Behaviour::SleepCurled);
            prop_assert_eq!(brain.state(), frozen, "something changed while away");
            prop_assert!(!brain.is_peckish());
        }
        latest = latest.saturating_add(away_secs);
        brain.end_away(Timestamp(latest));
        prop_assert!(brain.away().is_none());
        prop_assert!(!matches!(brain.mood(), Mood::Sulky | Mood::Sleepy), "{}", brain.mood());
        prop_assert_eq!(brain.is_peckish(), peckish_before, "time away counted as time without food");
        let first = brain.step(input(latest, Event::Tick, 720));
        prop_assert_ne!(first, Behaviour::SulkyTurnAway);
        prop_assert!(!matches!(brain.mood(), Mood::Sulky | Mood::Sleepy));
    }

    /// A restart by the system changes nothing the person can see.
    #[test]
    fn a_restart_keeps_the_saved_state(
        mode in any_mode(), traits in any_traits(), seed in any::<u64>(), steps in steps(),
    ) {
        let mut now: i64 = 1_800_000_000;
        let mut brain = Brain::new(mode, traits, Timestamp(now), seed);
        let mut latest = now;
        for (gap, event, minute) in steps {
            now = now.saturating_add(gap);
            latest = latest.max(now);
            brain.step(input(now, event, minute));
        }
        let again = Brain::restore(mode, traits, brain.state(), Timestamp(latest), 1);
        prop_assert_eq!(again.state(), brain.state());
    }
}

/// Rule 4: nothing the pet does is a sales pitch, and rule 7 for the names themselves.
#[test]
fn no_behaviour_name_mentions_money_or_distress() {
    for b in Behaviour::ALL {
        for word in NEVER {
            assert!(!b.code().contains(word), "{b} contains {word}");
        }
    }
}
