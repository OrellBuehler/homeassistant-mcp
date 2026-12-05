mod common;

use common::{handshake, ws_mock, Step};
use homeassistant_mcp::hass::ws::HassWsClient;
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn authenticates_sends_the_command_and_resolves_the_result() {
    let mock = ws_mock(handshake(
        json!({"id": 1, "type": "result", "success": true, "result": [{"area_id": "kitchen"}]}),
    ))
    .await;
    let client = HassWsClient::new(&mock.url, "tok");
    let result = client
        .command("config/area_registry/list", json!(null))
        .await
        .unwrap();
    assert_eq!(result, json!([{"area_id": "kitchen"}]));
    let received = mock.received.lock().unwrap().clone();
    assert_eq!(received[0], json!({"type": "auth", "access_token": "tok"}));
    assert_eq!(received[1]["id"], 1);
    assert_eq!(received[1]["type"], "config/area_registry/list");
}

#[tokio::test]
async fn merges_payload_after_id_and_type() {
    let mock = ws_mock(handshake(
        json!({"id": 1, "type": "result", "success": true, "result": null}),
    ))
    .await;
    let client = HassWsClient::new(&mock.url, "tok");
    client.command("x", json!({"a": 1, "id": 7})).await.unwrap();
    let received = mock.received.lock().unwrap().clone();
    assert_eq!(received[1], json!({"id": 7, "type": "x", "a": 1}));
}

#[tokio::test]
async fn rejects_on_auth_invalid() {
    let mock = ws_mock(vec![
        Step::Send(json!({"type": "auth_required"})),
        Step::Recv,
        Step::Send(json!({"type": "auth_invalid", "message": "nope"})),
    ])
    .await;
    let err = HassWsClient::new(&mock.url, "bad")
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert_eq!(err.message, "Home Assistant authentication failed: nope");
}

#[tokio::test]
async fn auth_invalid_without_message_says_invalid_token() {
    let mock = ws_mock(vec![
        Step::Send(json!({"type": "auth_required"})),
        Step::Recv,
        Step::Send(json!({"type": "auth_invalid"})),
    ])
    .await;
    let err = HassWsClient::new(&mock.url, "bad")
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert_eq!(
        err.message,
        "Home Assistant authentication failed: invalid token"
    );
}

#[tokio::test]
async fn rejects_when_the_result_is_unsuccessful() {
    let mock = ws_mock(handshake(
        json!({"id": 1, "type": "result", "success": false, "error": {"message": "boom"}}),
    ))
    .await;
    let err = HassWsClient::new(&mock.url, "tok")
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert_eq!(err.message, "Home Assistant WebSocket error: boom");
}

#[tokio::test]
async fn attaches_the_error_code_to_an_unsuccessful_result() {
    let mock = ws_mock(handshake(json!({
        "id": 1,
        "type": "result",
        "success": false,
        "error": {"code": "ERR_NOT_FOUND", "message": "No prefs"}
    })))
    .await;
    let err = HassWsClient::new(&mock.url, "tok")
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert!(err.has_code("ERR_NOT_FOUND"));
}

#[tokio::test]
async fn unknown_error_when_the_error_object_is_missing() {
    let mock = ws_mock(handshake(
        json!({"id": 1, "type": "result", "success": false}),
    ))
    .await;
    let err = HassWsClient::new(&mock.url, "tok")
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert_eq!(err.message, "Home Assistant WebSocket error: unknown error");
}

#[tokio::test]
async fn rejects_on_timeout() {
    let mock = ws_mock(vec![Step::Hang]).await;
    let err = HassWsClient::with_timeout(&mock.url, "tok", Duration::from_millis(300))
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert_eq!(
        err.message,
        "Home Assistant WebSocket timed out after 300ms"
    );
}

#[tokio::test]
async fn rejects_when_the_socket_closes_before_a_result_arrives() {
    let mock = ws_mock(vec![
        Step::Send(json!({"type": "auth_ok"})),
        Step::Recv,
        Step::Close,
    ])
    .await;
    let err = HassWsClient::new(&mock.url, "tok")
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert_eq!(
        err.message,
        "Home Assistant WebSocket closed before a result was received"
    );
}

#[tokio::test]
async fn ignores_messages_for_other_ids() {
    let mock = ws_mock(vec![
        Step::Send(json!({"type": "auth_ok"})),
        Step::Recv,
        Step::Send(json!({"id": 2, "type": "result", "success": true, "result": "other"})),
        Step::Send(json!({"id": 1, "type": "result", "success": true, "result": 42})),
    ])
    .await;
    let result = HassWsClient::new(&mock.url, "tok")
        .command("x", json!(null))
        .await
        .unwrap();
    assert_eq!(result, json!(42));
}

#[tokio::test]
async fn rejects_invalid_json_messages() {
    let mock = ws_mock(vec![Step::SendRaw("{nope".into())]).await;
    let err = HassWsClient::new(&mock.url, "tok")
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert!(err
        .message
        .starts_with("Invalid Home Assistant WebSocket message: SyntaxError: "));
}

#[tokio::test]
async fn connection_refused_names_the_address() {
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let err = HassWsClient::new(&format!("ws://127.0.0.1:{port}/api/websocket"), "tok")
        .command("x", json!(null))
        .await
        .unwrap_err();
    assert!(err.message.contains("ECONNREFUSED"), "{}", err.message);
}

#[tokio::test]
async fn a_reply_without_result_is_undefined_for_the_callers_that_care() {
    let reply = || json!({"id": 1, "type": "result", "success": true});
    let client = |url: &str| HassWsClient::new(url, "tok");

    let mock = ws_mock(handshake(reply())).await;
    assert_eq!(
        client(&mock.url).command("x", json!(null)).await.unwrap(),
        json!(null)
    );

    let mock = ws_mock(handshake(reply())).await;
    assert_eq!(
        client(&mock.url)
            .command_opt("x", json!(null))
            .await
            .unwrap(),
        None
    );

    let mock = ws_mock(handshake(reply())).await;
    let err = client(&mock.url)
        .command_defined("x", json!(null))
        .await
        .unwrap_err();
    assert_eq!(err.name, "InvalidToolResult");
    assert!(err
        .message
        .starts_with("MCP error -32602: Invalid tools/call result"));

    let mock = ws_mock(handshake(
        json!({"id": 1, "type": "result", "success": true, "result": null}),
    ))
    .await;
    assert_eq!(
        client(&mock.url)
            .command_defined("x", json!(null))
            .await
            .unwrap(),
        json!(null)
    );
}
