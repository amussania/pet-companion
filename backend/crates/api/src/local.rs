//! Local mode for one developer's machine (AV, 2026-12-23: the M4 phone run uses a local backend
//! behind an HTTPS tunnel). It swaps the refusing S3 and SQS stand-ins for a folder on disk
//! ([`LocalMedia`]) and a queue inside this process, so a phone can send a photo and get a
//! painting back.
//!
//! It is on only when `PET_LOCAL_MEDIA_DIR` is set and not empty. Otherwise [`choose_storage`]
//! returns exactly the production ports: every upload and every new painting is refused and
//! nothing is written.
//!
//! In local mode `PET_LOCAL_ART_FILE` can also name a finished painting to hand out instead of
//! asking Gemini ([`choose_generator`]; AV, 2026-12-24).
//!
// QC-NOTE: the queue lives in memory. Stopping the service forgets waiting jobs and leaves one
// that was being painted "running"; neither can be retried from the app. The durable queue and
// the stale-job sweep come with the SQS adapter (docs/OPEN_QUESTIONS.md, 2026-12-22 and 23).

use crate::config::ConfigError;
use async_trait::async_trait;
use pet_accounts::clock::Clock;
use pet_accounts::ports::{NoObjectsWrittenYet, ObjectStore, PortError};
use pet_studio::Studio;
use pet_studio::gemini::client::ClientBuildError;
use pet_studio::gemini::{GeminiApiKey, GeminiArtGenerator, MissingGeminiKey};
use pet_studio::images::{self, ImageType};
use pet_studio::local_media::LocalMedia;
use pet_studio::ports::{
    ArtGenerator, GenError, Image, JobQueue, MediaStore, NoJobQueueYet, NoMediaStoreYet,
    PaintRequest, Painting,
};
use pet_studio::worker::MAX_ART_BYTES;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use uuid::Uuid;

/// Turns local mode on: the folder (a full path, outside the repository) photos are kept in.
pub const MEDIA_DIR_VAR: &str = "PET_LOCAL_MEDIA_DIR";
/// The HTTPS address the phone reaches this backend at (the tunnel). Needed to make links.
pub const PUBLIC_URL_VAR: &str = "PET_PUBLIC_BASE_URL";
/// In local mode only: a finished painting (a full path to a JPEG or PNG) to hand out instead of
/// asking Gemini.
pub const ART_FILE_VAR: &str = "PET_LOCAL_ART_FILE";
/// The fixed label for a painting file that cannot be used.
pub const ART_FILE_UNUSABLE: &str = "local_art_unusable";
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

/// A ready-made painting on disk, handed out for every job (AV, 2026-12-24), so the phone run
/// needs no Gemini billing. The owner's photo is never read or sent. The path is never logged and
/// never put in an error; there is no `Debug`, so it cannot be printed by accident either.
//
// QC-NOTE: "valid" means what it means for uploads and Gemini's paintings: the first bytes say
// JPEG or PNG (pet_studio::images::check). The picture is not decoded, so a cut-off file passes.
pub struct ArtFile {
    path: PathBuf,
}

impl ArtFile {
    /// Accepts a full path to a JPEG or PNG of at most [`MAX_ART_BYTES`]; anything else is
    /// `Failed(`[`ART_FILE_UNUSABLE`]`)`.
    pub fn open(path: &Path) -> Result<Self, GenError> {
        read_art(path)?;
        Ok(Self {
            path: path.to_owned(),
        })
    }
}

/// Reads and checks the painting. Used at startup and again for every job, so a file replaced
/// while the service runs is used, and one that went bad is refused.
fn read_art(path: &Path) -> Result<Image, GenError> {
    let unusable = GenError::Failed(ART_FILE_UNUSABLE);
    // Checked before opening: only a plain file, never a folder, pipe or device.
    if !path.is_absolute() || !path.is_file() {
        return Err(unusable);
    }
    // One byte over the limit is enough to refuse a large file without reading all of it.
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_ART_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| unusable)?;
    match images::check(&bytes, None, MAX_ART_BYTES) {
        Ok(kind @ (ImageType::Jpeg | ImageType::Png)) => Ok(Image {
            bytes,
            content_type: kind.mime(),
        }),
        Ok(ImageType::Webp) | Err(_) => Err(unusable),
    }
}

#[async_trait]
impl ArtGenerator for ArtFile {
    /// The file as it is now. Names no template, so the owner's size answer picks the body.
    async fn paint(&self, _request: &PaintRequest) -> Result<Painting, GenError> {
        let path = self.path.clone();
        let image = tokio::task::spawn_blocking(move || read_art(&path))
            .await
            .unwrap_or(Err(GenError::Failed(ART_FILE_UNUSABLE)))
            .inspect_err(|_| tracing::warn!("the file in {ART_FILE_VAR} cannot be used"))?;
        Ok(Painting {
            image,
            suggested_template: None,
        })
    }
}

/// The art generator the service runs with.
pub enum Generator {
    /// The real one, everywhere except a local run with an art file.
    Gemini(GeminiArtGenerator),
    /// The local stand-in: no key, no client, no network.
    File(ArtFile),
}

impl Generator {
    /// The studio's port.
    pub fn into_port(self) -> Arc<dyn ArtGenerator> {
        match self {
            Self::Gemini(gemini) => Arc::new(gemini),
            Self::File(file) => Arc::new(file),
        }
    }
}

/// Why no art generator could be set up. Names variables only, never a path or a key.
#[derive(Debug, thiserror::Error)]
pub enum GeneratorError {
    /// `PET_LOCAL_ART_FILE` cannot be used.
    #[error(transparent)]
    ArtFile(#[from] ConfigError),
    /// Gemini is needed and its key is missing.
    #[error(transparent)]
    Key(#[from] MissingGeminiKey),
    /// The Gemini client could not start.
    #[error(transparent)]
    Client(#[from] ClientBuildError),
}

/// Chooses the art generator from the environment, read through `get`. In local mode with
/// `PET_LOCAL_ART_FILE` set and not empty it is that file, and the Gemini key is not even asked
/// for; a file that cannot be used is an error, never a quiet return to Gemini. In every other
/// case it is Gemini, whose key must be set.
pub fn choose_generator(
    get: impl Fn(&str) -> Option<String>,
    local_mode: bool,
) -> Result<Generator, GeneratorError> {
    let art = get(ART_FILE_VAR).filter(|art| local_mode && !art.trim().is_empty());
    if let Some(art) = art {
        let file =
            ArtFile::open(Path::new(&art)).map_err(|_| ConfigError::Invalid(ART_FILE_VAR))?;
        return Ok(Generator::File(file));
    }
    let key = GeminiApiKey::from_env(get)?;
    Ok(Generator::Gemini(GeminiArtGenerator::new(key)?))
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
    use pet_studio::gemini::GEMINI_API_KEY_VAR;
    use pet_studio::testing::png_bytes;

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

    // A made-up value, never a real key. Nothing here sends a request.
    const PLACEHOLDER: &str = "placeholder-for-wiring-test";

    /// Chooses the generator and records which variables were asked for.
    fn generator(
        art: Option<&str>,
        key: Option<&str>,
        local_mode: bool,
    ) -> (Result<Generator, GeneratorError>, Vec<String>) {
        let asked = std::cell::RefCell::new(Vec::new());
        let get = |name: &str| {
            asked.borrow_mut().push(name.to_owned());
            match name {
                ART_FILE_VAR => art,
                GEMINI_API_KEY_VAR => key,
                _ => None,
            }
            .map(str::to_owned)
        };
        let chosen = choose_generator(get, local_mode);
        (chosen, asked.into_inner())
    }

    #[test]
    fn gemini_paints_unless_local_mode_has_an_art_file() {
        // Outside local mode the art file is ignored, even a bad one; blank counts as not set.
        for (art, local_mode) in [
            (None, false),
            (None, true),
            (Some(""), true),
            (Some("  "), true),
            (Some("not-a-full-path.png"), false),
        ] {
            let (chosen, _) = generator(art, Some(PLACEHOLDER), local_mode);
            assert!(matches!(chosen, Ok(Generator::Gemini(_))), "{art:?}");
            let (refused, _) = generator(art, None, local_mode);
            assert!(
                matches!(refused, Err(GeneratorError::Key(MissingGeminiKey))),
                "without the key the service still must not start: {art:?}"
            );
        }
    }

    #[test]
    fn an_art_file_in_local_mode_never_asks_for_the_gemini_key() {
        let path = std::env::temp_dir().join(format!("pet-art-{}.png", Uuid::new_v4()));
        std::fs::write(&path, png_bytes(1)).expect("write");
        let (chosen, asked) = generator(path.to_str(), None, true);
        let _ = std::fs::remove_file(&path);
        assert!(matches!(chosen, Ok(Generator::File(_))));
        assert_eq!(asked, [ART_FILE_VAR]);
    }

    #[test]
    fn a_bad_art_file_stops_startup_and_names_only_the_variable() {
        // The key is there, and still it does not quietly fall back to Gemini.
        let missing = std::env::temp_dir().join(format!("pet-art-{}.png", Uuid::new_v4()));
        for art in [missing.to_str(), Some("painting.png")] {
            let (chosen, _) = generator(art, Some(PLACEHOLDER), true);
            let error = chosen.err().expect("refused");
            assert_eq!(error.to_string(), "PET_LOCAL_ART_FILE has an invalid value");
        }
    }
}
