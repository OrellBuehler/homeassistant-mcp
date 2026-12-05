mod common;

use common::env;
use homeassistant_mcp::tools::{entities, system};
use serde_json::json;

#[tokio::test]
async fn unknown_tool_is_an_error() {
    let e = env(entities::register).await;
    let out = e.call("nope", json!({})).await;
    assert!(out.is_error);
    assert_eq!(out.text, "MCP error -32602: Tool nope not found");
}

#[tokio::test]
async fn validation_errors_name_the_tool_and_field() {
    let e = env(entities::register).await;
    let out = e.call("get_entity", json!({})).await;
    assert!(out.is_error);
    assert_eq!(
        out.text,
        "MCP error -32602: Input validation error: Invalid arguments for tool get_entity: Required at entity_id"
    );
    let out = e.call("get_entity", json!({"entity_id": 3})).await;
    assert_eq!(
        out.text,
        "MCP error -32602: Input validation error: Invalid arguments for tool get_entity: Expected string, received number at entity_id"
    );
    assert!(e.requests().await.is_empty());
}

#[tokio::test]
async fn validation_errors_are_joined_by_newlines() {
    let e = env(system::register).await;
    let out = e.call("get_error_log", json!({"lines": -1})).await;
    assert_eq!(
        out.text,
        "MCP error -32602: Input validation error: Invalid arguments for tool get_error_log: Number must be greater than or equal to 0 at lines"
    );
}

#[tokio::test]
async fn unknown_keys_are_stripped() {
    let e = env(system::register).await;
    e.script(vec![common::ok(json!({"version": "1"}))]).await;
    let out = e.call("get_config", json!({"extra": 1})).await;
    assert!(!out.is_error);
}
