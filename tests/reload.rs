mod common;

use common::{env, ok, parsed};
use homeassistant_mcp::tools::reload::register;
use serde_json::json;

const TARGETS: &[&str] = &[
    "all",
    "core",
    "automation",
    "script",
    "scene",
    "template",
    "group",
    "zone",
    "person",
    "timer",
    "schedule",
    "counter",
    "input_boolean",
    "input_number",
    "input_select",
    "input_text",
    "input_datetime",
    "input_button",
    "rest_command",
    "command_line",
    "mqtt",
];

fn expected(target: &str) -> (&str, &str) {
    match target {
        "all" => ("homeassistant", "reload_all"),
        "core" => ("homeassistant", "reload_core_config"),
        other => (other, "reload"),
    }
}

#[tokio::test]
async fn all_calls_homeassistant_reload_all() {
    let e = env(register).await;
    e.script(vec![ok(json!([]))]).await;
    let out = e.call("reload", json!({"target": "all"})).await;
    assert_eq!(
        e.calls().await,
        vec!["POST /api/services/homeassistant/reload_all"]
    );
    assert_eq!(parsed(&out)["service"], "homeassistant.reload_all");
}

#[tokio::test]
async fn core_calls_homeassistant_reload_core_config() {
    let e = env(register).await;
    e.script(vec![ok(json!([]))]).await;
    e.call("reload", json!({"target": "core"})).await;
    assert_eq!(
        e.calls().await,
        vec!["POST /api/services/homeassistant/reload_core_config"]
    );
}

#[tokio::test]
async fn automation_calls_automation_reload() {
    let e = env(register).await;
    e.script(vec![ok(json!([]))]).await;
    e.call("reload", json!({"target": "automation"})).await;
    assert_eq!(
        e.calls().await,
        vec!["POST /api/services/automation/reload"]
    );
}

#[tokio::test]
async fn each_target_posts_to_its_reload_service_endpoint() {
    for target in TARGETS {
        let e = env(register).await;
        e.script(vec![ok(json!([]))]).await;
        let out = e.call("reload", json!({"target": target})).await;
        let (domain, service) = expected(target);
        assert_eq!(
            e.calls().await,
            vec![format!("POST /api/services/{domain}/{service}")]
        );
        assert!(e.requests().await[0].body.is_empty());
        assert_eq!(
            parsed(&out),
            json!({"reloaded": target, "service": format!("{domain}.{service}"), "result": []})
        );
    }
}

#[tokio::test]
async fn rejects_unknown_targets_and_surfaces_upstream_errors() {
    let e = env(register).await;
    let out = e.call("reload", json!({"target": "nope"})).await;
    assert!(out.is_error);
    assert!(e.calls().await.is_empty());
    e.script(vec![common::status(500, "boom")]).await;
    let out = e.call("reload", json!({"target": "all"})).await;
    assert!(out.is_error);
    assert!(out.text.contains("500"));
}
