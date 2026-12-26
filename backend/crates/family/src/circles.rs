//! Family circles (F-24): opening, seeing and closing one.

use crate::{Family, FamilyError, InviteView, name};
use uuid::Uuid;

/// Whether the shared pet is alive (Home) or has passed away (Forever). Chooses the tone of the
/// care lines (X-04); always said by the owner, never assumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PetMode {
    /// The pet is alive.
    Home,
    /// The pet has passed away.
    Forever,
}

impl PetMode {
    /// The stored and copy-key form.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Forever => "forever",
        }
    }
}

/// Someone in a circle, as the others see them: a name and nothing else about their account.
#[derive(Debug, Clone)]
pub struct MemberView {
    /// Their place in this circle (not their account id).
    pub member_id: Uuid,
    /// What the circle calls them.
    pub display_name: String,
    /// Whether this is the person asking.
    pub is_you: bool,
    /// Whether they own the circle.
    pub owns_it: bool,
}

/// A circle, as one of its members sees it.
#[derive(Debug, Clone)]
pub struct CircleView {
    /// The circle.
    pub circle_id: Uuid,
    /// The pet it shares.
    pub pet_id: Uuid,
    /// `home` or `forever`.
    pub mode: String,
    /// Whether the person asking owns it.
    pub you_own_it: bool,
    /// Everyone in it: the owner first, then in the order they joined.
    pub members: Vec<MemberView>,
    /// Invites that are still open; only the owner is shown any.
    pub invites: Vec<InviteView>,
}

impl Family {
    /// Opens a circle for the owner's pet, with the owner as its first member.
    // QC-NOTE: pets live on the device and sync later, so a pet id is taken on trust, as in the
    // pet studio. An account can only ever share ids it sends itself.
    // QC-NOTE: the mode is set here and nothing changes it yet. The switch from Home to Forever (X-06,
    // M9) must update the circle too, or its lines would keep the Home tone.
    pub async fn open_circle(
        &self,
        owner: Uuid,
        pet_id: Uuid,
        mode: PetMode,
        display_name: &str,
    ) -> Result<Uuid, FamilyError> {
        let display_name = name::clean(display_name).ok_or(FamilyError::Invalid("display_name"))?;
        self.circle_size(owner).await?;
        let (circle_id, now) = (Uuid::new_v4(), self.clock.now());
        let mut tx = self.pool.begin().await?;
        let mode = mode.as_str();
        sqlx::query_file!(
            "queries/insert_circle.sql",
            circle_id,
            owner,
            pet_id,
            mode,
            now
        )
        .execute(&mut *tx)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(db) if db.is_unique_violation() => FamilyError::CircleExists,
            _ => e.into(),
        })?;
        sqlx::query_file!(
            "queries/insert_member.sql",
            Uuid::new_v4(),
            circle_id,
            owner,
            display_name,
            now,
            now
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(circle_id)
    }

    /// Every circle this account is in, with the names of the people in it.
    pub async fn circles(&self, account_id: Uuid) -> Result<Vec<CircleView>, FamilyError> {
        let rows = sqlx::query_file!("queries/list_circles.sql", account_id)
            .fetch_all(&self.pool)
            .await?;
        let mut circles: Vec<CircleView> = Vec::new();
        for r in rows {
            let member = MemberView {
                member_id: r.member_id,
                display_name: r.display_name,
                is_you: r.is_you,
                owns_it: r.owns_it,
            };
            match circles.last_mut() {
                Some(c) if c.circle_id == r.circle_id => c.members.push(member),
                _ => circles.push(CircleView {
                    circle_id: r.circle_id,
                    pet_id: r.pet_id,
                    mode: r.pet_mode,
                    you_own_it: r.you_own_it,
                    members: vec![member],
                    invites: Vec::new(),
                }),
            }
        }
        let now = self.clock.now();
        let invites = sqlx::query_file!("queries/list_invites.sql", account_id, now)
            .fetch_all(&self.pool)
            .await?;
        for i in invites {
            if let Some(c) = circles.iter_mut().find(|c| c.circle_id == i.circle_id) {
                c.invites.push(InviteView {
                    invite_id: i.id,
                    answered_by: i.display_name,
                    expires_at: i.expires_at,
                });
            }
        }
        Ok(circles)
    }

    /// Closes a circle for everyone: its members, invites and care lines go with it. Only its
    /// owner can (rule 10); for anyone else it is "not found".
    pub async fn close_circle(&self, owner: Uuid, circle_id: Uuid) -> Result<(), FamilyError> {
        let closed = sqlx::query_file!("queries/delete_circle.sql", circle_id, owner)
            .execute(&self.pool)
            .await?
            .rows_affected();
        (closed > 0).then_some(()).ok_or(FamilyError::NotFound)
    }
}
