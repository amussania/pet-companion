//! Pet studio (CLAUDE.md section 5: backend/crates/pet-studio), M3: F-03 and F-04.
//!
//! - Photo upload ([`Studio::upload_photo`]): type and size are checked from the bytes themselves
//!   (magic bytes, not the file name or the client's word) before anything is stored. Photos are
//!   private: stored under `accounts/{id}/studio/photos/{random}`, reached only through
//!   short-lived signed URLs, never logged.
//! - Art jobs ([`Studio::start_first_painting`], [`worker`]): painting runs as a job on a queue
//!   (SQS in production, a port here); the app polls and never waits on it.
//! - Template matching ([`templates`]): the body template is picked from a small fixed list,
//!   from the generator's look at the photo when it names one of them, otherwise from what the
//!   owner told us.
//! - The tweak step (F-03): "does this look like them?" The owner answers with fixed choices
//!   (coat, eyes, markings, ears, body). Adjustments are always free and kept on the job; a
//!   repaint is a new job, counted against limits from config, never from code, and from a usage
//!   ledger, so deleting a painting never gives a limit back.
//! - The artist likeness check (F-04): an opt-in, unlocked (paid in M8, or granted) job enters
//!   the artist queue once. Artists are a role; they see only that job's photo and paintings, and
//!   every view and change is written to an audit log in the same transaction.
//! - The art generator sits behind [`ports::ArtGenerator`]. The real adapter is Gemini Nano Banana
//!   3 ([`gemini`]), whose key is read once at startup from `GEMINI_API_KEY` and nowhere else.
//!   Tests use a fake and never reach the network.
//!
//! Export and deletion (rule 10, X-02): [`StudioTables`] plugs every studio table into the
//! accounts module's export and delete.

mod answer;
pub mod artist;
pub mod config;
mod error;
pub mod gemini;
pub mod images;
mod jobs;
mod keys;
mod likeness;
pub mod local_media;
mod own_data;
mod photos;
pub mod ports;
mod service;
pub mod templates;
#[cfg(feature = "test-support")]
pub mod testing;
pub mod tweaks;
pub mod worker;

pub use answer::{Answer, Answered};
pub use artist::{ArtistJobView, QueueEntry};
pub use config::StudioConfig;
pub use error::StudioError;
pub use jobs::{JobView, LikenessView, NewPainting, PetMode};
pub use likeness::{LIKENESS_TURNAROUND_PROMISE, LikenessRequested};
pub use own_data::StudioTables;
pub use photos::{PhotoView, UploadedPhoto};
pub use service::{Studio, StudioPorts};
