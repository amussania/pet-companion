//! The Gemini API key. It comes only from the `GEMINI_API_KEY` environment variable, read once at
//! startup in the api binary's `main` (later filled from AWS Secrets Manager). It is never written
//! in code, config files, fixtures, logs or error messages.
//!
//! [`GeminiApiKey`] has no `Clone`, `Display`, `Serialize` or derived `Debug`: its `Debug` prints
//! a fixed placeholder, so a stray `{:?}` cannot leak it. The only way to make one is
//! [`GeminiApiKey::from_env`], which takes the lookup as a function so tests can prove the
//! "missing" path without touching the process environment.

/// The environment variable that holds the key.
pub const GEMINI_API_KEY_VAR: &str = "GEMINI_API_KEY";

/// The key is missing or empty. The message names the variable, never a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "GEMINI_API_KEY must be set: the art generator (Gemini Nano Banana 3) reads its API key from this environment variable"
)]
pub struct MissingGeminiKey;

/// The Gemini API key.
pub struct GeminiApiKey(String);

impl GeminiApiKey {
    /// Reads the key through `get` (the process environment in `main`). Refuses a missing,
    /// empty or whitespace-only value, or one with characters an HTTP header cannot carry.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Result<Self, MissingGeminiKey> {
        let raw = get(GEMINI_API_KEY_VAR).ok_or(MissingGeminiKey)?;
        let trimmed = raw.trim();
        if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(MissingGeminiKey);
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// The key, for the request header only.
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for GeminiApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("GeminiApiKey(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // A made-up value that looks nothing like a real key.
    const PLACEHOLDER: &str = "placeholder-for-redaction-test";

    #[test]
    fn a_missing_or_blank_key_is_refused_and_the_message_names_only_the_variable() {
        let asked = RefCell::new(Vec::new());
        let err = GeminiApiKey::from_env(|k| {
            asked.borrow_mut().push(k.to_owned());
            None
        })
        .expect_err("missing");
        assert_eq!(asked.borrow().as_slice(), [GEMINI_API_KEY_VAR]);
        assert!(err.to_string().contains("GEMINI_API_KEY"));
        for blank in ["", "   ", "has space", "tab\tin"] {
            assert!(GeminiApiKey::from_env(|_| Some(blank.to_owned())).is_err());
        }
    }

    #[test]
    fn the_key_never_shows_in_debug_output() {
        let key = GeminiApiKey::from_env(|_| Some(PLACEHOLDER.to_owned())).expect("present");
        let shown = format!("{key:?} {:?}", Some(&key));
        assert!(!shown.contains(PLACEHOLDER), "{shown}");
        assert!(shown.contains("redacted"));
        assert_eq!(key.expose(), PLACEHOLDER);
    }
}
