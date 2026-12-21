//! On-device storage for the pet core (CLAUDE.md s4: SQLite via rusqlite, migrations in core).
//!
//! - Forward-only migrations tracked with `user_version`; a newer database is refused.
//! - Pets are stored with an explicit, checked mode column with no default (X-04).
//! - Days together (F-19, rule 2) is a set of local days that is only ever added to.
//! - Memories are kept; nothing here removes them (rule 9).
//!
//! Sync with the backend (`core/crates/sync`) comes with the backend milestones.

mod days;
mod error;
mod memories;
pub mod migrations;
mod pets;
mod store;

pub use error::StoreError;
pub use store::Store;
