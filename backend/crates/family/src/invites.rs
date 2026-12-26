//! Joining and leaving a circle, always by two-way consent (F-24, rule 10).
//!
//! 1. The owner makes an invite and gives its one-time code to someone: "you may join".
//! 2. That person, signed in, looks whose circle it is and answers with the name to go by: "I
//!    want to". A code can be passed on, so this alone does not let them in.
//! 3. The owner sees who answered and says yes to them. Only now is there a member.
//!
//! Until step 3 either side can call it off, and everything runs out after `invite_ttl`. A member
//! can leave, and the owner can remove a member or close the circle, at any time.
//!
//! Locks are taken in one order, the same as account deletion: account, circle, then the rest.

use crate::{Family, FamilyError, name};
use pet_accounts::secrets;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

/// A new invite, for the owner to pass on.
#[derive(Clone)]
pub struct NewInvite {
    /// The invite.
    pub invite_id: Uuid,
    /// The one-time code. Shown once; only its hash is stored. Never logged.
    pub code: String,
    /// When it runs out (UTC).
    pub expires_at: OffsetDateTime,
}

/// What an invited person sees before answering.
#[derive(Debug, Clone)]
pub struct InviteLook {
    /// The name of the person whose circle it is.
    pub from: String,
    /// When the invite runs out (UTC).
    pub expires_at: OffsetDateTime,
}

/// An invite as the circle's owner sees it.
#[derive(Debug, Clone)]
pub struct InviteView {
    /// The invite.
    pub invite_id: Uuid,
    /// Who said yes to it and is waiting for the owner's yes, if anyone has.
    pub answered_by: Option<String>,
    /// When it runs out (UTC).
    pub expires_at: OffsetDateTime,
}

fn code_hash(code: &str) -> Result<[u8; 32], FamilyError> {
    secrets::hash_presented(code).ok_or(FamilyError::InviteInvalid)
}

/// Holds a circle the account owns until the transaction ends, so places are counted and given
/// out one at a time.
async fn lock_owned(
    conn: &mut PgConnection,
    circle_id: Uuid,
    owner: Uuid,
) -> Result<(), FamilyError> {
    sqlx::query_file!("queries/lock_owned_circle.sql", circle_id, owner)
        .fetch_optional(conn)
        .await?
        .map(|_| ())
        .ok_or(FamilyError::NotFound)
}

impl Family {
    /// Makes an invite to a circle this account owns: the owner's side of the consent. Refused
    /// when members and open invites already fill the places the owner's plan gives.
    pub async fn invite(&self, owner: Uuid, circle_id: Uuid) -> Result<NewInvite, FamilyError> {
        let secret = secrets::issue().map_err(|e| FamilyError::Port {
            port: "random source",
            detail: e.to_string(),
        })?;
        // The caller's own plan, asked before anything is locked.
        let size = self.circle_size(owner).await?;
        let (invite_id, now) = (Uuid::new_v4(), self.clock.now());
        let expires_at = now + self.config.invite_ttl;
        let mut tx = self.pool.begin().await?;
        lock_owned(&mut tx, circle_id, owner).await?;
        let taken = sqlx::query_file!("queries/count_places.sql", circle_id, now)
            .fetch_one(&mut *tx)
            .await?
            .n;
        if taken >= size {
            return Err(FamilyError::CircleFull);
        }
        sqlx::query_file!(
            "queries/insert_invite.sql",
            invite_id,
            circle_id,
            &secret.hash[..],
            now,
            expires_at
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(NewInvite {
            invite_id,
            code: secret.plaintext,
            expires_at,
        })
    }

    /// Whose circle a code is for, so the person can decide. Changes nothing.
    pub async fn look_at_invite(&self, code: &str) -> Result<InviteLook, FamilyError> {
        let hash = code_hash(code)?;
        let row = sqlx::query_file!("queries/find_invite.sql", &hash[..], self.clock.now())
            .fetch_optional(&self.pool)
            .await?
            .ok_or(FamilyError::InviteInvalid)?;
        Ok(InviteLook {
            from: row.from_name,
            expires_at: row.expires_at,
        })
    }

    /// The invited person's yes, with the name they want to go by. Uses the code up and waits
    /// for the owner; returns the invite. A refused answer leaves the code usable.
    pub async fn accept_invite(
        &self,
        account_id: Uuid,
        code: &str,
        display_name: &str,
    ) -> Result<Uuid, FamilyError> {
        let display_name = name::clean(display_name).ok_or(FamilyError::Invalid("display_name"))?;
        let hash = code_hash(code)?;
        let now = self.clock.now();
        let mut tx = self.pool.begin().await?;
        let circle_id = sqlx::query_file!("queries/find_invite.sql", &hash[..], now)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(FamilyError::InviteInvalid)?
            .circle_id;
        sqlx::query_file!("queries/hold_account.sql", account_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(FamilyError::NotFound)?;
        sqlx::query_file!("queries/lock_circle.sql", circle_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(FamilyError::InviteInvalid)?;
        let taken = sqlx::query_file!(
            "queries/who_is_here.sql",
            circle_id,
            account_id,
            display_name,
            now
        )
        .fetch_one(&mut *tx)
        .await?;
        if taken.already_in {
            return Err(FamilyError::AlreadyMember);
        }
        if taken.name_taken {
            return Err(FamilyError::NameTaken);
        }
        let invite_id = sqlx::query_file!(
            "queries/answer_invite.sql",
            &hash[..],
            account_id,
            display_name,
            now,
            now + self.config.invite_ttl
        )
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(FamilyError::InviteInvalid)?
        .id;
        tx.commit().await?;
        Ok(invite_id)
    }

    /// The owner's yes to the person who answered: they are now in the circle. Returns their
    /// member id. The plan and the places are checked again, because either may have changed.
    pub async fn approve_invite(&self, owner: Uuid, invite_id: Uuid) -> Result<Uuid, FamilyError> {
        let waiting = sqlx::query_file!(
            "queries/find_answered_invite.sql",
            invite_id,
            owner,
            self.clock.now()
        )
        .fetch_optional(&self.pool)
        .await?
        .ok_or(FamilyError::InviteInvalid)?;
        let size = self.circle_size(owner).await?;
        let mut tx = self.pool.begin().await?;
        sqlx::query_file!("queries/hold_account.sql", waiting.accepted_by)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(FamilyError::InviteInvalid)?;
        lock_owned(&mut tx, waiting.circle_id, owner).await?;
        let members = sqlx::query_file!("queries/count_members.sql", waiting.circle_id)
            .fetch_one(&mut *tx)
            .await?
            .n;
        if members >= size {
            return Err(FamilyError::CircleFull);
        }
        // Taken out here, so an invite called off a moment ago cannot still let someone in.
        let answer = sqlx::query_file!("queries/take_answered_invite.sql", invite_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(FamilyError::InviteInvalid)?;
        let member_id = Uuid::new_v4();
        sqlx::query_file!(
            "queries/insert_member.sql",
            member_id,
            waiting.circle_id,
            waiting.accepted_by,
            answer.display_name,
            answer.accepted_at,
            // Two servers' clocks may differ a little; the owner's yes still came second.
            self.clock.now().max(answer.accepted_at)
        )
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(member_id)
    }

    /// Calls an invite off, for the owner or for the person who answered it. Works whether or not
    /// it was answered, and needs no reason.
    pub async fn cancel_invite(
        &self,
        account_id: Uuid,
        invite_id: Uuid,
    ) -> Result<(), FamilyError> {
        let gone = sqlx::query_file!("queries/cancel_invite.sql", invite_id, account_id)
            .execute(&self.pool)
            .await?
            .rows_affected();
        (gone > 0).then_some(()).ok_or(FamilyError::NotFound)
    }

    /// Leaves a circle (your own membership), or removes someone from a circle you own. Their care
    /// lines go with them. The owner's own membership ends only by closing the circle.
    pub async fn remove_member(
        &self,
        account_id: Uuid,
        member_id: Uuid,
    ) -> Result<(), FamilyError> {
        let left = sqlx::query_file!("queries/delete_member.sql", member_id, account_id)
            .execute(&self.pool)
            .await?
            .rows_affected();
        (left > 0).then_some(()).ok_or(FamilyError::NotFound)
    }

    /// Deletes invites that ran out, with the names in them. Returns how many.
    pub async fn purge_expired_invites(&self) -> Result<u64, FamilyError> {
        let n = sqlx::query_file!("queries/purge_invites.sql", self.clock.now())
            .execute(&self.pool)
            .await?
            .rows_affected();
        Ok(n)
    }
}
