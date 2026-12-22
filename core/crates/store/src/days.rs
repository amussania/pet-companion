//! Days together (F-19, rule 2): distinct local days with any interaction.
//!
//! Each interaction inserts its local day with INSERT OR IGNORE; the count is the number of
//! stored days. Nothing in this crate removes or changes a day, and triggers in the schema
//! abort any attempt to, so the count can never go down, even if the device clock moves back
//! or an older day arrives late from sync.

// QC-NOTE: counts days with any interaction, as CLAUDE.md rule 2 says; the 2026-12-18 open
// question (any interaction or every calendar day since meeting) is still open for AV.
// The schema blocks deleting stored days, so a pet with counted days cannot be deleted row by
// row. On-device account deletion removes the whole database file instead (`Store::erase`, X-02).
use crate::error::StoreError;
use crate::store::Store;
use pet_model::{DaysTogether, LocalDay, PetId};
use rusqlite::params;

impl Store {
    /// Records an interaction on `day` (the device's local day) and returns days together.
    /// A day already counted is not counted again; a missed day is simply not added (rule 2).
    pub fn record_interaction(
        &self,
        pet: &PetId,
        day: LocalDay,
    ) -> Result<DaysTogether, StoreError> {
        if !self.has_pet(pet)? {
            return Err(StoreError::UnknownPet(pet.as_str().to_owned()));
        }
        self.conn.execute(
            "INSERT OR IGNORE INTO interaction_days (pet_id, local_day) VALUES (?1, ?2)",
            params![pet.as_str(), day.0],
        )?;
        self.days_together(pet)
    }

    /// Days together for a pet: the number of distinct local days with any interaction.
    pub fn days_together(&self, pet: &PetId) -> Result<DaysTogether, StoreError> {
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM interaction_days WHERE pet_id = ?1",
            params![pet.as_str()],
            |r| r.get(0),
        )?;
        Ok(DaysTogether::from_count(
            u32::try_from(count).unwrap_or(u32::MAX),
        ))
    }
}
