use crate::error::{Error, Result};
use crate::js;
use reqwest::Method;
use serde_json::Value;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::time::{timeout_at, Instant};

pub const DEFAULT_TIMEOUT: Duration = Duration::from_millis(15000);

#[derive(Default)]
pub struct Http(OnceLock<reqwest::Client>);

impl Http {
    pub fn client(&self) -> &reqwest::Client {
        self.0.get_or_init(|| {
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
            reqwest::Client::builder().build().expect("http client")
        })
    }
}

#[derive(Clone)]
pub struct HassClient {
    pub base_url: String,
    pub token: String,
    pub timeout: Duration,
    http: Arc<Http>,
}

impl HassClient {
    pub fn new(base_url: &str, token: &str) -> Self {
        Self::with_timeout(base_url, token, DEFAULT_TIMEOUT)
    }

    pub fn with_timeout(base_url: &str, token: &str, timeout: Duration) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            token: token.to_string(),
            timeout,
            http: Arc::new(Http::default()),
        }
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        self.request(Method::GET, path, None).await
    }

    pub async fn post(&self, path: &str, body: Option<&Value>) -> Result<Value> {
        self.request(Method::POST, path, body).await
    }

    pub async fn put(&self, path: &str, body: Option<&Value>) -> Result<Value> {
        self.request(Method::PUT, path, body).await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.request(Method::DELETE, path, None).await
    }

    pub async fn request(&self, method: Method, path: &str, body: Option<&Value>) -> Result<Value> {
        let deadline = Instant::now() + self.timeout;
        let res = self.send(method, path, body, deadline).await?;
        if res.status().as_u16() == 204 {
            return Ok(serde_json::json!({"success": true}));
        }
        let is_json = res
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.contains("application/json"))
            .unwrap_or(false);
        let text = read_text(res, deadline).await?;
        if is_json {
            parse_json(&text)
        } else {
            Ok(Value::String(text))
        }
    }

    pub async fn get_text(&self, path: &str) -> Result<String> {
        self.request_text(Method::GET, path, None).await
    }

    pub async fn request_text(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<String> {
        let deadline = Instant::now() + self.timeout;
        let res = self.send(method, path, body, deadline).await?;
        read_text(res, deadline).await
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        deadline: Instant,
    ) -> Result<reqwest::Response> {
        let url = format!("{}{}", self.base_url, path);
        let mut builder = self.http.client().request(method, &url).header(
            reqwest::header::AUTHORIZATION,
            format!("Bearer {}", self.token),
        );
        if let Some(body) = body {
            builder = builder
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(js::stringify(body));
        }
        let res = match timeout_at(deadline, builder.send()).await {
            Err(_) => {
                return Err(Error::new(format!(
                    "Home Assistant request timed out after {}ms",
                    self.timeout.as_millis()
                )))
            }
            Ok(Err(e)) if e.is_builder() => {
                return Err(Error::named(
                    "TypeError",
                    format!("Failed to parse URL from {url}"),
                ))
            }
            Ok(Err(_)) => return Err(Error::named("TypeError", "fetch failed")),
            Ok(Ok(res)) => res,
        };
        if res.status().is_success() {
            return Ok(res);
        }
        let status = res.status();
        let text = read_text(res, deadline).await?;
        Err(Error::new(format!(
            "{} {}: {}",
            status.as_u16(),
            status.canonical_reason().unwrap_or(""),
            text
        )))
    }
}

async fn read_text(res: reqwest::Response, deadline: Instant) -> Result<String> {
    match timeout_at(deadline, res.bytes()).await {
        Err(_) => Err(Error::named(
            "TimeoutError",
            "The operation was aborted due to timeout",
        )),
        Ok(Err(_)) => Err(Error::named("TypeError", "terminated")),
        Ok(Ok(bytes)) => {
            let text = String::from_utf8_lossy(&bytes);
            Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
        }
    }
}

pub fn parse_json(text: &str) -> Result<Value> {
    js::parse(text).map_err(|e| json_error(text, &e))
}

pub fn json_error(text: &str, e: &serde_json::Error) -> Error {
    Error::named(
        "SyntaxError",
        js::v8_json_error(text).unwrap_or_else(|| e.to_string()),
    )
}
