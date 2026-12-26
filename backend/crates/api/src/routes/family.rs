//! Family routes (F-24). All need a signed-in account, and only ever show circles that account is
//! in (anything else is "not found").
//!
//! - `POST /v1/family/circles`: open a circle for your pet.
//! - `GET /v1/family/circles`: the circles you are in and the names of the people in them.
//! - `DELETE /v1/family/circles/{circle_id}`: close a circle you own, for everyone.
//! - `POST /v1/family/circles/{circle_id}/invites`: the owner asks someone in; replies with a
//!   one-time code to pass on.
//! - `POST /v1/family/invites/look` and `/accept`: whose circle a code is for, and that person's
//!   yes. The code is in the body, never the path, because paths are logged.
//! - `POST /v1/family/invites/{invite_id}/approve`: the owner's yes to who answered. Only now is
//!   the person in.
//! - `DELETE /v1/family/invites/{invite_id}`: either side calls it off.
//! - `POST /v1/family/circles/{circle_id}/care`: care you just gave, as an id and a kind.
//! - `GET /v1/family/circles/{circle_id}/feed`: care that happened, as finished lines (X-11).
//! - `DELETE /v1/family/members/{member_id}`: leave, or remove someone from a circle you own.

use super::rfc3339;
use crate::auth::Authed;
use crate::copy;
use crate::error::ApiError;
use crate::extract::{ValidJson, ValidPath};
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use pet_family::{CareKind, FamilyError, PetMode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum ModeIn {
    Home,
    Forever,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OpenCircle {
    pet_id: Uuid,
    mode: ModeIn,
    display_name: String,
}

#[derive(Serialize)]
pub(crate) struct Opened {
    circle_id: Uuid,
}

/// Opens a circle, with the owner as its first member.
pub(crate) async fn open_circle(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidJson(req): ValidJson<OpenCircle>,
) -> Result<(StatusCode, Json<Opened>), ApiError> {
    let mode = match req.mode {
        ModeIn::Home => PetMode::Home,
        ModeIn::Forever => PetMode::Forever,
    };
    let circle_id = state
        .family
        .open_circle(session.account_id, req.pet_id, mode, &req.display_name)
        .await?;
    Ok((StatusCode::CREATED, Json(Opened { circle_id })))
}

#[derive(Serialize)]
struct MemberOut {
    member_id: Uuid,
    display_name: String,
    is_you: bool,
    owns_it: bool,
}

#[derive(Serialize)]
struct InviteOut {
    invite_id: Uuid,
    answered_by: Option<String>,
    expires_at: String,
}

#[derive(Serialize)]
struct CircleOut {
    circle_id: Uuid,
    pet_id: Uuid,
    mode: String,
    you_own_it: bool,
    members: Vec<MemberOut>,
    invites: Vec<InviteOut>,
}

#[derive(Serialize)]
pub(crate) struct Circles {
    circles: Vec<CircleOut>,
}

/// The circles this account is in.
pub(crate) async fn circles(
    State(state): State<AppState>,
    Authed(session): Authed,
) -> Result<Json<Circles>, ApiError> {
    let circles = state.family.circles(session.account_id).await?;
    let circles = circles
        .into_iter()
        .map(|c| CircleOut {
            circle_id: c.circle_id,
            pet_id: c.pet_id,
            mode: c.mode,
            you_own_it: c.you_own_it,
            members: c
                .members
                .into_iter()
                .map(|m| MemberOut {
                    member_id: m.member_id,
                    display_name: m.display_name,
                    is_you: m.is_you,
                    owns_it: m.owns_it,
                })
                .collect(),
            invites: c
                .invites
                .into_iter()
                .map(|i| InviteOut {
                    invite_id: i.invite_id,
                    answered_by: i.answered_by,
                    expires_at: rfc3339(i.expires_at),
                })
                .collect(),
        })
        .collect();
    Ok(Json(Circles { circles }))
}

/// Closes a circle the account owns, for everyone in it.
pub(crate) async fn close_circle(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(circle_id): ValidPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .family
        .close_circle(session.account_id, circle_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
pub(crate) struct Invited {
    invite_id: Uuid,
    code: String,
    expires_at: String,
}

/// The owner asks someone in.
pub(crate) async fn invite(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(circle_id): ValidPath<Uuid>,
) -> Result<(StatusCode, Json<Invited>), ApiError> {
    let new = state.family.invite(session.account_id, circle_id).await?;
    Ok((
        StatusCode::CREATED,
        Json(Invited {
            invite_id: new.invite_id,
            code: new.code,
            expires_at: rfc3339(new.expires_at),
        }),
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LookIn {
    code: String,
}

#[derive(Serialize)]
pub(crate) struct Look {
    from: String,
    expires_at: String,
}

/// Whose circle a code is for. Answers nothing.
pub(crate) async fn look(
    State(state): State<AppState>,
    Authed(_): Authed,
    ValidJson(req): ValidJson<LookIn>,
) -> Result<Json<Look>, ApiError> {
    let look = state.family.look_at_invite(&req.code).await?;
    Ok(Json(Look {
        from: look.from,
        expires_at: rfc3339(look.expires_at),
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AcceptIn {
    code: String,
    display_name: String,
}

#[derive(Serialize)]
pub(crate) struct Accepted {
    invite_id: Uuid,
}

/// The invited person's yes. 202: the owner's yes is still to come.
pub(crate) async fn accept(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidJson(req): ValidJson<AcceptIn>,
) -> Result<(StatusCode, Json<Accepted>), ApiError> {
    let invite_id = state
        .family
        .accept_invite(session.account_id, &req.code, &req.display_name)
        .await?;
    Ok((StatusCode::ACCEPTED, Json(Accepted { invite_id })))
}

#[derive(Serialize)]
pub(crate) struct Joined {
    member_id: Uuid,
}

/// The owner's yes to who answered.
pub(crate) async fn approve(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(invite_id): ValidPath<Uuid>,
) -> Result<(StatusCode, Json<Joined>), ApiError> {
    let member_id = state
        .family
        .approve_invite(session.account_id, invite_id)
        .await?;
    Ok((StatusCode::CREATED, Json(Joined { member_id })))
}

/// Either side calls an invite off.
pub(crate) async fn cancel_invite(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(invite_id): ValidPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .family
        .cancel_invite(session.account_id, invite_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Leaves a circle, or removes someone from a circle the account owns.
pub(crate) async fn remove_member(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(member_id): ValidPath<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .family
        .remove_member(session.account_id, member_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CareIn {
    id: Uuid,
    kind: String,
}

/// Records care the account just gave. The same id twice is one act of care.
pub(crate) async fn give_care(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(circle_id): ValidPath<Uuid>,
    ValidJson(req): ValidJson<CareIn>,
) -> Result<StatusCode, ApiError> {
    let kind = CareKind::from_code(&req.kind).ok_or(FamilyError::Invalid("kind"))?;
    state
        .family
        .give_care(session.account_id, circle_id, req.id, kind)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize)]
struct LineOut {
    text: String,
    at: String,
}

#[derive(Serialize)]
pub(crate) struct FeedOut {
    lines: Vec<LineOut>,
}

/// Care that happened, newest first (rule 16). Each line is a fixed template from `docs/copy/`
/// with the person's checked name; the device fills in `{pet_name}`. An empty feed is an empty
/// list and says nothing about why.
pub(crate) async fn feed(
    State(state): State<AppState>,
    Authed(session): Authed,
    ValidPath(circle_id): ValidPath<Uuid>,
) -> Result<Json<FeedOut>, ApiError> {
    let feed = state.family.feed(session.account_id, circle_id).await?;
    let lines = feed
        .lines
        .into_iter()
        .map(|l| {
            let key = format!("family.care.{}.{}", l.kind.as_str(), feed.mode);
            LineOut {
                text: copy::text(&key).replace("{member}", &l.display_name),
                at: rfc3339(l.at),
            }
        })
        .collect();
    Ok(Json(FeedOut { lines }))
}
