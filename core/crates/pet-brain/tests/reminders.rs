//! F-20 and rule 3: at most 2 pet reminders a local day, never in quiet hours, never on do not
//! disturb, never while resting. The same check with a real store and restarts is in
//! core/crates/ffi/tests/companion.rs.

mod common;

use common::any_routine;
use pet_brain::reminders::{due, next_check, plan, window};
use pet_brain::tuning::{awake_all_day_routine, default_routine};
use pet_model::{LocalDay, LocalMinute, MinuteWindow, NudgeKind, Routine, Timestamp};
use proptest::prelude::*;
use rules::reminders::{Hold, MAX_PET_REMINDERS_PER_DAY, ReminderCheck, may_send};
use std::collections::BTreeMap;

fn check(minute: u16) -> ReminderCheck {
    ReminderCheck {
        enabled: true,
        away: false,
        do_not_disturb: false,
        minute: LocalMinute::new(minute),
        quiet: default_routine().quiet,
        sent_today: 0,
    }
}

#[test]
fn each_reason_to_hold_back_is_respected() {
    assert_eq!(may_send(&check(720)), Ok(()));
    let c = |f: fn(&mut ReminderCheck)| {
        let mut c = check(720);
        f(&mut c);
        may_send(&c)
    };
    assert_eq!(c(|c| c.enabled = false), Err(Hold::SwitchedOff));
    assert_eq!(c(|c| c.away = true), Err(Hold::Away));
    assert_eq!(c(|c| c.do_not_disturb = true), Err(Hold::DoNotDisturb));
    assert_eq!(c(|c| c.sent_today = 1), Ok(()));
    assert_eq!(c(|c| c.sent_today = 2), Err(Hold::DailyCap));
    assert_eq!(MAX_PET_REMINDERS_PER_DAY, 2);
}

#[test]
fn quiet_hours_cross_midnight() {
    for m in [23 * 60, 23 * 60 + 59, 0, 7 * 60 + 59] {
        assert_eq!(may_send(&check(m)), Err(Hold::QuietHours), "minute {m}");
    }
    for m in [8 * 60, 22 * 60 + 59] {
        assert_eq!(may_send(&check(m)), Ok(()), "minute {m}");
    }
}

#[test]
fn every_kind_gets_its_turn_and_no_day_plans_more_than_the_cap() {
    let r = default_routine();
    let mut seen = BTreeMap::new();
    for day in -30..30 {
        let kinds = plan(LocalDay(day), &r);
        assert!(kinds.len() <= MAX_PET_REMINDERS_PER_DAY as usize);
        assert_ne!(kinds[0], kinds[1]);
        for k in kinds {
            *seen.entry(k).or_insert(0) += 1;
        }
    }
    assert_eq!(seen.len(), 3);
    assert!(!seen.contains_key(&NudgeKind::FamilyNote));
    assert!(!plan(LocalDay(0), &awake_all_day_routine()).contains(&NudgeKind::Bedtime));
}

#[test]
fn default_windows_are_outside_the_default_quiet_hours() {
    let r = default_routine();
    for kind in [NudgeKind::Water, NudgeKind::Stretch, NudgeKind::Bedtime] {
        let w = window(kind, &r).expect("a window");
        for m in 0..1440 {
            let m = LocalMinute::new(m);
            assert!(!(w.contains(m) && r.quiet.contains(m)), "{kind} at {m:?}");
        }
    }
}

/// Walks a phone through `looks`, sending whenever the rule allows, and returns what was sent.
fn walk(routine: &Routine, offset: i32, looks: &[(i64, bool)]) -> Vec<(LocalDay, LocalMinute)> {
    let mut now = 1_800_000_000i64;
    let mut sent: Vec<(LocalDay, NudgeKind, LocalMinute)> = Vec::new();
    for &(gap, dnd) in looks {
        now += gap;
        let day = LocalDay::from_utc(Timestamp(now), offset);
        let minute = LocalMinute::from_utc(Timestamp(now), offset);
        let today: Vec<_> = sent.iter().filter(|s| s.0 == day).map(|s| s.1).collect();
        let Some(kind) = due(day, minute, routine, &today) else {
            continue;
        };
        let allowed = may_send(&ReminderCheck {
            enabled: true,
            away: false,
            do_not_disturb: dnd,
            minute,
            quiet: routine.quiet,
            sent_today: today.len() as u32,
        });
        if allowed.is_ok() {
            assert!(!dnd);
            sent.push((day, kind, minute));
        }
    }
    sent.into_iter().map(|s| (s.0, s.2)).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    /// Any routine, any time zone, a look at any moment, the clock sometimes moving back.
    #[test]
    fn never_more_than_two_a_day_and_never_in_quiet_hours(
        routine in any_routine(), offset in -43_200i32..50_400,
        looks in prop::collection::vec((-7_200i64..14_400, any::<bool>()), 0..400),
    ) {
        let mut per_day = BTreeMap::new();
        for (day, minute) in walk(&routine, offset, &looks) {
            prop_assert!(!routine.quiet.contains(minute), "sent at {:?}", minute);
            *per_day.entry(day).or_insert(0u32) += 1;
        }
        for (day, n) in per_day {
            prop_assert!(n <= MAX_PET_REMINDERS_PER_DAY, "{} on {:?}", n, day);
        }
    }

    /// The next look is always in the future and, when nothing is due, lands inside a window.
    #[test]
    fn the_next_check_is_ahead_and_lands_in_a_window(
        routine in any_routine(), offset in -43_200i32..50_400, now in 0i64..4_000_000_000,
    ) {
        let next = next_check(Timestamp(now), offset, &routine, &[]).expect("something is planned");
        prop_assert!(next.0 > now);
        prop_assert!(next.0 - now <= 3 * 86_400);
        let today = LocalDay::from_utc(Timestamp(now), offset);
        let minute = LocalMinute::from_utc(Timestamp(now), offset);
        if due(today, minute, &routine, &[]).is_none() {
            let day = LocalDay::from_utc(next, offset);
            let at = LocalMinute::from_utc(next, offset);
            prop_assert!(plan(day, &routine).into_iter().any(|k| window(k, &routine)
                .is_some_and(|w| w.start == at)));
        }
    }
}

#[test]
fn windows_wrap_and_empty_windows_hold_nothing() {
    let w = MinuteWindow::new(1350, 420);
    assert!(w.contains(LocalMinute::new(1350)) && w.contains(LocalMinute::new(0)));
    assert!(!w.contains(LocalMinute::new(420)) && !w.contains(LocalMinute::new(720)));
    let empty = MinuteWindow::new(600, 600);
    assert!((0..1440).all(|m| !empty.contains(LocalMinute::new(m))));
    let lead = MinuteWindow::new(10, 420).lead_in(30);
    assert!(lead.contains(LocalMinute::new(1430)) && lead.contains(LocalMinute::new(5)));
    assert!(!lead.contains(LocalMinute::new(10)));
}

#[test]
fn a_reminder_held_back_at_the_start_of_its_window_still_has_its_chance() {
    let routine = default_routine();
    let bedtime = window(NudgeKind::Bedtime, &routine).unwrap();
    let day = LocalDay(3);
    assert!(plan(day, &routine).contains(&NudgeKind::Bedtime));
    let start = i64::from(day.0) * 86_400 + i64::from(bedtime.start.get()) * 60;
    let next = next_check(Timestamp(start), 0, &routine, &[NudgeKind::Water]).unwrap();
    assert!(bedtime.contains(LocalMinute::from_utc(next, 0)));
}

#[test]
fn a_bedtime_just_after_midnight_brings_one_reminder_not_two() {
    let routine = Routine {
        sleep: Some(MinuteWindow::new(10, 7 * 60)),
        ..awake_all_day_routine()
    };
    // Day 2 and day 3 both plan bedtime: 23:45 may bring it, 00:05 the next day may not.
    let late = LocalMinute::new(23 * 60 + 45);
    assert_eq!(
        due(LocalDay(2), late, &routine, &[NudgeKind::Stretch]),
        Some(NudgeKind::Bedtime)
    );
    assert_eq!(due(LocalDay(3), LocalMinute::new(5), &routine, &[]), None);
}
