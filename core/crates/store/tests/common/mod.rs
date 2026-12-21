//! Shared helpers for the store tests.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use pet_model::{Mode, Pet, PetId, Timestamp, Traits};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A path for a fresh database file that does not exist yet.
pub fn temp_db(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let path = std::env::temp_dir().join(format!(
        "pet-store-{}-{}-{}.sqlite",
        std::process::id(),
        name,
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_file(&path);
    path
}

pub fn pet(id: &str, mode: Mode) -> Pet {
    Pet::new(
        PetId::new(id).unwrap(),
        "Bruno",
        mode,
        Traits::NEUTRAL,
        Timestamp(1_800_000_000),
    )
    .unwrap()
}
