mod common;

use common::{env, env_ws, handshake, ok, parsed, status, Env, Step};
use homeassistant_mcp::tools::lists::register;
use serde_json::{json, Value};

fn result(value: Value) -> Vec<Step> {
    handshake(json!({"id": 1, "type": "result", "success": true, "result": value}))
}

fn failure(message: &str) -> Vec<Step> {
    handshake(json!({"id": 1, "type": "result", "success": false, "error": {"message": message}}))
}

async fn run(tool: &str, args: Value, reply: Value) -> (Env, Value) {
    let e = env_ws(register, result(reply)).await;
    let out = e.call(tool, args).await;
    assert!(!out.is_error, "{}", out.text);
    let payload = parsed(&out);
    (e, payload)
}

#[tokio::test]
async fn registers_every_calendar_to_do_and_shopping_list_tool() {
    let e = env(register).await;
    let mut names = e.registry.names();
    names.sort();
    assert_eq!(
        names,
        vec![
            "add_shopping_list_item",
            "clear_completed_shopping_items",
            "create_calendar_event",
            "delete_calendar_event",
            "get_calendar_events",
            "list_calendars",
            "list_shopping_list_items",
            "list_todo_items",
            "move_todo_item",
            "remove_shopping_list_item",
            "reorder_shopping_list",
            "update_calendar_event",
            "update_shopping_list_item",
        ]
    );
}

#[tokio::test]
async fn list_calendars_requests_the_calendars_endpoint_with_the_bearer_token() {
    let calendars = json!([
        {"name": "Family", "entity_id": "calendar.family"},
        {"name": "Work", "entity_id": "calendar.work"}
    ]);
    let e = env(register).await;
    e.script(vec![ok(calendars.clone())]).await;
    let out = e.call("list_calendars", json!({})).await;
    assert_eq!(e.calls().await, vec!["GET /api/calendars"]);
    let requests = e.requests().await;
    assert_eq!(
        requests[0].headers.get("authorization").unwrap(),
        "Bearer test-token"
    );
    assert_eq!(parsed(&out), calendars);
}

#[tokio::test]
async fn get_calendar_events_builds_the_url_with_encoded_start_and_end() {
    let events = json!([{
        "summary": "Dentist",
        "start": {"dateTime": "2026-12-01T09:00:00+01:00"},
        "end": {"dateTime": "2026-12-01T10:00:00+01:00"},
        "uid": "abc"
    }]);
    let e = env(register).await;
    e.script(vec![ok(events.clone())]).await;
    let out = e
        .call(
            "get_calendar_events",
            json!({
                "entity_id": "calendar.family",
                "start": "2026-12-01T00:00:00+01:00",
                "end": "2026-12-08T00:00:00+01:00"
            }),
        )
        .await;
    let requests = e.requests().await;
    assert_eq!(requests[0].url.path(), "/api/calendars/calendar.family");
    assert_eq!(
        requests[0].url.query().unwrap(),
        "start=2026-12-01T00%3A00%3A00%2B01%3A00&end=2026-12-08T00%3A00%3A00%2B01%3A00"
    );
    assert_eq!(parsed(&out), events);
}

#[tokio::test]
async fn get_calendar_events_surfaces_the_bare_400_as_an_error() {
    let e = env(register).await;
    e.script(vec![status(400, "")]).await;
    let out = e
        .call(
            "get_calendar_events",
            json!({
                "entity_id": "sensor.not_a_calendar",
                "start": "2026-12-01T00:00:00",
                "end": "2026-12-02T00:00:00"
            }),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("400"));
}

#[tokio::test]
async fn create_calendar_event_maps_start_and_end_and_sends_only_provided_fields() {
    let (e, payload) = run(
        "create_calendar_event",
        json!({
            "entity_id": "calendar.family",
            "summary": "Dentist",
            "start": "2026-12-01T09:00:00",
            "end": "2026-12-01T10:00:00"
        }),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({
            "id": 1,
            "type": "calendar/event/create",
            "entity_id": "calendar.family",
            "event": {
                "dtstart": "2026-12-01T09:00:00",
                "dtend": "2026-12-01T10:00:00",
                "summary": "Dentist"
            }
        })
    );
    assert_eq!(
        payload,
        json!({"entity_id": "calendar.family", "created": true})
    );
}

#[tokio::test]
async fn create_calendar_event_forwards_description_location_and_rrule() {
    let (e, _) = run(
        "create_calendar_event",
        json!({
            "entity_id": "calendar.family",
            "summary": "Bins",
            "start": "2026-12-01",
            "end": "2026-12-02",
            "description": "Put out the green bin",
            "location": "Street",
            "rrule": "FREQ=WEEKLY;BYDAY=TU"
        }),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({
            "id": 1,
            "type": "calendar/event/create",
            "entity_id": "calendar.family",
            "event": {
                "dtstart": "2026-12-01",
                "dtend": "2026-12-02",
                "summary": "Bins",
                "description": "Put out the green bin",
                "location": "Street",
                "rrule": "FREQ=WEEKLY;BYDAY=TU"
            }
        })
    );
}

#[tokio::test]
async fn update_calendar_event_sends_the_full_event_under_event() {
    let (e, payload) = run(
        "update_calendar_event",
        json!({
            "entity_id": "calendar.family",
            "uid": "abc",
            "summary": "Dentist (moved)",
            "start": "2026-12-02T09:00:00",
            "end": "2026-12-02T10:00:00",
            "location": "Clinic"
        }),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({
            "id": 1,
            "type": "calendar/event/update",
            "entity_id": "calendar.family",
            "uid": "abc",
            "event": {
                "dtstart": "2026-12-02T09:00:00",
                "dtend": "2026-12-02T10:00:00",
                "summary": "Dentist (moved)",
                "location": "Clinic"
            }
        })
    );
    assert_eq!(
        payload,
        json!({"entity_id": "calendar.family", "uid": "abc", "updated": true})
    );
}

#[tokio::test]
async fn update_calendar_event_forwards_recurrence_id_and_recurrence_range() {
    let (e, _) = run(
        "update_calendar_event",
        json!({
            "entity_id": "calendar.family",
            "uid": "abc",
            "recurrence_id": "20261208T090000",
            "recurrence_range": "THISANDFUTURE",
            "summary": "Standup",
            "start": "2026-12-08T09:30:00",
            "end": "2026-12-08T09:45:00"
        }),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({
            "id": 1,
            "type": "calendar/event/update",
            "entity_id": "calendar.family",
            "uid": "abc",
            "event": {
                "dtstart": "2026-12-08T09:30:00",
                "dtend": "2026-12-08T09:45:00",
                "summary": "Standup"
            },
            "recurrence_id": "20261208T090000",
            "recurrence_range": "THISANDFUTURE"
        })
    );
}

#[tokio::test]
async fn delete_calendar_event_sends_entity_id_and_uid_only_by_default() {
    let (e, payload) = run(
        "delete_calendar_event",
        json!({"entity_id": "calendar.family", "uid": "abc"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "calendar/event/delete", "entity_id": "calendar.family", "uid": "abc"})
    );
    assert_eq!(
        payload,
        json!({"entity_id": "calendar.family", "uid": "abc", "deleted": true})
    );
}

#[tokio::test]
async fn delete_calendar_event_forwards_recurrence_id_and_recurrence_range() {
    let (e, _) = run(
        "delete_calendar_event",
        json!({
            "entity_id": "calendar.family",
            "uid": "abc",
            "recurrence_id": "20261208T090000",
            "recurrence_range": "THISANDFUTURE"
        }),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({
            "id": 1,
            "type": "calendar/event/delete",
            "entity_id": "calendar.family",
            "uid": "abc",
            "recurrence_id": "20261208T090000",
            "recurrence_range": "THISANDFUTURE"
        })
    );
}

#[tokio::test]
async fn list_todo_items_passes_the_items_through() {
    let (e, payload) = run(
        "list_todo_items",
        json!({"entity_id": "todo.shopping_list"}),
        json!({"items": [
            {"uid": "u1", "summary": "Milk", "status": "needs_action"},
            {"uid": "u2", "summary": "Eggs", "status": "completed", "completed": "2026-11-28T10:00:00+00:00"}
        ]}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "todo/item/list", "entity_id": "todo.shopping_list"})
    );
    assert_eq!(payload["items"].as_array().unwrap().len(), 2);
    assert_eq!(payload["items"][1]["status"], "completed");
}

#[tokio::test]
async fn move_todo_item_sends_previous_uid_when_given() {
    let (e, payload) = run(
        "move_todo_item",
        json!({"entity_id": "todo.shopping_list", "uid": "u2", "previous_uid": "u1"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({
            "id": 1,
            "type": "todo/item/move",
            "entity_id": "todo.shopping_list",
            "uid": "u2",
            "previous_uid": "u1"
        })
    );
    assert_eq!(
        payload,
        json!({"entity_id": "todo.shopping_list", "uid": "u2", "moved": true})
    );
}

#[tokio::test]
async fn move_todo_item_omits_previous_uid_to_move_to_the_top() {
    let (e, _) = run(
        "move_todo_item",
        json!({"entity_id": "todo.shopping_list", "uid": "u2"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "todo/item/move", "entity_id": "todo.shopping_list", "uid": "u2"})
    );
}

#[tokio::test]
async fn list_shopping_list_items_calls_shopping_list_items() {
    let items = json!([
        {"id": "a1", "name": "Milk", "complete": false},
        {"id": "a2", "name": "Eggs", "complete": true}
    ]);
    let (e, payload) = run("list_shopping_list_items", json!({}), items.clone()).await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "shopping_list/items"})
    );
    assert_eq!(payload, items);
}

#[tokio::test]
async fn add_shopping_list_item_sends_the_name_and_returns_the_new_item() {
    let (e, payload) = run(
        "add_shopping_list_item",
        json!({"name": "Bread"}),
        json!({"id": "a3", "name": "Bread", "complete": false}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "shopping_list/items/add", "name": "Bread"})
    );
    assert_eq!(
        payload,
        json!({"id": "a3", "name": "Bread", "complete": false})
    );
}

#[tokio::test]
async fn update_shopping_list_item_sends_only_the_provided_fields() {
    let (e, payload) = run(
        "update_shopping_list_item",
        json!({"item_id": "a1", "complete": true}),
        json!({"id": "a1", "name": "Milk", "complete": true}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "shopping_list/items/update", "item_id": "a1", "complete": true})
    );
    assert_eq!(payload["complete"], true);
}

#[tokio::test]
async fn update_shopping_list_item_forwards_name_and_complete_false() {
    let (e, _) = run(
        "update_shopping_list_item",
        json!({"item_id": "a1", "name": "Oat milk", "complete": false}),
        json!({}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({
            "id": 1,
            "type": "shopping_list/items/update",
            "item_id": "a1",
            "name": "Oat milk",
            "complete": false
        })
    );
}

#[tokio::test]
async fn update_shopping_list_item_requires_name_or_complete() {
    let e = env_ws(register, result(Value::Null)).await;
    let out = e
        .call("update_shopping_list_item", json!({"item_id": "a1"}))
        .await;
    assert!(e.ws_received().is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("at least one"));
}

#[tokio::test]
async fn remove_shopping_list_item_sends_the_item_id_and_returns_the_removed_item() {
    let (e, payload) = run(
        "remove_shopping_list_item",
        json!({"item_id": "a1"}),
        json!({"id": "a1", "name": "Milk", "complete": false}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "shopping_list/items/remove", "item_id": "a1"})
    );
    assert_eq!(
        payload,
        json!({"id": "a1", "name": "Milk", "complete": false})
    );
}

#[tokio::test]
async fn clear_completed_shopping_items_sends_no_payload() {
    let (e, payload) = run("clear_completed_shopping_items", json!({}), Value::Null).await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "shopping_list/items/clear"})
    );
    assert_eq!(payload, json!({"cleared": true}));
}

#[tokio::test]
async fn reorder_shopping_list_sends_the_item_ids_in_order() {
    let (e, payload) = run(
        "reorder_shopping_list",
        json!({"item_ids": ["a2", "a1"]}),
        Value::Null,
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "shopping_list/items/reorder", "item_ids": ["a2", "a1"]})
    );
    assert_eq!(payload, json!({"reordered": true, "count": 2}));
}

#[tokio::test]
async fn returns_an_error_when_a_websocket_command_fails() {
    let e = env_ws(register, failure("Item not found")).await;
    let out = e
        .call("remove_shopping_list_item", json!({"item_id": "nope"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("Item not found"));
}

#[tokio::test]
async fn returns_an_error_when_a_calendar_websocket_command_fails() {
    let e = env_ws(
        register,
        failure("Calendar does not support event creation"),
    )
    .await;
    let out = e
        .call(
            "create_calendar_event",
            json!({
                "entity_id": "calendar.holidays",
                "summary": "x",
                "start": "2026-12-01",
                "end": "2026-12-02"
            }),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("does not support event creation"));
}
