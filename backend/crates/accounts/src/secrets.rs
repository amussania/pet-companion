//! Random secrets (session tokens, consent links, consent claims, family invite codes). Each is 32 bytes from the
//! operating system's random source, given out once in base64url and stored only as SHA-256.

use crate::AccountsError;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// Longest secret accepted from a client. Anything longer cannot be one of ours.
pub const MAX_SECRET_LEN: usize = 64;

/// A freshly issued secret: the plaintext goes to the client once, the hash is stored.
pub struct IssuedSecret {
    /// Given out once, never stored or logged.
    pub plaintext: String,
    /// What is stored.
    pub hash: [u8; 32],
}

/// Issues a new random secret.
pub fn issue() -> Result<IssuedSecret, AccountsError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| AccountsError::Randomness)?;
    let plaintext = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash(&plaintext);
    Ok(IssuedSecret { plaintext, hash })
}

/// SHA-256 of a secret as presented by a client.
pub fn hash(secret: &str) -> [u8; 32] {
    Sha256::digest(secret.as_bytes()).into()
}

/// Hashes a client-supplied secret, refusing empty or oversized input.
pub fn hash_presented(secret: &str) -> Option<[u8; 32]> {
    if secret.is_empty() || secret.len() > MAX_SECRET_LEN {
        return None;
    }
    Some(hash(secret))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issued_secrets_are_unique_and_hash_to_what_is_stored() {
        let a = issue().expect("random");
        let b = issue().expect("random");
        assert_ne!(a.plaintext, b.plaintext);
        assert_eq!(a.plaintext.len(), 43);
        assert_eq!(hash_presented(&a.plaintext), Some(a.hash));
        assert_eq!(hash_presented(""), None);
        assert_eq!(hash_presented(&"x".repeat(65)), None);
    }
}
