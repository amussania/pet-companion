//! Postgres connection pool and the backend's forward-only migrations.
//!
//! Every backend module shares one pool from here. Migrations live in `migrations/`, are embedded
//! at build time and only ever run forward: a shipped migration is never edited or reverted, a
//! change is a new numbered file. This crate holds no query macros, so it builds without a
//! database; the `pet-db-migrate` binary uses it to migrate a database before the crates that
//! hold compile-time checked queries are built.

use sqlx::migrate::Migrator;
use sqlx::postgres::{PgPool, PgPoolOptions};
use std::time::Duration;

/// The embedded, forward-only migrations (`backend/crates/db/migrations`).
pub static MIGRATOR: Migrator = sqlx::migrate!("./migrations");

/// What went wrong talking to Postgres.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// The database could not be reached or refused the connection.
    #[error("could not connect to the database: {0}")]
    Connect(#[source] sqlx::Error),
    /// A migration failed or the database holds a migration this build does not know.
    #[error("migration failed: {0}")]
    Migrate(#[source] sqlx::migrate::MigrateError),
}

/// Opens a pool to `database_url` with at most `max_connections` connections.
///
/// The URL comes from the environment (`DATABASE_URL`, filled from AWS Secrets Manager in
/// staging); it is never written in code or config files (CLAUDE.md section 6).
pub async fn connect(database_url: &str, max_connections: u32) -> Result<PgPool, DbError> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect(database_url)
        .await
        .map_err(DbError::Connect)
}

/// Runs every pending migration, forward only. A database that already holds a migration
/// missing from this build is refused, never rolled back.
pub async fn migrate(pool: &PgPool) -> Result<(), DbError> {
    MIGRATOR.run(pool).await.map_err(DbError::Migrate)
}
