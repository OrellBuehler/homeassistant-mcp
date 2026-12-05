mod common;

use common::{env, env_ws, handshake, ok, parsed, status};
use homeassistant_mcp::tools::control::register;
use serde_json::json;

#[tokio::test]
async fn call_service_posts_the_data_to_the_service_route() {
    let e = env(register).await;
    e.script(vec![ok(
        json!([{"entity_id": "light.kitchen", "state": "on"}]),
    )])
    .await;
    let out = e
        .call(
            "call_service",
            json!({
                "domain": "light",
                "service": "turn_on",
                "data": {"entity_id": "light.kitchen", "brightness": 100}
            }),
        )
        .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), "/api/services/light/turn_on");
    assert_eq!(
        e.body(0).await,
        json!({"entity_id": "light.kitchen", "brightness": 100})
    );
    assert_eq!(parsed(&out)[0]["state"], "on");
}

#[tokio::test]
async fn call_service_sends_an_empty_object_and_return_response_when_asked() {
    let e = env(register).await;
    e.script(vec![ok(
        json!({"changed_states": [], "service_response": {"x": 1}}),
    )])
    .await;
    e.call(
        "call_service",
        json!({"domain": "weather", "service": "get_forecasts", "return_response": true}),
    )
    .await;
    let requests = e.requests().await;
    assert_eq!(
        requests[0].url.path(),
        "/api/services/weather/get_forecasts"
    );
    assert_eq!(requests[0].url.query(), Some("return_response"));
    assert_eq!(e.body(0).await, json!({}));
}

#[tokio::test]
async fn call_service_sends_no_query_without_return_response() {
    let e = env(register).await;
    e.script(vec![ok(json!([]))]).await;
    e.call(
        "call_service",
        json!({"domain": "light", "service": "turn_on", "return_response": false}),
    )
    .await;
    assert_eq!(e.requests().await[0].url.query(), None);
}

#[tokio::test]
async fn call_service_encodes_domain_and_service() {
    let e = env(register).await;
    e.script(vec![ok(json!([]))]).await;
    e.call("call_service", json!({"domain": "a b", "service": "c/d"}))
        .await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/api/services/a%20b/c%2Fd"
    );
}

#[tokio::test]
async fn set_state_posts_state_attributes_and_force_update() {
    let e = env(register).await;
    e.script(vec![ok(json!({"entity_id": "sensor.test", "state": "21"}))])
        .await;
    e.call(
        "set_state",
        json!({
            "entity_id": "sensor.test",
            "state": "21",
            "attributes": {"unit_of_measurement": "°C"},
            "force_update": true
        }),
    )
    .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), "/api/states/sensor.test");
    assert_eq!(
        e.body(0).await,
        json!({"state": "21", "attributes": {"unit_of_measurement": "°C"}, "force_update": true})
    );
}

#[tokio::test]
async fn set_state_omits_optional_fields_that_were_not_given() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "set_state",
        json!({"entity_id": "sensor.test", "state": "on"}),
    )
    .await;
    assert_eq!(e.body(0).await, json!({"state": "on"}));
}

#[tokio::test]
async fn delete_state_sends_delete_to_the_state_route() {
    let e = env(register).await;
    e.script(vec![ok(json!({"message": "Entity removed."}))])
        .await;
    e.call("delete_state", json!({"entity_id": "sensor.test"}))
        .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].method.as_str(), "DELETE");
    assert_eq!(requests[0].url.path(), "/api/states/sensor.test");
}

#[tokio::test]
async fn fire_event_posts_the_event_data() {
    let e = env(register).await;
    e.script(vec![ok(json!({"message": "Event my_event fired."}))])
        .await;
    e.call(
        "fire_event",
        json!({"event_type": "my_event", "event_data": {"a": 1}}),
    )
    .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(requests[0].url.path(), "/api/events/my_event");
    assert_eq!(e.body(0).await, json!({"a": 1}));
}

#[tokio::test]
async fn fire_event_sends_an_empty_object_without_data() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("fire_event", json!({"event_type": "my_event"}))
        .await;
    assert_eq!(e.body(0).await, json!({}));
}

#[tokio::test]
async fn handle_intent_posts_only_the_provided_fields() {
    let e = env(register).await;
    e.script(vec![ok(json!({"speech": {}}))]).await;
    e.call(
        "handle_intent",
        json!({"name": "HassTurnOn", "data": {"name": "Kitchen"}, "assistant": null}),
    )
    .await;
    assert_eq!(e.requests().await[0].url.path(), "/api/intent/handle");
    assert_eq!(
        e.body(0).await,
        json!({"name": "HassTurnOn", "data": {"name": "Kitchen"}, "assistant": null})
    );
}

#[tokio::test]
async fn handle_intent_sends_language_and_device() {
    let e = env(register).await;
    e.script(vec![ok(json!({}))]).await;
    e.call(
        "handle_intent",
        json!({"name": "HassTurnOn", "language": "en", "device_id": null}),
    )
    .await;
    assert_eq!(
        e.body(0).await,
        json!({"name": "HassTurnOn", "language": "en", "device_id": null})
    );
}

#[tokio::test]
async fn execute_script_sends_the_sequence_and_variables_over_websocket() {
    let e = env_ws(
        register,
        handshake(
            json!({"id": 1, "type": "result", "success": true, "result": {"response": null}}),
        ),
    )
    .await;
    let sequence = json!([{"action": "light.turn_on", "target": {"entity_id": "light.x"}}]);
    e.call(
        "execute_script",
        json!({"sequence": sequence, "variables": {"a": 1}}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "execute_script", "sequence": sequence, "variables": {"a": 1}})
    );
}

#[tokio::test]
async fn execute_script_omits_variables_when_not_given() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true, "result": null})),
    )
    .await;
    e.call("execute_script", json!({"sequence": [{"delay": 1}]}))
        .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "execute_script", "sequence": [{"delay": 1}]})
    );
}

#[tokio::test]
async fn process_conversation_sends_the_text_and_optional_fields() {
    let e = env_ws(
        register,
        handshake(
            json!({"id": 1, "type": "result", "success": true, "result": {"conversation_id": "c1"}}),
        ),
    )
    .await;
    let out = e
        .call(
            "process_conversation",
            json!({"text": "turn on the light", "language": "en"}),
        )
        .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "conversation/process", "text": "turn on the light", "language": "en"})
    );
    assert_eq!(parsed(&out)["conversation_id"], "c1");
}

#[tokio::test]
async fn process_conversation_keeps_a_null_conversation_id() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true, "result": {}})),
    )
    .await;
    e.call(
        "process_conversation",
        json!({"text": "hi", "conversation_id": null, "agent_id": "conversation.home"}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "conversation/process", "text": "hi", "conversation_id": null, "agent_id": "conversation.home"})
    );
}

#[tokio::test]
async fn returns_an_error_when_home_assistant_rejects_the_request() {
    let e = env(register).await;
    e.script(vec![status(400, "Service not found")]).await;
    let out = e
        .call("call_service", json!({"domain": "x", "service": "y"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("Service not found"));
}
