//! Memories the person keeps with the pet. Never deleted because of payment (rule 9).

use crate::ids::{MemoryId, PetId};
use crate::time::Timestamp;

crate::named_enum! {
    /// What kind of memory this is.
    pub enum MemoryKind {
        /// A written note.
        Note => "note",
        /// A photo, stored by reference.
        Photo => "photo",
        /// A moment the app saved, such as a first trick.
        Moment => "moment",
    }
}

/// A memory attached to a pet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Memory {
    /// The memory's identifier.
    pub id: MemoryId,
    /// The pet it belongs to.
    pub pet_id: PetId,
    /// When it was saved, in UTC.
    pub created_at: Timestamp,
    /// What kind of memory it is.
    pub kind: MemoryKind,
    /// The note text, or a reference to the photo. Written by the person, not by the app.
    pub body: String,
}
