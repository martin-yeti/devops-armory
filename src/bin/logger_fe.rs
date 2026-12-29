//! Web UI for browsing collected logs (default port 8080).
//!
//! LOGGER_API_BASE_URL points at the logger REST API, e.g.
//! "http://logger:8888/logs". LOGGER_FE_LISTEN_ADDR sets the bind address.

use devops_armory::logging::gke::collector_fe::collector_fe::collector_fe;

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    collector_fe().await
}
