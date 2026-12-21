//! X-01 / rule 11: the age gate runs before any personal data is stored, an under-18 person
//! cannot finish sign-up without verified parental consent, and the consent record is kept with
//! who gave it, how they were verified, and when. Every known bypass is tried.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use pet_accounts::MinorSignups;
use serde_json::json;
use sqlx::PgPool;
use time::Duration;

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn age_gate_endpoint_stores_nothing(pool: PgPool) {
    let app = app(pool).await;
    let before = app.all_counts().await;
    let adult = app
        .call(
            Method::POST,
            "/v1/age-gate",
            None,
            Some(json!({"birth_date": ADULT_BIRTH})),
        )
        .await;
    assert_eq!(adult.status, StatusCode::OK);
    assert_eq!(adult.body["band"], "adult");
    assert_eq!(adult.body["parental_consent_required"], false);
    let minor = app
        .call(
            Method::POST,
            "/v1/age-gate",
            None,
            Some(json!({"birth_date": MINOR_BIRTH})),
        )
        .await;
    assert_eq!(minor.body["band"], "minor");
    assert_eq!(minor.body["parental_consent_required"], true);
    assert_eq!(minor.body["signup_open"], true);
    let future = app
        .call(
            Method::POST,
            "/v1/age-gate",
            None,
            Some(json!({"birth_date": "2030-01-01"})),
        )
        .await;
    assert_eq!(future.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        app.all_counts().await,
        before,
        "the age gate wrote something"
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn minor_without_consent_is_refused_and_nothing_is_stored(pool: PgPool) {
    let app = app(pool).await;
    let before = app.all_counts().await;
    let r = app
        .call(
            Method::POST,
            "/v1/accounts",
            None,
            Some(json!({"email": "kid@example.com", "password": PASSWORD, "birth_date": MINOR_BIRTH})),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.body["error"]["code"], "consent_required");
    assert!(
        r.body["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("under 18"))
    );
    assert_eq!(
        app.all_counts().await,
        before,
        "a refused minor sign-up stored data"
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn minor_with_verified_consent_is_accepted_and_the_consent_record_is_kept(pool: PgPool) {
    let app = app(pool).await;
    let (rid, claim, email_token) = app.open_consent("Parent@Example.com").await;
    // The request holds the parent contact only; no account exists yet.
    assert_eq!(app.count("accounts").await, 0);

    app.clock.advance(Duration::minutes(10));
    let given = app.give_consent(&rid, &email_token).await;
    assert_eq!(given.status, StatusCode::CREATED, "{}", given.body);

    let r = app.sign_up_minor("kid@example.com", &rid, &claim).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    assert!(r.body["token"].as_str().is_some_and(|t| t.len() == 43));

    let row: (String, Option<time::Date>, String, String, String, time::OffsetDateTime) = sqlx::query_as(
        "SELECT a.age_band, a.adult_from, c.parent_email, c.verification_method, c.verification_reference, c.given_at \
         FROM accounts a JOIN parental_consents c ON c.id = a.parental_consent_id WHERE a.email = 'kid@example.com'",
    )
    .fetch_one(&app.pool)
    .await
    .expect("minor account linked to its consent record");
    assert_eq!(row.0, "minor");
    assert_eq!(
        row.1,
        Some(time::macros::date!(2028 - 03 - 02)),
        "only the 18th birthday is stored"
    );
    assert_eq!(row.2, "parent@example.com", "who gave consent");
    assert_eq!(row.3, "test-provider", "how they were verified");
    assert!(!row.4.is_empty(), "the provider's verification reference");
    assert_eq!(
        row.5,
        START + Duration::minutes(10),
        "when consent was given, UTC"
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn consent_that_was_never_given_does_not_open_sign_up(pool: PgPool) {
    let app = app(pool).await;
    let (rid, claim, _token) = app.open_consent("parent@example.com").await;
    let r = app.sign_up_minor("kid@example.com", &rid, &claim).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.body["error"]["code"], "consent_invalid");
    assert_eq!(app.count("accounts").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_forged_or_mismatched_claim_is_refused(pool: PgPool) {
    let app = app(pool).await;
    let (rid, claim, tok) = app.open_consent("parent@example.com").await;
    assert_eq!(
        app.give_consent(&rid, &tok).await.status,
        StatusCode::CREATED
    );
    // Another family's request, verified too.
    let (other_rid, other_claim, other_tok) = app.open_consent("other@example.com").await;
    assert_eq!(
        app.give_consent(&other_rid, &other_tok).await.status,
        StatusCode::CREATED
    );

    for (r_id, secret) in [
        (rid.as_str(), "forged-secret-forged-secret-forged-secret-1"),
        (rid.as_str(), other_claim.as_str()),
        (other_rid.as_str(), claim.as_str()),
        ("00000000-0000-4000-8000-000000000000", claim.as_str()),
        (rid.as_str(), ""),
    ] {
        let r = app.sign_up_minor("kid@example.com", r_id, secret).await;
        assert_eq!(
            r.status,
            StatusCode::FORBIDDEN,
            "claim {r_id}/{secret} was accepted"
        );
        assert_eq!(r.body["error"]["code"], "consent_invalid");
    }
    assert_eq!(app.count("accounts").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn one_consent_backs_one_account_only(pool: PgPool) {
    let app = app(pool).await;
    let (rid, claim, tok) = app.open_consent("parent@example.com").await;
    assert_eq!(
        app.give_consent(&rid, &tok).await.status,
        StatusCode::CREATED
    );
    assert_eq!(
        app.sign_up_minor("kid@example.com", &rid, &claim)
            .await
            .status,
        StatusCode::CREATED
    );
    let again = app.sign_up_minor("sibling@example.com", &rid, &claim).await;
    assert_eq!(again.status, StatusCode::FORBIDDEN);
    assert_eq!(again.body["error"]["code"], "consent_invalid");
    assert_eq!(app.count("accounts").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn expired_consent_does_not_open_sign_up_and_is_purged(pool: PgPool) {
    let app = app(pool).await;
    let (rid, claim, tok) = app.open_consent("parent@example.com").await;
    assert_eq!(
        app.give_consent(&rid, &tok).await.status,
        StatusCode::CREATED
    );
    app.clock.advance(CONSENT_TTL + Duration::seconds(1));
    let r = app.sign_up_minor("kid@example.com", &rid, &claim).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.body["error"]["code"], "consent_invalid");

    // The parent's link has expired as well.
    let (rid2, _claim2, tok2) = app.open_consent("late@example.com").await;
    app.clock.advance(CONSENT_TTL + Duration::seconds(1));
    let late = app.give_consent(&rid2, &tok2).await;
    assert_eq!(late.status, StatusCode::NOT_FOUND);
    assert_eq!(late.body["error"]["code"], "consent_request_invalid");

    // Purging removes both unused requests and the unused consent record with them.
    assert_eq!(
        app.accounts
            .purge_expired_consent_requests()
            .await
            .expect("purge"),
        2
    );
    assert_eq!(app.count("parental_consent_requests").await, 0);
    assert_eq!(app.count("parental_consents").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn purging_never_touches_consent_that_backs_an_account(pool: PgPool) {
    let app = app(pool).await;
    app.minor_with_consent("kid@example.com", "parent@example.com")
        .await;
    app.clock.advance(CONSENT_TTL * 10);
    assert_eq!(
        app.accounts
            .purge_expired_consent_requests()
            .await
            .expect("purge"),
        0
    );
    assert_eq!(app.count("parental_consents").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_parent_link_works_once_and_needs_the_emailed_token(pool: PgPool) {
    let app = app(pool).await;
    let (rid, _claim, tok) = app.open_consent("parent@example.com").await;
    let wrong = app
        .give_consent(&rid, "not-the-emailed-token-not-the-emailed-token")
        .await;
    assert_eq!(wrong.status, StatusCode::NOT_FOUND);
    assert_eq!(
        app.give_consent(&rid, &tok).await.status,
        StatusCode::CREATED
    );
    let twice = app.give_consent(&rid, &tok).await;
    assert_eq!(twice.status, StatusCode::NOT_FOUND);
    assert_eq!(app.count("parental_consents").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_parent_the_provider_does_not_verify_gives_no_consent(pool: PgPool) {
    let app = app(pool).await;
    let (rid, claim, tok) = app.open_consent("parent@example.com").await;
    let r = app
        .call(
            Method::POST,
            &format!("/v1/parental-consent/{rid}/consent"),
            None,
            Some(json!({"email_token": tok, "identity_evidence": "self-declared, not verified"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.body["error"]["code"], "parent_not_verified");
    assert_eq!(app.count("parental_consents").await, 0);
    assert_eq!(
        app.sign_up_minor("kid@example.com", &rid, &claim)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn with_no_verifier_configured_minor_sign_up_fails_closed(pool: PgPool) {
    let app = app_with(
        pool,
        Options {
            verifier: false,
            ..Options::default()
        },
    )
    .await;
    let (rid, claim, tok) = app.open_consent("parent@example.com").await;
    let r = app.give_consent(&rid, &tok).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(r.body["error"]["code"], "unavailable");
    assert_eq!(app.count("parental_consents").await, 0);
    assert_eq!(
        app.sign_up_minor("kid@example.com", &rid, &claim)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(app.count("accounts").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn with_no_mailer_configured_no_consent_request_is_stored(pool: PgPool) {
    let app = app_with(
        pool,
        Options {
            mailer: false,
            ..Options::default()
        },
    )
    .await;
    let r = app
        .call(
            Method::POST,
            "/v1/parental-consent/requests",
            None,
            Some(json!({"parent_email": "parent@example.com"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(
        app.count("parental_consent_requests").await,
        0,
        "a parent email was kept with no email sent"
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn with_minor_signups_disabled_consent_does_not_help(pool: PgPool) {
    // Consent given while enabled, then the deployment switches under-18 sign-up off.
    let enabled = app(pool.clone()).await;
    let (rid, claim, tok) = enabled.open_consent("parent@example.com").await;
    assert_eq!(
        enabled.give_consent(&rid, &tok).await.status,
        StatusCode::CREATED
    );

    let app = app_with(
        pool,
        Options {
            minor_signups: MinorSignups::Disabled,
            ..Options::default()
        },
    )
    .await;
    let r = app.sign_up_minor("kid@example.com", &rid, &claim).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
    assert_eq!(r.body["error"]["code"], "minor_signups_closed");
    let open = app
        .call(
            Method::POST,
            "/v1/parental-consent/requests",
            None,
            Some(json!({"parent_email": "p2@example.com"})),
        )
        .await;
    assert_eq!(open.status, StatusCode::FORBIDDEN);
    let gate = app
        .call(
            Method::POST,
            "/v1/age-gate",
            None,
            Some(json!({"birth_date": MINOR_BIRTH})),
        )
        .await;
    assert_eq!(gate.body["signup_open"], false);
    assert_eq!(app.count("accounts").await, 0);
    // Adults are unaffected.
    app.sign_up_adult("adult@example.com").await;
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn adults_store_no_birth_date_and_cannot_attach_a_consent(pool: PgPool) {
    let app = app(pool).await;
    let (rid, claim, tok) = app.open_consent("parent@example.com").await;
    assert_eq!(
        app.give_consent(&rid, &tok).await.status,
        StatusCode::CREATED
    );
    let r = app
        .call(
            Method::POST,
            "/v1/accounts",
            None,
            Some(json!({"email": "grown@example.com", "password": PASSWORD, "birth_date": ADULT_BIRTH,
                        "parental_consent": {"request_id": rid, "claim_secret": claim}})),
        )
        .await;
    assert_eq!(r.status, StatusCode::BAD_REQUEST);
    assert_eq!(r.body["error"]["field"], "consent");

    app.sign_up_adult("grown@example.com").await;
    let (band, adult_from, consent): (String, Option<time::Date>, Option<uuid::Uuid>) =
        sqlx::query_as("SELECT age_band, adult_from, parental_consent_id FROM accounts WHERE email = 'grown@example.com'")
            .fetch_one(&app.pool)
            .await
            .expect("row");
    assert_eq!((band.as_str(), adult_from, consent), ("adult", None, None));
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_18th_birthday_is_judged_on_the_indian_date(pool: PgPool) {
    let app = app(pool).await;
    // START is 21 Dec 2026, 12:00 IST. Born 21 Dec 2008: 18 today. Born 22 Dec 2008: not yet.
    let today = app
        .call(
            Method::POST,
            "/v1/age-gate",
            None,
            Some(json!({"birth_date": "2008-12-21"})),
        )
        .await;
    assert_eq!(today.body["band"], "adult");
    let tomorrow = app
        .call(
            Method::POST,
            "/v1/age-gate",
            None,
            Some(json!({"birth_date": "2008-12-22"})),
        )
        .await;
    assert_eq!(tomorrow.body["band"], "minor");
    // 19:00 UTC on 21 Dec is already 22 Dec in India.
    app.clock
        .advance(Duration::hours(12) + Duration::minutes(30));
    let after_midnight_ist = app
        .call(
            Method::POST,
            "/v1/age-gate",
            None,
            Some(json!({"birth_date": "2008-12-22"})),
        )
        .await;
    assert_eq!(after_midnight_ist.body["band"], "adult");
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_schema_itself_refuses_a_minor_without_consent(pool: PgPool) {
    let app = app(pool).await;
    let err = sqlx::query(
        "INSERT INTO accounts (id, email, password_hash, age_band, adult_from, created_at) \
         VALUES (gen_random_uuid(), 'kid@example.com', '$argon2id$v=19$x', 'minor', DATE '2028-03-02', now())",
    )
    .execute(&app.pool)
    .await
    .expect_err("no bypass at the database either");
    assert!(err.to_string().contains("minor_needs_parental_consent"));
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn two_sign_ups_racing_on_one_consent_create_one_account(pool: PgPool) {
    let app = app(pool).await;
    let (rid, claim, tok) = app.open_consent("parent@example.com").await;
    assert_eq!(
        app.give_consent(&rid, &tok).await.status,
        StatusCode::CREATED
    );
    let (a, b) = tokio::join!(
        app.sign_up_minor("kid@example.com", &rid, &claim),
        app.sign_up_minor("sibling@example.com", &rid, &claim),
    );
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::FORBIDDEN]);
    let refused = if a.status == StatusCode::FORBIDDEN {
        a
    } else {
        b
    };
    assert_eq!(refused.body["error"]["code"], "consent_invalid");
    assert_eq!(app.count("accounts").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn two_consents_racing_on_one_request_record_one(pool: PgPool) {
    let app = app(pool).await;
    let (rid, _claim, tok) = app.open_consent("parent@example.com").await;
    let (a, b) = tokio::join!(app.give_consent(&rid, &tok), app.give_consent(&rid, &tok));
    let mut statuses = [a.status, b.status];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::CREATED, StatusCode::NOT_FOUND]);
    assert_eq!(app.count("parental_consents").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn with_minor_signups_disabled_no_parent_identity_is_stored(pool: PgPool) {
    let enabled = app(pool.clone()).await;
    let (rid, _claim, tok) = enabled.open_consent("parent@example.com").await;
    let app = app_with(
        pool,
        Options {
            minor_signups: MinorSignups::Disabled,
            ..Options::default()
        },
    )
    .await;
    let r = app.give_consent(&rid, &tok).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN, "{}", r.body);
    assert_eq!(r.body["error"]["code"], "minor_signups_closed");
    assert_eq!(app.verifier.calls(), 0, "the identity check never ran");
    assert_eq!(app.count("parental_consents").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn identity_evidence_must_be_present_and_bounded(pool: PgPool) {
    let app = app(pool).await;
    let (rid, _claim, tok) = app.open_consent("parent@example.com").await;
    for evidence in [String::new(), "e".repeat(4097)] {
        let r = app
            .call(
                Method::POST,
                &format!("/v1/parental-consent/{rid}/consent"),
                None,
                Some(json!({"email_token": tok, "identity_evidence": evidence})),
            )
            .await;
        assert_eq!(r.status, StatusCode::BAD_REQUEST, "{}", r.body);
        assert_eq!(r.body["error"]["code"], "invalid_request");
    }
    assert_eq!(app.verifier.calls(), 0);
    assert_eq!(app.count("parental_consents").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_malformed_verifier_result_records_no_consent(pool: PgPool) {
    let app = app(pool).await;
    let (rid, _claim, tok) = app.open_consent("parent@example.com").await;
    app.verifier.set_malformed(true);
    let r = app.give_consent(&rid, &tok).await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE, "{}", r.body);
    assert_eq!(app.count("parental_consents").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn one_parent_email_can_have_only_a_few_requests_open(pool: PgPool) {
    let app = app(pool).await;
    for _ in 0..pet_accounts::MAX_OPEN_CONSENT_REQUESTS_PER_PARENT {
        app.open_consent("parent@example.com").await;
    }
    let sent = app.mailer.sent().len();
    let over = app
        .call(
            Method::POST,
            "/v1/parental-consent/requests",
            None,
            Some(json!({"parent_email": "Parent@Example.com"})),
        )
        .await;
    assert_eq!(over.status, StatusCode::TOO_MANY_REQUESTS, "{}", over.body);
    assert_eq!(over.body["error"]["code"], "too_many_consent_requests");
    assert_eq!(app.mailer.sent().len(), sent, "no extra email went out");
    // Another parent is unaffected, and once the old requests expire the cap frees up.
    app.open_consent("other@example.com").await;
    app.clock.advance(CONSENT_TTL + Duration::seconds(1));
    app.open_consent("parent@example.com").await;
}
