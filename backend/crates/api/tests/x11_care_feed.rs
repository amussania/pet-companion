//! X-11 and rule 16: the family feed shows care that happened and has no way to say anything
//! else. Also F-24's "everyone can feed and pet it", the rolling 7 days, and rule 10 for two
//! people who share a circle.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
#[path = "common/log_capture.rs"]
mod log_capture;

use axum::http::{Method, StatusCode};
use common::*;
use log_capture::LogCapture;
use pet_family::{CareKind, FEED_WINDOW, name::speaks_of_absence};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::Duration;
use uuid::Uuid;

struct Home {
    mum_id: String,
    mum: String,
    didi_id: String,
    didi: String,
    circle: String,
}

/// Mum's circle with Didi in it.
async fn home(app: &TestApp, mode: &str) -> Home {
    let (mum_id, mum) = app.sign_up_adult("mum@example.com").await;
    let (didi_id, didi) = app.sign_up_adult("didi@example.com").await;
    app.plans.set(Some("family"));
    let r = app
        .call(
            Method::POST,
            "/v1/family/circles",
            Some(&mum),
            Some(json!({"pet_id": Uuid::new_v4(), "mode": mode, "display_name": "Mum"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let circle = r.body["circle_id"].as_str().expect("id").to_owned();
    app.join(&mum, &circle, &didi, "Didi").await;
    Home {
        mum_id,
        mum,
        didi_id,
        didi,
        circle,
    }
}

async fn care(app: &TestApp, token: &str, circle: &str, id: Uuid, kind: &str) -> Reply {
    let uri = format!("/v1/family/circles/{circle}/care");
    app.call(
        Method::POST,
        &uri,
        Some(token),
        Some(json!({"id": id, "kind": kind})),
    )
    .await
}

async fn feed(app: &TestApp, token: &str, circle: &str) -> Reply {
    let uri = format!("/v1/family/circles/{circle}/feed");
    app.call(Method::GET, &uri, Some(token), None).await
}

fn texts(feed: &Reply) -> Vec<&str> {
    assert_eq!(feed.status, StatusCode::OK, "{}", feed.body);
    let lines = feed.body["lines"].as_array().expect("lines");
    lines
        .iter()
        .map(|l| l["text"].as_str().expect("text"))
        .collect()
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn everyone_in_the_circle_can_care_and_everyone_sees_it(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "home").await;
    // Before any care the feed is empty, and says nothing about that.
    let empty = feed(&app, &h.mum, &h.circle).await;
    assert_eq!(empty.body, json!({"lines": []}));

    for (who, kind) in [(&h.didi, "biscuit"), (&h.mum, "petting")] {
        let r = care(&app, who, &h.circle, Uuid::new_v4(), kind).await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
        app.clock.advance(Duration::minutes(1));
    }
    let hers = feed(&app, &h.didi, &h.circle).await;
    assert_eq!(
        texts(&hers),
        [
            "Mum gave {pet_name} a good cuddle.",
            "Didi gave {pet_name} a biscuit.",
        ],
        "newest first"
    );
    assert_eq!(hers.body, feed(&app, &h.mum, &h.circle).await.body);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_forever_pet_has_the_gentler_lines(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "forever").await;
    care(&app, &h.didi, &h.circle, Uuid::new_v4(), "biscuit").await;
    let f = feed(&app, &h.mum, &h.circle).await;
    assert_eq!(texts(&f), ["Didi shared a biscuit with {pet_name}."]);
}

#[test]
fn every_care_line_is_a_plain_past_event_in_both_modes() {
    let raw = include_str!("../../../../docs/copy/strings.en.json");
    let all: serde_json::Map<String, Value> = serde_json::from_str(raw).expect("json");
    let lines: Vec<(&String, &str)> = all
        .iter()
        .filter(|(k, _)| k.starts_with("family.care."))
        .map(|(k, v)| (k, v.as_str().expect("text")))
        .collect();
    assert_eq!(
        lines.len(),
        CareKind::ALL.len() * 2,
        "one line per kind and mode"
    );
    for kind in CareKind::ALL {
        for mode in ["home", "forever"] {
            let key = format!("family.care.{}.{mode}", kind.as_str());
            let text = all.get(&key).and_then(Value::as_str).expect(&key);
            let verb = text.strip_prefix("{member} ").expect(&key);
            // A new verb is added here on purpose, by someone who has read rule 16.
            assert!(
                ["gave ", "shared "].iter().any(|v| verb.starts_with(v)),
                "{key}: starts with who, then what they did, in the past"
            );
            assert_eq!(text.matches("{pet_name}").count(), 1, "{key}");
            assert!(!speaks_of_absence(text), "{key}: rule 16");
            assert!(!text.contains(['?', '!']), "{key}: states, never asks");
            for guard in ["widget.x", "notification.x", "pet.x"] {
                let found = rules::copy_guard::scan_string("", guard, text);
                assert!(found.is_empty(), "{key}: {found:?}");
            }
        }
    }
    for absent in [
        "Nobody gave Bruno a biscuit.",
        "No one has fed Bruno today.",
        "Didi hasn't fed Bruno.",
        "Didi didn\u{2019}t feed Bruno.",
        "Bruno is still waiting.",
    ] {
        assert!(speaks_of_absence(absent), "{absent}");
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn only_a_member_and_only_a_known_kind_of_care_with_no_words_of_their_own(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "home").await;
    let (_, stranger) = app.sign_up_adult("stranger@example.com").await;
    let r = care(&app, &stranger, &h.circle, Uuid::new_v4(), "biscuit").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(
        feed(&app, &stranger, &h.circle).await.status,
        StatusCode::NOT_FOUND
    );
    let r = care(&app, &h.didi, &h.circle, Uuid::new_v4(), "not_fed").await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    let uri = format!("/v1/family/circles/{}/care", h.circle);
    for extra in [
        json!({"id": Uuid::new_v4(), "kind": "biscuit", "text": "at last"}),
        json!({"id": Uuid::new_v4(), "kind": "biscuit", "display_name": "Nobody"}),
        json!({"id": Uuid::new_v4(), "kind": "biscuit", "at": "2020-01-01T00:00:00Z"}),
    ] {
        let r = app
            .call(Method::POST, &uri, Some(&h.didi), Some(extra))
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
    }
    assert_eq!(app.count("care_events").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_repeat_adds_one_line_and_one_person_cannot_flood_the_feed(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "home").await;
    let id = Uuid::new_v4();
    for _ in 0..3 {
        let r = care(&app, &h.didi, &h.circle, id, "biscuit").await;
        assert_eq!(r.status, StatusCode::NO_CONTENT);
    }
    assert_eq!(texts(&feed(&app, &h.mum, &h.circle).await).len(), 1);
    // Past the daily count the care is still welcome, it just adds no more lines.
    for _ in 0..CARE_LINES_PER_DAY + 2 {
        let r = care(&app, &h.didi, &h.circle, Uuid::new_v4(), "petting").await;
        assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    }
    assert_eq!(app.count("care_events").await, CARE_LINES_PER_DAY);
    app.clock.advance(Duration::seconds(1));
    let r = care(&app, &h.mum, &h.circle, Uuid::new_v4(), "biscuit").await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let f = feed(&app, &h.mum, &h.circle).await;
    let shown = texts(&f);
    assert_eq!(shown.len(), usize::try_from(FEED_LINES).expect("small"));
    assert!(shown.iter().any(|t| t.starts_with("Mum ")));
    app.clock.advance(Duration::hours(24));
    app.family
        .give_care(
            h.didi_id.parse().expect("id"),
            h.circle.parse().expect("id"),
            Uuid::new_v4(),
            CareKind::Biscuit,
        )
        .await
        .expect("a new day");
    assert_eq!(app.count("care_events").await, CARE_LINES_PER_DAY + 2);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_feed_rolls_over_seven_days_and_then_the_care_is_deleted(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "home").await;
    let (mum, circle) = (h.mum_id.parse().expect("id"), h.circle.parse().expect("id"));
    assert_eq!(FEED_WINDOW, Duration::days(7));
    care(&app, &h.didi, &h.circle, Uuid::new_v4(), "biscuit").await;
    // Sessions last a day here, so the later looks ask the service itself.
    app.clock.advance(FEED_WINDOW - Duration::seconds(1));
    let lines = app.family.feed(mum, circle).await.expect("feed").lines;
    assert_eq!(lines.len(), 1);
    assert_eq!(app.family.purge_old_care().await.expect("purge"), 0);
    app.clock.advance(Duration::seconds(1));
    let lines = app.family.feed(mum, circle).await.expect("feed").lines;
    assert!(lines.is_empty(), "gone from the feed even before the purge");
    assert_eq!(app.family.purge_old_care().await.expect("purge"), 1);
    assert_eq!(app.count("care_events").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn what_anyone_did_never_reaches_the_log(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "home").await;
    let log = LogCapture::start(tracing::Level::TRACE);
    care(&app, &h.didi, &h.circle, Uuid::new_v4(), "curd_rice").await;
    assert_eq!(texts(&feed(&app, &h.mum, &h.circle).await).len(), 1);
    let text = log.text();
    assert!(text.contains("/feed"), "the log works");
    for private in ["curd", "Didi", "gave"] {
        assert!(!text.contains(private), "{private} is in the log");
    }
}

/// Everything the export holds about the family, as text.
async fn exported(app: &TestApp, token: &str) -> Value {
    let r = app
        .call(Method::GET, "/v1/account/export", Some(token), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.body["data"]["family"].clone()
}

async fn delete_account(app: &TestApp, token: &str) {
    let r = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn export_holds_your_own_share_of_the_circle_and_nobody_elses(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "home").await;
    care(&app, &h.didi, &h.circle, Uuid::new_v4(), "biscuit").await;
    care(&app, &h.mum, &h.circle, Uuid::new_v4(), "petting").await;
    let (_, nani) = app.sign_up_adult("nani@example.com").await;
    let invite = app.invite(&h.mum, &h.circle).await;
    let code = invite.body["code"].as_str().expect("code");
    app.accept(&nani, code, "Nani").await;

    let didi = exported(&app, &h.didi).await;
    assert_eq!(didi["circles_you_own"], json!([]));
    assert_eq!(didi["your_memberships"][0]["display_name"], "Didi");
    assert_eq!(didi["care_you_gave"].as_array().expect("care").len(), 1);
    assert_eq!(didi["care_you_gave"][0]["kind"], "biscuit");
    let mum = exported(&app, &h.mum).await;
    assert_eq!(mum["circles_you_own"].as_array().expect("own").len(), 1);
    assert_eq!(mum["care_you_gave"][0]["kind"], "petting");
    assert_eq!(mum["invites"][0]["sent_by_you"], true);
    let hers = exported(&app, &nani).await;
    assert_eq!(hers["invites"][0]["display_name"], "Nani");
    for (section, others) in [
        (&didi, ["Mum", "Nani", "petting"]),
        (&mum, ["Didi", "Nani", "biscuit"]),
        (&hers, ["Mum", "Didi", "biscuit"]),
    ] {
        for other in others {
            assert!(!section.to_string().contains(other), "{other}: {section}");
        }
        assert!(!section.to_string().contains("code"), "{section}");
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_member_who_deletes_their_account_takes_their_care_and_leaves_the_circle(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "home").await;
    care(&app, &h.didi, &h.circle, Uuid::new_v4(), "biscuit").await;
    care(&app, &h.mum, &h.circle, Uuid::new_v4(), "petting").await;
    // Didi has also said yes to somebody else's circle and is waiting there.
    let (_, nani) = app.sign_up_adult("nani@example.com").await;
    let r = app
        .open_circle(&nani, &Uuid::new_v4().to_string(), "Nani")
        .await;
    let circle = r.body["circle_id"].as_str().expect("id").to_owned();
    let invite = app.invite(&nani, &circle).await;
    let code = invite.body["code"].as_str().expect("code");
    assert_eq!(
        app.accept(&h.didi, code, "Didi").await.status,
        StatusCode::ACCEPTED
    );

    delete_account(&app, &h.didi).await;
    assert_eq!(app.count("family_invites").await, 0);
    assert_eq!(app.count("family_circles").await, 2);
    let f = feed(&app, &h.mum, &h.circle).await;
    assert_eq!(texts(&f), ["Mum gave {pet_name} a good cuddle."]);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn an_owner_who_deletes_their_account_closes_the_circle_and_nothing_else(pool: PgPool) {
    let app = app(pool).await;
    let h = home(&app, "home").await;
    care(&app, &h.didi, &h.circle, Uuid::new_v4(), "biscuit").await;
    app.invite(&h.mum, &h.circle).await;
    delete_account(&app, &h.mum).await;
    for table in [
        "family_circles",
        "family_members",
        "family_invites",
        "care_events",
    ] {
        assert_eq!(app.count(table).await, 0, "{table}");
    }
    let r = app
        .call(Method::GET, "/v1/family/circles", Some(&h.didi), None)
        .await;
    assert_eq!(r.body, json!({"circles": []}), "Didi's account still works");
}
