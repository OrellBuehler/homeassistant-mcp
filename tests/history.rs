mod common;

use common::{env, ok};
use homeassistant_mcp::tools::history::register;
use serde_json::json;

async fn url(tool: &str, args: serde_json::Value) -> String {
    let e = env(register).await;
    e.script(vec![ok(json!([]))]).await;
    e.call(tool, args).await;
    let requests = e.requests().await;
    let u = &requests[0].url;
    format!("{}?{}", u.path(), u.query().unwrap_or(""))
}

#[tokio::test]
async fn get_history_builds_the_period_url_with_start_timestamp_and_filters() {
    let u = url(
        "get_history",
        json!({"entity_id": "sensor.temp", "start": "2026-06-01T00:00:00", "minimal_response": true}),
    )
    .await;
    assert!(u.contains("/api/history/period/2026-06-01T00%3A00%3A00"));
    assert!(u.contains("filter_entity_id=sensor.temp"));
    assert!(u.contains("minimal_response=true"));
}

#[tokio::test]
async fn get_history_uses_the_base_period_path_when_no_start_is_given() {
    let u = url("get_history", json!({"entity_id": "sensor.temp"})).await;
    assert!(u.starts_with("/api/history/period?"));
    assert!(!u.contains("minimal_response"));
}

#[tokio::test]
async fn get_logbook_builds_the_logbook_url() {
    let u = url(
        "get_logbook",
        json!({"entity_id": "light.kitchen", "start": "2026-06-01T00:00:00"}),
    )
    .await;
    assert!(u.contains("/api/logbook/2026-06-01T00%3A00%3A00"));
    assert!(u.contains("entity=light.kitchen"));
}

#[tokio::test]
async fn get_history_omits_boolean_flags_that_are_false() {
    let u = url(
        "get_history",
        json!({
            "entity_id": "sensor.temp",
            "minimal_response": false,
            "significant_changes_only": false,
            "no_attributes": false
        }),
    )
    .await;
    assert!(!u.contains("minimal_response"));
    assert!(!u.contains("significant_changes_only"));
    assert!(!u.contains("no_attributes"));
}
