//! Family module (CLAUDE.md section 5: backend/crates/family), M5: F-24 and X-11.
//!
//! - Circles ([`Family::open_circle`]): one pet shared by its owner with a few people. How many
//!   fit depends on the owner's plan and comes from config; with no known plan nothing opens.
//! - Names ([`name`]): what the circle calls each person. The only family-written text that can
//!   reach the care feed, so a name that would read as absence or blame is refused (rule 16).
//! - Joining ([`Family::invite`], [`Family::accept_invite`], [`Family::approve_invite`]) needs a yes
//!   from both sides, and leaving needs no one's (rule 10).
//! - The care feed ([`Family::give_care`], [`Family::feed`]): only care that happened, 7 days of it.
//!
//! Export and deletion (rule 10, X-02): [`FamilyTables`] plugs every family table into the
//! accounts module's export and delete.

mod care;
mod circles;
pub mod config;
mod error;
mod invites;
pub mod name;
mod own_data;
mod service;

pub use care::{CareKind, CareLine, FEED_WINDOW, Feed};
pub use circles::{CircleView, MemberView, PetMode};
pub use config::FamilyConfig;
pub use error::FamilyError;
pub use invites::{InviteLook, InviteView, NewInvite};
pub use own_data::FamilyTables;
pub use service::Family;
