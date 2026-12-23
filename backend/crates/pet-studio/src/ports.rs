//! Ports: what the pet studio needs from the outside world, as traits so providers can be swapped
//! and tests use fakes (`testing`, test builds only).
//!
//! Production adapters that exist in M3 are below. Every one that cannot do its job refuses
//! (fails closed): no object store means no upload, no queue means no job, no billing means no
//! paid likeness check and no plan repaints. Nothing is ever granted because a port is missing.

use crate::templates::{SizeHint, Species, Template};
use crate::tweaks::Tweaks;
use async_trait::async_trait;
use pet_accounts::ports::PortError;
use time::Duration;
use uuid::Uuid;

/// Private object storage for photos and paintings (S3 behind CloudFront in production).
///
/// Keys always start `accounts/{account_id}/studio/`, so the accounts module's prefix delete
/// (`pet_accounts::ports::ObjectStore`) removes them with the account. Nothing is public.
#[async_trait]
pub trait MediaStore: Send + Sync {
    /// Stores `bytes` at `key` with its MIME type. Private; never a public ACL.
    async fn put(
        &self,
        key: &str,
        bytes: Vec<u8>,
        content_type: &'static str,
    ) -> Result<(), PortError>;
    /// Reads the object at `key` (for the worker sending a photo to the generator).
    async fn get(&self, key: &str) -> Result<Vec<u8>, PortError>;
    /// Deletes the object at `key` and its stored versions. Idempotent.
    async fn delete(&self, key: &str) -> Result<(), PortError>;
    /// A signed link to `key` that stops working after `ttl` (CloudFront signed URL). Made
    /// locally, without a network call. Never logged.
    fn signed_url(&self, key: &str, ttl: Duration) -> Result<String, PortError>;
}

/// The art job queue (SQS in production). Messages carry only the job id.
#[async_trait]
pub trait JobQueue: Send + Sync {
    /// Queues the job for a worker. Delivery is at least once; the worker skips a job that is not
    /// waiting, so a repeat is harmless.
    async fn enqueue(&self, job_id: Uuid) -> Result<(), PortError>;
}

/// An image handed to or returned by the generator.
#[derive(Clone)]
pub struct Image {
    /// The bytes.
    pub bytes: Vec<u8>,
    /// Its MIME type, read from the bytes.
    pub content_type: &'static str,
}

impl std::fmt::Debug for Image {
    // Image bytes are never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Image")
            .field("content_type", &self.content_type)
            .field("len", &self.bytes.len())
            .finish()
    }
}

/// What the generator is asked to paint. Every text input is a fixed choice, never free text.
#[derive(Debug, Clone)]
pub struct PaintRequest {
    /// The owner's photo.
    pub photo: Image,
    /// The painting being tweaked, for a tweak repaint.
    pub reference_art: Option<Image>,
    /// Species, as the owner told us.
    pub species: Species,
    /// Size, as the owner told us.
    pub size: Option<SizeHint>,
    /// The body templates the generator may choose between.
    pub template_candidates: &'static [Template],
    /// Changes the painting must make.
    pub tweaks: Tweaks,
}

/// What the generator painted.
#[derive(Debug, Clone)]
pub struct Painting {
    /// The painting.
    pub image: Image,
    /// The template id the generator named, if any (checked against the candidates).
    pub suggested_template: Option<String>,
}

/// Why painting failed. Fixed values only: no provider text, URL, key or image content.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum GenError {
    /// No generator is configured, or the provider is unreachable, rate limited or overloaded.
    #[error("art generator unavailable")]
    Unavailable,
    /// The provider declined to paint this photo (a safety filter).
    #[error("art generator refused the request")]
    Refused,
    /// The provider failed in some other way; the code is a fixed operator label.
    #[error("art generator failed: {0}")]
    Failed(&'static str),
}

/// Paints a pet from a photo (F-03). Real adapter: [`crate::gemini::GeminiArtGenerator`].
#[async_trait]
pub trait ArtGenerator: Send + Sync {
    /// Paints the pet. Must never log the photo, the painting or any credential.
    async fn paint(&self, request: &PaintRequest) -> Result<Painting, GenError>;
}

/// How a likeness check was unlocked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unlock {
    /// A verified one-time purchase of `likeness_check` (M8).
    Payment,
    /// Granted by the team (for example a goodwill gesture).
    Grant,
}

impl Unlock {
    /// Database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Payment => "payment",
            Self::Grant => "grant",
        }
    }
}

/// Decides whether an account may put a painting into the artist queue (F-04). Billing (M8)
/// supplies the real one; it must answer from a verified purchase or grant, never from the client.
#[async_trait]
pub trait LikenessUnlock: Send + Sync {
    /// `Ok(Some(_))` when this job's check is paid for or granted, `Ok(None)` when it is not.
    async fn unlock(&self, account_id: Uuid, job_id: Uuid) -> Result<Option<Unlock>, PortError>;
}

/// The account's current plan id (`companion`, `family`, `forever_smart`), from billing (M8).
#[async_trait]
pub trait PlanLookup: Send + Sync {
    /// `Ok(None)` when no paid plan is known.
    async fn plan_of(&self, account_id: Uuid) -> Result<Option<String>, PortError>;
}

/// Media store for M3 production: no S3 adapter is configured (no AWS credentials yet), so every
/// upload is refused ("not available") and nothing is ever written. The accounts module's
/// `NoObjectsWrittenYet` stays truthful because of this.
///
// QC-NOTE: the S3 + CloudFront adapter must implement this trait and
// pet_accounts::ports::ObjectStore together, in one change, before production writes any object.
// crate::local_media::LocalMedia does both for local mode only.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoMediaStoreYet;

#[async_trait]
impl MediaStore for NoMediaStoreYet {
    async fn put(&self, _: &str, _: Vec<u8>, _: &'static str) -> Result<(), PortError> {
        Err(PortError::NotConfigured)
    }
    async fn get(&self, _: &str) -> Result<Vec<u8>, PortError> {
        Err(PortError::NotConfigured)
    }
    async fn delete(&self, _: &str) -> Result<(), PortError> {
        // Nothing was ever written, so there is nothing to delete.
        Ok(())
    }
    fn signed_url(&self, _: &str, _: Duration) -> Result<String, PortError> {
        Err(PortError::NotConfigured)
    }
}

/// Job queue for M3 production: no SQS adapter yet, so no job is created ("not available").
///
// QC-NOTE: the SQS adapter and its worker (backend/crates/jobs) come later; the worker logic is
// pet_studio::worker::run_job and is tested against the fake queue.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoJobQueueYet;

#[async_trait]
impl JobQueue for NoJobQueueYet {
    async fn enqueue(&self, _: Uuid) -> Result<(), PortError> {
        Err(PortError::NotConfigured)
    }
}

/// Likeness unlock until billing lands (M8): nothing is unlocked, so no job can enter the
/// artist queue in production. Never a free paid service.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoLikenessPaymentsYet;

#[async_trait]
impl LikenessUnlock for NoLikenessPaymentsYet {
    async fn unlock(&self, _: Uuid, _: Uuid) -> Result<Option<Unlock>, PortError> {
        Err(PortError::NotConfigured)
    }
}

/// Plan lookup until billing lands (M8): no paid plan is known, so only the first painting and
/// its included tweak repaints are available; plan repaints are not.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoBillingYet;

#[async_trait]
impl PlanLookup for NoBillingYet {
    async fn plan_of(&self, _: Uuid) -> Result<Option<String>, PortError> {
        Ok(None)
    }
}
