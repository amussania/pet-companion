//! Accounts module (CLAUDE.md section 5: backend/crates/accounts).
//!
//! - Age gate first (rule 11, X-01): [`age_gate::evaluate`] is a pure function that runs before
//!   anything is written. A person under 18 cannot finish sign-up without a verified parental
//!   consent record; the schema refuses a minor account without one.
//! - Leaving is easy (rule 10, X-02): [`Accounts::export`] returns everything the account owns,
//!   [`Accounts::delete_account`] removes it from Postgres, object storage and caches for good.
//! - Sessions are opaque random bearer tokens stored only as SHA-256 hashes; they expire and can
//!   be revoked. Passwords are hashed with Argon2id off the async runtime.
//!
//! Other backend modules plug their own tables into export and deletion through the
//! [`AccountData`] trait; modules talk through traits, never HTTP.

pub mod age_gate;
pub mod clock;
pub mod config;
mod consent;
pub mod data;
mod deletion;
pub mod email;
mod error;
mod export;
mod own_data;
mod password;
pub mod ports;
pub mod secrets;
mod service;
mod sessions;
mod signup;
#[cfg(feature = "test-support")]
pub mod testing;

pub use config::{AccountsConfig, MinorSignups};
pub use consent::{
    ConsentRequestCreated, MAX_OPEN_CONSENT_REQUESTS_PER_PARENT, ParentConsentGiven,
};
pub use data::{AccountData, NO_ACCOUNT_DATA_TABLES};
pub use deletion::DeletionReceipt;
pub use error::AccountsError;
pub use export::AccountExport;
pub use service::{Accounts, Ports};
pub use sessions::{AuthedSession, IssuedSession};
pub use signup::{ConsentClaim, SignUp};
