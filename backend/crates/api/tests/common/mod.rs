//! Test harness: the real router and accounts service on a fresh Postgres database per test
//! (`#[sqlx::test]`, which fails the test when DATABASE_URL is unreachable), with fakes for the
//! outside world and a clock the test moves by hand.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use pet_accounts::clock::Clock;
use pet_accounts::ports::{ConsentMailer, NoConsentMailer, NoParentVerifier, ParentVerifier};
use pet_accounts::testing::{
    AcceptingParentVerifier, FakeClock, MemoryCache, RecordingMailer, TEST_PARENT_EVIDENCE,
};
use pet_accounts::{Accounts, AccountsConfig, MinorSignups, Ports};
use pet_api::{AppState, account_data_sources, router};
use pet_family::{Family, FamilyConfig};
use pet_studio::testing::{FakeArtGenerator, FakeLikeness, FakePlans, MemoryMedia, MemoryQueue};
use pet_studio::{Studio, StudioConfig, StudioPorts};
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
    /// The studio's photo size limit (default MAX_PHOTO_BYTES).
    pub max_photo_bytes: usize,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            minor_signups: MinorSignups::Enabled,
            verifier: true,
            mailer: true,
            max_concurrent_password_checks: 4,
            max_photo_bytes: MAX_PHOTO_BYTES,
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
    /// Private media storage, shared by the studio and the accounts module's object store, so
    /// account deletion is proved against the same objects the studio wrote.
    pub objects: Arc<MemoryMedia>,
    pub cache: Arc<MemoryCache>,
    pub studio: Arc<Studio>,
    pub family: Arc<Family>,
    pub queue: Arc<MemoryQueue>,
    pub generator: Arc<FakeArtGenerator>,
    pub likeness: Arc<FakeLikeness>,
    pub plans: Arc<FakePlans>,
}

pub const MAX_PHOTO_BYTES: usize = 4096;
pub const MAX_PHOTOS_PER_PET: i64 = 3;
pub const MAX_PETS_PAINTED: i64 = 4;
pub const TWEAK_REPAINTS: i64 = 2;
pub const REPAINTS_PER_30_DAYS: i64 = 2;
pub const MAX_ATTEMPTS: i32 = 2;
pub const SIGNED_URL_TTL: Duration = Duration::minutes(10);

/// The studio limits the tests run with (small, so limits are cheap to reach). Test values,
/// not AV decisions; production reads its own from the environment.
pub fn studio_config() -> StudioConfig {
    StudioConfig {
        max_photo_bytes: MAX_PHOTO_BYTES,
        max_photos_per_pet: MAX_PHOTOS_PER_PET,
        max_pets_painted: MAX_PETS_PAINTED,
        tweak_repaints_included: TWEAK_REPAINTS,
        repaint_plans: vec!["family".into(), "forever_smart".into()],
        repaints_per_30_days: REPAINTS_PER_30_DAYS,
        max_generation_attempts: MAX_ATTEMPTS,
        signed_url_ttl: SIGNED_URL_TTL,
        export_link_ttl: Duration::hours(24),
    }
}

/// Shorter than a session, so a test can outlive an invite and still be signed in.
pub const INVITE_TTL: Duration = Duration::hours(6);
pub const CARE_LINES_PER_DAY: i64 = 4;
pub const FEED_LINES: i64 = 3;

/// The family settings the tests run with: 3 people on Family, so a full circle is cheap to reach.
/// Test values, not AV decisions.
pub fn family_config() -> FamilyConfig {
    FamilyConfig {
        circle_sizes: vec![("family".into(), 3)],
        invite_ttl: INVITE_TTL,
        care_lines_per_day: CARE_LINES_PER_DAY,
        feed_lines: FEED_LINES,
    }
}

/// The accounts settings the tests run with.
pub fn accounts_config(opts: Options) -> AccountsConfig {
    AccountsConfig {
        session_ttl: SESSION_TTL,
        consent_request_ttl: CONSENT_TTL,
        minor_signups: opts.minor_signups,
        max_failed_logins: MAX_FAILED,
        lockout: LOCKOUT,
        max_concurrent_password_checks: opts.max_concurrent_password_checks,
        password_check_wait: std::time::Duration::from_secs(2),
    }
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
    let objects = Arc::new(MemoryMedia::default());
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
    let config = accounts_config(opts);
    let ports = Ports {
        parent_verifier,
        consent_mailer,
        objects: objects.clone(),
        cache: cache.clone(),
    };
    let studio_config = StudioConfig {
        max_photo_bytes: opts.max_photo_bytes,
        ..studio_config()
    };
    let accounts = Accounts::new(
        pool.clone(),
        config,
        clock.clone(),
        ports,
        account_data_sources(objects.clone(), studio_config.export_link_ttl),
    )
    .await
    .expect("accounts service");
    let accounts = Arc::new(accounts);
    let queue = Arc::new(MemoryQueue::default());
    let generator = Arc::new(FakeArtGenerator::default());
    let likeness = Arc::new(FakeLikeness::default());
    let plans = Arc::new(FakePlans::default());
    let studio = Arc::new(Studio::new(
        pool.clone(),
        studio_config,
        clock.clone(),
        StudioPorts {
            media: objects.clone(),
            queue: queue.clone(),
            generator: generator.clone(),
            likeness: likeness.clone(),
            plans: plans.clone(),
        },
    ));
    let family = Arc::new(Family::new(
        pool.clone(),
        family_config(),
        clock.clone(),
        plans.clone(),
    ));
    TestApp {
        router: router(AppState {
            accounts: accounts.clone(),
            studio: studio.clone(),
            family: family.clone(),
        }),
        family,
        accounts,
        pool,
        clock,
        mailer,
        verifier,
        objects,
        cache,
        studio,
        queue,
        generator,
        likeness,
        plans,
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

    /// Sends a raw body (an image upload) with a Content-Type.
    pub async fn upload(
        &self,
        method: Method,
        uri: &str,
        token: Option<&str>,
        content_type: &str,
        bytes: Vec<u8>,
    ) -> Reply {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, content_type);
        if let Some(t) = token {
            req = req.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        self.send(req.body(Body::from(bytes)).expect("request"))
            .await
    }

    /// Uploads a JPEG photo of `pet` and returns its id.
    pub async fn upload_photo(&self, token: &str, pet: &str, fill: u8) -> String {
        let r = self
            .upload(
                Method::POST,
                &format!("/v1/studio/pets/{pet}/photos?mode=home"),
                Some(token),
                "image/jpeg",
                pet_studio::testing::jpeg_bytes(fill),
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
        r.body["photo_id"].as_str().expect("photo id").to_owned()
    }

    /// Starts the first painting of `pet` from `photo` and returns the job id.
    pub async fn start_painting(&self, token: &str, pet: &str, photo: &str, mode: &str) -> String {
        let r = self
            .call(
                Method::POST,
                &format!("/v1/studio/pets/{pet}/paintings"),
                Some(token),
                Some(json!({"photo_id": photo, "mode": mode, "species": "dog", "size": "small"})),
            )
            .await;
        assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.body);
        r.body["job_id"].as_str().expect("job id").to_owned()
    }

    /// Runs every queued job through the worker (the fake queue stands in for SQS).
    pub async fn run_jobs(&self) -> Vec<pet_studio::worker::JobOutcome> {
        let mut out = Vec::new();
        for id in self.queue.drain() {
            out.push(self.studio.run_job(id).await.expect("worker"));
        }
        out
    }

    /// A finished first painting for a new pet: (pet_id, photo_id, job_id).
    pub async fn painted(&self, token: &str, mode: &str) -> (String, String, String) {
        let pet = uuid::Uuid::new_v4().to_string();
        let photo = self.upload_photo(token, &pet, 1).await;
        let job = self.start_painting(token, &pet, &photo, mode).await;
        self.run_jobs().await;
        (pet, photo, job)
    }

    /// Opens a family circle for `pet`, in Home mode, as `name`.
    pub async fn open_circle(&self, token: &str, pet: &str, name: &str) -> Reply {
        self.call(
            Method::POST,
            "/v1/family/circles",
            Some(token),
            Some(json!({"pet_id": pet, "mode": "home", "display_name": name})),
        )
        .await
    }

    /// The owner makes an invite.
    pub async fn invite(&self, owner: &str, circle: &str) -> Reply {
        let uri = format!("/v1/family/circles/{circle}/invites");
        self.call(Method::POST, &uri, Some(owner), None).await
    }

    /// Someone says yes to an invite, as `name`.
    pub async fn accept(&self, token: &str, code: &str, name: &str) -> Reply {
        self.call(
            Method::POST,
            "/v1/family/invites/accept",
            Some(token),
            Some(json!({"code": code, "display_name": name})),
        )
        .await
    }

    /// The owner says yes to whoever answered.
    pub async fn approve(&self, owner: &str, invite_id: &str) -> Reply {
        let uri = format!("/v1/family/invites/{invite_id}/approve");
        self.call(Method::POST, &uri, Some(owner), None).await
    }

    /// The whole way in, both sides saying yes. Returns the member id.
    pub async fn join(&self, owner: &str, circle: &str, token: &str, name: &str) -> String {
        let invite = self.invite(owner, circle).await;
        assert_eq!(invite.status, StatusCode::CREATED, "{}", invite.body);
        let code = invite.body["code"].as_str().expect("code");
        let yes = self.accept(token, code, name).await;
        assert_eq!(yes.status, StatusCode::ACCEPTED, "{}", yes.body);
        let done = self
            .approve(owner, yes.body["invite_id"].as_str().expect("invite id"))
            .await;
        assert_eq!(done.status, StatusCode::CREATED, "{}", done.body);
        done.body["member_id"]
            .as_str()
            .expect("member id")
            .to_owned()
    }

    /// Gives an account the artist role, as AV would by hand (there is no API for it).
    pub async fn make_artist(&self, account_id: &str) {
        let id: uuid::Uuid = account_id.parse().expect("uuid");
        sqlx::query("INSERT INTO studio_artists (account_id, granted_at) VALUES ($1, $2)")
            .bind(id)
            .bind(self.clock.now())
            .execute(&self.pool)
            .await
            .expect("grant artist role");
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
