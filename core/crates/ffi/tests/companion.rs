//! The facade the shells use, end to end on a real database file: onboarding, every M4 feature
//! that has to survive a restart, the reminder cap, rest, export and delete.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use pet_ffi::*;
use proptest::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

const IST: i32 = 19_800;
const DAY: i64 = 86_400;
/// Midnight in India at the start of a local day.
const MIDNIGHT: i64 = 20_000 * DAY - IST as i64;

fn at(day: i64, hour: i64, minute: i64) -> Moment {
    Moment {
        now_utc: MIDNIGHT + day * DAY + hour * 3600 + minute * 60,
        utc_offset_secs: IST,
        do_not_disturb: false,
    }
}

struct Phone {
    dir: PathBuf,
    core: Option<Arc<PetCore>>,
}

impl Phone {
    fn new() -> Self {
        static N: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "pet-core-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let mut p = Self { dir, core: None };
        p.restart(at(0, 9, 0));
        p
    }

    fn with_pet(mode: PetMode) -> Self {
        let p = Self::new();
        p.core().create_pet(new_pet(mode), at(0, 9, 0)).unwrap();
        p
    }

    /// A pet whose first meeting is over.
    fn met_pet(mode: PetMode) -> Self {
        let p = Self::with_pet(mode);
        p.core().finish_first_meeting(at(0, 9, 0)).unwrap();
        p
    }

    fn core(&self) -> &PetCore {
        self.core.as_ref().unwrap()
    }

    /// The system stops the app and starts it again.
    fn restart(&mut self, moment: Moment) {
        self.core = None;
        self.core = Some(PetCore::open(self.dir.display().to_string(), moment).unwrap());
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.core = None;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn answer(question: &str, answer: &str) -> QuizAnswer {
    QuizAnswer {
        question: question.into(),
        answer: answer.into(),
    }
}

fn new_pet(mode: PetMode) -> NewPet {
    NewPet {
        id: "3f0c2a52-7a2e-4f7e-9d38-0b8a4f3c1d11".into(),
        name: " Bruno ".into(),
        mode,
        species: "dog".into(),
        answers: vec![
            answer("head_tilt", "yes"),
            answer("sleeping_spot", "sofa"),
            answer("favourite_toy", "none"),
        ],
    }
}

const MODES: [PetMode; 2] = [PetMode::Home, PetMode::Forever];

#[test]
fn f02_the_quiz_offers_every_question_and_every_answer_is_accepted() {
    let questions = quiz_questions();
    let ids: Vec<_> = questions.iter().map(|q| q.id.as_str()).collect();
    for needed in [
        "sleeping_spot",
        "favourite_toy",
        "head_tilt",
        "pressure_cooker_whistle",
        "post_dinner_zoomies",
    ] {
        assert!(ids.contains(&needed), "F-02 names {needed}");
    }
    for q in &questions {
        assert!(q.answers.len() >= 2);
        for a in &q.answers {
            let phone = Phone::new();
            let pet = NewPet {
                answers: vec![answer(&q.id, a)],
                ..new_pet(PetMode::Home)
            };
            phone.core().create_pet(pet, at(0, 9, 0)).unwrap();
        }
    }
    let phone = Phone::new();
    for bad in [answer("energy", "lots"), answer("weight", "low")] {
        let pet = NewPet {
            answers: vec![bad],
            ..new_pet(PetMode::Home)
        };
        assert!(matches!(
            phone.core().create_pet(pet, at(0, 9, 0)),
            Err(PetError::UnknownCode(_))
        ));
    }
    assert!(
        phone.core().pet(at(0, 9, 0)).unwrap().is_none(),
        "nothing half made"
    );
}

#[test]
fn f01_the_first_meeting_waits_in_forever_mode_and_is_played_once() {
    for mode in MODES {
        let mut phone = Phone::with_pet(mode);
        let plan = phone.core().first_meeting().unwrap();
        assert_eq!(plan.autoplay, mode == PetMode::Home);
        assert_eq!(plan.moves[2], "head_tilt", "the quiz's signature move");
        assert!(!phone.core().pet(at(0, 9, 0)).unwrap().unwrap().met);
        phone.core().finish_first_meeting(at(0, 9, 5)).unwrap();
        phone.restart(at(0, 9, 6));
        let card = phone.core().pet(at(0, 9, 0)).unwrap().unwrap();
        assert!(card.met);
        assert_eq!(card.name, "Bruno");
        assert_eq!(card.mode, mode);
        assert_eq!(card.days_together, 1);
    }
}

#[test]
fn there_is_one_pet_per_device_in_m4() {
    let phone = Phone::with_pet(PetMode::Home);
    assert!(matches!(
        phone
            .core()
            .create_pet(new_pet(PetMode::Forever), at(1, 9, 0)),
        Err(PetError::PetExists)
    ));
    assert_eq!(
        phone.core().pet(at(0, 9, 0)).unwrap().unwrap().mode,
        PetMode::Home
    );
}

#[test]
fn f05_calling_its_name_brings_the_pet_over() {
    let phone = Phone::with_pet(PetMode::Home);
    let v = phone
        .core()
        .step(PetEvent::CalledByName, at(0, 10, 0))
        .unwrap();
    assert_eq!(
        (v.behaviour.as_str(), v.place.as_str()),
        ("head_tilt", "person")
    );
}

#[test]
fn f06_and_f10_the_pet_lives_where_it_was_dropped() {
    for (mode, landing) in MODES.into_iter().zip(["shake_off", "soft_landing"]) {
        let mut phone = Phone::with_pet(mode);
        let first = phone.core().step(PetEvent::Tick, at(0, 9, 1)).unwrap();
        assert_eq!((first.spot_x, first.spot_y), (120, 760), "the sofa");
        phone.core().step(PetEvent::PickedUp, at(0, 9, 2)).unwrap();
        let v = phone
            .core()
            .step(PetEvent::Dropped { x: 400, y: 2_000 }, at(0, 9, 2))
            .unwrap();
        assert_eq!(v.behaviour, landing);
        phone.restart(at(0, 9, 3));
        let v = phone.core().step(PetEvent::Tick, at(0, 9, 4)).unwrap();
        assert_eq!((v.spot_x, v.spot_y), (400, 1_000), "kept, and on screen");
    }
}

#[test]
fn f12_one_morning_hello_a_day_even_when_android_restarts_the_app() {
    let mut phone = Phone::with_pet(PetMode::Forever);
    for day in 1..5 {
        let v = phone
            .core()
            .step(PetEvent::Unlocked, at(day, 7, 30))
            .unwrap();
        assert_eq!(v.behaviour, "morning_hello");
        assert_eq!(
            v.days_together, 0,
            "unlocking a phone is not a day together"
        );
        phone.restart(at(day, 8, 0));
        let v = phone
            .core()
            .step(PetEvent::Unlocked, at(day, 9, 0))
            .unwrap();
        assert_ne!(v.behaviour, "morning_hello");
    }
}

#[test]
fn f13_a_week_away_and_a_restart_end_in_one_happy_treat() {
    for mode in MODES {
        let mut phone = Phone::with_pet(mode);
        let mut settings = phone.core().settings().unwrap();
        settings.feeding_on = true;
        phone.core().save_settings(settings).unwrap();
        phone.restart(at(7, 12, 0));
        let v = phone.core().step(PetEvent::Tick, at(7, 12, 0)).unwrap();
        assert!(v.peckish);
        let v = phone.core().step(PetEvent::Fed, at(7, 12, 1)).unwrap();
        assert_eq!(v.behaviour, "happy_wiggle");
        assert!(!v.peckish);
        assert_eq!(v.days_together, 1);
    }
    assert_eq!(treats(), ["biscuit", "curd_rice"]);
}

#[test]
fn f14_touch_is_answered_with_touch_unless_switched_off_or_on_do_not_disturb() {
    let phone = Phone::with_pet(PetMode::Home);
    let pat = |m| phone.core().step(PetEvent::Petted, m).unwrap().haptic;
    assert_eq!(pat(at(0, 10, 0)), "soft");
    let quiet = Moment {
        do_not_disturb: true,
        ..at(0, 10, 1)
    };
    assert_eq!(pat(quiet), "still");
    let s = phone.core().settings().unwrap();
    phone
        .core()
        .save_settings(CareSettings {
            vibration_on: false,
            ..s
        })
        .unwrap();
    assert_eq!(pat(at(0, 10, 2)), "still");
}

#[test]
fn f16_and_dinner_follow_the_settings_and_survive_a_restart() {
    let mut phone = Phone::with_pet(PetMode::Home);
    let night = |p: &Phone| {
        p.core()
            .step(PetEvent::Tick, at(0, 21, 30))
            .unwrap()
            .behaviour
    };
    assert_ne!(night(&phone), "sleep_curled");
    let s = CareSettings {
        bedtime_minute: 21 * 60,
        dinner_start_minute: 18 * 60,
        ..phone.core().settings().unwrap()
    };
    phone.core().save_settings(s).unwrap();
    assert_eq!(night(&phone), "sleep_curled");
    phone.restart(at(0, 21, 31));
    assert_eq!(night(&phone), "sleep_curled");
    assert_eq!(phone.core().settings().unwrap(), s);
    // A time that is not in the day is refused and changes nothing.
    let bad = CareSettings {
        wake_minute: 1_440,
        ..s
    };
    assert!(phone.core().save_settings(bad).is_err());
    assert_eq!(phone.core().settings().unwrap(), s);
}

#[test]
fn f33_nothing_changes_during_a_rest_not_even_days_together() {
    for (kind, visible) in [("rest", true), ("pause", false)] {
        for mode in MODES {
            let mut phone = Phone::with_pet(mode);
            phone.core().step(PetEvent::Petted, at(0, 10, 0)).unwrap();
            let card = phone
                .core()
                .begin_away(kind.into(), None, at(0, 10, 1))
                .unwrap();
            assert_eq!(card.away.unwrap().kind, kind);
            for day in 1..40 {
                if day % 5 == 0 {
                    phone.restart(at(day, 8, 0));
                }
                for e in [
                    PetEvent::Tick,
                    PetEvent::Unlocked,
                    PetEvent::Tap,
                    PetEvent::Fed,
                ] {
                    let v = phone.core().step(e, at(day, 12, 0)).unwrap();
                    assert_eq!(v.behaviour, "sleep_curled");
                    assert_eq!(v.days_together, 1);
                    assert_eq!(v.visible, visible);
                    assert_eq!(v.haptic, "still");
                    assert!(!v.peckish);
                }
                for hour in 0..24 {
                    assert!(
                        phone
                            .core()
                            .claim_reminder(at(day, hour, 40))
                            .unwrap()
                            .is_none()
                    );
                }
            }
            let card = phone.core().end_away(at(40, 12, 0)).unwrap();
            assert!(card.away.is_none());
            let v = phone.core().step(PetEvent::Tick, at(40, 12, 0)).unwrap();
            assert_ne!(v.behaviour, "sulky_turn_away");
            assert!(!v.peckish);
            assert_eq!(v.days_together, 1);
        }
    }
    let phone = Phone::with_pet(PetMode::Home);
    assert!(
        phone
            .core()
            .begin_away("gone".into(), None, at(0, 10, 0))
            .is_err()
    );
    let card = phone
        .core()
        .begin_away("rest".into(), Some(7), at(0, 10, 0))
        .unwrap();
    assert_eq!(card.away.unwrap().until_utc, Some(at(7, 10, 0).now_utc));
}

#[test]
fn f20_reminders_can_be_switched_off() {
    let phone = Phone::met_pet(PetMode::Home);
    assert!(
        phone
            .core()
            .next_reminder_check(at(0, 9, 0))
            .unwrap()
            .is_some()
    );
    let s = phone.core().settings().unwrap();
    phone
        .core()
        .save_settings(CareSettings {
            reminders_on: false,
            ..s
        })
        .unwrap();
    assert_eq!(phone.core().next_reminder_check(at(0, 9, 0)).unwrap(), None);
    for half_hour in 0..(3 * 48) {
        let m = at(0, 0, half_hour * 30);
        assert!(phone.core().claim_reminder(m).unwrap().is_none());
    }
}

#[test]
fn f20_following_the_next_check_really_brings_two_a_day() {
    let mut phone = Phone::met_pet(PetMode::Forever);
    let mut m = at(1, 0, 0);
    let mut per_day: BTreeMap<i64, u32> = BTreeMap::new();
    while m.now_utc < at(11, 0, 0).now_utc {
        if let Some(r) = phone.core().claim_reminder(m).unwrap() {
            assert!(r.text_key.starts_with("notification.pet."));
            assert!(r.text_key.ends_with(".forever"));
            *per_day
                .entry((m.now_utc + i64::from(IST)).div_euclid(DAY))
                .or_insert(0) += 1;
            phone.restart(m);
        }
        m.now_utc = phone.core().next_reminder_check(m).unwrap().unwrap();
    }
    assert_eq!(per_day.len(), 10);
    assert!(per_day.values().all(|n| *n == 2), "{per_day:?}");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// Rule 3 on a real database: whenever the shell asks, whatever the time zone or settings,
    /// however often the app is restarted, no local day ever gets more than two, and none lands
    /// in quiet hours or on do not disturb.
    #[test]
    fn f20_never_more_than_two_a_day_whatever_happens(
        offset in -43_200i32..50_400, quiet in (0u16..1440, 0u16..1440), bedtime in 0u16..1440,
        looks in prop::collection::vec((prop_oneof![8 => -3_600i64..10_800, 1 => -60 * DAY..60 * DAY], prop::bool::weighted(0.1), prop::bool::weighted(0.1)), 1..120),
    ) {
        let mut phone = Phone::met_pet(PetMode::Home);
        let s = CareSettings {
            quiet_start_minute: quiet.0,
            quiet_end_minute: quiet.1,
            bedtime_minute: bedtime,
            ..phone.core().settings().unwrap()
        };
        phone.core().save_settings(s).unwrap();
        let mut now = at(3, 6, 0).now_utc;
        let mut per_day: BTreeMap<i64, u32> = BTreeMap::new();
        for (gap, dnd, restart) in looks {
            now += gap;
            let m = Moment { now_utc: now, utc_offset_secs: offset, do_not_disturb: dnd };
            if restart {
                phone.restart(m);
            }
            if phone.core().claim_reminder(m).unwrap().is_some() {
                prop_assert!(!dnd);
                let local = now + i64::from(offset);
                let minute = local.rem_euclid(DAY) / 60;
                let (a, b) = (i64::from(quiet.0), i64::from(quiet.1));
                let is_quiet = if a <= b { a <= minute && minute < b } else { minute >= a || minute < b };
                prop_assert!(!is_quiet, "sent at minute {}", minute);
                let n = per_day.entry(local.div_euclid(DAY)).or_insert(0);
                *n += 1;
                prop_assert!(*n <= 2);
            }
        }
    }
}

#[test]
fn a_painting_replaces_the_placeholder_only_when_its_file_is_there() {
    let mut phone = Phone::with_pet(PetMode::Home);
    let card = phone.core().pet(at(0, 9, 0)).unwrap().unwrap();
    assert_eq!(
        (card.template_id.as_str(), card.art_path),
        ("dog_medium", None)
    );
    phone.core().painting_started("job-1".into()).unwrap();
    for bad in ["../pet.sqlite", "a/b.png", "a\\b.png", "", ".hidden"] {
        assert!(
            phone
                .core()
                .painting_ready("dog_small".into(), bad.into())
                .is_err(),
            "accepted {bad:?}"
        );
    }
    assert!(
        phone
            .core()
            .painting_ready("../x".into(), "a.png".into())
            .is_err()
    );
    let art = Path::new(&phone.core().art_dir()).join("a.png");
    std::fs::write(&art, b"png").unwrap();
    phone
        .core()
        .painting_ready("dog_small".into(), "a.png".into())
        .unwrap();
    phone.restart(at(0, 10, 0));
    let card = phone.core().pet(at(0, 9, 0)).unwrap().unwrap();
    assert_eq!(card.template_id, "dog_small");
    assert_eq!(card.painting_job_id.as_deref(), Some("job-1"));
    assert_eq!(card.art_path, Some(art.display().to_string()));
    std::fs::remove_file(art).unwrap();
    assert_eq!(
        phone.core().pet(at(0, 9, 0)).unwrap().unwrap().art_path,
        None
    );
}

#[test]
fn x02_the_export_holds_the_pet_its_quirks_and_its_settings() {
    let phone = Phone::with_pet(PetMode::Forever);
    let text = phone.core().export_memories().unwrap();
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["pet"]["name"], "Bruno");
    assert_eq!(v["pet"]["mode"], "forever");
    assert_eq!(v["quirks"]["head_tilt"], true);
    assert_eq!(v["settings"]["bedtime_minute"], 22 * 60 + 30);
    assert!(v["memories"].as_array().unwrap().is_empty());
}

#[test]
fn x02_deleting_leaves_nothing_on_the_device() {
    let mut phone = Phone::with_pet(PetMode::Forever);
    phone.core().step(PetEvent::Petted, at(0, 10, 0)).unwrap();
    std::fs::write(Path::new(&phone.core().art_dir()).join("a.png"), b"png").unwrap();
    phone.core().erase_everything().unwrap();
    assert_eq!(
        std::fs::read_dir(&phone.dir).unwrap().count(),
        0,
        "every file is removed"
    );
    // Everything afterwards says so plainly, and deleting again is harmless.
    assert!(matches!(
        phone.core().pet(at(0, 10, 1)),
        Err(PetError::Erased)
    ));
    assert!(matches!(
        phone.core().step(PetEvent::Tick, at(0, 10, 1)),
        Err(PetError::Erased)
    ));
    assert!(phone.core().settings().is_err());
    phone.core().erase_everything().unwrap();
    phone.restart(at(0, 11, 0));
    assert!(
        phone.core().pet(at(0, 9, 0)).unwrap().is_none(),
        "a fresh start"
    );
}

#[test]
fn f20_a_clock_that_jumps_ahead_and_back_does_not_reset_the_cap() {
    for day in 0..3 {
        let phone = Phone::met_pet(PetMode::Home);
        let mut sent = 0;
        for round in 0..2 {
            for half_hour in 0..48 {
                let m = at(day, half_hour / 2, half_hour % 2 * 30);
                sent += u32::from(phone.core().claim_reminder(m).unwrap().is_some());
            }
            assert_eq!(sent, 2, "round {round}");
            for hour in 0..24 {
                let _ = phone.core().claim_reminder(at(day + 40, hour, 0)).unwrap();
            }
        }
    }
}

#[test]
fn f33_a_rest_that_ended_while_the_app_was_closed_is_over_when_it_opens() {
    for (kind, reopen) in [("rest", true), ("pause", true), ("pause", false)] {
        let mut phone = Phone::with_pet(PetMode::Home);
        phone
            .core()
            .begin_away(kind.into(), Some(1), at(0, 10, 0))
            .unwrap();
        let during = phone.core().pet(at(0, 12, 0)).unwrap().unwrap();
        assert_eq!(during.away.unwrap().kind, kind);
        if reopen {
            phone.restart(at(9, 10, 0));
        }
        let card = phone.core().pet(at(9, 10, 0)).unwrap().unwrap();
        assert!(card.away.is_none(), "{kind} never ended");
    }
}

#[test]
fn f13_feeding_is_off_in_forever_mode_until_the_person_turns_it_on() {
    let peckish = |phone: &Phone| {
        let v = phone.core().step(PetEvent::Tick, at(0, 16, 0)).unwrap();
        v.peckish
    };
    let home = Phone::with_pet(PetMode::Home);
    assert!(home.core().settings().unwrap().feeding_on);
    let mut forever = Phone::with_pet(PetMode::Forever);
    let now = at(0, 16, 0);
    assert!(!forever.core().pet(now).unwrap().unwrap().feeding);
    assert!(!peckish(&forever), "a peckish cue nobody asked for");
    let mut s = forever.core().settings().unwrap();
    assert!(!s.feeding_on);
    s.feeding_on = true;
    forever.core().save_settings(s).unwrap();
    forever.restart(now);
    assert!(forever.core().pet(now).unwrap().unwrap().feeding);
    assert!(peckish(&forever));
}

#[test]
fn x02_what_is_on_the_phone_can_be_removed_without_opening_it() {
    let mut phone = Phone::with_pet(PetMode::Forever);
    let dir = phone.dir.display().to_string();
    let art = PathBuf::from(phone.core().art_dir());
    std::fs::write(art.join("job.img"), b"x").unwrap();
    phone.core = None;
    let db = std::fs::read_dir(&phone.dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.is_file())
        .unwrap();
    std::fs::write(&db, b"this is not a database at all, it is damaged").unwrap();
    assert!(PetCore::open(dir.clone(), at(1, 9, 0)).is_err());
    erase_data_dir(dir.clone()).unwrap();
    assert!(!db.exists() && !art.exists());
    phone.restart(at(1, 9, 0));
    assert!(phone.core().pet(at(1, 9, 0)).unwrap().is_none());
}

#[test]
fn x02_a_deleted_painting_leaves_the_plain_pet_and_no_file() {
    let phone = Phone::with_pet(PetMode::Home);
    phone.core().painting_started("job-1".into()).unwrap();
    let file = PathBuf::from(phone.core().art_dir()).join("job-1.img");
    std::fs::write(&file, b"x").unwrap();
    phone
        .core()
        .painting_ready("dog_medium".into(), "job-1.img".into())
        .unwrap();
    let card = phone.core().painting_removed().unwrap();
    assert!(card.art_path.is_none() && card.painting_job_id.is_none());
    assert!(!file.exists());
}

#[test]
fn f20_no_reminder_comes_before_the_first_meeting() {
    for mode in MODES {
        let phone = Phone::with_pet(mode);
        let count = |days: std::ops::Range<i64>| {
            days.flat_map(|d| (0..48).map(move |h| at(d, h / 2, h % 2 * 30)))
                .filter(|m| phone.core().claim_reminder(*m).unwrap().is_some())
                .count()
        };
        assert_eq!(count(1..4), 0);
        assert!(
            phone
                .core()
                .next_reminder_check(at(1, 9, 0))
                .unwrap()
                .is_none()
        );
        phone.core().finish_first_meeting(at(4, 9, 0)).unwrap();
        assert!(count(5..6) > 0);
    }
}
