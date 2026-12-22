//! Account deletion (rule 10, X-02): the full, honest delete AV asked for on 2026-12-21.
//!
//! Order:
//! 1. Re-check the password. Wrong answers count toward the sign-in lock, so a stolen token
//!    alone cannot guess its way to a deletion.
//! 2. Delete the account's objects (S3) and purge its caches. Both are idempotent; if either
//!    fails, nothing in Postgres has changed and the person can simply try again.
//! 3. In one transaction: lock the account row (a second, parallel delete waits, then finds
//!    nothing and gets 401), every source deletes its rows (other modules first, this module's
//!    own tables last; sessions go with the account, so every token stops working), and a receipt with
//!    no personal data is written.
//! 4. Purge caches and sweep objects once more, in case anything was cached or uploaded between
//!    step 2 and the commit. The account is already gone by now, so a failure here is logged, not
//!    reported as a failed deletion (the person must never be told "try again" about a delete
//!    that happened).
//!
//! Deletion is permanent. The response says so; the device shows the confirmation (M4).
//!
//! M3: pet-studio uploads hold the account row (FOR KEY SHARE) from before the object is written
//! until their commit, so a deletion waits for them and the step 4 sweep removes what they wrote;
//! once the row is gone no upload can start. QC-NOTE: the post-commit purge and sweep still need
//! a durable retry instead of a log line.

use crate::ports::PortError;
use crate::{Accounts, AccountsError, sessions::AuthedSession};
use time::OffsetDateTime;
use uuid::Uuid;

/// Proof of a completed deletion.
#[derive(Debug, Clone, Copy)]
pub struct DeletionReceipt {
    /// Receipt id (not linked to the deleted account).
    pub receipt_id: Uuid,
    /// When the deletion completed (UTC).
    pub deleted_at: OffsetDateTime,
    /// Always true: there is no undo, no grace period and no soft delete.
    pub permanent: bool,
}

fn port_error(port: &'static str, err: PortError) -> AccountsError {
    match err {
        PortError::NotConfigured => AccountsError::Unavailable(port),
        PortError::Failed(detail) => AccountsError::Port { port, detail },
    }
}

impl Accounts {
    /// Permanently deletes the signed-in account and everything it owns (rule 10).
    pub async fn delete_account(
        &self,
        session: AuthedSession,
        raw_password: &str,
    ) -> Result<DeletionReceipt, AccountsError> {
        let account_id = session.account_id;
        self.confirm_password(account_id, raw_password).await?;

        self.ports
            .objects
            .delete_account_objects(account_id)
            .await
            .map_err(|e| port_error("object store", e))?;
        self.ports
            .cache
            .purge_account(account_id)
            .await
            .map_err(|e| port_error("cache", e))?;

        let now = self.clock.now();
        let receipt_id = Uuid::new_v4();
        let mut tx = self.pool.begin().await?;
        let locked = sqlx::query_file!("queries/lock_account_for_delete.sql", account_id)
            .fetch_optional(&mut *tx)
            .await?;
        if locked.is_none() {
            // A parallel deletion finished first: nothing is left, and no second receipt.
            return Err(AccountsError::Unauthorized);
        }
        for source in self.sources.iter() {
            source.delete(&mut tx, account_id).await?;
        }
        sqlx::query_file!("queries/insert_deletion_receipt.sql", receipt_id, now)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;

        if let Err(e) = self.ports.cache.purge_account(account_id).await {
            tracing::warn!(error = %port_error("cache", e), "cache purge after deletion failed");
        }
        // Sweep the account's objects again: an upload that held the account row (pet studio,
        // M3) committed its object before this deletion could lock the row, possibly after the
        // first sweep. Uploads cannot start once the row is gone (they hold it with FOR KEY SHARE).
        // QC-NOTE: a failure here is logged, not reported (the account is gone); a durable retry
        // queue for both post-commit sweeps is still to come.
        if let Err(e) = self.ports.objects.delete_account_objects(account_id).await {
            tracing::warn!(error = %port_error("object store", e), "object sweep after deletion failed");
        }
        Ok(DeletionReceipt {
            receipt_id,
            deleted_at: now,
            permanent: true,
        })
    }
}
