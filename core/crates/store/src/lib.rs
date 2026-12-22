//! On-device storage for the pet core (CLAUDE.md s4: SQLite via rusqlite, migrations in core).
//!
//! - Forward-only migrations tracked with `user_version`; a newer database is refused.
//! - Pets are stored with an explicit, checked mode column with no default (X-04).
//! - Days together (F-19, rule 2) is a set of local days that is only ever added to.
//! - Memories are kept; nothing here removes them (rule 9).
//! - Care state, look, settings and the reminder log (M4) survive a restart, so the reminder cap
//!   and a rest never depend on the app staying open.
//! - Deleting is the whole file, only when the person asks (X-02).
//!
//! Sync with the backend (`core/crates/sync`) comes with the backend milestones.

mod care;
mod days;
mod erase;
mod error;
mod looks;
mod memories;
pub mod migrations;
mod pets;
mod reminders;
mod settings;
mod store;

pub use care::CareState;
pub use error::StoreError;
pub use looks::Look;
pub use store::Store;
