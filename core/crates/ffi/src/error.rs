//! The one error type that crosses to the shells. Messages are for developers and never shown:
//! the shells show a kind line from docs/copy instead.

use store::StoreError;

/// Why a call into the core did not work.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum PetError {
    /// The on-device database could not be read or written.
    #[error("storage: {0}")]
    Storage(String),
    /// A code sent by the shell is not one the core knows.
    #[error("unknown code: {0}")]
    UnknownCode(String),
    /// The pet's name was empty.
    #[error("a pet needs a name")]
    EmptyName,
    /// There is no pet on this device yet.
    #[error("no pet yet")]
    NoPet,
    /// There already is a pet on this device.
    #[error("there is already a pet")]
    PetExists,
    /// Everything on this device was deleted. Open the core again to start over.
    #[error("everything was deleted")]
    Erased,
}

impl From<StoreError> for PetError {
    fn from(e: StoreError) -> Self {
        Self::Storage(e.to_string())
    }
}

impl From<pet_model::ParseError> for PetError {
    fn from(e: pet_model::ParseError) -> Self {
        Self::UnknownCode(e.to_string())
    }
}

impl From<pet_model::ModelError> for PetError {
    fn from(e: pet_model::ModelError) -> Self {
        match e {
            pet_model::ModelError::EmptyName => Self::EmptyName,
            other => Self::UnknownCode(other.to_string()),
        }
    }
}
