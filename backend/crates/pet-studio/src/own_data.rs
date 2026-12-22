//! The pet studio's tables as an export-and-delete source (rule 10, X-02): photos, art jobs, the
//! likeness checks, the review audit lines about the account's jobs (and those it wrote as an
//! artist), the painting usage ledger and the artist role.
//!
//! Export gives every stored column, except that object keys are replaced by signed download
//! links (valid for `export_link_ttl`), so the person can fetch their photos and paintings. If a
//! link cannot be made the export still completes, with the link left empty.
//!
//! Deletion removes every studio row of the account inside the accounts deletion transaction.
//! The files themselves go through the accounts module's prefix delete of `accounts/{id}/`,
//! before the transaction and again after it commits.

use crate::ports::MediaStore;
use async_trait::async_trait;
use pet_accounts::{AccountData, AccountsError};
use serde::Serialize;
use sqlx::PgConnection;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Export and deletion for `photos`, `art_jobs`, `artist_queue`, `artist_review_log`,
/// `studio_usage` and `studio_artists`.
pub struct StudioTables {
    media: Arc<dyn MediaStore>,
    link_ttl: Duration,
}

impl StudioTables {
    /// A source that signs export links with `media`, valid for `link_ttl`.
    pub fn new(media: Arc<dyn MediaStore>, link_ttl: Duration) -> Self {
        Self { media, link_ttl }
    }

    fn link(&self, key: Option<&str>) -> Option<String> {
        key.and_then(|k| self.media.signed_url(k, self.link_ttl).ok())
    }
}

#[derive(Serialize)]
struct PhotoRow {
    id: Uuid,
    pet_id: Uuid,
    content_type: String,
    byte_size: i32,
    #[serde(with = "time::serde::rfc3339")]
    uploaded_at: OffsetDateTime,
    download_link: Option<String>,
}

#[derive(Serialize)]
struct JobRow {
    id: Uuid,
    pet_id: Uuid,
    photo_id: Option<Uuid>,
    parent_job_id: Option<Uuid>,
    kind: String,
    pet_mode: String,
    species: String,
    size_hint: Option<String>,
    tweaks: serde_json::Value,
    status: String,
    attempts: i32,
    template: Option<String>,
    template_source: Option<String>,
    art_content_type: Option<String>,
    art_download_link: Option<String>,
    failure_code: Option<String>,
    owner_answer: Option<String>,
    adjustments: serde_json::Value,
    #[serde(with = "time::serde::rfc3339::option")]
    answered_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    finished_at: Option<OffsetDateTime>,
}

#[derive(Serialize)]
struct QueueRow {
    id: Uuid,
    job_id: Uuid,
    unlocked_by: String,
    status: String,
    claimed_by_artist: Option<Uuid>,
    #[serde(with = "time::serde::rfc3339::option")]
    claimed_at: Option<OffsetDateTime>,
    fixed_art_download_link: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    queued_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    returned_at: Option<OffsetDateTime>,
}

#[derive(Serialize)]
struct ReviewRow {
    id: Uuid,
    artist_account_id: Uuid,
    job_id: Option<Uuid>,
    action: String,
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
}

#[derive(Serialize)]
struct UsageRow {
    id: Uuid,
    pet_id: Uuid,
    kind: String,
    job_id: Option<Uuid>,
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
}

#[derive(Serialize)]
struct Section {
    photos: Vec<PhotoRow>,
    paintings: Vec<JobRow>,
    likeness_checks: Vec<QueueRow>,
    review_log: Vec<ReviewRow>,
    painting_usage: Vec<UsageRow>,
    #[serde(with = "time::serde::rfc3339::option")]
    artist_role_granted_at: Option<OffsetDateTime>,
}

#[async_trait]
impl AccountData for StudioTables {
    fn name(&self) -> &'static str {
        "pet_studio"
    }

    fn tables(&self) -> &'static [&'static str] {
        &[
            "photos",
            "art_jobs",
            "artist_queue",
            "artist_review_log",
            "studio_usage",
            "studio_artists",
        ]
    }

    async fn export(
        &self,
        conn: &mut PgConnection,
        account_id: Uuid,
    ) -> Result<serde_json::Value, AccountsError> {
        let photos = sqlx::query_file!("queries/export_photos.sql", account_id)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|p| PhotoRow {
                download_link: self.link(Some(&p.object_key)),
                id: p.id,
                pet_id: p.pet_id,
                content_type: p.content_type,
                byte_size: p.byte_size,
                uploaded_at: p.uploaded_at,
            })
            .collect();
        let paintings = sqlx::query_file!("queries/export_jobs.sql", account_id)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|j| JobRow {
                art_download_link: self.link(j.art_object_key.as_deref()),
                id: j.id,
                pet_id: j.pet_id,
                photo_id: j.photo_id,
                parent_job_id: j.parent_job_id,
                kind: j.kind,
                pet_mode: j.pet_mode,
                species: j.species,
                size_hint: j.size_hint,
                tweaks: j.tweaks,
                status: j.status,
                attempts: j.attempts,
                template: j.template,
                template_source: j.template_source,
                art_content_type: j.art_content_type,
                failure_code: j.failure_code,
                owner_answer: j.owner_answer,
                adjustments: j.adjustments,
                answered_at: j.answered_at,
                created_at: j.created_at,
                started_at: j.started_at,
                finished_at: j.finished_at,
            })
            .collect();
        let likeness_checks = sqlx::query_file!("queries/export_queue.sql", account_id)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|q| QueueRow {
                fixed_art_download_link: self.link(q.fixed_art_object_key.as_deref()),
                id: q.id,
                job_id: q.job_id,
                unlocked_by: q.unlocked_by,
                status: q.status,
                claimed_by_artist: q.claimed_by,
                claimed_at: q.claimed_at,
                queued_at: q.queued_at,
                returned_at: q.returned_at,
            })
            .collect();
        let review_log = sqlx::query_file!("queries/export_review_log.sql", account_id)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|r| ReviewRow {
                id: r.id,
                artist_account_id: r.artist_account_id,
                job_id: r.job_id,
                action: r.action,
                at: r.at,
            })
            .collect();
        let painting_usage = sqlx::query_file!("queries/export_usage.sql", account_id)
            .fetch_all(&mut *conn)
            .await?
            .into_iter()
            .map(|u| UsageRow {
                id: u.id,
                pet_id: u.pet_id,
                kind: u.kind,
                job_id: u.job_id,
                at: u.at,
            })
            .collect();
        let artist_role_granted_at =
            sqlx::query_file!("queries/export_artist_role.sql", account_id)
                .fetch_optional(&mut *conn)
                .await?
                .map(|r| r.granted_at);
        serde_json::to_value(Section {
            photos,
            paintings,
            likeness_checks,
            review_log,
            painting_usage,
            artist_role_granted_at,
        })
        .map_err(|e| AccountsError::Port {
            port: "export",
            detail: e.to_string(),
        })
    }

    async fn delete(&self, conn: &mut PgConnection, account_id: Uuid) -> Result<(), AccountsError> {
        sqlx::query_file!("queries/delete_release_claims.sql", account_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_file!("queries/delete_review_log.sql", account_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_file!("queries/delete_queue.sql", account_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_file!("queries/delete_usage.sql", account_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_file!("queries/delete_jobs.sql", account_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_file!("queries/delete_photos.sql", account_id)
            .execute(&mut *conn)
            .await?;
        sqlx::query_file!("queries/delete_artist_role.sql", account_id)
            .execute(&mut *conn)
            .await?;
        Ok(())
    }
}
