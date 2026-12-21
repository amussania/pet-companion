//! Sign-up (rule 11, X-01). Order matters and is the point of this file:
//!
//! 1. Validate the request shape.
//! 2. Run the age gate. Under 18: refuse unless under-18 sign-up is enabled and a consent claim
//!    came with the request. Nothing has been stored yet.
//! 3. Hash the password (still nothing stored).
//! 4. In one transaction: lock the verified, unused consent record (minors), insert the account,
//!    open the first session. The schema refuses a minor account without a consent id, and a
//!    consent id can back only one account.

use crate::age_gate::{self, AgeBand};
use crate::sessions::{IssuedSession, insert_session};
use crate::{Accounts, AccountsError, MinorSignups, email, password, secrets};
use time::Date;
use uuid::Uuid;

const EMAIL_UNIQUE: &str = "accounts_email_key";
const CONSENT_UNIQUE: &str = "accounts_parental_consent_id_key";

/// Proof, held by the child's device, that a parent gave consent for this sign-up.
#[derive(Debug, Clone)]
pub struct ConsentClaim {
    /// The consent request opened from the child's device.
    pub request_id: Uuid,
    /// The claim secret returned to the child's device when the request was opened.
    pub claim_secret: String,
}

/// A sign-up request.
#[derive(Debug, Clone)]
pub struct SignUp {
    /// Email, as typed.
    pub email: String,
    /// Password, as typed.
    pub password: String,
    /// Date of birth, used for the age gate. Adults: not stored. Minors: only the 18th birthday is stored.
    pub birth_date: Date,
    /// Parental consent claim; required under 18, refused at 18 and over.
    pub consent: Option<ConsentClaim>,
}

pub(crate) fn unique_violation(err: &sqlx::Error) -> Option<&str> {
    match err {
        sqlx::Error::Database(db) if db.is_unique_violation() => db.constraint(),
        _ => None,
    }
}

impl Accounts {
    /// Runs the age gate for `birth` on today's Indian date (rule 11). Stores nothing.
    pub fn age_gate(&self, birth: Date) -> Result<AgeBand, age_gate::AgeGateError> {
        age_gate::evaluate(birth, age_gate::today_in_india(self.clock.now()))
    }

    /// Creates an account and its first session, after the age gate (rule 11).
    pub async fn sign_up(&self, req: SignUp) -> Result<IssuedSession, AccountsError> {
        let now = self.clock.now();
        let email = email::normalise(&req.email).ok_or(AccountsError::Invalid("email"))?;
        if !password::acceptable(&req.password) {
            return Err(AccountsError::Invalid("password"));
        }

        let band = age_gate::evaluate(req.birth_date, age_gate::today_in_india(now))
            .map_err(|_| AccountsError::Invalid("birth_date"))?;
        let claim = match (band, req.consent) {
            (AgeBand::Adult, None) => None,
            (AgeBand::Adult, Some(_)) => return Err(AccountsError::Invalid("consent")),
            (AgeBand::Minor { .. }, _) if self.config.minor_signups == MinorSignups::Disabled => {
                return Err(AccountsError::MinorSignupsDisabled);
            }
            (AgeBand::Minor { .. }, None) => return Err(AccountsError::ConsentRequired),
            (AgeBand::Minor { .. }, Some(claim)) => {
                let hash = secrets::hash_presented(&claim.claim_secret)
                    .ok_or(AccountsError::ConsentInvalid)?;
                Some((claim.request_id, hash))
            }
        };

        let password_hash = self.passwords.hash(req.password).await?;

        let mut tx = self.pool.begin().await?;
        let consent_id = match claim {
            Some((request_id, hash)) => Some(
                sqlx::query_file!("queries/claim_consent.sql", request_id, &hash[..], now)
                    .fetch_optional(&mut *tx)
                    .await?
                    .ok_or(AccountsError::ConsentInvalid)?
                    .id,
            ),
            None => None,
        };
        let (age_band, adult_from) = match band {
            AgeBand::Adult => ("adult", None),
            AgeBand::Minor { adult_from } => ("minor", Some(adult_from)),
        };
        let account_id = Uuid::new_v4();
        let inserted = sqlx::query_file!(
            "queries/insert_account.sql",
            account_id,
            email,
            password_hash,
            age_band,
            adult_from,
            consent_id,
            now
        )
        .execute(&mut *tx)
        .await;
        if let Err(err) = inserted {
            return Err(match unique_violation(&err) {
                Some(EMAIL_UNIQUE) => AccountsError::EmailTaken,
                Some(CONSENT_UNIQUE) => AccountsError::ConsentInvalid,
                _ => AccountsError::Storage(err),
            });
        }
        let session = insert_session(&mut tx, account_id, now, self.config.session_ttl).await?;
        tx.commit().await?;
        Ok(session)
    }
}
