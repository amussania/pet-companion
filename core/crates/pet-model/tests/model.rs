//! Model tests: explicit mode (X-04), stable codes, time helpers and the pet constructor.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use pet_model::*;
use std::collections::HashSet;

#[test]
fn mode_has_exactly_home_and_forever() {
    assert_eq!(Mode::ALL, &[Mode::Home, Mode::Forever]);
    assert_eq!(Mode::Home.code(), "home");
    assert_eq!(Mode::Forever.code(), "forever");
}

#[test]
fn unknown_mode_code_is_an_error_not_a_default() {
    for bad in ["", "Home", "FOREVER", "alive", "default", " home"] {
        assert!(Mode::from_code(bad).is_err(), "accepted {bad:?}");
    }
}

#[test]
fn every_named_enum_round_trips_through_its_code() {
    fn check<T: Copy + PartialEq + std::fmt::Debug>(
        all: &[T],
        code: fn(T) -> &'static str,
        parse: fn(&str) -> Result<T, ParseError>,
    ) {
        let mut seen = HashSet::new();
        for &v in all {
            assert!(seen.insert(code(v)), "duplicate code {}", code(v));
            assert_eq!(parse(code(v)).unwrap(), v);
        }
    }
    check(Mode::ALL, Mode::code, Mode::from_code);
    check(Mood::ALL, Mood::code, Mood::from_code);
    check(Behaviour::ALL, Behaviour::code, Behaviour::from_code);
    check(Tone::ALL, Tone::code, Tone::from_code);
    check(Level::ALL, Level::code, Level::from_code);
    check(SleepSpot::ALL, SleepSpot::code, SleepSpot::from_code);
    check(Toy::ALL, Toy::code, Toy::from_code);
    check(Plan::ALL, Plan::code, Plan::from_code);
    check(MemoryKind::ALL, MemoryKind::code, MemoryKind::from_code);
    check(NudgeKind::ALL, NudgeKind::code, NudgeKind::from_code);
    check(
        EnergyAnswer::ALL,
        EnergyAnswer::code,
        EnergyAnswer::from_code,
    );
    check(
        CuddleAnswer::ALL,
        CuddleAnswer::code,
        CuddleAnswer::from_code,
    );
}

#[test]
fn plan_ids_match_claude_md() {
    let codes: Vec<_> = Plan::ALL.iter().map(|p| p.code()).collect();
    assert_eq!(codes, ["free", "companion", "family", "forever_smart"]);
}

#[test]
fn every_behaviour_has_a_tone() {
    for b in Behaviour::ALL {
        assert!(Tone::ALL.contains(&b.tone()));
    }
    assert_eq!(Behaviour::ComicHuff.tone(), Tone::Comic);
}

#[test]
fn pet_requires_a_name_and_keeps_its_mode() {
    let id = PetId::new("p1").unwrap();
    assert_eq!(
        Pet::new(id.clone(), "   ", Mode::Home, Traits::NEUTRAL, Timestamp(0)),
        Err(ModelError::EmptyName)
    );
    for mode in Mode::ALL {
        let pet = Pet::new(id.clone(), " Bruno ", *mode, Traits::NEUTRAL, Timestamp(5)).unwrap();
        assert_eq!(pet.name(), "Bruno");
        assert_eq!(pet.mode(), *mode);
    }
}

#[test]
fn empty_ids_are_rejected() {
    assert_eq!(PetId::new(" "), Err(ModelError::EmptyId));
    assert!(MemoryId::new("m").is_ok());
}

#[test]
fn local_day_follows_the_device_offset() {
    // 20:00 UTC on day 20000 is 01:30 on day 20001 in India (UTC+05:30).
    let at = Timestamp(20_000 * 86_400 + 20 * 3600);
    let utc = LocalDay::from_utc(at, 0);
    let ist = LocalDay::from_utc(at, 19_800);
    assert_eq!(utc, LocalDay(20_000));
    assert_eq!(ist, LocalDay(20_001));
    assert_eq!(LocalMinute::from_utc(at, 19_800).get(), 90);
    assert_eq!(LocalDay::from_utc(Timestamp(-1), 0), LocalDay(-1));
}

#[test]
fn seconds_since_never_goes_negative() {
    assert_eq!(Timestamp(10).seconds_since(Timestamp(20)), 0);
    assert_eq!(Timestamp(20).seconds_since(Timestamp(10)), 10);
    assert_eq!(
        Timestamp(i64::MAX).seconds_since(Timestamp(i64::MIN)),
        u64::MAX
    );
}
