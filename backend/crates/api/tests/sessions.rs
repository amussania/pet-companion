//! Sessions: tokens expire, can be revoked one at a time or all at once, are stored only as
//! hashes, and repeated failed sign-ins lock the account briefly.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode, header};
use common::*;
use serde_json::json;
use sqlx::PgPool;
use time::Duration;

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_token_stops_working_when_it_expires(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("a@example.com").await;
    assert_eq!(
        app.call(Method::GET, "/v1/account/export", Some(&token), None)
            .await
            .status,
        StatusCode::OK
    );
    app.clock.advance(SESSION_TTL - Duration::seconds(1));
    assert_eq!(
        app.call(Method::GET, "/v1/account/export", Some(&token), None)
            .await
            .status,
        StatusCode::OK
    );
    app.clock.advance(Duration::seconds(1));
    let r = app
        .call(Method::GET, "/v1/account/export", Some(&token), None)
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(r.body["error"]["code"], "unauthorized");
    assert_eq!(
        r.headers
            .get(header::WWW_AUTHENTICATE)
            .and_then(|v| v.to_str().ok()),
        Some("Bearer")
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn sign_out_revokes_only_that_token(pool: PgPool) {
    let app = app(pool).await;
    let (_, first) = app.sign_up_adult("a@example.com").await;
    let second = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "A@example.com ", "password": PASSWORD})),
        )
        .await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    assert_eq!(second.body["token_type"], "Bearer");
    let second = second.body["token"].as_str().expect("token").to_owned();

    assert_eq!(
        app.call(Method::DELETE, "/v1/sessions/current", Some(&first), None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.call(Method::GET, "/v1/account/export", Some(&first), None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        app.call(Method::GET, "/v1/account/export", Some(&second), None)
            .await
            .status,
        StatusCode::OK
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn sign_out_everywhere_revokes_every_token(pool: PgPool) {
    let app = app(pool).await;
    let (_, first) = app.sign_up_adult("a@example.com").await;
    let second = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "a@example.com", "password": PASSWORD})),
        )
        .await;
    let second = second.body["token"].as_str().expect("token").to_owned();
    let r = app
        .call(Method::DELETE, "/v1/sessions", Some(&second), None)
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(r.body["revoked"], 2);
    for t in [&first, &second] {
        assert_eq!(
            app.call(Method::GET, "/v1/account/export", Some(t), None)
                .await
                .status,
            StatusCode::UNAUTHORIZED
        );
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn only_a_hash_of_each_token_is_stored(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("a@example.com").await;
    let stored: Vec<Vec<u8>> = sqlx::query_scalar("SELECT token_hash FROM sessions")
        .fetch_all(&app.pool)
        .await
        .expect("rows");
    assert_eq!(stored.len(), 1);
    assert_eq!(stored[0].len(), 32);
    assert_ne!(stored[0], token.as_bytes());
    let hash: String = sqlx::query_scalar("SELECT password_hash FROM accounts")
        .fetch_one(&app.pool)
        .await
        .expect("row");
    assert!(hash.starts_with("$argon2id$"));
    assert!(!hash.contains(PASSWORD));
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn repeated_failed_sign_ins_lock_briefly_then_unlock(pool: PgPool) {
    let app = app(pool).await;
    app.sign_up_adult("a@example.com").await;
    let wrong = json!({"email": "a@example.com", "password": "not the right passphrase"});
    let right = json!({"email": "a@example.com", "password": PASSWORD});
    for _ in 0..MAX_FAILED {
        let r = app
            .call(Method::POST, "/v1/sessions", None, Some(wrong.clone()))
            .await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED);
        assert_eq!(r.body["error"]["code"], "login_failed");
    }
    let locked = app
        .call(Method::POST, "/v1/sessions", None, Some(right.clone()))
        .await;
    assert_eq!(locked.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(locked.body["error"]["code"], "locked");
    app.clock.advance(LOCKOUT + Duration::seconds(1));
    assert_eq!(
        app.call(Method::POST, "/v1/sessions", None, Some(right))
            .await
            .status,
        StatusCode::CREATED
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn an_unknown_email_and_a_wrong_password_look_the_same(pool: PgPool) {
    let app = app(pool).await;
    app.sign_up_adult("a@example.com").await;
    let unknown = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "nobody-here@example.com", "password": PASSWORD})),
        )
        .await;
    let wrong = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "a@example.com", "password": "not the right passphrase"})),
        )
        .await;
    assert_eq!(unknown.status, wrong.status);
    assert_eq!(unknown.body, wrong.body);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn malformed_authorization_headers_are_refused(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("a@example.com").await;
    for value in [
        token.clone(),
        format!("Basic {token}"),
        "Bearer ".to_owned(),
        format!("Bearer {}", "x".repeat(500)),
    ] {
        let req = axum::http::Request::builder()
            .method(Method::GET)
            .uri("/v1/account/export")
            .header(header::AUTHORIZATION, value)
            .body(axum::body::Body::empty())
            .expect("request");
        assert_eq!(app.send(req).await.status, StatusCode::UNAUTHORIZED);
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn duplicate_email_is_refused_case_insensitively(pool: PgPool) {
    let app = app(pool).await;
    app.sign_up_adult("a@example.com").await;
    let r = app
        .call(
            Method::POST,
            "/v1/accounts",
            None,
            Some(
                json!({"email": "A@Example.com", "password": PASSWORD, "birth_date": ADULT_BIRTH}),
            ),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["error"]["code"], "email_taken");
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn parallel_wrong_guesses_cannot_get_past_the_failure_limit(pool: PgPool) {
    // Enough password-check slots for all 10 guesses at once. With the harness default of 4
    // slots and a 2 s wait, guesses queued behind slow debug-build Argon2 checks time out as
    // Busy (503) instead of reaching the lockout, so the 429 count came up short and the test
    // was flaky (Hermes M2 review item 1). Every other setting stays the harness default; the
    // lockout code and production config are unchanged.
    let app = app_with(
        pool,
        Options {
            max_concurrent_password_checks: 10,
            ..Options::default()
        },
    )
    .await;
    app.sign_up_adult("burst@example.com").await;
    let wrong = json!({"email": "burst@example.com", "password": "not the right passphrase"});
    let calls = (0..10).map(|_| app.call(Method::POST, "/v1/sessions", None, Some(wrong.clone())));
    let replies = futures_join_all(calls).await;
    let checked = replies
        .iter()
        .filter(|r| r.status == StatusCode::UNAUTHORIZED)
        .count();
    let locked = replies
        .iter()
        .filter(|r| r.status == StatusCode::TOO_MANY_REQUESTS)
        .count();
    assert_eq!(
        checked, MAX_FAILED as usize,
        "only the allowed guesses were checked"
    );
    assert_eq!(locked, 10 - MAX_FAILED as usize);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn when_every_password_check_slot_is_busy_sign_in_is_refused_as_busy(pool: PgPool) {
    let app = app(pool).await;
    app.sign_up_adult("busy@example.com").await;
    let held = app.accounts.hold_password_slots().await;
    let r = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "busy@example.com", "password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "unavailable");
    drop(held);
    let r = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "busy@example.com", "password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED);
}

/// Runs the futures concurrently on this task and returns their outputs in order.
async fn futures_join_all<F: std::future::Future>(futs: impl Iterator<Item = F>) -> Vec<F::Output> {
    let handles: Vec<_> = futs.map(Box::pin).collect();
    let mut out = Vec::new();
    let mut pending: Vec<_> = handles.into_iter().map(Some).collect();
    let mut results: Vec<Option<F::Output>> = (0..pending.len()).map(|_| None).collect();
    std::future::poll_fn(|cx| {
        let mut all = true;
        for (i, slot) in pending.iter_mut().enumerate() {
            if let Some(f) = slot {
                match f.as_mut().poll(cx) {
                    std::task::Poll::Ready(v) => {
                        results[i] = Some(v);
                        *slot = None;
                    }
                    std::task::Poll::Pending => all = false,
                }
            }
        }
        if all {
            std::task::Poll::Ready(())
        } else {
            std::task::Poll::Pending
        }
    })
    .await;
    for r in results {
        out.extend(r);
    }
    out
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn expired_and_revoked_sessions_are_purged_and_live_ones_kept(pool: PgPool) {
    let app = app(pool).await;
    let (_, first) = app.sign_up_adult("purge@example.com").await;
    let login = json!({"email": "purge@example.com", "password": PASSWORD});
    let second = app
        .call(Method::POST, "/v1/sessions", None, Some(login.clone()))
        .await;
    let second = second.body["token"].as_str().expect("token").to_owned();
    // Revoke the second; let the first expire; open a third that is still live.
    app.call(Method::DELETE, "/v1/sessions/current", Some(&second), None)
        .await;
    app.clock.advance(SESSION_TTL + Duration::seconds(1));
    let third = app
        .call(Method::POST, "/v1/sessions", None, Some(login))
        .await;
    let third = third.body["token"].as_str().expect("token").to_owned();
    assert_eq!(app.count("sessions").await, 3);
    assert_eq!(app.accounts.purge_ended_sessions().await.expect("purge"), 2);
    assert_eq!(app.count("sessions").await, 1);
    assert_eq!(
        app.call(Method::GET, "/v1/account/export", Some(&third), None)
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        app.call(Method::GET, "/v1/account/export", Some(&first), None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn busy_refusals_never_count_toward_the_lock(pool: PgPool) {
    let app = app(pool).await;
    app.sign_up_adult("patient@example.com").await;
    let right = json!({"email": "patient@example.com", "password": PASSWORD});
    let held = app.accounts.hold_password_slots().await;
    for _ in 0..(MAX_FAILED + 1) {
        let r = app
            .call(Method::POST, "/v1/sessions", None, Some(right.clone()))
            .await;
        assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    }
    drop(held);
    let r = app
        .call(Method::POST, "/v1/sessions", None, Some(right))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
}
