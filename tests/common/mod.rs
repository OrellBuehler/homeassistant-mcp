#![allow(dead_code)]
use futures_util::{SinkExt, StreamExt};
use homeassistant_mcp::hass::rest::HassClient;
use homeassistant_mcp::hass::ws::HassWsClient;
use homeassistant_mcp::registry::{Ctx, Outcome, Registry};
use serde_json::{json, Value};
use std::collections::VecDeque;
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
        self.registry.call(name, args.as_object().cloned()).await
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

pub fn parsed(outcome: &Outcome) -> Value {
    serde_json::from_str(&outcome.text).unwrap_or(json!(null))
}
