mod common;

use common::{env, ok, parsed, status};
use homeassistant_mcp::tools::automations::register;
use serde_json::json;

fn morning_state(id: serde_json::Value) -> serde_json::Value {
    json!({"entity_id": "automation.morning", "state": "on", "attributes": {"id": id}})
}

#[tokio::test]
async fn get_automation_config_resolves_an_entity_id_via_its_id_attribute() {
    let config = json!({"alias": "Morning", "triggers": [], "actions": []});
    let e = env(register).await;
    e.script(vec![ok(morning_state(json!("123"))), ok(config.clone())])
        .await;
    let out = e
        .call(
            "get_automation_config",
            json!({"automation": "automation.morning"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        vec![
            "GET /api/states/automation.morning",
            "GET /api/config/automation/config/123"
        ]
    );
    assert_eq!(parsed(&out), config);
}

#[tokio::test]
async fn get_automation_config_accepts_a_raw_id_without_a_states_call() {
    let e = env(register).await;
    e.script(vec![ok(json!({"alias": "X"}))]).await;
    let out = e
        .call(
            "get_automation_config",
            json!({"automation": "1688999999999"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        vec!["GET /api/config/automation/config/1688999999999"]
    );
    assert_eq!(parsed(&out), json!({"alias": "X"}));
}

#[tokio::test]
async fn upsert_automation_replaces_an_existing_automation_by_entity_id() {
    let config = json!({"alias": "Morning v2", "triggers": [{"trigger": "state"}], "actions": []});
    let e = env(register).await;
    e.script(vec![
        ok(morning_state(json!("123"))),
        ok(json!({"result": "ok"})),
    ])
    .await;
    let out = e
        .call(
            "upsert_automation",
            json!({"automation": "automation.morning", "config": config}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        vec![
            "GET /api/states/automation.morning",
            "POST /api/config/automation/config/123"
        ]
    );
    assert_eq!(e.body(1).await, config);
    assert_eq!(
        parsed(&out),
        json!({"id": "123", "created": false, "result": {"result": "ok"}})
    );
}

#[tokio::test]
async fn upsert_automation_generates_an_id_when_creating() {
    let e = env(register).await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e
        .call(
            "upsert_automation",
            json!({"config": {"alias": "New", "triggers": [], "actions": []}}),
        )
        .await;
    let payload = parsed(&out);
    assert_eq!(payload["created"], true);
    let id = payload["id"].as_str().unwrap();
    assert!(!id.is_empty() && id.chars().all(|c| c.is_ascii_digit()));
    assert_eq!(
        e.calls().await,
        vec![format!("POST /api/config/automation/config/{id}")]
    );
}

#[tokio::test]
async fn delete_automation_deletes_by_raw_id() {
    let e = env(register).await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e
        .call("delete_automation", json!({"automation": "123"}))
        .await;
    assert_eq!(
        e.calls().await,
        vec!["DELETE /api/config/automation/config/123"]
    );
    assert_eq!(parsed(&out), json!({"result": "ok"}));
}

#[tokio::test]
async fn errors_when_the_automation_has_no_id_attribute() {
    let e = env(register).await;
    e.script(vec![ok(
        json!({"entity_id": "automation.yaml_only", "state": "on", "attributes": {}}),
    )])
    .await;
    let out = e
        .call(
            "get_automation_config",
            json!({"automation": "automation.yaml_only"}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.to_lowercase().contains("id"));
    assert_eq!(e.calls().await.len(), 1);
}

#[tokio::test]
async fn resolves_an_id_attribute_that_is_the_number_0() {
    let e = env(register).await;
    e.script(vec![
        ok(json!({"entity_id": "automation.zero", "attributes": {"id": 0}})),
        ok(json!({"alias": "Zero"})),
    ])
    .await;
    let out = e
        .call(
            "get_automation_config",
            json!({"automation": "automation.zero"}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        vec![
            "GET /api/states/automation.zero",
            "GET /api/config/automation/config/0"
        ]
    );
    assert!(!out.is_error);
}

#[tokio::test]
async fn encodes_ids_in_the_config_path() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("get_automation_config", json!({"automation": "my id/1"}))
        .await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/api/config/automation/config/my%20id%2F1"
    );
}

#[tokio::test]
async fn returns_an_error_when_the_config_api_rejects() {
    let e = env(register).await;
    e.script(vec![status(
        400,
        r#"{"message": "Message malformed: required key not provided"}"#,
    )])
    .await;
    let out = e
        .call(
            "upsert_automation",
            json!({"automation": "123", "config": {"alias": "Broken"}}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("400"));
    assert!(out.text.contains("Message malformed"));
}

#[tokio::test]
async fn returns_an_error_when_the_entity_lookup_fails() {
    let e = env(register).await;
    e.script(vec![status(404, "Entity not found")]).await;
    let out = e
        .call(
            "delete_automation",
            json!({"automation": "automation.missing"}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("404"));
    assert_eq!(e.calls().await.len(), 1);
}
