//! F-04: the artist likeness check. Opt-in and unlocked (paid in M8, or granted) jobs enter the
//! queue once; the internal review routes need a session and the artist role; artists claim the
//! oldest entry, see only the job they claimed, and every view and change is audited. Payment is
//! M8: the unlock is a fake here and fails closed in production.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use pet_studio::StudioError;
use pet_studio::ports::Unlock;
use pet_studio::testing::{MemoryMedia, png_bytes};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::BTreeSet;
use time::Duration;
use uuid::Uuid;

async fn opt_in(app: &TestApp, token: &str, job: &str) -> (StatusCode, Value) {
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{job}/likeness-check"),
            Some(token),
            None,
        )
        .await;
    (r.status, r.body)
}

/// An owner with a finished painting in the queue: (owner token, job id).
async fn queued_job(app: &TestApp, email: &str, mode: &str) -> (String, String) {
    let (_, token) = app.sign_up_adult(email).await;
    let (_, _, job) = app.painted(&token, mode).await;
    app.likeness.set(Some(Unlock::Grant));
    let (status, body) = opt_in(app, &token, &job).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    (token, job)
}

/// A signed-in account holding the artist role: (account id, token).
async fn artist(app: &TestApp, email: &str) -> (String, String) {
    let (id, token) = app.sign_up_adult(email).await;
    app.make_artist(&id).await;
    (id, token)
}

async fn log_lines(app: &TestApp) -> Vec<(Uuid, Option<Uuid>, String)> {
    sqlx::query_as(
        "SELECT artist_account_id, job_id, action FROM artist_review_log ORDER BY at, action",
    )
    .fetch_all(&app.pool)
    .await
    .expect("log")
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn only_an_unlocked_finished_painting_enters_the_queue_and_only_once(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = app.upload_photo(&token, &pet, 1).await;
    let job = app.start_painting(&token, &pet, &photo, "forever").await;

    let (status, body) = opt_in(&app, &token, &job).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("painting_not_ready"))
    );
    app.run_jobs().await;

    // Not paid for or granted: refused, nothing queued.
    let (status, body) = opt_in(&app, &token, &job).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::FORBIDDEN, Some("likeness_not_unlocked"))
    );
    assert_eq!(app.count("artist_queue").await, 0);

    app.likeness.set(Some(Unlock::Grant));
    let (status, body) = opt_in(&app, &token, &job).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["status"], "waiting");
    let who = body["who_sees"].as_str().expect("who sees");
    assert!(
        who.contains("artists") && who.contains("nothing else"),
        "{who}"
    );
    assert!(who.contains("care"), "Forever wording: {who}");
    let calls = app.likeness.calls();

    let (status, body) = opt_in(&app, &token, &job).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("likeness_already_requested"))
    );
    assert_eq!(
        app.likeness.calls(),
        calls,
        "a repeat never asks billing again"
    );
    assert_eq!(app.count("artist_queue").await, 1);

    let view = app
        .call(
            Method::GET,
            &format!("/v1/studio/jobs/{job}"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(view.body["likeness"]["status"], "waiting");
    assert!(view.body["likeness"]["fixed_art_url"].is_null());

    // Someone else cannot put this painting in the queue.
    let (_, other) = app.sign_up_adult("other@example.com").await;
    let (status, _) = opt_in(&app, &other, &job).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn in_production_no_likeness_check_is_unlocked_before_billing(pool: PgPool) {
    let app = app(pool.clone()).await;
    let (account, token) = app.sign_up_adult("owner@example.com").await;
    let (_, _, job) = app.painted(&token, "home").await;
    let studio = pet_studio::Studio::new(
        pool,
        studio_config(),
        app.clock.clone(),
        pet_studio::StudioPorts {
            media: app.objects.clone(),
            queue: app.queue.clone(),
            generator: app.generator.clone(),
            likeness: std::sync::Arc::new(pet_studio::ports::NoLikenessPaymentsYet),
            plans: std::sync::Arc::new(pet_studio::ports::NoBillingYet),
        },
    );
    let err = studio
        .request_likeness_check(account.parse().expect("uuid"), job.parse().expect("uuid"))
        .await
        .expect_err("fails closed");
    assert!(
        matches!(err, StudioError::Unavailable("likeness unlock")),
        "{err:?}"
    );
    assert_eq!(app.count("artist_queue").await, 0);
}

fn internal_routes(job: &str) -> Vec<(Method, String)> {
    vec![
        (Method::GET, "/internal/studio/queue".into()),
        (Method::POST, "/internal/studio/queue/claim".into()),
        (Method::GET, format!("/internal/studio/jobs/{job}")),
        (Method::POST, format!("/internal/studio/jobs/{job}/release")),
        (Method::POST, format!("/internal/studio/jobs/{job}/return")),
    ]
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_review_routes_refuse_anyone_without_a_session_or_the_artist_role(pool: PgPool) {
    let app = app(pool).await;
    let (owner, job) = queued_job(&app, "owner@example.com", "home").await;
    let (_, stranger) = app.sign_up_adult("stranger@example.com").await;

    for (method, uri) in internal_routes(&job) {
        let r = app.call(method.clone(), &uri, None, None).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        for token in [&stranger, &owner] {
            let r = app.call(method.clone(), &uri, Some(token), None).await;
            assert_eq!(
                r.status,
                StatusCode::FORBIDDEN,
                "{method} {uri}: {}",
                r.body
            );
            assert_eq!(r.body["error"]["code"], "forbidden");
        }
    }
    let fix = format!("/internal/studio/jobs/{job}/fix");
    let r = app
        .upload(Method::PUT, &fix, None, "image/png", png_bytes(1))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = app
        .upload(
            Method::PUT,
            &fix,
            Some(&stranger),
            "image/png",
            png_bytes(1),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    assert!(
        log_lines(&app).await.is_empty(),
        "nothing is logged for a refused caller because nothing was seen"
    );
    let q: (String,) = sqlx::query_as("SELECT status FROM artist_queue")
        .fetch_one(&app.pool)
        .await
        .expect("entry");
    assert_eq!(q.0, "waiting", "a non-artist cannot claim");
    // The role cannot be granted through any route; there is no such endpoint.
    let r = app
        .call(
            Method::POST,
            "/internal/studio/artists",
            Some(&stranger),
            Some(json!({})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // An artist is let in.
    let (_, art) = artist(&app, "artist@example.com").await;
    let r = app
        .call(Method::GET, "/internal/studio/queue", Some(&art), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["entries"].as_array().expect("entries").len(), 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn artists_claim_the_oldest_entry_first_and_never_the_same_one(pool: PgPool) {
    let app = app(pool).await;
    let (_, first) = queued_job(&app, "a@example.com", "home").await;
    app.clock.advance(Duration::minutes(5));
    let (_, second) = queued_job(&app, "b@example.com", "home").await;
    app.clock.advance(Duration::minutes(5));
    let (_, third) = queued_job(&app, "c@example.com", "forever").await;
    let (a_id, a) = artist(&app, "artist-a@example.com").await;
    let (b_id, _) = artist(&app, "artist-b@example.com").await;

    let listed = app
        .call(Method::GET, "/internal/studio/queue", Some(&a), None)
        .await;
    let order: Vec<&str> = listed.body["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .map(|e| e["job_id"].as_str().expect("job"))
        .collect();
    assert_eq!(order, [first.as_str(), second.as_str(), third.as_str()]);
    // The queue shows ids and times only.
    let fields: BTreeSet<String> = listed.body["entries"][0]
        .as_object()
        .expect("entry")
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        fields,
        ["claimed_at", "entry_id", "job_id", "queued_at", "status"]
            .map(String::from)
            .into()
    );

    let claimed = app
        .call(Method::POST, "/internal/studio/queue/claim", Some(&a), None)
        .await;
    assert_eq!(claimed.status, StatusCode::OK, "{}", claimed.body);
    assert_eq!(claimed.body["job_id"], first.as_str());

    // Two artists claiming at the same moment get different entries.
    let (a_uuid, b_uuid): (Uuid, Uuid) = (a_id.parse().expect("uuid"), b_id.parse().expect("uuid"));
    let (x, y) = tokio::join!(app.studio.claim_next(a_uuid), app.studio.claim_next(b_uuid));
    let (x, y) = (x.expect("claim"), y.expect("claim"));
    assert_ne!(x.job_id, y.job_id);
    let got: BTreeSet<String> = [x.job_id.to_string(), y.job_id.to_string()].into();
    assert_eq!(got, [second, third].into());

    let empty = app
        .call(Method::POST, "/internal/studio/queue/claim", Some(&a), None)
        .await;
    assert_eq!(
        (empty.status, empty.body["error"]["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("queue_empty"))
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn an_artist_sees_only_the_claimed_jobs_photo_and_paintings(pool: PgPool) {
    let app = app(pool).await;
    let (owner, job) = queued_job(&app, "owner@example.com", "forever").await;
    app.clock.advance(Duration::minutes(1));
    let (_, other_job) = queued_job(&app, "second@example.com", "home").await;
    let (_, a) = artist(&app, "artist-a@example.com").await;
    let (_, b) = artist(&app, "artist-b@example.com").await;

    // Not claimed yet: refused.
    let r = app
        .call(
            Method::GET,
            &format!("/internal/studio/jobs/{job}"),
            Some(&a),
            None,
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("not_claimed"))
    );

    let claimed = app
        .call(Method::POST, "/internal/studio/queue/claim", Some(&a), None)
        .await;
    assert_eq!(claimed.body["job_id"], job.as_str());
    let view = app
        .call(
            Method::GET,
            &format!("/internal/studio/jobs/{job}"),
            Some(&a),
            None,
        )
        .await;
    assert_eq!(view.status, StatusCode::OK, "{}", view.body);
    let fields: BTreeSet<String> = view
        .body
        .as_object()
        .expect("view")
        .keys()
        .cloned()
        .collect();
    assert_eq!(
        fields,
        [
            "adjustments",
            "art_url",
            "fixed_art_url",
            "job_id",
            "photo_url",
            "size_hint",
            "species",
            "template",
            "tweaks",
            "url_expires_in_seconds"
        ]
        .map(String::from)
        .into(),
        "no email, pet name, mode, account id or anything else"
    );
    assert!(!view.body.to_string().contains("owner@example.com"));
    // The links point at this job's photo and painting, under the owner's prefix.
    let owner_job = app
        .call(
            Method::GET,
            &format!("/v1/studio/jobs/{job}"),
            Some(&owner),
            None,
        )
        .await;
    let photo_id = owner_job.body["photo_id"].as_str().expect("photo");
    let owner_photo = app
        .call(
            Method::GET,
            &format!("/v1/studio/photos/{photo_id}"),
            Some(&owner),
            None,
        )
        .await;
    let key = |v: &Value| MemoryMedia::key_of_link(v.as_str().expect("link")).expect("fake link");
    assert_eq!(key(&view.body["photo_url"]), key(&owner_photo.body["url"]));
    assert_eq!(key(&view.body["art_url"]), key(&owner_job.body["art_url"]));
    assert_eq!(
        view.body["url_expires_in_seconds"],
        SIGNED_URL_TTL.whole_seconds()
    );

    // Another artist cannot look at a job someone else claimed, nor at one nobody claimed.
    for j in [&job, &other_job] {
        let r = app
            .call(
                Method::GET,
                &format!("/internal/studio/jobs/{j}"),
                Some(&b),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::CONFLICT);
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn every_view_and_change_is_audited_with_who_which_job_and_when(pool: PgPool) {
    let app = app(pool).await;
    let (owner, job) = queued_job(&app, "owner@example.com", "home").await;
    let (a_id, a) = artist(&app, "artist-a@example.com").await;
    let (b_id, b) = artist(&app, "artist-b@example.com").await;
    let job_uuid: Uuid = job.parse().expect("uuid");
    let (a_uuid, b_uuid): (Uuid, Uuid) = (a_id.parse().expect("uuid"), b_id.parse().expect("uuid"));
    let fix = format!("/internal/studio/jobs/{job}/fix");

    type Step<'a> = (&'a str, Method, String, Option<Vec<u8>>, StatusCode);
    let steps: Vec<Step> = vec![
        (
            &a,
            Method::GET,
            "/internal/studio/queue".into(),
            None,
            StatusCode::OK,
        ),
        (
            &a,
            Method::POST,
            "/internal/studio/queue/claim".into(),
            None,
            StatusCode::OK,
        ),
        (
            &a,
            Method::GET,
            format!("/internal/studio/jobs/{job}"),
            None,
            StatusCode::OK,
        ),
        (
            &a,
            Method::PUT,
            fix.clone(),
            Some(png_bytes(7)),
            StatusCode::NO_CONTENT,
        ),
        (
            &a,
            Method::POST,
            format!("/internal/studio/jobs/{job}/release"),
            None,
            StatusCode::NO_CONTENT,
        ),
        (
            &b,
            Method::POST,
            "/internal/studio/queue/claim".into(),
            None,
            StatusCode::OK,
        ),
        (
            &b,
            Method::GET,
            format!("/internal/studio/jobs/{job}"),
            None,
            StatusCode::OK,
        ),
        (
            &b,
            Method::PUT,
            fix.clone(),
            Some(png_bytes(8)),
            StatusCode::NO_CONTENT,
        ),
        (
            &b,
            Method::POST,
            format!("/internal/studio/jobs/{job}/return"),
            None,
            StatusCode::NO_CONTENT,
        ),
    ];
    for (token, method, uri, bytes, want) in steps {
        app.clock.advance(Duration::seconds(1));
        let r = match bytes {
            Some(b) => {
                app.upload(method.clone(), &uri, Some(token), "image/png", b)
                    .await
            }
            None => app.call(method.clone(), &uri, Some(token), None).await,
        };
        assert_eq!(r.status, want, "{method} {uri}: {}", r.body);
    }
    let want = vec![
        (a_uuid, None, "list_queue"),
        (a_uuid, Some(job_uuid), "claim"),
        (a_uuid, Some(job_uuid), "view"),
        (a_uuid, Some(job_uuid), "upload_fix"),
        (a_uuid, Some(job_uuid), "release"),
        (b_uuid, Some(job_uuid), "claim"),
        (b_uuid, Some(job_uuid), "view"),
        (b_uuid, Some(job_uuid), "upload_fix"),
        (b_uuid, Some(job_uuid), "return"),
    ];
    let got = log_lines(&app).await;
    assert_eq!(
        got.iter()
            .map(|(w, j, a)| (*w, *j, a.as_str()))
            .collect::<Vec<_>>(),
        want
    );
    let times: Vec<time::OffsetDateTime> =
        sqlx::query_scalar("SELECT at FROM artist_review_log ORDER BY at")
            .fetch_all(&app.pool)
            .await
            .expect("times");
    assert!(
        times.windows(2).all(|w| w[0] < w[1]),
        "each line carries its own time"
    );

    // Refused attempts by an artist change nothing but are written down, so probing shows.
    let before = got.len();
    app.clock.advance(Duration::seconds(1));
    let r = app
        .call(
            Method::GET,
            &format!("/internal/studio/jobs/{job}"),
            Some(&a),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    app.clock.advance(Duration::seconds(1));
    let r = app
        .call(
            Method::POST,
            &format!("/internal/studio/jobs/{job}/release"),
            Some(&a),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    app.clock.advance(Duration::seconds(1));
    let unknown = Uuid::new_v4();
    let r = app
        .call(
            Method::GET,
            &format!("/internal/studio/jobs/{unknown}"),
            Some(&a),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    let lines = log_lines(&app).await;
    assert_eq!(lines.len(), before + 3);
    assert_eq!(
        lines[before..]
            .iter()
            .map(|(w, j, a)| (*w, *j, a.as_str()))
            .collect::<Vec<_>>(),
        [
            (a_uuid, Some(job_uuid), "refused_view"),
            (a_uuid, Some(job_uuid), "refused_change"),
            (a_uuid, None, "refused_view"),
        ]
    );

    // The owner sees the returned fix; only the latest fix file is kept.
    let owner_view = app
        .call(
            Method::GET,
            &format!("/v1/studio/jobs/{job}"),
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(owner_view.body["likeness"]["status"], "returned");
    let fixed = MemoryMedia::key_of_link(
        owner_view.body["likeness"]["fixed_art_url"]
            .as_str()
            .expect("fix link"),
    )
    .expect("link");
    assert_eq!(app.objects.bytes_at(&fixed), Some(png_bytes(8)));
    assert_eq!(
        app.objects
            .all_keys()
            .iter()
            .filter(|k| k.contains("/art/"))
            .count(),
        2,
        "painting and one fix"
    );
    assert!(
        owner_view.body["likeness"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("small fixes"))
    );

    // The export shows the owner who looked at their painting, and when.
    let export = app
        .call(Method::GET, "/v1/account/export", Some(&owner), None)
        .await;
    assert_eq!(
        export.body["data"]["pet_studio"]["review_log"]
            .as_array()
            .expect("log")
            .len(),
        10,
        "eight actions and two refused attempts on this job"
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_fix_is_checked_from_its_bytes_and_a_check_cannot_return_without_one(pool: PgPool) {
    let app = app(pool).await;
    let (_, job) = queued_job(&app, "owner@example.com", "home").await;
    let (_, a) = artist(&app, "artist@example.com").await;
    app.call(Method::POST, "/internal/studio/queue/claim", Some(&a), None)
        .await;
    let r = app
        .call(
            Method::POST,
            &format!("/internal/studio/jobs/{job}/return"),
            Some(&a),
            None,
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("no_fix_uploaded"))
    );
    let r = app
        .upload(
            Method::PUT,
            &format!("/internal/studio/jobs/{job}/fix"),
            Some(&a),
            "image/png",
            b"<svg onload=x>".to_vec(),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    let r = app
        .call(
            Method::POST,
            &format!("/internal/studio/jobs/{job}/return"),
            Some(&a),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    // A fix far above the 16 KiB limit for ordinary requests is accepted: the image routes carry
    // their own body limit.
    let mut big = png_bytes(2);
    big.resize(200 * 1024, 0);
    let r = app
        .upload(
            Method::PUT,
            &format!("/internal/studio/jobs/{job}/fix"),
            Some(&a),
            "image/png",
            big,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let r = app
        .call(
            Method::POST,
            &format!("/internal/studio/jobs/{job}/return"),
            Some(&a),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn an_artist_who_deletes_their_account_gives_their_claims_back(pool: PgPool) {
    let app = app(pool).await;
    let (owner, job) = queued_job(&app, "owner@example.com", "home").await;
    let (_, a) = artist(&app, "artist@example.com").await;
    app.call(Method::POST, "/internal/studio/queue/claim", Some(&a), None)
        .await;
    app.call(
        Method::GET,
        &format!("/internal/studio/jobs/{job}"),
        Some(&a),
        None,
    )
    .await;

    let gone = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&a),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);
    assert_eq!(app.count("studio_artists").await, 0);
    assert!(log_lines(&app).await.is_empty());
    let owner_view = app
        .call(
            Method::GET,
            &format!("/v1/studio/jobs/{job}"),
            Some(&owner),
            None,
        )
        .await;
    assert_eq!(
        owner_view.body["likeness"]["status"], "waiting",
        "back in the queue for another artist"
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn an_owner_who_deletes_their_account_takes_the_check_its_fix_and_its_audit_lines(
    pool: PgPool,
) {
    let app = app(pool).await;
    let (owner, job) = queued_job(&app, "owner@example.com", "home").await;
    let (_, a) = artist(&app, "artist@example.com").await;
    app.call(Method::POST, "/internal/studio/queue/claim", Some(&a), None)
        .await;
    let r = app
        .upload(
            Method::PUT,
            &format!("/internal/studio/jobs/{job}/fix"),
            Some(&a),
            "image/png",
            png_bytes(4),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);

    let gone = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&owner),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);
    assert_eq!(app.count("artist_queue").await, 0);
    assert_eq!(app.count("art_jobs").await, 0);
    let left: Vec<(Uuid, Option<Uuid>, String)> = log_lines(&app).await;
    assert!(
        left.iter().all(|(_, j, _)| j.is_none()),
        "only the artist's queue listing remains: {left:?}"
    );
    assert!(
        app.objects.all_keys().is_empty(),
        "photo, painting and fix all deleted"
    );
    // The artist's queue is now empty.
    let q = app
        .call(Method::GET, "/internal/studio/queue", Some(&a), None)
        .await;
    assert!(q.body["entries"].as_array().expect("entries").is_empty());
}
