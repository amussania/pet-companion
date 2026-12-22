//! F-03: coat from a photo, and the "does this look like them?" tweak step.
//!
//! Upload validation (size, type from magic bytes), private photos behind signed links, the art
//! job lifecycle on the (fake) queue and worker, template matching, failure and retry, the tweak
//! step (adjustments always free, repaints counted against config limits), deleting photos and
//! paintings, fail-closed production ports, and grief-safe copy. The art generator is a fake:
//! nothing here reaches the network, AWS or Gemini.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use pet_studio::ports::{
    GenError, NoBillingYet, NoJobQueueYet, NoLikenessPaymentsYet, NoMediaStoreYet,
};
use pet_studio::testing::{FakeBehaviour, MemoryMedia, jpeg_bytes, png_bytes};
use pet_studio::worker::JobOutcome;
use pet_studio::{Studio, StudioError, StudioPorts};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::sync::Arc;
use time::Duration;
use uuid::Uuid;

fn photos_uri(pet: &str, mode: &str) -> String {
    format!("/v1/studio/pets/{pet}/photos?mode={mode}")
}

async fn job(app: &TestApp, token: &str, job: &str) -> Value {
    let r = app
        .call(
            Method::GET,
            &format!("/v1/studio/jobs/{job}"),
            Some(token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.body
}

async fn answer(app: &TestApp, token: &str, job: &str, body: Value) -> (StatusCode, Value) {
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{job}/answer"),
            Some(token),
            Some(body),
        )
        .await;
    (r.status, r.body)
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn uploads_are_checked_from_the_bytes_and_refusals_store_nothing(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let uri = photos_uri(&pet, "home");

    let mut too_big = jpeg_bytes(1);
    too_big.resize(MAX_PHOTO_BYTES + 1, 0);
    let cases: Vec<(&str, Vec<u8>, StatusCode, &str)> = vec![
        (
            "image/jpeg",
            too_big,
            StatusCode::PAYLOAD_TOO_LARGE,
            "photo_too_large",
        ),
        (
            "image/jpeg",
            Vec::new(),
            StatusCode::PAYLOAD_TOO_LARGE,
            "photo_too_large",
        ),
        (
            "image/gif",
            b"GIF89a-not-allowed".to_vec(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "photo_type",
        ),
        (
            "image/png",
            b"<html><script>x</script></html>".to_vec(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "photo_type",
        ),
        // A real PNG declared as JPEG: the bytes and the label disagree.
        (
            "image/jpeg",
            png_bytes(1),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "photo_type",
        ),
        (
            "text/plain",
            jpeg_bytes(1),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "photo_type",
        ),
    ];
    for (ct, bytes, status, code) in cases {
        let r = app
            .upload(Method::POST, &uri, Some(&token), ct, bytes)
            .await;
        assert_eq!(r.status, status, "{ct}: {}", r.body);
        assert_eq!(r.body["error"]["code"], code);
        assert!(
            r.body["error"]["message"]
                .as_str()
                .is_some_and(|m| !m.is_empty())
        );
    }
    assert_eq!(app.count("photos").await, 0);
    assert!(
        app.objects.all_keys().is_empty(),
        "nothing stored for a refused upload"
    );

    let r = app
        .upload(Method::POST, &uri, None, "image/jpeg", jpeg_bytes(1))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    let r = app
        .upload(
            Method::POST,
            &photos_uri(&pet, "sad"),
            Some(&token),
            "image/jpeg",
            jpeg_bytes(1),
        )
        .await;
    assert_eq!(
        r.status,
        StatusCode::BAD_REQUEST,
        "mode must be home or forever"
    );
    assert_eq!(app.count("photos").await, 0);
    let r = app
        .call(
            Method::GET,
            "/v1/studio/photos/not-a-uuid",
            Some(&token),
            None,
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"]["code"].as_str()),
        (StatusCode::NOT_FOUND, Some("not_found"))
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_photo_is_stored_privately_and_the_reply_says_who_will_see_it(pool: PgPool) {
    let app = app(pool).await;
    let (account, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();

    let home = app
        .upload(
            Method::POST,
            &photos_uri(&pet, "home"),
            Some(&token),
            "image/png",
            png_bytes(3),
        )
        .await;
    assert_eq!(home.status, StatusCode::CREATED, "{}", home.body);
    assert_eq!(home.body["content_type"], "image/png");
    let forever = app
        .upload(
            Method::POST,
            &photos_uri(&pet, "forever"),
            Some(&token),
            "image/webp",
            b"RIFF\0\0\0\0WEBPVP8 data".to_vec(),
        )
        .await;
    assert_eq!(forever.status, StatusCode::CREATED, "{}", forever.body);
    let (h, f) = (
        home.body["privacy"].as_str().expect("privacy"),
        forever.body["privacy"].as_str().expect("privacy"),
    );
    assert_ne!(h, f, "Forever mode has its own, gentler wording");
    for text in [h, f] {
        assert!(
            text.contains("artist"),
            "says plainly who may see the photos: {text}"
        );
        assert!(text.contains("never made public"));
        assert!(
            text.contains("AI art service"),
            "says the painting is made by an AI service: {text}"
        );
        assert!(
            !text.to_lowercase().contains("only you can see"),
            "never claims only the owner sees them"
        );
    }
    // The body carries no key or link: the photo is reached only through a signed link.
    assert!(home.body.get("url").is_none() && home.body.get("object_key").is_none());

    let photo = home.body["photo_id"].as_str().expect("id");
    let keys = app.objects.objects_of(account.parse().expect("uuid"));
    assert_eq!(keys.len(), 2);
    assert!(
        keys.iter()
            .all(|k| k.starts_with(&format!("accounts/{account}/studio/photos/")))
    );

    let view = app
        .call(
            Method::GET,
            &format!("/v1/studio/photos/{photo}"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(view.status, StatusCode::OK, "{}", view.body);
    assert_eq!(
        view.body["url_expires_in_seconds"],
        SIGNED_URL_TTL.whole_seconds()
    );
    let url = view.body["url"].as_str().expect("signed link");
    let key = MemoryMedia::key_of_link(url).expect("fake link");
    assert_eq!(app.objects.bytes_at(&key), Some(png_bytes(3)));

    // Someone else cannot see or delete it, and cannot tell that it exists.
    let (_, other) = app.sign_up_adult("other@example.com").await;
    for method in [Method::GET, Method::DELETE] {
        let r = app
            .call(
                method,
                &format!("/v1/studio/photos/{photo}"),
                Some(&other),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::NOT_FOUND);
    }

    let gone = app
        .call(
            Method::DELETE,
            &format!("/v1/studio/photos/{photo}"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    assert_eq!(
        app.objects.bytes_at(&key),
        None,
        "the file goes with the row"
    );
    assert_eq!(app.count("photos").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_pet_keeps_at_most_the_configured_number_of_photos(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    for i in 0..MAX_PHOTOS_PER_PET {
        app.upload_photo(&token, &pet, u8::try_from(i).expect("small"))
            .await;
    }
    let r = app
        .upload(
            Method::POST,
            &photos_uri(&pet, "home"),
            Some(&token),
            "image/jpeg",
            jpeg_bytes(9),
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["error"]["code"], "too_many_photos");
    // Another pet has its own allowance.
    app.upload_photo(&token, &Uuid::new_v4().to_string(), 1)
        .await;
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_painting_runs_as_a_job_and_the_owner_is_asked_if_it_looks_like_them(pool: PgPool) {
    let app = app(pool).await;
    let (account, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = app.upload_photo(&token, &pet, 5).await;
    let job_id = app.start_painting(&token, &pet, &photo, "home").await;

    // The request returned at once; the job waits on the queue.
    assert_eq!(app.queue.pending().len(), 1);
    let queued = job(&app, &token, &job_id).await;
    assert_eq!(queued["status"], "queued");
    assert_eq!(queued["kind"], "first_painting");
    assert!(queued["art_url"].is_null());
    assert!(queued["fixes"].is_null());
    assert!(
        queued["message"]
            .as_str()
            .is_some_and(|m| m.contains("{pet_name}"))
    );

    assert_eq!(app.run_jobs().await, [JobOutcome::Done]);
    let calls = app.generator.calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(
        calls[0].photo.bytes,
        jpeg_bytes(5),
        "the generator got the owner's photo"
    );
    assert!(calls[0].reference_art.is_none());

    let done = job(&app, &token, &job_id).await;
    assert_eq!(done["status"], "done");
    assert_eq!(
        done["template"], "dog_small",
        "small dog from the owner's answers"
    );
    assert_eq!(done["template_source"], "owner_hints");
    let art = done["art_url"].as_str().expect("signed link");
    let key = MemoryMedia::key_of_link(art).expect("fake link");
    assert!(key.starts_with(&format!("accounts/{account}/studio/art/")));
    assert_eq!(done["message"], "Does this look like {pet_name}?");
    assert!(done["fixes"].as_str().is_some_and(|f| f.contains("always")));

    // A queue message delivered twice changes nothing.
    assert_eq!(
        app.studio
            .run_job(job_id.parse().expect("uuid"))
            .await
            .expect("worker"),
        JobOutcome::Skipped
    );
    assert_eq!(app.generator.calls().len(), 1);

    // One first painting per pet.
    let again = app
        .call(
            Method::POST,
            &format!("/v1/studio/pets/{pet}/paintings"),
            Some(&token),
            Some(json!({"photo_id": photo, "mode": "home", "species": "dog"})),
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.body["error"]["code"], "first_painting_made");

    // Someone else's photo or job is not found.
    let (_, other) = app.sign_up_adult("other@example.com").await;
    let r = app
        .call(
            Method::GET,
            &format!("/v1/studio/jobs/{job_id}"),
            Some(&other),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/pets/{pet}/paintings"),
            Some(&other),
            Some(json!({"photo_id": photo, "mode": "home", "species": "dog"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_generators_template_choice_counts_only_among_the_offered_ones(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;

    app.generator
        .set(FakeBehaviour::Paint(Some("dog_large".into())));
    let (_, _, a) = app.painted(&token, "home").await;
    let a = job(&app, &token, &a).await;
    assert_eq!(
        (a["template"].as_str(), a["template_source"].as_str()),
        (Some("dog_large"), Some("generator"))
    );
    assert_eq!(
        app.generator.calls()[0].template_candidates.len(),
        3,
        "a dog is offered the three dog bodies"
    );

    app.generator.set(FakeBehaviour::Paint(Some("cat".into())));
    let (_, _, b) = app.painted(&token, "home").await;
    let b = job(&app, &token, &b).await;
    assert_eq!(
        (b["template"].as_str(), b["template_source"].as_str()),
        (Some("dog_small"), Some("owner_hints"))
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_failed_painting_says_so_gently_and_can_be_retried_without_counting(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = app.upload_photo(&token, &pet, 1).await;
    let id = app.start_painting(&token, &pet, &photo, "forever").await;

    app.generator
        .set(FakeBehaviour::Fail(GenError::Unavailable));
    assert_eq!(
        app.run_jobs().await,
        [JobOutcome::Failed("generator_unavailable")]
    );
    let failed = job(&app, &token, &id).await;
    assert_eq!(failed["status"], "failed");
    assert_eq!(failed["failure_code"], "generator_unavailable");
    assert_eq!(failed["can_retry"], true);
    let msg = failed["message"].as_str().expect("message");
    assert!(msg.contains("safe") && msg.contains("try again"), "{msg}");

    let retry = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{id}/retry"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(retry.status, StatusCode::ACCEPTED);
    app.generator.set(FakeBehaviour::Garbage);
    assert_eq!(app.run_jobs().await, [JobOutcome::Failed("bad_output")]);
    assert!(
        app.objects.all_keys().iter().all(|k| !k.contains("/art/")),
        "no bad painting stored"
    );

    // MAX_ATTEMPTS used: no more retries, and the job never counted against anything.
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{id}/retry"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::CONFLICT);
    assert_eq!(r.body["error"]["code"], "cannot_retry");
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{id}/retry"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(r.body["error"]["code"], "cannot_retry");
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn adjustments_are_kept_without_a_new_job_and_are_always_available(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let (_, _, id) = app.painted(&token, "home").await;

    let (status, body) = answer(
        &app,
        &token,
        &id,
        json!({"answer": "adjust", "adjustments": {"eye_colour": "amber", "ears": "half_folded"}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["recorded"], "adjusted");
    assert!(body["new_job_id"].is_null());
    assert!(
        app.queue.pending().is_empty(),
        "an adjustment starts no job"
    );
    let j = job(&app, &token, &id).await;
    assert_eq!(
        j["adjustments"],
        json!({"eye_colour": "amber", "ears": "half_folded"})
    );
    assert_eq!(j["owner_answer"], "adjusted");

    // Changing your mind is always allowed.
    let (status, _) = answer(&app, &token, &id, json!({"answer": "looks_right"})).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = answer(
        &app,
        &token,
        &id,
        json!({"answer": "adjust", "adjustments": {"markings": "white_paws"}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Only fixed choices: free text and unknown fields are refused.
    for bad in [
        json!({"answer": "adjust", "adjustments": {"coat_colour": "make it look sad"}}),
        json!({"answer": "adjust", "adjustments": {"note": "anything"}}),
        json!({"answer": "adjust", "adjustments": {}}),
        json!({"answer": "maybe"}),
        json!({"answer": "looks_right", "extra": 1}),
    ] {
        let (status, body) = answer(&app, &token, &id, bad.clone()).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bad} -> {body}");
    }
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_tweak_repaint_is_a_new_job_and_limits_come_from_config(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let (_, _, first) = app.painted(&token, "home").await;

    // Repaint 1 (included): a new job whose parent is the first painting.
    let (status, body) = answer(
        &app,
        &token,
        &first,
        json!({"answer": "repaint", "tweaks": {"coat_colour": "golden"}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let second = body["new_job_id"].as_str().expect("new job").to_owned();
    assert_ne!(second, first);
    let (status, body) = answer(&app, &token, &first, json!({"answer": "repaint"})).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("already_answered"))
    );
    // A repaint of an unfinished painting is refused.
    let (status, body) = answer(&app, &token, &second, json!({"answer": "repaint"})).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("painting_not_ready"))
    );

    app.run_jobs().await;
    let calls = app.generator.calls();
    let last = calls.last().expect("call");
    assert!(
        last.reference_art.is_some(),
        "the earlier painting is sent as a reference"
    );
    assert_eq!(
        last.tweaks.coat_colour,
        Some(pet_studio::tweaks::CoatColour::Golden)
    );
    let s = job(&app, &token, &second).await;
    assert_eq!(s["kind"], "tweak_repaint");
    assert_eq!(s["parent_job_id"], first.as_str());

    // Repaint 2 (included) keeps the earlier change and adds one.
    let (_, body) = answer(
        &app,
        &token,
        &second,
        json!({"answer": "repaint", "tweaks": {"ears": "floppy"}}),
    )
    .await;
    let third = body["new_job_id"].as_str().expect("new job").to_owned();
    app.run_jobs().await;
    let t = job(&app, &token, &third).await;
    assert_eq!(
        t["tweaks"],
        json!({"coat_colour": "golden", "ears": "floppy"})
    );

    // Included repaints used, and no plan with repaints: refused, with adjustments still offered.
    let (status, body) = answer(&app, &token, &third, json!({"answer": "repaint"})).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["error"]["code"], "tweak_repaints_used");
    assert!(
        body["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("still fix"))
    );
    let (status, _) = answer(
        &app,
        &token,
        &third,
        json!({"answer": "adjust", "adjustments": {"eye_colour": "hazel"}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "adjustments are never limited");

    // On a plan that includes repaints (from config): REPAINTS_PER_30_DAYS more, then a pause.
    app.plans.set(Some("family"));
    let mut current = third.clone();
    for _ in 0..REPAINTS_PER_30_DAYS {
        let (status, body) = answer(&app, &token, &current, json!({"answer": "repaint"})).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        current = body["new_job_id"].as_str().expect("job").to_owned();
        app.run_jobs().await;
        assert_eq!(job(&app, &token, &current).await["kind"], "repaint");
    }
    let (status, body) = answer(&app, &token, &current, json!({"answer": "repaint"})).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("repaint_limit"))
    );
    app.clock.advance(Duration::days(31));
    // Sessions last a day in the harness: sign in again.
    let login = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": "owner@example.com", "password": PASSWORD})),
        )
        .await;
    let token = login.body["token"].as_str().expect("token").to_owned();
    let (status, _) = answer(&app, &token, &current, json!({"answer": "repaint"})).await;
    assert_eq!(status, StatusCode::OK, "the window rolls on");

    // A plan without repaints in config gets none.
    app.plans.set(Some("companion"));
    let (_, _, other_pet) = app.painted(&token, "home").await;
    let (status, body) = answer(&app, &token, &other_pet, json!({"answer": "repaint"})).await;
    // That pet's included tweak repaints still work (they belong to its first painting).
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(app.queue.pending().len(), 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_failed_then_retried_repaint_counts_once(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let (_, _, first) = app.painted(&token, "home").await;
    app.generator.set(FakeBehaviour::Fail(GenError::Refused));
    let (_, body) = answer(&app, &token, &first, json!({"answer": "repaint"})).await;
    let a = body["new_job_id"].as_str().expect("job").to_owned();
    app.run_jobs().await;
    assert_eq!(
        job(&app, &token, &a).await["failure_code"],
        "generator_refused"
    );
    app.generator.set(FakeBehaviour::Paint(None));
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{a}/retry"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    app.run_jobs().await;
    // TWEAK_REPAINTS is 2: the retried job is one, so one more is allowed, then none.
    let (status, body) = answer(&app, &token, &a, json!({"answer": "repaint"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let b = body["new_job_id"].as_str().expect("job").to_owned();
    app.run_jobs().await;
    let (status, body) = answer(&app, &token, &b, json!({"answer": "repaint"})).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("tweak_repaints_used"))
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn parallel_repaint_requests_cannot_pass_the_limit(pool: PgPool) {
    let app = app(pool).await;
    let (account, token) = app.sign_up_adult("owner@example.com").await;
    let account: Uuid = account.parse().expect("uuid");
    // Six taps on "repaint" for the same painting at the same moment.
    let (_, _, first) = app.painted(&token, "home").await;
    let first: Uuid = first.parse().expect("uuid");
    let mut tasks = Vec::new();
    for _ in 0..6 {
        let studio = app.studio.clone();
        tasks.push(tokio::spawn(async move {
            studio
                .answer(
                    account,
                    first,
                    pet_studio::Answer::Repaint(Default::default()),
                )
                .await
        }));
    }
    let mut ok = 0;
    for t in tasks {
        if t.await.expect("task").is_ok() {
            ok += 1;
        }
    }
    assert_eq!(ok, 1, "one painting answers once");
    assert_eq!(app.count("art_jobs WHERE kind = 'tweak_repaint'").await, 1);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn deleting_a_painting_removes_its_file_and_keeps_the_photo(pool: PgPool) {
    let app = app(pool).await;
    let (account, token) = app.sign_up_adult("owner@example.com").await;
    let (_, _, id) = app.painted(&token, "home").await;
    let account: Uuid = account.parse().expect("uuid");
    assert_eq!(
        app.objects.objects_of(account).len(),
        2,
        "photo and painting"
    );
    let r = app
        .call(
            Method::DELETE,
            &format!("/v1/studio/jobs/{id}"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
    let left = app.objects.objects_of(account);
    assert_eq!(left.len(), 1);
    assert!(left[0].contains("/photos/"));
    assert_eq!(app.count("art_jobs").await, 0);

    // A storage failure deletes nothing, and a retry finishes.
    let (_, photo, id) = app.painted(&token, "home").await;
    app.objects.set_failing(true);
    for uri in [
        format!("/v1/studio/jobs/{id}"),
        format!("/v1/studio/photos/{photo}"),
    ] {
        let r = app.call(Method::DELETE, &uri, Some(&token), None).await;
        assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    }
    assert_eq!(app.count("art_jobs").await, 1);
    app.objects.set_failing(false);
    let r = app
        .call(
            Method::DELETE,
            &format!("/v1/studio/jobs/{id}"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn production_ports_fail_closed_and_write_nothing(pool: PgPool) {
    let app = app(pool.clone()).await;
    let (account, _) = app.sign_up_adult("owner@example.com").await;
    let account: Uuid = account.parse().expect("uuid");
    let studio = Studio::new(
        pool,
        studio_config(),
        app.clock.clone(),
        StudioPorts {
            media: Arc::new(NoMediaStoreYet),
            queue: Arc::new(NoJobQueueYet),
            generator: app.generator.clone(),
            likeness: Arc::new(NoLikenessPaymentsYet),
            plans: Arc::new(NoBillingYet),
        },
    );
    let err = studio
        .upload_photo(account, Uuid::new_v4(), Some("image/jpeg"), jpeg_bytes(1))
        .await
        .expect_err("no media store in production yet");
    assert!(
        matches!(err, StudioError::Unavailable("media store")),
        "{err:?}"
    );
    assert_eq!(
        app.count("photos").await,
        0,
        "the row rolled back with the refused upload"
    );
    assert!(app.generator.calls().is_empty());
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_queue_refusal_is_recorded_as_a_retryable_failure(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = app.upload_photo(&token, &pet, 1).await;
    app.queue.set_failing(true);
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/pets/{pet}/paintings"),
            Some(&token),
            Some(json!({"photo_id": photo, "mode": "home", "species": "cat"})),
        )
        .await;
    assert_eq!(r.status, StatusCode::SERVICE_UNAVAILABLE);
    // The job was committed before it was queued, so it exists; the refusal is recorded on it
    // instead of leaving a waiting job no worker will ever hear of.
    let id: String = sqlx::query_scalar("SELECT id::text FROM art_jobs")
        .fetch_one(&app.pool)
        .await
        .expect("the job");
    let j = job(&app, &token, &id).await;
    assert_eq!(
        (j["status"].as_str(), j["failure_code"].as_str()),
        (Some("failed"), Some("queue_unavailable"))
    );
    assert_eq!(j["can_retry"], true);
    app.queue.set_failing(false);
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{id}/retry"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    assert_eq!(app.run_jobs().await, [JobOutcome::Done]);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_storage_error_mid_job_is_recorded_and_never_leaves_it_running(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let pet = Uuid::new_v4().to_string();
    let photo = app.upload_photo(&token, &pet, 1).await;
    let id = app.start_painting(&token, &pet, &photo, "home").await;
    app.objects.set_failing(true);
    assert_eq!(
        app.run_jobs().await,
        [JobOutcome::Failed("storage_unavailable")]
    );
    app.objects.set_failing(false);
    let j = job(&app, &token, &id).await;
    assert_eq!(j["status"], "failed");
    assert_eq!(j["can_retry"], true);
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{id}/retry"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED);
    assert_eq!(app.run_jobs().await, [JobOutcome::Done]);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn an_account_deleted_while_its_pet_is_being_painted_leaves_no_file(pool: PgPool) {
    let app = app(pool).await;
    let (account, token) = app.sign_up_adult("owner@example.com").await;
    let account: Uuid = account.parse().expect("uuid");
    let pet = Uuid::new_v4().to_string();
    let photo = app.upload_photo(&token, &pet, 1).await;
    let id: Uuid = app
        .start_painting(&token, &pet, &photo, "home")
        .await
        .parse()
        .expect("uuid");
    app.queue.drain();
    let hold = app.generator.hold_next();
    let studio = app.studio.clone();
    let worker = tokio::spawn(async move { studio.run_job(id).await });
    hold.painting().await;

    let gone = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);
    hold.release();
    assert_eq!(
        worker.await.expect("task").expect("worker"),
        JobOutcome::Skipped
    );
    assert!(
        app.objects.objects_of(account).is_empty(),
        "no painting written for a deleted account"
    );
    assert_eq!(app.count("art_jobs").await, 0);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn deleting_paintings_never_gives_a_limit_back(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let (pet, photo, first) = app.painted(&token, "home").await;
    let mut current = first.clone();
    for _ in 0..TWEAK_REPAINTS {
        let (status, body) = answer(&app, &token, &current, json!({"answer": "repaint"})).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let next = body["new_job_id"].as_str().expect("job").to_owned();
        app.run_jobs().await;
        current = next;
    }
    // Delete every repaint: the included ones stay used.
    let repaints: Vec<String> =
        sqlx::query_scalar("SELECT id::text FROM art_jobs WHERE kind = 'tweak_repaint'")
            .fetch_all(&app.pool)
            .await
            .expect("repaints");
    for r in &repaints {
        let d = app
            .call(
                Method::DELETE,
                &format!("/v1/studio/jobs/{r}"),
                Some(&token),
                None,
            )
            .await;
        assert_eq!(d.status, StatusCode::NO_CONTENT);
    }
    let (status, body) = answer(&app, &token, &first, json!({"answer": "repaint"})).await;
    assert_eq!(
        (status, body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("tweak_repaints_used"))
    );

    // Deleting the first painting does not allow a second first painting of the same pet.
    let d = app
        .call(
            Method::DELETE,
            &format!("/v1/studio/jobs/{first}"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(d.status, StatusCode::NO_CONTENT);
    let again = app
        .call(
            Method::POST,
            &format!("/v1/studio/pets/{pet}/paintings"),
            Some(&token),
            Some(json!({"photo_id": photo, "mode": "home", "species": "dog"})),
        )
        .await;
    assert_eq!(
        (again.status, again.body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("first_painting_made"))
    );

    // New pet ids cannot mint endless free first paintings either.
    for _ in 1..MAX_PETS_PAINTED {
        app.painted(&token, "home").await;
    }
    let pet = Uuid::new_v4().to_string();
    let photo = app.upload_photo(&token, &pet, 1).await;
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/pets/{pet}/paintings"),
            Some(&token),
            Some(json!({"photo_id": photo, "mode": "home", "species": "dog"})),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"]["code"].as_str()),
        (StatusCode::CONFLICT, Some("pet_paintings_limit"))
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn a_painting_whose_repaint_failed_or_was_deleted_can_be_fixed_again(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let (_, _, first) = app.painted(&token, "home").await;
    let (_, body) = answer(&app, &token, &first, json!({"answer": "repaint"})).await;
    let child = body["new_job_id"].as_str().expect("job").to_owned();
    // Adjusting the original is still allowed while its repaint is on its way.
    let (status, _) = answer(
        &app,
        &token,
        &first,
        json!({"answer": "adjust", "adjustments": {"ears": "floppy"}}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    app.generator.set(FakeBehaviour::Fail(GenError::Refused));
    app.run_jobs().await;
    // The repaint failed: the original can be repainted again (the failed one did not count).
    app.generator.set(FakeBehaviour::Paint(None));
    let (status, body) = answer(&app, &token, &first, json!({"answer": "repaint"})).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let second = body["new_job_id"].as_str().expect("job").to_owned();
    assert_ne!(second, child);
    app.run_jobs().await;
    // The owner deletes that repaint: the original can be looked at and adjusted again.
    let d = app
        .call(
            Method::DELETE,
            &format!("/v1/studio/jobs/{second}"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(d.status, StatusCode::NO_CONTENT);
    let (status, _) = answer(&app, &token, &first, json!({"answer": "looks_right"})).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn photo_uploads_get_their_own_body_limit_above_the_json_limit(pool: PgPool) {
    let app = app_with(
        pool,
        Options {
            max_photo_bytes: 64 * 1024,
            ..Options::default()
        },
    )
    .await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let uri = photos_uri(&Uuid::new_v4().to_string(), "home");
    let mut photo = jpeg_bytes(1);
    photo.resize(32 * 1024, 7);
    let r = app
        .upload(Method::POST, &uri, Some(&token), "image/jpeg", photo)
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let mut over = jpeg_bytes(1);
    over.resize(64 * 1024 + 2, 7);
    let r = app
        .upload(Method::POST, &uri, Some(&token), "image/jpeg", over)
        .await;
    assert_eq!(
        (r.status, r.body["error"]["code"].as_str()),
        (StatusCode::PAYLOAD_TOO_LARGE, Some("photo_too_large"))
    );
    // A JSON route keeps the small limit (refused before it reaches the studio).
    let big = json!({"photo_id": Uuid::new_v4(), "mode": "home", "species": "dog", "pad": "x".repeat(20 * 1024)});
    let r = app
        .call(
            Method::POST,
            &format!("/v1/studio/pets/{}/paintings", Uuid::new_v4()),
            Some(&token),
            Some(big),
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"]["code"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_request"))
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn every_owner_route_needs_a_session_and_only_touches_the_owners_things(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let (_, other) = app.sign_up_adult("other@example.com").await;
    let (pet, photo, job_id) = app.painted(&token, "home").await;
    app.likeness.set(Some(pet_studio::ports::Unlock::Grant));
    let routes: Vec<(Method, String, Option<Value>)> = vec![
        (Method::GET, format!("/v1/studio/photos/{photo}"), None),
        (Method::DELETE, format!("/v1/studio/photos/{photo}"), None),
        (
            Method::POST,
            format!("/v1/studio/pets/{pet}/paintings"),
            Some(json!({"photo_id": photo, "mode": "home", "species": "dog"})),
        ),
        (Method::GET, format!("/v1/studio/jobs/{job_id}"), None),
        (Method::DELETE, format!("/v1/studio/jobs/{job_id}"), None),
        (
            Method::POST,
            format!("/v1/studio/jobs/{job_id}/answer"),
            Some(json!({"answer": "looks_right"})),
        ),
        (
            Method::POST,
            format!("/v1/studio/jobs/{job_id}/answer"),
            Some(json!({"answer": "adjust", "adjustments": {"ears": "floppy"}})),
        ),
        (
            Method::POST,
            format!("/v1/studio/jobs/{job_id}/answer"),
            Some(json!({"answer": "repaint"})),
        ),
        (
            Method::POST,
            format!("/v1/studio/jobs/{job_id}/retry"),
            None,
        ),
        (
            Method::POST,
            format!("/v1/studio/jobs/{job_id}/likeness-check"),
            None,
        ),
    ];
    let before = app.all_counts().await;
    let objects = app.objects.all_keys();
    for (method, uri, body) in &routes {
        let r = app.call(method.clone(), uri, None, body.clone()).await;
        assert_eq!(r.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        let r = app
            .call(method.clone(), uri, Some(&other), body.clone())
            .await;
        assert_eq!(
            r.status,
            StatusCode::NOT_FOUND,
            "{method} {uri}: {}",
            r.body
        );
    }
    let r = app
        .upload(
            Method::POST,
            &photos_uri(&pet, "home"),
            None,
            "image/jpeg",
            jpeg_bytes(1),
        )
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        app.all_counts().await,
        before,
        "nothing changed in any table"
    );
    assert_eq!(app.objects.all_keys(), objects, "no file changed");
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn account_deletion_removes_every_studio_row_and_file(pool: PgPool) {
    let app = app(pool).await;
    let (stays_id, stays) = app.sign_up_adult("stays@example.com").await;
    app.painted(&stays, "home").await;
    let (leaves_id, leaves) = app.sign_up_adult("leaves@example.com").await;
    let (_, _, first) = app.painted(&leaves, "forever").await;
    answer(
        &app,
        &leaves,
        &first,
        json!({"answer": "repaint", "tweaks": {"ears": "upright"}}),
    )
    .await;
    app.run_jobs().await;
    let leaves_uuid: Uuid = leaves_id.parse().expect("uuid");
    assert_eq!(app.objects.objects_of(leaves_uuid).len(), 3);

    let gone = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&leaves),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);
    assert!(
        app.objects.objects_of(leaves_uuid).is_empty(),
        "photos and paintings deleted"
    );
    for table in ["photos", "art_jobs"] {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE account_id = $1"
        )))
        .bind(leaves_uuid)
        .fetch_one(&app.pool)
        .await
        .expect("count");
        assert_eq!(n, 0, "{table}");
    }
    let stays_uuid: Uuid = stays_id.parse().expect("uuid");
    assert_eq!(
        app.objects.objects_of(stays_uuid).len(),
        2,
        "the other account keeps its files"
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn the_export_lists_photos_and_paintings_with_download_links(pool: PgPool) {
    let app = app(pool).await;
    let (_, token) = app.sign_up_adult("owner@example.com").await;
    let (_, _, id) = app.painted(&token, "home").await;
    let r = app
        .call(Method::GET, "/v1/account/export", Some(&token), None)
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let section = &r.body["data"]["pet_studio"];
    let photos = section["photos"].as_array().expect("photos");
    assert_eq!(photos.len(), 1);
    assert!(
        photos[0]["download_link"]
            .as_str()
            .is_some_and(|l| l.contains("expires_in=86400"))
    );
    let paintings = section["paintings"].as_array().expect("paintings");
    assert_eq!(paintings[0]["id"], id.as_str());
    assert!(paintings[0]["art_download_link"].is_string());

    // Every stored column is there, with object keys replaced by links.
    let cols: Vec<String> = sqlx::query_scalar(
        "SELECT column_name::text FROM information_schema.columns WHERE table_name = 'art_jobs'",
    )
    .fetch_all(&app.pool)
    .await
    .expect("columns");
    for c in cols {
        let want = match c.as_str() {
            "account_id" => continue,
            "art_object_key" => "art_download_link".to_owned(),
            other => other.to_owned(),
        };
        assert!(paintings[0].get(&want).is_some(), "export lacks {want}");
    }
    assert!(!r.body.to_string().contains("\"object_key\""));
}

#[test]
fn studio_copy_never_promises_a_likeness_a_price_or_a_turnaround() {
    let raw = include_str!("../../../../docs/copy/strings.en.json");
    let all: serde_json::Map<String, Value> = serde_json::from_str(raw).expect("json");
    let studio: Vec<(&String, &str)> = all
        .iter()
        .filter(|(k, _)| {
            k.starts_with("studio.") || pet_api::copy::STUDIO_ERROR_KEYS.contains(&k.as_str())
        })
        .filter_map(|(k, v)| v.as_str().map(|s| (k, s)))
        .collect();
    assert!(
        studio
            .iter()
            .any(|(k, _)| k.starts_with("studio.tweak.question"))
    );
    for (k, text) in studio {
        let low = text.to_lowercase();
        assert!(!low.contains("exactly"), "{k}: never 'exactly' them");
        assert!(!low.contains("perfect"), "{k}");
        assert!(
            !text.chars().any(|c| c.is_ascii_digit()),
            "{k}: no number, price or deadline"
        );
        assert!(!text.contains('₹') && !text.contains('$'), "{k}: no price");
        for word in low.split(|c: char| !c.is_alphanumeric()) {
            let banned = [
                "day", "days", "hour", "hours", "week", "weeks", "rs", "inr", "usd", "rupees",
            ];
            assert!(
                !banned.contains(&word),
                "{k}: no turnaround or price ({word})"
            );
        }
    }
    // Every mode-specific studio key has both tones.
    for (k, _) in all
        .iter()
        .filter(|(k, _)| k.starts_with("studio.") && k.ends_with(".home"))
    {
        let forever = k.replace(".home", ".forever");
        assert!(all.contains_key(&forever), "{k} has no Forever variant");
    }
}
