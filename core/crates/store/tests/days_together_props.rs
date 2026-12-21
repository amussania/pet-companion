//! F-19 and rule 2: days together counts distinct local days with any interaction, missed days
//! are simply not added, and the count never goes down: not with clock rollback, duplicate or
//! late days, a reopened database, or a direct attempt to change the stored days.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{pet, temp_db};
use pet_model::{DaysTogether, LocalDay, Mode, PetId};
use proptest::prelude::*;
use rules::days_together::check_never_decreases;
use rusqlite::Connection;
use std::collections::BTreeSet;
use store::{Store, StoreError};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Any sequence of days (gaps, repeats, going backwards), with reopens in between.
    #[test]
    fn days_together_never_decreases(
        mode in prop::sample::select(Mode::ALL),
        ops in prop::collection::vec((-400i32..400, any::<bool>()), 1..80),
    ) {
        let path = temp_db("prop");
        let id = PetId::new("p1").unwrap();
        let mut store = Store::open(&path).unwrap();
        store.insert_pet(&pet("p1", mode)).unwrap();
        let mut shown = DaysTogether::ZERO;
        let mut distinct = BTreeSet::new();
        let base = 20_000;
        for (offset, reopen) in ops {
            if reopen {
                drop(store);
                store = Store::open(&path).unwrap();
                prop_assert_eq!(store.days_together(&id).unwrap(), shown, "reopen changed the count");
            }
            let day = LocalDay(base + offset);
            let next = store.record_interaction(&id, day).unwrap();
            distinct.insert(day);
            prop_assert!(check_never_decreases(shown, next).is_ok(), "{:?} -> {:?}", shown, next);
            prop_assert_eq!(next.count() as usize, distinct.len());
            shown = next;
        }
        drop(store);
        let _ = std::fs::remove_file(&path);
    }
}

#[test]
fn missed_days_are_not_added_and_nothing_resets() {
    let s = Store::open_in_memory().unwrap();
    s.insert_pet(&pet("p1", Mode::Home)).unwrap();
    let id = PetId::new("p1").unwrap();
    assert_eq!(s.days_together(&id).unwrap().count(), 0);
    assert_eq!(s.record_interaction(&id, LocalDay(100)).unwrap().count(), 1);
    assert_eq!(
        s.record_interaction(&id, LocalDay(100)).unwrap().count(),
        1,
        "same day twice"
    );
    // A month away: the missed days are simply not added, and nothing is taken off.
    assert_eq!(s.record_interaction(&id, LocalDay(130)).unwrap().count(), 2);
    // The device clock went back a week.
    assert_eq!(s.record_interaction(&id, LocalDay(123)).unwrap().count(), 3);
}

#[test]
fn each_pet_has_its_own_count() {
    let s = Store::open_in_memory().unwrap();
    s.insert_pet(&pet("a", Mode::Home)).unwrap();
    s.insert_pet(&pet("b", Mode::Forever)).unwrap();
    let (a, b) = (PetId::new("a").unwrap(), PetId::new("b").unwrap());
    s.record_interaction(&a, LocalDay(1)).unwrap();
    s.record_interaction(&a, LocalDay(2)).unwrap();
    s.record_interaction(&b, LocalDay(1)).unwrap();
    assert_eq!(s.days_together(&a).unwrap().count(), 2);
    assert_eq!(s.days_together(&b).unwrap().count(), 1);
}

#[test]
fn unknown_pet_is_an_error() {
    let s = Store::open_in_memory().unwrap();
    let err = s
        .record_interaction(&PetId::new("ghost").unwrap(), LocalDay(1))
        .unwrap_err();
    assert!(matches!(err, StoreError::UnknownPet(_)));
}

#[test]
fn stored_days_cannot_be_removed_or_changed_even_directly() {
    let path = temp_db("direct");
    {
        let s = Store::open(&path).unwrap();
        s.insert_pet(&pet("p1", Mode::Home)).unwrap();
        let id = PetId::new("p1").unwrap();
        for d in 0..5 {
            s.record_interaction(&id, LocalDay(d)).unwrap();
        }
    }
    let conn = Connection::open(&path).unwrap();
    assert!(conn.execute("DELETE FROM interaction_days", []).is_err());
    assert!(
        conn.execute(
            "UPDATE interaction_days SET local_day = local_day + 1000",
            []
        )
        .is_err()
    );
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM interaction_days", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 5);
    drop(conn);
    let _ = std::fs::remove_file(&path);
}
