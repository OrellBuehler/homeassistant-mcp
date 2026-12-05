mod common;

use common::{env, env_ws, handshake, ok, parsed};
use homeassistant_mcp::tools::raw::register;
use serde_json::json;

#[tokio::test]
async fn ws_command_forwards_the_type_and_payload() {
    let e = env_ws(
        register,
        handshake(
            json!({"id": 1, "type": "result", "success": true, "result": [{"floor_id": "eg"}]}),
        ),
    )
    .await;
    let out = e
        .call(
            "ws_command",
            json!({"type": "config/floor_registry/update", "payload": {"floor_id": "eg", "name": "EG"}}),
        )
        .await;
    let sent = e.ws_received();
    assert_eq!(
        sent[1],
        json!({"id": 1, "type": "config/floor_registry/update", "floor_id": "eg", "name": "EG"})
    );
    assert_eq!(parsed(&out), json!([{"floor_id": "eg"}]));
}

#[tokio::test]
async fn ws_command_defaults_to_an_empty_payload() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true, "result": []})),
    )
    .await;
    e.call("ws_command", json!({"type": "config/floor_registry/list"}))
        .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "config/floor_registry/list"})
    );
}

#[tokio::test]
async fn ws_command_surfaces_command_errors() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": false, "error": {"message": "unknown_command"}})),
    )
    .await;
    let out = e.call("ws_command", json!({"type": "nope"})).await;
    assert!(out.is_error);
    assert!(out.text.contains("unknown_command"));
}

#[tokio::test]
async fn ws_command_without_a_result_is_a_protocol_error() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true})),
    )
    .await;
    let out = e.call("ws_command", json!({"type": "x/y"})).await;
    assert!(out.protocol);
    assert!(out
        .text
        .starts_with("MCP error -32602: Invalid tools/call result: [\n  {"));
}

#[tokio::test]
async fn ws_command_with_a_null_result_is_null() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true, "result": null})),
    )
    .await;
    let out = e.call("ws_command", json!({"type": "x/y"})).await;
    assert!(!out.protocol);
    assert_eq!(out.text, "null");
}

#[tokio::test]
async fn rest_request_defaults_to_get_without_a_body() {
    let e = env(register).await;
    e.script(vec![ok(json!([{"entity_id": "calendar.home"}]))])
        .await;
    let out = e
        .call("rest_request", json!({"path": "/api/calendars"}))
        .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].method.as_str(), "GET");
    assert_eq!(requests[0].url.path(), "/api/calendars");
    assert!(requests[0].body.is_empty());
    assert_eq!(parsed(&out)[0]["entity_id"], "calendar.home");
}

#[tokio::test]
async fn rest_request_sends_the_method_and_json_body() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "rest_request",
        json!({"method": "POST", "path": "/api/config/scene/config/abc", "body": {"name": "Abend"}}),
    )
    .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(e.body(0).await, json!({"name": "Abend"}));
}

#[tokio::test]
async fn rest_request_rejects_paths_outside_api() {
    let e = env(register).await;
    for path in ["/auth/token", "api/states", "/api/../auth/token"] {
        let out = e.call("rest_request", json!({"path": path})).await;
        assert!(out.is_error);
        assert!(out.text.contains("/api/"));
    }
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn rest_request_rejects_a_body_on_get() {
    let e = env(register).await;
    let out = e
        .call("rest_request", json!({"path": "/api/states", "body": {}}))
        .await;
    assert!(out.is_error);
    assert_eq!(
        out.text,
        "TypeError: Request with GET/HEAD method cannot have body."
    );
    assert!(e.requests().await.is_empty());
}
