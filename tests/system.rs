mod common;

use common::{env, ok, parsed, text};
use homeassistant_mcp::tools::system::register;
use serde_json::json;

#[tokio::test]
async fn get_config_fetches_the_config() {
    let e = env(register).await;
    e.script(vec![ok(json!({"version": "2026.6.0"}))]).await;
    let out = e.call("get_config", json!({})).await;
    assert_eq!(e.calls().await, vec!["GET /api/config"]);
    assert_eq!(parsed(&out), json!({"version": "2026.6.0"}));
}

#[tokio::test]
async fn get_core_state_fetches_core_state() {
    let e = env(register).await;
    e.script(vec![ok(json!({"state": "RUNNING", "recorder_state": {}}))])
        .await;
    let out = e.call("get_core_state", json!({})).await;
    assert_eq!(e.calls().await, vec!["GET /api/core/state"]);
    assert_eq!(parsed(&out)["state"], "RUNNING");
}

#[tokio::test]
async fn list_components_returns_sorted_list_with_count() {
    let e = env(register).await;
    e.script(vec![ok(json!(["sensor.template", "light", "api"]))])
        .await;
    let out = e.call("list_components", json!({})).await;
    assert_eq!(e.calls().await, vec!["GET /api/components"]);
    assert_eq!(
        parsed(&out),
        json!({"count": 3, "components": ["api", "light", "sensor.template"]})
    );
}

#[tokio::test]
async fn check_config_posts_to_the_check_endpoint() {
    let e = env(register).await;
    e.script(vec![ok(json!({"result": "valid", "errors": null}))])
        .await;
    let out = e.call("check_config", json!({})).await;
    assert_eq!(e.calls().await, vec!["POST /api/config/core/check_config"]);
    assert_eq!(parsed(&out), json!({"result": "valid", "errors": null}));
}

fn log(n: usize) -> String {
    (1..=n)
        .map(|i| format!("line {i}"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn get_error_log_tails_to_the_requested_lines() {
    let e = env(register).await;
    e.script(vec![text(&log(10))]).await;
    let out = e.call("get_error_log", json!({"lines": 3})).await;
    assert_eq!(out.text, "line 8\nline 9\nline 10");
    assert_eq!(e.calls().await, vec!["GET /api/error_log"]);
}

#[tokio::test]
async fn get_error_log_returns_everything_when_lines_is_zero() {
    let e = env(register).await;
    e.script(vec![text("a\nb\nc")]).await;
    let out = e.call("get_error_log", json!({"lines": 0})).await;
    assert_eq!(out.text, "a\nb\nc");
}

#[tokio::test]
async fn get_error_log_defaults_to_the_last_100_lines() {
    let e = env(register).await;
    e.script(vec![text(&log(150))]).await;
    let out = e.call("get_error_log", json!({})).await;
    let lines: Vec<&str> = out.text.split('\n').collect();
    assert_eq!(lines.len(), 100);
    assert_eq!(lines[0], "line 51");
    assert_eq!(lines[99], "line 150");
}

#[tokio::test]
async fn get_error_log_schema_rejects_negative_lines_only() {
    let e = env(register).await;
    e.script(vec![text("x"), text("x"), text("x")]).await;
    assert!(e.call("get_error_log", json!({"lines": -1})).await.is_error);
    assert!(!e.call("get_error_log", json!({"lines": 0})).await.is_error);
    assert!(!e.call("get_error_log", json!({"lines": 5})).await.is_error);
    assert!(!e.call("get_error_log", json!({})).await.is_error);
}
