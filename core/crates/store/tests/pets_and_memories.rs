//! Pets round-trip with their explicit mode (X-04); memories are kept.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::temp_db;
use pet_model::*;
use proptest::prelude::*;
use rusqlite::Connection;
use store::{Store, StoreError};

fn any_traits() -> impl Strategy<Value = Traits> {
    (
        prop::sample::select(Level::ALL),
        prop::sample::select(Level::ALL),
        prop::sample::select(SleepSpot::ALL),
        prop::option::of(prop::sample::select(Toy::ALL)),
        any::<(bool, bool, bool)>(),
    )
        .prop_map(
            |(energy, affection, sleep_spot, favourite_toy, (a, b, c))| Traits {
                energy,
                affection,
                sleep_spot,
                favourite_toy,
                head_tilt: a,
                whistle_reaction: b,
                zoomies_after_dinner: c,
            },
        )
}

proptest! {
    #[test]
    fn pets_round_trip(mode in prop::sample::select(Mode::ALL), traits in any_traits(), at in any::<i64>(), name in "[A-Za-z][A-Za-z ]{0,20}") {
        let s = Store::open_in_memory().unwrap();
        let pet = Pet::new(PetId::new("p").unwrap(), name, mode, traits, Timestamp(at)).unwrap();
        s.insert_pet(&pet).unwrap();
        prop_assert_eq!(s.get_pet(pet.id()).unwrap(), Some(pet));
    }
}

#[test]
fn missing_pet_is_none() {
    let s = Store::open_in_memory().unwrap();
    assert_eq!(s.get_pet(&PetId::new("nope").unwrap()).unwrap(), None);
}

#[test]
fn the_mode_column_has_no_default_and_rejects_unknown_values() {
    let path = temp_db("mode");
    drop(Store::open(&path).unwrap());
    let conn = Connection::open(&path).unwrap();
    // Leaving mode out must fail: there is no default.
    let missing = conn.execute(
        "INSERT INTO pets (id, name, energy, affection, sleep_spot, head_tilt, whistle_reaction, zoomies_after_dinner, created_at_utc) \
         VALUES ('a', 'Bruno', 'medium', 'medium', 'anywhere', 0, 0, 0, 0)",
        [],
    );
    assert!(missing.is_err(), "insert without a mode succeeded");
    let unknown = conn.execute(
        "INSERT INTO pets (id, name, mode, energy, affection, sleep_spot, head_tilt, whistle_reaction, zoomies_after_dinner, created_at_utc) \
         VALUES ('b', 'Bruno', 'alive', 'medium', 'medium', 'anywhere', 0, 0, 0, 0)",
        [],
    );
    assert!(unknown.is_err(), "insert with an unknown mode succeeded");
    drop(conn);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn memories_are_kept_in_order() {
    let s = Store::open_in_memory().unwrap();
    let pet = common::pet("p1", Mode::Forever);
    s.insert_pet(&pet).unwrap();
    for (i, kind) in MemoryKind::ALL.iter().enumerate() {
        s.add_memory(&Memory {
            id: MemoryId::new(format!("m{i}")).unwrap(),
            pet_id: pet.id().clone(),
            created_at: Timestamp(100 - i as i64),
            kind: *kind,
            body: format!("note {i}"),
        })
        .unwrap();
    }
    let got = s.memories(pet.id()).unwrap();
    assert_eq!(got.len(), MemoryKind::ALL.len());
    assert!(got.windows(2).all(|w| w[0].created_at <= w[1].created_at));
}

#[test]
fn memories_need_an_existing_pet() {
    let s = Store::open_in_memory().unwrap();
    let err = s
        .add_memory(&Memory {
            id: MemoryId::new("m").unwrap(),
            pet_id: PetId::new("ghost").unwrap(),
            created_at: Timestamp(0),
            kind: MemoryKind::Note,
            body: String::new(),
        })
        .unwrap_err();
    assert!(matches!(err, StoreError::UnknownPet(_)));
}
