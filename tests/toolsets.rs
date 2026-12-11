mod common;

use homeassistant_mcp::hass::rest::HassClient;
use homeassistant_mcp::hass::ws::HassWsClient;
use homeassistant_mcp::registry::Ctx;
use homeassistant_mcp::server::build_registry;
use homeassistant_mcp::toolsets::{ToolOptions, TOOLSETS};
use std::collections::HashMap;

fn options(env: &[(&str, &str)]) -> ToolOptions {
    let map: HashMap<String, String> = env
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    ToolOptions::from_lookup(|k| map.get(k).cloned())
}

fn registered(env: &[(&str, &str)]) -> Vec<&'static str> {
    let ctx = Ctx::new(
        HassClient::new("http://localhost:8123", "tok"),
        HassWsClient::new("ws://localhost:8123/api/websocket", "tok"),
    );
    build_registry(ctx, &options(env)).names()
}

fn sorted(set: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut v: Vec<String> = set.into_iter().collect();
    v.sort();
    v
}

fn defaults() -> Vec<String> {
    sorted(
        TOOLSETS
            .iter()
            .filter(|t| t.enabled_by_default)
            .map(|t| t.name.to_string()),
    )
}

#[test]
fn enables_the_default_toolsets_when_unset() {
    let o = options(&[]);
    assert_eq!(sorted(o.toolsets.clone()), defaults());
    assert!(!o.read_only);
    assert!(o.disabled_tools.is_empty());
    assert!(o.warnings.is_empty());
}

#[test]
fn keeps_device_control_and_raw_off_by_default() {
    let d = defaults();
    assert!(!d.contains(&"control".to_string()));
    assert!(!d.contains(&"raw".to_string()));
}

#[test]
fn uses_only_the_listed_toolsets() {
    let o = options(&[("HASS_TOOLSETS", " Entities, templates ")]);
    assert_eq!(
        sorted(o.toolsets),
        vec!["entities".to_string(), "templates".to_string()]
    );
}

#[test]
fn supports_default_all_and_minus_tokens() {
    let plus = options(&[("HASS_TOOLSETS", "default,control")]);
    assert!(plus.toolsets.contains("control"));
    assert!(plus.toolsets.contains("entities"));
    let all = options(&[("HASS_TOOLSETS", "all,-raw")]);
    assert_eq!(all.toolsets.len(), TOOLSETS.len() - 1);
    assert!(!all.toolsets.contains("raw"));
    let minus = options(&[("HASS_TOOLSETS", "-zha,-hacs")]);
    let expected: Vec<String> = defaults()
        .into_iter()
        .filter(|n| n != "zha" && n != "hacs")
        .collect();
    assert_eq!(sorted(minus.toolsets), expected);
}

#[test]
fn warns_about_unknown_toolsets_and_ignores_them() {
    let o = options(&[("HASS_TOOLSETS", "entities,nope,-alsonope")]);
    assert_eq!(sorted(o.toolsets), vec!["entities".to_string()]);
    assert_eq!(o.warnings.len(), 2);
    assert!(o.warnings[0].contains("nope"));
}

#[test]
fn parses_read_only_and_disabled_tools() {
    assert!(options(&[("HASS_READ_ONLY", "true")]).read_only);
    assert!(options(&[("HASS_READ_ONLY", "1")]).read_only);
    assert!(!options(&[("HASS_READ_ONLY", "false")]).read_only);
    let o = options(&[("HASS_DISABLED_TOOLS", "reload, remove_entity")]);
    assert_eq!(
        sorted(o.disabled_tools),
        vec!["reload".to_string(), "remove_entity".to_string()]
    );
}

#[test]
fn registers_no_tool_name_twice() {
    let all = registered(&[("HASS_TOOLSETS", "all")]);
    for (i, name) in all.iter().enumerate() {
        assert!(!all[..i].contains(name), "{name} registered twice");
    }
}

#[test]
fn every_declared_write_tool_exists_in_its_toolset() {
    for toolset in TOOLSETS {
        let names = registered(&[("HASS_TOOLSETS", toolset.name)]);
        if names.is_empty() {
            continue;
        }
        for write in toolset.write {
            assert!(names.contains(write), "{} missing {write}", toolset.name);
        }
    }
}

#[test]
fn every_toolset_registers_tools() {
    for toolset in TOOLSETS {
        let names = registered(&[("HASS_TOOLSETS", toolset.name)]);
        assert!(!names.is_empty(), "{} is empty", toolset.name);
        for write in toolset.write {
            assert!(names.contains(write), "{} missing {write}", toolset.name);
        }
    }
    assert_eq!(registered(&[("HASS_TOOLSETS", "all")]).len(), 216);
}

#[test]
fn registers_only_default_toolsets_without_configuration() {
    let names = registered(&[]);
    assert!(names.contains(&"list_entities"));
    assert!(!names.contains(&"ws_command"));
    assert!(!names.contains(&"rest_request"));
}

#[test]
fn drops_every_write_tool_in_read_only_mode() {
    let all = registered(&[("HASS_TOOLSETS", "all")]);
    let read_only = registered(&[("HASS_TOOLSETS", "all"), ("HASS_READ_ONLY", "true")]);
    let writes: Vec<&str> = TOOLSETS
        .iter()
        .flat_map(|t| t.write.iter().copied())
        .collect();
    assert!(read_only.iter().all(|n| !writes.contains(n)));
    assert!(read_only.contains(&"list_entities"));
    let dropped = all.iter().filter(|n| writes.contains(n)).count();
    assert_eq!(read_only.len(), all.len() - dropped);
}

#[test]
fn drops_individually_disabled_tools() {
    let names = registered(&[("HASS_DISABLED_TOOLS", "list_events,list_zha_groups")]);
    assert!(!names.contains(&"list_events"));
    assert!(!names.contains(&"list_zha_groups"));
    assert!(names.contains(&"list_entities"));
}

#[test]
fn tool_table_lists_every_tool_with_write_flag_and_params() {
    let ctx = Ctx::new(
        HassClient::new("http://localhost:8123", "tok"),
        HassWsClient::new("ws://localhost:8123/api/websocket", "tok"),
    );
    let table = homeassistant_mcp::toolsets::tool_table(ctx);
    let toolsets = table.as_array().unwrap();
    assert_eq!(toolsets.len(), TOOLSETS.len());
    let tools: Vec<&serde_json::Value> = toolsets
        .iter()
        .flat_map(|t| t["tools"].as_array().unwrap())
        .collect();
    assert_eq!(tools.len(), registered(&[("HASS_TOOLSETS", "all")]).len());
    let upsert = tools
        .iter()
        .find(|t| t["name"] == "upsert_automation")
        .unwrap();
    assert_eq!(upsert["write"], true);
    assert!(!upsert["params"].as_array().unwrap().is_empty());
    let list = tools.iter().find(|t| t["name"] == "list_entities").unwrap();
    assert_eq!(list["write"], false);
    assert_eq!(list["params"], serde_json::json!(["domain", "search"]));
}

#[test]
fn logs_every_tool_for_the_api_contract_check() {
    common::log_tools(&registered(&[("HASS_TOOLSETS", "all")]));
}
