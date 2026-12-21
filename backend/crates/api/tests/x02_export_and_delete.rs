//! X-02 / rule 10: export returns everything stored about the account in a readable format, and
//! deletion removes it from Postgres, object storage and caches for good, with a response that
//! says it is permanent. Object storage and cache are in-memory fakes here (no module writes to
//! S3 or Valkey in M2); the orchestration and order are what these tests prove.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode, header};
use common::*;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::collections::BTreeSet;
use time::Duration;
use uuid::Uuid;

async fn columns(pool: &PgPool, table: &str) -> BTreeSet<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT column_name::text FROM information_schema.columns WHERE table_schema = 'public' AND table_name = $1",
    )
    .bind(table)
    .fetch_all(pool)
    .await
    .expect("columns")
    .into_iter()
    .collect()
}

fn keys(v: &Value) -> BTreeSet<String> {
    v.as_object().expect("object").keys().cloned().collect()
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn export_holds_every_stored_column_of_every_owned_row(pool: PgPool) {
    let app = app(pool).await;
    let (account_id, token) = app
        .minor_with_consent("kid@example.com", "parent@example.com")
        .await;
    // A second session, and a revoked one.
    let second = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "kid@example.com", "password": PASSWORD})),
        )
        .await;
    let second_token = second.body["token"].as_str().expect("token").to_owned();
    assert_eq!(
        app.call(
            Method::DELETE,
            "/v1/sessions/current",
            Some(&second_token),
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );

    let r = app
        .call(Method::GET, "/v1/account/export", Some(&token), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        r.headers
            .get(header::CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok()),
        Some("attachment; filename=\"account-export.json\"")
    );
    assert_eq!(r.body["format_version"], 1);
    assert_eq!(r.body["account_id"], account_id);
    assert!(
        r.body["about"].as_str().is_some_and(|s| !s.is_empty()),
        "readable explanation from docs/copy"
    );
    let section = &r.body["data"]["accounts"];

    // accounts: every column except the password hash, which is named as withheld.
    let mut want = columns(&app.pool, "accounts").await;
    assert!(want.remove("password_hash"));
    want.insert("password".into());
    assert_eq!(
        keys(&section["account"]),
        want,
        "a column of accounts is missing from the export"
    );
    assert_eq!(section["account"]["email"], "kid@example.com");
    assert_eq!(section["account"]["age_band"], "minor");
    assert_eq!(section["account"]["adult_from"], "2028-03-02");

    // parental_consents: every column; plus the request's own columns except the two secret hashes.
    let consent = &section["parental_consent"];
    let mut want = columns(&app.pool, "parental_consents").await;
    want.extend(["requested_at".to_owned(), "request_expires_at".to_owned()]);
    assert_eq!(
        keys(consent),
        want,
        "a consent column is missing from the export"
    );
    let mut request_cols = columns(&app.pool, "parental_consent_requests").await;
    for withheld in ["email_token_hash", "claim_secret_hash"] {
        assert!(request_cols.remove(withheld));
    }
    let request_map = [
        ("id", "request_id"),
        ("parent_email", "parent_email"),
        ("created_at", "requested_at"),
        ("expires_at", "request_expires_at"),
    ];
    assert_eq!(
        request_cols,
        request_map.iter().map(|(c, _)| (*c).to_owned()).collect(),
        "a request column is not mapped into the export"
    );
    assert_eq!(consent["parent_email"], "parent@example.com");
    assert_eq!(consent["verification_method"], "test-provider");

    // sessions: every session, every column except the account id (implied) and the token hash.
    let sessions = section["sessions"].as_array().expect("sessions");
    assert_eq!(sessions.len(), 2);
    let mut want = columns(&app.pool, "sessions").await;
    for withheld in ["account_id", "token_hash"] {
        assert!(want.remove(withheld));
    }
    for s in sessions {
        assert_eq!(keys(s), want, "a session column is missing from the export");
    }
    assert_eq!(
        sessions
            .iter()
            .filter(|s| !s["revoked_at"].is_null())
            .count(),
        1
    );

    // No secret value leaks into the export.
    let text = r.body.to_string();
    assert!(!text.contains("$argon2id$"));
    assert!(!text.contains(&token));
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn export_needs_a_live_session(pool: PgPool) {
    let app = app(pool).await;
    let none = app
        .call(Method::GET, "/v1/account/export", None, None)
        .await;
    assert_eq!(none.status, StatusCode::UNAUTHORIZED);
    let bad = app
        .call(
            Method::GET,
            "/v1/account/export",
            Some("made-up-token"),
            None,
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNAUTHORIZED);
}

async fn rows_referencing_account(pool: &PgPool, account_id: Uuid) -> i64 {
    // Every foreign key that points at accounts(id), read from the catalogue.
    let fks: Vec<(String, String)> = sqlx::query_as(
        "SELECT cl.relname::text, att.attname::text \
         FROM pg_constraint con \
         JOIN pg_class cl ON cl.oid = con.conrelid \
         JOIN pg_attribute att ON att.attrelid = con.conrelid AND att.attnum = ANY (con.conkey) \
         WHERE con.contype = 'f' AND con.confrelid = 'accounts'::regclass",
    )
    .fetch_all(pool)
    .await
    .expect("foreign keys");
    assert!(!fks.is_empty());
    let mut total = 0;
    for (table, column) in fks {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM \"{table}\" WHERE \"{column}\" = $1"
        )))
        .bind(account_id)
        .fetch_one(pool)
        .await
        .expect("count");
        total += n;
    }
    let own: i64 = sqlx::query_scalar("SELECT count(*) FROM accounts WHERE id = $1")
        .bind(account_id)
        .fetch_one(pool)
        .await
        .expect("count");
    total + own
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn delete_removes_the_account_everywhere_and_says_it_is_permanent(pool: PgPool) {
    let app = app(pool).await;
    let (keep_id, keep_token) = app.sign_up_adult("stays@example.com").await;
    let (account_id, token) = app
        .minor_with_consent("kid@example.com", "parent@example.com")
        .await;
    let id = Uuid::parse_str(&account_id).expect("uuid");
    let keep = Uuid::parse_str(&keep_id).expect("uuid");
    app.objects.put(id, "photos/first.jpg");
    app.objects.put(id, "art/painted.riv");
    app.objects.put(keep, "photos/theirs.jpg");
    app.cache.put(id, "presence");
    assert!(rows_referencing_account(&app.pool, id).await > 1);

    let r = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["deleted"], true);
    assert_eq!(r.body["permanent"], true);
    let message = r.body["message"].as_str().expect("message");
    assert!(
        message.contains("permanently deleted") && message.contains("can't be undone"),
        "{message}"
    );

    // Postgres: the account and every row pointing at it, and the consent record with its request.
    assert_eq!(rows_referencing_account(&app.pool, id).await, 0);
    assert_eq!(app.count("parental_consents").await, 0);
    assert_eq!(app.count("parental_consent_requests").await, 0);
    let leftover: i64 =
        sqlx::query_scalar("SELECT count(*) FROM accounts WHERE email = 'kid@example.com'")
            .fetch_one(&app.pool)
            .await
            .expect("count");
    assert_eq!(leftover, 0);
    // Object storage and caches.
    assert!(app.objects.objects_of(id).is_empty(), "objects left behind");
    assert!(!app.cache.has(id), "cache left behind");
    assert!(
        app.cache.purges() >= 2,
        "caches purged before and after the database delete"
    );
    // A receipt with no personal data.
    assert_eq!(
        columns(&app.pool, "deletion_receipts").await,
        ["deleted_at", "id"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect()
    );
    assert_eq!(app.count("deletion_receipts").await, 1);
    // Every token stops working and the credentials no longer work.
    assert_eq!(
        app.call(Method::GET, "/v1/account/export", Some(&token), None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let login = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "kid@example.com", "password": PASSWORD})),
        )
        .await;
    assert_eq!(login.status, StatusCode::UNAUTHORIZED);

    // Someone else's data is untouched.
    assert_eq!(app.objects.objects_of(keep).len(), 1);
    assert_eq!(
        app.call(Method::GET, "/v1/account/export", Some(&keep_token), None)
            .await
            .status,
        StatusCode::OK
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn after_deletion_the_email_is_free_again(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("again@example.com").await;
    let r = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    app.sign_up_adult("again@example.com").await;
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_wrong_password_deletes_nothing(pool: PgPool) {
    let app = app(pool).await;
    let (account_id, token) = app.sign_up_adult("careful@example.com").await;
    let id = Uuid::parse_str(&account_id).expect("uuid");
    app.objects.put(id, "photos/a.jpg");
    let r = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": "not the right passphrase"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.body["error"]["code"], "password_mismatch");
    assert_eq!(app.count("accounts").await, 1);
    assert_eq!(app.objects.objects_of(id).len(), 1);
    let no_token = app
        .call(
            Method::DELETE,
            "/v1/account",
            None,
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(no_token.status, StatusCode::UNAUTHORIZED);
    assert_eq!(app.count("accounts").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn if_object_storage_fails_nothing_is_half_deleted_and_a_retry_finishes(pool: PgPool) {
    let app = app(pool).await;
    let (account_id, token) = app.sign_up_adult("retry@example.com").await;
    let id = Uuid::parse_str(&account_id).expect("uuid");
    app.objects.put(id, "photos/a.jpg");
    app.objects.set_failing(true);
    let r = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.body["error"]["code"], "unavailable");
    assert_eq!(
        app.count("accounts").await,
        1,
        "the account record must outlive its files until they are gone"
    );
    assert_eq!(app.count("deletion_receipts").await, 0);

    app.objects.set_failing(false);
    let r = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(app.count("accounts").await, 0);
    assert!(app.objects.objects_of(id).is_empty());
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_cache_failure_after_the_delete_still_reports_the_permanent_deletion(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("cachedown@example.com").await;
    // The purge before the database delete works; the one after the commit fails.
    app.cache.fail_purges_after(1);
    let r = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["permanent"], true);
    assert_eq!(app.count("accounts").await, 0);
    assert_eq!(app.count("deletion_receipts").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn two_deletes_at_once_delete_once_and_write_one_receipt(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("twice@example.com").await;
    let body = json!({"password": PASSWORD});
    let (a, b) = tokio::join!(
        app.call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(body.clone())
        ),
        app.call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(body.clone())
        ),
    );
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::UNAUTHORIZED]);
    assert_eq!(app.count("accounts").await, 0);
    assert_eq!(app.count("deletion_receipts").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn wrong_delete_passwords_lock_the_account_like_wrong_sign_ins(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("guessed@example.com").await;
    for _ in 0..MAX_FAILED {
        let r = app
            .call(
                Method::DELETE,
                "/v1/account",
                Some(&token),
                Some(json!({"password": "a wrong guess at it"})),
            )
            .await;
        assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    }
    let locked = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(
        locked.status,
        StatusCode::TOO_MANY_REQUESTS,
        "{}",
        locked.body
    );
    assert_eq!(locked.body["error"]["code"], "locked");
    assert_eq!(
        app.count("accounts").await,
        1,
        "nothing deleted while locked"
    );

    app.clock.advance(LOCKOUT + Duration::seconds(1));
    let r = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(app.count("accounts").await, 0);
}
