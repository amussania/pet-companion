//! The accounts module's own tables as an [`AccountData`] source: the account, its sessions and
//! the parental consent record (with its request) behind a minor account.

use crate::{AccountData, AccountsError};
use async_trait::async_trait;
use serde::Serialize;
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// Export and deletion for `accounts`, `sessions`, `parental_consents` and
/// `parental_consent_requests`.
pub(crate) struct AccountsTables;

#[derive(Serialize)]
struct AccountRow {
    id: Uuid,
    email: String,
    age_band: String,
    adult_from: Option<Date>,
    parental_consent_id: Option<Uuid>,
    failed_logins: i32,
    #[serde(with = "time::serde::rfc3339::option")]
    locked_until: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    // QC-NOTE: the password hash is the one stored value left out of the export: it is a
    // security secret, not information about the person. Named here so the omission is explicit.
    password: &'static str,
}

#[derive(Serialize)]
struct ConsentRow {
    id: Uuid,
    request_id: Uuid,
    parent_email: String,
    verification_method: String,
    verification_reference: String,
    #[serde(with = "time::serde::rfc3339")]
    given_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    requested_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    request_expires_at: OffsetDateTime,
}

#[derive(Serialize)]
struct SessionRow {
    id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    revoked_at: Option<OffsetDateTime>,
}

#[derive(Serialize)]
struct Section {
    account: AccountRow,
    parental_consent: Option<ConsentRow>,
    sessions: Vec<SessionRow>,
}

const PASSWORD_NOTE: &str = "stored only as a one-way Argon2id hash, which is not exported";

fn to_json<T: Serialize>(value: &T) -> Result<serde_json::Value, AccountsError> {
    serde_json::to_value(value).map_err(|e| AccountsError::Port {
        port: "export",
        detail: e.to_string(),
    })
}

#[async_trait]
impl AccountData for AccountsTables {
    fn name(&self) -> &'static str {
        "accounts"
    }

    fn tables(&self) -> &'static [&'static str] {
        &[
            "accounts",
            "sessions",
            "parental_consents",
            "parental_consent_requests",
        ]
    }

    async fn export(
        &self,
        conn: &mut PgConnection,
        account_id: Uuid,
    ) -> Result<serde_json::Value, AccountsError> {
        let a = sqlx::query_file!("queries/export_account.sql", account_id)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(AccountsError::Unauthorized)?;
        let account = AccountRow {
            id: a.id,
            email: a.email,
            age_band: a.age_band,
            adult_from: a.adult_from,
            parental_consent_id: a.parental_consent_id,
            failed_logins: a.failed_logins,
            locked_until: a.locked_until,
            created_at: a.created_at,
            password: PASSWORD_NOTE,
        };
        let parental_consent = sqlx::query_file!("queries/export_consent.sql", account_id)
            .fetch_optional(&mut *conn)
            .await?
            .map(|c| ConsentRow {
                id: c.id,
                request_id: c.request_id,
                parent_email: c.parent_email,
                verification_method: c.verification_method,
                verification_reference: c.verification_reference,
                given_at: c.given_at,
                requested_at: c.requested_at,
                request_expires_at: c.request_expires_at,
            });
        let sessions = sqlx::query_file!("queries/export_sessions.sql", account_id)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|s| SessionRow {
                id: s.id,
                created_at: s.created_at,
                expires_at: s.expires_at,
                revoked_at: s.revoked_at,
            })
            .collect();
        to_json(&Section {
            account,
            parental_consent,
            sessions,
        })
    }

    async fn delete(&self, conn: &mut PgConnection, account_id: Uuid) -> Result<(), AccountsError> {
        let Some(row) = sqlx::query_file!("queries/lock_account_for_delete.sql", account_id)
            .fetch_optional(&mut *conn)
            .await?
        else {
            return Ok(());
        };
        sqlx::query_file!("queries/delete_account.sql", account_id)
            .execute(&mut *conn)
            .await?;
        if let Some(consent_id) = row.parental_consent_id {
            sqlx::query_file!("queries/delete_consent.sql", consent_id)
                .execute(&mut *conn)
                .await?;
        }
        Ok(())
    }
}
