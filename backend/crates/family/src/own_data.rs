//! The family tables as an export-and-delete source (rule 10, X-02).
//!
//! Export gives the account's own share: circles it owns, its place in each circle, invites it
//! sent or answered, and the care it gave. Other people's names, answers and care are theirs and
//! are not in it. The invite code is stored only as a hash and is left out, like the password.
//!
//! Deletion removes the account from every circle, with the care it gave there. Circles it owns
//! close for everyone in them; the other people's accounts are untouched.

use async_trait::async_trait;
use pet_accounts::{AccountData, AccountsError};
use serde::Serialize;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// Export and deletion for `family_circles`, `family_members`, `family_invites` and `care_events`.
pub struct FamilyTables;

#[derive(Serialize)]
struct CircleRow {
    id: Uuid,
    pet_id: Uuid,
    pet_mode: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Serialize)]
struct MemberRow {
    id: Uuid,
    circle_id: Uuid,
    display_name: String,
    #[serde(with = "time::serde::rfc3339")]
    agreed_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    joined_at: OffsetDateTime,
}

#[derive(Serialize)]
struct InviteRow {
    id: Uuid,
    circle_id: Uuid,
    sent_by_you: bool,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
    /// The name you gave, when you answered it.
    display_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    accepted_at: Option<OffsetDateTime>,
}

#[derive(Serialize)]
struct CareRow {
    id: Uuid,
    member_id: Uuid,
    kind: String,
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
}

#[derive(Serialize)]
struct Section {
    circles_you_own: Vec<CircleRow>,
    your_memberships: Vec<MemberRow>,
    invites: Vec<InviteRow>,
    care_you_gave: Vec<CareRow>,
}

#[async_trait]
impl AccountData for FamilyTables {
    fn name(&self) -> &'static str {
        "family"
    }

    fn tables(&self) -> &'static [&'static str] {
        &[
            "family_circles",
            "family_members",
            "family_invites",
            "care_events",
        ]
    }

    async fn export(
        &self,
        conn: &mut PgConnection,
        account_id: Uuid,
    ) -> Result<serde_json::Value, AccountsError> {
        let section = Section {
            circles_you_own: sqlx::query_file_as!(
                CircleRow,
                "queries/export_circles.sql",
                account_id
            )
            .fetch_all(&mut *conn)
            .await?,
            your_memberships: sqlx::query_file_as!(
                MemberRow,
                "queries/export_members.sql",
                account_id
            )
            .fetch_all(&mut *conn)
            .await?,
            invites: sqlx::query_file_as!(InviteRow, "queries/export_invites.sql", account_id)
                .fetch_all(&mut *conn)
                .await?,
            care_you_gave: sqlx::query_file_as!(CareRow, "queries/export_care.sql", account_id)
                .fetch_all(&mut *conn)
                .await?,
        };
        serde_json::to_value(section).map_err(|e| AccountsError::Port {
            port: "export",
            detail: e.to_string(),
        })
    }

    async fn delete(&self, conn: &mut PgConnection, account_id: Uuid) -> Result<(), AccountsError> {
        // The account row is already held for deletion, and other family writes hold an account
        // before a circle, so the two wait for each other in turn and never in a ring. Care lines
        // go with their member, and a closed circle takes the rest.
        sqlx::query_file!("queries/delete_answers.sql", account_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_file!("queries/delete_memberships.sql", account_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_file!("queries/delete_circles.sql", account_id)
            .execute(&mut *conn)
            .await?;
        Ok(())
    }
}
