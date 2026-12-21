//! Verified parental consent (rule 11, X-01).
//!
//! 1. The child's device, after the age gate said "under 18", opens a request with the parent's
//!    email. The device gets a claim secret; the parent gets an emailed one-time link.
//! 2. The parent opens the link and completes the identity check (`ParentVerifier`). Only then is
//!    a consent record written: who gave it (email and verified identity reference), how, and when.
//! 3. The child's sign-up presents the claim secret; one consent backs one account.
//!
//! Requests expire after `consent_request_ttl`; expired, unused requests are purged.

use crate::ports::{ConsentInvite, PortError};
use crate::signup::unique_violation;
use crate::{Accounts, AccountsError, MinorSignups, email, secrets};
use time::OffsetDateTime;
use uuid::Uuid;

/// Returned to the child's device when a consent request is opened.
#[derive(Debug, Clone)]
pub struct ConsentRequestCreated {
    /// The request.
    pub request_id: Uuid,
    /// Kept on the child's device and sent with sign-up. Shown once; only its hash is stored.
    pub claim_secret: String,
    /// When the request (and the parent's link) expires.
    pub expires_at: OffsetDateTime,
}

/// Returned to the parent when consent is recorded.
#[derive(Debug, Clone, Copy)]
pub struct ParentConsentGiven {
    /// The consent record.
    pub consent_id: Uuid,
    /// When it was given (UTC).
    pub given_at: OffsetDateTime,
}

/// Most consent requests one parent email may have open at once, so the unauthenticated
/// request endpoint cannot be used to flood an inbox.
// QC-NOTE: 3 is a builder default, not an AV decision. Per-IP and per-device limits belong at the
// edge (WAF rate rule) or with device attestation; see docs/OPEN_QUESTIONS.md (2026-12-21).
pub const MAX_OPEN_CONSENT_REQUESTS_PER_PARENT: i64 = 3;

/// Longest wait for the mailer or the parent verifier before giving up as "unavailable".
const PORT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

const CONSENT_PER_REQUEST: &str = "parental_consents_request_id_key";

fn port_error(port: &'static str, err: PortError) -> AccountsError {
    match err {
        PortError::NotConfigured => AccountsError::Unavailable(port),
        PortError::Failed(detail) => AccountsError::Port { port, detail },
    }
}

/// Runs a port call with [`PORT_TIMEOUT`].
async fn with_timeout<T>(
    port: &'static str,
    call: impl std::future::Future<Output = Result<T, PortError>>,
) -> Result<T, AccountsError> {
    match tokio::time::timeout(PORT_TIMEOUT, call).await {
        Ok(result) => result.map_err(|e| port_error(port, e)),
        Err(_) => Err(AccountsError::Port {
            port,
            detail: "timed out".into(),
        }),
    }
}

impl Accounts {
    /// Opens a parental consent request and emails the parent their link (rule 11). Nothing
    /// about the child is stored. If the email cannot be sent, the request is removed again.
    /// At most [`MAX_OPEN_CONSENT_REQUESTS_PER_PARENT`] requests per parent email are open.
    pub async fn request_parental_consent(
        &self,
        raw_parent_email: &str,
    ) -> Result<ConsentRequestCreated, AccountsError> {
        if self.config.minor_signups == MinorSignups::Disabled {
            return Err(AccountsError::MinorSignupsDisabled);
        }
        let parent_email =
            email::normalise(raw_parent_email).ok_or(AccountsError::Invalid("parent_email"))?;
        let now = self.clock.now();
        let expires_at = now + self.config.consent_request_ttl;
        let email_token = secrets::issue()?;
        let claim_secret = secrets::issue()?;
        let request_id = Uuid::new_v4();

        let mut tx = self.pool.begin().await?;
        sqlx::query_file!("queries/lock_parent_email.sql", parent_email)
            .fetch_one(&mut *tx)
            .await?;
        let open = sqlx::query_file!("queries/count_open_consent_requests.sql", parent_email, now)
            .fetch_one(&mut *tx)
            .await?
            .open;
        if open >= MAX_OPEN_CONSENT_REQUESTS_PER_PARENT {
            return Err(AccountsError::TooManyConsentRequests);
        }
        sqlx::query_file!(
            "queries/insert_consent_request.sql",
            request_id,
            parent_email,
            &email_token.hash[..],
            &claim_secret.hash[..],
            now,
            expires_at
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;

        // The email goes out after the commit, so no transaction waits on the mail provider.
        let invite = ConsentInvite {
            parent_email,
            request_id,
            email_token: email_token.plaintext,
            expires_at,
        };
        // QC-NOTE: if the client disconnects between the commit and the send, or the provider
        // accepted the email but answered after the timeout, the request is left unsent or is
        // removed under a delivered link. A durable outbox (SQS, CLAUDE.md s3) replaces this when
        // the email provider lands; until then NoConsentMailer means no request is ever stored.
        if let Err(e) =
            with_timeout("consent mailer", self.ports.consent_mailer.send(&invite)).await
        {
            if let Err(cleanup) =
                sqlx::query_file!("queries/delete_consent_request.sql", request_id)
                    .execute(&self.pool)
                    .await
            {
                tracing::warn!(error = %cleanup, "could not remove an unsent consent request");
            }
            return Err(e);
        }
        Ok(ConsentRequestCreated {
            request_id,
            claim_secret: claim_secret.plaintext,
            expires_at,
        })
    }

    /// The parent's side: checks the emailed link, runs the identity check, and records consent
    /// with who gave it, how they were verified and when (rule 11). Refused while under-18
    /// sign-up is switched off, so no parent identity is stored that could never be used.
    pub async fn give_parental_consent(
        &self,
        request_id: Uuid,
        email_token: &str,
        identity_evidence: &str,
    ) -> Result<ParentConsentGiven, AccountsError> {
        if self.config.minor_signups == MinorSignups::Disabled {
            return Err(AccountsError::MinorSignupsDisabled);
        }
        let token_hash =
            secrets::hash_presented(email_token).ok_or(AccountsError::ConsentRequestInvalid)?;
        if identity_evidence.is_empty() || identity_evidence.len() > 4096 {
            return Err(AccountsError::Invalid("identity_evidence"));
        }
        let now = self.clock.now();
        let request = sqlx::query_file!(
            "queries/find_open_consent_request.sql",
            request_id,
            &token_hash[..],
            now
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or(AccountsError::ConsentRequestInvalid)?;
        // No transaction is open while the provider runs.
        // QC-NOTE: two taps at once both reach the verifier (only one consent is recorded). If the
        // chosen provider charges per check, claim the request atomically before calling it.
        let verified = with_timeout(
            "parent verifier",
            self.ports
                .parent_verifier
                .verify(request.id, &request.parent_email, identity_evidence),
        )
        .await?
        .ok_or(AccountsError::ParentNotVerified)?;
        let method_ok = (1..=64).contains(&verified.method.len());
        let reference_ok = (1..=256).contains(&verified.reference.len());
        if !method_ok || !reference_ok {
            return Err(AccountsError::Port {
                port: "parent verifier",
                detail: "malformed verification result".into(),
            });
        }
        // Time of consent is taken after the identity check, which can take a while.
        let now = self.clock.now();
        let consent_id = Uuid::new_v4();
        let inserted = sqlx::query_file!(
            "queries/insert_consent.sql",
            consent_id,
            request.id,
            request.parent_email,
            verified.method,
            verified.reference,
            now
        )
        .execute(&self.pool)
        .await;
        match inserted {
            Ok(done) if done.rows_affected() == 0 => Err(AccountsError::ConsentRequestInvalid),
            Ok(_) => Ok(ParentConsentGiven {
                consent_id,
                given_at: now,
            }),
            // A parallel consent for the same request won, or the request was purged meanwhile.
            Err(err)
                if unique_violation(&err) == Some(CONSENT_PER_REQUEST)
                    || is_foreign_key_violation(&err) =>
            {
                Err(AccountsError::ConsentRequestInvalid)
            }
            Err(err) => Err(err.into()),
        }
    }

    /// Deletes expired consent requests that no account uses, with any unused consent on them,
    /// so a parent's email is not kept past its purpose. Returns how many requests went.
    pub async fn purge_expired_consent_requests(&self) -> Result<u64, AccountsError> {
        let done = sqlx::query_file!(
            "queries/purge_expired_consent_requests.sql",
            self.clock.now()
        )
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }
}

fn is_foreign_key_violation(err: &sqlx::Error) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.is_foreign_key_violation())
}
