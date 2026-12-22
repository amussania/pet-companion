//! The tweak step (F-03): "does this look like them?".
//!
//! `LooksRight` and `Adjust` can be given at any time, again and again (an easy fix is always on
//! offer, F-03 grief note), and are never counted. `Repaint` makes a new job whose parent is this
//! one: first from the tweak repaints included with the pet's first painting, then, on a plan that
//! includes repaints, from the plan's repaints in the last 30 days. One live repaint per painting
//! at a time; once a repaint fails or is deleted, the painting can be repainted again.

use crate::Studio;
use crate::error::StudioError;
use crate::jobs::{JobRow, PetMode, tweaks_from, tweaks_json};
use crate::tweaks::Tweaks;
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// The owner's answer to "does this look like them?".
#[derive(Debug, Clone, Copy)]
pub enum Answer {
    /// It looks right.
    LooksRight,
    /// Keep the painting and apply these adjustments when the pet is drawn. Always free.
    Adjust(Tweaks),
    /// Paint it again with these changes (a new job, counted against the limits).
    Repaint(Tweaks),
}

/// What the tweak step did.
#[derive(Debug, Clone, Copy)]
pub struct Answered {
    /// The repaint's job id, for a repaint.
    pub new_job_id: Option<Uuid>,
    /// The job's mode, for the tone of the reply.
    pub mode: PetMode,
}

/// Layers `newer` over `older`: a repaint keeps earlier changes unless the owner changes them.
fn layered(older: Tweaks, newer: Tweaks) -> Tweaks {
    Tweaks {
        coat_colour: newer.coat_colour.or(older.coat_colour),
        eye_colour: newer.eye_colour.or(older.eye_colour),
        markings: newer.markings.or(older.markings),
        ears: newer.ears.or(older.ears),
        body: newer.body.or(older.body),
    }
}

impl Studio {
    /// Records the owner's answer to the tweak step (F-03). See the module notes for the rules.
    pub async fn answer(
        &self,
        account_id: Uuid,
        job_id: Uuid,
        answer: Answer,
    ) -> Result<Answered, StudioError> {
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        Self::lock_account(&mut tx, account_id).await?;
        let job = sqlx::query_file!("queries/lock_owner_job.sql", job_id, account_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StudioError::NotFound)?;
        if job.status != "done" {
            return Err(StudioError::NotReady);
        }
        let mode = PetMode::parse(&job.pet_mode);
        let (label, adjustments, new_job) = match answer {
            Answer::LooksRight => ("looks_right", Tweaks::default(), None),
            Answer::Adjust(t) => {
                if t.is_empty() {
                    return Err(StudioError::Invalid("adjustments"));
                }
                ("adjusted", t, None)
            }
            Answer::Repaint(t) => {
                let live = sqlx::query_file!("queries/live_child_of_job.sql", job_id)
                    .fetch_optional(&mut *tx)
                    .await?;
                if live.is_some() {
                    return Err(StudioError::AlreadyAnswered);
                }
                let photo_id = job.photo_id.ok_or(StudioError::PhotoDeleted)?;
                let kind = self
                    .repaint_kind(&mut tx, account_id, job.pet_id, now)
                    .await?;
                let id = Uuid::new_v4();
                self.insert_job(
                    &mut tx,
                    JobRow {
                        id,
                        account_id,
                        pet_id: job.pet_id,
                        photo_id,
                        parent: Some(job_id),
                        kind,
                        mode: &job.pet_mode,
                        species: &job.species,
                        size: job.size_hint.as_deref(),
                        tweaks: tweaks_json(&layered(tweaks_from(job.tweaks.clone()), t))?,
                    },
                )
                .await?;
                ("repaint_requested", Tweaks::default(), Some(id))
            }
        };
        sqlx::query_file!(
            "queries/record_answer.sql",
            job_id,
            account_id,
            label,
            tweaks_json(&adjustments)?,
            now
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        if let Some(id) = new_job {
            self.queue_after_commit(id).await?;
        }
        Ok(Answered {
            new_job_id: new_job,
            mode,
        })
    }

    /// Which kind of repaint the account may make now, or why not. Counted from the usage
    /// ledger, so deleted repaints still count and failed ones do not.
    async fn repaint_kind(
        &self,
        conn: &mut PgConnection,
        account_id: Uuid,
        pet_id: Uuid,
        now: OffsetDateTime,
    ) -> Result<&'static str, StudioError> {
        let used = sqlx::query_file!("queries/count_tweak_repaints.sql", account_id, pet_id)
            .fetch_one(&mut *conn)
            .await?
            .n;
        if used < self.config.tweak_repaints_included {
            return Ok("tweak_repaint");
        }
        let plan = self
            .ports
            .plans
            .plan_of(account_id)
            .await
            .map_err(|e| StudioError::port("plan lookup", e))?;
        if !plan.is_some_and(|p| self.config.plan_includes_repaints(&p)) {
            return Err(StudioError::TweakRepaintsUsed);
        }
        // QC-NOTE: "a monthly cap" is read as a rolling 30 days, a builder choice; a calendar
        // month in the owner's time zone is the alternative (docs/OPEN_QUESTIONS.md 2026-12-22).
        let since = now - Duration::days(30);
        let recent = sqlx::query_file!("queries/count_recent_repaints.sql", account_id, since)
            .fetch_one(&mut *conn)
            .await?
            .n;
        if recent >= self.config.repaints_per_30_days {
            return Err(StudioError::RepaintLimitReached);
        }
        Ok("repaint")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tweaks::{CoatColour, Ears};

    #[test]
    fn repaints_keep_earlier_changes_unless_changed() {
        let older = Tweaks {
            coat_colour: Some(CoatColour::Golden),
            ears: Some(Ears::Floppy),
            ..Tweaks::default()
        };
        let newer = Tweaks {
            ears: Some(Ears::Upright),
            ..Tweaks::default()
        };
        let both = layered(older, newer);
        assert_eq!(both.coat_colour, Some(CoatColour::Golden));
        assert_eq!(both.ears, Some(Ears::Upright));
    }
}
