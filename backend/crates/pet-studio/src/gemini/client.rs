//! The Gemini HTTP adapter for [`ArtGenerator`].
//!
//! The key goes only in the `x-goog-api-key` header, marked sensitive (so the HTTP stack's own
//! debug output hides it), never in the URL: a client error can print a URL, never a header.
//! Every failure maps to a fixed [`GenError`]; no response body, URL or key is ever put in an
//! error or a log line. Nothing here logs at all.

use super::key::GeminiApiKey;
use super::{MODEL, wire};
use crate::ports::{ArtGenerator, GenError, PaintRequest, Painting};
use crate::worker::MAX_ART_BYTES;
use async_trait::async_trait;
use reqwest::header::{CONTENT_TYPE, HeaderValue};
use std::time::Duration;

/// Google's public Gemini API endpoint (served over TLS; the client verifies certificates).
pub const ENDPOINT: &str = "https://generativelanguage.googleapis.com/v1beta";
/// How long one painting may take before it is treated as unavailable.
const TIMEOUT: Duration = Duration::from_secs(120);
/// Largest response accepted (a 1K image in base64 plus JSON is far below this).
const MAX_RESPONSE_BYTES: usize = 40 * 1024 * 1024;

/// Gemini Nano Banana 3 behind [`ArtGenerator`].
pub struct GeminiArtGenerator {
    http: reqwest::Client,
    key: GeminiApiKey,
    url: String,
}

impl std::fmt::Debug for GeminiArtGenerator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeminiArtGenerator")
            .field("url", &self.url)
            .field("key", &self.key)
            .finish()
    }
}

/// The adapter could not be set up (the TLS stack failed to start). Names no value.
#[derive(Debug, Clone, Copy, thiserror::Error)]
#[error("the Gemini HTTP client could not be built")]
pub struct ClientBuildError;

impl GeminiArtGenerator {
    /// Builds the adapter. Needs a [`GeminiApiKey`], which only exists once `GEMINI_API_KEY`
    /// was read, so the adapter can never be built without the key. Makes no network call.
    pub fn new(key: GeminiApiKey) -> Result<Self, ClientBuildError> {
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| ClientBuildError)?;
        Ok(Self {
            http,
            key,
            url: format!("{ENDPOINT}/models/{MODEL}:generateContent"),
        })
    }

    /// Builds the HTTP request without sending it.
    pub(crate) fn build(&self, req: &PaintRequest) -> Result<reqwest::Request, GenError> {
        let mut key =
            HeaderValue::from_str(self.key.expose()).map_err(|_| GenError::Failed("bad_key"))?;
        key.set_sensitive(true);
        let body = serde_json::to_vec(&wire::request_body(req))
            .map_err(|_| GenError::Failed("request_encoding"))?;
        self.http
            .post(&self.url)
            .header("x-goog-api-key", key)
            .header(CONTENT_TYPE, "application/json")
            .body(body)
            .build()
            .map_err(|_| GenError::Failed("request_build"))
    }
}

#[async_trait]
impl ArtGenerator for GeminiArtGenerator {
    async fn paint(&self, req: &PaintRequest) -> Result<Painting, GenError> {
        let request = self.build(req)?;
        let res = self
            .http
            .execute(request)
            .await
            .map_err(|_| GenError::Unavailable)?;
        let status = res.status();
        if status.as_u16() == 429 || status.is_server_error() {
            return Err(GenError::Unavailable);
        }
        if status.as_u16() == 401 || status.as_u16() == 403 {
            return Err(GenError::Failed("not_authorised"));
        }
        if !status.is_success() {
            return Err(GenError::Failed("request_refused"));
        }
        if res
            .content_length()
            .is_some_and(|n| n > MAX_RESPONSE_BYTES as u64)
        {
            return Err(GenError::Failed("response_too_large"));
        }
        let body = res.bytes().await.map_err(|_| GenError::Unavailable)?;
        if body.len() > MAX_RESPONSE_BYTES {
            return Err(GenError::Failed("response_too_large"));
        }
        wire::parse_response(&body, MAX_ART_BYTES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::Image;
    use crate::templates::{Species, Template};
    use crate::tweaks::Tweaks;

    // A made-up value, never a real key. No test here sends a request.
    const PLACEHOLDER: &str = "placeholder-for-redaction-test";

    fn adapter() -> GeminiArtGenerator {
        let key = GeminiApiKey::from_env(|_| Some(PLACEHOLDER.to_owned())).expect("present");
        GeminiArtGenerator::new(key).expect("client builds without the network")
    }

    fn request() -> PaintRequest {
        PaintRequest {
            photo: Image {
                bytes: vec![0xFF, 0xD8, 0xFF, 0xE0],
                content_type: "image/jpeg",
            },
            reference_art: None,
            species: Species::Cat,
            size: None,
            template_candidates: Template::candidates(Species::Cat),
            tweaks: Tweaks::default(),
        }
    }

    #[test]
    fn the_key_travels_only_in_a_sensitive_header_never_the_url() {
        let a = adapter();
        let r = a.build(&request()).expect("request");
        let url = r.url().as_str();
        assert_eq!(
            url,
            "https://generativelanguage.googleapis.com/v1beta/models/gemini-nano-banana-3:generateContent"
        );
        assert!(!url.contains(PLACEHOLDER));
        assert!(!url.contains("key="));
        let header = r.headers().get("x-goog-api-key").expect("key header");
        assert!(header.is_sensitive());
        assert!(!format!("{:?}", r.headers()).contains(PLACEHOLDER));
        assert!(!format!("{r:?}").contains(PLACEHOLDER));
        assert!(!format!("{a:?}").contains(PLACEHOLDER));
    }

    #[test]
    fn every_error_is_a_fixed_text_without_the_key() {
        for e in [
            GenError::Unavailable,
            GenError::Refused,
            GenError::Failed("not_authorised"),
        ] {
            assert!(!e.to_string().contains(PLACEHOLDER));
        }
        assert!(!ClientBuildError.to_string().contains(PLACEHOLDER));
    }
}
