//! The artist likeness check, from the owner's side (F-04): opting a finished painting in.
//!
//! Opt-in and never required. Only a check that billing says is paid for or granted enters the
//! queue ([`crate::ports::LikenessUnlock`]; in production nothing is unlocked until M8). It enters
//! once: asking twice changes nothing and says so.

use crate::Studio;
use crate::error::StudioError;
use crate::jobs::PetMode;
use uuid::Uuid;

// QC-NOTE: placeholder until AV hires artists and measures their fixes (OPEN_QUESTIONS
// 2026-12-22). No turnaround is promised anywhere until then: nothing reads this into copy or a
// reply, and a test keeps it empty. AV sets it, and the copy that states it, after measuring.
/// How long the artist likeness check is promised to take (F-04). `None`: no promise is made.
pub const LIKENESS_TURNAROUND_PROMISE: Option<std::time::Duration> = None;

/// A likeness check that entered the queue.
#[derive(Debug, Clone, Copy)]
pub struct LikenessRequested {
    /// The queue entry.
    pub entry_id: Uuid,
    /// The job's mode, for the tone of the reply.
    pub mode: PetMode,
}

impl Studio {
    /// Puts a finished painting into the artist likeness check queue (F-04), once.
    pub async fn request_likeness_check(
        &self,
        account_id: Uuid,
        job_id: Uuid,
    ) -> Result<LikenessRequested, StudioError> {
        let mut tx = self.pool.begin().await?;
        Self::lock_account(&mut tx, account_id).await?;
        let job = sqlx::query_file!("queries/lock_owner_job.sql", job_id, account_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StudioError::NotFound)?;
        if job.status != "done" {
            return Err(StudioError::NotReady);
        }
        let existing = sqlx::query_file!("queries/queue_entry_of_job.sql", job_id)
            .fetch_optional(&mut *tx)
            .await?;
        if existing.is_some() {
            return Err(StudioError::LikenessAlreadyRequested);
        }
        // QC-NOTE: the unlock is asked inside the transaction (the job row is locked, so a double
        // tap waits and then finds the entry). M8's adapter must be quick, idempotent per job and
        // must not consume a purchase until this transaction commits.
        let unlock = self
            .ports
            .likeness
            .unlock(account_id, job_id)
            .await
            .map_err(|e| StudioError::port("likeness unlock", e))?
            .ok_or(StudioError::LikenessNotUnlocked)?;
        let entry = sqlx::query_file!(
            "queries/insert_queue_entry.sql",
            Uuid::new_v4(),
            job_id,
            account_id,
            unlock.as_str(),
            self.clock.now()
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(StudioError::LikenessAlreadyRequested)?;
        tx.commit().await?;
        Ok(LikenessRequested {
            entry_id: entry.id,
            mode: PetMode::parse(&job.pet_mode),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::LIKENESS_TURNAROUND_PROMISE;

    #[test]
    fn no_turnaround_is_promised_until_av_measures_one() {
        assert_eq!(LIKENESS_TURNAROUND_PROMISE, None);
    }
}
