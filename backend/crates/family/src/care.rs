//! The care feed (X-11, rule 16): what people in a circle did for the pet, kept for a rolling 7
//! days. A line can only say who did what, and when. Nothing here knows about care that was
//! expected or did not happen, and there is no way to ask.
//!
//! The words are not here: the api crate fills a fixed template from `docs/copy/` with the
//! person's checked display name. What anyone did is never logged.

use crate::{Family, FamilyError};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

/// How long care stays in the feed, and in the database (CLAUDE.md section 3).
pub const FEED_WINDOW: Duration = Duration::days(7);

/// The care a person can give from a circle. A fixed list: never text from a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CareKind {
    /// Gave a biscuit.
    Biscuit,
    /// Gave some curd rice.
    CurdRice,
    /// Petted or cuddled the pet.
    Petting,
}

impl CareKind {
    /// Every kind.
    pub const ALL: [Self; 3] = [Self::Biscuit, Self::CurdRice, Self::Petting];

    /// The stored and copy-key form. The treats use the core's own names (`pet_model::Treat`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Biscuit => "biscuit",
            Self::CurdRice => "curd_rice",
            Self::Petting => "petting",
        }
    }

    /// Reads the stored form; `None` for anything else.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == code)
    }
}

/// One act of care.
#[derive(Clone)]
pub struct CareLine {
    /// Who, by the name the circle knows them by.
    pub display_name: String,
    /// What they did.
    pub kind: CareKind,
    /// When (UTC).
    pub at: OffsetDateTime,
}

/// A circle's feed.
#[derive(Clone)]
pub struct Feed {
    /// `home` or `forever`: which tone the lines are shown in (X-04).
    pub mode: String,
    /// Newest first.
    pub lines: Vec<CareLine>,
}

struct Place {
    member_id: Uuid,
    pet_mode: String,
}

impl Family {
    async fn place(&self, account_id: Uuid, circle_id: Uuid) -> Result<Place, FamilyError> {
        sqlx::query_file_as!(Place, "queries/member_of.sql", circle_id, account_id)
            .fetch_optional(&self.pool)
            .await?
            .ok_or(FamilyError::NotFound)
    }

    /// Records care that this account, a member of the circle, just gave. `id` is made by the
    /// device, so a repeat after a lost reply adds nothing. Past `care_lines_per_day` the care is
    /// still accepted but adds no line, so one person cannot push everyone else out of the feed;
    /// nobody is told they cared too much.
    // QC-NOTE: the time is the server's, so care given offline and sent later shows when it
    // arrives. A device's own time could be wrong or made up; revisit with offline sync.
    pub async fn give_care(
        &self,
        account_id: Uuid,
        circle_id: Uuid,
        id: Uuid,
        kind: CareKind,
    ) -> Result<(), FamilyError> {
        let place = self.place(account_id, circle_id).await?;
        let now = self.clock.now();
        sqlx::query_file!(
            "queries/insert_care.sql",
            place.member_id,
            id,
            kind.as_str(),
            now,
            now - Duration::days(1),
            self.config.care_lines_per_day
        )
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// The circle's newest care, at most `feed_lines` of it and none older than [`FEED_WINDOW`].
    pub async fn feed(&self, account_id: Uuid, circle_id: Uuid) -> Result<Feed, FamilyError> {
        let place = self.place(account_id, circle_id).await?;
        let since = self.clock.now() - FEED_WINDOW;
        let rows = sqlx::query_file!("queries/feed.sql", circle_id, since, self.config.feed_lines)
            .fetch_all(&self.pool)
            .await?;
        let lines = rows
            .into_iter()
            // The table's CHECK allows only known kinds; an unknown one has no template to show.
            .filter_map(|r| {
                CareKind::from_code(&r.kind).map(|kind| CareLine {
                    display_name: r.display_name,
                    kind,
                    at: r.at,
                })
            })
            .collect();
        Ok(Feed {
            mode: place.pet_mode,
            lines,
        })
    }

    /// Deletes care older than [`FEED_WINDOW`]. Returns how much.
    pub async fn purge_old_care(&self) -> Result<u64, FamilyError> {
        let n = sqlx::query_file!("queries/purge_care.sql", self.clock.now() - FEED_WINDOW)
            .execute(&self.pool)
            .await?
            .rows_affected();
        Ok(n)
    }
}
