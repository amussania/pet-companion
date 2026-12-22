//! One test (or more) per M4 feature: F-01, F-05, F-06, F-10, F-12 to F-18, F-21 and F-33.

mod common;

use common::*;
use pet_brain::meeting::first_meeting;
use pet_brain::spots::{default_spot, place_for};
use pet_brain::tuning::{self, default_routine};
use pet_brain::{Brain, Event, Interaction};
use pet_model::*;
use std::collections::BTreeSet;

const NOON: u16 = 12 * 60;
const DAY: i64 = 86_400;

fn brain(mode: Mode, seed: u64) -> Brain {
    Brain::new(mode, Traits::NEUTRAL, Timestamp(0), seed).with_routine(default_routine())
}

fn pet() -> Event {
    Event::Interaction(Interaction::Pet)
}

fn feed() -> Event {
    Event::Interaction(Interaction::Feed)
}

#[test]
fn f01_home_plays_the_first_meeting_and_forever_waits_for_the_person() {
    for energy in Level::ALL {
        let traits = Traits {
            energy: *energy,
            whistle_reaction: true,
            ..Traits::NEUTRAL
        };
        let home = first_meeting(Mode::Home, traits);
        let forever = first_meeting(Mode::Forever, traits);
        assert!(home.autoplay);
        assert!(!forever.autoplay, "Forever must never start on its own");
        assert_eq!(home.moves[0], Behaviour::Stretch);
        for b in forever.moves {
            assert!(matches!(b.tone(), Tone::Calm | Tone::Playful), "{b}");
        }
    }
}

#[test]
fn f01_the_signature_move_comes_from_the_quiz() {
    let tilt = Traits {
        head_tilt: true,
        ..Traits::NEUTRAL
    };
    let toy = Traits {
        favourite_toy: Some(Toy::Sock),
        ..Traits::NEUTRAL
    };
    assert_eq!(
        first_meeting(Mode::Home, tilt).moves[2],
        Behaviour::HeadTilt
    );
    assert_eq!(
        first_meeting(Mode::Forever, toy).moves[2],
        Behaviour::PlayWithToy
    );
}

#[test]
fn f05_a_tap_is_answered_like_its_name() {
    let tilt = Traits {
        head_tilt: true,
        ..Traits::NEUTRAL
    };
    for mode in Mode::ALL {
        let mut b = Brain::new(*mode, tilt, Timestamp(0), 1);
        assert_eq!(b.step(input(10, Event::Tap, NOON)), Behaviour::HeadTilt);
        assert_eq!(
            brain(*mode, 1).step(input(10, Event::Tap, NOON)),
            Behaviour::EarPerk
        );
    }
}

#[test]
fn f06_every_sleeping_spot_has_its_own_home_on_screen() {
    let spots: BTreeSet<_> = SleepSpot::ALL
        .iter()
        .map(|s| (default_spot(*s).x(), default_spot(*s).y()))
        .collect();
    assert_eq!(spots.len(), SleepSpot::ALL.len());
    assert_eq!(
        place_for(Behaviour::NapInFavouriteSpot, false),
        Place::HomeSpot
    );
    // Whatever pixels a shell reports, the saved spot stays on the screen.
    assert_eq!(ScreenSpot::new(u16::MAX, 5).x(), 1_000);
}

#[test]
fn f10_home_shakes_itself_off_and_forever_lands_softly() {
    let mut home = brain(Mode::Home, 1);
    assert_eq!(
        home.step(input(5, Event::PickedUp, NOON)),
        Behaviour::HeldUp
    );
    assert_eq!(home.step(input(6, Event::Tick, NOON)), Behaviour::HeldUp);
    assert_eq!(
        home.step(input(8, Event::Dropped, NOON)),
        Behaviour::ShakeOff
    );
    let mut forever = brain(Mode::Forever, 1);
    assert_eq!(
        forever.step(input(5, Event::PickedUp, NOON)),
        Behaviour::HeldUp
    );
    let landed = forever.step(input(8, Event::Dropped, NOON));
    assert_eq!(landed, Behaviour::SoftLanding);
    assert_eq!(landed.tone(), Tone::Calm);
    assert_eq!(forever.mood(), Mood::Happy);
}

#[test]
fn f10_a_drop_that_was_never_reported_does_not_leave_the_pet_in_the_air() {
    let mut b = brain(Mode::Home, 1);
    b.step(input(5, Event::PickedUp, NOON));
    let later = 6 + tuning::HELD_AT_MOST_SECS as i64;
    assert_ne!(b.step(input(later, Event::Tick, NOON)), Behaviour::HeldUp);
}

#[test]
fn f12_only_the_first_unlock_of_the_morning_is_the_hello() {
    for mode in Mode::ALL {
        let mut b = brain(*mode, 3);
        let unlock = |d| Event::Unlocked(LocalDay(d));
        // 02:00: still night. The pet stays asleep, and the hello is kept for the morning.
        assert_eq!(b.step(input(100, unlock(5), 120)), Behaviour::SleepCurled);
        assert_eq!(b.step(input(200, unlock(5), 425)), Behaviour::MorningHello);
        assert_eq!(b.step(input(300, unlock(5), 430)), Behaviour::Wag);
        // A restart by the system does not greet twice.
        let mut again = Brain::restore(*mode, Traits::NEUTRAL, b.state(), Timestamp(400), 1)
            .with_routine(default_routine());
        assert_ne!(
            again.step(input(500, unlock(5), 500)),
            Behaviour::MorningHello
        );
        assert_eq!(
            again.step(input(DAY, unlock(6), 700)),
            Behaviour::MorningHello
        );
    }
}

#[test]
fn f13_a_peckish_pet_sits_by_its_bowl_and_eats_happily() {
    let hours = |h: i64| h * 3600;
    for mode in Mode::ALL {
        let mut sat = false;
        for seed in 0..60 {
            let mut b = brain(*mode, seed);
            // Kept company, but not fed for six hours.
            b.step(input(hours(6), pet(), NOON));
            assert!(b.is_peckish());
            sat |= b.step(input(hours(6) + 20, Event::Tick, NOON)) == Behaviour::SitByBowl;
            assert_eq!(b.mood(), Mood::Happy, "peckish must not change the mood");
            assert_eq!(
                b.step(input(hours(6) + 40, feed(), NOON)),
                Behaviour::EatHappily
            );
            assert!(!b.is_peckish());
            // A second treat right after is simply a happy wiggle.
            assert_eq!(
                b.step(input(hours(6) + 50, feed(), NOON)),
                Behaviour::HappyWiggle
            );
        }
        assert!(sat, "never sat by the bowl");
    }
    // Left alone for days it naps by its bowl (feature list F-13).
    assert_eq!(place_for(Behaviour::Nap, true), Place::Bowl);
    assert_eq!(place_for(Behaviour::NapInFavouriteSpot, true), Place::Bowl);
}

#[test]
fn f14_petting_wags_purrs_or_rolls_over() {
    let seen = |species| -> BTreeSet<Behaviour> {
        (0..200)
            .map(|seed| {
                brain(Mode::Home, seed)
                    .with_species(species)
                    .step(input(5, pet(), NOON))
            })
            .collect()
    };
    assert_eq!(
        seen(Species::Dog),
        BTreeSet::from([Behaviour::Wag, Behaviour::RollOver])
    );
    assert_eq!(
        seen(Species::Cat),
        BTreeSet::from([Behaviour::Purr, Behaviour::RollOver])
    );
}

#[test]
fn f15_the_grumble_is_comic_and_one_treat_or_pet_wins_it_back() {
    for mode in Mode::ALL {
        for make_up in [pet(), feed()] {
            let mut b = brain(*mode, 1);
            let mut last = Behaviour::IdleSit;
            for t in 0..5 {
                last = b.step(input(t, Event::Tap, NOON));
            }
            assert_eq!(last, Behaviour::ComicHuff);
            let turned = b.step(input(10, Event::Tick, NOON));
            match mode {
                Mode::Home => assert_eq!(turned, Behaviour::SulkyTurnAway),
                Mode::Forever => assert_eq!(turned, Behaviour::IdleSit),
            }
            assert_eq!(b.step(input(12, make_up, NOON)), Behaviour::HappyWiggle);
            assert_ne!(
                b.step(input(14, Event::Tick, NOON)),
                Behaviour::SulkyTurnAway
            );
        }
        // Nobody has to make up: it is over by itself within the minute.
        let mut b = brain(*mode, 1);
        for t in 0..5 {
            b.step(input(t, Event::Tap, NOON));
        }
        assert_ne!(
            b.step(input(60, Event::Tick, NOON)),
            Behaviour::SulkyTurnAway
        );
    }
}

#[test]
fn f16_the_pet_sleeps_from_bedtime_to_wake_time() {
    for mode in Mode::ALL {
        for minute in [22 * 60 + 30, 23 * 60 + 59, 0, 3 * 60, 6 * 60 + 59] {
            let b = brain(*mode, 7).step(input(3600, Event::Tick, minute));
            assert_eq!(b, Behaviour::SleepCurled, "at minute {minute}");
        }
        for minute in [7 * 60, NOON, 22 * 60 + 29] {
            let b = brain(*mode, 7).step(input(3600, Event::Tick, minute));
            assert_ne!(b, Behaviour::SleepCurled, "at minute {minute}");
        }
        // A pat at night wakes it for a moment, then it settles again.
        let mut b = brain(*mode, 7);
        b.step(input(3600, pet(), 60));
        assert_eq!(
            b.step(input(3610, Event::Tick, 60)),
            Behaviour::Yawn,
            "still settling"
        );
        assert_eq!(
            b.step(input(3600 + 300, Event::Tick, 65)),
            Behaviour::SleepCurled
        );
    }
}

#[test]
fn f16_it_yawns_as_bedtime_comes_near() {
    let yawns = |minute| {
        (0..200)
            .filter(|seed| {
                brain(Mode::Home, *seed).step(input(60, Event::Tick, minute)) == Behaviour::Yawn
            })
            .count()
    };
    assert!(yawns(22 * 60 + 10) > 80);
    assert_eq!(yawns(NOON), 0);
}

#[test]
fn f16_do_not_disturb_keeps_an_idle_pet_still() {
    for mode in Mode::ALL {
        for seed in 0..100 {
            let mut b = brain(*mode, seed);
            b.set_do_not_disturb(true);
            for hour in 1..40 {
                let out = b.step(input(hour * 3600, Event::Tick, NOON));
                assert!(
                    matches!(
                        out,
                        Behaviour::IdleSit | Behaviour::Nap | Behaviour::NapInFavouriteSpot
                    ),
                    "{out} on do not disturb"
                );
            }
        }
    }
}

#[test]
fn f17_fetch_is_a_chase_and_a_trot_back() {
    for mode in Mode::ALL {
        let mut b = brain(*mode, 1);
        assert_eq!(
            b.step(input(5, Event::BallThrown, NOON)),
            Behaviour::ChaseBall
        );
        assert_eq!(
            b.step(input(7, Event::BallReached, NOON)),
            Behaviour::BringBall
        );
        assert_eq!(b.mood(), Mood::Happy);
    }
}

#[test]
fn f18_surprises_are_rare_varied_and_never_frightening() {
    let surprises = [Behaviour::Zoomies, Behaviour::OddNap, Behaviour::BorrowIcon];
    for mode in Mode::ALL {
        let mut seen = BTreeSet::new();
        for seed in 0..100 {
            let mut b = brain(*mode, seed);
            let mut last: Option<i64> = None;
            // Six hours of company, one look every 20 seconds.
            for i in 1..1080i64 {
                let now = i * 20;
                if i % 60 == 0 {
                    b.step(input(now, pet(), NOON));
                    continue;
                }
                let out = b.step(input(now, Event::Tick, NOON));
                if surprises.contains(&out) {
                    let gap = now - last.unwrap_or(0);
                    assert!(gap >= tuning::SURPRISE_GAP_SECS as i64, "{gap} s apart");
                    last = Some(now);
                    seen.insert(out);
                    assert!(matches!(out.tone(), Tone::Calm | Tone::Playful));
                }
            }
            assert!(last.is_some(), "six hours with no surprise at all");
        }
        assert_eq!(seen.len(), surprises.len(), "{mode}: {seen:?}");
    }
}

#[test]
fn f21_finishing_a_nudge_gets_a_happy_spin() {
    for mode in Mode::ALL {
        let mut b = brain(*mode, 1);
        b.step(input(30 * 3600, Event::Tick, NOON));
        assert_eq!(
            b.step(input(30 * 3600 + 1, Event::NudgeDone, NOON)),
            Behaviour::HappySpin
        );
        assert_eq!(b.mood(), Mood::Happy);
    }
}

#[test]
fn f33_a_rest_with_an_end_is_over_by_itself() {
    for mode in Mode::ALL {
        for kind in AwayKind::ALL {
            let mut b = brain(*mode, 1);
            b.begin_away(*kind, Timestamp(100), Some(Timestamp(100 + 7 * DAY)));
            assert_eq!(
                b.step(input(6 * DAY, Event::Tap, NOON)),
                Behaviour::SleepCurled
            );
            // First look three weeks later: the rest ended, and it is not sulky about it.
            let out = b.step(input(28 * DAY, Event::Tick, NOON));
            assert!(b.away().is_none());
            assert_ne!(out, Behaviour::SulkyTurnAway);
            assert_eq!(b.mood(), Mood::Happy);
        }
    }
}

#[test]
fn f33_moving_from_rest_to_pause_counts_none_of_the_time() {
    let mut b = brain(Mode::Home, 1);
    b.begin_away(AwayKind::Rest, Timestamp(3600), None);
    b.begin_away(AwayKind::Pause, Timestamp(10 * DAY), None);
    b.end_away(Timestamp(20 * DAY));
    assert!(!b.is_peckish());
}

#[test]
fn f12_a_bedtime_after_midnight_keeps_the_hello_for_the_morning() {
    let routine = Routine {
        sleep: Some(MinuteWindow::new(60, 7 * 60)),
        ..default_routine()
    };
    let mut b = brain(Mode::Home, 1).with_routine(routine);
    let unlock = Event::Unlocked(LocalDay(5));
    assert_ne!(b.step(input(600, unlock, 10)), Behaviour::MorningHello);
    assert_eq!(b.step(input(27_000, unlock, 450)), Behaviour::MorningHello);
}

#[test]
fn a_clock_put_right_does_not_stop_time() {
    const AHEAD: i64 = 365 * DAY;
    // A timed rest lasts its full length.
    let mut b = brain(Mode::Home, 1);
    b.step(input(AHEAD, Event::Tick, NOON));
    b.begin_away(
        AwayKind::Rest,
        Timestamp(100),
        Some(Timestamp(100 + 7 * DAY)),
    );
    b.step(input(160, Event::Tick, NOON));
    assert!(b.away().is_some(), "the rest ended early");
    b.step(input(101 + 7 * DAY, Event::Tick, NOON));
    assert!(b.away().is_none(), "the rest never ended");
    // Slow taps are not five quick ones.
    let mut b = brain(Mode::Home, 1);
    b.step(input(AHEAD, Event::Tap, NOON));
    for hour in 1..8 {
        let out = b.step(input(hour * 3600, Event::Tap, NOON));
        assert_ne!(out, Behaviour::ComicHuff);
    }
    // And a grumble ends.
    let mut b = brain(Mode::Home, 1);
    for n in 0..5 {
        b.step(input(AHEAD + n, Event::Tap, NOON));
    }
    b.step(input(0, Event::Tick, NOON));
    let later = b.step(input(2 * 60, Event::Tick, NOON));
    assert_ne!(later, Behaviour::SulkyTurnAway);
}

#[test]
fn f33_a_rest_started_by_a_clock_that_was_ahead_leaves_the_pet_fed() {
    let mut b = brain(Mode::Home, 1);
    b.step(input(2 * DAY, feed(), NOON));
    b.begin_away(
        AwayKind::Rest,
        Timestamp(2 * DAY + 5),
        Some(Timestamp(3 * DAY + 5)),
    );
    let mut b = Brain::restore(Mode::Home, Traits::NEUTRAL, b.state(), Timestamp(0), 2)
        .with_routine(default_routine());
    assert_eq!(b.away().unwrap().until, Some(Timestamp(DAY)));
    b.end_away(Timestamp(3600));
    assert!(!b.is_peckish());
}
