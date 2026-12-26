//! Rule 10 / X-02, structural: every table in the live schema is either owned by a registered
//! export-and-delete source or listed as holding no account data, and every owned table really
//! is emptied of the account by deletion. The service is built from
//! `pet_api::account_data_sources()`, the same list `main.rs` uses, so a future table (photos in
//! M3, nudges in M5) fails here until its module plugs into export and deletion.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use pet_accounts::NO_ACCOUNT_DATA_TABLES;
use serde_json::json;
use sqlx::PgPool;
use std::collections::{BTreeMap, BTreeSet};

async fn live_tables(pool: &PgPool) -> BTreeSet<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT table_name::text FROM information_schema.tables WHERE table_schema = 'public' AND table_type = 'BASE TABLE'",
    )
    .fetch_all(pool)
    .await
    .expect("tables")
    .into_iter()
    .collect()
}

fn covered(app: &TestApp) -> BTreeSet<String> {
    app.accounts
        .covered_tables()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn every_table_is_covered_by_export_and_delete_or_holds_no_account_data(pool: PgPool) {
    let app = app(pool.clone()).await;
    let tables = live_tables(&pool).await;
    let covered = covered(&app);
    let exempt: BTreeSet<String> = NO_ACCOUNT_DATA_TABLES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();

    let uncovered: Vec<&String> = tables
        .iter()
        .filter(|t| !covered.contains(*t) && !exempt.contains(*t))
        .collect();
    assert!(
        uncovered.is_empty(),
        "tables with no export/delete source and not exempt: {uncovered:?}"
    );
    let phantom: Vec<&String> = covered
        .union(&exempt)
        .filter(|t| !tables.contains(*t))
        .collect();
    assert!(
        phantom.is_empty(),
        "sources name tables that do not exist: {phantom:?}"
    );
    assert!(
        covered.is_disjoint(&exempt),
        "a table cannot be both owned and exempt"
    );
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn every_table_linked_to_an_account_is_owned_by_a_source(pool: PgPool) {
    let app = app(pool.clone()).await;
    let covered = covered(&app);
    // Tables whose rows hang off an account: everything that references accounts, directly or
    // through another such table, plus the records an account itself points at (its parental
    // consent and that consent's request). Walking only these two directions keeps shared
    // reference tables that merely sit next to account data from being counted as account data.
    let linked: Vec<String> = sqlx::query_scalar(
        "WITH RECURSIVE below(oid) AS ( \
             SELECT 'accounts'::regclass::oid \
             UNION \
             SELECT con.conrelid FROM pg_constraint con JOIN below b ON con.confrelid = b.oid \
             WHERE con.contype = 'f' \
         ), above(oid) AS ( \
             SELECT 'accounts'::regclass::oid \
             UNION \
             SELECT con.confrelid FROM pg_constraint con JOIN above a ON con.conrelid = a.oid \
             WHERE con.contype = 'f' \
         ) \
         SELECT c.relname::text FROM (SELECT oid FROM below UNION SELECT oid FROM above) l \
         JOIN pg_class c ON c.oid = l.oid",
    )
    .fetch_all(&pool)
    .await
    .expect("linked tables");
    for expected in ["sessions", "parental_consents", "parental_consent_requests"] {
        assert!(linked.iter().any(|t| t == expected), "{expected} not found");
    }
    for t in linked {
        assert!(
            covered.contains(&t),
            "{t} is linked to accounts but no source exports and deletes it"
        );
    }
}

/// Puts rows for one account into every table a source owns. A module that adds a source adds
/// its own rows here; the test below fails until it does.
async fn seed_every_source(app: &TestApp, email: &str, parent: &str) -> String {
    let (account_id, token) = app.minor_with_consent(email, parent).await;
    // Pet studio (M3): a photo, a painting, a likeness check, the artist role and an audit line.
    app.likeness.set(Some(pet_studio::ports::Unlock::Grant));
    let (_, _, job) = app.painted(&token, "home").await;
    let opt_in = app
        .call(
            Method::POST,
            &format!("/v1/studio/jobs/{job}/likeness-check"),
            Some(&token),
            None,
        )
        .await;
    assert_eq!(opt_in.status, StatusCode::CREATED, "{}", opt_in.body);
    app.make_artist(&account_id).await;
    let listed = app
        .call(Method::GET, "/internal/studio/queue", Some(&token), None)
        .await;
    assert_eq!(listed.status, StatusCode::OK, "{}", listed.body);
    // Family (M5): a circle, its owner's membership, an unanswered invite and one act of care.
    app.plans.set(Some("family"));
    let pet = uuid::Uuid::new_v4().to_string();
    let circle = app.open_circle(&token, &pet, "Didi").await;
    assert_eq!(circle.status, StatusCode::CREATED, "{}", circle.body);
    let circle_id = circle.body["circle_id"].as_str().expect("circle id");
    for sql in [
        "INSERT INTO family_invites (id, circle_id, code_hash, created_at, expires_at) \
         SELECT gen_random_uuid(), id, sha256(id::text::bytea), now(), now() + interval '1 day' \
         FROM family_circles WHERE id = $1::uuid",
        "INSERT INTO care_events (member_id, id, kind, at) \
         SELECT id, gen_random_uuid(), 'biscuit', now() FROM family_members WHERE circle_id = $1::uuid",
    ] {
        sqlx::query(sql)
            .bind(circle_id)
            .execute(&app.pool)
            .await
            .expect("family rows");
    }
    // A second session, so sessions holds more than the sign-up one.
    let second = app
        .call(
            Method::POST,
            "/v1/sessions",
            None,
            Some(json!({"email": email, "password": PASSWORD})),
        )
        .await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    token
}

async fn counts(app: &TestApp, tables: &BTreeSet<String>) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for t in tables {
        out.insert(t.clone(), app.count(&format!("\"{t}\"")).await);
    }
    out
}

#[sqlx::test(migrator = "pet_db::MIGRATOR")]
async fn deletion_empties_every_owned_table_of_the_account_and_only_that_account(pool: PgPool) {
    let app = app(pool).await;
    let owned = covered(&app);
    seed_every_source(&app, "stays@example.com", "stays-parent@example.com").await;
    let before = counts(&app, &owned).await;

    let token = seed_every_source(&app, "leaves@example.com", "leaves-parent@example.com").await;
    let seeded = counts(&app, &owned).await;
    for t in &owned {
        assert!(
            seeded[t] > before[t],
            "the fixture put no rows in {t}; extend seed_every_source for its module"
        );
    }

    let export = app
        .call(Method::GET, "/v1/account/export", Some(&token), None)
        .await;
    assert_eq!(export.status, StatusCode::OK);
    for source in export.body["data"].as_object().expect("data map").values() {
        assert!(
            !source.is_null(),
            "a source exported nothing: {}",
            export.body
        );
    }

    let gone = app
        .call(
            Method::DELETE,
            "/v1/account",
            Some(&token),
            Some(json!({"password": PASSWORD})),
        )
        .await;
    assert_eq!(gone.status, StatusCode::OK, "{}", gone.body);
    assert_eq!(
        counts(&app, &owned).await,
        before,
        "every owned table is back to the other account's rows only"
    );
}

#[test]
fn no_data_tables_are_only_the_migration_log_and_receipts() {
    assert_eq!(
        NO_ACCOUNT_DATA_TABLES,
        &["_sqlx_migrations", "deletion_receipts"]
    );
}
