mod common;

use common::{env_routed, failure, result};
use serde_json::{json, Value};

use homeassistant_mcp::tools::registry::register;

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

const UPDATE: &str = "config/entity_registry/update";

#[tokio::test]
async fn list_registry_entities_summarizes_entries_and_filters_by_domain() {
    let e = env_routed(
        register,
        vec![(
            "config/entity_registry/list",
            result(json!([
                {"entity_id": "light.kitchen", "original_name": "Kitchen", "platform": "hue", "area_id": "kitchen", "device_id": "d1"},
                {"entity_id": "sensor.temp", "name": "Temp", "platform": "mqtt", "disabled_by": "user"},
            ])),
        )],
    )
    .await;
    let out = e
        .call("list_registry_entities", json!({"domain": "light"}))
        .await;
    assert_eq!(
        e.sent(),
        vec![json!({"type": "config/entity_registry/list"})]
    );
    let p = parsed(&out.text);
    assert_eq!(p["count"], 1);
    let first = &p["entities"][0];
    assert_eq!(first["entity_id"], "light.kitchen");
    assert_eq!(first["name"], "Kitchen");
    assert_eq!(first["platform"], "hue");
    assert_eq!(first["area_id"], "kitchen");
    assert_eq!(first["device_id"], "d1");
}

#[tokio::test]
async fn list_registry_entities_can_exclude_disabled_entities() {
    let e = env_routed(
        register,
        vec![(
            "config/entity_registry/list",
            result(json!([
                {"entity_id": "light.kitchen", "original_name": "Kitchen"},
                {"entity_id": "light.old", "original_name": "Old", "disabled_by": "integration"},
            ])),
        )],
    )
    .await;
    let p = parsed(
        &e.call("list_registry_entities", json!({"include_disabled": false}))
            .await
            .text,
    );
    assert_eq!(p["count"], 1);
    assert_eq!(p["entities"][0]["entity_id"], "light.kitchen");
}

#[tokio::test]
async fn list_registry_entities_falls_back_to_null_for_missing_name_and_category_fields() {
    let e = env_routed(
        register,
        vec![(
            "config/entity_registry/list",
            result(json!([{"entity_id": "sensor.x", "platform": "mqtt"}])),
        )],
    )
    .await;
    let p = parsed(&e.call("list_registry_entities", json!({})).await.text);
    assert_eq!(
        p["entities"][0],
        json!({
            "entity_id": "sensor.x",
            "name": null,
            "platform": "mqtt",
            "area_id": null,
            "device_id": null,
            "entity_category": null,
            "disabled_by": null,
            "hidden_by": null,
        })
    );
}

#[tokio::test]
async fn rename_entity_sends_name_and_new_entity_id_to_the_registry_update() {
    let e = env_routed(
        register,
        vec![(
            UPDATE,
            result(json!({"entity_entry": {"entity_id": "cover.wz_links"}})),
        )],
    )
    .await;
    let out = e
        .call(
            "rename_entity",
            json!({
                "entity_id": "cover.storen_wohnzimmer_links",
                "name": "Wohnzimmer Links",
                "new_entity_id": "cover.wz_links",
            }),
        )
        .await;
    assert_eq!(
        e.sent(),
        vec![json!({
            "type": UPDATE,
            "entity_id": "cover.storen_wohnzimmer_links",
            "name": "Wohnzimmer Links",
            "new_entity_id": "cover.wz_links",
        })]
    );
    assert_eq!(
        parsed(&out.text)["entity_entry"]["entity_id"],
        "cover.wz_links"
    );
}

#[tokio::test]
async fn rename_entity_forwards_a_null_name_to_revert_to_the_original_name() {
    let e = env_routed(
        register,
        vec![(UPDATE, result(json!({"entity_entry": {}})))],
    )
    .await;
    e.call(
        "rename_entity",
        json!({"entity_id": "cover.wz_links", "name": null}),
    )
    .await;
    assert_eq!(
        e.sent(),
        vec![json!({"type": UPDATE, "entity_id": "cover.wz_links", "name": null})]
    );
}

#[tokio::test]
async fn rename_entity_requires_at_least_one_of_name_or_new_entity_id() {
    let e = env_routed(register, vec![]).await;
    let out = e
        .call("rename_entity", json!({"entity_id": "cover.wz_links"}))
        .await;
    assert!(e.sent().is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("at least one"));
}

#[tokio::test]
async fn rename_entity_rejects_a_new_entity_id_that_changes_the_domain() {
    let e = env_routed(register, vec![]).await;
    let out = e
        .call(
            "rename_entity",
            json!({"entity_id": "cover.wz_links", "new_entity_id": "light.wz_links"}),
        )
        .await;
    assert!(e.sent().is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("cover"));
    assert_eq!(
        out.text,
        "Error: new_entity_id must stay in the 'cover' domain (got 'light.wz_links')"
    );
}

#[tokio::test]
async fn set_entity_enabled_disables_each_entity_with_disabled_by_user() {
    let e = env_routed(
        register,
        vec![
            (
                UPDATE,
                result(json!({"entity_entry": {"entity_id": "sensor.a", "disabled_by": "user"}})),
            ),
            (
                UPDATE,
                result(json!({"entity_entry": {"entity_id": "sensor.b", "disabled_by": "user"}})),
            ),
        ],
    )
    .await;
    let out = e
        .call(
            "set_entity_enabled",
            json!({"entity_ids": ["sensor.a", "sensor.b"], "enabled": false}),
        )
        .await;
    assert_eq!(
        e.sent(),
        vec![
            json!({"type": UPDATE, "entity_id": "sensor.a", "disabled_by": "user"}),
            json!({"type": UPDATE, "entity_id": "sensor.b", "disabled_by": "user"}),
        ]
    );
    let p = parsed(&out.text);
    assert_eq!(p["enabled"], false);
    assert_eq!(p["count"], 2);
    assert_eq!(p["succeeded"], 2);
    assert_eq!(p["failed"], 0);
    assert_eq!(
        p["results"],
        json!([
            {"entity_id": "sensor.a", "ok": true, "disabled_by": "user"},
            {"entity_id": "sensor.b", "ok": true, "disabled_by": "user"},
        ])
    );
    assert!(p.get("note").is_none());
}

#[tokio::test]
async fn set_entity_enabled_enables_with_disabled_by_null_and_surfaces_the_reload_hints() {
    let e = env_routed(
        register,
        vec![
            (UPDATE, result(json!({"entity_entry": {"entity_id": "sensor.a", "disabled_by": null}, "reload_delay": 30}))),
            (UPDATE, result(json!({"entity_entry": {"entity_id": "sensor.b", "disabled_by": null}, "require_restart": true}))),
        ],
    )
    .await;
    let out = e
        .call(
            "set_entity_enabled",
            json!({"entity_ids": ["sensor.a", "sensor.b"], "enabled": true}),
        )
        .await;
    assert_eq!(
        e.sent()[0],
        json!({"type": UPDATE, "entity_id": "sensor.a", "disabled_by": null})
    );
    let p = parsed(&out.text);
    assert_eq!(p["enabled"], true);
    assert_eq!(p["succeeded"], 2);
    assert_eq!(
        p["results"][0],
        json!({"entity_id": "sensor.a", "ok": true, "disabled_by": null, "reload_delay": 30})
    );
    assert_eq!(
        p["results"][1],
        json!({"entity_id": "sensor.b", "ok": true, "disabled_by": null, "require_restart": true})
    );
    assert!(p["note"]
        .as_str()
        .unwrap()
        .contains("not available immediately"));
}

#[tokio::test]
async fn set_entity_enabled_keeps_going_after_a_failure_and_reports_it_per_entity() {
    let e = env_routed(
        register,
        vec![
            (
                UPDATE,
                result(json!({"entity_entry": {"entity_id": "sensor.a", "disabled_by": null}})),
            ),
            (UPDATE, failure(None, "Entity not found")),
            (
                UPDATE,
                result(json!({"entity_entry": {"entity_id": "sensor.c", "disabled_by": null}})),
            ),
        ],
    )
    .await;
    let out = e
        .call(
            "set_entity_enabled",
            json!({"entity_ids": ["sensor.a", "sensor.missing", "sensor.c"], "enabled": true}),
        )
        .await;
    assert_eq!(e.sent().len(), 3);
    assert!(!out.is_error);
    let p = parsed(&out.text);
    assert_eq!(p["count"], 3);
    assert_eq!(p["succeeded"], 2);
    assert_eq!(p["failed"], 1);
    assert_eq!(p["results"][1]["ok"], false);
    assert!(p["results"][1]["error"]
        .as_str()
        .unwrap()
        .contains("Entity not found"));
    assert_eq!(p["results"][2]["entity_id"], "sensor.c");
    assert_eq!(p["results"][2]["ok"], true);
}

#[tokio::test]
async fn set_entity_enabled_omits_the_note_when_every_entity_failed() {
    let e = env_routed(register, vec![(UPDATE, failure(None, "nope"))]).await;
    let p = parsed(
        &e.call(
            "set_entity_enabled",
            json!({"entity_ids": ["sensor.a"], "enabled": true}),
        )
        .await
        .text,
    );
    assert_eq!(p["failed"], 1);
    assert!(p.get("note").is_none());
}

#[tokio::test]
async fn remove_entity_removes_an_entity_whose_state_is_restored() {
    let e = env_routed(
        register,
        vec![
            (
                "get_states",
                result(json!([{
                    "entity_id": "light.licht_keller_wc",
                    "state": "unavailable",
                    "attributes": {"restored": true},
                }])),
            ),
            ("config/entity_registry/remove", result(Value::Null)),
        ],
    )
    .await;
    let out = e
        .call(
            "remove_entity",
            json!({"entity_id": "light.licht_keller_wc"}),
        )
        .await;
    assert_eq!(
        e.sent(),
        vec![
            json!({"type": "get_states"}),
            json!({"type": "config/entity_registry/remove", "entity_id": "light.licht_keller_wc"}),
        ]
    );
    assert_eq!(
        parsed(&out.text),
        json!({"removed": "light.licht_keller_wc"})
    );
}

#[tokio::test]
async fn remove_entity_removes_an_entity_that_has_no_state_at_all() {
    let e = env_routed(
        register,
        vec![
            ("get_states", result(json!([]))),
            ("config/entity_registry/remove", result(Value::Null)),
        ],
    )
    .await;
    let out = e
        .call(
            "remove_entity",
            json!({"entity_id": "sensor.disabled_orphan"}),
        )
        .await;
    assert_eq!(e.sent().len(), 2);
    assert!(!out.is_error);
}

#[tokio::test]
async fn remove_entity_refuses_an_entity_still_provided_by_a_loaded_integration() {
    let e = env_routed(
        register,
        vec![(
            "get_states",
            result(json!([{"entity_id": "light.kitchen", "state": "on", "attributes": {}}])),
        )],
    )
    .await;
    let out = e
        .call("remove_entity", json!({"entity_id": "light.kitchen"}))
        .await;
    assert_eq!(e.sent().len(), 1);
    assert!(out.is_error);
    assert!(out.text.contains("still provided by a loaded integration"));
    assert!(out.text.contains("(state 'on')"));
}

#[tokio::test]
async fn remove_entity_surfaces_the_registry_error_for_an_unknown_entity() {
    let e = env_routed(
        register,
        vec![
            ("get_states", result(json!([]))),
            (
                "config/entity_registry/remove",
                failure(None, "Entity not found"),
            ),
        ],
    )
    .await;
    let out = e
        .call("remove_entity", json!({"entity_id": "light.nope"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("Entity not found"));
}

#[tokio::test]
async fn list_devices_prefers_name_by_user_over_name() {
    let e = env_routed(
        register,
        vec![(
            "config/device_registry/list",
            result(json!([{
                "id": "d1",
                "name": "Generic",
                "name_by_user": "Living Room TV",
                "manufacturer": "Sony",
                "model": "X",
            }])),
        )],
    )
    .await;
    let out = e.call("list_devices", json!({})).await;
    assert_eq!(
        e.sent(),
        vec![json!({"type": "config/device_registry/list"})]
    );
    let device = &parsed(&out.text)["devices"][0];
    assert_eq!(device["name"], "Living Room TV");
    assert_eq!(device["name_by_user"], "Living Room TV");
}

#[tokio::test]
async fn list_devices_reports_a_null_name_by_user_when_the_device_has_no_override() {
    let e = env_routed(
        register,
        vec![(
            "config/device_registry/list",
            result(json!([
                {"id": "d1", "name": "Generic"},
                {"id": "d2", "name": "Lamp", "config_entries": ["e1"]},
            ])),
        )],
    )
    .await;
    let p = parsed(&e.call("list_devices", json!({})).await.text);
    assert_eq!(p["count"], 2);
    assert_eq!(p["devices"][1]["config_entries"], json!(["e1"]));
    assert_eq!(
        p["devices"][0],
        json!({
            "id": "d1",
            "name": "Generic",
            "name_by_user": null,
            "manufacturer": null,
            "model": null,
            "area_id": null,
            "config_entries": [],
        })
    );
}

#[tokio::test]
async fn rename_device_sends_name_by_user_and_area_id_to_the_device_registry_update() {
    let e = env_routed(
        register,
        vec![(
            "config/device_registry/update",
            result(json!({"id": "d1", "name_by_user": "Licht Keller WC"})),
        )],
    )
    .await;
    let out = e
        .call(
            "rename_device",
            json!({"device_id": "d1", "name_by_user": "Licht Keller WC", "area_id": "keller"}),
        )
        .await;
    assert_eq!(
        e.sent(),
        vec![json!({
            "type": "config/device_registry/update",
            "device_id": "d1",
            "name_by_user": "Licht Keller WC",
            "area_id": "keller",
        })]
    );
    assert_eq!(parsed(&out.text)["name_by_user"], "Licht Keller WC");
}

#[tokio::test]
async fn rename_device_forwards_a_null_name_by_user_to_revert_to_the_integrations_name() {
    let e = env_routed(
        register,
        vec![(
            "config/device_registry/update",
            result(json!({"id": "d1", "name_by_user": null})),
        )],
    )
    .await;
    e.call(
        "rename_device",
        json!({"device_id": "d1", "name_by_user": null}),
    )
    .await;
    assert_eq!(
        e.sent(),
        vec![
            json!({"type": "config/device_registry/update", "device_id": "d1", "name_by_user": null})
        ]
    );
}

#[tokio::test]
async fn rename_device_requires_at_least_one_of_name_by_user_or_area_id() {
    let e = env_routed(register, vec![]).await;
    let out = e.call("rename_device", json!({"device_id": "d1"})).await;
    assert!(e.sent().is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("at least one"));
}

#[tokio::test]
async fn list_areas_passes_the_registry_result_through() {
    let e = env_routed(
        register,
        vec![(
            "config/area_registry/list",
            result(json!([{"area_id": "kitchen", "name": "Kitchen"}])),
        )],
    )
    .await;
    let out = e.call("list_areas", json!({})).await;
    assert_eq!(e.sent(), vec![json!({"type": "config/area_registry/list"})]);
    assert_eq!(
        parsed(&out.text),
        json!([{"area_id": "kitchen", "name": "Kitchen"}])
    );
}

#[tokio::test]
async fn list_labels_passes_the_registry_result_through() {
    let e = env_routed(
        register,
        vec![(
            "config/label_registry/list",
            result(json!([{"label_id": "l", "name": "L"}])),
        )],
    )
    .await;
    let out = e.call("list_labels", json!({})).await;
    assert_eq!(
        e.sent(),
        vec![json!({"type": "config/label_registry/list"})]
    );
    assert_eq!(parsed(&out.text), json!([{"label_id": "l", "name": "L"}]));
}

#[tokio::test]
async fn returns_an_error_when_the_websocket_command_rejects() {
    let e = env_routed(
        register,
        vec![("config/label_registry/list", failure(None, "auth failed"))],
    )
    .await;
    let out = e.call("list_labels", json!({})).await;
    assert!(out.is_error);
    assert!(out.text.contains("auth failed"));
}
