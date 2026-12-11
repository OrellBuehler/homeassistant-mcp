#![allow(dead_code)]
use futures_util::{SinkExt, StreamExt};
use homeassistant_mcp::hass::rest::HassClient;
use homeassistant_mcp::hass::ws::HassWsClient;
use homeassistant_mcp::registry::{Ctx, Outcome, Registry};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, Request, Respond, ResponseTemplate};

pub struct Script(Mutex<VecDeque<(u16, String, Option<&'static str>)>>);

impl Respond for Script {
    fn respond(&self, _: &Request) -> ResponseTemplate {
        match self.0.lock().unwrap().pop_front() {
            Some((status, body, ct)) => match ct {
                Some(ct) => ResponseTemplate::new(status).set_body_raw(body, ct),
                None => ResponseTemplate::new(status).set_body_string(body),
            },
            None => ResponseTemplate::new(599).set_body_string("unscripted request"),
        }
    }
}

pub type Reply = (u16, String, Option<&'static str>);

pub fn ok(body: Value) -> Reply {
    (200, body.to_string(), Some("application/json"))
}

pub fn text(body: &str) -> Reply {
    (200, body.to_string(), Some("text/plain"))
}

pub fn status(code: u16, body: &str) -> Reply {
    (code, body.to_string(), Some("text/plain"))
}

pub enum Step {
    Send(Value),
    SendRaw(String),
    Recv,
    Close,
    Hang,
}

pub struct WsMock {
    pub url: String,
    pub received: Arc<Mutex<Vec<Value>>>,
}

pub async fn ws_mock(steps: Vec<Step>) -> WsMock {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/api/websocket", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(Vec::new()));
    let log = received.clone();
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else {
                return;
            };
            let Ok(mut ws) = tokio_tungstenite::accept_async(socket).await else {
                continue;
            };
            for step in &steps {
                match step {
                    Step::Send(v) => {
                        let _ = ws.send(Message::text(v.to_string())).await;
                    }
                    Step::SendRaw(s) => {
                        let _ = ws.send(Message::text(s.clone())).await;
                    }
                    Step::Recv => {
                        if let Some(Ok(Message::Text(t))) = ws.next().await {
                            if let Ok(v) = serde_json::from_str(t.as_str()) {
                                log.lock().unwrap().push(v);
                            }
                        }
                    }
                    Step::Close => {
                        let _ = ws.close(None).await;
                    }
                    Step::Hang => tokio::time::sleep(Duration::from_secs(30)).await,
                }
            }
        }
    });
    WsMock { url, received }
}

pub fn handshake(result: Value) -> Vec<Step> {
    vec![
        Step::Send(json!({"type": "auth_required"})),
        Step::Recv,
        Step::Send(json!({"type": "auth_ok"})),
        Step::Recv,
        Step::Send(result),
    ]
}

pub type WsReply = Result<Value, (Option<String>, String)>;
type Replies = Arc<Mutex<HashMap<String, VecDeque<WsReply>>>>;

pub fn result(v: Value) -> WsReply {
    Ok(v)
}

pub fn failure(code: Option<&str>, message: &str) -> WsReply {
    Err((code.map(str::to_string), message.to_string()))
}

pub struct Env {
    pub server: MockServer,
    pub registry: Registry,
    pub ws: Option<WsMock>,
}

pub async fn env(register: fn(&mut Registry)) -> Env {
    build(register, None).await
}

pub async fn env_ws(register: fn(&mut Registry), steps: Vec<Step>) -> Env {
    build(register, Some(ws_mock(steps).await)).await
}

async fn build(register: fn(&mut Registry), ws: Option<WsMock>) -> Env {
    let server = MockServer::start().await;
    let ws_url = ws
        .as_ref()
        .map(|w| w.url.clone())
        .unwrap_or_else(|| "ws://127.0.0.1:1/api/websocket".into());
    let ctx = Ctx::new(
        HassClient::new(&server.uri(), "test-token"),
        HassWsClient::new(&ws_url, "test-token"),
    );
    let mut registry = Registry::new(ctx);
    register(&mut registry);
    Env {
        server,
        registry,
        ws,
    }
}

impl Env {
    pub async fn script(&self, replies: Vec<Reply>) {
        Mock::given(any())
            .respond_with(Script(Mutex::new(replies.into())))
            .mount(&self.server)
            .await;
    }

    pub async fn call(&self, name: &str, args: Value) -> Outcome {
        let Some(log) = std::env::var_os("HASS_ENDPOINT_LOG") else {
            return self.registry.call(name, args.as_object().cloned()).await;
        };
        let rest_before = self.requests().await.len();
        let ws_before = self
            .ws
            .as_ref()
            .map_or(0, |w| w.received.lock().unwrap().len());
        let outcome = self.registry.call(name, args.as_object().cloned()).await;
        let mut lines = String::new();
        for r in &self.requests().await[rest_before..] {
            let query = r.url.query().unwrap_or("");
            lines += &format!("{name}\trest\t{}\t{}\t{query}\n", r.method, r.url.path());
        }
        if self.ws.is_some() {
            for command in &self.ws_received()[ws_before..] {
                let Some(object) = command.as_object() else {
                    continue;
                };
                let ty = object.get("type").and_then(Value::as_str).unwrap_or("");
                if ty == "auth" || ty.is_empty() {
                    continue;
                }
                let mut keys: Vec<&str> = object
                    .keys()
                    .map(String::as_str)
                    .filter(|k| *k != "id" && *k != "type")
                    .collect();
                keys.sort();
                lines += &format!("{name}\tws\t\t{ty}\t{}\n", keys.join(","));
            }
        }
        append(&log, &lines);
        outcome
    }

    pub async fn requests(&self) -> Vec<Request> {
        self.server.received_requests().await.unwrap()
    }

    pub async fn calls(&self) -> Vec<String> {
        self.requests()
            .await
            .iter()
            .map(|r| format!("{} {}", r.method, r.url.path()))
            .collect()
    }

    pub async fn body(&self, index: usize) -> Value {
        serde_json::from_slice(&self.requests().await[index].body).unwrap()
    }

    pub fn ws_received(&self) -> Vec<Value> {
        self.ws.as_ref().unwrap().received.lock().unwrap().clone()
    }
}

fn append(log: &std::ffi::OsStr, lines: &str) {
    use std::io::Write;
    if let Some(dir) = std::path::Path::new(log).parent() {
        std::fs::create_dir_all(dir).unwrap();
    }
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .unwrap()
        .write_all(lines.as_bytes())
        .unwrap();
}

pub fn log_tools(names: &[&str]) {
    if let Some(log) = std::env::var_os("HASS_ENDPOINT_LOG") {
        let lines: String = names.iter().map(|n| format!("{n}\t\t\t\t\n")).collect();
        append(&log, &lines);
    }
}

pub fn parsed(outcome: &Outcome) -> Value {
    serde_json::from_str(&outcome.text).unwrap_or(json!(null))
}

pub async fn env_routed(register: fn(&mut Registry), script: Vec<(&str, WsReply)>) -> Env {
    let replies: Replies = Arc::new(Mutex::new(HashMap::new()));
    for (ty, reply) in script {
        replies
            .lock()
            .unwrap()
            .entry(ty.to_string())
            .or_default()
            .push_back(reply);
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/api/websocket", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(Vec::new()));
    let log = received.clone();
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else {
                return;
            };
            let Ok(mut ws) = tokio_tungstenite::accept_async(socket).await else {
                continue;
            };
            let _ = ws
                .send(Message::text(json!({"type": "auth_required"}).to_string()))
                .await;
            let _ = ws.next().await;
            let _ = ws
                .send(Message::text(json!({"type": "auth_ok"}).to_string()))
                .await;
            let Some(Ok(Message::Text(t))) = ws.next().await else {
                continue;
            };
            let Ok(cmd) = serde_json::from_str::<Value>(t.as_str()) else {
                continue;
            };
            log.lock().unwrap().push(cmd.clone());
            let ty = cmd["type"].as_str().unwrap_or("").to_string();
            let reply = {
                let mut map = replies.lock().unwrap();
                match map.get_mut(&ty) {
                    Some(q) if q.len() > 1 => q.pop_front(),
                    Some(q) => q.front().cloned(),
                    None => None,
                }
            };
            let out = match reply {
                Some(Ok(v)) => {
                    json!({"id": cmd["id"], "type": "result", "success": true, "result": v})
                }
                Some(Err((code, message))) => {
                    json!({"id": cmd["id"], "type": "result", "success": false, "error": {"code": code, "message": message}})
                }
                None => {
                    json!({"id": cmd["id"], "type": "result", "success": false, "error": {"code": "unknown_command", "message": "Unknown command."}})
                }
            };
            let _ = ws.send(Message::text(out.to_string())).await;
        }
    });
    let server = MockServer::start().await;
    let ctx = Ctx::new(
        HassClient::new(&server.uri(), "test-token"),
        HassWsClient::new(&url, "test-token"),
    );
    let mut registry = Registry::new(ctx);
    register(&mut registry);
    Env {
        server,
        registry,
        ws: Some(WsMock { url, received }),
    }
}

impl Env {
    pub fn sent(&self) -> Vec<Value> {
        self.ws_received()
            .into_iter()
            .map(|mut v| {
                v.as_object_mut().unwrap().remove("id");
                v
            })
            .collect()
    }

    pub fn types(&self) -> Vec<String> {
        self.ws_received()
            .iter()
            .map(|c| c["type"].as_str().unwrap().to_string())
            .collect()
    }

    pub fn command(&self, ty: &str) -> Option<Value> {
        self.ws_received().into_iter().find(|c| c["type"] == ty)
    }

    pub fn last(&self) -> Value {
        let mut c = self.ws_received().last().unwrap().clone();
        c.as_object_mut().unwrap().remove("id");
        c
    }
}
