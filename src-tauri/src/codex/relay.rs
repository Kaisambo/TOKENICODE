use super::{limits::LimitInfo, models, oauth::OAuth, sse, translate_request, translate_stream::{Projection, FullResponse}, upstream};
use axum::{body::{Body, Bytes, to_bytes}, extract::{ConnectInfo, State, Request}, http::{Method, StatusCode}, response::{IntoResponse, Response}, Router};
use futures_util::{StreamExt, pin_mut};
use rand::RngCore;
use serde_json::Value;
use std::{collections::HashMap, net::SocketAddr, sync::{Arc, Mutex}};
use tokio::{net::TcpListener, sync::{broadcast, OnceCell}, task::JoinHandle};

type Routes = Arc<Mutex<HashMap<String, Option<String>>>>;
#[derive(Clone)]
struct Transport { oauth: Arc<OAuth>, http: reqwest::Client, routes: Routes, endpoint: Arc<str>, limit_tx: broadcast::Sender<LimitInfo> }
struct Listener { url: String, task: JoinHandle<()> }
impl Drop for Listener { fn drop(&mut self) { self.task.abort(); } }
pub struct CodexBridge { transport: Transport, listener: OnceCell<Listener>, limit_tx: broadcast::Sender<LimitInfo> }
pub struct RouteLease { routes: Routes, key: String, url: String }
impl RouteLease {
    pub fn base_url(&self) -> &str { &self.url }
    pub fn key(&self) -> &str { &self.key }
}
impl Drop for RouteLease { fn drop(&mut self) { self.routes.lock().unwrap().remove(&self.key); } }
impl CodexBridge {
    pub fn new(oauth: Arc<OAuth>) -> Result<Self, &'static str> {
        let (limit_tx, _) = broadcast::channel(8);
        Ok(Self {
            transport: Transport { oauth, http: upstream::client()?, routes: Default::default(), endpoint: upstream::ENDPOINT.into(), limit_tx: limit_tx.clone() },
            listener: OnceCell::new(),
            limit_tx,
        })
    }
    pub fn subscribe(&self) -> broadcast::Receiver<LimitInfo> { self.limit_tx.subscribe() }
    pub async fn acquire(&self, _profile_id: &str, model_override: Option<&str>) -> Result<RouteLease, &'static str> {
        let server = self.listener.get_or_try_init(|| async {
            let socket = TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).await?;
            let url = format!("http://{}", socket.local_addr()?);
            let app = Router::new().fallback(handle).with_state(self.transport.clone());
            let task = tokio::spawn(async move { let _ = axum::serve(socket, app.into_make_service_with_connect_info::<SocketAddr>()).await; });
            Ok::<_, std::io::Error>(Listener { url, task })
        }).await.map_err(|_| "codex_listener_unavailable")?;
        let routes = self.transport.routes.clone();
        let mut bytes = [0u8; 24]; rand::rngs::OsRng.fill_bytes(&mut bytes);
        let key = format!("codex-{}", bytes.iter().map(|b| format!("{b:02x}")).collect::<String>());
        routes.lock().unwrap().insert(key.clone(), model_override.map(str::to_owned));
        Ok(RouteLease { routes, key, url: server.url.clone() })
    }
}
async fn handle(State(t): State<Transport>, ConnectInfo(peer): ConnectInfo<SocketAddr>, req: Request) -> Response {
    if !peer.ip().is_loopback() { return StatusCode::FORBIDDEN.into_response(); }
    if req.method() != Method::POST || req.uri().path() != "/v1/messages" { return StatusCode::NOT_FOUND.into_response(); }
    let key = req.headers().get("x-api-key").and_then(|v| v.to_str().ok()).unwrap_or_default();
    let Some(selection) = t.routes.lock().unwrap().get(key).cloned() else { return StatusCode::UNAUTHORIZED.into_response(); };
    log::info!("[relay] handle: method={} path={} key_ok", req.method(), req.uri().path());
    let Ok(bytes) = to_bytes(req.into_body(), 32 * 1024 * 1024).await else { return StatusCode::BAD_REQUEST.into_response(); };
    log::info!("[relay] handle: body {} bytes", bytes.len());
    let Ok(body) = serde_json::from_slice::<Value>(&bytes) else { return StatusCode::BAD_REQUEST.into_response(); };
    let Ok(model) = models::resolve_model(body["model"].as_str().unwrap_or_default(), selection.as_deref()) else { return StatusCode::BAD_REQUEST.into_response(); };
    let Ok(translated) = translate_request::translate(&body, model) else { return StatusCode::BAD_REQUEST.into_response(); };
    log::info!("[relay] handle: translated ok model={} stream={} calling upstream", model, body["stream"].as_bool().unwrap_or(false));
    if let Ok(dir) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        let _ = std::fs::write(format!("{dir}/.tokenicode/last-request.json"), &bytes);
    }
    let events = async_stream::try_stream! {
        let (response, limit) = upstream::send(&t.http, &t.endpoint, &t.oauth, translated).await.map_err(std::io::Error::other)?;
        if let Some(info) = limit { let _ = t.limit_tx.send(info); }
        let mut chunks = response.bytes_stream();
        let mut decoder = sse::Decoder::default(); let mut projection = Projection::new(model);
        let mut raw: Vec<u8> = Vec::new();
        while let Some(chunk) = chunks.next().await {
            let chunk = chunk.map_err(|_| std::io::Error::other("codex_stream_error"))?;
            raw.extend_from_slice(&chunk);
            for event in decoder.push(&chunk) {
                for e in projection.push(event.map_err(std::io::Error::other)?) { yield e; }
            }
        }
        if let Ok(dir) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
            let _ = std::fs::write(format!("{dir}/.tokenicode/last-codex-response.txt"), &raw);
        }
        for e in projection.finish() { yield e; }
    };
    if body["stream"].as_bool().unwrap_or(false) {
        let frames = events.map(|r: Result<Value, std::io::Error>| r.map(|e| Bytes::from(sse::frame(&e))));
        return ([("content-type", "text/event-stream"), ("cache-control", "no-cache")], Body::from_stream(frames)).into_response();
    }
    pin_mut!(events);
    let mut full = FullResponse::default();
    while let Some(event) = events.next().await { match event { Ok(e) => full.push(&e), Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response() } }
    ([("content-type", "application/json")], full.finish(model).to_string()).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codex::token_store::{TokenStore, Tokens};
    use serde_json::json;

    #[tokio::test]
    async fn relay_auth_and_response_formats() {
        let store_dir = tempfile::tempdir().unwrap();
        let store = TokenStore::new(store_dir.path().join("tokens"));
        store.save(&Tokens::new("fixture-access".into(), "fixture-refresh".into()).unwrap()).unwrap();
        let mut bridge = CodexBridge::new(OAuth::new(store).unwrap()).unwrap();
        let fake = Router::new().route("/responses", axum::routing::post(|req: Request| async move {
            assert_eq!(req.headers()["authorization"], "Bearer fixture-access");
            assert!(!req.headers().contains_key("x-api-key"));
            let data: Value = serde_json::from_slice(&to_bytes(req.into_body(), 8192).await.unwrap()).unwrap();
            assert_eq!(data["store"], false);
            assert_eq!(data["stream"], true);
            ([
                ("x-codex-primary-used-percent", "56"),
                ("x-codex-plan-type", "prolite"),
                ("x-codex-primary-reset-at", "1733500000"),
            ], "event: response.output_text.delta\ndata: {\"delta\":\"hello\"}\n\n")
        }));
        let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
        bridge.transport.endpoint = format!("http://{}/responses", socket.local_addr().unwrap()).into();
        bridge.transport.http = reqwest::Client::builder().no_proxy().build().unwrap();
        let server = tokio::spawn(async move { axum::serve(socket, fake).await.unwrap(); });
        let (a,b) = tokio::join!(bridge.acquire("one", None), bridge.acquire("two", None));
        let (a,b) = (a.unwrap(), b.unwrap());
        let mut limit_rx = bridge.subscribe();
        assert_eq!(a.base_url(), b.base_url()); assert_ne!(a.key(), b.key());
        let url = format!("{}/v1/messages?probe=1", a.base_url());
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let revoked = a.key().to_owned(); drop(a);
        assert_eq!(client.post(&url).header("x-api-key", revoked).body("{").send().await.unwrap().status(), 401);
        assert_eq!(client.post(&url).header("x-api-key", b.key()).body("{").send().await.unwrap().status(), 400);
        assert_eq!(client.get(&url).send().await.unwrap().status(), 404);
        for stream in [None, Some(false), Some(true)] {
            let mut input = json!({"model":"claude-haiku", "messages":[{"role":"user","content":"hello"}]});
            if let Some(flag) = stream { input["stream"] = flag.into(); }
            let response = client.post(&url).header("x-api-key", b.key()).json(&input).send().await.unwrap();
            assert_eq!(response.status(), 200);
            if stream == Some(true) {
                assert_eq!(response.headers()["content-type"], "text/event-stream");
                let text = response.text().await.unwrap();
                assert!(text.contains("event: message_stop")); assert!(text.contains("hello"));
            } else {
                assert_eq!(response.headers()["content-type"], "application/json");
                let message: Value = response.json().await.unwrap();
                assert_eq!(message["type"], "message"); assert_eq!(message["content"][0]["text"], "hello");
            }
        }
        let limit = tokio::time::timeout(std::time::Duration::from_secs(5), limit_rx.recv())
            .await
            .expect("a limit snapshot is broadcast within 5s")
            .expect("the limit channel is still open");
        assert_eq!(limit.primary_used_percent, Some(56.0));
        assert_eq!(limit.plan_type.as_deref(), Some("prolite"));
        assert_eq!(limit.primary_reset_at, Some(1733500000));
        server.abort();
    }
}
