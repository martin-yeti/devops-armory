//! Web UI for browsing collected pod metrics (default port 8081).
//!
//! METRICS_API_BASE_URL points at the pod-metrics REST API, e.g.
//! "http://monitoring:8889/pod-metrics". METRICS_FE_LISTEN_ADDR sets the bind address.

use devops_armory::monitoring::gke::collector_fe::collector_fe::collector_fe;

mod common;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let api_base_url = common::var_or(
        "METRICS_API_BASE_URL",
        "http://monitoring:8889/pod-metrics",
    );
    collector_fe(api_base_url).await
}
