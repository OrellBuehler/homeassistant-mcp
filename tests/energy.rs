mod common;

use common::{env_routed, failure, ok, result, status, Env, Reply};
use serde_json::{json, Value};

use homeassistant_mcp::tools::energy::register;

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn energy_sensor(id: &str) -> Value {
    json!({
        "entity_id": id,
        "state": "1.0",
        "attributes": {
            "device_class": "energy",
            "state_class": "total_increasing",
            "unit_of_measurement": "kWh",
        },
    })
}

fn states(ids: &[&str]) -> Reply {
    ok(Value::Array(ids.iter().map(|i| energy_sensor(i)).collect()))
}

fn saves(e: &Env) -> Vec<Value> {
    e.sent()
        .into_iter()
        .filter(|c| c["type"] == "energy/save_prefs")
        .collect()
}

const ACCEPTANCE_IDS: [&str; 18] = [
    "sensor.licht_kuche_total_energy",
    "sensor.licht_kuche_2_energy",
    "sensor.licht_buro_energy",
    "sensor.licht_bad_orell_total_energy",
    "sensor.licht_bad_andri_total_energy",
    "sensor.licht_keller_total_energy",
    "sensor.licht_terrasse_wohnzimmer_energy",
    "sensor.shelly1pmminig4_7c2c677476f4_total_energy",
    "sensor.shelly1pmminig4_7c2c6769c830_total_energy",
    "sensor.shelly1pmminig4_7c2c6769c13c_total_energy",
    "sensor.shelly1pmminig4_ccba97d7fb60_total_energy",
    "sensor.shelly1pmminig4_7c2c676aed84_total_energy",
    "sensor.shelly2pmg4_48f6eed90ca4_total_energy",
    "sensor.shelly2pmg4_58e6c53731e8_total_energy",
    "sensor.storen_gross_ziorell_total_energy",
    "sensor.storen_klein_ziorell_total_energy",
    "sensor.storen_buro_energy",
    "sensor.storen_ziandri_total_energy",
];

#[tokio::test]
async fn get_energy_prefs_returns_the_current_preferences() {
    let prefs = json!({"energy_sources": [{"type": "grid"}], "device_consumption": []});
    let e = env_routed(register, vec![("energy/get_prefs", result(prefs.clone()))]).await;
    let out = e.call("get_energy_prefs", json!({})).await;
    assert_eq!(e.sent(), vec![json!({"type": "energy/get_prefs"})]);
    assert_eq!(parsed(&out.text), prefs);
}

#[tokio::test]
async fn get_energy_prefs_maps_a_missing_prefs_error_to_empty_preferences() {
    let e = env_routed(
        register,
        vec![("energy/get_prefs", failure(None, "No prefs"))],
    )
    .await;
    let out = e.call("get_energy_prefs", json!({})).await;
    assert!(!out.is_error);
    assert_eq!(
        parsed(&out.text),
        json!({"energy_sources": [], "device_consumption": []})
    );
}

#[tokio::test]
async fn get_energy_prefs_surfaces_unexpected_errors_as_errors() {
    let e = env_routed(register, vec![("energy/get_prefs", failure(None, "boom"))]).await;
    let out = e.call("get_energy_prefs", json!({})).await;
    assert!(out.is_error);
    assert!(out.text.contains("boom"));
}

#[tokio::test]
async fn get_energy_prefs_maps_an_err_not_found_code_to_empty_preferences() {
    let e = env_routed(
        register,
        vec![(
            "energy/get_prefs",
            failure(Some("ERR_NOT_FOUND"), "nothing here"),
        )],
    )
    .await;
    let out = e.call("get_energy_prefs", json!({})).await;
    assert!(!out.is_error);
    assert_eq!(
        parsed(&out.text),
        json!({"energy_sources": [], "device_consumption": []})
    );
}

#[tokio::test]
async fn save_energy_prefs_passes_the_object_straight_to_energy_save_prefs() {
    let e = env_routed(register, vec![("energy/save_prefs", result(json!({})))]).await;
    let prefs = json!({"device_consumption": [{"stat_consumption": "sensor.x"}]});
    e.call("save_energy_prefs", json!({"prefs": prefs})).await;
    assert_eq!(
        e.sent(),
        vec![
            json!({"type": "energy/save_prefs", "device_consumption": [{"stat_consumption": "sensor.x"}]})
        ]
    );
}

#[tokio::test]
async fn save_energy_prefs_passes_device_consumption_gas() {
    let e = env_routed(register, vec![("energy/save_prefs", result(json!({})))]).await;
    let prefs = json!({"device_consumption_gas": [{"stat_consumption": "sensor.gas_boiler"}]});
    e.call("save_energy_prefs", json!({"prefs": prefs})).await;
    assert_eq!(
        e.sent(),
        vec![
            json!({"type": "energy/save_prefs", "device_consumption_gas": [{"stat_consumption": "sensor.gas_boiler"}]})
        ]
    );
}

#[tokio::test]
async fn add_energy_devices_appends_new_entries_dedupes_and_sends_only_device_consumption() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [{"type": "grid", "stat_energy_from": "sensor.grid"}],
                    "device_consumption": [{"stat_consumption": "sensor.a"}],
                })),
            ),
            (
                "energy/save_prefs",
                result(json!({
                    "device_consumption": [{"stat_consumption": "sensor.a"}, {"stat_consumption": "sensor.b"}],
                })),
            ),
        ],
    )
    .await;
    e.script(vec![states(&["sensor.a", "sensor.b"])]).await;
    let out = e
        .call(
            "add_energy_devices",
            json!({"entity_ids": ["sensor.a", "sensor.b"]}),
        )
        .await;
    let saved = saves(&e);
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0],
        json!({
            "type": "energy/save_prefs",
            "device_consumption": [{"stat_consumption": "sensor.a"}, {"stat_consumption": "sensor.b"}],
        })
    );
    assert!(saved[0].get("energy_sources").is_none());
    let p = parsed(&out.text);
    assert_eq!(p["added"], json!(["sensor.b"]));
    assert_eq!(p["skipped"], json!(["sensor.a"]));
}

#[tokio::test]
async fn add_energy_devices_applies_names_by_index() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({"energy_sources": [], "device_consumption": []})),
            ),
            (
                "energy/save_prefs",
                result(json!({"device_consumption": []})),
            ),
        ],
    )
    .await;
    e.script(vec![states(&["sensor.b", "sensor.c"])]).await;
    e.call(
        "add_energy_devices",
        json!({"entity_ids": ["sensor.b", "sensor.c"], "names": ["B meter", "C meter"]}),
    )
    .await;
    assert_eq!(
        saves(&e)[0]["device_consumption"],
        json!([
            {"stat_consumption": "sensor.b", "name": "B meter"},
            {"stat_consumption": "sensor.c", "name": "C meter"},
        ])
    );
}

#[tokio::test]
async fn add_energy_devices_warns_on_ineligible_or_missing_entities_but_still_adds_them() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({"energy_sources": [], "device_consumption": []})),
            ),
            (
                "energy/save_prefs",
                result(json!({"device_consumption": []})),
            ),
        ],
    )
    .await;
    e.script(vec![ok(json!([
        energy_sensor("sensor.good"),
        {
            "entity_id": "sensor.bad",
            "state": "5",
            "attributes": {
                "device_class": "power",
                "state_class": "measurement",
                "unit_of_measurement": "W",
            },
        },
    ]))])
    .await;
    let out = e
        .call(
            "add_energy_devices",
            json!({"entity_ids": ["sensor.good", "sensor.bad", "sensor.missing"]}),
        )
        .await;
    let p = parsed(&out.text);
    assert_eq!(
        p["added"],
        json!(["sensor.good", "sensor.bad", "sensor.missing"])
    );
    assert_eq!(
        saves(&e)[0]["device_consumption"].as_array().unwrap().len(),
        3
    );
    let warnings = p["warnings"].as_array().unwrap();
    let find = |id: &str| warnings.iter().find(|w| w["entity_id"] == id);
    assert!(find("sensor.good").is_none());
    assert!(
        find("sensor.bad").unwrap()["reasons"]
            .as_array()
            .unwrap()
            .len()
            >= 3
    );
    let missing = find("sensor.missing").unwrap()["reasons"]
        .as_array()
        .unwrap();
    assert_eq!(missing.len(), 1);
    assert!(missing[0].as_str().unwrap().contains("not found"));
}

#[tokio::test]
async fn add_energy_devices_still_adds_devices_when_the_states_fetch_fails() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({"energy_sources": [{"type": "grid"}], "device_consumption": []})),
            ),
            (
                "energy/save_prefs",
                result(json!({"device_consumption": []})),
            ),
        ],
    )
    .await;
    e.script(vec![status(500, "network")]).await;
    let out = e
        .call(
            "add_energy_devices",
            json!({"entity_ids": ["sensor.a", "sensor.b"]}),
        )
        .await;
    let p = parsed(&out.text);
    assert_eq!(p["added"], json!(["sensor.a", "sensor.b"]));
    assert_eq!(p["warnings"], json!([]));
    let saved = saves(&e);
    assert_eq!(saved[0]["device_consumption"].as_array().unwrap().len(), 2);
    assert!(saved[0].get("energy_sources").is_none());
}

#[tokio::test]
async fn add_energy_devices_puts_all_18_acceptance_devices_into_device_consumption() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [
                        {"type": "grid", "stat_energy_from": "sensor.grid_import"},
                        {"type": "solar", "stat_energy_from": "sensor.solar"},
                    ],
                    "device_consumption": [],
                })),
            ),
            (
                "energy/save_prefs",
                result(json!({"device_consumption": []})),
            ),
        ],
    )
    .await;
    e.script(vec![states(&ACCEPTANCE_IDS)]).await;
    let out = e
        .call("add_energy_devices", json!({"entity_ids": ACCEPTANCE_IDS}))
        .await;
    let p = parsed(&out.text);
    assert_eq!(p["added"], json!(ACCEPTANCE_IDS));
    let saved = saves(&e);
    assert!(saved[0].get("energy_sources").is_none());
    let stats: Vec<&str> = saved[0]["device_consumption"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["stat_consumption"].as_str().unwrap())
        .collect();
    assert_eq!(stats, ACCEPTANCE_IDS.to_vec());
    assert_eq!(p["warnings"], json!([]));
}

#[tokio::test]
async fn remove_energy_devices_removes_matching_entries_and_keeps_the_rest() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [{"type": "grid"}],
                    "device_consumption": [
                        {"stat_consumption": "sensor.a"},
                        {"stat_consumption": "sensor.b"},
                        {"stat_consumption": "sensor.c"},
                    ],
                })),
            ),
            (
                "energy/save_prefs",
                result(json!({"device_consumption": [{"stat_consumption": "sensor.a"}, {"stat_consumption": "sensor.c"}]})),
            ),
        ],
    )
    .await;
    let out = e
        .call("remove_energy_devices", json!({"entity_ids": ["sensor.b"]}))
        .await;
    let saved = saves(&e);
    assert_eq!(
        saved[0],
        json!({
            "type": "energy/save_prefs",
            "device_consumption": [{"stat_consumption": "sensor.a"}, {"stat_consumption": "sensor.c"}],
        })
    );
    assert!(saved[0].get("energy_sources").is_none());
    assert_eq!(parsed(&out.text)["removed"], json!(["sensor.b"]));
}

#[tokio::test]
async fn validate_energy_prefs_correlates_device_issues_with_stat_consumption() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [{"type": "grid", "stat_energy_from": "sensor.grid"}],
                    "device_consumption": [{"stat_consumption": "sensor.a"}, {"stat_consumption": "sensor.b"}],
                })),
            ),
            (
                "energy/validate",
                result(json!({
                    "energy_sources": [[]],
                    "device_consumption": [
                        [],
                        [{"type": "entity_unavailable", "affected_entities": [["sensor.b", null]]}],
                    ],
                    "device_consumption_water": [],
                })),
            ),
        ],
    )
    .await;
    let p = parsed(&e.call("validate_energy_prefs", json!({})).await.text);
    assert_eq!(p["device_consumption"].as_array().unwrap().len(), 1);
    assert_eq!(p["device_consumption"][0]["stat_consumption"], "sensor.b");
    assert_eq!(
        p["device_consumption"][0]["issues"][0]["type"],
        "entity_unavailable"
    );
}

#[tokio::test]
async fn validate_energy_prefs_correlates_water_device_issues_with_stat_consumption() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [],
                    "device_consumption": [],
                    "device_consumption_water": [{"stat_consumption": "sensor.w1"}, {"stat_consumption": "sensor.w2"}],
                })),
            ),
            (
                "energy/validate",
                result(json!({
                    "energy_sources": [],
                    "device_consumption": [],
                    "device_consumption_water": [[], [{"type": "entity_unavailable"}]],
                })),
            ),
        ],
    )
    .await;
    let p = parsed(&e.call("validate_energy_prefs", json!({})).await.text);
    assert_eq!(p["device_consumption_water"].as_array().unwrap().len(), 1);
    assert_eq!(
        p["device_consumption_water"][0]["stat_consumption"],
        "sensor.w2"
    );
    assert_eq!(
        p["device_consumption_water"][0]["issues"][0]["type"],
        "entity_unavailable"
    );
}

#[tokio::test]
async fn validate_energy_prefs_correlates_source_issues_and_includes_the_raw_result() {
    let raw = json!({
        "energy_sources": [[{"type": "x"}], []],
        "device_consumption": [],
        "device_consumption_water": [],
    });
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({"energy_sources": [{"type": "grid"}, {"type": "solar"}], "device_consumption": []})),
            ),
            ("energy/validate", result(raw.clone())),
        ],
    )
    .await;
    let p = parsed(&e.call("validate_energy_prefs", json!({})).await.text);
    assert_eq!(
        p["energy_sources"],
        json!([{"source": {"type": "grid"}, "issues": [{"type": "x"}]}])
    );
    assert_eq!(p["raw"], raw);
}

#[tokio::test]
async fn set_energy_grid_source_replaces_the_single_grid_source_and_preserves_others() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [
                        {"type": "grid", "stat_energy_from": "old.import"},
                        {"type": "solar", "stat_energy_from": "sensor.solar"},
                    ],
                    "device_consumption": [{"stat_consumption": "sensor.a"}],
                })),
            ),
            ("energy/save_prefs", result(json!({}))),
        ],
    )
    .await;
    e.call(
        "set_energy_grid_source",
        json!({"stat_energy_from": "sensor.import", "stat_energy_to": "sensor.export"}),
    )
    .await;
    let saved = saves(&e);
    assert!(saved[0].get("device_consumption").is_none());
    assert_eq!(
        saved[0]["energy_sources"],
        json!([
            {
                "type": "grid",
                "stat_energy_from": "sensor.import",
                "stat_energy_to": "sensor.export",
                "cost_adjustment_day": 0,
            },
            {"type": "solar", "stat_energy_from": "sensor.solar"},
        ])
    );
}

#[tokio::test]
async fn set_energy_grid_source_appends_a_grid_source_when_none_exists() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [{"type": "solar", "stat_energy_from": "sensor.solar"}],
                    "device_consumption": [],
                })),
            ),
            ("energy/save_prefs", result(json!({}))),
        ],
    )
    .await;
    e.call(
        "set_energy_grid_source",
        json!({"stat_energy_from": "sensor.import"}),
    )
    .await;
    assert_eq!(
        saves(&e)[0]["energy_sources"],
        json!([
            {"type": "solar", "stat_energy_from": "sensor.solar"},
            {"type": "grid", "stat_energy_from": "sensor.import", "cost_adjustment_day": 0},
        ])
    );
}

#[tokio::test]
async fn set_energy_grid_source_merges_onto_the_existing_grid_source() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [{
                        "type": "grid",
                        "stat_energy_from": "sensor.import",
                        "stat_cost": "sensor.cost",
                        "cost_adjustment_day": 2,
                    }],
                    "device_consumption": [],
                })),
            ),
            ("energy/save_prefs", result(json!({}))),
        ],
    )
    .await;
    e.call(
        "set_energy_grid_source",
        json!({"stat_energy_to": "sensor.export"}),
    )
    .await;
    assert_eq!(
        saves(&e)[0]["energy_sources"],
        json!([{
            "type": "grid",
            "stat_energy_from": "sensor.import",
            "stat_cost": "sensor.cost",
            "stat_energy_to": "sensor.export",
            "cost_adjustment_day": 2,
        }])
    );
}

#[tokio::test]
async fn set_energy_grid_source_accepts_stat_rate_and_power_config() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({"energy_sources": [], "device_consumption": []})),
            ),
            ("energy/save_prefs", result(json!({}))),
        ],
    )
    .await;
    e.call(
        "set_energy_grid_source",
        json!({
            "stat_energy_from": "sensor.import",
            "stat_rate": "sensor.rate",
            "power_config": {"stat_rate": "sensor.power"},
        }),
    )
    .await;
    assert_eq!(
        saves(&e)[0]["energy_sources"],
        json!([{
            "type": "grid",
            "stat_energy_from": "sensor.import",
            "stat_rate": "sensor.rate",
            "power_config": {"stat_rate": "sensor.power"},
            "cost_adjustment_day": 0,
        }])
    );
}

#[tokio::test]
async fn set_energy_solar_source_upserts_by_stat_energy_from_and_preserves_other_sources() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [
                        {"type": "grid", "stat_energy_from": "sensor.grid"},
                        {"type": "solar", "stat_energy_from": "sensor.s1"},
                    ],
                    "device_consumption": [],
                })),
            ),
            ("energy/save_prefs", result(json!({}))),
        ],
    )
    .await;
    e.call(
        "set_energy_solar_source",
        json!({"stat_energy_from": "sensor.s1", "config_entry_solar_forecast": ["ce1"]}),
    )
    .await;
    assert_eq!(
        saves(&e)[0]["energy_sources"],
        json!([
            {"type": "grid", "stat_energy_from": "sensor.grid"},
            {"type": "solar", "stat_energy_from": "sensor.s1", "config_entry_solar_forecast": ["ce1"]},
        ])
    );
}

#[tokio::test]
async fn set_energy_solar_source_appends_a_new_solar_source() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [{"type": "solar", "stat_energy_from": "sensor.s1"}],
                    "device_consumption": [],
                })),
            ),
            ("energy/save_prefs", result(json!({}))),
        ],
    )
    .await;
    e.call(
        "set_energy_solar_source",
        json!({"stat_energy_from": "sensor.s2"}),
    )
    .await;
    assert_eq!(
        saves(&e)[0]["energy_sources"],
        json!([
            {"type": "solar", "stat_energy_from": "sensor.s1"},
            {"type": "solar", "stat_energy_from": "sensor.s2"},
        ])
    );
}

#[tokio::test]
async fn set_energy_solar_source_preserves_existing_fields_when_upserting_the_same_stat() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [{
                        "type": "solar",
                        "stat_energy_from": "sensor.s1",
                        "config_entry_solar_forecast": ["ce1"],
                    }],
                    "device_consumption": [],
                })),
            ),
            ("energy/save_prefs", result(json!({}))),
        ],
    )
    .await;
    e.call(
        "set_energy_solar_source",
        json!({"stat_energy_from": "sensor.s1"}),
    )
    .await;
    assert_eq!(
        saves(&e)[0]["energy_sources"],
        json!([{
            "type": "solar",
            "stat_energy_from": "sensor.s1",
            "config_entry_solar_forecast": ["ce1"],
        }])
    );
}

#[tokio::test]
async fn returns_an_error_when_a_write_command_rejects() {
    let e = env_routed(
        register,
        vec![("energy/save_prefs", failure(None, "unauthorized"))],
    )
    .await;
    let out = e
        .call(
            "save_energy_prefs",
            json!({"prefs": {"device_consumption": []}}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("unauthorized"));
}

#[tokio::test]
async fn add_energy_devices_does_not_send_device_consumption_water() {
    let e = env_routed(
        register,
        vec![
            (
                "energy/get_prefs",
                result(json!({
                    "energy_sources": [{"type": "grid"}],
                    "device_consumption": [],
                    "device_consumption_water": [{"stat_consumption": "sensor.water_meter"}],
                })),
            ),
            (
                "energy/save_prefs",
                result(json!({"device_consumption": []})),
            ),
        ],
    )
    .await;
    e.script(vec![states(&["sensor.a"])]).await;
    e.call("add_energy_devices", json!({"entity_ids": ["sensor.a"]}))
        .await;
    assert!(saves(&e)[0].get("device_consumption_water").is_none());
}
