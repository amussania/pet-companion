//! F-02: quirk quiz answers map to traits deterministically, and every quiz question shows up
//! as a named behaviour.

mod common;

use common::input;
use pet_brain::quiz::traits_from_quiz;
use pet_brain::{Brain, Event, Interaction};
use pet_model::*;

#[test]
fn skipping_every_question_gives_neutral_traits() {
    assert_eq!(traits_from_quiz(&QuizAnswers::default()), Traits::NEUTRAL);
}

#[test]
fn each_answer_sets_its_trait() {
    let answers = QuizAnswers {
        energy: Some(EnergyAnswer::Bouncy),
        cuddles: Some(CuddleAnswer::Independent),
        sleeping_spot: Some(SleepSpot::SunnyWindow),
        favourite_toy: Some(Some(Toy::Sock)),
        head_tilt: Some(true),
        pressure_cooker_whistle: Some(true),
        post_dinner_zoomies: Some(true),
    };
    let t = traits_from_quiz(&answers);
    assert_eq!(t.energy, Level::High);
    assert_eq!(t.affection, Level::Low);
    assert_eq!(t.sleep_spot, SleepSpot::SunnyWindow);
    assert_eq!(t.favourite_toy, Some(Toy::Sock));
    assert!(t.head_tilt && t.whistle_reaction && t.zoomies_after_dinner);
}

#[test]
fn energy_and_cuddle_answers_map_in_order() {
    let energy: Vec<_> = EnergyAnswer::ALL
        .iter()
        .map(|a| pet_brain::quiz::energy_level(Some(*a)))
        .collect();
    assert_eq!(energy, [Level::Low, Level::Medium, Level::High]);
    let cuddles: Vec<_> = CuddleAnswer::ALL
        .iter()
        .map(|a| pet_brain::quiz::affection_level(Some(*a)))
        .collect();
    assert_eq!(cuddles, [Level::Low, Level::Medium, Level::High]);
}

#[test]
fn no_favourite_toy_is_different_from_skipped() {
    let said_none = QuizAnswers {
        favourite_toy: Some(None),
        ..Default::default()
    };
    assert_eq!(traits_from_quiz(&said_none).favourite_toy, None);
}

#[test]
fn mapping_is_deterministic_over_many_answer_sets() {
    let mut count = 0;
    for &spot in SleepSpot::ALL {
        for &toy in Toy::ALL {
            for flags in 0u8..8 {
                let a = QuizAnswers {
                    energy: Some(EnergyAnswer::Balanced),
                    cuddles: Some(CuddleAnswer::Velcro),
                    sleeping_spot: Some(spot),
                    favourite_toy: Some(Some(toy)),
                    head_tilt: Some(flags & 1 != 0),
                    pressure_cooker_whistle: Some(flags & 2 != 0),
                    post_dinner_zoomies: Some(flags & 4 != 0),
                };
                assert_eq!(traits_from_quiz(&a), traits_from_quiz(&a));
                count += 1;
            }
        }
    }
    assert_eq!(count, 6 * 5 * 8);
}

fn brain_for(answers: QuizAnswers, mode: Mode, seed: u64) -> Brain {
    Brain::new(mode, traits_from_quiz(&answers), Timestamp(0), seed)
}

#[test]
fn head_tilt_answer_gives_head_tilt_on_name() {
    let yes = QuizAnswers {
        head_tilt: Some(true),
        ..Default::default()
    };
    let no = QuizAnswers {
        head_tilt: Some(false),
        ..Default::default()
    };
    let call = Event::Interaction(Interaction::CallName);
    assert_eq!(
        brain_for(yes, Mode::Home, 1).step(input(10, call, 600)),
        Behaviour::HeadTilt
    );
    assert_eq!(
        brain_for(no, Mode::Home, 1).step(input(10, call, 600)),
        Behaviour::EarPerk
    );
}

#[test]
fn favourite_toy_answer_gives_play_with_toy() {
    let a = QuizAnswers {
        favourite_toy: Some(Some(Toy::Ball)),
        ..Default::default()
    };
    let play = Event::Interaction(Interaction::Play);
    for mode in Mode::ALL {
        assert_eq!(
            brain_for(a, *mode, 3).step(input(10, play, 600)),
            Behaviour::PlayWithToy
        );
    }
}

#[test]
fn sleeping_spot_answer_gives_nap_in_favourite_spot() {
    let a = QuizAnswers {
        sleeping_spot: Some(SleepSpot::Sofa),
        ..Default::default()
    };
    let mut seen = false;
    for seed in 0..50 {
        let mut brain = brain_for(a, Mode::Forever, seed);
        let b = brain.step(input(4 * 3600, Event::Tick, 600));
        assert_eq!(brain.mood(), Mood::Sleepy);
        assert_ne!(b, Behaviour::Nap, "a pet with a favourite spot naps there");
        seen |= b == Behaviour::NapInFavouriteSpot;
    }
    assert!(seen);
}

#[test]
fn post_dinner_zoomies_answer_gives_zoomies_after_dinner_food() {
    let a = QuizAnswers {
        post_dinner_zoomies: Some(true),
        ..Default::default()
    };
    let feed = Event::Interaction(Interaction::Feed);
    assert_eq!(
        brain_for(a, Mode::Home, 1).step(input(10, feed, 20 * 60)),
        Behaviour::Zoomies
    );
    // Breakfast is just a happy wiggle.
    assert_eq!(
        brain_for(a, Mode::Home, 1).step(input(10, feed, 8 * 60)),
        Behaviour::HappyWiggle
    );
}

#[test]
fn dinner_window_is_1930_to_2230_local() {
    // AV, 2026-12-21: 19:30 inclusive to 22:30 exclusive, device local time.
    let inside = [19 * 60 + 30, 22 * 60 + 29];
    let outside = [19 * 60 + 29, 22 * 60 + 30];
    for m in inside {
        assert!(
            pet_brain::in_dinner_window(LocalMinute::new(m)),
            "{m} is inside"
        );
    }
    for m in outside {
        assert!(
            !pet_brain::in_dinner_window(LocalMinute::new(m)),
            "{m} is outside"
        );
    }
    let a = QuizAnswers {
        post_dinner_zoomies: Some(true),
        ..Default::default()
    };
    let feed = Event::Interaction(Interaction::Feed);
    for m in inside {
        assert_eq!(
            brain_for(a, Mode::Home, 1).step(input(10, feed, m)),
            Behaviour::Zoomies,
            "food at minute {m} gives zoomies"
        );
    }
    for m in outside {
        assert_eq!(
            brain_for(a, Mode::Home, 1).step(input(10, feed, m)),
            Behaviour::HappyWiggle,
            "food at minute {m} is a happy wiggle"
        );
    }
}

#[test]
fn pressure_cooker_answer_is_only_a_comic_dash_at_home() {
    // Covered in full in rule7_forever_props.rs; here: the trait is set and never startles Forever.
    let a = QuizAnswers {
        pressure_cooker_whistle: Some(true),
        ..Default::default()
    };
    for seed in 0..100 {
        let b = brain_for(a, Mode::Forever, seed).step(input(3600, Event::Tick, 600));
        assert_ne!(b, Behaviour::WhistleDash);
    }
}

#[test]
fn same_seed_same_behaviours() {
    let traits = traits_from_quiz(&QuizAnswers {
        energy: Some(EnergyAnswer::Bouncy),
        ..Default::default()
    });
    let script: Vec<(i64, Event)> = (0..200)
        .map(|i| (i * 977, if i % 7 == 0 { Event::Tap } else { Event::Tick }))
        .collect();
    let run = |seed| {
        let mut brain = Brain::new(Mode::Home, traits, Timestamp(0), seed);
        script
            .iter()
            .map(|&(t, e)| brain.step(input(t, e, 600)))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(42), run(42));
    assert_ne!(
        run(42),
        run(43),
        "different seeds should vary the idle choices"
    );
}
