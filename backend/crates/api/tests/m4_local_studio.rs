//! Local mode for the M4 phone run (F-03): the real router, disk store, in-process queue and
//! worker, from photo to painting. Only the art generator is a fake (or, in one test, a file on disk);
//! nothing here reaches the network. Production's refusing ports are covered in `f03_coat_and_tweak.rs` and `local.rs`.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use common::*;
use http_body_util::BodyExt;
use pet_accounts::{Accounts, Ports};
use pet_api::local::{self, choose_storage};
use pet_api::{AppState, account_data_sources, router_with_local_media};
use pet_studio::ports::{ArtGenerator, GenError};
use pet_studio::testing::{FakeBehaviour, jpeg_bytes, png_bytes};
use pet_studio::{Studio, StudioPorts};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;
use tower::ServiceExt;
use uuid::Uuid;

const PUBLIC: &str = "https://pet.example";

/// The service wired as `main` wires it in local mode, with its worker running.
struct LocalApp {
    app: TestApp,
    dir: PathBuf,
    worker: JoinHandle<()>,
}

impl Drop for LocalApp {
    fn drop(&mut self) {
        self.worker.abort();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn local_app(pool: PgPool) -> LocalApp {
    local_app_with(pool, None).await
}

/// `generator` replaces the fake one.
async fn local_app_with(pool: PgPool, generator: Option<Arc<dyn ArtGenerator>>) -> LocalApp {
    let base = app(pool.clone()).await;
    let dir = std::env::temp_dir().join(format!("pet-local-studio-{}", Uuid::new_v4()));
    let path = dir.to_str().expect("path").to_owned();
    let get = |name: &str| match name {
        local::MEDIA_DIR_VAR => Some(path.clone()),
        local::PUBLIC_URL_VAR => Some(PUBLIC.to_owned()),
        _ => None,
    };
    let storage = choose_storage(get, base.clock.clone()).expect("local ports");
    let on = storage.local.expect("local mode");
    let ports = Ports {
        parent_verifier: base.verifier.clone(),
        consent_mailer: base.mailer.clone(),
        objects: storage.objects,
        cache: base.cache.clone(),
    };
    let accounts = Accounts::new(
        pool.clone(),
        accounts_config(Options::default()),
        base.clock.clone(),
        ports,
        account_data_sources(storage.media.clone(), studio_config().export_link_ttl),
    )
    .await
    .expect("accounts");
    let accounts = Arc::new(accounts);
    let studio = Arc::new(Studio::new(
        pool,
        studio_config(),
        base.clock.clone(),
        StudioPorts {
            media: storage.media,
            queue: storage.queue,
            generator: generator.unwrap_or_else(|| base.generator.clone()),
            likeness: base.likeness.clone(),
            plans: base.plans.clone(),
        },
    ));
    let retry = Duration::from_millis(50);
    let worker = tokio::spawn(local::paint_jobs(studio.clone(), on.jobs, retry));
    let state = AppState {
        accounts: accounts.clone(),
        studio: studio.clone(),
    };
    LocalApp {
        app: TestApp {
            router: router_with_local_media(state, Some(on.media)),
            accounts,
            studio,
            ..base
        },
        dir,
        worker,
    }
}

/// Asks for a path without a session, as the phone does for a signed link, and keeps raw bytes.
async fn fetch(router: &Router, method: Method, path: &str) -> (StatusCode, HeaderMap, Vec<u8>) {
    let req = Request::builder().method(method).uri(path);
    let req = req.body(Body::empty()).expect("request");
    let res = router.clone().oneshot(req).await.expect("answer");
    let (status, headers) = (res.status(), res.headers().clone());
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    (status, headers, bytes.to_vec())
}

/// Polls the job, as the app does, until its status is `want`.
async fn job_when(app: &TestApp, token: &str, job: &str, want: &str) -> Value {
    let uri = format!("/v1/studio/jobs/{job}");
    let poll = async {
        loop {
            let r = app.call(Method::GET, &uri, Some(token), None).await;
            assert_eq!(r.status, StatusCode::OK, "{}", r.body);
            if r.body["status"] == want {
                return r.body;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(20), poll)
        .await
        .unwrap_or_else(|_| panic!("the job never became {want}"))
}

fn path_of(link: &Value) -> String {
    let link = link.as_str().expect("a link");
    link.strip_prefix(PUBLIC)
        .expect("on the public address")
        .to_owned()
}

fn assert_security_headers(headers: &HeaderMap) {
    for (name, want) in [
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (header::X_FRAME_OPTIONS, "DENY"),
    ] {
        assert_eq!(headers.get(&name).expect("header"), want, "{name}");
    }
    assert!(headers.contains_key(header::CONTENT_SECURITY_POLICY));
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_photo_becomes_a_painting_the_phone_can_download(pool: PgPool) {
    let l = local_app(pool).await;
    let (account, token) = l.app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = l.app.upload_photo(&token, &pet, 5).await;
    let job = l.app.start_painting(&token, &pet, &photo, "home").await;
    let done = job_when(&l.app, &token, &job, "done").await;
    assert_eq!(l.app.generator.calls()[0].photo.bytes, jpeg_bytes(5));

    let path = path_of(&done["art_url"]);
    let (status, headers, bytes) = fetch(&l.app.router, Method::GET, &path).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(bytes, png_bytes(1), "the fake generator's first painting");
    assert_security_headers(&headers);

    // The export's links open too, and deleting the account removes every file.
    let export = l
        .app
        .call(Method::GET, "/v1/account/export", Some(&token), None)
        .await;
    let photo_link = &export.body["data"]["pet_studio"]["photos"][0]["download_link"];
    let (status, _, bytes) = fetch(&l.app.router, Method::GET, &path_of(photo_link)).await;
    assert_eq!((status, bytes), (StatusCode::OK, jpeg_bytes(5)));
    let files = l.dir.join("accounts").join(&account);
    assert!(files.is_dir());
    let body = Some(json!({"password": PASSWORD}));
    let gone = l
        .app
        .call(Method::DELETE, "/v1/account", Some(&token), body)
        .await;
    assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);
    assert!(
        !files.exists(),
        "photos and paintings went with the account"
    );
    let (status, ..) = fetch(&l.app.router, Method::GET, &path).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn an_art_file_becomes_the_painting_with_the_owners_size(pool: PgPool) {
    let file = std::env::temp_dir().join(format!("pet-art-{}.jpg", Uuid::new_v4()));
    std::fs::write(&file, jpeg_bytes(9)).expect("write");
    let get =
        |name: &str| (name == local::ART_FILE_VAR).then(|| file.to_str().expect("path").to_owned());
    let Ok(chosen) = local::choose_generator(get, true) else {
        panic!("the art file is accepted without a key");
    };
    let l = local_app_with(pool, Some(chosen.into_port())).await;
    let (_, token) = l.app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = l.app.upload_photo(&token, &pet, 5).await;
    let job = l.app.start_painting(&token, &pet, &photo, "home").await;
    let done = job_when(&l.app, &token, &job, "done").await;
    assert_eq!(done["template"], "dog_small", "the owner said small");

    let (status, headers, bytes) =
        fetch(&l.app.router, Method::GET, &path_of(&done["art_url"])).await;
    let _ = std::fs::remove_file(&file);
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CONTENT_TYPE], "image/jpeg");
    assert_eq!(bytes, jpeg_bytes(9), "the file, not the uploaded photo");
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_link_that_does_not_work_says_only_not_found(pool: PgPool) {
    let l = local_app(pool.clone()).await;
    let (_, token) = l.app.sign_up_adult("owner@example.com").await;
    let photo = l
        .app
        .upload_photo(&token, &Uuid::new_v4().to_string(), 1)
        .await;
    let uri = format!("/v1/studio/photos/{photo}");
    let view = l.app.call(Method::GET, &uri, Some(&token), None).await;
    let path = path_of(&view.body["url"]);
    let router = &l.app.router;
    assert_eq!(
        fetch(router, Method::GET, &path).await.0,
        StatusCode::OK,
        "fresh"
    );
    let (_, _, no_route) = fetch(router, Method::GET, "/v1/no-such-route").await;

    l.app.clock.advance(SIGNED_URL_TTL);
    let off = app(pool).await;
    for (router, method, path) in [
        (router, Method::GET, path.as_str()),
        (router, Method::GET, "/v1/local/media/unknown"),
        (router, Method::GET, "/v1/local/media/a/b"),
        (router, Method::POST, path.as_str()),
        // Local mode off: the route does not exist.
        (&off.router, Method::GET, path.as_str()),
    ] {
        let (status, headers, body) = fetch(router, method.clone(), path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{method} {path}");
        assert_eq!(body, no_route, "the same answer as any unknown address");
        assert_security_headers(&headers);
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_failed_painting_keeps_a_fixed_code_and_can_be_tried_again(pool: PgPool) {
    let l = local_app(pool).await;
    let (_, token) = l.app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = l.app.upload_photo(&token, &pet, 1).await;
    l.app
        .generator
        .set(FakeBehaviour::Fail(GenError::Unavailable));
    let job = l.app.start_painting(&token, &pet, &photo, "forever").await;
    let failed = job_when(&l.app, &token, &job, "failed").await;
    assert_eq!(failed["failure_code"], "generator_unavailable");
    assert_eq!(failed["can_retry"], true);

    l.app.generator.set(FakeBehaviour::Paint(None));
    let uri = format!("/v1/studio/jobs/{job}/retry");
    let r = l.app.call(Method::POST, &uri, Some(&token), None).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.body);
    job_when(&l.app, &token, &job, "done").await;
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_worker_tries_the_same_job_again_after_the_database_was_away(pool: PgPool) {
    let app = app(pool.clone()).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = app.upload_photo(&token, &pet, 1).await;
    let job = app.start_painting(&token, &pet, &photo, "home").await;
    let rename = |sql: &'static str| sqlx::query(sql).execute(&pool);
    rename("ALTER TABLE art_jobs RENAME TO art_jobs_away")
        .await
        .expect("away");

    // The id is sent once only, while the worker cannot reach the table.
    let (sender, jobs) = tokio::sync::mpsc::unbounded_channel();
    sender.send(app.queue.drain()[0]).expect("send");
    let retry = Duration::from_millis(20);
    let worker = tokio::spawn(local::paint_jobs(app.studio.clone(), jobs, retry));
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(
        app.generator.calls().is_empty(),
        "nothing painted meanwhile"
    );
    rename("ALTER TABLE art_jobs_away RENAME TO art_jobs")
        .await
        .expect("back");
    job_when(&app, &token, &job, "done").await;

    drop(sender);
    worker.await.expect("the worker ends when its queue closes");
}

/// Collects log lines.
#[derive(Clone, Default)]
struct Lines(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("log").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn link_tokens_never_reach_the_log(pool: PgPool) {
    let l = local_app(pool).await;
    let (_, token) = l.app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = l.app.upload_photo(&token, &pet, 1).await;
    let lines = Lines::default();
    let sink = lines.clone();
    let log = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || sink.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(log);

    let uri = format!("/v1/studio/photos/{photo}");
    let view = l.app.call(Method::GET, &uri, Some(&token), None).await;
    let path = path_of(&view.body["url"]);
    let secret = path.rsplit('/').next().expect("token");
    for (method, path) in [
        (Method::GET, path.clone()),
        (Method::POST, path.clone()),
        (Method::GET, format!("{path}/more")),
        (Method::GET, format!("{path}/")),
    ] {
        fetch(&l.app.router, method, &path).await;
    }
    let text = String::from_utf8(lines.0.lock().expect("log").clone()).expect("utf-8");
    assert!(text.contains(&uri), "other requests are logged: {text}");
    assert!(!text.contains(secret), "a link token was logged");
}
