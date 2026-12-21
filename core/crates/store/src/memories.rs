//! Saving and listing memories. Nothing here deletes a memory (rule 9: never removed because
//! of payment). Deleting a memory the person chooses to remove is part of M9's memory jar.

use crate::error::StoreError;
use crate::store::Store;
use pet_model::{Memory, MemoryId, MemoryKind, PetId, Timestamp};
use rusqlite::params;

impl Store {
    /// Saves a memory for an existing pet.
    pub fn add_memory(&self, memory: &Memory) -> Result<(), StoreError> {
        if !self.has_pet(&memory.pet_id)? {
            return Err(StoreError::UnknownPet(memory.pet_id.as_str().to_owned()));
        }
        self.conn.execute(
            "INSERT INTO memories (id, pet_id, created_at_utc, kind, body) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                memory.id.as_str(),
                memory.pet_id.as_str(),
                memory.created_at.0,
                memory.kind.code(),
                memory.body,
            ],
        )?;
        Ok(())
    }

    /// Every memory of a pet, oldest first.
    pub fn memories(&self, pet: &PetId) -> Result<Vec<Memory>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, created_at_utc, kind, body FROM memories \
             WHERE pet_id = ?1 ORDER BY created_at_utc, id",
        )?;
        let rows = stmt.query_map(params![pet.as_str()], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, at, kind, body) = row?;
            out.push(Memory {
                id: MemoryId::new(id)?,
                pet_id: pet.clone(),
                created_at: Timestamp(at),
                kind: MemoryKind::from_code(&kind)?,
                body,
            });
        }
        Ok(out)
    }
}
