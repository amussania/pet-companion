//! `pet-db-migrate`: applies the backend migrations to the database named by `DATABASE_URL`.
//!
//! Run it before building the backend crates (their queries are checked against the live schema)
//! and before starting a new API version in staging. Forward only.

use anyhow::Context;

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let url = std::env::var("DATABASE_URL").context("DATABASE_URL is not set")?;
    let pool = pet_db::connect(&url, 1).await?;
    pet_db::migrate(&pool).await?;
    let applied = pet_db::MIGRATOR.iter().count();
    println!("migrations up to date ({applied} known to this build)");
    Ok(())
}
