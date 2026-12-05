mod common;

use common::{env, ok, parsed, status};
use homeassistant_mcp::tools::entities::register;
use serde_json::json;

fn states() -> serde_json::Value {
    json!([
        {"entity_id": "light.kitchen", "state": "on", "attributes": {"friendly_name": "Kitchen Light"}},
        {"entity_id": "light.bedroom", "state": "off", "attributes": {"friendly_name": "Bedroom Light"}},
        {"entity_id": "sensor.temp", "state": "21.5", "attributes": {"friendly_name": "Temp", "unit_of_measurement": "°C", "device_class": "temperature"}}
    ])
}

#[tokio::test]
async fn list_entities_returns_a_compact_summary() {
    let e = env(register).await;
    e.script(vec![ok(states())]).await;
    let out = e.call("list_entities", json!({})).await;
    let payload = parsed(&out);
    assert_eq!(payload["count"], 3);
    assert_eq!(
        payload["entities"][2],
        json!({
            "entity_id": "sensor.temp",
            "state": "21.5",
            "friendly_name": "Temp",
            "device_class": "temperature",
            "unit": "°C"
        })
    );
    assert_eq!(e.calls().await, vec!["GET /api/states"]);
}

#[tokio::test]
async fn list_entities_filters_by_domain() {
    let e = env(register).await;
    e.script(vec![ok(states())]).await;
    let payload = parsed(&e.call("list_entities", json!({"domain": "light"})).await);
    assert_eq!(payload["count"], 2);
    assert!(payload["entities"]
        .as_array()
        .unwrap()
        .iter()
        .all(|x| x["entity_id"].as_str().unwrap().starts_with("light.")));
}

#[tokio::test]
async fn list_entities_filters_by_search() {
    let e = env(register).await;
    e.script(vec![ok(states())]).await;
    let payload = parsed(&e.call("list_entities", json!({"search": "bedroom"})).await);
    assert_eq!(payload["count"], 1);
    assert_eq!(payload["entities"][0]["entity_id"], "light.bedroom");
}

#[tokio::test]
async fn get_entity_fetches_the_single_state_endpoint() {
    let entity =
        json!({"entity_id": "light.kitchen", "state": "on", "attributes": {"friendly_name": "K"}});
    let e = env(register).await;
    e.script(vec![ok(entity.clone())]).await;
    let out = e
        .call("get_entity", json!({"entity_id": "light.kitchen"}))
        .await;
    assert_eq!(e.calls().await, vec!["GET /api/states/light.kitchen"]);
    assert_eq!(parsed(&out), entity);
}

#[tokio::test]
async fn list_domains_aggregates_counts_sorted_by_domain() {
    let e = env(register).await;
    e.script(vec![ok(states())]).await;
    let payload = parsed(&e.call("list_domains", json!({})).await);
    assert_eq!(
        payload["domains"],
        json!([{"domain": "light", "count": 2}, {"domain": "sensor", "count": 1}])
    );
}

#[tokio::test]
async fn returns_an_error_when_the_api_call_fails() {
    let e = env(register).await;
    e.script(vec![status(401, "bad token")]).await;
    let out = e.call("get_entity", json!({"entity_id": "x.y"})).await;
    assert!(out.is_error);
    assert!(out.text.contains("401"));
}
