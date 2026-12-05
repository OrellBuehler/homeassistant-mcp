mod common;

use common::{env_ws, handshake, parsed, Env};
use homeassistant_mcp::tools::hacs::register;
use serde_json::{json, Value};

fn repos() -> Value {
    json!([
        {
            "id": "100",
            "name": "Bubble Card",
            "full_name": "Clooos/Bubble-Card",
            "category": "plugin",
            "installed": true,
            "installed_version": "3.0.0",
            "available_version": "3.0.0",
            "local_path": "www/community/Bubble-Card",
            "file_name": "bubble-card.js",
            "domain": null
        },
        {
            "id": "200",
            "name": "Not Installed Card",
            "full_name": "someone/not-installed",
            "category": "plugin",
            "installed": false
        }
    ])
}

async fn replying(result: Value) -> Env {
    env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true, "result": result})),
    )
    .await
}

#[tokio::test]
async fn list_hacs_repositories_defaults_to_installed_only_and_trims_fields() {
    let e = replying(repos()).await;
    let out = e.call("list_hacs_repositories", json!({})).await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "hacs/repositories/list"})
    );
    let payload = parsed(&out);
    assert_eq!(payload["count"], 1);
    assert_eq!(payload["repositories"][0]["id"], "100");
    assert_eq!(payload["repositories"][0]["name"], "Bubble Card");
    assert_eq!(payload["repositories"][0]["file_name"], "bubble-card.js");
    assert!(payload["repositories"][0].get("installed").is_none());
}

#[tokio::test]
async fn list_hacs_repositories_includes_not_installed_repos_when_installed_only_is_false() {
    let e = replying(repos()).await;
    let out = e
        .call("list_hacs_repositories", json!({"installed_only": false}))
        .await;
    assert_eq!(parsed(&out)["count"], 2);
}

#[tokio::test]
async fn list_hacs_repositories_forwards_a_category_filter() {
    let e = replying(json!([])).await;
    e.call("list_hacs_repositories", json!({"category": "plugin"}))
        .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "hacs/repositories/list", "categories": ["plugin"]})
    );
}

#[tokio::test]
async fn remove_hacs_repository_sends_the_id_as_the_repository_param() {
    let e = replying(json!({})).await;
    let out = e
        .call("remove_hacs_repository", json!({"repository_id": "100"}))
        .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "hacs/repository/remove", "repository": "100"})
    );
    assert_eq!(
        parsed(&out),
        json!({"repository_id": "100", "removed": true})
    );
}

#[tokio::test]
async fn returns_an_error_when_the_websocket_command_rejects() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": false, "error": {"message": "hacs not loaded"}})),
    )
    .await;
    let out = e
        .call("remove_hacs_repository", json!({"repository_id": "100"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("hacs not loaded"));
}

#[tokio::test]
async fn list_hacs_repositories_reports_odd_payloads_like_the_original() {
    let e = replying(json!({"not": "an array"})).await;
    let out = e.call("list_hacs_repositories", json!({})).await;
    assert!(out.is_error);
    assert_eq!(out.text, "TypeError: repos.filter is not a function");

    let e = replying(json!([null])).await;
    let out = e
        .call("list_hacs_repositories", json!({"installed_only": false}))
        .await;
    assert_eq!(
        out.text,
        "TypeError: Cannot read properties of null (reading 'id')"
    );
}
