mod common;

use common::{env_ws, handshake, parsed, Step};
use homeassistant_mcp::tools::resources::register;
use serde_json::{json, Value};

fn result(value: Value) -> Vec<Step> {
    handshake(json!({"id": 1, "type": "result", "success": true, "result": value}))
}

#[tokio::test]
async fn list_lovelace_resources_passes_the_result_through() {
    let e = env_ws(
        register,
        result(json!([{"id": "abc", "type": "module", "url": "/hacsfiles/x/x.js"}])),
    )
    .await;
    let out = e.call("list_lovelace_resources", json!({})).await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "lovelace/resources/list"})
    );
    assert_eq!(parsed(&out)[0]["url"], "/hacsfiles/x/x.js");
}

#[tokio::test]
async fn create_lovelace_resource_defaults_res_type_to_module() {
    let e = env_ws(
        register,
        result(json!({"id": "new", "type": "module", "url": "/local/a.js"})),
    )
    .await;
    e.call("create_lovelace_resource", json!({"url": "/local/a.js"}))
        .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "lovelace/resources/create", "url": "/local/a.js", "res_type": "module"})
    );
}

#[tokio::test]
async fn create_lovelace_resource_forwards_an_explicit_res_type() {
    let e = env_ws(register, result(json!({}))).await;
    e.call(
        "create_lovelace_resource",
        json!({"url": "/local/a.css", "res_type": "css"}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "lovelace/resources/create", "url": "/local/a.css", "res_type": "css"})
    );
}

#[tokio::test]
async fn update_lovelace_resource_sends_only_the_provided_fields() {
    let e = env_ws(register, result(json!({}))).await;
    e.call(
        "update_lovelace_resource",
        json!({"resource_id": "abc", "url": "/local/b.js"}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "lovelace/resources/update", "resource_id": "abc", "url": "/local/b.js"})
    );
}

#[tokio::test]
async fn delete_lovelace_resource_sends_the_resource_id() {
    let e = env_ws(register, result(Value::Null)).await;
    let out = e
        .call("delete_lovelace_resource", json!({"resource_id": "abc"}))
        .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "lovelace/resources/delete", "resource_id": "abc"})
    );
    assert_eq!(parsed(&out), json!({"resource_id": "abc", "deleted": true}));
}

#[tokio::test]
async fn returns_an_error_when_the_websocket_command_fails() {
    let e = env_ws(
        register,
        handshake(json!({
            "id": 1,
            "type": "result",
            "success": false,
            "error": {"message": "resources are read-only in yaml mode"}
        })),
    )
    .await;
    let out = e
        .call("delete_lovelace_resource", json!({"resource_id": "abc"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("yaml mode"));
}
