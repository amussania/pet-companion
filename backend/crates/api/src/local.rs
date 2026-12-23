//! Local mode for one developer's machine (AV, 2026-12-23: the M4 phone run uses a local backend
//! behind an HTTPS tunnel). It swaps the refusing S3 and SQS stand-ins for a folder on disk
//! ([`LocalMedia`]) and a queue inside this process, so a phone can send a photo and get a
//! painting back.
//!
//! It is on only when `PET_LOCAL_MEDIA_DIR` is set and not empty. Otherwise [`choose_storage`]
//! returns exactly the production ports: every upload and every new painting is refused and
//! nothing is written.
//!
// QC-NOTE: the queue lives in memory. Stopping the service forgets waiting jobs and leaves one
// that was being painted "running"; neither can be retried from the app. The durable queue and
// the stale-job sweep come with the SQS adapter (docs/OPEN_QUESTIONS.md, 2026-12-22 and 23).

use crate::config::ConfigError;
use async_trait::async_trait;
use pet_accounts::clock::Clock;
use pet_accounts::ports::{NoObjectsWrittenYet, ObjectStore, PortError};
use pet_studio::Studio;
use pet_studio::local_media::LocalMedia;
use pet_studio::ports::{JobQueue, MediaStore, NoJobQueueYet, NoMediaStoreYet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use uuid::Uuid;

/// Turns local mode on: the folder (a full path, outside the repository) photos are kept in.
pub const MEDIA_DIR_VAR: &str = "PET_LOCAL_MEDIA_DIR";
/// The HTTPS address the phone reaches this backend at (the tunnel). Needed to make links.
pub const PUBLIC_URL_VAR: &str = "PET_PUBLIC_BASE_URL";
/// How long the worker waits before trying a job again when the database is down.
pub const RETRY_AFTER: Duration = Duration::from_secs(5);

/// Where photos, paintings and painting jobs go.
pub struct Storage {
    /// For the pet studio and the account export.
    pub media: Arc<dyn MediaStore>,
    /// For account deletion. Always the same store as `media`.
    pub objects: Arc<dyn ObjectStore>,
    /// For new paintings.
    pub queue: Arc<dyn JobQueue>,
    /// Set only in local mode.
    pub local: Option<Local>,
}

/// What the service must also run in local mode.
pub struct Local {
    /// Answers signed links ([`crate::router_with_local_media`]).
    pub media: Arc<LocalMedia>,
    /// Feeds the worker ([`paint_jobs`]).
    pub jobs: UnboundedReceiver<Uuid>,
}

/// The in-process job queue. It carries only the job id, as SQS will.
struct LocalQueue(UnboundedSender<Uuid>);

#[async_trait]
impl JobQueue for LocalQueue {
    async fn enqueue(&self, job_id: Uuid) -> Result<(), PortError> {
        self.0
            .send(job_id)
            .map_err(|_| PortError::Failed("the local worker has stopped".into()))
    }
}

/// Chooses the storage ports from the environment, read through `get`: production's refusing ones
/// unless `PET_LOCAL_MEDIA_DIR` is set and not empty. Refuses a relative folder, which could be
/// inside the repository, and one that cannot be created.
pub fn choose_storage(
    get: impl Fn(&str) -> Option<String>,
    clock: Arc<dyn Clock>,
) -> Result<Storage, ConfigError> {
    let Some(dir) = get(MEDIA_DIR_VAR).filter(|dir| !dir.trim().is_empty()) else {
        return Ok(Storage {
            media: Arc::new(NoMediaStoreYet),
            objects: Arc::new(NoObjectsWrittenYet),
            queue: Arc::new(NoJobQueueYet),
            local: None,
        });
    };
    let dir = Path::new(&dir);
    if !dir.is_absolute() {
        return Err(ConfigError::Invalid(MEDIA_DIR_VAR));
    }
    let media = LocalMedia::open(dir, get(PUBLIC_URL_VAR).as_deref(), clock)
        .map_err(|_| ConfigError::Invalid(MEDIA_DIR_VAR))?;
    let media = Arc::new(media);
    let (sender, jobs) = unbounded_channel();
    Ok(Storage {
        media: media.clone(),
        objects: media.clone(),
        queue: Arc::new(LocalQueue(sender)),
        local: Some(Local { media, jobs }),
    })
}

/// The local worker: paints queued jobs one at a time until the queue closes. When the database
/// is down it waits `retry_after` and tries the same job again; a job that is no longer waiting
/// is skipped by [`Studio::run_job`], so a repeat is harmless.
pub async fn paint_jobs(
    studio: Arc<Studio>,
    mut jobs: UnboundedReceiver<Uuid>,
    retry_after: Duration,
) {
    while let Some(job_id) = jobs.recv().await {
        loop {
            match studio.run_job(job_id).await {
                Ok(outcome) => {
                    tracing::info!(%job_id, ?outcome, "local art job finished");
                    break;
                }
                Err(e) => {
                    tracing::warn!(%job_id, error = %e, "local art job will be tried again");
                    tokio::time::sleep(retry_after).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pet_accounts::clock::SystemClock;

    fn choose(vars: &[(&str, &str)]) -> Result<Storage, ConfigError> {
        let get = |name: &str| {
            let found = vars.iter().find(|(k, _)| *k == name);
            found.map(|(_, v)| (*v).to_owned())
        };
        choose_storage(get, Arc::new(SystemClock))
    }

    const KEY: &str = "accounts/a/studio/photos/p";

    #[tokio::test]
    async fn without_a_folder_every_port_refuses() {
        let url = (PUBLIC_URL_VAR, "https://pet.example");
        for vars in [
            vec![],
            vec![url],
            vec![(MEDIA_DIR_VAR, ""), url],
            vec![(MEDIA_DIR_VAR, "  "), url],
        ] {
            let s = choose(&vars).expect("production ports");
            let refused = Err(PortError::NotConfigured);
            assert!(s.local.is_none(), "{vars:?}");
            assert_eq!(s.media.put(KEY, vec![1], "image/png").await, refused);
            assert_eq!(s.queue.enqueue(Uuid::new_v4()).await, refused);
            assert_eq!(
                s.media.signed_url(KEY, time::Duration::MINUTE),
                Err(PortError::NotConfigured)
            );
        }
    }

    #[tokio::test]
    async fn with_a_folder_media_and_queue_are_local_and_share_one_store() {
        let dir = std::env::temp_dir().join(format!("pet-local-mode-{}", Uuid::new_v4()));
        let account = Uuid::new_v4();
        let key = format!("accounts/{account}/studio/photos/p");
        let s = choose(&[
            (MEDIA_DIR_VAR, dir.to_str().expect("path")),
            (PUBLIC_URL_VAR, "https://pet.example"),
        ])
        .expect("local ports");
        let mut local = s.local.expect("local mode");

        s.media.put(&key, vec![1], "image/png").await.expect("put");
        let link = s.media.signed_url(&key, time::Duration::MINUTE);
        let link = link.expect("link");
        let token = link.rsplit('/').next().expect("token");
        assert!(local.media.open_link(token).await.is_some());

        let job = Uuid::new_v4();
        s.queue.enqueue(job).await.expect("enqueue");
        assert_eq!(local.jobs.recv().await, Some(job));

        // Account deletion works on the same files.
        s.objects
            .delete_account_objects(account)
            .await
            .expect("sweep");
        assert!(s.media.get(&key).await.is_err());

        // With nobody left to paint, the queue refuses instead of losing jobs quietly.
        drop(local.jobs);
        assert!(s.queue.enqueue(job).await.is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_relative_folder_is_refused() {
        // It would land in whatever folder the service was started from, such as the repository.
        assert!(matches!(
            choose(&[(MEDIA_DIR_VAR, "media")]),
            Err(ConfigError::Invalid(MEDIA_DIR_VAR))
        ));
    }
}
