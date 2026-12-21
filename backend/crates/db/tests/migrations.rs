//! Migrations are forward only and apply cleanly to an empty database.
//!
//! Needs a Postgres reachable through DATABASE_URL. `#[sqlx::test]` creates a fresh database
//! per test and panics, failing the test, when it cannot connect: nothing is skipped.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use sqlx::PgPool;
use std::fs;
use std::path::Path;

fn migration_files() -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut names: Vec<String> = fs::read_dir(&dir)
        .expect("migrations directory exists")
        .map(|e| {
            e.expect("readable entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn migrations_are_forward_only_and_numbered_in_order() {
    let names = migration_files();
    assert!(!names.is_empty());
    for (i, name) in names.iter().enumerate() {
        assert!(!name.contains(".down."), "down migration found: {name}");
        assert!(
            !name.contains(".up."),
            "reversible migration pair found: {name}"
        );
        assert!(
            name.ends_with(".sql"),
            "unexpected file in migrations/: {name}"
        );
        let expected = format!("{:04}_", i + 1);
        assert!(
            name.starts_with(&expected),
            "{name} should start with {expected}"
        );
    }
}

#[test]
fn every_migration_file_is_embedded() {
    assert_eq!(pet_db::MIGRATOR.iter().count(), migration_files().len());
    assert!(
        pet_db::MIGRATOR
            .iter()
            .all(|m| !m.migration_type.is_down_migration())
    );
}

#[sqlx::test(migrations = false)]
async fn migrations_apply_to_an_empty_database_and_rerun_cleanly(pool: PgPool) {
    pet_db::migrate(&pool).await.expect("first run");
    pet_db::migrate(&pool).await.expect("second run is a no-op");
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables \
         WHERE table_schema = 'public' AND table_type = 'BASE TABLE' ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .expect("list tables");
    for t in [
        "accounts",
        "deletion_receipts",
        "parental_consent_requests",
        "parental_consents",
        "sessions",
    ] {
        assert!(
            tables.iter().any(|x| x == t),
            "missing table {t}: {tables:?}"
        );
    }
}

#[sqlx::test(migrations = false)]
async fn a_database_with_an_unknown_newer_migration_is_refused(pool: PgPool) {
    pet_db::migrate(&pool).await.expect("migrate");
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, installed_on, success, checksum, execution_time) \
         VALUES (9999, 'from a newer build', now(), true, '\\x00', 0)",
    )
    .execute(&pool)
    .await
    .expect("insert fake newer migration");
    assert!(
        pet_db::migrate(&pool).await.is_err(),
        "an older build must not run against a newer schema"
    );
}

#[sqlx::test(migrations = false)]
async fn the_schema_refuses_a_minor_account_without_consent(pool: PgPool) {
    pet_db::migrate(&pool).await.expect("migrate");
    let res = sqlx::query(
        "INSERT INTO accounts (id, email, password_hash, age_band, adult_from, created_at) \
         VALUES (gen_random_uuid(), 'kid@example.com', '$argon2id$v=19$x', 'minor', DATE '2030-01-01', now())",
    )
    .execute(&pool)
    .await;
    let err = res.expect_err("a minor row without a consent id must be refused");
    assert!(
        err.to_string().contains("minor_needs_parental_consent"),
        "{err}"
    );
}

#[sqlx::test(migrations = false)]
async fn the_schema_lets_one_consent_back_only_one_account(pool: PgPool) {
    pet_db::migrate(&pool).await.expect("migrate");
    sqlx::query(
        "INSERT INTO parental_consent_requests (id, parent_email, email_token_hash, claim_secret_hash, created_at, expires_at) \
         VALUES ('00000000-0000-0000-0000-000000000001', 'parent@example.com', decode(repeat('aa', 32), 'hex'), decode(repeat('bb', 32), 'hex'), now(), now() + interval '1 day')",
    )
    .execute(&pool)
    .await
    .expect("request");
    sqlx::query(
        "INSERT INTO parental_consents (id, request_id, parent_email, verification_method, verification_reference, given_at) \
         VALUES ('00000000-0000-0000-0000-000000000002', '00000000-0000-0000-0000-000000000001', 'parent@example.com', 'm', 'r', now())",
    )
    .execute(&pool)
    .await
    .expect("consent");
    let minor = |email: &'static str| {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO accounts (id, email, password_hash, age_band, adult_from, parental_consent_id, created_at) \
             VALUES (gen_random_uuid(), '{email}', '$argon2id$v=19$x', 'minor', DATE '2030-01-01', '00000000-0000-0000-0000-000000000002', now())"
        )))
    };
    minor("first@example.com")
        .execute(&pool)
        .await
        .expect("first account");
    let err = minor("second@example.com")
        .execute(&pool)
        .await
        .expect_err("a second account on the same consent must be refused");
    assert!(
        err.to_string().contains("accounts_parental_consent_id_key"),
        "{err}"
    );
}
