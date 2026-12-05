use crate::error::{Error, Result};
use crate::hass::rest::{json_error, DEFAULT_TIMEOUT};
use crate::js;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Map, Value};
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::error::ProtocolError;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};
use tokio_tungstenite::Connector;

const COMMAND_ID: i64 = 1;

#[derive(Clone)]
pub struct HassWsClient {
    pub ws_url: String,
    pub token: String,
    pub timeout: Duration,
}

impl HassWsClient {
    pub fn new(ws_url: &str, token: &str) -> Self {
        Self::with_timeout(ws_url, token, DEFAULT_TIMEOUT)
    }

    pub fn with_timeout(ws_url: &str, token: &str, timeout: Duration) -> Self {
        Self {
            ws_url: ws_url.to_string(),
            token: token.to_string(),
            timeout,
        }
    }

    pub async fn command_bare(&self, ty: &str) -> Result<Value> {
        self.command(ty, Value::Null).await
    }

    pub async fn command(&self, ty: &str, payload: Value) -> Result<Value> {
        Ok(self.command_opt(ty, payload).await?.unwrap_or(Value::Null))
    }

    pub async fn command_defined(&self, ty: &str, payload: Value) -> Result<Value> {
        self.command_opt(ty, payload)
            .await?
            .ok_or_else(Error::invalid_result)
    }

    pub async fn command_opt(&self, ty: &str, payload: Value) -> Result<Option<Value>> {
        let mut message = Map::new();
        message.insert("id".into(), json!(COMMAND_ID));
        message.insert("type".into(), json!(ty));
        if let Value::Object(extra) = payload {
            for (k, v) in extra {
                message.insert(k, v);
            }
        }
        match tokio::time::timeout(self.timeout, self.run(Value::Object(message))).await {
            Ok(result) => result,
            Err(_) => Err(Error::new(format!(
                "Home Assistant WebSocket timed out after {}ms",
                self.timeout.as_millis()
            ))),
        }
    }

    async fn run(&self, command: Value) -> Result<Option<Value>> {
        if url::Url::parse(&self.ws_url).is_err() {
            return Err(Error::named(
                "SyntaxError",
                format!("Invalid URL: {}", self.ws_url),
            ));
        }
        let connector = if self.ws_url.starts_with("wss:") {
            Some(Connector::Rustls(tls_config()))
        } else {
            None
        };
        let (mut stream, _) = tokio_tungstenite::connect_async_tls_with_config(
            self.ws_url.as_str(),
            None,
            false,
            connector,
        )
        .await
        .map_err(|e| connection_error(&e, &self.ws_url))?;

        let mut closed_by_peer = false;
        let result = loop {
            let raw = match stream.next().await {
                Some(Ok(Message::Close(_))) => {
                    closed_by_peer = true;
                    break Err(closed());
                }
                None => break Err(closed()),
                Some(Err(WsError::ConnectionClosed))
                | Some(Err(WsError::AlreadyClosed))
                | Some(Err(WsError::Protocol(_))) => break Err(closed()),
                Some(Err(e)) => break Err(connection_error(&e, &self.ws_url)),
                Some(Ok(Message::Text(text))) => text.as_str().to_string(),
                Some(Ok(Message::Binary(bytes))) => String::from_utf8_lossy(&bytes).into_owned(),
                Some(Ok(_)) => continue,
            };
            let msg = match js::parse(&raw) {
                Ok(v) => v,
                Err(e) => {
                    break Err(Error::new(format!(
                        "Invalid Home Assistant WebSocket message: {}",
                        json_error(&raw, &e)
                    )))
                }
            };
            match msg.get("type").and_then(Value::as_str) {
                Some("auth_required") => {
                    let auth = json!({"type": "auth", "access_token": self.token});
                    if stream
                        .send(Message::text(js::stringify(&auth)))
                        .await
                        .is_err()
                    {
                        break Err(closed());
                    }
                }
                Some("auth_invalid") => {
                    let reason = match msg.get("message") {
                        None | Some(Value::Null) => "invalid token".to_string(),
                        Some(v) => js::to_js_string(v),
                    };
                    break Err(Error::new(format!(
                        "Home Assistant authentication failed: {reason}"
                    )));
                }
                Some("auth_ok") => {
                    if stream
                        .send(Message::text(js::stringify(&command)))
                        .await
                        .is_err()
                    {
                        break Err(closed());
                    }
                }
                Some("result") if msg.get("id").and_then(Value::as_i64) == Some(COMMAND_ID) => {
                    if truthy(msg.get("success")) {
                        break Ok(msg.get("result").cloned());
                    }
                    let error = msg.get("error");
                    let text = match error.and_then(|e| e.get("message")) {
                        None | Some(Value::Null) => "unknown error".to_string(),
                        Some(v) => js::to_js_string(v),
                    };
                    let mut e = Error::new(format!("Home Assistant WebSocket error: {text}"));
                    if let Some(Value::String(code)) = error.and_then(|e| e.get("code")) {
                        if !code.is_empty() {
                            e = e.with_code(code.clone());
                        }
                    }
                    break Err(e);
                }
                _ => {}
            }
        };
        let _ = tokio::time::timeout(Duration::from_secs(1), async {
            if closed_by_peer {
                while stream.next().await.is_some() {}
            } else {
                let _ = stream.close(None).await;
            }
        })
        .await;
        result
    }
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn closed() -> Error {
    Error::new("Home Assistant WebSocket closed before a result was received")
}

fn tls_config() -> Arc<rustls::ClientConfig> {
    use rustls_platform_verifier::ConfigVerifierExt;
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    Arc::new(rustls::ClientConfig::with_platform_verifier().expect("tls config"))
}

fn connection_error(e: &WsError, url: &str) -> Error {
    let text = match e {
        WsError::Http(response) => format!(
            "Error: Unexpected server response: {}",
            response.status().as_u16()
        ),
        WsError::Protocol(ProtocolError::HandshakeIncomplete) => "Error: socket hang up".into(),
        WsError::Io(io) if io.kind() == std::io::ErrorKind::UnexpectedEof => {
            "Error: socket hang up".into()
        }
        WsError::Io(io) if io.kind() == std::io::ErrorKind::ConnectionReset => {
            "Error: read ECONNRESET".into()
        }
        WsError::Io(io) if io.kind() == std::io::ErrorKind::ConnectionRefused => {
            let target = url::Url::parse(url)
                .ok()
                .map(|u| {
                    format!(
                        "{}:{}",
                        u.host_str().unwrap_or(""),
                        u.port_or_known_default().unwrap_or(0)
                    )
                })
                .unwrap_or_default();
            format!("Error: connect ECONNREFUSED {target}")
        }
        other => format!("Error: {other}"),
    };
    Error::new(format!("Home Assistant WebSocket connection error: {text}"))
}
