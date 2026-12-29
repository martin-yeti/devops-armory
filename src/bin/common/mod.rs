//! Shared environment/config helpers for the containerized collector binaries.

use std::env;

use devops_armory::cloud::gcp::auth::auth::{
    gcp_get_credentials_token_iam, gcp_get_credentials_token_sa,
};

/// Read a required variable and fail fast with an actionable message.
pub fn required(name: &str) -> String {
    match env::var(name) {
        Ok(value) if !value.trim().is_empty() => value.trim().to_string(),
        _ => panic!("{name} must be set (copy .env.example to .env and fill it in)"),
    }
}

/// Read an optional variable, falling back to `default` when unset or empty.
pub fn var_or(name: &str, default: &str) -> String {
    env::var(name)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Read a numeric variable, falling back to `default` when unset or empty.
pub fn parse_or<T: std::str::FromStr>(name: &str, default: T) -> T {
    match env::var(name) {
        Ok(value) if !value.trim().is_empty() => value
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("{name} must be a valid number")),
        _ => default,
    }
}

/// Comma-separated pod-name substrings. An empty value collects from all pods.
pub fn pod_phrases() -> Vec<String> {
    env::var("GKE_POD_PHRASES")
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|phrase| !phrase.is_empty())
        .map(str::to_string)
        .collect()
}

/// Remove empty optional env vars that some libraries treat as "set".
/// In particular, `gcp_auth::provider()` checks whether
/// `GOOGLE_APPLICATION_CREDENTIALS` is *present*, so an empty value (common
/// when compose interpolates an unset variable) would abort ADC discovery.
/// Must be called at the very start of `main`, before spawning any threads.
pub fn sanitize_env() {
    let empty_credentials = env::var("GOOGLE_APPLICATION_CREDENTIALS")
        .map(|value| value.trim().is_empty())
        .unwrap_or(false);
    if empty_credentials {
        // SAFETY: called synchronously before the async runtime or any other
        // threads exist, so no other thread can concurrently read the environment.
        unsafe { env::remove_var("GOOGLE_APPLICATION_CREDENTIALS") };
    }
}

/// Obtain a GKE bearer token:
/// - `GCP_TOKEN` uses a pre-issued token verbatim (useful for local testing);
/// - `GCP_AUTH_METHOD=iam` (default) reads Application Default Credentials,
///   including a ServiceAccount JSON mounted at `GOOGLE_APPLICATION_CREDENTIALS`;
/// - `GCP_AUTH_METHOD=service-account` uses `GCP_PROJECT` + `GCP_CREDENTIALS_PATH`.
pub async fn gcp_token() -> Result<String, std::io::Error> {
    if let Ok(token) = env::var("GCP_TOKEN") {
        if !token.trim().is_empty() {
            return Ok(token.trim().to_string());
        }
    }

    match var_or("GCP_AUTH_METHOD", "iam").to_lowercase().as_str() {
        "iam" => gcp_get_credentials_token_iam().await,
        "service-account" | "service_account" | "sa" => {
            let project = required("GCP_PROJECT");
            let credentials = required("GCP_CREDENTIALS_PATH");
            gcp_get_credentials_token_sa(Some(project), Some(credentials)).await
        }
        other => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("Unknown GCP_AUTH_METHOD '{other}' (use 'iam', 'service-account', or set GCP_TOKEN)"),
        )),
    }
}
