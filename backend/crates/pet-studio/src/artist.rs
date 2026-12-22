//! The artist likeness check, from the artist's side (F-04): the queue, claiming, the review
//! view, uploading a fix, releasing and returning.
//!
//! Artists are a role (`studio_artists`); no API grants it and no account is seeded. Every call
//! checks the role, and every view and change writes an audit line (who, which job, what, when)
//! in the same transaction as the read or write it records, so neither can happen without the
//! other. A refused attempt by an artist (a job they do not hold the claim on) is written on its
//! own, so probing leaves a trace. An artist sees only the job they hold the claim on: its photo and paintings through
//! short-lived signed links, and the owner's fixed choices. No email, pet name, mode, memories or
//! other pets.

use crate::error::StudioError;
use crate::images::{self, ImageRejection};
use crate::tweaks::Tweaks;
use crate::worker::MAX_ART_BYTES;
use crate::{Studio, keys};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// An audited action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    ListQueue,
    Claim,
    View,
    UploadFix,
    Release,
    Return,
    RefusedView,
    RefusedChange,
}

impl Action {
    fn as_str(self) -> &'static str {
        match self {
            Self::ListQueue => "list_queue",
            Self::Claim => "claim",
            Self::View => "view",
            Self::UploadFix => "upload_fix",
            Self::Release => "release",
            Self::Return => "return",
            Self::RefusedView => "refused_view",
            Self::RefusedChange => "refused_change",
        }
    }
}

/// A queue entry as an artist sees it: ids and times only.
#[derive(Debug, Clone)]
pub struct QueueEntry {
    /// Queue entry id.
    pub entry_id: Uuid,
    /// The job to check.
    pub job_id: Uuid,
    /// `waiting` or `claimed`.
    pub status: String,
    /// When it entered the queue (UTC).
    pub queued_at: OffsetDateTime,
    /// When this artist claimed it, if they did.
    pub claimed_at: Option<OffsetDateTime>,
}

/// What an artist sees of a claimed job.
#[derive(Debug, Clone)]
pub struct ArtistJobView {
    /// The job.
    pub job_id: Uuid,
    /// Species.
    pub species: String,
    /// Size, if the owner said.
    pub size_hint: Option<String>,
    /// The body template.
    pub template: Option<String>,
    /// Changes the owner asked for in the painting.
    pub tweaks: Tweaks,
    /// Adjustments the owner kept.
    pub adjustments: Tweaks,
    /// The owner's photo, unless they deleted it. Signed, short-lived.
    pub photo_url: Option<String>,
    /// The painting. Signed, short-lived.
    pub art_url: Option<String>,
    /// The artist's fix so far. Signed, short-lived.
    pub fixed_art_url: Option<String>,
}

impl Studio {
    /// Whether the account holds the artist role. No API grants it (AV grants it by hand).
    pub async fn is_artist(&self, account_id: Uuid) -> Result<bool, StudioError> {
        Ok(sqlx::query_file!("queries/is_artist.sql", account_id)
            .fetch_optional(&self.pool)
            .await?
            .is_some())
    }

    /// Checks the role and writes the audit line, inside the caller's transaction.
    async fn audit(
        &self,
        conn: &mut PgConnection,
        artist: Uuid,
        job_id: Option<Uuid>,
        action: Action,
    ) -> Result<(), StudioError> {
        sqlx::query_file!("queries/is_artist.sql", artist)
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(StudioError::NotArtist)?;
        sqlx::query_file!(
            "queries/insert_review_log.sql",
            Uuid::new_v4(),
            artist,
            job_id,
            action.as_str(),
            self.clock.now()
        )
        .execute(&mut *conn)
        .await?;
        Ok(())
    }

    /// Records a refused attempt by an artist on its own (the refused action's transaction has
    /// rolled back), then returns `NotClaimed`. A caller without the role gets `NotArtist` and
    /// no line (there is no artist to attribute it to).
    async fn refused(&self, artist: Uuid, job_id: Uuid, action: Action) -> StudioError {
        match self.is_artist(artist).await {
            Ok(true) => {}
            Ok(false) => return StudioError::NotArtist,
            Err(e) => return e,
        }
        if let Err(e) = sqlx::query_file!(
            "queries/insert_refusal_log.sql",
            Uuid::new_v4(),
            artist,
            job_id,
            action.as_str(),
            self.clock.now()
        )
        .execute(&self.pool)
        .await
        {
            tracing::warn!(%job_id, error = %e, "refused artist attempt could not be logged");
        }
        StudioError::NotClaimed
    }

    /// The waiting queue, oldest first, plus the entries this artist holds. Audited.
    pub async fn artist_queue(&self, artist: Uuid) -> Result<Vec<QueueEntry>, StudioError> {
        let mut tx = self.pool.begin().await?;
        self.audit(&mut tx, artist, None, Action::ListQueue).await?;
        let rows = sqlx::query_file!("queries/list_queue.sql", artist)
            .fetch_all(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(rows
            .into_iter()
            .map(|r| QueueEntry {
                entry_id: r.id,
                job_id: r.job_id,
                status: r.status,
                queued_at: r.queued_at,
                claimed_at: r.claimed_at,
            })
            .collect())
    }

    /// Claims the oldest waiting entry. Two artists claiming at once get different entries.
    /// Audited (the claim line names the job).
    pub async fn claim_next(&self, artist: Uuid) -> Result<QueueEntry, StudioError> {
        let mut tx = self.pool.begin().await?;
        // Role first, so a non-artist never touches the queue.
        sqlx::query_file!("queries/is_artist.sql", artist)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StudioError::NotArtist)?;
        let r = sqlx::query_file!("queries/claim_next.sql", artist, self.clock.now())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(StudioError::QueueEmpty)?;
        self.audit(&mut tx, artist, Some(r.job_id), Action::Claim)
            .await?;
        tx.commit().await?;
        Ok(QueueEntry {
            entry_id: r.id,
            job_id: r.job_id,
            status: r.status,
            queued_at: r.queued_at,
            claimed_at: r.claimed_at,
        })
    }

    /// The claimed job's photo, paintings and the owner's fixed choices. Audited; refused unless
    /// this artist holds the claim.
    pub async fn artist_view(
        &self,
        artist: Uuid,
        job_id: Uuid,
    ) -> Result<ArtistJobView, StudioError> {
        let mut tx = self.pool.begin().await?;
        let Some(entry) = sqlx::query_file!("queries/lock_claimed_entry.sql", job_id, artist)
            .fetch_optional(&mut *tx)
            .await?
        else {
            drop(tx);
            return Err(self.refused(artist, job_id, Action::RefusedView).await);
        };
        self.audit(&mut tx, artist, Some(job_id), Action::View)
            .await?;
        let j = sqlx::query_file!("queries/artist_job_view.sql", job_id)
            .fetch_one(&mut *tx)
            .await?;
        tx.commit().await?;
        let link = |k: &Option<String>| -> Result<Option<String>, StudioError> {
            k.as_deref().map(|k| self.link(k)).transpose()
        };
        Ok(ArtistJobView {
            job_id,
            photo_url: link(&j.photo_object_key)?,
            art_url: link(&j.art_object_key)?,
            fixed_art_url: link(&entry.fixed_art_object_key)?,
            species: j.species,
            size_hint: j.size_hint,
            template: j.template,
            tweaks: serde_json::from_value(j.tweaks).unwrap_or_default(),
            adjustments: serde_json::from_value(j.adjustments).unwrap_or_default(),
        })
    }

    /// Stores the artist's fixed painting for a claimed job (replacing an earlier fix). The image
    /// is checked from its bytes. Audited.
    pub async fn upload_fix(
        &self,
        artist: Uuid,
        job_id: Uuid,
        declared_type: Option<&str>,
        bytes: Vec<u8>,
    ) -> Result<(), StudioError> {
        let kind = images::check(&bytes, declared_type, MAX_ART_BYTES).map_err(|r| match r {
            ImageRejection::Size => StudioError::PhotoTooLarge,
            ImageRejection::Type => StudioError::UnsupportedImage,
        })?;
        let mut tx = self.pool.begin().await?;
        let Some(entry) = sqlx::query_file!("queries/lock_claimed_entry.sql", job_id, artist)
            .fetch_optional(&mut *tx)
            .await?
        else {
            drop(tx);
            return Err(self.refused(artist, job_id, Action::RefusedChange).await);
        };
        self.audit(&mut tx, artist, Some(job_id), Action::UploadFix)
            .await?;
        // Under the owner's prefix, so the owner's account deletion removes it.
        let key = keys::art(entry.account_id);
        sqlx::query_file!("queries/set_fixed_art.sql", entry.id, key)
            .execute(&mut *tx)
            .await?;
        self.ports
            .media
            .put(&key, bytes, kind.mime())
            .await
            .map_err(|e| StudioError::port("media store", e))?;
        if let Err(e) = tx.commit().await {
            if let Err(cleanup) = self.ports.media.delete(&key).await {
                tracing::warn!(%job_id, error = ?cleanup, "fix object left after a failed commit");
            }
            return Err(e.into());
        }
        if let Some(old) = entry.fixed_art_object_key
            && let Err(e) = self.ports.media.delete(&old).await
        {
            tracing::warn!(%job_id, error = ?e, "replaced fix object could not be deleted");
        }
        Ok(())
    }

    /// Gives the claim back so another artist can take it. Audited.
    pub async fn release(&self, artist: Uuid, job_id: Uuid) -> Result<(), StudioError> {
        let mut tx = self.pool.begin().await?;
        let Some(entry) = sqlx::query_file!("queries/lock_claimed_entry.sql", job_id, artist)
            .fetch_optional(&mut *tx)
            .await?
        else {
            drop(tx);
            return Err(self.refused(artist, job_id, Action::RefusedChange).await);
        };
        self.audit(&mut tx, artist, Some(job_id), Action::Release)
            .await?;
        sqlx::query_file!("queries/release_entry.sql", entry.id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Returns the check to the owner with the fixed painting. Refused until a fix is uploaded.
    /// Audited.
    pub async fn return_check(&self, artist: Uuid, job_id: Uuid) -> Result<(), StudioError> {
        let mut tx = self.pool.begin().await?;
        let Some(entry) = sqlx::query_file!("queries/lock_claimed_entry.sql", job_id, artist)
            .fetch_optional(&mut *tx)
            .await?
        else {
            drop(tx);
            return Err(self.refused(artist, job_id, Action::RefusedChange).await);
        };
        self.audit(&mut tx, artist, Some(job_id), Action::Return)
            .await?;
        if entry.fixed_art_object_key.is_none() {
            return Err(StudioError::NoFixUploaded);
        }
        sqlx::query_file!("queries/return_entry.sql", entry.id, self.clock.now())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }
}
