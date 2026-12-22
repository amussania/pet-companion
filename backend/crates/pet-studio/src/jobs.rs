//! Art jobs from the owner's side (F-03): the first painting, the job view, retries and
//! deleting a painting. The tweak step is in `answer.rs`; the likeness opt-in in `likeness.rs`.
//!
//! Limits come from [`crate::StudioConfig`] and the plan from billing (M8), never from code, and
//! are counted from the usage ledger (`studio_usage`), so deleting a painting never gives a limit
//! back. A job is queued only after the transaction that creates it commits; if the queue then
//! refuses, the job is recorded as failed (`queue_unavailable`) and the owner can retry.

use crate::Studio;
use crate::error::StudioError;
use crate::templates::{SizeHint, Species};
use crate::tweaks::Tweaks;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// Home or Forever (X-04): chooses the tone of the copy shown with a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PetMode {
    /// The pet is alive.
    Home,
    /// The pet has passed away.
    Forever,
}

impl PetMode {
    /// Database value.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Forever => "forever",
        }
    }

    /// Parses a database value. Anything unknown is treated as Forever, the gentler tone.
    pub fn parse(raw: &str) -> Self {
        if raw == "home" {
            Self::Home
        } else {
            Self::Forever
        }
    }
}

/// A request for a pet's first painting.
#[derive(Debug, Clone, Copy)]
pub struct NewPainting {
    /// The pet.
    pub pet_id: Uuid,
    /// One of the owner's photos of this pet.
    pub photo_id: Uuid,
    /// Home or Forever.
    pub mode: PetMode,
    /// Species, as the owner told us.
    pub species: Species,
    /// Size, if the owner said.
    pub size: Option<SizeHint>,
}

/// The likeness check on a job, as its owner sees it.
#[derive(Debug, Clone)]
pub struct LikenessView {
    /// `waiting`, `claimed` (an artist is working on it) or `returned`.
    pub status: String,
    /// The artist's fixed painting, once returned.
    pub fixed_art_url: Option<String>,
}

/// A job as its owner sees it.
#[derive(Debug, Clone)]
pub struct JobView {
    /// Job id.
    pub job_id: Uuid,
    /// The pet.
    pub pet_id: Uuid,
    /// The source photo, unless it was deleted.
    pub photo_id: Option<Uuid>,
    /// The painting this one repaints, if any.
    pub parent_job_id: Option<Uuid>,
    /// `first_painting`, `tweak_repaint` or `repaint`.
    pub kind: String,
    /// Home or Forever.
    pub mode: PetMode,
    /// `queued`, `running`, `done` or `failed`.
    pub status: String,
    /// The body template, once painted.
    pub template: Option<String>,
    /// Where the template came from.
    pub template_source: Option<String>,
    /// The painting, once done.
    pub art_url: Option<String>,
    /// A fixed failure code, when failed.
    pub failure_code: Option<String>,
    /// Whether a retry is allowed now.
    pub can_retry: bool,
    /// The changes this painting was asked to make.
    pub tweaks: Tweaks,
    /// The owner's answer to the tweak step, if given.
    pub owner_answer: Option<String>,
    /// Adjustments kept without a repaint.
    pub adjustments: Tweaks,
    /// The likeness check, if requested.
    pub likeness: Option<LikenessView>,
    /// When the job was created (UTC).
    pub created_at: OffsetDateTime,
}

/// Reads stored tweaks; stored values were validated on the way in, so anything unreadable shows
/// as no tweaks.
pub(crate) fn tweaks_from(value: serde_json::Value) -> Tweaks {
    serde_json::from_value(value).unwrap_or_default()
}

/// Tweaks as stored JSON.
pub(crate) fn tweaks_json(t: &Tweaks) -> Result<serde_json::Value, StudioError> {
    serde_json::to_value(t).map_err(|_| StudioError::Invalid("tweaks"))
}

/// The fields of a new job row.
pub(crate) struct JobRow<'a> {
    pub id: Uuid,
    pub account_id: Uuid,
    pub pet_id: Uuid,
    pub photo_id: Uuid,
    pub parent: Option<Uuid>,
    pub kind: &'static str,
    pub mode: &'a str,
    pub species: &'a str,
    pub size: Option<&'a str>,
    pub tweaks: serde_json::Value,
}

impl Studio {
    /// Writes a new job and its usage ledger line, inside the caller's transaction. The job is
    /// queued by [`Studio::queue_after_commit`] once that transaction has committed.
    pub(crate) async fn insert_job(
        &self,
        conn: &mut PgConnection,
        row: JobRow<'_>,
    ) -> Result<(), StudioError> {
        let now = self.clock.now();
        sqlx::query_file!(
            "queries/insert_job.sql",
            row.id,
            row.account_id,
            row.pet_id,
            row.photo_id,
            row.parent,
            row.kind,
            row.mode,
            row.species,
            row.size,
            row.tweaks,
            now
        )
        .execute(&mut *conn)
        .await?;
        sqlx::query_file!(
            "queries/insert_usage.sql",
            Uuid::new_v4(),
            row.account_id,
            row.pet_id,
            row.kind,
            row.id,
            now
        )
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Queues a committed, waiting job. If the queue refuses, the job is recorded as failed
    /// (`queue_unavailable`, retryable, never counted) and the caller gets "not available".
    pub(crate) async fn queue_after_commit(&self, job_id: Uuid) -> Result<(), StudioError> {
        let Err(e) = self.ports.queue.enqueue(job_id).await else {
            return Ok(());
        };
        if let Err(db) =
            sqlx::query_file!("queries/mark_queue_failed.sql", job_id, self.clock.now())
                .execute(&self.pool)
                .await
        {
            tracing::warn!(%job_id, error = %db, "could not record a refused enqueue");
        }
        Err(StudioError::port("job queue", e))
    }

    /// Starts a pet's first painting (included with the plan; one per pet, deleted or not, and
    /// at most `max_pets_painted` pets per account). Returns the job id; the painting runs in
    /// the background.
    pub async fn start_first_painting(
        &self,
        account_id: Uuid,
        req: NewPainting,
    ) -> Result<Uuid, StudioError> {
        let mut tx = self.pool.begin().await?;
        Self::lock_account(&mut tx, account_id).await?;
        let photo = sqlx::query_file!("queries/get_photo.sql", req.photo_id, account_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StudioError::NotFound)?;
        if photo.pet_id != req.pet_id {
            return Err(StudioError::Invalid("photo_id"));
        }
        let used = sqlx::query_file!("queries/first_painting_used.sql", account_id, req.pet_id)
            .fetch_optional(&mut *tx)
            .await?;
        if used.is_some() {
            return Err(StudioError::FirstPaintingUsed);
        }
        let painted = sqlx::query_file!("queries/count_painted_pets.sql", account_id)
            .fetch_one(&mut *tx)
            .await?
            .n;
        if painted >= self.config.max_pets_painted {
            return Err(StudioError::PetLimitReached);
        }
        let id = Uuid::new_v4();
        self.insert_job(
            &mut tx,
            JobRow {
                id,
                account_id,
                pet_id: req.pet_id,
                photo_id: req.photo_id,
                parent: None,
                kind: "first_painting",
                mode: req.mode.as_str(),
                species: req.species.as_str(),
                size: req.size.map(SizeHint::as_str),
                tweaks: tweaks_json(&Tweaks::default())?,
            },
        )
        .await?;
        tx.commit().await?;
        self.queue_after_commit(id).await?;
        Ok(id)
    }

    /// The owner's job, with fresh signed links for any paintings.
    pub async fn job(&self, account_id: Uuid, job_id: Uuid) -> Result<JobView, StudioError> {
        let r = sqlx::query_file!("queries/get_job.sql", job_id, account_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(StudioError::NotFound)?;
        let art_url = match &r.art_object_key {
            Some(k) => Some(self.link(k)?),
            None => None,
        };
        let likeness = match r.likeness_status {
            Some(status) => {
                let fixed_art_url = match (status.as_str(), &r.fixed_art_object_key) {
                    ("returned", Some(k)) => Some(self.link(k)?),
                    _ => None,
                };
                Some(LikenessView {
                    status,
                    fixed_art_url,
                })
            }
            None => None,
        };
        Ok(JobView {
            job_id: r.id,
            pet_id: r.pet_id,
            photo_id: r.photo_id,
            parent_job_id: r.parent_job_id,
            kind: r.kind,
            mode: PetMode::parse(&r.pet_mode),
            can_retry: r.status == "failed" && r.attempts < self.config.max_generation_attempts,
            status: r.status,
            template: r.template,
            template_source: r.template_source,
            art_url,
            failure_code: r.failure_code,
            tweaks: tweaks_from(r.tweaks),
            owner_answer: r.owner_answer,
            adjustments: tweaks_from(r.adjustments),
            likeness,
            created_at: r.created_at,
        })
    }

    /// Puts a failed job back on the queue if it has attempts left. A retry is the same job, so
    /// it never counts against any limit.
    pub async fn retry(&self, account_id: Uuid, job_id: Uuid) -> Result<(), StudioError> {
        let mut tx = self.pool.begin().await?;
        Self::lock_account(&mut tx, account_id).await?;
        let retried = sqlx::query_file!(
            "queries/retry_job.sql",
            job_id,
            account_id,
            self.config.max_generation_attempts
        )
        .fetch_optional(&mut *tx)
        .await?;
        if retried.is_none() {
            // Someone else's job, or no such job, is simply not found.
            let owned = sqlx::query_file!("queries/lock_owner_job.sql", job_id, account_id)
                .fetch_optional(&mut *tx)
                .await?;
            return Err(if owned.is_some() {
                StudioError::CannotRetry
            } else {
                StudioError::NotFound
            });
        }
        tx.commit().await?;
        self.queue_after_commit(job_id).await
    }

    /// Deletes a painting the owner no longer wants, with an artist's fix of it and its
    /// likeness check. The job row and then its queue entry are locked (so an artist's fix upload
    /// in progress finishes first and its file is seen), the files go first, inside the
    /// transaction, so a storage failure changes nothing and the owner can try again. The usage
    /// ledger keeps its line: deleting never gives a limit back.
    pub async fn delete_job(&self, account_id: Uuid, job_id: Uuid) -> Result<(), StudioError> {
        let mut tx = self.pool.begin().await?;
        Self::lock_account(&mut tx, account_id).await?;
        let art = sqlx::query_file!("queries/lock_job_art_key.sql", job_id, account_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StudioError::NotFound)?
            .art_object_key;
        let fix = sqlx::query_file!("queries/lock_queue_fix_key.sql", job_id)
            .fetch_optional(&mut *tx)
            .await?
            .and_then(|q| q.fixed_art_object_key);
        for key in [art, fix].into_iter().flatten() {
            self.ports
                .media
                .delete(&key)
                .await
                .map_err(|e| StudioError::port("media store", e))?;
        }
        sqlx::query_file!("queries/delete_job.sql", job_id, account_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_modes_read_as_the_gentler_tone() {
        assert_eq!(PetMode::parse("home"), PetMode::Home);
        assert_eq!(PetMode::parse("forever"), PetMode::Forever);
        assert_eq!(PetMode::parse("?"), PetMode::Forever);
    }
}
