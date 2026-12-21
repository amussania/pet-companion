//! The pet.
//!
//! Rule 1: the pet record has no health, weight, hunger or age-out field. Rule 8: it has no
//! field for the date a pet passed away; anniversary care (M12) is a separate opt-in record.
//! X-04: `mode` is required by the only constructor.

use crate::error::ModelError;
use crate::ids::PetId;
use crate::mode::Mode;
use crate::time::Timestamp;
use crate::traits::Traits;

/// A pet as the core knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pet {
    id: PetId,
    name: String,
    mode: Mode,
    traits: Traits,
    created_at: Timestamp,
}

impl Pet {
    /// Builds a pet. The mode must be chosen explicitly (X-04); an empty name is rejected.
    pub fn new(
        id: PetId,
        name: impl Into<String>,
        mode: Mode,
        traits: Traits,
        created_at: Timestamp,
    ) -> Result<Self, ModelError> {
        let name = name.into().trim().to_owned();
        if name.is_empty() {
            return Err(ModelError::EmptyName);
        }
        Ok(Self {
            id,
            name,
            mode,
            traits,
            created_at,
        })
    }

    /// The pet's identifier.
    pub fn id(&self) -> &PetId {
        &self.id
    }

    /// The pet's name, trimmed.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Home or Forever (X-04).
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// The pet's personality traits.
    pub fn traits(&self) -> Traits {
        self.traits
    }

    /// When the pet was first met, in UTC.
    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }
}
