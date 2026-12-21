//! Identifiers. Opaque strings chosen by the caller (UUIDs in practice).

use crate::error::ModelError;

macro_rules! id_type {
    ($(#[$meta:meta])* $name:ident) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub struct $name(String);

        impl $name {
            /// Wraps an identifier. Empty or whitespace-only identifiers are rejected.
            pub fn new(id: impl Into<String>) -> Result<Self, ModelError> {
                let id = id.into();
                if id.trim().is_empty() {
                    return Err(ModelError::EmptyId);
                }
                Ok(Self(id))
            }

            /// The identifier as a string.
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}

id_type!(
    /// Identifies a pet.
    PetId
);
id_type!(
    /// Identifies a memory.
    MemoryId
);
id_type!(
    /// Identifies a nudge.
    NudgeId
);
id_type!(
    /// Identifies a member of a family circle (the circle itself is M5).
    MemberId
);
