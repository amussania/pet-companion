//! The log of reminders the pet brought (F-20). Rule 3's cap is counted from here, so closing
//! the app, a restart of the phone or a new process never resets it.

use crate::error::StoreError;
use crate::store::Store;
use pet_model::{LocalDay, NudgeKind, Timestamp};
use rusqlite::params;

impl Store {
    /// The kinds of reminder already sent on `day`.
    pub fn reminders_sent_on(&self, day: LocalDay) -> Result<Vec<NudgeKind>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT kind FROM pet_reminders WHERE local_day = ?1 ORDER BY sent_at_utc")?;
        let rows = stmt.query_map(params![day.0], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(NudgeKind::from_code(&row?)?);
        }
        Ok(out)
    }

    /// Records a reminder. Called before it is shown, so it can only ever be over-counted. Rows
    /// are never pruned: a clock that jumps ahead and back must not make the pet forget what it
    /// already sent, and two small rows a day cost nothing.
    pub fn record_reminder(
        &mut self,
        day: LocalDay,
        kind: NudgeKind,
        at: Timestamp,
    ) -> Result<(), StoreError> {
        self.conn.execute(
            "INSERT INTO pet_reminders (local_day, kind, sent_at_utc) VALUES (?1, ?2, ?3)",
            params![day.0, kind.code(), at.0],
        )?;
        Ok(())
    }
}
