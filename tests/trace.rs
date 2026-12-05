mod common;

use common::{env_ws, handshake, ok, parsed, status, Env};
use homeassistant_mcp::registry::Outcome;
use homeassistant_mcp::tools::trace::register;
use serde_json::{json, Value};

fn reply(result: Value) -> Value {
    json!({"id": 1, "type": "result", "success": true, "result": result})
}

async fn env_with(result: Value) -> Env {
    env_ws(register, handshake(reply(result))).await
}

fn sent(e: &Env) -> Value {
    e.ws_received()[1].clone()
}

async fn automation(e: &Env, attributes: Value) {
    e.script(vec![ok(
        json!({"entity_id": "automation.x", "state": "on", "attributes": attributes}),
    )])
    .await;
}

fn assert_unused(e: &Env, out: &Outcome) {
    assert!(out.is_error);
    assert!(e.ws_received().is_empty());
}

#[tokio::test]
async fn list_traces_resolves_an_automation_via_its_id_attribute_and_lists_newest_first() {
    let summaries = json!([
        {"run_id": "r1", "state": "stopped", "script_execution": "finished", "last_step": "action/0", "timestamp": {"start": "2026-06-07T10:00:00+00:00", "finish": "2026-06-07T10:00:01+00:00"}},
        {"run_id": "r2", "state": "stopped", "script_execution": "error", "last_step": "condition/0", "error": "boom", "timestamp": {"start": "2026-06-07T11:00:00+00:00", "finish": "2026-06-07T11:00:01+00:00"}}
    ]);
    let e = env_with(summaries).await;
    automation(&e, json!({"id": "123"})).await;
    let out = e
        .call("list_traces", json!({"entity_id": "automation.x"}))
        .await;
    assert_eq!(e.calls().await, vec!["GET /api/states/automation.x"]);
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "trace/list", "domain": "automation", "item_id": "123"})
    );
    let p = parsed(&out);
    assert_eq!(p["entity_id"], "automation.x");
    assert_eq!(p["domain"], "automation");
    assert_eq!(p["item_id"], "123");
    assert_eq!(p["count"], 2);
    assert_eq!(p["traces"][0]["run_id"], "r2");
    assert_eq!(p["traces"][1]["run_id"], "r1");
    assert_eq!(p["traces"][0]["script_execution"], "error");
    assert_eq!(p["traces"][0]["error"], "boom");
    assert_eq!(
        p["traces"][0]["timestamp"],
        json!({"start": "2026-06-07T11:00:00+00:00", "finish": "2026-06-07T11:00:01+00:00"})
    );
    assert!(p["traces"][1].get("error").is_none());
}

#[tokio::test]
async fn list_traces_resolves_a_script_via_its_object_id_without_a_rest_call() {
    let e = env_with(json!([])).await;
    let out = e
        .call("list_traces", json!({"entity_id": "script.morning"}))
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "trace/list", "domain": "script", "item_id": "morning"})
    );
    assert!(e.requests().await.is_empty());
    assert_eq!(parsed(&out)["count"], 0);
}

#[tokio::test]
async fn get_trace_returns_the_full_trace_for_a_run() {
    let full = json!({"run_id": "r1", "domain": "automation", "item_id": "123", "trace": {"action/0": [{"path": "action/0"}]}, "config": {}, "variables": {}});
    let e = env_with(full.clone()).await;
    automation(&e, json!({"id": "123"})).await;
    let out = e
        .call(
            "get_trace",
            json!({"entity_id": "automation.x", "run_id": "r1"}),
        )
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "trace/get", "domain": "automation", "item_id": "123", "run_id": "r1"})
    );
    assert_eq!(parsed(&out), full);
}

#[tokio::test]
async fn get_trace_contexts_passes_the_context_map_through() {
    let contexts = json!({"ctx1": {"run_id": "r1", "domain": "script", "item_id": "morning"}});
    let e = env_with(contexts.clone()).await;
    let out = e
        .call("get_trace_contexts", json!({"entity_id": "script.morning"}))
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "trace/contexts", "domain": "script", "item_id": "morning"})
    );
    assert_eq!(parsed(&out), contexts);
}

#[tokio::test]
async fn rejects_entities_that_are_not_automations_or_scripts() {
    let e = env_with(json!([])).await;
    let out = e
        .call("list_traces", json!({"entity_id": "light.kitchen"}))
        .await;
    assert!(out.text.to_lowercase().contains("automation"));
    assert_unused(&e, &out);
    let out = e
        .call(
            "get_trace",
            json!({"entity_id": "light.kitchen", "run_id": "r1"}),
        )
        .await;
    assert_unused(&e, &out);
}

#[tokio::test]
async fn errors_when_an_automation_has_no_id_attribute() {
    let e = env_with(json!([])).await;
    automation(&e, json!({})).await;
    let out = e
        .call("list_traces", json!({"entity_id": "automation.x"}))
        .await;
    assert!(out.text.to_lowercase().contains("id"));
    assert_unused(&e, &out);
}

#[tokio::test]
async fn rejects_empty_object_ids_without_any_call() {
    for id in ["script.", "automation", "automation."] {
        let e = env_with(json!([])).await;
        let out = e.call("list_traces", json!({"entity_id": id})).await;
        assert_unused(&e, &out);
        assert!(e.requests().await.is_empty(), "{id}");
    }
}

#[tokio::test]
async fn returns_an_error_when_the_automation_state_fetch_fails() {
    let e = env_with(json!([])).await;
    e.script(vec![status(404, "Entity not found")]).await;
    let out = e
        .call("list_traces", json!({"entity_id": "automation.missing"}))
        .await;
    assert!(out.text.contains("404"));
    assert_unused(&e, &out);
}

#[tokio::test]
async fn returns_an_error_when_the_trace_command_fails() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": false, "error": {"message": "trace boom"}})),
    )
    .await;
    let out = e
        .call("list_traces", json!({"entity_id": "script.morning"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("trace boom"));
}

#[tokio::test]
async fn list_traces_sorts_robustly_when_timestamps_are_missing_or_unparseable() {
    let e = env_with(json!([
        {"run_id": "old", "timestamp": {"start": "2026-06-07T10:00:00+00:00"}},
        {"run_id": "new", "timestamp": {"start": "2026-06-07T12:00:00+00:00"}},
        {"run_id": "nostamp"},
        {"run_id": "garbage", "timestamp": {"start": "not-a-date"}}
    ]))
    .await;
    let out = e
        .call("list_traces", json!({"entity_id": "script.morning"}))
        .await;
    let p = parsed(&out);
    assert!(!out.is_error);
    assert_eq!(p["count"], 4);
    assert_eq!(p["traces"][0]["run_id"], "new");
    assert_eq!(p["traces"][1]["run_id"], "old");
}

#[tokio::test]
async fn list_traces_treats_a_null_result_as_no_traces() {
    let e = env_with(Value::Null).await;
    let out = e
        .call("list_traces", json!({"entity_id": "script.morning"}))
        .await;
    assert!(!out.is_error);
    assert_eq!(parsed(&out)["count"], 0);
}

#[tokio::test]
async fn resolves_an_automation_whose_id_attribute_is_the_number_zero() {
    let e = env_with(json!([])).await;
    automation(&e, json!({"id": 0})).await;
    e.call("list_traces", json!({"entity_id": "automation.x"}))
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "trace/list", "domain": "automation", "item_id": "0"})
    );
}
