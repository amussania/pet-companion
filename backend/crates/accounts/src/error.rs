//! Errors from the accounts module. The api crate maps each variant to an HTTP status and a
//! stable error code whose user-facing text lives in `docs/copy/`; these Display strings are for
//! operators only and never carry personal data.

/// Everything that can go wrong in the accounts module.
#[derive(Debug, thiserror::Error)]
pub enum AccountsError {
    /// A request field failed validation. The payload names the field, never its value.
    #[error("invalid field: {0}")]
    Invalid(&'static str),
    /// The age gate found a person under 18 and no parental consent came with the sign-up (rule 11).
    #[error("parental consent is required for this sign-up")]
    ConsentRequired,
    /// Under-18 sign-up is switched off by configuration (AV decides; see OPEN_QUESTIONS.md).
    #[error("under-18 sign-up is switched off")]
    MinorSignupsDisabled,
    /// The consent claim is unknown, unverified, expired, already used or does not match.
    #[error("parental consent claim is not valid")]
    ConsentInvalid,
    /// The consent request link is unknown, expired or already used.
    #[error("parental consent request is not valid")]
    ConsentRequestInvalid,
    /// Too many open consent requests for this parent email; older ones must expire first.
    #[error("too many open consent requests for this parent")]
    TooManyConsentRequests,
    /// The parent identity check did not verify the parent.
    #[error("the parent could not be verified")]
    ParentNotVerified,
    /// An account with this email already exists.
    #[error("email already registered")]
    EmailTaken,
    /// Email and password did not match an account.
    #[error("sign-in did not match")]
    LoginFailed,
    /// The password re-check before a sensitive action (deletion) did not match.
    #[error("password re-check did not match")]
    PasswordMismatch,
    /// Too many failed sign-ins; the account is locked for a short while.
    #[error("sign-in temporarily locked")]
    Locked,
    /// No valid session: missing, unknown, expired or revoked token, or wrong password on a
    /// sensitive action.
    #[error("not authorised")]
    Unauthorized,
    /// A port this action needs is not configured (for example the parent verifier).
    #[error("{0} is not configured")]
    Unavailable(&'static str),
    /// Every password-check slot stayed busy for the whole wait (load or a flood of attempts).
    #[error("password checks are saturated")]
    Busy,
    /// The operating system random source failed.
    #[error("random source failed")]
    Randomness,
    /// Password hashing or verification could not run.
    #[error("password hashing failed")]
    Hashing,
    /// A port (object store, cache, verifier, mailer, data source) reported a failure.
    #[error("{port} failed: {detail}")]
    Port {
        /// Which port failed.
        port: &'static str,
        /// Operator detail. Ports must not put personal data here.
        detail: String,
    },
    /// Postgres failed.
    #[error("database error: {0}")]
    Storage(#[from] sqlx::Error),
}
