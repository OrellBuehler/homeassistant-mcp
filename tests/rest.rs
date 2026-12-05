mod common;

use homeassistant_mcp::hass::rest::HassClient;
use serde_json::json;
use std::time::Duration;
use wiremock::matchers::{header, header_exists, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn json_reply(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.to_string(), "application/json")
}

#[tokio::test]
async fn sends_bearer_header_against_normalized_base_url() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/states"))
        .and(header("authorization", "Bearer secret-token"))
        .respond_with(json_reply(json!({"ok": 1})))
        .expect(1)
        .mount(&server)
        .await;
    let client = HassClient::new(&format!("{}/", server.uri()), "secret-token");
    assert_eq!(client.get("/api/states").await.unwrap(), json!({"ok": 1}));
}

#[tokio::test]
async fn adds_content_type_for_bodies_only() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/template"))
        .and(header("content-type", "application/json"))
        .respond_with(json_reply(json!({})))
        .expect(1)
        .mount(&server)
        .await;
    let client = HassClient::new(&server.uri(), "tok");
    Mock::given(method("GET"))
        .respond_with(json_reply(json!({})))
        .mount(&server)
        .await;
    client
        .post("/api/template", Some(&json!({})))
        .await
        .unwrap();
    client.get("/api/states").await.unwrap();
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests[0].body, b"{}");
    assert!(!requests[1].headers.contains_key("content-type"));
}

#[tokio::test]
async fn returns_success_for_204() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    let client = HassClient::new(&server.uri(), "tok");
    assert_eq!(
        client.post("/api/services/x/y", None).await.unwrap(),
        json!({"success": true})
    );
}

#[tokio::test]
async fn parses_json_and_returns_text_otherwise() {
    let server = MockServer::start().await;
    Mock::given(path("/api/config"))
        .respond_with(json_reply(json!({"a": 1})))
        .mount(&server)
        .await;
    Mock::given(path("/api/error_log"))
        .respond_with(ResponseTemplate::new(200).set_body_raw("plain", "text/plain"))
        .mount(&server)
        .await;
    let client = HassClient::new(&server.uri(), "tok");
    assert_eq!(client.get("/api/config").await.unwrap(), json!({"a": 1}));
    assert_eq!(client.get("/api/error_log").await.unwrap(), json!("plain"));
}

#[tokio::test]
async fn throws_with_status_reason_and_body_on_non_2xx() {
    let server = MockServer::start().await;
    Mock::given(header_exists("authorization"))
        .respond_with(ResponseTemplate::new(401).set_body_string("bad token"))
        .mount(&server)
        .await;
    let client = HassClient::new(&server.uri(), "tok");
    let err = client.get("/api/states").await.unwrap_err();
    assert_eq!(err.to_string(), "Error: 401 Unauthorized: bad token");
}

#[tokio::test]
async fn translates_a_timeout_into_a_clear_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(json_reply(json!({})).set_delay(Duration::from_secs(5)))
        .mount(&server)
        .await;
    let client = HassClient::with_timeout(&server.uri(), "tok", Duration::from_millis(200));
    let err = client.get("/api/states").await.unwrap_err();
    assert_eq!(err.message, "Home Assistant request timed out after 200ms");
}

#[tokio::test]
async fn fetch_text_returns_raw_body_and_throws_on_non_2xx() {
    let server = MockServer::start().await;
    Mock::given(path("/api/error_log"))
        .respond_with(ResponseTemplate::new(200).set_body_string("log line"))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(path("/api/error_log"))
        .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
        .mount(&server)
        .await;
    let client = HassClient::new(&server.uri(), "tok");
    assert_eq!(client.get_text("/api/error_log").await.unwrap(), "log line");
    let err = client.get_text("/api/error_log").await.unwrap_err();
    assert!(err.message.starts_with("500 Internal Server Error: boom"));
}

#[tokio::test]
async fn network_failure_is_a_fetch_failed_type_error() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let client = HassClient::new(&format!("http://127.0.0.1:{port}"), "tok");
    let err = client.get("/api/states").await.unwrap_err();
    assert_eq!(err.to_string(), "TypeError: fetch failed");
}
