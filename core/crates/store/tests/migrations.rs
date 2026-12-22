//! Forward-only migrations: from an empty database, from every earlier version, re-run is a
//! no-op, and a newer database is refused.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::temp_db;
use rusqlite::Connection;
use store::migrations::{current_version, latest_version, migrate, migrate_to};
use store::{Store, StoreError};

fn tables(conn: &Connection) -> Vec<String> {
    let mut stmt = conn
        .prepare("SELECT name FROM sqlite_master WHERE type IN ('table', 'trigger') ORDER BY name")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn from_empty_reaches_latest() {
    let mut conn = Connection::open_in_memory().unwrap();
    assert_eq!(current_version(&conn).unwrap(), 0);
    assert_eq!(migrate(&mut conn).unwrap(), latest_version());
    let names = tables(&conn);
    for t in [
        "pets",
        "interaction_days",
        "memories",
        "care_states",
        "looks",
        "settings",
        "pet_reminders",
        "interaction_days_never_removed",
        "interaction_days_never_updated",
    ] {
        assert!(names.iter().any(|n| n == t), "missing {t}");
    }
}

#[test]
fn from_every_earlier_version_reaches_the_same_schema() {
    let mut fresh = Connection::open_in_memory().unwrap();
    migrate(&mut fresh).unwrap();
    let expected = tables(&fresh);
    for start in 0..=latest_version() {
        let mut conn = Connection::open_in_memory().unwrap();
        assert_eq!(migrate_to(&mut conn, start).unwrap(), start);
        assert_eq!(migrate(&mut conn).unwrap(), latest_version());
        assert_eq!(tables(&conn), expected, "from version {start}");
    }
}

#[test]
fn rerunning_migrations_changes_nothing() {
    let mut conn = Connection::open_in_memory().unwrap();
    migrate(&mut conn).unwrap();
    let before = tables(&conn);
    assert_eq!(migrate(&mut conn).unwrap(), latest_version());
    assert_eq!(tables(&conn), before);
}

#[test]
fn a_newer_database_is_refused_never_migrated_down() {
    let path = temp_db("newer");
    {
        let conn = Connection::open(&path).unwrap();
        conn.pragma_update(None, "user_version", latest_version() + 1)
            .unwrap();
    }
    match Store::open(&path) {
        Err(StoreError::SchemaTooNew { found, supported }) => {
            assert_eq!(found, latest_version() + 1);
            assert_eq!(supported, latest_version());
        }
        other => panic!("expected SchemaTooNew, got {other:?}"),
    }
    let conn = Connection::open(&path).unwrap();
    assert_eq!(
        current_version(&conn).unwrap(),
        latest_version() + 1,
        "version left untouched"
    );
    drop(conn);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn reopening_a_file_keeps_data_and_version() {
    let path = temp_db("reopen");
    {
        let s = Store::open(&path).unwrap();
        s.insert_pet(&common::pet("p1", pet_model::Mode::Home))
            .unwrap();
    }
    let s = Store::open(&path).unwrap();
    assert!(
        s.get_pet(&pet_model::PetId::new("p1").unwrap())
            .unwrap()
            .is_some()
    );
    drop(s);
    let _ = std::fs::remove_file(&path);
}
