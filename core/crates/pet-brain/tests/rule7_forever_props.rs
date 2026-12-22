//! Rule 7 property tests: in Forever mode the brain never outputs a behaviour that Forever does
//! not allow (no sulk, no startle; nothing hurt, scared or in distress exists at all), never
//! holds a sulky mood, and the five-tap grumble is the comic huff.

mod common;

use common::*;
use pet_brain::{Brain, Event, Interaction};
use pet_model::{Behaviour, Level, Mode, Mood, SleepSpot, Timestamp, Tone, Toy, Traits};
use proptest::prelude::*;
use rules::forever::check_behaviour;

/// Words for distress that no Forever output may contain (rule 7).
const NEVER_IN_FOREVER: [&str; 9] = [
    "hurt", "scared", "afraid", "fear", "cry", "pain", "sulk", "dash", "whimper",
];

fn assert_forever_safe(mood: Mood, b: Behaviour) -> Result<(), TestCaseError> {
    prop_assert!(
        check_behaviour(b, Mode::Forever).is_ok(),
        "{} not allowed in Forever",
        b
    );
    prop_assert!(
        matches!(b.tone(), Tone::Calm | Tone::Playful | Tone::Comic),
        "{} has tone {}",
        b,
        b.tone()
    );
    prop_assert_ne!(mood, Mood::Sulky);
    for word in NEVER_IN_FOREVER {
        prop_assert!(!b.code().contains(word), "{} contains {}", b, word);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    #[test]
    fn forever_outputs_are_always_gentle(traits in any_traits(), seed in any::<u64>(), steps in steps()) {
        let mut now: i64 = 1_800_000_000;
        let mut brain = Brain::new(Mode::Forever, traits, Timestamp(now), seed);
        for (gap, event, minute) in steps {
            now = now.saturating_add(gap);
            let b = brain.step(input(now, event, minute));
            assert_forever_safe(brain.mood(), b)?;
        }
    }

    #[test]
    fn five_quick_taps_give_the_comic_huff(traits in any_traits(), seed in any::<u64>(), mode in any_mode()) {
        let mut brain = Brain::new(mode, traits, Timestamp(5_000), seed);
        let mut last = Behaviour::IdleSit;
        for i in 0..5 {
            last = brain.step(input(5_000 + i, Event::Tap, 600));
        }
        prop_assert_eq!(last, Behaviour::ComicHuff);
        prop_assert_eq!(last.tone(), Tone::Comic);
        prop_assert_eq!(brain.mood(), Mood::Happy);
    }
}

/// Every combination of traits (2,592 of them), every event, at every hour, several seeds.
#[test]
fn exhaustive_traits_and_events_in_forever() {
    let toys: Vec<Option<Toy>> = std::iter::once(None)
        .chain(Toy::ALL.iter().copied().map(Some))
        .collect();
    let events: Vec<Event> = [Event::Tick, Event::Tap, Event::PersonReturned]
        .into_iter()
        .chain(Interaction::ALL.iter().copied().map(Event::Interaction))
        .chain(M4_EVENTS)
        .chain([Event::Unlocked(pet_model::LocalDay(20_000))])
        .collect();
    let mut checked = 0u32;
    for &energy in Level::ALL {
        for &affection in Level::ALL {
            for &sleep_spot in SleepSpot::ALL {
                for &favourite_toy in &toys {
                    for flags in 0u8..8 {
                        let traits = Traits {
                            energy,
                            affection,
                            sleep_spot,
                            favourite_toy,
                            head_tilt: flags & 1 != 0,
                            whistle_reaction: flags & 2 != 0,
                            zoomies_after_dinner: flags & 4 != 0,
                        };
                        for seed in 0..3u64 {
                            let mut now = 1_800_000_000i64;
                            let mut brain = Brain::new(Mode::Forever, traits, Timestamp(now), seed);
                            for hour in (0..24u16).step_by(3) {
                                for &event in &events {
                                    // Alternate short and very long gaps so every mood is visited.
                                    now += if hour % 2 == 0 { 60 } else { 2 * 86_400 };
                                    let b = brain.step(input(now, event, hour * 60));
                                    assert!(
                                        check_behaviour(b, Mode::Forever).is_ok(),
                                        "{b} for {traits:?}"
                                    );
                                    assert_ne!(brain.mood(), Mood::Sulky);
                                    checked += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 100_000);
}

#[test]
fn whistle_quirk_is_curiosity_in_forever_and_a_dash_at_home() {
    let traits = Traits {
        whistle_reaction: true,
        ..Traits::NEUTRAL
    };
    let mut seen_home = false;
    for seed in 0..200 {
        for mode in Mode::ALL {
            let mut brain = Brain::new(*mode, traits, Timestamp(0), seed);
            // Content mood (idle 1 hour) offers the whistle surprise.
            let b = brain.step(input(3600, Event::Tick, 600));
            if *mode == Mode::Forever {
                assert_ne!(b, Behaviour::WhistleDash);
            } else if b == Behaviour::WhistleDash {
                seen_home = true;
            }
        }
    }
    assert!(seen_home, "Home mode never showed the whistle dash");
}
