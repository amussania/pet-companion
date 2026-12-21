//! Opening the store.

use crate::error::StoreError;
use crate::migrations::migrate;
use rusqlite::Connection;
use std::path::Path;

/// The on-device store: one SQLite database, migrated on open.
#[derive(Debug)]
pub struct Store {
    pub(crate) conn: Connection,
}

impl Store {
    /// Opens (or creates) the database at `path` and applies pending migrations.
    /// Refuses a database written by a newer app version.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Self::prepare(Connection::open(path)?)
    }

    /// Opens a fresh in-memory database, for tests and previews.
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::prepare(Connection::open_in_memory()?)
    }

    fn prepare(mut conn: Connection) -> Result<Self, StoreError> {
        conn.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }
}
