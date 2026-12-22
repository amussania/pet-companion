//! Forward-only schema migrations, tracked with SQLite's `user_version`.
//!
//! Migration N (1-based) is `MIGRATIONS[N - 1]`. Each runs in its own transaction together with
//! the version bump. A database with a version newer than this build is refused, never migrated
//! down.

use crate::error::StoreError;
use rusqlite::Connection;

/// Every migration, in order. Append only: a shipped migration is never edited or removed.
pub const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/0001_initial.sql"),
    include_str!("../migrations/0002_care.sql"),
];

/// The schema version this build migrates to.
pub fn latest_version() -> u32 {
    u32::try_from(MIGRATIONS.len()).unwrap_or(u32::MAX)
}

/// The schema version recorded in the database file.
pub fn current_version(conn: &Connection) -> Result<u32, StoreError> {
    Ok(conn.pragma_query_value(None, "user_version", |row| row.get(0))?)
}

/// Applies pending migrations up to `target` (at most `latest_version()`). Used by `migrate`,
/// and by tests that need a database stopped at an older version.
pub fn migrate_to(conn: &mut Connection, target: u32) -> Result<u32, StoreError> {
    let supported = latest_version();
    let found = current_version(conn)?;
    if found > supported {
        return Err(StoreError::SchemaTooNew { found, supported });
    }
    let target = target.min(supported);
    for version in (found + 1)..=target {
        let index = usize::try_from(version - 1).unwrap_or(usize::MAX);
        let Some(sql) = MIGRATIONS.get(index) else {
            break;
        };
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    current_version(conn)
}

/// Applies every pending migration. Refuses a database newer than this build.
pub fn migrate(conn: &mut Connection) -> Result<u32, StoreError> {
    migrate_to(conn, latest_version())
}
