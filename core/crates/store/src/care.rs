//! The pet's care state between runs: mood, times, the morning hello and any rest or pause
//! (F-12, F-13, F-33). A plain row; what it means is decided by the pet brain.

use crate::error::StoreError;
use crate::store::Store;
use pet_model::{Away, AwayKind, LocalDay, Mood, PetId, Timestamp};
use rusqlite::{OptionalExtension, params};

/// A saved care state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CareState {
    /// The mood.
    pub mood: Mood,
    /// The last time the person was with the pet.
    pub last_interaction: Timestamp,
    /// The last time it was fed.
    pub last_fed: Timestamp,
    /// The local day of the last morning hello.
    pub hello_day: Option<LocalDay>,
    /// A rest or pause in progress.
    pub away: Option<Away>,
}

impl Store {
    /// Saves a pet's care state, replacing the earlier one.
    pub fn save_care(&self, pet: &PetId, s: &CareState) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO care_states (pet_id, mood, last_interaction_utc, last_fed_utc, hello_day, \
             away_kind, away_since_utc, away_until_utc) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) \
             ON CONFLICT (pet_id) DO UPDATE SET mood = excluded.mood, \
             last_interaction_utc = excluded.last_interaction_utc, \
             last_fed_utc = excluded.last_fed_utc, hello_day = excluded.hello_day, \
             away_kind = excluded.away_kind, away_since_utc = excluded.away_since_utc, \
             away_until_utc = excluded.away_until_utc",
            params![
                pet.as_str(),
                s.mood.code(),
                s.last_interaction.0,
                s.last_fed.0,
                s.hello_day.map(|d| d.0),
                s.away.map(|a| a.kind.code()),
                s.away.map(|a| a.since.0),
                s.away.and_then(|a| a.until).map(|t| t.0),
            ],
        )?;
        Ok(())
    }

    /// Loads a pet's care state, or `None` if it was never saved.
    pub fn care(&self, pet: &PetId) -> Result<Option<CareState>, StoreError> {
        let row = self
            .conn
            .query_row(
                "SELECT mood, last_interaction_utc, last_fed_utc, hello_day, away_kind, \
                 away_since_utc, away_until_utc FROM care_states WHERE pet_id = ?1",
                params![pet.as_str()],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<i32>>(3)?,
                        r.get::<_, Option<String>>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                        r.get::<_, Option<i64>>(6)?,
                    ))
                },
            )
            .optional()?;
        let Some((mood, seen, fed, hello, kind, since, until)) = row else {
            return Ok(None);
        };
        let away = match (kind, since) {
            (Some(kind), Some(since)) => Some(Away {
                kind: AwayKind::from_code(&kind)?,
                since: Timestamp(since),
                until: until.map(Timestamp),
            }),
            _ => None,
        };
        Ok(Some(CareState {
            mood: Mood::from_code(&mood)?,
            last_interaction: Timestamp(seen),
            last_fed: Timestamp(fed),
            hello_day: hello.map(LocalDay),
            away,
        }))
    }
}
