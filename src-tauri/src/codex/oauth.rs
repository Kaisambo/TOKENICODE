use super::token_store::{TokenStore, Tokens};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::Client;
use serde::Serialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tokio::{sync::Mutex, time::{sleep, timeout}};

const ISSUER: &str = "https://auth.openai.com";
const CLIENT: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Serialize)]
#[serde(rename_all="camelCase")]
pub struct Login { pub verification_uri: String, pub user_code: String }
#[derive(Serialize)]
#[serde(rename_all="camelCase")]
pub struct Status { pub logged_in: bool, pub pending: bool, pub account_id: Option<String>, pub error: Option<&'static str> }
#[derive(Default)]
struct Flow { login: Option<Login>, error: Option<&'static str> }

pub struct OAuth {
    issuer: String, http: Client, store: TokenStore,
    flow: Mutex<Flow>, update: Mutex<()>,
}
fn claims(token: &str) -> Value {
    token.split('.').nth(1).and_then(|s|URL_SAFE_NO_PAD.decode(s.trim_end_matches('=')).ok())
        .and_then(|v|serde_json::from_slice(&v).ok()).unwrap_or_default()
}
fn expiring(payload: &Value, now: i64) -> bool {
    payload["exp"].as_f64().is_some_and(|exp|exp <= (now + 120) as f64)
}
fn account(payload:&Value)->Option<String> {
    payload["https://api.openai.com/auth"]["chatgpt_account_id"].as_str().filter(|s|!s.is_empty()).map(str::to_owned)
}
pub struct Credentials { pub(crate) access:String, pub(crate) account:Option<String>, pub(crate) residency:Option<String> }
impl Credentials {
    fn from_token(token:&str)->Self {
        let c=claims(token); let a=&c["https://api.openai.com/auth"];
        let residency=a.get("chatgpt_data_residency").filter(|v|!v.is_null()).or_else(||a.get("chatgpt_compute_residency")).and_then(Value::as_str).map(str::trim).filter(|s|!s.is_empty()).map(str::to_owned);
        Self{access:token.into(),account:account(&c),residency}
    }
}
impl OAuth {
    pub fn new(store:TokenStore)->Result<Arc<Self>> {
        let http=Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(30)).build().map_err(|_|"codex_client_error")?;
        Ok(Arc::new(Self{issuer:ISSUER.into(),http,store,flow:Mutex::default(),update:Mutex::default()}))
    }
    pub async fn status(&self)->Status {
        let flow=self.flow.lock().await; let stored=self.store.load();
        Status{logged_in:matches!(stored,Ok(Some(_))), pending:flow.login.is_some(), error:if stored.is_err(){Some("codex_store_error")}else{flow.error},account_id:stored.ok().flatten().and_then(|t|account(&claims(t.access_token())))}
    }
    async fn form(&self,fields:&[(&str,&str)],err:&'static str)->Result<Value>{
        let resp=self.http.post(format!("{}/oauth/token",self.issuer)).form(fields).send().await.map_err(|_|err)?;
        if resp.status()!=200{return Err(err)} resp.json().await.map_err(|_|err)
    }
    pub async fn start_login(self:&Arc<Self>)->Result<Login> {
        let mut flow=self.flow.lock().await;
        if let Some(login)=&flow.login{return Ok(login.clone())}
        let err="codex_device_request_failed";
        let resp=self.http.post(format!("{}/api/accounts/deviceauth/usercode",self.issuer)).json(&json!({"client_id":CLIENT})).send().await.map_err(|_|err)?;
        if resp.status()!=200{return Err(err)}
        let data:Value=resp.json().await.map_err(|_|err)?;
        let field=|k:&str|data[k].as_str().filter(|v|!v.is_empty()).map(str::to_owned).ok_or("codex_device_incomplete");
        let device=field("device_auth_id")?;
        let login=Login{verification_uri:format!("{}/codex/device",self.issuer),user_code:field("user_code")?};
        let interval=data["interval"].as_u64().or_else(||data["interval"].as_str()?.parse().ok()).unwrap_or(5).clamp(3,901);
        flow.error=None; flow.login=Some(login.clone());
        let this=self.clone();let code=login.user_code.clone();
        tokio::spawn(async move {
            let result=timeout(Duration::from_secs(900),this.poll(&device,&code,Duration::from_secs(interval))).await.unwrap_or(Err("codex_login_timeout"));
            let mut flow=this.flow.lock().await;flow.login=None;flow.error=result.err();
        });
        Ok(login)
    }
    async fn poll(&self,device:&str,user:&str,interval:Duration)->Result<()> {
        loop {
            sleep(interval).await;
            let resp=self.http.post(format!("{}/api/accounts/deviceauth/token",self.issuer)).json(&json!({"device_auth_id":device,"user_code":user})).send().await.map_err(|_|"codex_poll_failed")?;
            if resp.status()!=200{continue}
            let d:Value=resp.json().await.map_err(|_|"codex_device_incomplete")?;
            let field=|k:&str|d[k].as_str().filter(|s|!s.is_empty()).ok_or("codex_device_incomplete");
            let callback=format!("{}/deviceauth/callback",self.issuer);
            let err="codex_token_exchange_failed";
            let t=self.form(&[("grant_type","authorization_code"),("client_id",CLIENT),("code",field("authorization_code")?),("code_verifier",field("code_verifier")?),("redirect_uri",&callback)],err).await?;
            let tokens=Tokens::new(t["access_token"].as_str().unwrap_or_default().into(),t["refresh_token"].as_str().unwrap_or_default().into()).map_err(|_|err)?;
            let _guard=self.update.lock().await;
            return self.store.save(&tokens).map_err(|_|"codex_store_error");
        }
    }
    pub async fn upstream_credentials(&self)->Result<Credentials>{
        log::info!("[relay] cred: locking update");
        let _guard=self.update.lock().await;
        log::info!("[relay] cred: locked, loading store");
        let mut stored=self.store.load().map_err(|_|"codex_store_error")?.ok_or("codex_not_logged_in")?;
        log::info!("[relay] cred: loaded, checking expiry");
        if expiring(&claims(stored.access_token()),chrono::Utc::now().timestamp()) {
            let err="codex_refresh_failed";
            log::info!("[relay] cred: refreshing");
            let t=self.form(&[("grant_type","refresh_token"),("client_id",CLIENT),("refresh_token",stored.refresh_token())],err).await?;
            stored=stored.refreshed(t["access_token"].as_str().unwrap_or_default().into(),t["refresh_token"].as_str().map(str::to_owned)).map_err(|_|err)?;
            self.store.save(&stored).map_err(|_|"codex_store_error")?;
        }
        log::info!("[relay] cred: returning credentials");
        Ok(Credentials::from_token(stored.access_token()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // A private mock issuer: never substitute an issuer supplied by the UI.
    async fn issuer(replies: Vec<(&'static str, &'static str, Value)>) -> (String,tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncBufReadExt,AsyncReadExt,AsyncWriteExt,BufReader};
        let server=tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url=format!("http://{}",server.local_addr().unwrap());
        let task=tokio::spawn(async move {
            let mut bodies=vec![];
            for (path,status,body) in replies {
                let (socket,_)=server.accept().await.unwrap(); let mut reader=BufReader::new(socket);
                let mut line=String::new();reader.read_line(&mut line).await.unwrap();assert_eq!(line.split_whitespace().take(2).collect::<Vec<_>>(),["POST",path]);
                let mut len=0;loop {line.clear();assert_ne!(reader.read_line(&mut line).await.unwrap(),0);if line=="\r\n" {break} if let Some(v)=line.to_lowercase().strip_prefix("content-length:"){len=v.trim().parse().unwrap();}}
                let mut bytes=vec![0;len];reader.read_exact(&mut bytes).await.unwrap();bodies.push(String::from_utf8(bytes).unwrap());
                let payload=body.to_string();reader.get_mut().write_all(format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{payload}",payload.len()).as_bytes()).await.unwrap();
            }
            bodies
        });(url,task)
    }
    fn local(store:TokenStore,url:String)->Arc<OAuth> {
        Arc::new(OAuth{issuer:url,http:Client::builder().no_proxy().build().unwrap(),store,flow:Mutex::default(),update:Mutex::default()})
    }
    #[tokio::test]
    async fn two_logins_share_pending_flow_then_exchange() {
        let dir=tempfile::tempdir().unwrap();let (url,server)=issuer(vec![
            ("/api/accounts/deviceauth/usercode","200 OK",json!({"user_code":"test-user","device_auth_id":"test-device","interval":1})),
            ("/api/accounts/deviceauth/token","403 Forbidden",json!({})),
            ("/api/accounts/deviceauth/token","200 OK",json!({"authorization_code":"test-code","code_verifier":"test-verifier"})),
            ("/oauth/token","200 OK",json!({"access_token":"test-access","refresh_token":"test-refresh"})),
        ]).await;
        let oauth=local(TokenStore::new(dir.path().join("tokens")),url);let (a,b)=tokio::join!(oauth.start_login(),oauth.start_login());
        assert_eq!(a.unwrap().user_code,b.unwrap().user_code);assert!(oauth.status().await.pending);
        let bodies=timeout(Duration::from_secs(15),server).await.unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&bodies[0]).unwrap(),json!({"client_id":CLIENT}));
        assert_eq!(serde_json::from_str::<Value>(&bodies[1]).unwrap(),json!({"device_auth_id":"test-device","user_code":"test-user"}));assert_eq!(bodies[1],bodies[2]);
        assert!(bodies[3].contains("code_verifier=test-verifier"));assert!(bodies[3].contains("grant_type=authorization_code"));
        timeout(Duration::from_secs(2),async {while oauth.status().await.pending{tokio::task::yield_now().await;}}).await.unwrap();
        assert!(oauth.status().await.logged_in);assert_eq!(oauth.upstream_credentials().await.unwrap().access,"test-access");
    }
    #[tokio::test]
    async fn concurrent_successful_refresh_posts_once() {
        let dir=tempfile::tempdir().unwrap();let store=TokenStore::new(dir.path().join("tokens"));
        store.save(&Tokens::new(format!("x.{}.x",URL_SAFE_NO_PAD.encode(br#"{"exp":0}"#)),"fake-r".into()).unwrap()).unwrap();
        let (url,server)=issuer(vec![("/oauth/token","200 OK",json!({"access_token":"next"}))]).await;let oauth=local(store,url);
        let (a,b)=tokio::join!(oauth.upstream_credentials(),oauth.upstream_credentials());assert_eq!(a.unwrap().access,"next");assert_eq!(b.unwrap().access,"next");
        assert!(server.await.unwrap()[0].contains("refresh_token=fake-r"));assert_eq!(oauth.store.load().unwrap().unwrap().refresh_token(),"fake-r");
    }
    #[tokio::test]
    async fn rejected_refresh_leaves_file_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tokens");
        let store = TokenStore::new(path.clone());
        let expired = format!("x.{}.x", URL_SAFE_NO_PAD.encode(br#"{"exp":0}"#));
        store.save(&Tokens::new(expired, "fake-refresh".into()).unwrap()).unwrap();
        let before = std::fs::read(&path).unwrap();
        let (url, server) = issuer(vec![("/oauth/token", "401 Unauthorized", json!({"error":"invalid_grant"}))]).await;
        let oauth = local(store, url);
        assert!(matches!(oauth.upstream_credentials().await, Err("codex_refresh_failed")));
        assert_eq!(server.await.unwrap().len(), 1);
        assert_eq!(std::fs::read(path).unwrap(), before);
    }

    #[tokio::test]
    async fn rejected_exchange_clears_pending_without_overwriting_account() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("tokens");
        let store = TokenStore::new(path.clone());
        store.save(&Tokens::new("old-access".into(), "old-refresh".into()).unwrap()).unwrap();
        let before = std::fs::read(&path).unwrap();
        let (url, server) = issuer(vec![
            ("/api/accounts/deviceauth/usercode", "200 OK", json!({"user_code":"test-user","device_auth_id":"test-device","interval":3})),
            ("/api/accounts/deviceauth/token", "200 OK", json!({"authorization_code":"code","code_verifier":"verifier"})),
            ("/oauth/token", "400 Bad Request", json!({"error":"invalid_grant"})),
        ]).await;
        let oauth = local(store, url);
        oauth.start_login().await.unwrap();
        timeout(Duration::from_secs(10), async {
            while oauth.status().await.pending { sleep(Duration::from_millis(10)).await; }
        }).await.unwrap();
        let status = oauth.status().await;
        assert_eq!(status.error, Some("codex_token_exchange_failed"));
        assert!(status.logged_in);
        assert_eq!(std::fs::read(path).unwrap(), before);
        assert_eq!(server.await.unwrap().len(), 3);
    }

    #[test]
    fn refresh_boundary_and_claims(){
        assert!(expiring(&json!({"exp":220}),100));assert!(!expiring(&json!({"exp":221}),100));
        let token=format!("x.{}.x",URL_SAFE_NO_PAD.encode(br#"{"https://api.openai.com/auth":{"chatgpt_compute_residency":" eu ","chatgpt_account_id":"acct"}}"#));
        let cred=Credentials::from_token(&token);assert_eq!(cred.account.as_deref(),Some("acct"));assert_eq!(cred.residency.as_deref(),Some("eu"));assert_eq!(cred.access,token);
    }
}
