//! The pet studio service: shared state. Behaviour lives in one file per concern (`photos.rs`,
//! `jobs.rs`, `worker.rs`, `artist.rs`).

use crate::StudioConfig;
use crate::error::StudioError;
use crate::ports::{ArtGenerator, JobQueue, LikenessUnlock, MediaStore, PlanLookup};
use pet_accounts::clock::Clock;
use sqlx::{PgConnection, PgPool};
use std::sync::Arc;
use uuid::Uuid;

/// The outside services the pet studio depends on.
#[derive(Clone)]
pub struct StudioPorts {
    /// Private photo and painting storage.
    pub media: Arc<dyn MediaStore>,
    /// The art job queue.
    pub queue: Arc<dyn JobQueue>,
    /// The art generator (Gemini Nano Banana 3 in production, a fake in tests).
    pub generator: Arc<dyn ArtGenerator>,
    /// Whether a likeness check is paid for or granted (billing, M8).
    pub likeness: Arc<dyn LikenessUnlock>,
    /// The account's plan (billing, M8).
    pub plans: Arc<dyn PlanLookup>,
}

/// The pet studio module.
pub struct Studio {
    pub(crate) pool: PgPool,
    pub(crate) config: StudioConfig,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) ports: StudioPorts,
}

impl Studio {
    /// Builds the service.
    pub fn new(
        pool: PgPool,
        config: StudioConfig,
        clock: Arc<dyn Clock>,
        ports: StudioPorts,
    ) -> Self {
        Self {
            pool,
            config,
            clock,
            ports,
        }
    }

    /// The configuration in use.
    pub fn config(&self) -> &StudioConfig {
        &self.config
    }

    /// Serialises pet-studio writes for one account (limits are counted, then written, without a
    /// race) and holds the account row against deletion until the transaction ends, so nothing
    /// is written for an account that is being deleted (rule 10). `NotFound` when the account is
    /// already gone.
    pub(crate) async fn lock_account(
        conn: &mut PgConnection,
        account_id: Uuid,
    ) -> Result<(), StudioError> {
        sqlx::query_file!("queries/advisory_lock_account.sql", account_id)
            .fetch_one(&mut *conn)
            .await?;
        sqlx::query_file!("queries/hold_account.sql", account_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(StudioError::NotFound)?;
        Ok(())
    }

    /// A signed link for the owner or an artist, valid for `signed_url_ttl`.
    pub(crate) fn link(&self, key: &str) -> Result<String, StudioError> {
        self.ports
            .media
            .signed_url(key, self.config.signed_url_ttl)
            .map_err(|e| StudioError::port("media store", e))
    }
}
