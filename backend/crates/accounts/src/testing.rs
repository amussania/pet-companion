//! Test fakes for the ports (feature `test-support`, enabled only by test builds).
//!
//! The api binary does not enable this feature, so [`AcceptingParentVerifier`] can never
//! verify a real parent.

use crate::clock::Clock;
use crate::ports::{
    AccountCache, ConsentInvite, ConsentMailer, ObjectStore, ParentVerifier, PortError,
    VerifiedParent,
};
use async_trait::async_trait;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A clock tests move by hand.
pub struct FakeClock(Mutex<OffsetDateTime>);

impl FakeClock {
    /// Starts at `at`.
    pub fn at(at: OffsetDateTime) -> Self {
        Self(Mutex::new(at))
    }
    /// Moves time forward.
    pub fn advance(&self, by: Duration) {
        *lock(&self.0) += by;
    }
}

impl Clock for FakeClock {
    fn now(&self) -> OffsetDateTime {
        *lock(&self.0)
    }
}

/// The evidence string [`AcceptingParentVerifier`] accepts.
pub const TEST_PARENT_EVIDENCE: &str = "test-provider-verified-adult";

/// Verifies a parent only when the evidence is [`TEST_PARENT_EVIDENCE`]. Counts its calls and
/// can be told to return a malformed result.
#[derive(Default)]
pub struct AcceptingParentVerifier {
    calls: Mutex<u32>,
    malformed: Mutex<bool>,
}

impl AcceptingParentVerifier {
    /// How many times the verifier ran.
    pub fn calls(&self) -> u32 {
        *lock(&self.calls)
    }
    /// Makes verifications return an empty method and reference.
    pub fn set_malformed(&self, malformed: bool) {
        *lock(&self.malformed) = malformed;
    }
}

#[async_trait]
impl ParentVerifier for AcceptingParentVerifier {
    async fn verify(
        &self,
        request_id: Uuid,
        _parent_email: &str,
        evidence: &str,
    ) -> Result<Option<VerifiedParent>, PortError> {
        *lock(&self.calls) += 1;
        if *lock(&self.malformed) {
            return Ok(Some(VerifiedParent {
                method: String::new(),
                reference: String::new(),
            }));
        }
        Ok((evidence == TEST_PARENT_EVIDENCE).then(|| VerifiedParent {
            method: "test-provider".to_owned(),
            reference: format!("test-ref-{request_id}"),
        }))
    }
}

/// Keeps every invite it is asked to send, so tests can read the parent's link.
#[derive(Default)]
pub struct RecordingMailer(Mutex<Vec<ConsentInvite>>);

impl RecordingMailer {
    /// Invites sent so far.
    pub fn sent(&self) -> Vec<ConsentInvite> {
        lock(&self.0).clone()
    }
}

#[async_trait]
impl ConsentMailer for RecordingMailer {
    async fn send(&self, invite: &ConsentInvite) -> Result<(), PortError> {
        lock(&self.0).push(invite.clone());
        Ok(())
    }
}

/// An in-memory object store keyed `accounts/{id}/...`; can be told to fail.
#[derive(Default)]
pub struct MemoryObjectStore {
    objects: Mutex<BTreeSet<String>>,
    fail: Mutex<bool>,
}

impl MemoryObjectStore {
    /// Stores an object for the account (stands in for M3 photo and art uploads).
    pub fn put(&self, account_id: Uuid, name: &str) {
        lock(&self.objects).insert(format!("accounts/{account_id}/{name}"));
    }
    /// Objects currently stored for the account.
    pub fn objects_of(&self, account_id: Uuid) -> Vec<String> {
        let prefix = format!("accounts/{account_id}/");
        lock(&self.objects)
            .iter()
            .filter(|k| k.starts_with(&prefix))
            .cloned()
            .collect()
    }
    /// Makes the next deletes fail (or succeed again).
    pub fn set_failing(&self, fail: bool) {
        *lock(&self.fail) = fail;
    }
}

#[async_trait]
impl ObjectStore for MemoryObjectStore {
    async fn delete_account_objects(&self, account_id: Uuid) -> Result<(), PortError> {
        if *lock(&self.fail) {
            return Err(PortError::Failed("injected object store failure".into()));
        }
        let prefix = format!("accounts/{account_id}/");
        lock(&self.objects).retain(|k| !k.starts_with(&prefix));
        Ok(())
    }
}

/// An in-memory cache keyed by account; counts purges.
#[derive(Default)]
pub struct MemoryCache {
    entries: Mutex<BTreeMap<Uuid, Vec<String>>>,
    purges: Mutex<u32>,
    fail_after: Mutex<Option<u32>>,
}

impl MemoryCache {
    /// Caches a value for the account.
    pub fn put(&self, account_id: Uuid, value: &str) {
        lock(&self.entries)
            .entry(account_id)
            .or_default()
            .push(value.to_owned());
    }
    /// Whether anything is cached for the account.
    pub fn has(&self, account_id: Uuid) -> bool {
        lock(&self.entries).contains_key(&account_id)
    }
    /// Makes every purge after the first `n` fail.
    pub fn fail_purges_after(&self, n: u32) {
        *lock(&self.fail_after) = Some(n);
    }
    /// How many purges ran.
    pub fn purges(&self) -> u32 {
        *lock(&self.purges)
    }
}

#[async_trait]
impl AccountCache for MemoryCache {
    async fn purge_account(&self, account_id: Uuid) -> Result<(), PortError> {
        let n = {
            let mut purges = lock(&self.purges);
            *purges += 1;
            *purges
        };
        if lock(&self.fail_after).is_some_and(|after| n > after) {
            return Err(PortError::Failed("test cache is down".into()));
        }
        lock(&self.entries).remove(&account_id);
        Ok(())
    }
}
