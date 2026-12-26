//! F-24, the family circle: who may open one, how many people fit (from config, never code), the
//! names people go by, and closing it. Joining and leaving are in `f24_two_way_consent.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_owner_opens_a_circle_and_is_its_first_member(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("mum@example.com").await;
    app.plans.set(Some("family"));
    let pet = Uuid::new_v4().to_string();
    let r = app.open_circle(&token, &pet, "Mum").await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);

    let list = app
        .call(Method::GET, "/v1/family/circles", Some(&token), None)
        .await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    let circle = &list.body["circles"][0];
    assert_eq!(circle["circle_id"], r.body["circle_id"]);
    assert_eq!(circle["pet_id"], pet);
    assert_eq!(circle["mode"], "home");
    assert_eq!(circle["you_own_it"], true);
    let members = circle["members"].as_array().expect("members");
    assert_eq!(members.len(), 1);
    assert_eq!(members[0]["display_name"], "Mum");
    assert_eq!(members[0]["is_you"], true);
    assert_eq!(members[0]["owns_it"], true);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn without_a_plan_that_config_gives_a_circle_nothing_opens(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("mum@example.com").await;
    // No billing yet, a plan config leaves out, and a plan nobody has heard of.
    for plan in [None, Some("companion"), Some("gold")] {
        app.plans.set(plan);
        let r = app
            .open_circle(&token, &Uuid::new_v4().to_string(), "Mum")
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{plan:?} {}", r.body);
        assert_eq!(r.body["error"]["code"], "family_not_in_plan");
    }
    assert_eq!(app.count("family_circles").await, 0);
    assert_eq!(app.count("family_members").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn one_pet_has_one_circle(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("mum@example.com").await;
    app.plans.set(Some("family"));
    let pet = Uuid::new_v4().to_string();
    assert_eq!(
        app.open_circle(&token, &pet, "Mum").await.status,
        StatusCode::CREATED
    );
    let again = app.open_circle(&token, &pet, "Mum").await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.body["error"]["code"], "family_circle_exists");
    assert_eq!(app.count("family_members").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_name_that_would_turn_a_care_line_into_blame_is_refused(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("mum@example.com").await;
    app.plans.set(Some("family"));
    let too_long = "a".repeat(25);
    for bad in [
        "",
        "   ",
        too_long.as_str(),
        // Rule 16: "Nobody gave Bruno a biscuit".
        "Nobody",
        "NO ONE",
        "no-one",
        "Noone",
        "Didi never",
        "Didi didn't",
        "Didi didn\u{2019}t",
        "Didi finally",
        // "Only Didi gave Bruno a biscuit" points at everybody else.
        "Only Didi",
        "Just Didi",
        "Even Didi",
        "Didi alone",
        "At last Didi",
        "Sirf Didi",
        "सिर्फ़ दीदी",
        "केवल दीदी",
        "नहीं",
        // Rule 3 words, and text that is not a name.
        "Hungry",
        "Lonely Didi",
        "{pet_name}",
        "<b>Didi</b>",
        "Di\ndi",
        "Di\u{202e}di",
        "Di\u{200b}di",
        "12",
    ] {
        let r = app
            .open_circle(&token, &Uuid::new_v4().to_string(), bad)
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{bad:?} {}", r.body);
        assert_eq!(r.body["error"]["field"], "display_name");
    }
    assert_eq!(app.count("family_circles").await, 0);

    for (typed, kept) in [
        ("Didi", "Didi"),
        ("  Nani   ji ", "Nani ji"),
        ("दीदी", "दीदी"),
        ("कृष्णा", "कृष्णा"),
        ("Mary-Ann O'Neil", "Mary-Ann O'Neil"),
        ("Didi 2", "Didi 2"),
    ] {
        let r = app
            .open_circle(&token, &Uuid::new_v4().to_string(), typed)
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{typed:?} {}", r.body);
        let stored: i64 =
            sqlx::query_scalar("SELECT count(*) FROM family_members WHERE display_name = $1")
                .bind(kept)
                .fetch_one(&app.pool)
                .await
                .expect("count");
        assert_eq!(stored, 1, "{typed:?} is kept as {kept:?}");
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn only_the_owner_closes_a_circle_and_a_lapsed_plan_never_does(pool: PgPool) {
    let app = app(pool).await;
    let (_, mum) = app.sign_up_adult("mum@example.com").await;
    let (_, stranger) = app.sign_up_adult("stranger@example.com").await;
    app.plans.set(Some("family"));
    let r = app
        .open_circle(&mum, &Uuid::new_v4().to_string(), "Mum")
        .await;
    let uri = format!(
        "/v1/family/circles/{}",
        r.body["circle_id"].as_str().expect("id")
    );

    // Rule 9: the plan lapses and the circle is still there.
    app.plans.set(None);
    let list = app
        .call(Method::GET, "/v1/family/circles", Some(&mum), None)
        .await;
    assert_eq!(list.body["circles"].as_array().expect("list").len(), 1);

    let other = app.call(Method::DELETE, &uri, Some(&stranger), None).await;
    assert_eq!(other.status, StatusCode::NOT_FOUND);
    let none = app
        .call(Method::GET, "/v1/family/circles", Some(&stranger), None)
        .await;
    assert_eq!(none.body, json!({"circles": []}));
    assert_eq!(
        app.call(Method::DELETE, &uri, None, None).await.status,
        StatusCode::UNAUTHORIZED
    );

    let closed = app.call(Method::DELETE, &uri, Some(&mum), None).await;
    assert_eq!(closed.status, StatusCode::NO_CONTENT);
    assert_eq!(app.count("family_circles").await, 0);
    assert_eq!(app.count("family_members").await, 0);
}
