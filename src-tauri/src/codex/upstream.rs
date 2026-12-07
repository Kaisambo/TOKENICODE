use super::limits;
use super::oauth::OAuth;
use reqwest::{Client, Response};
use serde_json::Value;

pub(super) const ENDPOINT: &str = "https://chatgpt.com/backend-api/codex/responses";

/// Construct the request from scratch: neither loopback headers nor the routing
/// key belong on the upstream connection. Do not follow redirects with credentials.
pub(super) fn client() -> Result<Client, &'static str> {
    Client::builder().redirect(reqwest::redirect::Policy::none())
        .connect_timeout(std::time::Duration::from_secs(30))
        .build().map_err(|_| "codex_client_error")
}

pub(super) async fn send(client: &Client, endpoint: &str, auth: &OAuth, mut body: Value) -> Result<(Response, Option<limits::LimitInfo>), &'static str> {
    let credentials = auth.upstream_credentials().await?;
    body["stream"] = true.into();
    body["store"] = false.into();
    let mut request = client.post(endpoint).bearer_auth(credentials.access)
        .header("originator", "claude-code-shell")
        .header("User-Agent", "claude-code-shell/0.1");
    if let Some(account) = credentials.account { request = request.header("ChatGPT-Account-ID", account); }
    if let Some(region) = credentials.residency { request = request.header("x-openai-internal-codex-residency", region); }
    let response = request.json(&body).send().await.map_err(|_| "codex_upstream_error")?;
    log::info!("[relay] upstream status={}", response.status());
    for (k, v) in response.headers() {
        let k = k.as_str();
        if k.starts_with("x-codex") || k == "content-type" { log::info!("[relay] header {}: {:?}", k, v); }
    }
    let limit = limits::parse(response.headers());
    if !response.status().is_success() { return Err("codex_upstream_error"); }
    Ok((response, limit))
}
