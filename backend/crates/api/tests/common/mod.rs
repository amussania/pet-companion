//! Test harness: the real router and accounts service on a fresh Postgres database per test
//! (`#[sqlx::test]`, which fails the test when DATABASE_URL is unreachable), with fakes for the
//! outside world and a clock the test moves by hand.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use pet_accounts::ports::{ConsentMailer, NoConsentMailer, NoParentVerifier, ParentVerifier};
use pet_accounts::testing::{
    AcceptingParentVerifier, FakeClock, MemoryCache, MemoryObjectStore, RecordingMailer,
    TEST_PARENT_EVIDENCE,
};
use pet_accounts::{Accounts, AccountsConfig, MinorSignups, Ports};
use pet_api::{AppState, account_data_sources, router};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use tower::ServiceExt;

/// 12:00 IST on 21 December 2026.
pub const START: OffsetDateTime = datetime!(2026-12-21 06:30 UTC);
pub const PASSWORD: &str = "a long enough passphrase";
pub const ADULT_BIRTH: &str = "1990-05-17";
/// 16 years old on START.
pub const MINOR_BIRTH: &str = "2010-03-02";
pub const SESSION_TTL: Duration = Duration::hours(24);
pub const CONSENT_TTL: Duration = Duration::hours(72);
pub const MAX_FAILED: i32 = 3;
pub const LOCKOUT: Duration = Duration::minutes(15);

#[derive(Clone, Copy)]
pub struct Options {
    pub minor_signups: MinorSignups,
    /// false: the production `NoParentVerifier`.
    pub verifier: bool,
    /// false: the production `NoConsentMailer`.
    pub mailer: bool,
    /// Argon2 checks allowed at once (the default here is 4).
    pub max_concurrent_password_checks: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            minor_signups: MinorSignups::Enabled,
            verifier: true,
            mailer: true,
            max_concurrent_password_checks: 4,
        }
    }
}

pub struct TestApp {
    pub router: Router,
    pub accounts: Arc<Accounts>,
    pub pool: PgPool,
    pub clock: Arc<FakeClock>,
    pub mailer: Arc<RecordingMailer>,
    pub verifier: Arc<AcceptingParentVerifier>,
    pub objects: Arc<MemoryObjectStore>,
    pub cache: Arc<MemoryCache>,
}

pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

pub async fn app(pool: PgPool) -> TestApp {
    app_with(pool, Options::default()).await
}

pub async fn app_with(pool: PgPool, opts: Options) -> TestApp {
    let clock = Arc::new(FakeClock::at(START));
    let mailer = Arc::new(RecordingMailer::default());
    let objects = Arc::new(MemoryObjectStore::default());
    let cache = Arc::new(MemoryCache::default());
    let verifier = Arc::new(AcceptingParentVerifier::default());
    let parent_verifier: Arc<dyn ParentVerifier> = if opts.verifier {
        verifier.clone()
    } else {
        Arc::new(NoParentVerifier)
    };
    let consent_mailer: Arc<dyn ConsentMailer> = if opts.mailer {
        mailer.clone()
    } else {
        Arc::new(NoConsentMailer)
    };
    let config = AccountsConfig {
        session_ttl: SESSION_TTL,
        consent_request_ttl: CONSENT_TTL,
        minor_signups: opts.minor_signups,
        max_failed_logins: MAX_FAILED,
        lockout: LOCKOUT,
        max_concurrent_password_checks: opts.max_concurrent_password_checks,
        password_check_wait: std::time::Duration::from_secs(2),
    };
    let ports = Ports {
        parent_verifier,
        consent_mailer,
        objects: objects.clone(),
        cache: cache.clone(),
    };
    let accounts = Accounts::new(
        pool.clone(),
        config,
        clock.clone(),
        ports,
        account_data_sources(),
    )
    .await
    .expect("accounts service");
    let accounts = Arc::new(accounts);
    TestApp {
        router: router(AppState {
            accounts: accounts.clone(),
        }),
        accounts,
        pool,
        clock,
        mailer,
        verifier,
        objects,
        cache,
    }
}

impl TestApp {
    pub async fn call(
        &self,
        method: Method,
        uri: &str,
        token: Option<&str>,
        body: Option<Value>,
    ) -> Reply {
        let mut req = Request::builder().method(method).uri(uri);
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string())),
            None => req.body(Body::empty()),
        }
        .expect("request");
        self.send(req).await
    }

    pub async fn send(&self, req: Request<Body>) -> Reply {
        let res = self
            .router
            .clone()
            .oneshot(req)
            .await
            .expect("router never fails");
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.expect("body").to_bytes();
        let body = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes).expect("JSON body")
        };
        Reply {
            status,
            headers,
            body,
        }
    }

    pub async fn sign_up_adult(&self, email: &str) -> (String, String) {
        let r = self
            .call(
                Method::POST,
                "/v1/accounts",
                None,
                Some(json!({"email": email, "password": PASSWORD, "birth_date": ADULT_BIRTH})),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
        (
            r.body["account_id"].as_str().expect("id").to_owned(),
            r.body["token"].as_str().expect("token").to_owned(),
        )
    }

    /// Opens a consent request; returns (request_id, claim_secret, email_token).
    pub async fn open_consent(&self, parent_email: &str) -> (String, String, String) {
        let r = self
            .call(
                Method::POST,
                "/v1/parental-consent/requests",
                None,
                Some(json!({"parent_email": parent_email})),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
        let invite = self.mailer.sent().pop().expect("an invite was sent");
        (
            r.body["request_id"].as_str().expect("id").to_owned(),
            r.body["claim_secret"].as_str().expect("secret").to_owned(),
            invite.email_token,
        )
    }

    pub async fn give_consent(&self, request_id: &str, email_token: &str) -> Reply {
        self.call(
            Method::POST,
            &format!("/v1/parental-consent/{request_id}/consent"),
            None,
            Some(json!({"email_token": email_token, "identity_evidence": TEST_PARENT_EVIDENCE})),
        )
        .await
    }

    pub async fn sign_up_minor(&self, email: &str, request_id: &str, claim_secret: &str) -> Reply {
        self.call(
            Method::POST,
            "/v1/accounts",
            None,
            Some(json!({
                "email": email, "password": PASSWORD, "birth_date": MINOR_BIRTH,
                "parental_consent": {"request_id": request_id, "claim_secret": claim_secret}
            })),
        )
        .await
    }

    /// A minor account with verified consent; returns (account_id, token).
    pub async fn minor_with_consent(&self, email: &str, parent: &str) -> (String, String) {
        let (rid, claim, tok) = self.open_consent(parent).await;
        let given = self.give_consent(&rid, &tok).await;
        assert_eq!(given.status, StatusCode::CREATED, "{}", given.body);
        let r = self.sign_up_minor(email, &rid, &claim).await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
        (
            r.body["account_id"].as_str().expect("id").to_owned(),
            r.body["token"].as_str().expect("token").to_owned(),
        )
    }

    pub async fn count(&self, table: &str) -> i64 {
        // Table names come from the tests themselves, never from input.
        sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT count(*) FROM {table}")))
            .fetch_one(&self.pool)
            .await
            .expect("count")
    }

    /// Rows in every table of the live schema (read from the catalogue, so a table added later is
    /// included automatically), for "nothing was stored" checks.
    pub async fn all_counts(&self) -> Vec<(String, i64)> {
        let tables: Vec<String> = sqlx::query_scalar(
            "SELECT table_name::text FROM information_schema.tables \
             WHERE table_schema = 'public' AND table_type = 'BASE TABLE' AND table_name <> '_sqlx_migrations' ORDER BY 1",
        )
        .fetch_all(&self.pool)
        .await
        .expect("list tables");
        let mut out = Vec::new();
        for t in tables {
            let n = self.count(&format!("\"{t}\"")).await;
            out.push((t, n));
        }
        out
    }
}
