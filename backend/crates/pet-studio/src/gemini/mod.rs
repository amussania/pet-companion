//! The real art generator: Google Gemini Nano Banana 3 (`gemini-nano-banana-3`), 1K output
//! (AV's decision, docs/OPEN_QUESTIONS.md 2026-12-21; transfer abroad in
//! docs/adr/0002-gemini-art-provider.md).
//!
//! - [`key`]: the API key, read once at startup from `GEMINI_API_KEY` through an injected
//!   lookup. It cannot be printed, cloned or serialised, and the adapter cannot be built without
//!   one.
//! - [`wire`]: pure functions that build the request body and read the response, tested on
//!   fixtures with no network.
//! - [`client`]: the HTTP adapter. The key travels only in the `x-goog-api-key` header (marked
//!   sensitive), never in the URL, so no client error or log line can carry it.
//!
//! Tests never construct the real adapter against the network and never read `GEMINI_API_KEY`.

pub mod client;
pub mod key;
pub mod wire;

pub use client::GeminiArtGenerator;
pub use key::{GEMINI_API_KEY_VAR, GeminiApiKey, MissingGeminiKey};

/// The model AV chose (Nano Banana 3).
pub const MODEL: &str = "gemini-nano-banana-3";
/// Output size AV chose: 1K (1024 px on the long side; square here).
pub const IMAGE_SIZE: &str = "1K";
