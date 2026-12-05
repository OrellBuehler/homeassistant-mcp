mod common;

use common::{env_ws, handshake, parsed, Env};
use homeassistant_mcp::tools::dashboards::register;
use serde_json::{json, Value};

async fn with_result(result: Value) -> Env {
    env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true, "result": result})),
    )
    .await
}

fn sent(e: &Env) -> Value {
    e.ws_received()[1].clone()
}

#[tokio::test]
async fn registers_every_dashboard_and_frontend_tool() {
    let e = with_result(json!(null)).await;
    let mut names = e.registry.names();
    names.sort();
    assert_eq!(
        names,
        vec![
            "create_dashboard",
            "delete_dashboard",
            "delete_dashboard_config",
            "get_dashboard_config",
            "get_frontend_themes",
            "get_frontend_translations",
            "get_lovelace_info",
            "list_dashboards",
            "list_frontend_panels",
            "list_persistent_notifications",
            "save_dashboard_config",
            "update_dashboard",
        ]
    );
}

#[tokio::test]
async fn list_dashboards_passes_the_result_through() {
    let e = with_result(json!([
        {"id": "map", "url_path": "map", "title": "Map", "mode": "storage"},
        {"url_path": "yaml-dash", "title": "Yaml", "mode": "yaml", "filename": "dash.yaml"}
    ]))
    .await;
    let out = e.call("list_dashboards", json!({})).await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/dashboards/list"})
    );
    let payload = parsed(&out);
    assert_eq!(payload.as_array().unwrap().len(), 2);
    assert_eq!(payload[1]["mode"], "yaml");
}

#[tokio::test]
async fn create_dashboard_sends_only_the_provided_fields() {
    let e = with_result(json!({"id": "energy_overview", "url_path": "energy-overview"})).await;
    let out = e
        .call(
            "create_dashboard",
            json!({"url_path": "energy-overview", "title": "Energy"}),
        )
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/dashboards/create", "url_path": "energy-overview", "title": "Energy"})
    );
    assert_eq!(parsed(&out)["id"], "energy_overview");
}

#[tokio::test]
async fn create_dashboard_forwards_the_optional_fields_including_allow_single_word() {
    let e = with_result(json!({})).await;
    e.call(
        "create_dashboard",
        json!({
            "url_path": "map",
            "title": "Map",
            "icon": "mdi:map",
            "require_admin": true,
            "show_in_sidebar": false,
            "allow_single_word": true
        }),
    )
    .await;
    assert_eq!(
        sent(&e),
        json!({
            "id": 1,
            "type": "lovelace/dashboards/create",
            "url_path": "map",
            "title": "Map",
            "icon": "mdi:map",
            "require_admin": true,
            "show_in_sidebar": false,
            "allow_single_word": true
        })
    );
}

#[tokio::test]
async fn update_dashboard_sends_only_the_provided_fields() {
    let e = with_result(json!({"id": "energy_overview", "title": "Power"})).await;
    let out = e
        .call(
            "update_dashboard",
            json!({"dashboard_id": "energy_overview", "title": "Power", "show_in_sidebar": false}),
        )
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/dashboards/update", "dashboard_id": "energy_overview", "title": "Power", "show_in_sidebar": false})
    );
    assert_eq!(parsed(&out)["title"], "Power");
}

#[tokio::test]
async fn update_dashboard_forwards_a_null_icon_to_remove_the_icon() {
    let e = with_result(json!({})).await;
    e.call(
        "update_dashboard",
        json!({"dashboard_id": "energy_overview", "icon": null}),
    )
    .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/dashboards/update", "dashboard_id": "energy_overview", "icon": null})
    );
}

#[tokio::test]
async fn update_dashboard_forwards_require_admin_false() {
    let e = with_result(json!({})).await;
    e.call(
        "update_dashboard",
        json!({"dashboard_id": "energy_overview", "require_admin": false}),
    )
    .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/dashboards/update", "dashboard_id": "energy_overview", "require_admin": false})
    );
}

#[tokio::test]
async fn update_dashboard_requires_at_least_one_field_to_change() {
    let e = with_result(json!({})).await;
    let out = e
        .call(
            "update_dashboard",
            json!({"dashboard_id": "energy_overview"}),
        )
        .await;
    assert!(e.ws_received().is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("at least one"));
}

#[tokio::test]
async fn delete_dashboard_sends_the_dashboard_id() {
    let e = with_result(json!(null)).await;
    let out = e
        .call(
            "delete_dashboard",
            json!({"dashboard_id": "energy_overview"}),
        )
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/dashboards/delete", "dashboard_id": "energy_overview"})
    );
    assert_eq!(
        parsed(&out),
        json!({"dashboard_id": "energy_overview", "deleted": true})
    );
}

#[tokio::test]
async fn get_dashboard_config_reads_the_default_dashboard_with_an_empty_payload() {
    let e = with_result(json!({"title": "Home", "views": []})).await;
    let out = e.call("get_dashboard_config", json!({})).await;
    assert_eq!(sent(&e), json!({"id": 1, "type": "lovelace/config"}));
    assert_eq!(parsed(&out), json!({"title": "Home", "views": []}));
}

#[tokio::test]
async fn get_dashboard_config_sends_url_path_and_force() {
    let e = with_result(json!({"views": []})).await;
    e.call(
        "get_dashboard_config",
        json!({"url_path": "energy-overview", "force": true}),
    )
    .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/config", "url_path": "energy-overview", "force": true})
    );
}

#[tokio::test]
async fn save_dashboard_config_saves_to_the_default_dashboard_when_url_path_is_omitted() {
    let e = with_result(json!(null)).await;
    let config = json!({"title": "Home", "views": [{"title": "Main", "cards": []}]});
    let out = e
        .call("save_dashboard_config", json!({"config": config}))
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/config/save", "config": config})
    );
    assert_eq!(parsed(&out), json!({"url_path": null, "saved": true}));
}

#[tokio::test]
async fn save_dashboard_config_targets_the_given_url_path() {
    let e = with_result(json!(null)).await;
    let config = json!({"strategy": {"type": "map"}});
    let out = e
        .call(
            "save_dashboard_config",
            json!({"config": config, "url_path": "map"}),
        )
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/config/save", "config": config, "url_path": "map"})
    );
    assert_eq!(parsed(&out), json!({"url_path": "map", "saved": true}));
}

#[tokio::test]
async fn delete_dashboard_config_deletes_the_default_dashboards_config_when_url_path_is_omitted() {
    let e = with_result(json!(null)).await;
    let out = e.call("delete_dashboard_config", json!({})).await;
    assert_eq!(sent(&e), json!({"id": 1, "type": "lovelace/config/delete"}));
    assert_eq!(parsed(&out), json!({"url_path": null, "deleted": true}));
}

#[tokio::test]
async fn delete_dashboard_config_targets_the_given_url_path() {
    let e = with_result(json!(null)).await;
    let out = e
        .call(
            "delete_dashboard_config",
            json!({"url_path": "energy-overview"}),
        )
        .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "lovelace/config/delete", "url_path": "energy-overview"})
    );
    assert_eq!(
        parsed(&out),
        json!({"url_path": "energy-overview", "deleted": true})
    );
}

#[tokio::test]
async fn get_lovelace_info_passes_the_resource_mode_through() {
    let e = with_result(json!({"resource_mode": "storage"})).await;
    let out = e.call("get_lovelace_info", json!({})).await;
    assert_eq!(sent(&e), json!({"id": 1, "type": "lovelace/info"}));
    assert_eq!(parsed(&out), json!({"resource_mode": "storage"}));
}

#[tokio::test]
async fn list_frontend_panels_uses_the_unprefixed_get_panels_command() {
    let e = with_result(json!({
        "map": {"component_name": "map", "title": "map", "url_path": "map", "require_admin": false}
    }))
    .await;
    let out = e.call("list_frontend_panels", json!({})).await;
    assert_eq!(sent(&e), json!({"id": 1, "type": "get_panels"}));
    assert_eq!(parsed(&out)["map"]["component_name"], "map");
}

#[tokio::test]
async fn get_frontend_themes_passes_the_result_through() {
    let e = with_result(json!({
        "themes": {"dark_blue": {"primary-color": "#123456"}},
        "default_theme": "default",
        "default_dark_theme": null
    }))
    .await;
    let out = e.call("get_frontend_themes", json!({})).await;
    assert_eq!(sent(&e), json!({"id": 1, "type": "frontend/get_themes"}));
    let payload = parsed(&out);
    assert_eq!(payload["default_theme"], "default");
    assert_eq!(payload["themes"]["dark_blue"]["primary-color"], "#123456");
}

#[tokio::test]
async fn get_frontend_translations_sends_language_and_category_only_when_nothing_else_is_given() {
    let e = with_result(json!({"resources": {}})).await;
    e.call(
        "get_frontend_translations",
        json!({"language": "de", "category": "entity"}),
    )
    .await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "frontend/get_translations", "language": "de", "category": "entity"})
    );
}

#[tokio::test]
async fn get_frontend_translations_forwards_integration_and_config_flow() {
    let e = with_result(json!({"resources": {"component.hue.title": "Philips Hue"}})).await;
    let out = e
        .call(
            "get_frontend_translations",
            json!({"language": "en", "category": "title", "integration": ["hue", "light"], "config_flow": false}),
        )
        .await;
    assert_eq!(
        sent(&e),
        json!({
            "id": 1,
            "type": "frontend/get_translations",
            "language": "en",
            "category": "title",
            "integration": ["hue", "light"],
            "config_flow": false
        })
    );
    assert_eq!(
        parsed(&out)["resources"]["component.hue.title"],
        "Philips Hue"
    );
}

#[tokio::test]
async fn list_persistent_notifications_passes_the_notifications_through() {
    let e = with_result(json!([{
        "notification_id": "config_entry_discovery",
        "title": null,
        "message": "New devices discovered",
        "created_at": "2026-11-28T08:00:00+00:00"
    }]))
    .await;
    let out = e.call("list_persistent_notifications", json!({})).await;
    assert_eq!(
        sent(&e),
        json!({"id": 1, "type": "persistent_notification/get"})
    );
    assert_eq!(parsed(&out)[0]["notification_id"], "config_entry_discovery");
}

#[tokio::test]
async fn a_result_less_reply_is_a_protocol_error() {
    let e = env_ws(
        register,
        handshake(json!({"id": 1, "type": "result", "success": true})),
    )
    .await;
    let out = e.call("list_dashboards", json!({})).await;
    assert!(out.protocol);
    assert!(out
        .text
        .starts_with("MCP error -32602: Invalid tools/call result"));
    let out = e
        .call("delete_dashboard", json!({"dashboard_id": "d"}))
        .await;
    assert!(!out.protocol);
    assert_eq!(parsed(&out), json!({"dashboard_id": "d", "deleted": true}));
}

#[tokio::test]
async fn returns_an_error_result_when_the_websocket_command_fails() {
    let e = env_ws(
        register,
        handshake(
            json!({"id": 1, "type": "result", "success": false, "error": {"message": "No config found."}}),
        ),
    )
    .await;
    let out = e
        .call("get_dashboard_config", json!({"url_path": "new-dash"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("No config found"));
}

#[tokio::test]
async fn returns_an_error_result_from_a_write_tool_when_the_websocket_command_fails() {
    let e = env_ws(
        register,
        handshake(
            json!({"id": 1, "type": "result", "success": false, "error": {"message": "Unauthorized"}}),
        ),
    )
    .await;
    let out = e
        .call("save_dashboard_config", json!({"config": {"views": []}}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("Unauthorized"));
}
