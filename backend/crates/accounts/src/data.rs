//! How a backend module's tables join export and deletion (rule 10, X-02).
//!
//! Every module that stores data about an account implements [`AccountData`] and is registered
//! with [`crate::Accounts`]. A test (`backend/crates/api/tests/data_coverage.rs`) reads the live schema and fails if
//! any table is neither owned by a registered source nor listed in [`NO_ACCOUNT_DATA_TABLES`], so
//! a new table (photos in M3, nudges in M5) cannot ship without export and delete.

use crate::AccountsError;
use async_trait::async_trait;
use sqlx::PgConnection;
use uuid::Uuid;

/// Tables that hold no data about any account. Anything else must belong to a source.
// QC-NOTE: when a shared reference table arrives (for example body templates in M3), add it here
// in a reviewed change rather than claiming it from a source; the pinned test then needs updating.
pub const NO_ACCOUNT_DATA_TABLES: &[&str] = &["_sqlx_migrations", "deletion_receipts"];

/// A module's share of an account's data.
#[async_trait]
pub trait AccountData: Send + Sync {
    /// Stable section name used as the key in the export file.
    fn name(&self) -> &'static str;

    /// Every table this source owns rows of.
    fn tables(&self) -> &'static [&'static str];

    /// Everything this source stores about the account, as readable JSON (rule 10).
    async fn export(
        &self,
        conn: &mut PgConnection,
        account_id: Uuid,
    ) -> Result<serde_json::Value, AccountsError>;

    /// Deletes everything this source stores about the account. Runs inside the deletion
    /// transaction; must be idempotent.
    async fn delete(&self, conn: &mut PgConnection, account_id: Uuid) -> Result<(), AccountsError>;
}
