//! `pet-api`: the backend service binary.
//!
//! Reads configuration from the environment, checks the copy file, connects to Postgres and
//! serves. Migrations are not run here; `pet-db-migrate` applies them first (forward only).

use anyhow::Context;
use pet_accounts::clock::SystemClock;
use pet_accounts::ports::{NoCacheYet, NoConsentMailer, NoObjectsWrittenYet, NoParentVerifier};
use pet_accounts::{Accounts, Ports};
use pet_api::config::ApiConfig;
use pet_api::{AppState, account_data_sources, copy, router};
use std::sync::Arc;
use std::time::Duration;

/// How often expired, unused parental consent requests and ended sessions are purged.
const CONSENT_PURGE_EVERY: Duration = Duration::from_secs(60 * 60);

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,tower_http=info".into()),
        )
        .init();

    copy::check().map_err(|e| anyhow::anyhow!("{e}"))?;
    let config = ApiConfig::from_env(|k| std::env::var(k).ok())?;
    let pool = pet_db::connect(&config.database_url, config.db_max_connections).await?;

    // QC-NOTE: M2 production ports. The parent verifier and consent mailer are not chosen yet, so
    // under-18 sign-up fails closed ("not available") even when MINOR_SIGNUPS=enabled. No module
    // writes objects or caches account data yet; the S3 and Valkey adapters replace these in M3/M5.
    let ports = Ports {
        parent_verifier: Arc::new(NoParentVerifier),
        consent_mailer: Arc::new(NoConsentMailer),
        objects: Arc::new(NoObjectsWrittenYet),
        cache: Arc::new(NoCacheYet),
    };
    let accounts = Arc::new(
        Accounts::new(
            pool,
            config.accounts.clone(),
            Arc::new(SystemClock),
            ports,
            account_data_sources(),
        )
        .await?,
    );

    let purger = Arc::clone(&accounts);
    tokio::spawn(async move {
        let mut every = tokio::time::interval(CONSENT_PURGE_EVERY);
        loop {
            every.tick().await;
            match purger.purge_expired_consent_requests().await {
                Ok(n) => tracing::info!(purged = n, "expired consent requests purged"),
                Err(e) => tracing::warn!(error = %e, "consent request purge failed"),
            }
            match purger.purge_ended_sessions().await {
                Ok(n) => tracing::info!(purged = n, "ended sessions purged"),
                Err(e) => tracing::warn!(error = %e, "session purge failed"),
            }
        }
    });

    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("could not listen on {}", config.bind_addr))?;
    tracing::info!(addr = %config.bind_addr, "pet-api listening");
    axum::serve(listener, router(AppState { accounts }))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
