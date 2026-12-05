mod common;

use common::{env_ws, handshake, parsed, Env};
use homeassistant_mcp::registry::Outcome;
use homeassistant_mcp::tools::statistics::register;
use serde_json::{json, Value};

fn reply(result: Value) -> Value {
    json!({"id": 1, "type": "result", "success": true, "result": result})
}

async fn run(tool: &str, args: Value, result: Value) -> (Env, Outcome) {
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

fn metadata() -> Value {
    json!([
        {"statistic_id": "sensor.energy_total", "display_unit_of_measurement": "kWh", "has_mean": false, "mean_type": 0, "has_sum": true, "name": null, "source": "recorder", "statistics_unit_of_measurement": "Wh", "unit_class": "energy"},
        {"statistic_id": "sensor.outdoor_temp", "display_unit_of_measurement": "°C", "has_mean": true, "mean_type": 1, "has_sum": false, "name": "Outdoor temperature", "source": "recorder", "statistics_unit_of_measurement": "°C", "unit_class": "temperature"}
    ])
}

#[tokio::test]
async fn registers_every_tool() {
    let e = common::env(register).await;
    let mut names = e.registry.names();
    names.sort();
    let mut expected = vec![
        "adjust_sum_statistics",
        "change_statistics_unit",
        "clear_statistics",
        "get_recorder_entity_options",
        "get_statistic_summary",
        "get_statistics",
        "get_statistics_metadata",
        "import_statistics",
        "list_statistic_ids",
        "refresh_statistics_issues",
        "update_statistics_metadata",
        "validate_statistics",
    ];
    expected.sort();
    assert_eq!(names, expected);
}

#[tokio::test]
async fn list_statistic_ids_lists_everything_and_shapes_the_rows() {
    let (e, out) = run("list_statistic_ids", json!({}), metadata()).await;
    assert_eq!(sent(&e), command("recorder/list_statistic_ids", json!({})));
    let p = parsed(&out);
    assert_eq!(p["count"], 2);
    assert_eq!(
        p["statistics"][0],
        json!({
            "statistic_id": "sensor.energy_total",
            "name": null,
            "source": "recorder",
            "statistics_unit_of_measurement": "Wh",
            "display_unit_of_measurement": "kWh",
            "unit_class": "energy",
            "mean_type": 0,
            "has_sum": true
        })
    );
}

#[tokio::test]
async fn list_statistic_ids_sends_statistic_type_and_filters_by_search() {
    let (e, out) = run(
        "list_statistic_ids",
        json!({"statistic_type": "mean", "search": "OUTDOOR"}),
        metadata(),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "recorder/list_statistic_ids",
            json!({"statistic_type": "mean"})
        )
    );
    let ids: Vec<_> = parsed(&out)["statistics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["statistic_id"].clone())
        .collect();
    assert_eq!(ids, vec![json!("sensor.outdoor_temp")]);
    let (_, out) = run(
        "list_statistic_ids",
        json!({"search": "temperature"}),
        metadata(),
    )
    .await;
    assert_eq!(parsed(&out)["count"], 1);
}

#[tokio::test]
async fn list_statistic_ids_treats_a_null_result_as_empty() {
    let (_, out) = run("list_statistic_ids", json!({}), Value::Null).await;
    assert_eq!(parsed(&out), json!({"count": 0, "statistics": []}));
}

#[tokio::test]
async fn get_statistics_metadata_sends_the_ids_only_when_given() {
    let (e, out) = run(
        "get_statistics_metadata",
        json!({"statistic_ids": ["sensor.energy_total"]}),
        json!([metadata()[0].clone()]),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "recorder/get_statistics_metadata",
            json!({"statistic_ids": ["sensor.energy_total"]})
        )
    );
    let p = parsed(&out);
    assert_eq!(p["count"], 1);
    assert_eq!(p["statistics"][0]["statistics_unit_of_measurement"], "Wh");
    let (e, _) = run("get_statistics_metadata", json!({}), metadata()).await;
    assert_eq!(
        sent(&e),
        command("recorder/get_statistics_metadata", json!({}))
    );
}

#[tokio::test]
async fn get_statistics_sends_the_required_fields_only_when_no_options_are_given() {
    let result = json!({"sensor.energy_total": [{"start": 1780000000000i64, "end": 1780003600000i64, "sum": 12.5}]});
    let args = json!({"start_time": "2026-06-01T00:00:00+02:00", "statistic_ids": ["sensor.energy_total"], "period": "day"});
    let (e, out) = run("get_statistics", args.clone(), result.clone()).await;
    assert_eq!(sent(&e), command("recorder/statistics_during_period", args));
    assert_eq!(parsed(&out), json!({"count": 1, "statistics": result}));
}

#[tokio::test]
async fn get_statistics_forwards_end_time_types_and_units() {
    let args = json!({
        "start_time": "2026-06-01T00:00:00Z",
        "end_time": "2026-06-30T00:00:00Z",
        "statistic_ids": ["sensor.a", "sensor.b"],
        "period": "hour",
        "types": ["change", "sum"],
        "units": {"energy": "kWh"}
    });
    let (e, _) = run("get_statistics", args.clone(), json!({})).await;
    assert_eq!(sent(&e), command("recorder/statistics_during_period", args));
}

#[tokio::test]
async fn get_statistic_summary_merges_the_aggregates_with_the_statistic_id() {
    let args = json!({
        "statistic_id": "sensor.outdoor_temp",
        "types": ["max", "mean", "min"],
        "units": {"temperature": "°F"},
        "calendar": {"period": "month", "offset": -1}
    });
    let (e, out) = run(
        "get_statistic_summary",
        args.clone(),
        json!({"max": 5, "mean": 3, "min": 1, "change": null}),
    )
    .await;
    assert_eq!(sent(&e), command("recorder/statistic_during_period", args));
    assert_eq!(
        parsed(&out),
        json!({"statistic_id": "sensor.outdoor_temp", "max": 5, "mean": 3, "min": 1, "change": null})
    );
}

#[tokio::test]
async fn get_statistic_summary_forwards_a_fixed_period_and_a_rolling_window() {
    for (key, value) in [
        (
            "fixed_period",
            json!({"start_time": "2026-06-01T00:00:00Z", "end_time": "2026-06-02T00:00:00Z"}),
        ),
        (
            "rolling_window",
            json!({"duration": {"hours": 24}, "offset": {"days": -7}}),
        ),
    ] {
        let args = json!({"statistic_id": "sensor.e", key: value});
        let (e, _) = run("get_statistic_summary", args.clone(), json!({"change": 2})).await;
        assert_eq!(sent(&e), command("recorder/statistic_during_period", args));
    }
}

#[tokio::test]
async fn get_statistic_summary_reports_found_false_when_ha_returns_nothing() {
    let (_, out) = run(
        "get_statistic_summary",
        json!({"statistic_id": "sensor.nope"}),
        json!({}),
    )
    .await;
    assert_eq!(
        parsed(&out),
        json!({"statistic_id": "sensor.nope", "found": false})
    );
}

#[tokio::test]
async fn get_statistic_summary_rejects_more_than_one_period_definition() {
    let e = env_ws(register, handshake(reply(json!({})))).await;
    let out = e
        .call(
            "get_statistic_summary",
            json!({"statistic_id": "sensor.e", "calendar": {"period": "day"}, "rolling_window": {"duration": {"hours": 1}}}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("at most one"));
    assert!(e.ws_received().is_empty());
}

#[tokio::test]
async fn validate_statistics_counts_affected_statistics() {
    let issues = json!({"sensor.energy_total": [{"type": "units_changed", "data": {"metadata_unit": "Wh"}}]});
    let (e, out) = run("validate_statistics", json!({}), issues.clone()).await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "recorder/validate_statistics"})
    );
    assert_eq!(parsed(&out), json!({"count": 1, "issues": issues}));
    let (_, out) = run("validate_statistics", json!({}), json!({})).await;
    assert_eq!(parsed(&out), json!({"count": 0, "issues": {}}));
}

#[tokio::test]
async fn refresh_statistics_issues_sends_update_statistics_issues() {
    let (e, out) = run("refresh_statistics_issues", json!({}), Value::Null).await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "recorder/update_statistics_issues"})
    );
    assert_eq!(parsed(&out), json!({"refreshed": true}));
}

#[tokio::test]
async fn clear_statistics_clears_everything_without_a_range() {
    let (e, out) = run(
        "clear_statistics",
        json!({"statistic_ids": ["sensor.old"]}),
        Value::Null,
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "recorder/clear_statistics",
            json!({"statistic_ids": ["sensor.old"]})
        )
    );
    assert_eq!(parsed(&out), json!({"cleared": ["sensor.old"]}));
}

#[tokio::test]
async fn clear_statistics_sends_a_time_range_when_both_bounds_are_given() {
    let args = json!({"statistic_ids": ["sensor.old"], "start_time": "2026-06-01T00:00:00Z", "end_time": "2026-06-02T00:00:00Z"});
    let (e, out) = run("clear_statistics", args.clone(), Value::Null).await;
    assert_eq!(sent(&e), command("recorder/clear_statistics", args));
    assert_eq!(parsed(&out)["start_time"], "2026-06-01T00:00:00Z");
}

#[tokio::test]
async fn clear_statistics_requires_start_time_and_end_time_together() {
    for range in [
        json!({"start_time": "2026-06-01T00:00:00Z"}),
        json!({"end_time": "2026-06-02T00:00:00Z"}),
    ] {
        let mut args = json!({"statistic_ids": ["sensor.old"]});
        args.as_object_mut()
            .unwrap()
            .extend(range.as_object().cloned().unwrap());
        let e = env_ws(register, handshake(reply(Value::Null))).await;
        let out = e.call("clear_statistics", args).await;
        assert!(out.is_error);
        assert!(out.text.contains("together"));
        assert!(e.ws_received().is_empty());
    }
}

#[tokio::test]
async fn update_statistics_metadata_sends_the_unit_and_unit_class() {
    let args = json!({"statistic_id": "sensor.energy_total", "unit_of_measurement": "kWh", "unit_class": "energy"});
    let (e, out) = run("update_statistics_metadata", args.clone(), Value::Null).await;
    assert_eq!(
        sent(&e),
        command("recorder/update_statistics_metadata", args.clone())
    );
    assert_eq!(parsed(&out), args);
}

#[tokio::test]
async fn update_statistics_metadata_omits_unit_class_when_not_given_and_forwards_null() {
    let args = json!({"statistic_id": "sensor.x", "unit_of_measurement": null});
    let (e, _) = run("update_statistics_metadata", args.clone(), Value::Null).await;
    assert_eq!(
        sent(&e),
        command("recorder/update_statistics_metadata", args)
    );
    let args = json!({"statistic_id": "sensor.x", "unit_of_measurement": null, "unit_class": null});
    let (e, _) = run("update_statistics_metadata", args.clone(), Value::Null).await;
    assert_eq!(
        sent(&e),
        command("recorder/update_statistics_metadata", args)
    );
}

#[tokio::test]
async fn change_statistics_unit_sends_both_units() {
    let (e, out) = run(
        "change_statistics_unit",
        json!({"statistic_id": "sensor.energy_total", "old_unit_of_measurement": "Wh", "new_unit_of_measurement": "kWh"}),
        Value::Null,
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "recorder/change_statistics_unit",
            json!({"statistic_id": "sensor.energy_total", "new_unit_of_measurement": "kWh", "old_unit_of_measurement": "Wh"})
        )
    );
    assert_eq!(
        parsed(&out),
        json!({"statistic_id": "sensor.energy_total", "old_unit_of_measurement": "Wh", "new_unit_of_measurement": "kWh", "queued": true})
    );
}

fn stats() -> Value {
    json!([
        {"start": "2026-06-01T00:00:00+02:00", "state": 10, "sum": 10},
        {"start": "2026-06-01T01:00:00+02:00", "state": 11, "sum": 11}
    ])
}

#[tokio::test]
async fn import_statistics_imports_an_entity_statistic_and_defaults_the_name_to_null() {
    let (e, out) = run(
        "import_statistics",
        json!({
            "metadata": {"statistic_id": "sensor.energy_total", "source": "recorder", "unit_of_measurement": "kWh", "has_sum": true, "mean_type": 0, "unit_class": "energy"},
            "stats": stats()
        }),
        Value::Null,
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "recorder/import_statistics",
            json!({
                "metadata": {"statistic_id": "sensor.energy_total", "source": "recorder", "unit_of_measurement": "kWh", "has_sum": true, "mean_type": 0, "unit_class": "energy", "name": null},
                "stats": stats()
            })
        )
    );
    assert_eq!(
        parsed(&out),
        json!({"statistic_id": "sensor.energy_total", "rows": 2, "queued": true})
    );
}

#[tokio::test]
async fn import_statistics_imports_an_external_statistic_whose_source_equals_its_domain() {
    let metadata = json!({"statistic_id": "my_import:grid", "source": "my_import", "name": "Grid import", "unit_of_measurement": "kWh", "has_sum": true});
    let (e, _) = run(
        "import_statistics",
        json!({"metadata": metadata, "stats": stats()}),
        Value::Null,
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "recorder/import_statistics",
            json!({"metadata": metadata, "stats": stats()})
        )
    );
}

#[tokio::test]
async fn import_statistics_rejects_a_source_that_does_not_match_the_id() {
    for (id, source, expected) in [
        ("sensor.energy_total", "my_import", "'recorder'"),
        ("my_import:grid", "recorder", "'my_import'"),
    ] {
        let e = env_ws(register, handshake(reply(Value::Null))).await;
        let out = e
            .call(
                "import_statistics",
                json!({"metadata": {"statistic_id": id, "source": source, "unit_of_measurement": "kWh", "has_sum": true}, "stats": stats()}),
            )
            .await;
        assert!(out.is_error);
        assert!(out.text.contains(expected), "{}", out.text);
        assert!(e.ws_received().is_empty());
    }
}

#[tokio::test]
async fn adjust_sum_statistics_sends_the_adjustment_and_its_unit() {
    let args = json!({"statistic_id": "sensor.energy_total", "start_time": "2026-06-01T12:00:00+02:00", "adjustment": -3.5, "adjustment_unit_of_measurement": "kWh"});
    let (e, out) = run("adjust_sum_statistics", args.clone(), Value::Null).await;
    assert_eq!(sent(&e), command("recorder/adjust_sum_statistics", args));
    assert_eq!(parsed(&out)["queued"], true);
}

#[tokio::test]
async fn get_recorder_entity_options_sends_the_entity() {
    let (e, out) = run(
        "get_recorder_entity_options",
        json!({"entity_id": "sensor.power"}),
        json!({"recording_disabled_by": "user"}),
    )
    .await;
    assert_eq!(
        sent(&e),
        command(
            "recorder/entity_options/get",
            json!({"entity_id": "sensor.power"})
        )
    );
    assert_eq!(parsed(&out), json!({"recording_disabled_by": "user"}));
}

#[tokio::test]
async fn websocket_errors_become_error_results() {
    let failure = json!({"id": 1, "type": "result", "success": false, "error": {"code": "x", "message": "unknown_statistic_id"}});
    for (tool, args) in [
        ("list_statistic_ids", json!({})),
        ("clear_statistics", json!({"statistic_ids": ["sensor.x"]})),
        (
            "adjust_sum_statistics",
            json!({"statistic_id": "sensor.x", "start_time": "2026-06-01T00:00:00Z", "adjustment": 1, "adjustment_unit_of_measurement": null}),
        ),
    ] {
        let e = env_ws(register, handshake(failure.clone())).await;
        let out = e.call(tool, args).await;
        assert!(out.is_error, "{tool}");
        assert!(out.text.contains("unknown_statistic_id"), "{tool}");
    }
}
