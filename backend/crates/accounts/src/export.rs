//! Export (rule 10, X-02): everything stored about an account, as one readable JSON document.
//! Each registered [`crate::AccountData`] source contributes a section under its name, read in
//! one repeatable-read transaction so the sections agree with each other.

use crate::{Accounts, AccountsError};
use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

/// Version of the export format. Bump when a section changes shape.
pub const EXPORT_FORMAT_VERSION: u32 = 1;

/// The export document.
#[derive(Debug, Clone, Serialize)]
pub struct AccountExport {
    /// Format version.
    pub format_version: u32,
    /// When it was made (UTC).
    #[serde(with = "time::serde::rfc3339")]
    pub exported_at: OffsetDateTime,
    /// The account.
    pub account_id: Uuid,
    /// One section per source, keyed by source name.
    pub data: serde_json::Map<String, serde_json::Value>,
}

impl Accounts {
    /// Exports everything every registered source stores about the account.
    pub async fn export(&self, account_id: Uuid) -> Result<AccountExport, AccountsError> {
        let mut tx = self
            .pool
            .begin_with("BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .await?;
        let mut data = serde_json::Map::new();
        for source in &self.sources {
            let section = source.export(&mut tx, account_id).await?;
            data.insert(source.name().to_owned(), section);
        }
        tx.commit().await?;
        Ok(AccountExport {
            format_version: EXPORT_FORMAT_VERSION,
            exported_at: self.clock.now(),
            account_id,
            data,
        })
    }
}
