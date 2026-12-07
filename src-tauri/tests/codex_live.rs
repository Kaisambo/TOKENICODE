use tokenicode_lib::codex::{oauth::OAuth, relay::CodexBridge, token_store::TokenStore};

fn home() -> std::path::PathBuf {
    std::env::var("HOME").map(std::path::PathBuf::from).unwrap_or_else(|_| dirs::home_dir().unwrap())
}

#[tokio::test]
async fn live_relay_with_cli_request() {
    let path = home().join(".tokenicode/codex-auth.json");
    let oauth = OAuth::new(TokenStore::new(path)).unwrap();
    let bridge = CodexBridge::new(oauth).unwrap();
    let lease = bridge.acquire("test", None).await.unwrap();
    let url = format!("{}/v1/messages", lease.base_url());
    let key = lease.key();

    let file = "C:/Users/local/.tokenicode/cli-request.json";
    let raw = std::fs::read_to_string(file).unwrap();
    let body: serde_json::Value = serde_json::from_str(&raw).unwrap();
    eprintln!("[live] request {} bytes, stream={:?}, model={:?}", raw.len(), body.get("stream"), body.get("model"));

    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let t0 = std::time::Instant::now();
    let resp = tokio::time::timeout(std::time::Duration::from_secs(90), client.post(&url).header("x-api-key", key).json(&body).send()).await;
    match resp {
        Ok(Ok(r)) => {
            eprintln!("[live] relay status={} in {:?}", r.status(), t0.elapsed());
            let text = tokio::time::timeout(std::time::Duration::from_secs(90), r.text()).await;
            match text {
                Ok(Ok(t)) => eprintln!("[live] body ({} bytes): {}", t.len(), &t[..t.len().min(400)]),
                Ok(Err(e)) => eprintln!("[live] body err: {e}"),
                Err(_) => eprintln!("[live] body TIMEOUT"),
            }
        }
        Ok(Err(e)) => eprintln!("[live] send err: {e} in {:?}", t0.elapsed()),
        Err(_) => eprintln!("[live] send TIMEOUT in {:?}", t0.elapsed()),
    }
}
