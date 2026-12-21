//! The accounts service: shared state for sign-up, consent, sessions, export and deletion.
//! The behaviour lives in one file per concern (`signup.rs`, `consent.rs`, `sessions.rs`,
//! `export.rs`, `deletion.rs`).

use crate::clock::Clock;
use crate::own_data::AccountsTables;
use crate::password::PasswordSlots;
use crate::ports::{AccountCache, ConsentMailer, ObjectStore, ParentVerifier};
use crate::{AccountData, AccountsConfig, AccountsError};
use sqlx::PgPool;
use std::sync::Arc;

/// The outside services the accounts module depends on.
#[derive(Clone)]
pub struct Ports {
    /// Verifies the adult giving parental consent (rule 11).
    pub parent_verifier: Arc<dyn ParentVerifier>,
    /// Sends the parental consent link.
    pub consent_mailer: Arc<dyn ConsentMailer>,
    /// Object storage holding account files (S3).
    pub objects: Arc<dyn ObjectStore>,
    /// Caches holding account data (Valkey).
    pub cache: Arc<dyn AccountCache>,
}

/// The accounts module.
pub struct Accounts {
    pub(crate) pool: PgPool,
    pub(crate) config: AccountsConfig,
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) ports: Ports,
    /// Export and delete sources; this module's own tables are always last.
    pub(crate) sources: Vec<Arc<dyn AccountData>>,
    /// A real Argon2id hash checked when a sign-in names an unknown email, so a miss takes as
    /// long as a wrong password and does not reveal which emails have accounts.
    pub(crate) dummy_hash: String,
    /// Caps concurrent Argon2id work so open endpoints cannot exhaust memory.
    pub(crate) passwords: PasswordSlots,
}

impl Accounts {
    /// Builds the service. `other_sources` are the other modules' [`AccountData`] sources; the
    /// accounts module's own tables are added last so they are exported last and deleted last.
    pub async fn new(
        pool: PgPool,
        config: AccountsConfig,
        clock: Arc<dyn Clock>,
        ports: Ports,
        other_sources: Vec<Arc<dyn AccountData>>,
    ) -> Result<Self, AccountsError> {
        let mut sources = other_sources;
        sources.push(Arc::new(AccountsTables));
        let passwords = PasswordSlots::new(
            config.max_concurrent_password_checks,
            config.password_check_wait,
        );
        let dummy_hash = passwords
            .hash("not-a-real-password-for-timing".to_owned())
            .await?;
        Ok(Self {
            passwords,
            pool,
            config,
            clock,
            ports,
            sources,
            dummy_hash,
        })
    }

    /// Every table owned by a registered export and delete source (rule 10 coverage check).
    pub fn covered_tables(&self) -> Vec<&'static str> {
        self.sources
            .iter()
            .flat_map(|s| s.tables().iter().copied())
            .collect()
    }

    /// Holds every password-check slot until the guard drops (tests of the busy path).
    #[cfg(feature = "test-support")]
    pub async fn hold_password_slots(&self) -> impl Drop {
        self.passwords.hold_all().await
    }

    /// The configuration in use.
    pub fn config(&self) -> &AccountsConfig {
        &self.config
    }
}
