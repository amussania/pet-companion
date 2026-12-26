//! F-24, rule 10: nobody is in a circle until both sides have said yes, either can call it off or
//! leave at any time, and the circle never holds more people than config allows.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
#[path = "common/log_capture.rs"]
mod log_capture;

use axum::http::{Method, StatusCode};
use common::*;
use log_capture::LogCapture;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

/// Mum's circle on a Family plan: (Mum's token, circle id).
async fn mums_circle(app: &TestApp) -> (String, String) {
    let (_, mum) = app.sign_up_adult("mum@example.com").await;
    app.plans.set(Some("family"));
    let r = app
        .open_circle(&mum, &Uuid::new_v4().to_string(), "Mum")
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    (mum, id(&r.body, "circle_id"))
}

fn id(body: &Value, key: &str) -> String {
    body[key].as_str().expect(key).to_owned()
}

async fn circles(app: &TestApp, token: &str) -> Vec<Value> {
    let r = app
        .call(Method::GET, "/v1/family/circles", Some(token), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.body["circles"].as_array().expect("circles").clone()
}

fn names(circle: &Value) -> Vec<&str> {
    let members = circle["members"].as_array().expect("members");
    members
        .iter()
        .map(|m| m["display_name"].as_str().expect("name"))
        .collect()
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_person_is_in_only_after_both_sides_say_yes(pool: PgPool) {
    let app = app(pool).await;
    let (mum, circle) = mums_circle(&app).await;
    let (_, didi) = app.sign_up_adult("didi@example.com").await;

    let invite = app.invite(&mum, &circle).await;
    assert_eq!(invite.status, StatusCode::CREATED, "{}", invite.body);
    let code = id(&invite.body, "code");

    // Didi sees whose circle it is before answering, and looking is not answering.
    let look = app
        .call(
            Method::POST,
            "/v1/family/invites/look",
            Some(&didi),
            Some(json!({"code": code})),
        )
        .await;
    assert_eq!(look.status, StatusCode::OK, "{}", look.body);
    assert_eq!(look.body["from"], "Mum");
    assert_eq!(
        circles(&app, &mum).await[0]["invites"][0]["answered_by"],
        Value::Null
    );

    // Didi's yes alone is not enough.
    let yes = app.accept(&didi, &code, "Didi").await;
    assert_eq!(yes.status, StatusCode::ACCEPTED, "{}", yes.body);
    assert!(circles(&app, &didi).await.is_empty());
    let seen = circles(&app, &mum).await;
    assert_eq!(names(&seen[0]), ["Mum"]);
    assert_eq!(seen[0]["invites"][0]["answered_by"], "Didi");

    // Nor can Didi, or a stranger, give Mum's yes for her.
    let invite_id = id(&yes.body, "invite_id");
    let (_, stranger) = app.sign_up_adult("stranger@example.com").await;
    for who in [&didi, &stranger] {
        let r = app.approve(who, &invite_id).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    }
    assert_eq!(app.count("family_members").await, 1);

    let done = app.approve(&mum, &invite_id).await;
    assert_eq!(done.status, StatusCode::CREATED, "{}", done.body);
    let hers = circles(&app, &didi).await;
    assert_eq!(names(&hers[0]), ["Mum", "Didi"]);
    assert_eq!(hers[0]["you_own_it"], false);
    assert_eq!(hers[0]["invites"], json!([]));
    // What Didi sees of Mum is a name: no account id, no email.
    assert!(!json!(hers).to_string().contains("example.com"));
    assert_eq!(app.count("family_invites").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_owner_cannot_add_someone_who_has_not_answered(pool: PgPool) {
    let app = app(pool).await;
    let (mum, circle) = mums_circle(&app).await;
    let invite = app.invite(&mum, &circle).await;
    let r = app.approve(&mum, &id(&invite.body, "invite_id")).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "family_invite_invalid");
    assert_eq!(app.count("family_members").await, 1);
    // And only the owner can ask anyone in.
    let (_, stranger) = app.sign_up_adult("stranger@example.com").await;
    let r = app.invite(&stranger, &circle).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_code_works_once_and_not_after_it_expires(pool: PgPool) {
    let app = app(pool).await;
    let (mum, circle) = mums_circle(&app).await;
    let (_, didi) = app.sign_up_adult("didi@example.com").await;
    let (_, nani) = app.sign_up_adult("nani@example.com").await;

    let used = id(&app.invite(&mum, &circle).await.body, "code");
    let yes = app.accept(&didi, &used, "Didi").await;
    assert_eq!(yes.status, StatusCode::ACCEPTED);
    let late = id(&app.invite(&mum, &circle).await.body, "code");
    app.clock.advance(INVITE_TTL);
    for code in [used.as_str(), late.as_str(), "", "made-up"] {
        let r = app.accept(&nani, code, "Nani").await;
        assert_eq!(r.status, StatusCode::NOT_FOUND, "{}", r.body);
        assert_eq!(r.body["error"]["code"], "family_invite_invalid");
    }
    // Didi's answer has run out too: an old yes is not a yes for ever.
    let r = app.approve(&mum, &id(&yes.body, "invite_id")).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // Expired invites are cleared away, with the name in them.
    assert_eq!(app.family.purge_expired_invites().await.expect("purge"), 2);
    assert_eq!(app.count("family_invites").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn either_side_can_call_an_invite_off(pool: PgPool) {
    let app = app(pool).await;
    let (mum, circle) = mums_circle(&app).await;
    let (_, didi) = app.sign_up_adult("didi@example.com").await;
    let (_, stranger) = app.sign_up_adult("stranger@example.com").await;
    for who in [&mum, &didi] {
        let code = id(&app.invite(&mum, &circle).await.body, "code");
        let invite_id = id(&app.accept(&didi, &code, "Didi").await.body, "invite_id");
        let uri = format!("/v1/family/invites/{invite_id}");
        let r = app.call(Method::DELETE, &uri, Some(&stranger), None).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND);
        let r = app.call(Method::DELETE, &uri, Some(who), None).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
        let r = app.approve(&mum, &invite_id).await;
        assert_eq!(r.status, StatusCode::NOT_FOUND);
    }
    assert_eq!(app.count("family_members").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn anyone_can_leave_and_the_owner_can_remove_but_members_cannot_remove_each_other(
    pool: PgPool,
) {
    let app = app(pool).await;
    let (mum, circle) = mums_circle(&app).await;
    let (_, didi) = app.sign_up_adult("didi@example.com").await;
    let (_, nani) = app.sign_up_adult("nani@example.com").await;
    let didi_id = app.join(&mum, &circle, &didi, "Didi").await;
    let nani_id = app.join(&mum, &circle, &nani, "Nani").await;
    let uri = |m: &str| format!("/v1/family/members/{m}");

    let r = app
        .call(Method::DELETE, &uri(&didi_id), Some(&nani), None)
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // Leaving needs no one's permission and no paid plan.
    app.plans.set(None);
    let r = app
        .call(Method::DELETE, &uri(&didi_id), Some(&didi), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    assert!(circles(&app, &didi).await.is_empty());
    let r = app
        .call(Method::DELETE, &uri(&nani_id), Some(&mum), None)
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    // The owner leaves by closing the circle, so a circle never stands without its owner.
    let seen = circles(&app, &mum).await;
    assert_eq!(names(&seen[0]), ["Mum"]);
    let own = id(&seen[0]["members"][0], "member_id");
    let r = app.call(Method::DELETE, &uri(&own), Some(&mum), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_circle_never_holds_more_people_than_config_allows(pool: PgPool) {
    let app = app(pool).await;
    let (mum, circle) = mums_circle(&app).await;
    // The tests' config allows 3, Mum included, so two invites, however many arrive at once.
    let (a, b, c, d) = tokio::join!(
        app.invite(&mum, &circle),
        app.invite(&mum, &circle),
        app.invite(&mum, &circle),
        app.invite(&mum, &circle),
    );
    let all = [a, b, c, d];
    let made: Vec<_> = all
        .iter()
        .filter(|r| r.status == StatusCode::CREATED)
        .collect();
    assert_eq!(made.len(), 2);
    for r in all.iter().filter(|r| r.status != StatusCode::CREATED) {
        assert_eq!(r.status, StatusCode::CONFLICT);
        assert_eq!(r.body["error"]["code"], "family_circle_full");
    }
    // An expired invite gives its place back.
    app.clock.advance(INVITE_TTL);
    let (_, didi) = app.sign_up_adult("didi@example.com").await;
    app.join(&mum, &circle, &didi, "Didi").await;

    // The plan lapses between the invite and the owner's yes: no one is added, no one is removed.
    let (_, nani) = app.sign_up_adult("nani@example.com").await;
    let code = id(&app.invite(&mum, &circle).await.body, "code");
    let waiting = id(&app.accept(&nani, &code, "Nani").await.body, "invite_id");
    app.plans.set(None);
    for r in [
        app.approve(&mum, &waiting).await,
        app.invite(&mum, &circle).await,
    ] {
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
        assert_eq!(r.body["error"]["code"], "family_not_in_plan");
    }
    assert_eq!(names(&circles(&app, &didi).await[0]), ["Mum", "Didi"]);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn no_two_people_share_a_name_and_no_one_joins_twice(pool: PgPool) {
    let app = app(pool).await;
    let (mum, circle) = mums_circle(&app).await;
    let (_, didi) = app.sign_up_adult("didi@example.com").await;
    let (_, nani) = app.sign_up_adult("nani@example.com").await;
    let first = id(&app.invite(&mum, &circle).await.body, "code");
    let second = id(&app.invite(&mum, &circle).await.body, "code");

    let r = app.accept(&mum, &first, "Someone Else").await;
    assert_eq!(r.body["error"]["code"], "family_already_member");
    let r = app.accept(&didi, &first, "mum").await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["error"]["code"], "family_name_taken");
    let r = app.accept(&didi, &first, "Nobody").await;
    assert_eq!(r.body["error"]["field"], "display_name");

    let r = app.accept(&didi, &first, "Didi").await;
    assert_eq!(
        r.status,
        StatusCode::ACCEPTED,
        "a refusal leaves the code usable"
    );
    let r = app.accept(&didi, &second, "Didi Two").await;
    assert_eq!(r.body["error"]["code"], "family_already_member");
    // A name someone is waiting with is taken as well.
    let r = app.accept(&nani, &second, "DIDI").await;
    assert_eq!(r.body["error"]["code"], "family_name_taken");
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn codes_and_names_never_reach_the_log_and_the_code_is_never_stored(pool: PgPool) {
    let app = app(pool).await;
    let log = LogCapture::start(tracing::Level::TRACE);
    let (mum, circle) = mums_circle(&app).await;
    let (_, didi) = app.sign_up_adult("didi@example.com").await;
    let code = id(&app.invite(&mum, &circle).await.body, "code");
    app.accept(&didi, &code, "Didi Zubeida").await;
    app.accept(&didi, "wrong-code-zubeida", "Didi Zubeida")
        .await;
    let text = log.text();
    assert!(text.contains("/v1/family/invites/accept"), "the log works");
    for secret in [code.as_str(), "Zubeida", "zubeida"] {
        assert!(!text.contains(secret), "{secret} is in the log");
    }
    let stored: String =
        sqlx::query_scalar("SELECT string_agg(i::text, ' ') FROM family_invites i")
            .fetch_one(&app.pool)
            .await
            .expect("rows");
    assert!(!stored.contains(&code));
}
