mod common;

use common::{env_ws, handshake, parsed, Env};
use homeassistant_mcp::tools::helpers::register;
use serde_json::{json, Value};

const DOMAINS: [&str; 12] = [
    "input_boolean",
    "input_number",
    "input_text",
    "input_select",
    "input_datetime",
    "input_button",
    "counter",
    "timer",
    "schedule",
    "zone",
    "person",
    "tag",
];

async fn replying(result: Value) -> Env {
    env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true, "result": result})),
    )
    .await
}

async fn failing(message: &str) -> Env {
    env_ws(
        register,
        handshake(
            json!({"id": 1, "type": "result", "success": false, "error": {"message": message}}),
        ),
    )
    .await
}

#[tokio::test]
async fn registers_the_four_generic_tools() {
    let e = replying(json!([])).await;
    assert_eq!(
        e.registry.names(),
        vec![
            "list_helpers",
            "create_helper",
            "update_helper",
            "delete_helper"
        ]
    );
}

#[tokio::test]
async fn accepts_exactly_the_storage_collection_helper_domains() {
    for tool in [
        "list_helpers",
        "create_helper",
        "update_helper",
        "delete_helper",
    ] {
        for domain in DOMAINS {
            let e = replying(json!([])).await;
            let out = e
                .call(tool, json!({"domain": domain, "id": "x", "config": {}}))
                .await;
            assert!(!out.is_error, "{tool} {domain}: {}", out.text);
        }
        for domain in ["light", "template", "group", "input_boolean/list", ""] {
            let e = replying(json!([])).await;
            let out = e
                .call(tool, json!({"domain": domain, "id": "x", "config": {}}))
                .await;
            assert!(out.is_error, "{tool} {domain}");
            assert!(out
                .text
                .starts_with("MCP error -32602: Input validation error"));
            assert!(e.ws_received().is_empty());
        }
        let e = replying(json!([])).await;
        let out = e.call(tool, json!({"id": "x", "config": {}})).await;
        assert!(out.is_error);
    }
}

#[tokio::test]
async fn update_and_delete_require_an_id_and_create_and_update_require_a_config() {
    let e = replying(json!({})).await;
    for (tool, args) in [
        ("update_helper", json!({"domain": "zone", "config": {}})),
        ("update_helper", json!({"domain": "zone", "id": "home"})),
        ("delete_helper", json!({"domain": "zone"})),
        ("create_helper", json!({"domain": "zone"})),
    ] {
        let out = e.call(tool, args).await;
        assert!(out.is_error);
        assert!(out
            .text
            .starts_with("MCP error -32602: Input validation error"));
    }
    assert!(e.ws_received().is_empty());
}

#[tokio::test]
async fn list_helpers_sends_domain_list_and_passes_the_items_through() {
    for domain in DOMAINS {
        let items = json!([{"id": "a", "name": "A"}]);
        let e = replying(items.clone()).await;
        let out = e.call("list_helpers", json!({"domain": domain})).await;
        assert_eq!(
            e.ws_received()[1],
            json!({"id": 1, "type": format!("{domain}/list")})
        );
        assert_eq!(parsed(&out), items);
    }
}

#[tokio::test]
async fn list_helpers_passes_the_person_storage_config_split_through() {
    let result = json!({
        "storage": [{"id": "orell", "name": "Orell", "device_trackers": ["device_tracker.phone"]}],
        "config": [{"id": "guest", "name": "Guest"}]
    });
    let e = replying(result.clone()).await;
    let out = e.call("list_helpers", json!({"domain": "person"})).await;
    assert_eq!(e.ws_received()[1]["type"], "person/list");
    assert_eq!(parsed(&out), result);
}

#[tokio::test]
async fn list_helpers_returns_an_empty_list_as_is() {
    let e = replying(json!([])).await;
    let out = e.call("list_helpers", json!({"domain": "counter"})).await;
    assert!(!out.is_error);
    assert_eq!(parsed(&out), json!([]));
}

#[tokio::test]
async fn create_helper_sends_the_config_to_domain_create_and_returns_the_created_item() {
    let created = json!({"id": "vacation_mode", "name": "Vacation mode", "icon": "mdi:beach"});
    let e = replying(created.clone()).await;
    let out = e
        .call(
            "create_helper",
            json!({"domain": "input_boolean", "config": {"name": "Vacation mode", "icon": "mdi:beach"}}),
        )
        .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "input_boolean/create", "name": "Vacation mode", "icon": "mdi:beach"})
    );
    assert_eq!(parsed(&out), created);
}

#[tokio::test]
async fn create_helper_forwards_nested_schedule_and_number_configs_unchanged() {
    let schedule = json!({
        "name": "Heating",
        "monday": [{"from": "06:00:00", "to": "08:00:00", "data": {"temp": 21}}],
        "sunday": [{"from": "08:00", "to": "24:00:00"}]
    });
    let e = replying(json!({})).await;
    e.call(
        "create_helper",
        json!({"domain": "schedule", "config": schedule}),
    )
    .await;
    let mut expected = json!({"id": 1, "type": "schedule/create"});
    expected
        .as_object_mut()
        .unwrap()
        .extend(schedule.as_object().unwrap().clone());
    assert_eq!(e.ws_received()[1], expected);

    let e = replying(json!({})).await;
    e.call(
        "create_helper",
        json!({"domain": "input_number", "config": {"name": "Target", "min": 5, "max": 30, "step": 0.5, "mode": "box"}}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "input_number/create", "name": "Target", "min": 5, "max": 30, "step": 0.5, "mode": "box"})
    );
}

#[tokio::test]
async fn create_helper_drops_id_and_type_keys_so_they_cannot_override_the_command() {
    let e = replying(json!({})).await;
    e.call(
        "create_helper",
        json!({"domain": "counter", "config": {"id": "old", "type": "evil/command", "name": "Visitors"}}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "counter/create", "name": "Visitors"})
    );
}

fn is_uuid_v4(text: &str) -> bool {
    let parts: Vec<&str> = text.split('-').collect();
    let lengths = [8, 4, 4, 4, 12];
    parts.len() == 5
        && parts
            .iter()
            .zip(lengths)
            .all(|(p, n)| p.len() == n && p.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
        && parts[2].starts_with('4')
        && matches!(parts[3].chars().next(), Some('8' | '9' | 'a' | 'b'))
}

#[tokio::test]
async fn create_helper_generates_a_tag_id_for_tags_when_none_is_given() {
    let mut seen = Vec::new();
    for _ in 0..3 {
        let e = replying(json!({"id": "x", "name": "Door"})).await;
        e.call(
            "create_helper",
            json!({"domain": "tag", "config": {"name": "Door"}}),
        )
        .await;
        let sent = e.ws_received()[1].clone();
        assert_eq!(sent["type"], "tag/create");
        assert_eq!(sent["name"], "Door");
        let tag_id = sent["tag_id"].as_str().unwrap().to_string();
        assert!(is_uuid_v4(&tag_id), "{tag_id}");
        let keys: Vec<&String> = sent.as_object().unwrap().keys().collect();
        assert_eq!(keys, vec!["id", "type", "name", "tag_id"]);
        seen.push(tag_id);
    }
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 3);
}

#[tokio::test]
async fn create_helper_keeps_an_explicit_tag_id() {
    let e = replying(json!({})).await;
    e.call(
        "create_helper",
        json!({"domain": "tag", "config": {"tag_id": "04-AB-CD", "name": "Keys"}}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "tag/create", "tag_id": "04-AB-CD", "name": "Keys"})
    );
    let e = replying(json!({})).await;
    e.call(
        "create_helper",
        json!({"domain": "tag", "config": {"tag_id": null}}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "tag/create", "tag_id": null})
    );
}

#[tokio::test]
async fn create_helper_does_not_add_a_tag_id_to_other_domains() {
    let e = replying(json!({})).await;
    e.call(
        "create_helper",
        json!({"domain": "zone", "config": {"name": "Work"}}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "zone/create", "name": "Work"})
    );
}

#[tokio::test]
async fn update_helper_sends_the_id_as_domain_id() {
    for domain in DOMAINS {
        let updated = json!({"id": "abc", "name": "New"});
        let e = replying(updated.clone()).await;
        let out = e
            .call(
                "update_helper",
                json!({"domain": domain, "id": "abc", "config": {"name": "New"}}),
            )
            .await;
        let mut expected = json!({"id": 1, "type": format!("{domain}/update"), "name": "New"});
        expected[format!("{domain}_id")] = json!("abc");
        assert_eq!(e.ws_received()[1], expected);
        assert_eq!(parsed(&out), updated);
    }
}

#[tokio::test]
async fn update_helper_cannot_be_redirected_by_id_type_or_its_own_id_key_in_the_config() {
    let e = replying(json!({})).await;
    e.call(
        "update_helper",
        json!({
            "domain": "input_select",
            "id": "mode",
            "config": {
                "id": "mode",
                "type": "evil/command",
                "input_select_id": "other",
                "name": "Mode",
                "options": ["a", "b"]
            }
        }),
    )
    .await;
    let sent = e.ws_received()[1].clone();
    assert_eq!(
        sent,
        json!({"id": 1, "type": "input_select/update", "input_select_id": "mode", "name": "Mode", "options": ["a", "b"]})
    );
    let keys: Vec<&String> = sent.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        vec!["id", "type", "input_select_id", "name", "options"]
    );
}

#[tokio::test]
async fn update_helper_forwards_a_partial_zone_config_and_a_person_with_device_trackers() {
    let e = replying(json!({})).await;
    e.call(
        "update_helper",
        json!({"domain": "zone", "id": "work", "config": {"radius": 250}}),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({"id": 1, "type": "zone/update", "radius": 250, "zone_id": "work"})
    );
    let e = replying(json!({})).await;
    e.call(
        "update_helper",
        json!({
            "domain": "person",
            "id": "orell",
            "config": {"name": "Orell", "device_trackers": ["device_tracker.phone"], "user_id": null}
        }),
    )
    .await;
    assert_eq!(
        e.ws_received()[1],
        json!({
            "id": 1,
            "type": "person/update",
            "name": "Orell",
            "device_trackers": ["device_tracker.phone"],
            "user_id": null,
            "person_id": "orell"
        })
    );
}

#[tokio::test]
async fn delete_helper_sends_the_id_as_domain_id_and_reports_success() {
    for domain in DOMAINS {
        let e = replying(Value::Null).await;
        let out = e
            .call("delete_helper", json!({"domain": domain, "id": "abc"}))
            .await;
        let mut expected = json!({"id": 1, "type": format!("{domain}/delete")});
        expected[format!("{domain}_id")] = json!("abc");
        assert_eq!(e.ws_received()[1], expected);
        assert_eq!(
            parsed(&out),
            json!({"domain": domain, "id": "abc", "deleted": true})
        );
    }
}

#[tokio::test]
async fn returns_an_error_when_home_assistant_rejects_the_command() {
    for (tool, args) in [
        ("list_helpers", json!({"domain": "input_boolean"})),
        (
            "create_helper",
            json!({"domain": "input_boolean", "config": {"name": "X"}}),
        ),
        (
            "update_helper",
            json!({"domain": "input_boolean", "id": "nope", "config": {"name": "X"}}),
        ),
        (
            "delete_helper",
            json!({"domain": "input_boolean", "id": "nope"}),
        ),
    ] {
        let e = failing("Unable to find input_boolean_id nope").await;
        let out = e.call(tool, args).await;
        assert!(out.is_error);
        assert!(out.text.contains("Unable to find input_boolean_id nope"));
    }
}
