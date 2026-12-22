//! Store errors.

use thiserror::Error;

/// Something went wrong reading or writing the on-device store.
#[derive(Debug, Error)]
pub enum StoreError {
    /// SQLite reported an error.
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// A stored code did not parse back into a model type.
    #[error("stored value did not parse: {0}")]
    Parse(#[from] pet_model::ParseError),
    /// A stored value failed model validation.
    #[error("stored value is invalid: {0}")]
    Model(#[from] pet_model::ModelError),
    /// The database was written by a newer app version. It is never migrated down.
    #[error("database schema version {found} is newer than this app supports ({supported})")]
    SchemaTooNew {
        /// The version found in the file.
        found: u32,
        /// The newest version this build knows.
        supported: u32,
    },
    /// The database file could not be removed.
    #[error("could not remove the database file: {0}")]
    Erase(std::io::Error),
    /// The pet is not in the store.
    #[error("no pet with id {0:?}")]
    UnknownPet(String),
}
