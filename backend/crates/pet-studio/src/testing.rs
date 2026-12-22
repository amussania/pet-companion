//! Test fakes for the studio ports (feature `test-support`, enabled only by test builds).
//!
//! None of them touches the network, AWS or Gemini, and none reads the Gemini key from the environment. The api
//! binary does not enable this feature, so the fake generator and the granting likeness unlock
//! can never reach production.

use crate::ports::{
    ArtGenerator, GenError, Image, JobQueue, LikenessUnlock, MediaStore, PaintRequest, Painting,
    PlanLookup, Unlock,
};
use async_trait::async_trait;
use pet_accounts::ports::{ObjectStore, PortError};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use time::Duration;
use tokio::sync::Notify;
use uuid::Uuid;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A tiny valid PNG header followed by filler, for fixtures.
pub fn png_bytes(fill: u8) -> Vec<u8> {
    let mut v = b"\x89PNG\r\n\x1a\n".to_vec();
    v.extend_from_slice(&[fill; 64]);
    v
}

/// A tiny valid JPEG header followed by filler, for fixtures.
pub fn jpeg_bytes(fill: u8) -> Vec<u8> {
    let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0];
    v.extend_from_slice(&[fill; 64]);
    v
}

/// In-memory private storage for studio media, and the accounts module's object store over the
/// same objects (so an account deletion test proves the files go too). Can be told to fail.
#[derive(Default)]
pub struct MemoryMedia {
    objects: Mutex<BTreeMap<String, (Vec<u8>, &'static str)>>,
    fail: Mutex<bool>,
    signed: Mutex<u32>,
}

impl MemoryMedia {
    /// Stores an object for the account directly (accounts tests stand-in).
    pub fn put(&self, account_id: Uuid, name: &str) {
        lock(&self.objects).insert(
            format!("accounts/{account_id}/{name}"),
            (Vec::new(), "application/octet-stream"),
        );
    }
    /// Every key stored for the account.
    pub fn objects_of(&self, account_id: Uuid) -> Vec<String> {
        let prefix = format!("accounts/{account_id}/");
        lock(&self.objects)
            .keys()
            .filter(|k| k.starts_with(&prefix))
            .cloned()
            .collect()
    }
    /// Every key stored.
    pub fn all_keys(&self) -> Vec<String> {
        lock(&self.objects).keys().cloned().collect()
    }
    /// The bytes at `key`, if stored.
    pub fn bytes_at(&self, key: &str) -> Option<Vec<u8>> {
        lock(&self.objects).get(key).map(|(b, _)| b.clone())
    }
    /// Makes every operation fail (or succeed again).
    pub fn set_failing(&self, fail: bool) {
        *lock(&self.fail) = fail;
    }
    /// How many signed links were made.
    pub fn links_signed(&self) -> u32 {
        *lock(&self.signed)
    }
    /// The key a fake signed link points at (tests only).
    pub fn key_of_link(link: &str) -> Option<String> {
        let rest = link.strip_prefix("https://media.test/")?;
        Some(rest.split('?').next()?.to_owned())
    }
    fn failing(&self) -> Result<(), PortError> {
        if *lock(&self.fail) {
            return Err(PortError::Failed("injected media failure".into()));
        }
        Ok(())
    }
}

#[async_trait]
impl MediaStore for MemoryMedia {
    async fn put(
        &self,
        key: &str,
        bytes: Vec<u8>,
        content_type: &'static str,
    ) -> Result<(), PortError> {
        self.failing()?;
        lock(&self.objects).insert(key.to_owned(), (bytes, content_type));
        Ok(())
    }
    async fn get(&self, key: &str) -> Result<Vec<u8>, PortError> {
        self.failing()?;
        lock(&self.objects)
            .get(key)
            .map(|(b, _)| b.clone())
            .ok_or_else(|| PortError::Failed("no such object".into()))
    }
    async fn delete(&self, key: &str) -> Result<(), PortError> {
        self.failing()?;
        lock(&self.objects).remove(key);
        Ok(())
    }
    fn signed_url(&self, key: &str, ttl: Duration) -> Result<String, PortError> {
        *lock(&self.signed) += 1;
        Ok(format!(
            "https://media.test/{key}?expires_in={}&signature=fake",
            ttl.whole_seconds()
        ))
    }
}

#[async_trait]
impl ObjectStore for MemoryMedia {
    async fn delete_account_objects(&self, account_id: Uuid) -> Result<(), PortError> {
        self.failing()?;
        let prefix = format!("accounts/{account_id}/");
        lock(&self.objects).retain(|k, _| !k.starts_with(&prefix));
        Ok(())
    }
}

/// An in-memory job queue that keeps the job ids it was given.
#[derive(Default)]
pub struct MemoryQueue {
    jobs: Mutex<Vec<Uuid>>,
    fail: Mutex<bool>,
}

impl MemoryQueue {
    /// Takes every queued job id, oldest first.
    pub fn drain(&self) -> Vec<Uuid> {
        std::mem::take(&mut *lock(&self.jobs))
    }
    /// Job ids queued and not yet drained.
    pub fn pending(&self) -> Vec<Uuid> {
        lock(&self.jobs).clone()
    }
    /// Makes enqueues fail (or succeed again).
    pub fn set_failing(&self, fail: bool) {
        *lock(&self.fail) = fail;
    }
}

#[async_trait]
impl JobQueue for MemoryQueue {
    async fn enqueue(&self, job_id: Uuid) -> Result<(), PortError> {
        if *lock(&self.fail) {
            return Err(PortError::Failed("injected queue failure".into()));
        }
        lock(&self.jobs).push(job_id);
        Ok(())
    }
}

/// What the fake generator does next.
#[derive(Debug, Clone)]
pub enum FakeBehaviour {
    /// Paints a PNG and names this template (if any).
    Paint(Option<String>),
    /// Fails with this error.
    Fail(GenError),
    /// Returns bytes that are not an image.
    Garbage,
}

/// A generator that paints a fixed PNG, never touching the network. Records every request.
pub struct FakeArtGenerator {
    behaviour: Mutex<FakeBehaviour>,
    calls: Mutex<Vec<PaintRequest>>,
    hold: Mutex<Option<(Arc<Notify>, Arc<Notify>)>>,
}

impl Default for FakeArtGenerator {
    fn default() -> Self {
        Self {
            behaviour: Mutex::new(FakeBehaviour::Paint(None)),
            calls: Mutex::new(Vec::new()),
            hold: Mutex::new(None),
        }
    }
}

/// Lets a test act while the fake generator is painting.
pub struct Hold {
    started: Arc<Notify>,
    release: Arc<Notify>,
}

impl Hold {
    /// Waits until the generator has received the request.
    pub async fn painting(&self) {
        self.started.notified().await;
    }
    /// Lets the generator finish.
    pub fn release(&self) {
        self.release.notify_one();
    }
}

impl FakeArtGenerator {
    /// Sets what the next paintings do.
    pub fn set(&self, behaviour: FakeBehaviour) {
        *lock(&self.behaviour) = behaviour;
    }
    /// Makes the next painting wait until the test releases it.
    pub fn hold_next(&self) -> Hold {
        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        *lock(&self.hold) = Some((started.clone(), release.clone()));
        Hold { started, release }
    }
    /// Every request received.
    pub fn calls(&self) -> Vec<PaintRequest> {
        lock(&self.calls).clone()
    }
}

#[async_trait]
impl ArtGenerator for FakeArtGenerator {
    async fn paint(&self, request: &PaintRequest) -> Result<Painting, GenError> {
        let n = {
            let mut calls = lock(&self.calls);
            calls.push(request.clone());
            u8::try_from(calls.len() % 250).unwrap_or(0)
        };
        let hold = lock(&self.hold).take();
        if let Some((started, release)) = hold {
            started.notify_one();
            release.notified().await;
        }
        match lock(&self.behaviour).clone() {
            FakeBehaviour::Paint(t) => Ok(Painting {
                image: Image {
                    bytes: png_bytes(n),
                    content_type: "image/png",
                },
                suggested_template: t,
            }),
            FakeBehaviour::Fail(e) => Err(e),
            FakeBehaviour::Garbage => Ok(Painting {
                image: Image {
                    bytes: b"<html>not an image</html>".to_vec(),
                    content_type: "image/png",
                },
                suggested_template: None,
            }),
        }
    }
}

/// A likeness unlock that answers what the test sets (default: not unlocked). Counts calls.
#[derive(Default)]
pub struct FakeLikeness {
    answer: Mutex<Option<Unlock>>,
    calls: Mutex<u32>,
}

impl FakeLikeness {
    /// Sets the answer.
    pub fn set(&self, answer: Option<Unlock>) {
        *lock(&self.answer) = answer;
    }
    /// How many times it was asked.
    pub fn calls(&self) -> u32 {
        *lock(&self.calls)
    }
}

#[async_trait]
impl LikenessUnlock for FakeLikeness {
    async fn unlock(&self, _: Uuid, _: Uuid) -> Result<Option<Unlock>, PortError> {
        *lock(&self.calls) += 1;
        Ok(*lock(&self.answer))
    }
}

/// A plan lookup that answers what the test sets (default: no paid plan).
#[derive(Default)]
pub struct FakePlans(Mutex<Option<String>>);

impl FakePlans {
    /// Sets the plan id for every account.
    pub fn set(&self, plan: Option<&str>) {
        *lock(&self.0) = plan.map(str::to_owned);
    }
}

#[async_trait]
impl PlanLookup for FakePlans {
    async fn plan_of(&self, _: Uuid) -> Result<Option<String>, PortError> {
        Ok(lock(&self.0).clone())
    }
}
