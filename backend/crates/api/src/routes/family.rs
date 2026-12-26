//! Family routes (F-24). All need a signed-in account, and only ever show circles that account is
//! in (anything else is "not found").
//!
//! - `POST /v1/family/circles`: open a circle for your pet.
//! - `GET /v1/family/circles`: the circles you are in and the names of the people in them.
//! - `DELETE /v1/family/circles/{circle_id}`: close a circle you own, for everyone.

use crate::auth::Authed;
use crate::error::ApiError;
use crate::extract::{ValidJson, ValidPath};
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use pet_family::PetMode;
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
struct CircleOut {
    circle_id: Uuid,
    pet_id: Uuid,
    mode: String,
    you_own_it: bool,
    members: Vec<MemberOut>,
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
