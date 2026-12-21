//! Password hashing with Argon2id (OWASP parameters: 19 MiB, 2 passes, 1 lane), run on the
//! blocking pool so it never stalls the async runtime.
//!
//! Every hash and check takes a slot from [`PasswordSlots`] first. Each check holds about 19 MiB,
//! and sign-in and sign-up are open to anyone, so without a cap a burst of requests could exhaust
//! the task's memory. When no slot frees up in time the request is refused as "busy" (503).

use crate::AccountsError;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use std::sync::Arc;
use tokio::sync::Semaphore;

/// Shortest password accepted, in characters.
pub(crate) const MIN_PASSWORD_CHARS: usize = 12;
/// Longest password accepted, in characters (bounds hashing cost).
pub(crate) const MAX_PASSWORD_CHARS: usize = 128;

fn hasher() -> Argon2<'static> {
    Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::default())
}

/// Whether a password has an acceptable length.
pub(crate) fn acceptable(password: &str) -> bool {
    let n = password.chars().count();
    (MIN_PASSWORD_CHARS..=MAX_PASSWORD_CHARS).contains(&n)
}

/// A cap on how many Argon2id hashes or checks run at once in this process.
#[derive(Debug, Clone)]
pub(crate) struct PasswordSlots {
    slots: Arc<Semaphore>,
    wait: std::time::Duration,
}

impl PasswordSlots {
    /// `max` checks at once (at least one); a caller waits at most `wait` for a slot.
    pub(crate) fn new(max: usize, wait: std::time::Duration) -> Self {
        Self {
            slots: Arc::new(Semaphore::new(max.max(1))),
            wait,
        }
    }

    /// Waits up to the configured time for a free slot; `Busy` if none frees up.
    pub(crate) async fn take(&self) -> Result<PasswordSlot, AccountsError> {
        match tokio::time::timeout(self.wait, self.slots.clone().acquire_owned()).await {
            Ok(Ok(permit)) => Ok(PasswordSlot(permit)),
            _ => Err(AccountsError::Busy),
        }
    }

    /// Hashes `password` into a PHC string (`$argon2id$...`) once a slot is free.
    pub(crate) async fn hash(&self, password: String) -> Result<String, AccountsError> {
        hash(self.take().await?, password).await
    }

    /// Checks `password` against a stored PHC string once a slot is free.
    pub(crate) async fn verify(
        &self,
        password: String,
        stored: String,
    ) -> Result<bool, AccountsError> {
        verify(self.take().await?, password, stored).await
    }

    /// Holds every slot (tests prove a saturated cap refuses instead of queueing forever).
    #[cfg(any(test, feature = "test-support"))]
    pub(crate) async fn hold_all(&self) -> tokio::sync::OwnedSemaphorePermit {
        let n = u32::try_from(self.slots.available_permits()).unwrap_or(u32::MAX);
        match self.slots.clone().acquire_many_owned(n).await {
            Ok(p) => p,
            Err(_) => unreachable!("the semaphore is never closed"),
        }
    }
}

/// A held password-check slot. It moves into the blocking task, so it is released only when
/// the Argon2id work ends, even if the request that started it is cancelled (a client that
/// disconnects cannot start hashes past the cap).
pub(crate) struct PasswordSlot(#[allow(dead_code)] tokio::sync::OwnedSemaphorePermit);

/// Hashes `password` into a PHC string (`$argon2id$...`), holding `slot` until done.
async fn hash(slot: PasswordSlot, password: String) -> Result<String, AccountsError> {
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let mut salt = [0u8; 16];
        getrandom::fill(&mut salt).map_err(|_| AccountsError::Randomness)?;
        let salt = SaltString::encode_b64(&salt).map_err(|_| AccountsError::Hashing)?;
        hasher()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|_| AccountsError::Hashing)
    })
    .await
    .map_err(|_| AccountsError::Hashing)?
}

/// Checks `password` against a stored PHC string, holding `slot` until done. A malformed
/// stored hash never verifies.
pub(crate) async fn verify(
    slot: PasswordSlot,
    password: String,
    stored: String,
) -> Result<bool, AccountsError> {
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        match PasswordHash::new(&stored) {
            Ok(parsed) => hasher()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok(),
            Err(_) => false,
        }
    })
    .await
    .map_err(|_| AccountsError::Hashing)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hashes_are_argon2id_salted_and_verify() {
        let slots = PasswordSlots::new(2, std::time::Duration::from_secs(5));
        let a = slots
            .hash("correct horse battery".into())
            .await
            .expect("hash");
        let b = slots
            .hash("correct horse battery".into())
            .await
            .expect("hash");
        assert!(a.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"), "{a}");
        assert_ne!(a, b, "salted");
        assert!(
            slots
                .verify("correct horse battery".into(), a.clone())
                .await
                .expect("verify")
        );
        assert!(
            !slots
                .verify("wrong horse battery".into(), a)
                .await
                .expect("verify")
        );
        assert!(
            !slots
                .verify("anything".into(), "not a hash".into())
                .await
                .expect("verify")
        );
    }

    #[tokio::test]
    async fn a_full_cap_refuses_as_busy_instead_of_running_another_check() {
        let slots = PasswordSlots::new(1, std::time::Duration::from_millis(50));
        let held = slots.hold_all().await;
        let err = slots
            .hash("correct horse battery".into())
            .await
            .expect_err("busy");
        assert!(matches!(err, AccountsError::Busy));
        drop(held);
        assert!(slots.hash("correct horse battery".into()).await.is_ok());
    }

    #[tokio::test]
    async fn a_cancelled_check_keeps_its_slot_until_the_hash_finishes() {
        let slots = PasswordSlots::new(1, std::time::Duration::from_millis(50));
        let stored = slots
            .hash("correct horse battery".into())
            .await
            .expect("hash");
        let slot = slots.take().await.expect("slot");
        // Start a check, let it reach the blocking pool, then drop the request future, as a
        // disconnected client would.
        let check = tokio::spawn(verify(slot, "wrong horse battery".into(), stored));
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        check.abort();
        // The blocking Argon2id job still runs and still holds the only slot.
        let busy = slots.take().await;
        assert!(matches!(busy, Err(AccountsError::Busy)), "slot freed early");
        // Once the job ends the slot comes back.
        let back = tokio::time::timeout(std::time::Duration::from_secs(30), async {
            loop {
                if slots.slots.available_permits() == 1 {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
        })
        .await;
        assert!(back.is_ok(), "slot never came back");
    }

    #[test]
    fn length_limits() {
        assert!(!acceptable("short"));
        assert!(acceptable(&"x".repeat(12)));
        assert!(acceptable(&"x".repeat(128)));
        assert!(!acceptable(&"x".repeat(129)));
    }
}
