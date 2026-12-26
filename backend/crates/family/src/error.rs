//! Errors from the family module. The api crate maps each variant to an HTTP status and a stable
//! code whose user-facing text lives in `docs/copy/`. These Display strings are for operators
//! only and never carry a name, an invite code or what anyone did.

use pet_accounts::ports::PortError;

/// Everything that can go wrong in the family module.
#[derive(Debug, thiserror::Error)]
pub enum FamilyError {
    /// A request field failed validation. Names the field, never its value.
    #[error("invalid field: {0}")]
    Invalid(&'static str),
    /// No such circle for this account (also used for other people's, so ids cannot be probed).
    #[error("not found")]
    NotFound,
    /// The owner's plan has no family circle, or no plan is known.
    #[error("plan has no family circle")]
    NotInPlan,
    /// This pet already has a circle.
    #[error("circle already exists")]
    CircleExists,
    /// Members and open invites already fill the places the owner's plan gives.
    #[error("circle is full")]
    CircleFull,
    /// The invite is unknown, used, called off, unanswered or has run out. One answer for all of
    /// them, so a code or id cannot be probed.
    #[error("invite is not valid")]
    InviteInvalid,
    /// The account is already in the circle, or its answer is waiting for the owner.
    #[error("already in the circle")]
    AlreadyMember,
    /// Somebody in the circle already goes by this name.
    #[error("name is taken")]
    NameTaken,
    /// The plan lookup is not configured (fails closed).
    #[error("{0} is not configured")]
    Unavailable(&'static str),
    /// The plan lookup failed. Operator detail only; never personal data.
    #[error("{port} failed: {detail}")]
    Port {
        /// Which port.
        port: &'static str,
        /// Operator detail.
        detail: String,
    },
    /// Postgres failed.
    #[error("database error: {0}")]
    Storage(sqlx::Error),
}

impl FamilyError {
    /// Maps a port error to a family error for the named port.
    pub(crate) fn port(port: &'static str, err: PortError) -> Self {
        match err {
            PortError::NotConfigured => Self::Unavailable(port),
            PortError::Failed(detail) => Self::Port { port, detail },
        }
    }
}

impl From<sqlx::Error> for FamilyError {
    /// A row this one points at (an account being deleted, a circle just closed) has gone: that
    /// is "not found", not a fault.
    fn from(err: sqlx::Error) -> Self {
        match &err {
            sqlx::Error::Database(db) if db.is_foreign_key_violation() => Self::NotFound,
            _ => Self::Storage(err),
        }
    }
}
