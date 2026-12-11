mod common;

use common::{env_ws, handshake, parsed, Env};
use homeassistant_mcp::tools::organization::register;
use serde_json::{json, Value};

fn reply(result: Value) -> Value {
    json!({"id": 1, "type": "result", "success": true, "result": result})
}

fn failure(message: &str) -> Value {
    json!({"id": 1, "type": "result", "success": false, "error": {"code": "boom", "message": message}})
}

async fn run(
    tool: &str,
    args: Value,
    result: Value,
) -> (Env, homeassistant_mcp::registry::Outcome) {
    let e = env_ws(register, handshake(reply(result))).await;
    let out = e.call(tool, args).await;
    (e, out)
}

fn sent(e: &Env) -> Value {
    e.ws_received()[1].clone()
}

fn command(ty: &str, payload: Value) -> Value {
    let mut message = json!({"id": 1, "type": ty});
    for (k, v) in payload.as_object().cloned().unwrap_or_default() {
        message[k] = v;
    }
    message
}

fn cases() -> Vec<(&'static str, Value, &'static str, Value)> {
    vec![
        (
            "create_area",
            json!({"name": "Kitchen"}),
            "config/area_registry/create",
            json!({"name": "Kitchen"}),
        ),
        (
            "update_area",
            json!({"area_id": "kitchen", "name": "Küche"}),
            "config/area_registry/update",
            json!({"area_id": "kitchen", "name": "Küche"}),
        ),
        (
            "delete_area",
            json!({"area_id": "kitchen"}),
            "config/area_registry/delete",
            json!({"area_id": "kitchen"}),
        ),
        (
            "reorder_areas",
            json!({"area_ids": ["b", "a"]}),
            "config/area_registry/reorder",
            json!({"area_ids": ["b", "a"]}),
        ),
        (
            "list_floors",
            json!({}),
            "config/floor_registry/list",
            json!({}),
        ),
        (
            "create_floor",
            json!({"name": "Ground"}),
            "config/floor_registry/create",
            json!({"name": "Ground"}),
        ),
        (
            "update_floor",
            json!({"floor_id": "ground", "name": "EG"}),
            "config/floor_registry/update",
            json!({"floor_id": "ground", "name": "EG"}),
        ),
        (
            "delete_floor",
            json!({"floor_id": "ground"}),
            "config/floor_registry/delete",
            json!({"floor_id": "ground"}),
        ),
        (
            "reorder_floors",
            json!({"floor_ids": ["b", "a"]}),
            "config/floor_registry/reorder",
            json!({"floor_ids": ["b", "a"]}),
        ),
        (
            "create_label",
            json!({"name": "Battery"}),
            "config/label_registry/create",
            json!({"name": "Battery"}),
        ),
        (
            "update_label",
            json!({"label_id": "battery", "name": "Batt"}),
            "config/label_registry/update",
            json!({"label_id": "battery", "name": "Batt"}),
        ),
        (
            "delete_label",
            json!({"label_id": "battery"}),
            "config/label_registry/delete",
            json!({"label_id": "battery"}),
        ),
        (
            "list_categories",
            json!({"scope": "automation"}),
            "config/category_registry/list",
            json!({"scope": "automation"}),
        ),
        (
            "create_category",
            json!({"scope": "automation", "name": "Lighting"}),
            "config/category_registry/create",
            json!({"scope": "automation", "name": "Lighting"}),
        ),
        (
            "update_category",
            json!({"scope": "automation", "category_id": "lighting", "name": "Lights"}),
            "config/category_registry/update",
            json!({"scope": "automation", "category_id": "lighting", "name": "Lights"}),
        ),
        (
            "delete_category",
            json!({"scope": "automation", "category_id": "lighting"}),
            "config/category_registry/delete",
            json!({"scope": "automation", "category_id": "lighting"}),
        ),
        (
            "get_registry_entity",
            json!({"entity_id": "light.kitchen"}),
            "config/entity_registry/get",
            json!({"entity_id": "light.kitchen"}),
        ),
        (
            "get_registry_entities",
            json!({"entity_ids": ["light.kitchen", "sensor.temp"]}),
            "config/entity_registry/get_entries",
            json!({"entity_ids": ["light.kitchen", "sensor.temp"]}),
        ),
        (
            "update_registry_entity",
            json!({"entity_id": "light.kitchen", "icon": "mdi:flash"}),
            "config/entity_registry/update",
            json!({"entity_id": "light.kitchen", "icon": "mdi:flash"}),
        ),
        (
            "get_automatic_entity_ids",
            json!({"entity_ids": ["light.kitchen_2"]}),
            "config/entity_registry/get_automatic_entity_ids",
            json!({"entity_ids": ["light.kitchen_2"]}),
        ),
        (
            "get_entity_registry_settings",
            json!({}),
            "config/entity_registry/settings/get",
            json!({}),
        ),
        (
            "update_entity_registry_settings",
            json!({"entity_id_parts": ["area", "device", "entity"]}),
            "config/entity_registry/settings/update",
            json!({"entity_id_parts": ["area", "device", "entity"]}),
        ),
        (
            "update_device",
            json!({"device_id": "d1", "labels": ["battery"]}),
            "config/device_registry/update",
            json!({"device_id": "d1", "labels": ["battery"]}),
        ),
        (
            "remove_device",
            json!({"device_id": "d1"}),
            "config/device_registry/remove",
            json!({"device_id": "d1"}),
        ),
        (
            "list_composite_splits",
            json!({}),
            "config/device_registry/list_composite_splits",
            json!({}),
        ),
        (
            "list_linked_devices",
            json!({"device_id": "d1"}),
            "config/device_registry/list_linked_devices",
            json!({"device_id": "d1"}),
        ),
        (
            "search_related",
            json!({"item_type": "area", "item_id": "kitchen"}),
            "search/related",
            json!({"item_type": "area", "item_id": "kitchen"}),
        ),
        (
            "list_exposed_entities",
            json!({}),
            "homeassistant/expose_entity/list",
            json!({}),
        ),
        (
            "set_entity_exposure",
            json!({"assistants": ["conversation"], "entity_ids": ["light.kitchen"], "should_expose": true}),
            "homeassistant/expose_entity",
            json!({"assistants": ["conversation"], "entity_ids": ["light.kitchen"], "should_expose": true}),
        ),
        (
            "get_expose_new_entities",
            json!({"assistant": "conversation"}),
            "homeassistant/expose_new_entities/get",
            json!({"assistant": "conversation"}),
        ),
        (
            "set_expose_new_entities",
            json!({"assistant": "cloud.alexa", "expose_new": false}),
            "homeassistant/expose_new_entities/set",
            json!({"assistant": "cloud.alexa", "expose_new": false}),
        ),
    ]
}

#[tokio::test]
async fn registers_every_tool_exactly_once() {
    let e = common::env(register).await;
    let mut names: Vec<_> = e.registry.names();
    names.sort();
    let mut expected: Vec<_> = cases().iter().map(|c| c.0).collect();
    expected.sort();
    assert_eq!(expected.len(), 31);
    let mut unique = expected.clone();
    unique.dedup();
    assert_eq!(unique.len(), expected.len());
    assert_eq!(names, expected);
}

#[tokio::test]
async fn every_tool_sends_the_exact_command_and_payload() {
    for (tool, args, ty, payload) in cases() {
        let (e, out) = run(tool, args, json!({})).await;
        assert!(!out.is_error, "{tool}: {}", out.text);
        assert_eq!(e.ws_received().len(), 2, "{tool}");
        assert_eq!(sent(&e), command(ty, payload), "{tool}");
    }
}

#[tokio::test]
async fn every_tool_returns_an_error_when_the_command_fails() {
    for (tool, args, _, _) in cases() {
        let e = env_ws(register, handshake(failure("boom"))).await;
        let out = e.call(tool, args).await;
        assert!(out.is_error, "{tool}");
        assert!(out.text.contains("boom"), "{tool}: {}", out.text);
    }
}

#[tokio::test]
async fn create_area_sends_every_provided_field_and_returns_the_new_entry() {
    let entry = json!({"area_id": "kitchen", "name": "Kitchen", "floor_id": "ground"});
    let args = json!({
        "name": "Kitchen",
        "floor_id": "ground",
        "aliases": ["Küche"],
        "icon": "mdi:silverware-fork-knife",
        "labels": ["battery"],
        "picture": "/local/kitchen.jpg",
        "humidity_entity_id": "sensor.kitchen_humidity",
        "temperature_entity_id": "sensor.kitchen_temperature"
    });
    let (e, out) = run("create_area", args.clone(), entry.clone()).await;
    assert_eq!(sent(&e), command("config/area_registry/create", args));
    assert_eq!(parsed(&out), entry);
}

#[tokio::test]
async fn update_area_sends_only_the_provided_fields() {
    let (e, _) = run(
        "update_area",
        json!({"area_id": "kitchen", "aliases": ["Küche"], "labels": []}),
        json!({}),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "config/area_registry/update",
            json!({"area_id": "kitchen", "aliases": ["Küche"], "labels": []})
        )
    );
}

#[tokio::test]
async fn update_area_forwards_null_to_clear_nullable_fields() {
    let args = json!({
        "area_id": "kitchen",
        "floor_id": null,
        "icon": null,
        "picture": null,
        "humidity_entity_id": null,
        "temperature_entity_id": null
    });
    let (e, _) = run("update_area", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/area_registry/update", args));
}

#[tokio::test]
async fn delete_area_and_reorder_areas_report_what_they_did() {
    let (_, deleted) = run(
        "delete_area",
        json!({"area_id": "kitchen"}),
        json!("success"),
    )
    .await;
    assert_eq!(parsed(&deleted), json!({"deleted": "kitchen"}));
    let (_, reordered) = run(
        "reorder_areas",
        json!({"area_ids": ["b", "a"]}),
        Value::Null,
    )
    .await;
    assert_eq!(
        parsed(&reordered),
        json!({"reordered": true, "area_ids": ["b", "a"]})
    );
}

#[tokio::test]
async fn list_floors_passes_the_registry_result_through() {
    let floors = json!([{"floor_id": "ground", "name": "Ground", "level": 0}]);
    let (_, out) = run("list_floors", json!({}), floors.clone()).await;
    assert_eq!(parsed(&out), floors);
}

#[tokio::test]
async fn create_floor_sends_level_zero_and_negative_levels() {
    let ground =
        json!({"name": "Ground", "level": 0, "icon": "mdi:home-floor-0", "aliases": ["EG"]});
    let (e, _) = run("create_floor", ground.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/floor_registry/create", ground));
    let (e, _) = run(
        "create_floor",
        json!({"name": "Basement", "level": -1}),
        json!({}),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "config/floor_registry/create",
            json!({"name": "Basement", "level": -1})
        )
    );
}

#[tokio::test]
async fn update_floor_forwards_null_for_level_and_icon() {
    let args = json!({"floor_id": "ground", "level": null, "icon": null});
    let (e, _) = run("update_floor", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/floor_registry/update", args));
}

#[tokio::test]
async fn delete_floor_and_reorder_floors_report_what_they_did() {
    let (_, deleted) = run("delete_floor", json!({"floor_id": "ground"}), Value::Null).await;
    assert_eq!(parsed(&deleted), json!({"deleted": "ground"}));
    let (_, reordered) = run(
        "reorder_floors",
        json!({"floor_ids": ["b", "a"]}),
        Value::Null,
    )
    .await;
    assert_eq!(
        parsed(&reordered),
        json!({"reordered": true, "floor_ids": ["b", "a"]})
    );
}

#[tokio::test]
async fn create_label_sends_every_provided_field() {
    let args = json!({"name": "Battery", "color": "#ff0000", "icon": "mdi:battery", "description": "Battery powered"});
    let (e, _) = run("create_label", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/label_registry/create", args));
}

#[tokio::test]
async fn update_label_forwards_null_to_clear_color_icon_and_description() {
    let args = json!({"label_id": "battery", "color": null, "icon": null, "description": null});
    let (e, _) = run("update_label", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/label_registry/update", args));
}

#[tokio::test]
async fn delete_label_reports_what_it_did() {
    let (_, out) = run("delete_label", json!({"label_id": "battery"}), Value::Null).await;
    assert_eq!(parsed(&out), json!({"deleted": "battery"}));
}

#[tokio::test]
async fn list_categories_passes_the_registry_result_through() {
    let categories = json!([{"category_id": "lighting", "name": "Lighting", "icon": null}]);
    let (_, out) = run(
        "list_categories",
        json!({"scope": "automation"}),
        categories.clone(),
    )
    .await;
    assert_eq!(parsed(&out), categories);
}

#[tokio::test]
async fn create_category_sends_the_icon_when_provided() {
    let args = json!({"scope": "script", "name": "Lighting", "icon": "mdi:lightbulb"});
    let (e, _) = run("create_category", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/category_registry/create", args));
}

#[tokio::test]
async fn update_category_forwards_a_null_icon() {
    let args = json!({"scope": "automation", "category_id": "lighting", "icon": null});
    let (e, _) = run("update_category", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/category_registry/update", args));
}

#[tokio::test]
async fn delete_category_reports_the_scope_and_id_it_removed() {
    let (_, out) = run(
        "delete_category",
        json!({"scope": "automation", "category_id": "lighting"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        parsed(&out),
        json!({"deleted": "lighting", "scope": "automation"})
    );
}

#[tokio::test]
async fn get_registry_entity_returns_the_full_entry_untouched() {
    let entry =
        json!({"entity_id": "light.kitchen", "labels": ["battery"], "options": {}, "aliases": []});
    let (_, out) = run(
        "get_registry_entity",
        json!({"entity_id": "light.kitchen"}),
        entry.clone(),
    )
    .await;
    assert_eq!(parsed(&out), entry);
}

#[tokio::test]
async fn get_registry_entities_keeps_null_for_unknown_entities() {
    let result = json!({"light.kitchen": {"entity_id": "light.kitchen"}, "light.nope": null});
    let (_, out) = run(
        "get_registry_entities",
        json!({"entity_ids": ["light.kitchen", "light.nope"]}),
        result.clone(),
    )
    .await;
    assert_eq!(parsed(&out), result);
}

#[tokio::test]
async fn update_registry_entity_sends_every_supported_field() {
    let args = json!({
        "entity_id": "sensor.temp",
        "area_id": "kitchen",
        "labels": ["battery"],
        "icon": "mdi:thermometer",
        "hidden_by": "user",
        "device_class": "temperature",
        "aliases": ["Kitchen temperature", null],
        "categories": {"automation": "lighting", "script": null},
        "options_domain": "sensor",
        "options": {"display_precision": 1}
    });
    let (e, out) = run(
        "update_registry_entity",
        args.clone(),
        json!({"entity_entry": {"entity_id": "sensor.temp"}}),
    )
    .await;
    assert_eq!(sent(&e), command("config/entity_registry/update", args));
    assert_eq!(parsed(&out)["entity_entry"]["entity_id"], "sensor.temp");
}

#[tokio::test]
async fn update_registry_entity_forwards_null_to_clear_nullable_fields() {
    let args = json!({"entity_id": "sensor.temp", "area_id": null, "icon": null, "hidden_by": null, "device_class": null});
    let (e, _) = run("update_registry_entity", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/entity_registry/update", args));
}

#[tokio::test]
async fn update_registry_entity_can_remove_a_domains_options_with_options_null() {
    let args = json!({"entity_id": "sensor.temp", "options_domain": "sensor", "options": null});
    let (e, _) = run("update_registry_entity", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("config/entity_registry/update", args));
}

#[tokio::test]
async fn update_registry_entity_does_not_send_name_new_entity_id_or_disabled_by() {
    let (e, _) = run(
        "update_registry_entity",
        json!({"entity_id": "sensor.temp", "icon": "mdi:flash", "name": "x", "new_entity_id": "sensor.x", "disabled_by": "user"}),
        json!({}),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "config/entity_registry/update",
            json!({"entity_id": "sensor.temp", "icon": "mdi:flash"})
        )
    );
}

#[tokio::test]
async fn update_registry_entity_requires_options_domain_and_options_together() {
    for args in [
        json!({"entity_id": "sensor.temp", "options_domain": "sensor"}),
        json!({"entity_id": "sensor.temp", "options": {"display_precision": 1}}),
    ] {
        let e = env_ws(register, handshake(reply(json!({})))).await;
        let out = e.call("update_registry_entity", args).await;
        assert!(out.is_error);
        assert!(out.text.contains("together"));
        assert!(e.ws_received().is_empty());
    }
}

#[tokio::test]
async fn get_automatic_entity_ids_returns_the_proposed_ids() {
    let result = json!({"light.kitchen_2": "light.kitchen", "light.nope": null});
    let (_, out) = run(
        "get_automatic_entity_ids",
        json!({"entity_ids": ["light.kitchen_2", "light.nope"]}),
        result.clone(),
    )
    .await;
    assert_eq!(parsed(&out), result);
}

#[tokio::test]
async fn get_automatic_entity_ids_forwards_overrides() {
    let overrides = json!({"light.kitchen_2": {"area_id": "kitchen", "name": null}});
    let (e, _) = run(
        "get_automatic_entity_ids",
        json!({"entity_ids": ["light.kitchen_2"], "overrides": overrides}),
        json!({"light.kitchen_2": "light.kitchen"}),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "config/entity_registry/get_automatic_entity_ids",
            json!({"entity_ids": ["light.kitchen_2"], "overrides": overrides})
        )
    );
}

#[tokio::test]
async fn entity_registry_settings_are_read_and_reset() {
    let (_, out) = run(
        "get_entity_registry_settings",
        json!({}),
        json!({"entity_id_parts": null}),
    )
    .await;
    assert_eq!(parsed(&out), json!({"entity_id_parts": null}));
    let (e, out) = run(
        "update_entity_registry_settings",
        json!({"entity_id_parts": null}),
        json!({"entity_id_parts": null}),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "config/entity_registry/settings/update",
            json!({"entity_id_parts": null})
        )
    );
    assert_eq!(parsed(&out), json!({"entity_id_parts": null}));
}

#[tokio::test]
async fn update_device_forwards_disabled_by_user_and_null_separately_from_labels() {
    for value in [json!("user"), Value::Null] {
        let (e, _) = run(
            "update_device",
            json!({"device_id": "d1", "disabled_by": value}),
            json!({}),
        )
        .await;
        assert_eq!(
            sent(&e),
            command(
                "config/device_registry/update",
                json!({"device_id": "d1", "disabled_by": value})
            )
        );
    }
}

#[tokio::test]
async fn update_device_returns_the_updated_entry_and_ignores_name_and_area() {
    let (e, out) = run(
        "update_device",
        json!({"device_id": "d1", "labels": [], "name_by_user": "x", "area_id": "kitchen"}),
        json!({"id": "d1", "labels": []}),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "config/device_registry/update",
            json!({"device_id": "d1", "labels": []})
        )
    );
    assert_eq!(parsed(&out), json!({"id": "d1", "labels": []}));
}

#[tokio::test]
async fn remove_device_reports_the_removed_id_and_surfaces_refusals() {
    let (_, out) = run("remove_device", json!({"device_id": "d1"}), Value::Null).await;
    assert_eq!(parsed(&out), json!({"removed": "d1"}));
    let e = env_ws(
        register,
        handshake(failure("Config entry does not support device removal")),
    )
    .await;
    let out = e.call("remove_device", json!({"device_id": "d1"})).await;
    assert!(out.is_error);
    assert!(out.text.contains("does not support device removal"));
}

#[tokio::test]
async fn composite_splits_and_linked_devices_pass_through() {
    let splits = json!({"old1": {"split_ids": ["a", "b"], "primary_id": "a"}});
    let (_, out) = run("list_composite_splits", json!({}), splits.clone()).await;
    assert_eq!(parsed(&out), splits);
    let (_, out) = run(
        "list_linked_devices",
        json!({"device_id": "d1"}),
        json!({"linked_devices": ["d2"]}),
    )
    .await;
    assert_eq!(parsed(&out), json!({"linked_devices": ["d2"]}));
}

#[tokio::test]
async fn search_related_sends_include_disabled_entities_only_when_provided() {
    let (e, _) = run(
        "search_related",
        json!({"item_type": "label", "item_id": "battery"}),
        json!({}),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "search/related",
            json!({"item_type": "label", "item_id": "battery"})
        )
    );
    let args = json!({"item_type": "device", "item_id": "d1", "include_disabled_entities": false});
    let (e, _) = run("search_related", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("search/related", args));
}

#[tokio::test]
async fn search_related_returns_the_grouped_ids_untouched() {
    let related = json!({"entity": ["light.kitchen"], "automation": ["automation.morning"]});
    let (_, out) = run(
        "search_related",
        json!({"item_type": "area", "item_id": "kitchen"}),
        related.clone(),
    )
    .await;
    assert_eq!(parsed(&out), related);
}

#[tokio::test]
async fn voice_assistant_exposure_tools_round_trip() {
    let listed = json!({"exposed_entities": {"light.kitchen": {"conversation": true}}});
    let (_, out) = run("list_exposed_entities", json!({}), listed.clone()).await;
    assert_eq!(parsed(&out), listed);

    let args = json!({"assistants": ["conversation", "cloud.google_assistant"], "entity_ids": ["light.kitchen", "switch.fan"], "should_expose": false});
    let (e, out) = run(
        "set_entity_exposure",
        args.clone(),
        json!({"changed_entity_ids": ["light.kitchen"]}),
    )
    .await;
    assert_eq!(sent(&e), command("homeassistant/expose_entity", args));
    assert_eq!(
        parsed(&out),
        json!({"changed_entity_ids": ["light.kitchen"]})
    );

    let (_, out) = run(
        "get_expose_new_entities",
        json!({"assistant": "cloud.alexa"}),
        json!({"expose_new": false}),
    )
    .await;
    assert_eq!(parsed(&out), json!({"expose_new": false}));

    let (_, out) = run(
        "set_expose_new_entities",
        json!({"assistant": "conversation", "expose_new": true}),
        Value::Null,
    )
    .await;
    assert_eq!(
        parsed(&out),
        json!({"assistant": "conversation", "expose_new": true})
    );
}

#[tokio::test]
async fn update_tools_require_at_least_one_field_to_change() {
    let updates = [
        (
            "update_area",
            json!({"area_id": "kitchen"}),
            vec!["name", "floor_id", "temperature_entity_id"],
        ),
        (
            "update_floor",
            json!({"floor_id": "ground"}),
            vec!["name", "level", "icon", "aliases"],
        ),
        (
            "update_label",
            json!({"label_id": "battery"}),
            vec!["name", "color", "icon", "description"],
        ),
        (
            "update_category",
            json!({"scope": "automation", "category_id": "x"}),
            vec!["name", "icon"],
        ),
        (
            "update_registry_entity",
            json!({"entity_id": "sensor.temp"}),
            vec!["area_id", "labels", "options"],
        ),
        (
            "update_entity_registry_settings",
            json!({}),
            vec!["entity_id_parts"],
        ),
        (
            "update_device",
            json!({"device_id": "d1"}),
            vec!["labels", "disabled_by"],
        ),
    ];
    for (tool, args, mentioned) in updates {
        let e = env_ws(register, handshake(reply(json!({})))).await;
        let out = e.call(tool, args).await;
        assert!(out.is_error, "{tool}");
        assert!(out.text.contains("at least one"), "{tool}: {}", out.text);
        for name in mentioned {
            assert!(out.text.contains(&format!("'{name}'")), "{tool}: {name}");
        }
        assert!(e.ws_received().is_empty(), "{tool}");
    }
}
