//! The HTTP contract: strict request validation, a small body limit, security headers on every
//! response, and every error message taken from docs/copy (never framework text).
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::*;
use pet_api::copy::{self, REQUIRED_KEYS};
use serde_json::json;
use sqlx::PgPool;

#[test]
fn every_required_copy_key_exists_and_is_not_empty() {
    copy::check().expect("docs/copy/strings.en.json loads");
    for key in REQUIRED_KEYS {
        assert!(!copy::text(key).trim().is_empty(), "{key}");
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn unknown_fields_and_bad_json_are_refused_with_copy_text(pool: PgPool) {
    let app = app(pool).await;
    let r = app
        .call(
            Method::POST,
            "/v1/accounts",
            None,
            Some(json!({"email": "a@example.com", "password": PASSWORD, "birth_date": ADULT_BIRTH, "age_band": "adult"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["code"], "invalid_request");
    assert_eq!(
        r.body["error"]["message"],
        copy::text("error.invalid_request")
    );

    let req = Request::builder()
        .method(Method::POST)
        .uri("/v1/sessions")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{not json"))
        .expect("request");
    let r = app.send(req).await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        r.body["error"]["message"],
        copy::text("error.invalid_request")
    );
    assert_eq!(app.count("accounts").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn field_validation_names_the_field_not_the_value(pool: PgPool) {
    let app = app(pool).await;
    for (body, field) in [
        (
            json!({"email": "not-an-email", "password": PASSWORD, "birth_date": ADULT_BIRTH}),
            "email",
        ),
        (
            json!({"email": "a@example.com", "password": "short", "birth_date": ADULT_BIRTH}),
            "password",
        ),
        (
            json!({"email": "a@example.com", "password": PASSWORD, "birth_date": "17/05/1990"}),
            "birth_date",
        ),
        (
            json!({"email": "a@example.com", "password": PASSWORD, "birth_date": "2099-01-01"}),
            "birth_date",
        ),
    ] {
        let r = app
            .call(Method::POST, "/v1/accounts", None, Some(body))
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST);
        assert_eq!(r.body["error"]["field"], field);
        assert!(!r.body.to_string().contains("not-an-email"));
    }
    assert_eq!(app.count("accounts").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn oversized_bodies_are_refused(pool: PgPool) {
    let app = app(pool).await;
    let big = json!({"email": "a@example.com", "password": "x".repeat(20 * 1024), "birth_date": ADULT_BIRTH});
    let r = app
        .call(Method::POST, "/v1/accounts", None, Some(big))
        .await;
    assert!(r.status.is_client_error());
    assert_eq!(app.count("accounts").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn security_headers_are_on_every_response(pool: PgPool) {
    let app = app(pool).await;
    for (method, uri) in [
        (Method::GET, "/healthz"),
        (Method::GET, "/no/such/route"),
        (Method::GET, "/v1/account/export"),
    ] {
        let r = app.call(method, uri, None, None).await;
        for (name, value) in [
            ("cache-control", "no-store"),
            ("x-content-type-options", "nosniff"),
            ("referrer-policy", "no-referrer"),
            ("x-frame-options", "DENY"),
            (
                "content-security-policy",
                "default-src 'none'; frame-ancestors 'none'",
            ),
        ] {
            assert_eq!(
                r.headers.get(name).and_then(|v| v.to_str().ok()),
                Some(value),
                "{uri} {name}"
            );
        }
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn unknown_routes_answer_with_copy_text(pool: PgPool) {
    let app = app(pool).await;
    let r = app.call(Method::GET, "/no/such/route", None, None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.body["error"]["message"], copy::text("error.not_found"));
    let health = app.call(Method::GET, "/healthz", None, None).await;
    assert_eq!(health.status, StatusCode::OK);
}
