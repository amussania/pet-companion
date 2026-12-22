//! Errors from the pet studio. The api crate maps each variant to an HTTP status and a stable
//! code whose user-facing text lives in `docs/copy/`. These Display strings are for operators
//! only and never carry personal data, photo contents, URLs or keys.

use pet_accounts::ports::PortError;

/// Everything that can go wrong in the pet studio.
#[derive(Debug, thiserror::Error)]
pub enum StudioError {
    /// A request field failed validation. Names the field, never its value.
    #[error("invalid field: {0}")]
    Invalid(&'static str),
    /// No such photo or job for this account (also used for someone else's, so ids cannot be probed).
    #[error("not found")]
    NotFound,
    /// The photo is bigger than the configured limit.
    #[error("photo too large")]
    PhotoTooLarge,
    /// The bytes are not a JPEG, PNG or WebP image, or do not match the declared type.
    #[error("unsupported image")]
    UnsupportedImage,
    /// The pet already has the configured number of photos.
    #[error("too many photos for this pet")]
    TooManyPhotos,
    /// The account has painted as many pets as the configured limit allows.
    #[error("painted pets limit reached")]
    PetLimitReached,
    /// This pet already has its first painting.
    #[error("first painting already made")]
    FirstPaintingUsed,
    /// The included tweak repaints are used and the plan includes no further repaints.
    #[error("included tweak repaints used")]
    TweakRepaintsUsed,
    /// The plan's repaints for this period are used.
    #[error("repaint limit reached")]
    RepaintLimitReached,
    /// The painting is not finished, so this step cannot run yet.
    #[error("painting not ready")]
    NotReady,
    /// A repaint of this painting is already on its way (or done); repaint that one instead.
    #[error("repaint already requested")]
    AlreadyAnswered,
    /// The job cannot be retried (it did not fail, or it ran out of attempts).
    #[error("job cannot be retried")]
    CannotRetry,
    /// A likeness check for this painting was already requested (it enters the queue once).
    #[error("likeness check already requested")]
    LikenessAlreadyRequested,
    /// The likeness check for this painting is not paid for or granted.
    #[error("likeness check not unlocked")]
    LikenessNotUnlocked,
    /// The painting's source photo was deleted, so it cannot be repainted.
    #[error("source photo deleted")]
    PhotoDeleted,
    /// The account holds no artist role.
    #[error("artist role required")]
    NotArtist,
    /// Nothing is waiting in the artist queue.
    #[error("artist queue is empty")]
    QueueEmpty,
    /// The queue entry is not claimed by this artist (or is in a state that does not allow this).
    #[error("queue entry not claimed by this artist")]
    NotClaimed,
    /// The artist tried to return a check without a fixed painting.
    #[error("no fixed painting uploaded")]
    NoFixUploaded,
    /// A port this action needs is not configured in this deployment (fails closed).
    #[error("{0} is not configured")]
    Unavailable(&'static str),
    /// A port failed. Operator detail only; never personal data.
    #[error("{port} failed: {detail}")]
    Port {
        /// Which port.
        port: &'static str,
        /// Operator detail.
        detail: String,
    },
    /// Postgres failed.
    #[error("database error: {0}")]
    Storage(#[from] sqlx::Error),
}

impl StudioError {
    /// Maps a port error to a studio error for the named port.
    pub(crate) fn port(port: &'static str, err: PortError) -> Self {
        match err {
            PortError::NotConfigured => Self::Unavailable(port),
            PortError::Failed(detail) => Self::Port { port, detail },
        }
    }
}
