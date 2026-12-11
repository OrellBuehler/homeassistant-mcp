mod common;

use common::{env, env_ws, handshake, parsed, Env, Step};
use homeassistant_mcp::tools::diagnostics::register;
use serde_json::{json, Value};

fn result(value: Value) -> Vec<Step> {
    handshake(json!({"id": 1, "type": "result", "success": true, "result": value}))
}

fn failure(message: &str) -> Vec<Step> {
    handshake(json!({"id": 1, "type": "result", "success": false, "error": {"message": message}}))
}

fn last_command(e: &Env) -> Value {
    e.ws_received().last().cloned().unwrap()
}

fn command(ty: &str, payload: Value) -> Value {
    let mut message = json!({"id": 1, "type": ty});
    if let Value::Object(extra) = payload {
        for (k, v) in extra {
            message[k] = v;
        }
    }
    message
}

async fn run(tool: &str, args: Value, reply: Value) -> (Env, Value) {
    let e = env_ws(register, result(reply)).await;
    let out = e.call(tool, args).await;
    assert!(!out.is_error, "{}", out.text);
    let payload = parsed(&out);
    (e, payload)
}

async fn rejected(tool: &str, args: Value) -> String {
    let e = env_ws(register, result(Value::Null)).await;
    let out = e.call(tool, args).await;
    assert!(e.ws_received().is_empty());
    assert!(out.is_error);
    out.text
}

fn iso(seconds: f64) -> String {
    let ms = (seconds * 1000.0) as i64;
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000);
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3_600_000,
        rem / 60_000 % 60,
        rem / 1000 % 60,
        rem % 1000
    )
}

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[tokio::test]
async fn registers_every_tool() {
    let e = env(register).await;
    let mut names = e.registry.names();
    names.sort();
    assert_eq!(
        names,
        vec![
            "explain_target",
            "get_analytics_preferences",
            "get_device_automation_capabilities",
            "get_entity_sources",
            "get_hardware_info",
            "get_logbook_events",
            "get_network_config",
            "get_network_urls",
            "get_recorder_database_usage",
            "get_recorder_info",
            "get_repair_issue_data",
            "get_sensor_convertible_units",
            "get_update_release_notes",
            "get_weather_convertible_units",
            "ignore_repair",
            "list_device_automations",
            "list_labs_features",
            "list_log_levels",
            "list_numeric_sensor_device_classes",
            "list_repairs",
            "list_system_log",
            "list_target_components",
            "list_timer_list_timers",
            "resolve_target",
            "set_integration_log_level",
            "set_module_log_level",
            "slugify_text",
            "test_condition",
            "validate_automation_config",
        ]
    );
}

fn log_entries() -> Value {
    json!([
        {
            "name": "homeassistant.components.zha",
            "level": "ERROR",
            "message": ["Failed to connect"],
            "source": ["components/zha/core/gateway.py", 120],
            "count": 3,
            "timestamp": 1780000000,
            "first_occurred": 1779990000,
            "exception": "Traceback (most recent call last): ..."
        },
        {
            "name": "homeassistant.components.mqtt",
            "level": "WARNING",
            "message": ["Connection lost"],
            "source": ["components/mqtt/client.py", 7],
            "count": 1,
            "timestamp": 1779000000,
            "first_occurred": 1779000000,
            "exception": ""
        }
    ])
}

#[tokio::test]
async fn list_system_log_shapes_entries_with_iso_timestamps_and_omits_tracebacks() {
    let (e, p) = run("list_system_log", json!({}), log_entries()).await;
    assert_eq!(last_command(&e), command("system_log/list", json!({})));
    assert_eq!(p["count"], 2);
    assert_eq!(p["total"], 2);
    assert_eq!(
        p["entries"][0],
        json!({
            "name": "homeassistant.components.zha",
            "level": "ERROR",
            "message": ["Failed to connect"],
            "source": ["components/zha/core/gateway.py", 120],
            "count": 3,
            "first_occurred": iso(1779990000.0),
            "timestamp": iso(1780000000.0),
            "has_exception": true
        })
    );
    assert_eq!(p["entries"][1]["has_exception"], false);
}

#[tokio::test]
async fn list_system_log_includes_tracebacks_when_asked() {
    let (_, p) = run(
        "list_system_log",
        json!({"include_exceptions": true}),
        log_entries(),
    )
    .await;
    assert!(p["entries"][0]["exception"]
        .as_str()
        .unwrap()
        .contains("Traceback"));
    assert!(p["entries"][1].get("exception").is_none());
}

#[tokio::test]
async fn list_system_log_filters_by_level_and_search_then_applies_the_limit() {
    let e = env_ws(register, result(log_entries())).await;
    let by_level = parsed(&e.call("list_system_log", json!({"level": "WARNING"})).await);
    let levels: Vec<&str> = by_level["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["level"].as_str().unwrap())
        .collect();
    assert_eq!(levels, vec!["WARNING"]);
    let by_search = parsed(
        &e.call("list_system_log", json!({"search": "GATEWAY.PY"}))
            .await,
    );
    assert_eq!(by_search["count"], 1);
    assert_eq!(
        by_search["entries"][0]["name"],
        "homeassistant.components.zha"
    );
    let limited = parsed(&e.call("list_system_log", json!({"limit": 1})).await);
    assert_eq!(limited["count"], 1);
    assert_eq!(limited["total"], 2);
}

#[tokio::test]
async fn list_system_log_tolerates_a_null_result() {
    let (_, p) = run("list_system_log", json!({}), Value::Null).await;
    assert_eq!(p, json!({"count": 0, "total": 0, "entries": []}));
}

#[tokio::test]
async fn list_system_log_formats_dates_like_to_iso_string() {
    let (_, p) = run(
        "list_system_log",
        json!({}),
        json!([{"timestamp": 0, "first_occurred": 253402300800i64}, {"timestamp": -62198755200i64}, {"timestamp": 1.5}]),
    )
    .await;
    assert_eq!(p["entries"][0]["timestamp"], "1970-01-01T00:00:00.000Z");
    assert_eq!(
        p["entries"][0]["first_occurred"],
        "+010000-01-01T00:00:00.000Z"
    );
    assert_eq!(p["entries"][1]["timestamp"], "-000001-01-01T00:00:00.000Z");
    assert_eq!(p["entries"][2]["timestamp"], "1970-01-01T00:00:01.500Z");
}

#[tokio::test]
async fn list_system_log_fails_on_a_timestamp_outside_the_date_range() {
    let e = env_ws(register, result(json!([{"timestamp": 1e300}]))).await;
    let out = e.call("list_system_log", json!({})).await;
    assert!(out.is_error);
    assert_eq!(out.text, "RangeError: Invalid time value");
}

#[tokio::test]
async fn list_repairs_wraps_the_issues_and_can_drop_ignored_ones() {
    let issues = json!([
        {"domain": "zha", "issue_id": "a", "ignored": false, "severity": "warning"},
        {"domain": "hue", "issue_id": "b", "ignored": true, "severity": "error"}
    ]);
    let e = env_ws(register, result(json!({"issues": issues}))).await;
    let all = parsed(&e.call("list_repairs", json!({})).await);
    assert_eq!(last_command(&e), command("repairs/list_issues", json!({})));
    assert_eq!(all, json!({"count": 2, "issues": issues}));
    let active = parsed(
        &e.call("list_repairs", json!({"include_ignored": false}))
            .await,
    );
    assert_eq!(active["count"], 1);
    assert_eq!(active["issues"][0]["issue_id"], "a");
}

#[tokio::test]
async fn get_repair_issue_data_sends_domain_and_issue_id() {
    let (e, p) = run(
        "get_repair_issue_data",
        json!({"domain": "zha", "issue_id": "a"}),
        json!({"issue_data": {"foo": 1}}),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "repairs/get_issue_data",
            json!({"domain": "zha", "issue_id": "a"})
        )
    );
    assert_eq!(p, json!({"issue_data": {"foo": 1}}));
}

#[tokio::test]
async fn ignore_repair_ignores_by_default_and_can_un_ignore() {
    let e = env_ws(register, result(Value::Null)).await;
    let out = e
        .call("ignore_repair", json!({"domain": "zha", "issue_id": "a"}))
        .await;
    assert_eq!(
        last_command(&e),
        command(
            "repairs/ignore_issue",
            json!({"domain": "zha", "issue_id": "a", "ignore": true})
        )
    );
    assert_eq!(
        parsed(&out),
        json!({"domain": "zha", "issue_id": "a", "ignored": true})
    );
    let undo = e
        .call(
            "ignore_repair",
            json!({"domain": "zha", "issue_id": "a", "ignore": false}),
        )
        .await;
    assert_eq!(
        last_command(&e),
        command(
            "repairs/ignore_issue",
            json!({"domain": "zha", "issue_id": "a", "ignore": false})
        )
    );
    assert_eq!(parsed(&undo)["ignored"], false);
}

#[tokio::test]
async fn list_log_levels_names_the_levels_sorts_by_domain_and_filters() {
    let e = env_ws(
        register,
        result(json!([
            {"domain": "zha", "level": 10},
            {"domain": "hue", "level": 30},
            {"domain": "mqtt", "level": 25}
        ])),
    )
    .await;
    let p = parsed(&e.call("list_log_levels", json!({})).await);
    assert_eq!(last_command(&e), command("logger/log_info", json!({})));
    assert_eq!(p["count"], 3);
    assert_eq!(
        p["integrations"],
        json!([
            {"domain": "hue", "level": 30, "level_name": "WARNING"},
            {"domain": "mqtt", "level": 25, "level_name": "25"},
            {"domain": "zha", "level": 10, "level_name": "DEBUG"}
        ])
    );
    let filtered = parsed(&e.call("list_log_levels", json!({"search": "ZH"})).await);
    assert_eq!(
        filtered["integrations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["domain"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["zha"]
    );
}

#[tokio::test]
async fn set_integration_log_level_defaults_persistence_to_none() {
    let (e, p) = run(
        "set_integration_log_level",
        json!({"integration": "zha", "level": "DEBUG"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "logger/integration_log_level",
            json!({"integration": "zha", "level": "DEBUG", "persistence": "none"})
        )
    );
    assert_eq!(
        p,
        json!({"integration": "zha", "level": "DEBUG", "persistence": "none"})
    );
}

#[tokio::test]
async fn set_integration_log_level_forwards_an_explicit_persistence() {
    let (e, _) = run(
        "set_integration_log_level",
        json!({"integration": "zha", "level": "NOTSET", "persistence": "permanent"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "logger/integration_log_level",
            json!({"integration": "zha", "level": "NOTSET", "persistence": "permanent"})
        )
    );
}

#[tokio::test]
async fn set_module_log_level_sends_module_level_and_persistence() {
    let (e, p) = run(
        "set_module_log_level",
        json!({"module": "homeassistant.components.mqtt.client", "level": "INFO", "persistence": "once"}),
        Value::Null,
    )
    .await;
    let expected = json!({
        "module": "homeassistant.components.mqtt.client",
        "level": "INFO",
        "persistence": "once"
    });
    assert_eq!(
        last_command(&e),
        command("logger/log_level", expected.clone())
    );
    assert_eq!(p, expected);
}

#[tokio::test]
async fn set_module_log_level_defaults_persistence_to_none() {
    let (e, _) = run(
        "set_module_log_level",
        json!({"module": "aiohttp", "level": "DEBUG"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "logger/log_level",
            json!({"module": "aiohttp", "level": "DEBUG", "persistence": "none"})
        )
    );
}

#[tokio::test]
async fn system_information_tools_send_their_command_and_return_the_result() {
    let cases = [
        (
            "get_hardware_info",
            "hardware/info",
            json!({"hardware": [{"name": "Green"}]}),
        ),
        (
            "get_network_config",
            "network",
            json!({"adapters": [], "configured_adapters": []}),
        ),
        (
            "get_network_urls",
            "network/url",
            json!({"internal": "http://ha:8123", "external": null}),
        ),
        (
            "get_analytics_preferences",
            "analytics",
            json!({"preferences": {"base": true}, "onboarded": true}),
        ),
        (
            "get_recorder_info",
            "recorder/info",
            json!({"recording": true, "backlog": 0}),
        ),
        (
            "get_weather_convertible_units",
            "weather/convertible_units",
            json!({"units": {}}),
        ),
    ];
    for (tool, ty, reply) in cases {
        let (e, p) = run(tool, json!({}), reply.clone()).await;
        assert_eq!(last_command(&e), command(ty, json!({})), "{tool}");
        assert_eq!(p, reply, "{tool}");
    }
}

#[tokio::test]
async fn list_labs_features_wraps_features_and_filters_by_enabled() {
    let features = json!([
        {"domain": "kitchen_sink", "preview_feature": "special_repair", "enabled": true},
        {"domain": "analytics", "preview_feature": "x", "enabled": false}
    ]);
    let e = env_ws(register, result(json!({"features": features}))).await;
    let all = parsed(&e.call("list_labs_features", json!({})).await);
    assert_eq!(last_command(&e), command("labs/list", json!({})));
    assert_eq!(all, json!({"count": 2, "features": features}));
    let on = parsed(&e.call("list_labs_features", json!({"enabled": true})).await);
    assert_eq!(on["features"][0]["domain"], "kitchen_sink");
    assert_eq!(on["count"], 1);
    let off = parsed(
        &e.call("list_labs_features", json!({"enabled": false}))
            .await,
    );
    assert_eq!(off["features"][0]["domain"], "analytics");
    assert_eq!(off["count"], 1);
}

#[tokio::test]
async fn get_update_release_notes_sends_the_entity_and_wraps_the_notes() {
    let (e, p) = run(
        "get_update_release_notes",
        json!({"entity_id": "update.home_assistant_core_update"}),
        json!("## Changes"),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "update/release_notes",
            json!({"entity_id": "update.home_assistant_core_update"})
        )
    );
    assert_eq!(
        p,
        json!({"entity_id": "update.home_assistant_core_update", "release_notes": "## Changes"})
    );
}

#[tokio::test]
async fn get_update_release_notes_forwards_the_language() {
    let (e, _) = run(
        "get_update_release_notes",
        json!({"entity_id": "update.x", "language": "de"}),
        json!("## Aenderungen"),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "update/release_notes",
            json!({"entity_id": "update.x", "language": "de"})
        )
    );
}

#[tokio::test]
async fn get_recorder_database_usage_returns_the_last_report_unless_refreshed() {
    let report = json!({"total_bytes": 1024, "entities": [], "statistics": []});
    let (e, p) = run("get_recorder_database_usage", json!({}), report.clone()).await;
    assert_eq!(
        last_command(&e),
        command("recorder/database_usage", json!({}))
    );
    assert_eq!(p, report);
    let (e, _) = run(
        "get_recorder_database_usage",
        json!({"refresh": true}),
        report,
    )
    .await;
    assert_eq!(
        last_command(&e),
        command("recorder/database_usage", json!({"refresh": true}))
    );
}

#[tokio::test]
async fn list_timer_list_timers_sends_the_entity() {
    let reply = json!({"timers": [{"timer_id": "t1", "name": "Pasta", "status": "active", "remaining": 120}]});
    let (e, p) = run(
        "list_timer_list_timers",
        json!({"entity_id": "timer_list.kitchen"}),
        reply.clone(),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "timer_list/item/list",
            json!({"entity_id": "timer_list.kitchen"})
        )
    );
    assert_eq!(p, reply);
}

#[tokio::test]
async fn get_update_release_notes_returns_null_notes_when_ha_has_none() {
    let (_, p) = run(
        "get_update_release_notes",
        json!({"entity_id": "update.x"}),
        Value::Null,
    )
    .await;
    assert!(p["release_notes"].is_null());
}

#[tokio::test]
async fn get_update_release_notes_rejects_non_update_entities() {
    let text = rejected(
        "get_update_release_notes",
        json!({"entity_id": "light.kitchen"}),
    )
    .await;
    assert!(text.contains("update.*"));
}

#[tokio::test]
async fn validate_automation_config_sends_only_the_provided_sections_and_reports_validity() {
    let triggers = json!([{"trigger": "state", "entity_id": "light.kitchen"}]);
    let actions = json!([{"action": "light.turn_on", "foo": 1}]);
    let (e, p) = run(
        "validate_automation_config",
        json!({"triggers": triggers, "actions": actions}),
        json!({
            "triggers": {"valid": true, "error": null},
            "actions": {"valid": false, "error": "extra keys not allowed @ data['foo']"}
        }),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "validate_config",
            json!({"triggers": triggers, "actions": actions})
        )
    );
    assert_eq!(
        p,
        json!({
            "valid": false,
            "triggers": {"valid": true, "error": null},
            "actions": {"valid": false, "error": "extra keys not allowed @ data['foo']"}
        })
    );
}

#[tokio::test]
async fn validate_automation_config_reports_valid_when_every_section_is_valid() {
    let conditions = json!([{"condition": "state", "entity_id": "light.kitchen", "state": "on"}]);
    let (e, p) = run(
        "validate_automation_config",
        json!({"conditions": conditions}),
        json!({"conditions": {"valid": true, "error": null}}),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command("validate_config", json!({"conditions": conditions}))
    );
    assert_eq!(
        p,
        json!({"valid": true, "conditions": {"valid": true, "error": null}})
    );
}

#[tokio::test]
async fn validate_automation_config_requires_at_least_one_section() {
    let text = rejected("validate_automation_config", json!({})).await;
    assert!(text.contains("at least one"));
}

#[tokio::test]
async fn test_condition_sends_the_condition_without_variables_when_none_are_given() {
    let condition = json!({"condition": "numeric_state", "entity_id": "sensor.temp", "above": 20});
    let (e, p) = run(
        "test_condition",
        json!({"condition": condition}),
        json!({"result": true}),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command("test_condition", json!({"condition": condition}))
    );
    assert_eq!(p, json!({"result": true}));
}

#[tokio::test]
async fn test_condition_forwards_variables_and_template_errors() {
    let condition = json!({"condition": "template", "value_template": "{{ trigger.to_state }}"});
    let (e, p) = run(
        "test_condition",
        json!({"condition": condition, "variables": {"x": 1}}),
        json!({"result": false, "template_errors": ["UndefinedError: 'trigger' is undefined"]}),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "test_condition",
            json!({"condition": condition, "variables": {"x": 1}})
        )
    );
    assert_eq!(p["template_errors"].as_array().unwrap().len(), 1);
}

fn sources() -> Value {
    json!({
        "light.kitchen": {"domain": "hue"},
        "sensor.template_a": {"domain": "template"},
        "sensor.template_b": {"domain": "template"}
    })
}

#[tokio::test]
async fn get_entity_sources_returns_every_entity_with_its_integration() {
    let (e, p) = run("get_entity_sources", json!({}), sources()).await;
    assert_eq!(last_command(&e), command("entity/source", json!({})));
    assert_eq!(p["count"], 3);
    assert_eq!(
        p["entities"][0],
        json!({"entity_id": "light.kitchen", "integration": "hue"})
    );
}

#[tokio::test]
async fn get_entity_sources_filters_by_integration_and_by_entity_ids() {
    let e = env_ws(register, result(sources())).await;
    let by_integration = parsed(
        &e.call("get_entity_sources", json!({"integration": "template"}))
            .await,
    );
    let ids: Vec<&str> = by_integration["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["entity_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["sensor.template_a", "sensor.template_b"]);
    let by_ids = parsed(
        &e.call(
            "get_entity_sources",
            json!({"entity_ids": ["light.kitchen", "nope.x"]}),
        )
        .await,
    );
    assert_eq!(
        by_ids["entities"],
        json!([{"entity_id": "light.kitchen", "integration": "hue"}])
    );
}

#[tokio::test]
async fn list_target_components_uses_the_command_that_matches_the_kind() {
    let target = json!({"area_id": "kitchen", "exclude": {"entity_id": ["light.cabinet"]}});
    let e = env_ws(
        register,
        result(json!(["light.turn_on", "homeassistant.turn_off"])),
    )
    .await;
    for (kind, ty) in [
        ("triggers", "get_triggers_for_target"),
        ("conditions", "get_conditions_for_target"),
        ("services", "get_services_for_target"),
    ] {
        let out = e
            .call(
                "list_target_components",
                json!({"kind": kind, "target": target}),
            )
            .await;
        assert_eq!(last_command(&e), command(ty, json!({"target": target})));
        assert_eq!(
            parsed(&out),
            json!({"kind": kind, "count": 2, "items": ["homeassistant.turn_off", "light.turn_on"]})
        );
    }
}

#[tokio::test]
async fn list_target_components_forwards_expand_group() {
    let (e, _) = run(
        "list_target_components",
        json!({"kind": "services", "target": {"entity_id": "group.lights"}, "expand_group": false}),
        json!([]),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "get_services_for_target",
            json!({"target": {"entity_id": "group.lights"}, "expand_group": false})
        )
    );
}

#[tokio::test]
async fn resolve_target_sends_extract_from_target_with_the_optional_flags() {
    let reply = json!({
        "referenced_entities": ["light.a"],
        "referenced_devices": [],
        "referenced_areas": ["kitchen"],
        "missing_devices": [],
        "missing_areas": [],
        "missing_floors": [],
        "missing_labels": []
    });
    let (e, p) = run(
        "resolve_target",
        json!({"target": {"area_id": "kitchen"}, "expand_group": true, "primary_entities_only": false}),
        reply.clone(),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "extract_from_target",
            json!({"target": {"area_id": "kitchen"}, "expand_group": true, "primary_entities_only": false})
        )
    );
    assert_eq!(p, reply);
}

#[tokio::test]
async fn explain_target_sends_explain_target_without_unset_flags() {
    let target = json!({"area_id": "kitchen", "exclude": {"entity_id": ["light.cabinet"]}});
    let reply = json!({
        "includes": [{"type": "area", "id": "kitchen", "entities": ["light.a"]}],
        "excludes": []
    });
    let (e, p) = run("explain_target", json!({"target": target}), reply.clone()).await;
    assert_eq!(
        last_command(&e),
        command("explain_target", json!({"target": target}))
    );
    assert_eq!(p, reply);
}

#[tokio::test]
async fn target_tools_reject_a_target_with_no_ids() {
    for tool in ["list_target_components", "resolve_target", "explain_target"] {
        let text = rejected(
            tool,
            json!({"kind": "triggers", "target": {"exclude": {"entity_id": "light.a"}, "entity_id": []}}),
        )
        .await;
        assert!(text.contains("at least one of entity_id"), "{tool}");
    }
}

#[tokio::test]
async fn slugify_text_sends_the_text() {
    let (e, p) = run(
        "slugify_text",
        json!({"text": "Kitchen Light On"}),
        json!({"slug": "kitchen_light_on"}),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command("slugify", json!({"text": "Kitchen Light On"}))
    );
    assert_eq!(p, json!({"slug": "kitchen_light_on"}));
}

#[tokio::test]
async fn list_device_automations_picks_the_command_by_kind() {
    let items = json!([{"type": "turned_on", "device_id": "d1"}]);
    let e = env_ws(register, result(items.clone())).await;
    for kind in ["trigger", "condition", "action"] {
        let out = e
            .call(
                "list_device_automations",
                json!({"kind": kind, "device_id": "d1"}),
            )
            .await;
        assert_eq!(
            last_command(&e),
            command(
                &format!("device_automation/{kind}/list"),
                json!({"device_id": "d1"})
            )
        );
        assert_eq!(
            parsed(&out),
            json!({"device_id": "d1", "kind": kind, "count": 1, "automations": items})
        );
    }
}

#[tokio::test]
async fn list_device_automations_treats_a_null_result_as_empty() {
    let (_, p) = run(
        "list_device_automations",
        json!({"kind": "action", "device_id": "d1"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        p,
        json!({"device_id": "d1", "kind": "action", "count": 0, "automations": []})
    );
}

#[tokio::test]
async fn get_device_automation_capabilities_uses_the_kind_as_the_payload_key() {
    let automation = json!({"domain": "light", "device_id": "d1", "type": "turned_on"});
    let e = env_ws(register, result(json!({"extra_fields": [{"name": "for"}]}))).await;
    for kind in ["trigger", "condition", "action"] {
        let out = e
            .call(
                "get_device_automation_capabilities",
                json!({"kind": kind, "automation": automation}),
            )
            .await;
        assert_eq!(
            last_command(&e),
            command(
                &format!("device_automation/{kind}/capabilities"),
                json!({kind: automation})
            )
        );
        assert_eq!(parsed(&out), json!({"extra_fields": [{"name": "for"}]}));
    }
}

#[tokio::test]
async fn get_sensor_convertible_units_sends_the_device_class() {
    let (e, p) = run(
        "get_sensor_convertible_units",
        json!({"device_class": "energy"}),
        json!({"units": ["Wh", "kWh"]}),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "sensor/device_class_convertible_units",
            json!({"device_class": "energy"})
        )
    );
    assert_eq!(p, json!({"device_class": "energy", "units": ["Wh", "kWh"]}));
}

#[tokio::test]
async fn list_numeric_sensor_device_classes_sorts_and_counts() {
    let (e, p) = run(
        "list_numeric_sensor_device_classes",
        json!({}),
        json!({"numeric_device_classes": ["power", "energy", "battery"]}),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command("sensor/numeric_device_classes", json!({}))
    );
    assert_eq!(
        p,
        json!({"count": 3, "device_classes": ["battery", "energy", "power"]})
    );
}

#[tokio::test]
async fn get_logbook_events_sends_only_the_provided_filters_and_converts_when_to_iso() {
    let (e, p) = run(
        "get_logbook_events",
        json!({
            "start_time": "2026-06-01T00:00:00+00:00",
            "end_time": "2026-06-02T00:00:00+00:00",
            "device_ids": ["d1"]
        }),
        json!([
            {"when": 1780000000.5, "entity_id": "light.a", "state": "on"},
            {"when": "2026-06-01T00:00:00+00:00", "message": "x"}
        ]),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "logbook/get_events",
            json!({
                "start_time": "2026-06-01T00:00:00+00:00",
                "end_time": "2026-06-02T00:00:00+00:00",
                "device_ids": ["d1"]
            })
        )
    );
    assert_eq!(p["count"], 2);
    assert_eq!(
        p["events"][0],
        json!({"when": iso(1780000000.5), "entity_id": "light.a", "state": "on"})
    );
    assert_eq!(p["events"][1]["when"], "2026-06-01T00:00:00+00:00");
}

#[tokio::test]
async fn get_logbook_events_supports_a_context_id_on_its_own() {
    let (e, _) = run(
        "get_logbook_events",
        json!({"start_time": "2026-06-01T00:00:00Z", "context_id": "c1"}),
        json!([]),
    )
    .await;
    assert_eq!(
        last_command(&e),
        command(
            "logbook/get_events",
            json!({"start_time": "2026-06-01T00:00:00Z", "context_id": "c1"})
        )
    );
}

#[tokio::test]
async fn get_logbook_events_rejects_context_id_combined_with_entity_ids() {
    let text = rejected(
        "get_logbook_events",
        json!({"start_time": "2026-06-01T00:00:00Z", "context_id": "c1", "entity_ids": ["light.a"]}),
    )
    .await;
    assert!(text.contains("context_id"));
}

#[tokio::test]
async fn propagates_websocket_errors_as_error_results() {
    let e = env_ws(register, failure("boom")).await;
    let out = e.call("list_system_log", json!({})).await;
    assert!(out.is_error);
    assert!(out.text.contains("boom"));
    let out = e.call("slugify_text", json!({"text": "x"})).await;
    assert!(out.is_error);
}
