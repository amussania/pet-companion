//! Sessions: sign in, check a bearer token, sign out. Tokens are 32 random bytes given to the
//! client once; only their SHA-256 is stored. Every session expires (`session_ttl`) and can be
//! revoked. Failed sign-ins lock the account briefly after `max_failed_logins` in a row.

use crate::{Accounts, AccountsError, email, password, secrets};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// A new session, returned once to the client.
#[derive(Debug, Clone)]
pub struct IssuedSession {
    /// The account signed in.
    pub account_id: Uuid,
    /// The bearer token. Shown once; only its hash is stored.
    pub token: String,
    /// When the token stops working.
    pub expires_at: OffsetDateTime,
}

/// A request that presented a live session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthedSession {
    /// The session.
    pub session_id: Uuid,
    /// Its account.
    pub account_id: Uuid,
}

/// Stores a new session for `account_id` on `conn` and returns its token.
pub(crate) async fn insert_session(
    conn: &mut PgConnection,
    account_id: Uuid,
    now: OffsetDateTime,
    ttl: time::Duration,
) -> Result<IssuedSession, AccountsError> {
    let secret = secrets::issue()?;
    let expires_at = now + ttl;
    sqlx::query_file!(
        "queries/insert_session.sql",
        Uuid::new_v4(),
        account_id,
        &secret.hash[..],
        now,
        expires_at
    )
    .execute(&mut *conn)
    .await?;
    Ok(IssuedSession {
        account_id,
        token: secret.plaintext,
        expires_at,
    })
}

impl Accounts {
    /// Signs in with email and password and opens a new session.
    ///
    /// An unknown email still runs a full Argon2id check against a dummy hash, so a miss is not
    /// faster than a wrong password. A locked account answers `Locked`, which does reveal that
    /// the email has an account; see docs/OPEN_QUESTIONS.md (2026-12-21, account enumeration).
    pub async fn login(
        &self,
        raw_email: &str,
        raw_password: &str,
    ) -> Result<IssuedSession, AccountsError> {
        let now = self.clock.now();
        let normalised = email::normalise(raw_email);
        let row = match &normalised {
            Some(e) => {
                sqlx::query_file!("queries/find_login.sql", e)
                    .fetch_optional(&self.pool)
                    .await?
            }
            None => None,
        };
        let Some(row) = row else {
            self.passwords
                .verify(raw_password.to_owned(), self.dummy_hash.clone())
                .await?;
            return Err(AccountsError::LoginFailed);
        };
        self.check_password(row.id, raw_password, row.password_hash, now)
            .await
            .map_err(|e| match e {
                AccountsError::PasswordMismatch | AccountsError::Unauthorized => {
                    AccountsError::LoginFailed
                }
                other => other,
            })?;
        let mut tx = self.pool.begin().await?;
        // The reset locks the account row until commit, so a deletion running now either
        // finished first (no row: the sign-in fails) or waits and then removes this session too.
        let reset = sqlx::query_file!("queries/reset_failed_logins.sql", row.id)
            .execute(&mut *tx)
            .await?;
        if reset.rows_affected() == 0 {
            return Err(AccountsError::LoginFailed);
        }
        let session = insert_session(&mut tx, row.id, now, self.config.session_ttl).await?;
        tx.commit().await?;
        Ok(session)
    }

    /// Checks a password for `account_id` under the shared failure limit: the attempt is
    /// reserved before Argon2 runs, so parallel guesses cannot exceed `max_failed_logins` per
    /// lockout window. A password-check slot is taken before the attempt is counted, so a busy
    /// refusal (503) never counts against the person. Returns `Locked` while locked,
    /// `Unauthorized` if the account was deleted meanwhile and `PasswordMismatch` for a wrong
    /// password.
    /// The caller resets the count after a correct password.
    async fn check_password(
        &self,
        account_id: Uuid,
        raw_password: &str,
        stored_hash: String,
        now: OffsetDateTime,
    ) -> Result<(), AccountsError> {
        // The slot comes first, so a request refused as busy never counts as a wrong password.
        let slot = self.passwords.take().await?;
        let reserved = sqlx::query_file!(
            "queries/reserve_password_attempt.sql",
            account_id,
            self.config.max_failed_logins,
            now + self.config.lockout,
            now
        )
        .fetch_optional(&self.pool)
        .await?;
        if reserved.is_none() {
            let exists = sqlx::query_file!("queries/account_exists.sql", account_id)
                .fetch_one(&self.pool)
                .await?
                .exists;
            // Deleted meanwhile (a race with deletion): not a lock.
            return Err(if exists {
                AccountsError::Locked
            } else {
                AccountsError::Unauthorized
            });
        }
        if password::verify(slot, raw_password.to_owned(), stored_hash).await? {
            Ok(())
        } else {
            Err(AccountsError::PasswordMismatch)
        }
    }

    /// Checks a bearer token: it must match a stored session that is neither revoked nor expired.
    pub async fn authenticate(&self, token: &str) -> Result<AuthedSession, AccountsError> {
        let hash = secrets::hash_presented(token).ok_or(AccountsError::Unauthorized)?;
        let row = sqlx::query_file!("queries/authenticate.sql", &hash[..], self.clock.now())
            .fetch_optional(&self.pool)
            .await?
            .ok_or(AccountsError::Unauthorized)?;
        Ok(AuthedSession {
            session_id: row.id,
            account_id: row.account_id,
        })
    }

    /// Signs out: revokes this session at once.
    pub async fn logout(&self, session: AuthedSession) -> Result<(), AccountsError> {
        sqlx::query_file!(
            "queries/revoke_session.sql",
            session.session_id,
            self.clock.now()
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Signs out everywhere: revokes every live session of the account.
    pub async fn logout_everywhere(&self, session: AuthedSession) -> Result<u64, AccountsError> {
        let done = sqlx::query_file!(
            "queries/revoke_all_sessions.sql",
            session.account_id,
            self.clock.now()
        )
        .execute(&self.pool)
        .await?;
        Ok(done.rows_affected())
    }

    /// Deletes sessions that have expired or been revoked, so unusable token hashes are not kept.
    /// Returns how many went.
    pub async fn purge_ended_sessions(&self) -> Result<u64, AccountsError> {
        let done = sqlx::query_file!("queries/purge_ended_sessions.sql", self.clock.now())
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected())
    }

    /// Re-checks the account's password before a sensitive action (deletion). Wrong answers
    /// count toward the same lock as sign-in, so a stolen token cannot guess without limit.
    pub(crate) async fn confirm_password(
        &self,
        account_id: Uuid,
        raw_password: &str,
    ) -> Result<(), AccountsError> {
        let row = sqlx::query_file!("queries/password_hash_by_id.sql", account_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(AccountsError::Unauthorized)?;
        self.check_password(
            account_id,
            raw_password,
            row.password_hash,
            self.clock.now(),
        )
        .await?;
        sqlx::query_file!("queries/reset_failed_logins.sql", account_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
