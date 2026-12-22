//! M4 storage: care state, look, settings and the reminder log survive a reopen, an M1 database
//! moves forward with everything in it, and deleting removes the whole file (X-02).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{pet, temp_db};
use pet_model::*;
use rusqlite::Connection;
use store::migrations::{MIGRATIONS, latest_version};
use store::{CareState, Look, Store};

fn id() -> PetId {
    PetId::new("p1").unwrap()
}

fn care() -> CareState {
    CareState {
        mood: Mood::Content,
        last_interaction: Timestamp(100),
        last_fed: Timestamp(50),
        hello_day: Some(LocalDay(20_000)),
        away: Some(Away {
            kind: AwayKind::Rest,
            since: Timestamp(120),
            until: Some(Timestamp(900)),
        }),
    }
}

fn look() -> Look {
    Look {
        species: Species::Cat,
        template: TemplateId::new("cat").unwrap(),
        painting_job_id: Some("job".into()),
        art_file: Some("pet.png".into()),
        spot: ScreenSpot::new(120, 900),
        met: true,
    }
}

#[test]
fn care_look_and_settings_survive_a_reopen() {
    let path = temp_db("care");
    {
        let mut s = Store::open(&path).unwrap();
        s.insert_pet(&pet("p1", Mode::Forever)).unwrap();
        assert_eq!(s.care(&id()).unwrap(), None);
        assert_eq!(s.look(&id()).unwrap(), None);
        s.save_care(&id(), &care()).unwrap();
        s.save_look(&id(), &look()).unwrap();
        s.set_setting("a", "1").unwrap();
        s.set_settings(&[("a", "2".into()), ("b", "3".into())])
            .unwrap();
    }
    let s = Store::open(&path).unwrap();
    assert_eq!(s.care(&id()).unwrap(), Some(care()));
    assert_eq!(s.look(&id()).unwrap(), Some(look()));
    assert_eq!(s.setting("a").unwrap().as_deref(), Some("2"));
    assert_eq!(s.setting("b").unwrap().as_deref(), Some("3"));
    assert_eq!(s.setting("c").unwrap(), None);
    assert_eq!(s.first_pet().unwrap().unwrap().mode(), Mode::Forever);
    let awake = CareState {
        away: None,
        ..care()
    };
    s.save_care(&id(), &awake).unwrap();
    assert_eq!(s.care(&id()).unwrap(), Some(awake));
    s.erase(&path).unwrap();
}

#[test]
fn the_reminder_log_is_per_local_day_and_survives_a_reopen() {
    let path = temp_db("reminders");
    {
        let mut s = Store::open(&path).unwrap();
        s.record_reminder(LocalDay(10), NudgeKind::Water, Timestamp(1))
            .unwrap();
    }
    let mut s = Store::open(&path).unwrap();
    s.record_reminder(LocalDay(10), NudgeKind::Bedtime, Timestamp(2))
        .unwrap();
    assert_eq!(
        s.reminders_sent_on(LocalDay(10)).unwrap(),
        [NudgeKind::Water, NudgeKind::Bedtime]
    );
    assert!(s.reminders_sent_on(LocalDay(11)).unwrap().is_empty());
    // The same kind twice in a day is refused, and a family note is never the pet's own.
    assert!(
        s.record_reminder(LocalDay(10), NudgeKind::Water, Timestamp(3))
            .is_err()
    );
    assert!(
        s.record_reminder(LocalDay(10), NudgeKind::FamilyNote, Timestamp(3))
            .is_err()
    );
    s.erase(&path).unwrap();
}

#[test]
fn an_m1_database_moves_forward_and_keeps_everything() {
    let path = temp_db("from-m1");
    {
        let mut conn = Connection::open(&path).unwrap();
        store::migrations::migrate_to(&mut conn, 1).unwrap();
        conn.execute_batch(
            "INSERT INTO pets VALUES ('p1', 'Bruno', 'forever', 'low', 'high', 'sofa', NULL, 1, 0, 0, 5);
             INSERT INTO interaction_days VALUES ('p1', 1), ('p1', 2);
             INSERT INTO memories VALUES ('m1', 'p1', 7, 'note', 'the beach');",
        )
        .unwrap();
    }
    assert!(MIGRATIONS.len() > 1 && latest_version() > 1);
    let s = Store::open(&path).unwrap();
    assert_eq!(s.days_together(&id()).unwrap().count(), 2);
    assert_eq!(s.memories(&id()).unwrap()[0].body, "the beach");
    assert_eq!(s.first_pet().unwrap().unwrap().mode(), Mode::Forever);
    assert_eq!(s.care(&id()).unwrap(), None);
    s.erase(&path).unwrap();
}

#[test]
fn erasing_removes_the_whole_file_and_its_side_files() {
    let path = temp_db("erase");
    let s = Store::open(&path).unwrap();
    s.insert_pet(&pet("p1", Mode::Home)).unwrap();
    s.record_interaction(&id(), LocalDay(1)).unwrap();
    let side = |suffix: &str| {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        std::path::PathBuf::from(p)
    };
    s.erase(&path).unwrap();
    assert!(!path.exists());
    // Side files left behind by a crash go too, and doing it again is harmless.
    for suffix in ["-journal", "-wal", "-shm"] {
        std::fs::write(side(suffix), b"x").unwrap();
    }
    Store::remove_files(&path).unwrap();
    for suffix in ["-journal", "-wal", "-shm"] {
        assert!(!side(suffix).exists());
    }
    let fresh = Store::open(&path).unwrap();
    assert_eq!(fresh.first_pet().unwrap(), None);
    fresh.erase(&path).unwrap();
}

#[test]
fn a_template_id_can_never_leave_its_folder() {
    for bad in [
        "",
        "../x",
        "a/b",
        "Dog",
        "dog medium",
        "dog.riv",
        &"a".repeat(41),
    ] {
        assert!(TemplateId::new(bad).is_err(), "accepted {bad:?}");
    }
    for s in Species::ALL {
        assert!(TemplateId::new(TemplateId::default_for(*s).as_str()).is_ok());
    }
}
