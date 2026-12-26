//! `pet-api`: the backend service binary.
//!
//! Reads configuration from the environment, checks the copy file, connects to Postgres and
//! serves. Migrations are not run here; `pet-db-migrate` applies them first (forward only).

use anyhow::Context;
use pet_accounts::clock::SystemClock;
use pet_accounts::ports::{NoCacheYet, NoConsentMailer, NoParentVerifier};
use pet_accounts::{Accounts, Ports};
use pet_api::config::ApiConfig;
use pet_api::local::{self, Generator, choose_generator, choose_storage};
use pet_api::{AppState, account_data_sources, copy, router_with_local_media};
use pet_family::Family;
use pet_studio::ports::{NoBillingYet, NoLikenessPaymentsYet};
use pet_studio::{Studio, StudioPorts};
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
    // Production refuses uploads and paintings; local mode (PET_LOCAL_MEDIA_DIR) keeps them here.
    let storage = choose_storage(|k| std::env::var(k).ok(), Arc::new(SystemClock))?;
    // The Gemini API key: read once, in here, from GEMINI_API_KEY and nowhere else (AV,
    // 2026-12-21). Missing or empty stops the service with a message that names the variable, never
    // a value. Only local mode with PET_LOCAL_ART_FILE runs without Gemini (AV, 2026-12-24).
    let generator = choose_generator(|k| std::env::var(k).ok(), storage.local.is_some())?;
    if matches!(generator, Generator::File(_)) {
        tracing::warn!(
            "every painting is the picture in {}; Gemini is not used",
            local::ART_FILE_VAR
        );
    }
    let pool = pet_db::connect(&config.database_url, config.db_max_connections).await?;

    // QC-NOTE: M2 production ports. The parent verifier and consent mailer are not chosen yet, so
    // under-18 sign-up fails closed ("not available") even when MINOR_SIGNUPS=enabled. No module
    // caches account data yet; the Valkey adapter replaces NoCacheYet in M5.
    let ports = Ports {
        parent_verifier: Arc::new(NoParentVerifier),
        consent_mailer: Arc::new(NoConsentMailer),
        objects: storage.objects,
        cache: Arc::new(NoCacheYet),
    };
    // QC-NOTE: M3 production studio ports. No S3 or SQS adapter exists yet (no AWS credentials;
    // CLAUDE.md s9), so outside local mode choose_storage gives the refusing ports: uploads and new
    // jobs are refused ("not available") and nothing is written;
    // billing (M8) is absent, so no likeness check is unlocked and no plan repaint is granted.
    // Only the generator is real (Gemini), and outside local mode no job reaches it.
    let studio_ports = StudioPorts {
        media: storage.media.clone(),
        queue: storage.queue,
        generator: generator.into_port(),
        likeness: Arc::new(NoLikenessPaymentsYet),
        plans: Arc::new(NoBillingYet),
    };
    let accounts = Arc::new(
        Accounts::new(
            pool.clone(),
            config.accounts.clone(),
            Arc::new(SystemClock),
            ports,
            account_data_sources(storage.media, config.studio.export_link_ttl),
        )
        .await?,
    );
    // QC-NOTE: no billing until M8, so no plan is known and no circle can be opened in production,
    // whatever FAMILY_CIRCLE_SIZES says.
    let family = Arc::new(Family::new(
        pool.clone(),
        config.family.clone(),
        Arc::new(SystemClock),
        Arc::new(NoBillingYet),
    ));
    let studio = Arc::new(Studio::new(
        pool,
        config.studio.clone(),
        Arc::new(SystemClock),
        studio_ports,
    ));

    let local_media = storage.local.map(|on| {
        tracing::warn!("local mode is on: photos and paintings are kept on this machine");
        if !on.media.can_link() {
            tracing::warn!(
                "{} is not a usable https:// address: finished paintings cannot be opened",
                local::PUBLIC_URL_VAR
            );
        }
        tokio::spawn(local::paint_jobs(
            Arc::clone(&studio),
            on.jobs,
            local::RETRY_AFTER,
        ));
        on.media
    });

    let family_purger = Arc::clone(&family);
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
            match family_purger.purge_expired_invites().await {
                Ok(n) => tracing::info!(purged = n, "expired family invites purged"),
                Err(e) => tracing::warn!(error = %e, "family invite purge failed"),
            }
            match family_purger.purge_old_care().await {
                Ok(n) => tracing::info!(purged = n, "care past the feed window purged"),
                Err(e) => tracing::warn!(error = %e, "care purge failed"),
            }
        }
    });

    let listener = tokio::net::TcpListener::bind(config.bind_addr)
        .await
        .with_context(|| format!("could not listen on {}", config.bind_addr))?;
    tracing::info!(addr = %config.bind_addr, "pet-api listening");
    let state = AppState {
        accounts,
        studio,
        family,
    };
    let app = router_with_local_media(state, local_media);
    axum::serve(listener, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
