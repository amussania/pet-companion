//! The backend HTTP service (one Axum service, modular monolith; CLAUDE.md section 3).
//!
//! M2 routes cover accounts only: age gate, parental consent, sign-up, sign-in and out, export
//! and deletion. All user-facing text in responses comes from `docs/copy/` ([`copy`]).

pub mod app;
pub mod auth;
pub mod config;
pub mod copy;
pub mod error;
mod extract;
pub mod local;
mod routes;
mod sources;
pub mod state;

pub use app::{router, router_with_local_media};
pub use sources::account_data_sources;
pub use state::AppState;
