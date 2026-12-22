//! The art job worker: takes one queued job, sends its photo to the art generator, stores the
//! painting and picks the body template. The SQS consumer that calls [`Studio::run_job`] comes
//! with backend/crates/jobs; tests call it straight from the fake queue.
//!
//! Safe to run twice for the same message (SQS delivers at least once): only a job that is
//! waiting is started. A failure is recorded as a fixed code on the job, never provider text, and
//! the owner can retry (it is the same job, so it counts against nothing). Nothing here logs a
//! photo, a painting, an object key, a link or a credential: only job ids and fixed codes.
//!
// QC-NOTE: every error after a job starts is recorded as a failure code, but a worker process that
// dies mid-job still leaves the job `running`. The SQS adapter must re-queue jobs stuck in
// `running` past the visibility timeout (or mark them failed) when it lands.

use crate::error::StudioError;
use crate::images;
use crate::ports::{GenError, Image, PaintRequest};
use crate::templates::{self, SizeHint, Species, Template};
use crate::tweaks::Tweaks;
use crate::{Studio, keys};
use uuid::Uuid;

/// Largest painting accepted from the generator or an artist.
pub const MAX_ART_BYTES: usize = 20 * 1024 * 1024;

/// A job the worker has just started.
struct Started {
    job_id: Uuid,
    account_id: Uuid,
    photo_id: Option<Uuid>,
    parent_job_id: Option<Uuid>,
    species: String,
    size_hint: Option<String>,
    tweaks: serde_json::Value,
}

/// What happened to a job the worker was handed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobOutcome {
    /// Painted and stored.
    Done,
    /// Recorded as failed with this code; the owner can retry.
    Failed(&'static str),
    /// Not waiting (already handled, running elsewhere, or deleted): nothing to do.
    Skipped,
}

fn failure_code(e: GenError) -> &'static str {
    match e {
        GenError::Unavailable => "generator_unavailable",
        GenError::Refused => "generator_refused",
        GenError::Failed(_) => "generator_failed",
    }
}

impl Studio {
    /// Runs one art job. Returns what happened. Once the job is started, every later problem
    /// (storage, database, a missing photo) is recorded on the job as a fixed failure code the
    /// owner can retry, so a job is never left `running`. An `Err` means even that record could
    /// not be written (the database is down) and the queue should deliver the message again.
    pub async fn run_job(&self, job_id: Uuid) -> Result<JobOutcome, StudioError> {
        let Some(job) = sqlx::query_file!("queries/start_job.sql", job_id, self.clock.now())
            .fetch_optional(&self.pool)
            .await?
        else {
            return Ok(JobOutcome::Skipped);
        };
        let started = Started {
            job_id,
            account_id: job.account_id,
            photo_id: job.photo_id,
            parent_job_id: job.parent_job_id,
            species: job.species,
            size_hint: job.size_hint,
            tweaks: job.tweaks,
        };
        match self.paint_started(started).await {
            Ok(outcome) => Ok(outcome),
            Err(e) => {
                tracing::warn!(%job_id, error = %e, "art job stopped by a storage or database error");
                self.fail(job_id, "storage_unavailable").await
            }
        }
    }

    async fn paint_started(&self, job: Started) -> Result<JobOutcome, StudioError> {
        let job_id = job.job_id;
        let species = Species::parse(&job.species).ok_or(StudioError::Invalid("species"))?;
        let size = job.size_hint.as_deref().and_then(SizeHint::parse);
        let tweaks: Tweaks = serde_json::from_value(job.tweaks).unwrap_or_default();

        let photo = match self.photo_image(job.photo_id).await? {
            Some(p) => p,
            None => return self.fail(job_id, "photo_missing").await,
        };
        let reference_art = match job.parent_job_id {
            Some(parent) => self.parent_image(parent).await?,
            None => None,
        };
        let request = PaintRequest {
            photo,
            reference_art,
            species,
            size,
            template_candidates: Template::candidates(species),
            tweaks,
        };
        let painting = match self.ports.generator.paint(&request).await {
            Ok(p) => p,
            Err(e) => {
                tracing::info!(%job_id, code = failure_code(e), "art job did not paint");
                return self.fail(job_id, failure_code(e)).await;
            }
        };
        let Ok(kind) = images::check(&painting.image.bytes, None, MAX_ART_BYTES) else {
            return self.fail(job_id, "bad_output").await;
        };
        let (template, source) = templates::choose(
            species,
            size,
            tweaks.body,
            painting.suggested_template.as_deref(),
        );

        // Write the painting while holding the owner's account row (as uploads do), so an account
        // deletion waits for this transaction and its second sweep removes the file; once the
        // account is gone nothing is written at all.
        let mut tx = self.pool.begin().await?;
        match Self::lock_account(&mut tx, job.account_id).await {
            Ok(()) => {}
            Err(StudioError::NotFound) => return Ok(JobOutcome::Skipped),
            Err(e) => return Err(e),
        }
        let key = keys::art(job.account_id);
        self.ports
            .media
            .put(&key, painting.image.bytes, kind.mime())
            .await
            .map_err(|e| StudioError::port("media store", e))?;
        let finished = sqlx::query_file!(
            "queries/finish_job.sql",
            job_id,
            key,
            kind.mime(),
            template.id(),
            source.as_str(),
            self.clock.now()
        )
        .fetch_optional(&mut *tx)
        .await;
        let outcome = match finished {
            Ok(Some(_)) => match tx.commit().await {
                Ok(()) => return Ok(JobOutcome::Done),
                Err(e) => Err(StudioError::from(e)),
            },
            // The job was deleted while painting: keep nothing.
            Ok(None) => Ok(JobOutcome::Skipped),
            Err(e) => Err(e.into()),
        };
        if let Err(e) = self.ports.media.delete(&key).await {
            tracing::warn!(%job_id, error = ?e, "painting object left after an unfinished job");
        }
        outcome
    }

    async fn fail(&self, job_id: Uuid, code: &'static str) -> Result<JobOutcome, StudioError> {
        sqlx::query_file!("queries/fail_job.sql", job_id, code, self.clock.now())
            .execute(&self.pool)
            .await?;
        Ok(JobOutcome::Failed(code))
    }

    async fn photo_image(&self, photo_id: Option<Uuid>) -> Result<Option<Image>, StudioError> {
        let Some(photo_id) = photo_id else {
            return Ok(None);
        };
        let Some(row) = sqlx::query_file!("queries/photo_key.sql", photo_id)
            .fetch_optional(&self.pool)
            .await?
        else {
            return Ok(None);
        };
        self.read_image(&row.object_key).await
    }

    async fn parent_image(&self, parent: Uuid) -> Result<Option<Image>, StudioError> {
        let row = sqlx::query_file!("queries/parent_art.sql", parent)
            .fetch_optional(&self.pool)
            .await?;
        match row.and_then(|r| r.art_object_key) {
            Some(key) => self.read_image(&key).await,
            None => Ok(None),
        }
    }

    async fn read_image(&self, key: &str) -> Result<Option<Image>, StudioError> {
        let bytes = self
            .ports
            .media
            .get(key)
            .await
            .map_err(|e| StudioError::port("media store", e))?;
        Ok(images::sniff(&bytes).map(|kind| Image {
            bytes,
            content_type: kind.mime(),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_codes_are_fixed_values() {
        assert_eq!(failure_code(GenError::Unavailable), "generator_unavailable");
        assert_eq!(failure_code(GenError::Refused), "generator_refused");
        assert_eq!(failure_code(GenError::Failed("x")), "generator_failed");
    }
}
