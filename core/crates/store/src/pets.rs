//! Saving and loading pets. The mode is always stored and read back explicitly (X-04).

use crate::care::CareState;
use crate::error::StoreError;
use crate::looks::Look;
use crate::store::Store;
use pet_model::{Level, Mode, Pet, PetId, SleepSpot, Timestamp, Toy, Traits};
use rusqlite::{OptionalExtension, params};

impl Store {
    /// Saves a new pet. Its mode is written as given; the column has no default (X-04).
    pub fn insert_pet(&self, pet: &Pet) -> Result<(), StoreError> {
        let t = pet.traits();
        self.conn.execute(
            "INSERT INTO pets (id, name, mode, energy, affection, sleep_spot, favourite_toy, \
             head_tilt, whistle_reaction, zoomies_after_dinner, created_at_utc) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                pet.id().as_str(),
                pet.name(),
                pet.mode().code(),
                t.energy.code(),
                t.affection.code(),
                t.sleep_spot.code(),
                t.favourite_toy.map(Toy::code),
                t.head_tilt,
                t.whistle_reaction,
                t.zoomies_after_dinner,
                pet.created_at().0,
            ],
        )?;
        Ok(())
    }

    /// Saves a new pet with its look and care state: all of them or none, so a crash during
    /// onboarding never leaves half a pet.
    pub fn insert_new_pet(
        &self,
        pet: &Pet,
        look: &Look,
        care: &CareState,
    ) -> Result<(), StoreError> {
        let tx = self.conn.unchecked_transaction()?;
        self.insert_pet(pet)?;
        self.save_look(pet.id(), look)?;
        self.save_care(pet.id(), care)?;
        tx.commit()?;
        Ok(())
    }

    /// Loads a pet, or `None` if there is no pet with that id. An unknown stored mode is an
    /// error, never a default (X-04).
    pub fn get_pet(&self, id: &PetId) -> Result<Option<Pet>, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, name, mode, energy, affection, sleep_spot, favourite_toy, head_tilt, \
                 whistle_reaction, zoomies_after_dinner, created_at_utc FROM pets WHERE id = ?1",
                params![id.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                        r.get::<_, String>(3)?,
                        r.get::<_, String>(4)?,
                        r.get::<_, String>(5)?,
                        r.get::<_, Option<String>>(6)?,
                        r.get::<_, bool>(7)?,
                        r.get::<_, bool>(8)?,
                        r.get::<_, bool>(9)?,
                        r.get::<_, i64>(10)?,
                    ))
                },
            )
            .optional()?;
        let Some((pid, name, mode, energy, affection, spot, toy, tilt, whistle, zoomies, at)) = row
        else {
            return Ok(None);
        };
        let traits = Traits {
            energy: Level::from_code(&energy)?,
            affection: Level::from_code(&affection)?,
            sleep_spot: SleepSpot::from_code(&spot)?,
            favourite_toy: toy.as_deref().map(Toy::from_code).transpose()?,
            head_tilt: tilt,
            whistle_reaction: whistle,
            zoomies_after_dinner: zoomies,
        };
        let pet = Pet::new(
            PetId::new(pid)?,
            name,
            Mode::from_code(&mode)?,
            traits,
            Timestamp(at),
        )?;
        Ok(Some(pet))
    }

    /// The pet on this device that was met first, if there is one.
    pub fn first_pet(&self) -> Result<Option<Pet>, StoreError> {
        let id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM pets ORDER BY created_at_utc, id LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match id {
            Some(id) => self.get_pet(&PetId::new(id)?),
            None => Ok(None),
        }
    }

    /// Whether a pet with this id exists.
    pub fn has_pet(&self, id: &PetId) -> Result<bool, StoreError> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM pets WHERE id = ?1",
                params![id.as_str()],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }
}
