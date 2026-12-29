//! GKE pod CPU/RAM/health metrics collector + REST API (default port 8889).
//!
//! Required environment: DATABASE_URL, GKE_CLUSTER_ENDPOINT,
//! GKE_CLUSTER_NAMESPACE, GKE_CLUSTER_REGION, GCP_ID, PROJECT_NAME.
//! See .env.example for the full list.

use std::time::Duration;

use devops_armory::monitoring::gke::collector_db::collector_database::{
    collect_pod_metrics_db, setup_server,
};

mod common;

fn main() -> Result<(), std::io::Error> {
    // Must run before the Actix/Tokio runtime spawns any threads.
    common::sanitize_env();
    actix_web::rt::System::new().block_on(run())
}

async fn run() -> Result<(), std::io::Error> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    rustls::crypto::ring::default_provider()
        .install_default()
        .expect("Failed to install rustls crypto provider");

    // Fail fast with a clear message; serwus otherwise reports a confusing
    // libpq connection error when DATABASE_URL is missing.
    let _database_url = common::required("DATABASE_URL");
    let endpoint = common::required("GKE_CLUSTER_ENDPOINT");
    let namespace = common::required("GKE_CLUSTER_NAMESPACE");
    let region = common::required("GKE_CLUSTER_REGION");
    let gcp_id = common::required("GCP_ID");
    let project_name = common::required("PROJECT_NAME");
    let pod_phrases = common::pod_phrases();
    let cors_origin = common::var_or("CORS_ALLOWED_ORIGIN", "http://localhost:8081");
    let use_cgroup_v2 = common::var_or("USE_CGROUP_V2", "true")
        .parse::<bool>()
        .expect("USE_CGROUP_V2 must be true or false");
    let poll_interval_secs = common::parse_or("POLL_INTERVAL_SECS", 60);
    let refresh_secs = common::parse_or("TOKEN_REFRESH_SECS", 59 * 60);

    // Bound once for the process lifetime; restarting the server on every
    // collection cycle would try to rebind an already-open port.
    let server_handle = tokio::spawn(setup_server(cors_origin));
    // Exit on server failure so the container's restart policy can recover
    // instead of leaving a collector running with no API listener.
    tokio::spawn(async move {
        let message = match server_handle.await {
            Ok(Ok(())) => "Pod metrics API server exited unexpectedly".to_string(),
            Ok(Err(err)) => format!("Pod metrics API server failed: {err}"),
            Err(join_err) => format!("Pod metrics API server task panicked: {join_err}"),
        };
        log::error!("{message}");
        eprintln!("{message}");
        std::process::exit(1);
    });

    loop {
        let token = match common::gcp_token().await {
            Ok(token) => token,
            Err(err) => {
                log::error!("Failed to obtain GCP token: {err}");
                tokio::time::sleep(Duration::from_secs(refresh_secs.min(60))).await;
                continue;
            }
        };

        // Re-fetch the token and restart the collector before it expires.
        tokio::select! {
            _ = collect_pod_metrics_db(
                token,
                endpoint.clone(),
                namespace.clone(),
                &pod_phrases,
                project_name.clone(),
                gcp_id.clone(),
                region.clone(),
                use_cgroup_v2,
                poll_interval_secs,
            ) => {
                log::warn!("Pod metrics collector stopped; restarting with a fresh token");
            }
            _ = tokio::time::sleep(Duration::from_secs(refresh_secs)) => {}
        }
    }
}
