//! A disk-backed media store for one developer's machine: the M4 phone run (AV, 2026-12-23) uses
//! a local backend behind an HTTPS tunnel. Off unless `PET_LOCAL_MEDIA_DIR` is set; production
//! keeps [`crate::ports::NoMediaStoreYet`] and refuses every upload.
//!
//! One struct implements [`MediaStore`] and the accounts module's [`ObjectStore`] over the same
//! files, so deleting an account removes its photos and paintings too (rule 10).
//!
//! Signed links are stand-ins for CloudFront ones: a random 256-bit token, held in memory only,
//! that stops working after its lifetime or when the service restarts. Tokens, keys, paths and
//! bytes are never logged and never put in an error.
//!
// QC-NOTE: a link works as often as it is asked for until it expires, like the signed links it
// stands in for, so a download that broke off can be tried again. It is not single use.
// QC-NOTE: files stay on disk if local mode is later switched off; an account deleted while it is
// off leaves them behind. Test data only (AV, 2026-12-23): empty the folder after the run.

use crate::images::ImageType;
use crate::ports::{Image, MediaStore};
use async_trait::async_trait;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use pet_accounts::clock::Clock;
use pet_accounts::ports::{ObjectStore, PortError};
use std::collections::HashMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// Where the backend answers signed links, before the token.
pub const LINK_PATH: &str = "/v1/local/media";

/// What a token opens, and until when.
struct Grant {
    key: String,
    expires_at: OffsetDateTime,
}

/// Private media in a folder on this machine.
pub struct LocalMedia {
    root: PathBuf,
    /// The tunnel's address without a trailing slash; `None` means no link can be made.
    base_url: Option<String>,
    clock: Arc<dyn Clock>,
    links: Mutex<HashMap<String, Grant>>,
}

impl LocalMedia {
    /// Opens the store in `dir`, creating the folder if needed. `public_base_url` is the HTTPS
    /// address the phone reaches this backend at; without a usable one every link is refused.
    pub fn open(
        dir: &Path,
        public_base_url: Option<&str>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, PortError> {
        fs::create_dir_all(dir).map_err(io_error)?;
        Ok(Self {
            root: fs::canonicalize(dir).map_err(io_error)?,
            base_url: public_base_url.and_then(https_base),
            clock,
            links: Mutex::new(HashMap::new()),
        })
    }

    /// Whether links can be made (a usable `https://` address was given).
    pub fn can_link(&self) -> bool {
        self.base_url.is_some()
    }

    /// The object a link's `token` opens, or `None` if the token is unknown or expired or the
    /// object is gone. The caller must not say which.
    pub async fn open_link(&self, token: &str) -> Option<Image> {
        let now = self.clock.now();
        let key = self
            .links()
            .get(token)
            .filter(|grant| now < grant.expires_at)
            .map(|grant| grant.key.clone())?;
        self.on_disk(move |root| {
            let path = existing(root, &segments(&key)?).map_err(io_error)?;
            let kind = unlinked(type_file(&path))
                .and_then(fs::read_to_string)
                .map_err(io_error)?;
            let kind = ImageType::from_mime(&kind)
                .ok_or_else(|| PortError::Failed("unknown content type".into()))?;
            Ok(Image {
                bytes: fs::read(path).map_err(io_error)?,
                content_type: kind.mime(),
            })
        })
        .await
        .ok()
    }

    fn links(&self) -> MutexGuard<'_, HashMap<String, Grant>> {
        self.links.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs file work off the async threads.
    async fn on_disk<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Path) -> Result<T, PortError> + Send + 'static,
    ) -> Result<T, PortError> {
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || work(&root))
            .await
            .map_err(|_| PortError::Failed("file task stopped".into()))?
    }
}

/// Operator detail for a file error: its kind only, never the path.
fn io_error(e: std::io::Error) -> PortError {
    PortError::Failed(e.kind().to_string())
}

/// The public address without a trailing slash, if it is a plain `https://host[:port][/path]`.
/// The app's transport accepts only links that start with exactly `https://`.
fn https_base(raw: &str) -> Option<String> {
    let base = raw.trim_end_matches('/');
    let rest = base.strip_prefix("https://")?;
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':' | '/');
    (rest.starts_with(|c: char| c.is_ascii_alphanumeric()) && rest.chars().all(plain))
        .then(|| base.to_owned())
}

/// Splits a key into path segments. Only `accounts/{id}/...` made of letters, digits, `-` and `_`
/// is accepted, which rules out `..`, other folders, drives, streams and the type files.
fn segments(key: &str) -> Result<Vec<String>, PortError> {
    let parts: Vec<String> = key.split('/').map(str::to_owned).collect();
    let plain = |s: &String| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    };
    if parts.len() >= 3 && parts[0] == "accounts" && parts.iter().all(plain) {
        Ok(parts)
    } else {
        Err(PortError::Failed("refused object key".into()))
    }
}

/// The path of `segments` under `root`. Every part must exist, and none may be a symlink.
fn existing(root: &Path, segments: &[String]) -> std::io::Result<PathBuf> {
    let mut path = root.to_path_buf();
    for segment in segments {
        path = unlinked(path.join(segment))?;
    }
    Ok(path)
}

/// `path` itself, if it exists and is not a symlink.
fn unlinked(path: PathBuf) -> std::io::Result<PathBuf> {
    if fs::symlink_metadata(&path)?.file_type().is_symlink() {
        return Err(ErrorKind::PermissionDenied.into());
    }
    Ok(path)
}

/// Like [`existing`] for folders, creating the ones that are missing.
fn folder(root: &Path, segments: &[String]) -> std::io::Result<PathBuf> {
    for depth in 1..=segments.len() {
        let dir = root.join(segments[..depth].iter().collect::<PathBuf>());
        if let Err(e) = fs::create_dir(dir)
            && e.kind() != ErrorKind::AlreadyExists
        {
            return Err(e);
        }
        existing(root, &segments[..depth])?;
    }
    existing(root, segments)
}

/// Where the content type of the object at `path` is kept. Keys cannot contain a dot.
fn type_file(path: &Path) -> PathBuf {
    path.with_extension("type")
}

/// Writes a file whole or not at all, never through a symlink.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension(format!("{}.part", Uuid::new_v4()));
    let written = fs::File::create_new(&part)
        .and_then(|mut file| file.write_all(bytes))
        .and_then(|()| fs::rename(&part, path));
    if written.is_err() {
        let _ = fs::remove_file(&part);
    }
    written
}

/// Treats "not there" as done, so deletes can be repeated.
fn gone(result: std::io::Result<()>) -> Result<(), PortError> {
    match result {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(io_error(e)),
        _ => Ok(()),
    }
}

#[async_trait]
impl MediaStore for LocalMedia {
    async fn put(
        &self,
        key: &str,
        bytes: Vec<u8>,
        content_type: &'static str,
    ) -> Result<(), PortError> {
        let parts = segments(key)?;
        self.on_disk(move |root| {
            let (name, dirs) = parts
                .split_last()
                .ok_or_else(|| PortError::Failed("refused object key".into()))?;
            let path = folder(root, dirs).map_err(io_error)?.join(name);
            // The type first: bytes without a type could never be shown.
            write_whole(&type_file(&path), content_type.as_bytes()).map_err(io_error)?;
            write_whole(&path, &bytes).map_err(|e| {
                let _ = fs::remove_file(type_file(&path));
                io_error(e)
            })
        })
        .await
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, PortError> {
        let parts = segments(key)?;
        self.on_disk(move |root| existing(root, &parts).and_then(fs::read).map_err(io_error))
            .await
    }

    async fn delete(&self, key: &str) -> Result<(), PortError> {
        let parts = segments(key)?;
        self.on_disk(move |root| {
            let (name, dirs) = parts
                .split_last()
                .ok_or_else(|| PortError::Failed("refused object key".into()))?;
            let path = match existing(root, dirs) {
                Ok(dir) => dir.join(name),
                Err(e) => return gone(Err(e)),
            };
            gone(fs::remove_file(&path))?;
            gone(fs::remove_file(type_file(&path)))
        })
        .await
    }

    fn signed_url(&self, key: &str, ttl: Duration) -> Result<String, PortError> {
        let base = self.base_url.as_ref().ok_or(PortError::NotConfigured)?;
        segments(key)?;
        let mut random = [0u8; 32];
        getrandom::fill(&mut random)
            .map_err(|_| PortError::Failed("no randomness for a link".into()))?;
        let token = URL_SAFE_NO_PAD.encode(random);
        let url = format!("{base}{LINK_PATH}/{token}");
        let now = self.clock.now();
        let mut links = self.links();
        links.retain(|_, grant| now < grant.expires_at);
        links.insert(
            token,
            Grant {
                key: key.to_owned(),
                expires_at: now + ttl,
            },
        );
        Ok(url)
    }
}

#[async_trait]
impl ObjectStore for LocalMedia {
    async fn delete_account_objects(&self, account_id: Uuid) -> Result<(), PortError> {
        self.on_disk(move |root| {
            let account = ["accounts".to_owned(), account_id.to_string()];
            // remove_dir_all removes a symlink inside the folder, never what it points at.
            gone(existing(root, &account).and_then(fs::remove_dir_all))
        })
        .await
    }
}

#[cfg(test)]
mod tests;
