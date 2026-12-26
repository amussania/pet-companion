//! Ports: what the accounts module needs from the outside world, as traits so providers can be
//! swapped and tests can use fakes (`testing` module, test builds only).
//!
//! Production adapters that exist in M2 are below. Each one that cannot do its job refuses
//! (fails closed) rather than pretending: a missing parent verifier means no under-18 sign-up,
//! never an unverified one.

use async_trait::async_trait;
use time::OffsetDateTime;
use uuid::Uuid;

/// Why a port call did not succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PortError {
    /// No provider is configured for this port in this deployment.
    NotConfigured,
    /// The provider failed. Operator detail only; never personal data.
    Failed(String),
}

/// A parent whose identity and adulthood were verified.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedParent {
    /// How the parent was verified (for example the provider's name). Stored in the consent record.
    pub method: String,
    /// The provider's reference for this verification. Stored in the consent record.
    pub reference: String,
}

/// Verifies that the person giving parental consent is an identifiable adult (rule 11).
///
// QC-NOTE: which method counts as "verified" under the India DPDP rules (for example DigiLocker
// or another age/identity token) is AV's decision; see docs/OPEN_QUESTIONS.md. Until a provider is
// chosen the api runs with `NoParentVerifier`, so under-18 sign-up cannot complete at all.
#[async_trait]
pub trait ParentVerifier: Send + Sync {
    /// Checks `evidence` (an opaque value from the provider's flow) for the parent at
    /// `parent_email`, for consent request `request_id`. An adapter must only accept evidence
    /// bound to that request (for example a provider session started for it), so one check
    /// cannot be replayed for another request. `Ok(None)` means the provider looked and did not
    /// verify the parent.
    async fn verify(
        &self,
        request_id: Uuid,
        parent_email: &str,
        evidence: &str,
    ) -> Result<Option<VerifiedParent>, PortError>;
}

/// The parental consent link sent to the parent.
#[derive(Debug, Clone)]
pub struct ConsentInvite {
    /// Where to send it.
    pub parent_email: String,
    /// The consent request.
    pub request_id: Uuid,
    /// One-time secret proving the parent received the email. Never logged.
    pub email_token: String,
    /// When the request expires.
    pub expires_at: OffsetDateTime,
}

/// Delivers the parental consent email.
#[async_trait]
pub trait ConsentMailer: Send + Sync {
    /// Sends the invite. The email text comes from `docs/copy/` in the adapter.
    async fn send(&self, invite: &ConsentInvite) -> Result<(), PortError>;
}

/// Object storage (S3) holding files that belong to an account under `accounts/{id}/`.
#[async_trait]
pub trait ObjectStore: Send + Sync {
    /// Deletes every object, and every stored version of it, under the account's prefix.
    /// Must be idempotent: deleting an empty prefix succeeds.
    async fn delete_account_objects(&self, account_id: Uuid) -> Result<(), PortError>;
}

/// Caches (Valkey) that may hold data about an account.
#[async_trait]
pub trait AccountCache: Send + Sync {
    /// Removes every cached entry about the account. Idempotent.
    async fn purge_account(&self, account_id: Uuid) -> Result<(), PortError>;
}

/// Parent verifier used until AV chooses a provider: verifies no one, so under-18 sign-up
/// fails closed with a clear "not available" error.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoParentVerifier;

#[async_trait]
impl ParentVerifier for NoParentVerifier {
    async fn verify(
        &self,
        _request_id: Uuid,
        _parent_email: &str,
        _evidence: &str,
    ) -> Result<Option<VerifiedParent>, PortError> {
        Err(PortError::NotConfigured)
    }
}

/// Mailer used until an email provider is set up: sends nothing and says so, so a consent
/// request is never created that the parent could not receive.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoConsentMailer;

#[async_trait]
impl ConsentMailer for NoConsentMailer {
    async fn send(&self, _invite: &ConsentInvite) -> Result<(), PortError> {
        Err(PortError::NotConfigured)
    }
}

/// Object store while no module writes objects in production: there is nothing to delete.
///
// QC-NOTE: M3 (pet-studio) is the first module that writes objects, but its production media store
// is pet_studio::ports::NoMediaStoreYet, which refuses every upload, so this stays truthful. The
// S3 adapter must implement this trait and pet_studio::ports::MediaStore together, in one change,
// before production writes any object. Local mode uses pet_studio::local_media::LocalMedia for
// both, and tests use pet_studio::testing::MemoryMedia.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoObjectsWrittenYet;

#[async_trait]
impl ObjectStore for NoObjectsWrittenYet {
    async fn delete_account_objects(&self, _account_id: Uuid) -> Result<(), PortError> {
        Ok(())
    }
}

/// Cache for M2, where no module caches account data yet (Valkey arrives with presence in M5).
///
// QC-NOTE: replace with the Valkey adapter in the change that first caches account data.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoCacheYet;

#[async_trait]
impl AccountCache for NoCacheYet {
    async fn purge_account(&self, _account_id: Uuid) -> Result<(), PortError> {
        Ok(())
    }
}

/// The account's current plan id (`companion`, `family`, `forever_smart`), from billing (M8).
#[async_trait]
pub trait PlanLookup: Send + Sync {
    /// `Ok(None)` when no paid plan is known.
    async fn plan_of(&self, account_id: Uuid) -> Result<Option<String>, PortError>;
}

/// Plan lookup until billing lands (M8): no paid plan is known, so nothing that
/// needs a plan is given: no repaints beyond the included ones, and no family circle.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoBillingYet;

#[async_trait]
impl PlanLookup for NoBillingYet {
    async fn plan_of(&self, _: Uuid) -> Result<Option<String>, PortError> {
        Ok(None)
    }
}
