mod common;

use common::{env, ok, parsed};
use homeassistant_mcp::tools::services::register;
use serde_json::json;

fn services() -> serde_json::Value {
    json!([
        {"domain": "light", "services": {"turn_on": {}, "turn_off": {}, "toggle": {}}},
        {"domain": "automation", "services": {"reload": {}, "trigger": {}}}
    ])
}

#[tokio::test]
async fn list_services_returns_a_compact_domain_map() {
    let e = env(register).await;
    e.script(vec![ok(services())]).await;
    let payload = parsed(&e.call("list_services", json!({})).await);
    assert_eq!(payload["count"], 2);
    assert!(payload["domains"]
        .as_array()
        .unwrap()
        .contains(&json!({"domain": "light", "services": ["turn_on", "turn_off", "toggle"]})));
}

#[tokio::test]
async fn list_services_returns_full_detail_for_one_domain() {
    let e = env(register).await;
    e.script(vec![ok(services())]).await;
    let payload = parsed(
        &e.call("list_services", json!({"domain": "automation"}))
            .await,
    );
    assert_eq!(
        payload,
        json!({"domain": "automation", "services": {"reload": {}, "trigger": {}}})
    );
}

#[tokio::test]
async fn list_services_returns_empty_services_for_an_unknown_domain() {
    let e = env(register).await;
    e.script(vec![ok(services())]).await;
    let payload = parsed(&e.call("list_services", json!({"domain": "nope"})).await);
    assert_eq!(payload, json!({"domain": "nope", "services": {}}));
}

#[tokio::test]
async fn list_events_fetches_the_events_endpoint() {
    let events = json!([{"event": "state_changed", "listener_count": 5}]);
    let e = env(register).await;
    e.script(vec![ok(events.clone())]).await;
    let out = e.call("list_events", json!({})).await;
    assert_eq!(e.calls().await, vec!["GET /api/events"]);
    assert_eq!(parsed(&out), events);
}
