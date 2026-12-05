mod common;

use common::{env, env_ws, handshake, ok, parsed, status, Env};
use homeassistant_mcp::tools::integrations::register;
use serde_json::{json, Value};

fn entry() -> Value {
    json!({
        "created_at": 1700000000,
        "entry_id": "e1",
        "domain": "hue",
        "modified_at": 1700000100,
        "title": "Hue Bridge",
        "source": "zeroconf",
        "state": "loaded",
        "supports_options": true,
        "supports_remove_device": true,
        "supports_unload": true,
        "supports_reconfigure": false,
        "supported_subentry_types": {},
        "pref_disable_new_entities": false,
        "pref_disable_polling": false,
        "disabled_by": null,
        "reason": null,
        "error_reason_translation_domain": null,
        "error_reason_translation_key": null,
        "error_reason_translation_placeholders": null,
        "num_subentries": 0
    })
}

fn broken_entry() -> Value {
    let mut e = entry();
    let m = e.as_object_mut().unwrap();
    m.insert("entry_id".into(), json!("e2"));
    m.insert("domain".into(), json!("openai_conversation"));
    m.insert("title".into(), json!("OpenAI"));
    m.insert("source".into(), json!("user"));
    m.insert("state".into(), json!("setup_error"));
    m.insert("reason".into(), json!("Invalid API key"));
    m.insert(
        "error_reason_translation_domain".into(),
        json!("openai_conversation"),
    );
    m.insert("error_reason_translation_key".into(), json!("invalid_auth"));
    m.insert(
        "error_reason_translation_placeholders".into(),
        json!({"host": "api.openai.com"}),
    );
    m.insert(
        "supported_subentry_types".into(),
        json!({"conversation": {"supports_reconfigure": true}}),
    );
    m.insert("num_subentries".into(), json!(2));
    e
}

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

fn sent(e: &Env) -> Value {
    e.ws_received()[1].clone()
}

async fn rest(replies: Vec<common::Reply>) -> Env {
    let e = env(register).await;
    e.script(replies).await;
    e
}

#[tokio::test]
async fn registers_every_tool_exactly_once() {
    let e = env(register).await;
    let mut names = e.registry.names();
    names.sort();
    let mut expected = vec![
        "abort_config_flow",
        "create_application_credential",
        "delete_application_credential",
        "delete_config_entry",
        "delete_config_subentry",
        "get_config_entry",
        "get_config_entry_application_credential",
        "get_config_flow_state",
        "get_diagnostics",
        "get_integration_manifest",
        "ignore_config_flow",
        "list_application_credential_integrations",
        "list_application_credentials",
        "list_config_entries",
        "list_config_flow_handlers",
        "list_config_flows_in_progress",
        "list_config_subentries",
        "list_diagnostics_handlers",
        "list_integration_manifests",
        "list_integration_setup_times",
        "reload_config_entry",
        "rename_config_subentry",
        "set_config_entry_enabled",
        "start_config_flow",
        "start_options_flow",
        "start_subentry_flow",
        "submit_config_flow_step",
        "update_config_entry",
    ];
    expected.sort();
    assert_eq!(names, expected);
}

mod config_entries {
    use super::*;

    #[tokio::test]
    async fn list_config_entries_trims_entries_and_sends_an_empty_payload_without_filters() {
        let e = replying(json!([entry(), broken_entry()])).await;
        let out = e.call("list_config_entries", json!({})).await;
        assert_eq!(sent(&e), json!({"id": 1, "type": "config_entries/get"}));
        let p = parsed(&out);
        assert_eq!(p["count"], 2);
        assert_eq!(
            p["entries"][0],
            json!({
                "entry_id": "e1",
                "domain": "hue",
                "title": "Hue Bridge",
                "state": "loaded",
                "source": "zeroconf",
                "disabled_by": null,
                "reason": null,
                "supports_options": true,
                "supports_reconfigure": false,
                "supports_unload": true,
                "supports_remove_device": true,
                "num_subentries": 0,
                "pref_disable_new_entities": false,
                "pref_disable_polling": false
            })
        );
        let broken = &p["entries"][1];
        assert_eq!(broken["entry_id"], "e2");
        assert_eq!(broken["state"], "setup_error");
        assert_eq!(broken["reason"], "Invalid API key");
        assert_eq!(broken["num_subentries"], 2);
        assert_eq!(
            broken["supported_subentry_types"],
            json!({"conversation": {"supports_reconfigure": true}})
        );
        assert_eq!(broken["error_reason_translation_key"], "invalid_auth");
        assert_eq!(
            broken["error_reason_translation_domain"],
            "openai_conversation"
        );
        assert_eq!(
            broken["error_reason_translation_placeholders"],
            json!({"host": "api.openai.com"})
        );
        assert!(p["entries"][0].get("created_at").is_none());
        assert!(p["entries"][0]
            .get("error_reason_translation_key")
            .is_none());
        assert!(p["entries"][0].get("supported_subentry_types").is_none());
    }

    #[tokio::test]
    async fn list_config_entries_passes_domain_and_type_filter_and_filters_by_state() {
        let e = replying(json!([entry(), broken_entry()])).await;
        let out = e
            .call(
                "list_config_entries",
                json!({"domain": "hue", "type_filter": ["hub", "device"], "state": "setup_error"}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/get", "domain": "hue", "type_filter": ["hub", "device"]})
        );
        let p = parsed(&out);
        assert_eq!(p["count"], 1);
        assert_eq!(p["entries"][0]["entry_id"], "e2");
    }

    #[tokio::test]
    async fn list_config_entries_ignores_an_empty_type_filter() {
        let e = replying(json!([])).await;
        let out = e
            .call("list_config_entries", json!({"type_filter": []}))
            .await;
        assert_eq!(sent(&e), json!({"id": 1, "type": "config_entries/get"}));
        assert_eq!(parsed(&out), json!({"count": 0, "entries": []}));
    }

    #[tokio::test]
    async fn list_config_entries_propagates_websocket_errors() {
        let e = failing("Home Assistant WebSocket timed out").await;
        let out = e.call("list_config_entries", json!({})).await;
        assert!(out.is_error);
        assert!(out.text.contains("timed out"));
    }

    #[tokio::test]
    async fn list_config_entries_reports_odd_payloads_like_the_original() {
        let e = replying(json!({"a": 1})).await;
        let out = e.call("list_config_entries", json!({})).await;
        assert_eq!(out.text, "TypeError: rows.map is not a function");
        let e = replying(json!({"a": 1})).await;
        let out = e.call("list_config_entries", json!({"state": "x"})).await;
        assert_eq!(out.text, "TypeError: list.filter is not a function");
        let e = replying(json!([null])).await;
        let out = e.call("list_config_entries", json!({})).await;
        assert_eq!(
            out.text,
            "TypeError: Cannot read properties of null (reading 'entry_id')"
        );
    }

    #[tokio::test]
    async fn list_config_entries_summarizes_odd_entries() {
        let e = replying(json!([
            {"entry_id": "a", "supported_subentry_types": "ab", "error_reason_translation_key": "k"},
            {"entry_id": "b", "supported_subentry_types": 5, "error_reason_translation_key": ""},
            "text"
        ]))
        .await;
        let out = e.call("list_config_entries", json!({})).await;
        let p = parsed(&out);
        assert_eq!(p["entries"][0]["supported_subentry_types"], "ab");
        assert_eq!(p["entries"][0]["error_reason_translation_key"], "k");
        assert!(p["entries"][1].get("supported_subentry_types").is_none());
        assert!(p["entries"][1]
            .get("error_reason_translation_key")
            .is_none());
        assert!(p["entries"][2].get("entry_id").is_none());
        assert_eq!(p["entries"][2]["title"], Value::Null);
    }

    #[tokio::test]
    async fn get_config_entry_sends_entry_id_to_get_single() {
        let e = replying(json!({"config_entry": entry()})).await;
        let out = e.call("get_config_entry", json!({"entry_id": "e1"})).await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/get_single", "entry_id": "e1"})
        );
        let p = parsed(&out);
        assert_eq!(p["config_entry"]["entry_id"], "e1");
        assert_eq!(p["config_entry"]["state"], "loaded");
    }

    #[tokio::test]
    async fn get_config_entry_surfaces_not_found_errors() {
        let e = failing("Config entry not found").await;
        let out = e
            .call("get_config_entry", json!({"entry_id": "nope"}))
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("Config entry not found"));
    }

    #[tokio::test]
    async fn list_config_subentries_returns_a_counted_trimmed_list() {
        let e = replying(json!([
            {"subentry_id": "s1", "subentry_type": "conversation", "title": "Assistant", "unique_id": null},
            {"subentry_id": "s2", "subentry_type": "ai_task"}
        ]))
        .await;
        let out = e
            .call("list_config_subentries", json!({"entry_id": "e2"}))
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/subentries/list", "entry_id": "e2"})
        );
        assert_eq!(
            parsed(&out),
            json!({
                "count": 2,
                "subentries": [
                    {"subentry_id": "s1", "subentry_type": "conversation", "title": "Assistant", "unique_id": null},
                    {"subentry_id": "s2", "subentry_type": "ai_task", "title": null, "unique_id": null}
                ]
            })
        );
    }

    #[tokio::test]
    async fn update_config_entry_sends_only_the_provided_fields_including_false_booleans() {
        let e = replying(json!({"config_entry": entry(), "require_restart": false})).await;
        let out = e
            .call(
                "update_config_entry",
                json!({"entry_id": "e1", "title": "Renamed", "pref_disable_polling": false}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/update", "entry_id": "e1", "title": "Renamed", "pref_disable_polling": false})
        );
        assert_eq!(parsed(&out)["require_restart"], false);
    }

    #[tokio::test]
    async fn update_config_entry_forwards_pref_disable_new_entities() {
        let e = replying(json!({"config_entry": entry(), "require_restart": false})).await;
        e.call(
            "update_config_entry",
            json!({"entry_id": "e1", "pref_disable_new_entities": true}),
        )
        .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/update", "entry_id": "e1", "pref_disable_new_entities": true})
        );
    }

    #[tokio::test]
    async fn update_config_entry_requires_at_least_one_field() {
        let e = replying(json!({})).await;
        let out = e
            .call("update_config_entry", json!({"entry_id": "e1"}))
            .await;
        assert!(e.ws_received().is_empty());
        assert!(out.is_error);
        assert!(out.text.contains("at least one"));
    }

    #[tokio::test]
    async fn set_config_entry_enabled_sends_disabled_by_null_to_enable() {
        let e = replying(json!({"require_restart": false})).await;
        let out = e
            .call(
                "set_config_entry_enabled",
                json!({"entry_id": "e1", "enabled": true}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/disable", "entry_id": "e1", "disabled_by": null})
        );
        assert_eq!(
            parsed(&out),
            json!({"entry_id": "e1", "enabled": true, "require_restart": false})
        );
    }

    #[tokio::test]
    async fn set_config_entry_enabled_sends_disabled_by_user_to_disable_and_reports_require_restart(
    ) {
        let e = replying(json!({"require_restart": true})).await;
        let out = e
            .call(
                "set_config_entry_enabled",
                json!({"entry_id": "e1", "enabled": false}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/disable", "entry_id": "e1", "disabled_by": "user"})
        );
        assert_eq!(
            parsed(&out),
            json!({"entry_id": "e1", "enabled": false, "require_restart": true})
        );
    }

    #[tokio::test]
    async fn set_config_entry_enabled_treats_an_odd_result_as_no_restart() {
        for result in [
            Value::Null,
            json!("true"),
            json!({"require_restart": "yes"}),
        ] {
            let e = replying(result).await;
            let out = e
                .call(
                    "set_config_entry_enabled",
                    json!({"entry_id": "e1", "enabled": true}),
                )
                .await;
            assert_eq!(parsed(&out)["require_restart"], false);
        }
    }

    #[tokio::test]
    async fn reload_config_entry_posts_to_the_reload_route_and_encodes_the_id() {
        let e = rest(vec![ok(json!({"require_restart": false}))]).await;
        let out = e
            .call("reload_config_entry", json!({"entry_id": "01 ABC/x"}))
            .await;
        let requests = e.requests().await;
        assert_eq!(requests[0].method.as_str(), "POST");
        assert_eq!(
            requests[0].url.path(),
            "/api/config/config_entries/entry/01%20ABC%2Fx/reload"
        );
        assert!(requests[0].body.is_empty());
        assert_eq!(
            parsed(&out),
            json!({"entry_id": "01 ABC/x", "require_restart": false})
        );
    }

    #[tokio::test]
    async fn reload_config_entry_surfaces_a_refused_reload() {
        let e = rest(vec![status(
            403,
            r#"{"message":"Entry cannot be reloaded"}"#,
        )])
        .await;
        let out = e
            .call("reload_config_entry", json!({"entry_id": "e1"}))
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("403"));
        assert!(out.text.contains("Entry cannot be reloaded"));
    }

    #[tokio::test]
    async fn reload_config_entry_reads_a_non_object_response_as_no_restart() {
        let e = rest(vec![common::text("ok")]).await;
        let out = e
            .call("reload_config_entry", json!({"entry_id": "e1"}))
            .await;
        assert_eq!(
            parsed(&out),
            json!({"entry_id": "e1", "require_restart": false})
        );
    }

    #[tokio::test]
    async fn delete_config_entry_sends_delete_and_reports_require_restart() {
        let e = rest(vec![ok(json!({"require_restart": true}))]).await;
        let out = e
            .call("delete_config_entry", json!({"entry_id": "e1"}))
            .await;
        let requests = e.requests().await;
        assert_eq!(requests[0].method.as_str(), "DELETE");
        assert_eq!(
            requests[0].url.path(),
            "/api/config/config_entries/entry/e1"
        );
        assert_eq!(
            parsed(&out),
            json!({"entry_id": "e1", "deleted": true, "require_restart": true})
        );
    }

    #[tokio::test]
    async fn delete_config_entry_surfaces_an_unknown_entry() {
        let e = rest(vec![status(
            404,
            r#"{"message":"Invalid entry specified"}"#,
        )])
        .await;
        let out = e
            .call("delete_config_entry", json!({"entry_id": "nope"}))
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("Invalid entry specified"));
    }

    #[tokio::test]
    async fn ignore_config_flow_sends_flow_id_and_title() {
        let e = replying(Value::Null).await;
        let out = e
            .call(
                "ignore_config_flow",
                json!({"flow_id": "f1", "title": "Kitchen Plug"}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/ignore_flow", "flow_id": "f1", "title": "Kitchen Plug"})
        );
        assert_eq!(
            parsed(&out),
            json!({"flow_id": "f1", "title": "Kitchen Plug", "ignored": true})
        );
    }

    #[tokio::test]
    async fn ignore_config_flow_surfaces_a_flow_without_unique_id() {
        let e = failing("Specified flow has no unique ID.").await;
        let out = e
            .call("ignore_config_flow", json!({"flow_id": "f1", "title": "x"}))
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("no unique ID"));
    }

    #[tokio::test]
    async fn rename_config_subentry_sends_the_new_title() {
        let e = replying(Value::Null).await;
        let out = e
            .call(
                "rename_config_subentry",
                json!({"entry_id": "e2", "subentry_id": "s1", "title": "Kitchen assistant"}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/subentries/update", "entry_id": "e2", "subentry_id": "s1", "title": "Kitchen assistant"})
        );
        assert_eq!(
            parsed(&out),
            json!({"entry_id": "e2", "subentry_id": "s1", "title": "Kitchen assistant"})
        );
    }

    #[tokio::test]
    async fn delete_config_subentry_sends_entry_id_and_subentry_id() {
        let e = replying(Value::Null).await;
        let out = e
            .call(
                "delete_config_subentry",
                json!({"entry_id": "e2", "subentry_id": "s1"}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/subentries/delete", "entry_id": "e2", "subentry_id": "s1"})
        );
        assert_eq!(
            parsed(&out),
            json!({"entry_id": "e2", "subentry_id": "s1", "deleted": true})
        );
    }

    #[tokio::test]
    async fn delete_config_subentry_surfaces_a_missing_subentry() {
        let e = failing("Config subentry not found").await;
        let out = e
            .call(
                "delete_config_subentry",
                json!({"entry_id": "e2", "subentry_id": "x"}),
            )
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("subentry not found"));
    }
}

mod config_flows {
    use super::*;

    #[tokio::test]
    async fn list_config_flow_handlers_sorts_the_domains_and_needs_no_query_by_default() {
        let e = rest(vec![ok(json!(["zha", "hue", "abode"]))]).await;
        let out = e.call("list_config_flow_handlers", json!({})).await;
        let requests = e.requests().await;
        assert_eq!(
            requests[0].url.path(),
            "/api/config/config_entries/flow_handlers"
        );
        assert_eq!(requests[0].url.query(), None);
        assert_eq!(
            parsed(&out),
            json!({"count": 3, "handlers": ["abode", "hue", "zha"]})
        );
    }

    #[tokio::test]
    async fn list_config_flow_handlers_searches_case_insensitively() {
        let e = rest(vec![ok(json!(["hue", "philips_js", "hue_ble", "zha"]))]).await;
        let out = e
            .call("list_config_flow_handlers", json!({"search": "HUE"}))
            .await;
        assert_eq!(
            parsed(&out),
            json!({"count": 2, "handlers": ["hue", "hue_ble"]})
        );
    }

    #[tokio::test]
    async fn list_config_flow_handlers_maps_helpers_only_to_type_helper() {
        let e = rest(vec![ok(json!(["template", "group"]))]).await;
        let out = e
            .call("list_config_flow_handlers", json!({"helpers_only": true}))
            .await;
        assert_eq!(e.requests().await[0].url.query(), Some("type=helper"));
        assert_eq!(parsed(&out)["handlers"], json!(["group", "template"]));
    }

    #[tokio::test]
    async fn list_config_flow_handlers_sorts_by_utf16_code_unit() {
        let e = rest(vec![ok(json!([
            "😀", "～", "a", "Zed", "ab", "_x", "10", "9"
        ]))])
        .await;
        let out = e.call("list_config_flow_handlers", json!({})).await;
        assert_eq!(
            parsed(&out)["handlers"],
            json!(["10", "9", "Zed", "_x", "a", "ab", "😀", "～"])
        );
    }

    #[tokio::test]
    async fn list_config_flow_handlers_surfaces_server_errors() {
        let e = rest(vec![status(500, "boom")]).await;
        let out = e.call("list_config_flow_handlers", json!({})).await;
        assert!(out.is_error);
        assert!(out.text.contains("500"));
    }

    #[tokio::test]
    async fn list_config_flow_handlers_reports_odd_payloads_like_the_original() {
        let e = rest(vec![ok(json!({"a": 1}))]).await;
        let out = e.call("list_config_flow_handlers", json!({})).await;
        assert_eq!(out.text, "TypeError: list is not iterable");
        let e = rest(vec![ok(json!(["a", 5]))]).await;
        let out = e
            .call("list_config_flow_handlers", json!({"search": "a"}))
            .await;
        assert_eq!(out.text, "TypeError: h.toLowerCase is not a function");
        let e = rest(vec![ok(json!(["a", null]))]).await;
        let out = e
            .call("list_config_flow_handlers", json!({"search": "a"}))
            .await;
        assert_eq!(
            out.text,
            "TypeError: Cannot read properties of null (reading 'toLowerCase')"
        );
        let e = rest(vec![ok(json!(["b", 10, 9, null, "a"]))]).await;
        let out = e.call("list_config_flow_handlers", json!({})).await;
        assert_eq!(parsed(&out)["handlers"], json!([10, 9, "a", "b", null]));
    }

    #[tokio::test]
    async fn list_config_flows_in_progress_flattens_the_useful_context() {
        let e = replying(json!([
            {
                "flow_id": "f1",
                "handler": "hue",
                "step_id": "confirm",
                "context": {
                    "source": "zeroconf",
                    "unique_id": "abc",
                    "title_placeholders": {"name": "Hue Bridge"},
                    "discovery_key": {"domain": "zeroconf"}
                }
            },
            {"flow_id": "f2", "handler": "openai_conversation", "context": {"source": "reauth", "entry_id": "e2"}}
        ]))
        .await;
        let out = e.call("list_config_flows_in_progress", json!({})).await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "config_entries/flow/progress"})
        );
        assert_eq!(
            parsed(&out),
            json!({
                "count": 2,
                "flows": [
                    {
                        "flow_id": "f1",
                        "handler": "hue",
                        "step_id": "confirm",
                        "source": "zeroconf",
                        "unique_id": "abc",
                        "title_placeholders": {"name": "Hue Bridge"},
                        "entry_id": null
                    },
                    {
                        "flow_id": "f2",
                        "handler": "openai_conversation",
                        "step_id": null,
                        "source": "reauth",
                        "unique_id": null,
                        "title_placeholders": null,
                        "entry_id": "e2"
                    }
                ]
            })
        );
    }

    #[tokio::test]
    async fn list_config_flows_in_progress_tolerates_odd_contexts() {
        let e = replying(
            json!([{"flow_id": "a", "context": null}, {"flow_id": "b", "context": "text"}]),
        )
        .await;
        let out = e.call("list_config_flows_in_progress", json!({})).await;
        let flows = parsed(&out)["flows"].clone();
        assert_eq!(flows[0]["source"], Value::Null);
        assert_eq!(flows[1]["entry_id"], Value::Null);
    }

    #[tokio::test]
    async fn start_config_flow_posts_the_handler() {
        let step = json!({
            "type": "form",
            "flow_id": "f9",
            "handler": "met",
            "step_id": "user",
            "data_schema": [{"name": "latitude", "type": "float", "required": true}],
            "errors": null
        });
        let e = rest(vec![ok(step.clone())]).await;
        let out = e.call("start_config_flow", json!({"handler": "met"})).await;
        let requests = e.requests().await;
        assert_eq!(requests[0].method.as_str(), "POST");
        assert_eq!(requests[0].url.path(), "/api/config/config_entries/flow");
        assert_eq!(
            std::str::from_utf8(&requests[0].body).unwrap(),
            r#"{"handler":"met"}"#
        );
        assert_eq!(parsed(&out), step);
    }

    #[tokio::test]
    async fn start_config_flow_sends_entry_id_to_reconfigure_an_existing_entry() {
        let e = rest(vec![ok(json!({"type": "form", "flow_id": "f9"}))]).await;
        e.call(
            "start_config_flow",
            json!({"handler": "hue", "entry_id": "e1"}),
        )
        .await;
        assert_eq!(
            std::str::from_utf8(&e.requests().await[0].body).unwrap(),
            r#"{"handler":"hue","entry_id":"e1"}"#
        );
    }

    #[tokio::test]
    async fn start_config_flow_omits_an_empty_entry_id() {
        let e = rest(vec![ok(json!({}))]).await;
        e.call(
            "start_config_flow",
            json!({"handler": "hue", "entry_id": ""}),
        )
        .await;
        assert_eq!(e.body(0).await, json!({"handler": "hue"}));
    }

    #[tokio::test]
    async fn start_config_flow_surfaces_an_unknown_handler() {
        let e = rest(vec![status(
            404,
            r#"{"message":"Invalid handler specified"}"#,
        )])
        .await;
        let out = e
            .call("start_config_flow", json!({"handler": "nope"}))
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("Invalid handler specified"));
    }

    #[tokio::test]
    async fn start_options_flow_posts_the_entry_id_as_the_handler() {
        let e = rest(vec![ok(
            json!({"type": "form", "flow_id": "o1", "step_id": "init"}),
        )])
        .await;
        let out = e
            .call("start_options_flow", json!({"entry_id": "e1"}))
            .await;
        let requests = e.requests().await;
        assert_eq!(requests[0].method.as_str(), "POST");
        assert_eq!(
            requests[0].url.path(),
            "/api/config/config_entries/options/flow"
        );
        assert_eq!(
            std::str::from_utf8(&requests[0].body).unwrap(),
            r#"{"handler":"e1"}"#
        );
        assert_eq!(parsed(&out)["flow_id"], "o1");
    }

    #[tokio::test]
    async fn start_subentry_flow_posts_entry_id_and_type_as_the_handler() {
        let e = rest(vec![ok(
            json!({"type": "form", "flow_id": "s1", "step_id": "user"}),
        )])
        .await;
        e.call(
            "start_subentry_flow",
            json!({"entry_id": "e2", "subentry_type": "conversation"}),
        )
        .await;
        let requests = e.requests().await;
        assert_eq!(
            requests[0].url.path(),
            "/api/config/config_entries/subentries/flow"
        );
        assert_eq!(
            std::str::from_utf8(&requests[0].body).unwrap(),
            r#"{"handler":["e2","conversation"]}"#
        );
    }

    #[tokio::test]
    async fn start_subentry_flow_includes_subentry_id_to_reconfigure() {
        let e = rest(vec![ok(json!({"type": "form", "flow_id": "s2"}))]).await;
        e.call(
            "start_subentry_flow",
            json!({"entry_id": "e2", "subentry_type": "conversation", "subentry_id": "sub1"}),
        )
        .await;
        assert_eq!(
            std::str::from_utf8(&e.requests().await[0].body).unwrap(),
            r#"{"handler":["e2","conversation"],"subentry_id":"sub1"}"#
        );
    }

    #[tokio::test]
    async fn get_config_flow_state_uses_the_config_route_by_default() {
        let e = rest(vec![ok(json!({"type": "form", "flow_id": "f1"}))]).await;
        let out = e
            .call("get_config_flow_state", json!({"flow_id": "f1"}))
            .await;
        let requests = e.requests().await;
        assert_eq!(requests[0].method.as_str(), "GET");
        assert_eq!(requests[0].url.path(), "/api/config/config_entries/flow/f1");
        assert_eq!(parsed(&out)["flow_id"], "f1");
    }

    #[tokio::test]
    async fn get_config_flow_state_picks_the_options_and_subentry_routes_by_flow_type() {
        let e = rest(vec![
            ok(json!({"type": "form"})),
            ok(json!({"type": "form"})),
        ])
        .await;
        e.call(
            "get_config_flow_state",
            json!({"flow_id": "o1", "flow_type": "options"}),
        )
        .await;
        e.call(
            "get_config_flow_state",
            json!({"flow_id": "s 1", "flow_type": "subentry"}),
        )
        .await;
        assert_eq!(
            e.calls().await,
            vec![
                "GET /api/config/config_entries/options/flow/o1",
                "GET /api/config/config_entries/subentries/flow/s%201"
            ]
        );
    }

    #[tokio::test]
    async fn get_config_flow_state_surfaces_an_unknown_flow() {
        let e = rest(vec![status(404, r#"{"message":"Invalid flow specified"}"#)]).await;
        let out = e
            .call("get_config_flow_state", json!({"flow_id": "gone"}))
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("Invalid flow specified"));
    }

    #[tokio::test]
    async fn submit_config_flow_step_posts_the_user_input() {
        let done = json!({
            "type": "create_entry",
            "flow_id": "f1",
            "title": "Home",
            "result": {"entry_id": "e9", "domain": "met"}
        });
        let e = rest(vec![ok(done.clone())]).await;
        let out = e
            .call(
                "submit_config_flow_step",
                json!({"flow_id": "f1", "user_input": {"latitude": 47.1, "longitude": 8.2}}),
            )
            .await;
        let requests = e.requests().await;
        assert_eq!(requests[0].method.as_str(), "POST");
        assert_eq!(requests[0].url.path(), "/api/config/config_entries/flow/f1");
        assert_eq!(
            std::str::from_utf8(&requests[0].body).unwrap(),
            r#"{"latitude":47.1,"longitude":8.2}"#
        );
        assert_eq!(parsed(&out), done);
    }

    #[tokio::test]
    async fn submit_config_flow_step_sends_an_empty_object_when_no_input_is_given() {
        let e = rest(vec![ok(json!({"type": "create_entry", "flow_id": "f1"}))]).await;
        e.call("submit_config_flow_step", json!({"flow_id": "f1"}))
            .await;
        let requests = e.requests().await;
        assert_eq!(requests[0].url.path(), "/api/config/config_entries/flow/f1");
        assert_eq!(std::str::from_utf8(&requests[0].body).unwrap(), "{}");
    }

    #[tokio::test]
    async fn submit_config_flow_step_answers_a_menu_and_honours_flow_type() {
        let e = rest(vec![ok(json!({"type": "form", "step_id": "reconfigure"}))]).await;
        e.call(
            "submit_config_flow_step",
            json!({"flow_id": "o1", "user_input": {"next_step_id": "reconfigure"}, "flow_type": "options"}),
        )
        .await;
        let requests = e.requests().await;
        assert_eq!(
            requests[0].url.path(),
            "/api/config/config_entries/options/flow/o1"
        );
        assert_eq!(
            std::str::from_utf8(&requests[0].body).unwrap(),
            r#"{"next_step_id":"reconfigure"}"#
        );
    }

    #[tokio::test]
    async fn submit_config_flow_step_surfaces_schema_validation_errors() {
        let e = rest(vec![status(
            400,
            r#"{"errors":{"latitude":"expected float"}}"#,
        )])
        .await;
        let out = e
            .call(
                "submit_config_flow_step",
                json!({"flow_id": "f1", "user_input": {"latitude": "x"}}),
            )
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("400"));
        assert!(out.text.contains("expected float"));
    }

    #[tokio::test]
    async fn abort_config_flow_sends_delete_to_the_matching_route() {
        let e = rest(vec![ok(json!({"message": "Flow aborted"}))]).await;
        let out = e
            .call(
                "abort_config_flow",
                json!({"flow_id": "s1", "flow_type": "subentry"}),
            )
            .await;
        let requests = e.requests().await;
        assert_eq!(requests[0].method.as_str(), "DELETE");
        assert_eq!(
            requests[0].url.path(),
            "/api/config/config_entries/subentries/flow/s1"
        );
        assert_eq!(parsed(&out), json!({"flow_id": "s1", "aborted": true}));
    }

    #[tokio::test]
    async fn abort_config_flow_defaults_to_the_config_route_and_surfaces_an_unknown_flow() {
        let e = rest(vec![status(404, r#"{"message":"Invalid flow specified"}"#)]).await;
        let out = e
            .call("abort_config_flow", json!({"flow_id": "gone"}))
            .await;
        let requests = e.requests().await;
        assert_eq!(requests[0].method.as_str(), "DELETE");
        assert_eq!(
            requests[0].url.path(),
            "/api/config/config_entries/flow/gone"
        );
        assert!(out.is_error);
    }
}

mod manifests {
    use super::*;

    fn manifests() -> Value {
        json!([
            {
                "domain": "hue",
                "name": "Philips Hue",
                "integration_type": "hub",
                "config_flow": true,
                "iot_class": "local_push",
                "documentation": "https://www.home-assistant.io/integrations/hue",
                "requirements": ["aiohue==4.7.0"],
                "codeowners": ["@balloob"],
                "is_built_in": true
            },
            {
                "domain": "sun",
                "name": "Sun",
                "documentation": "https://www.home-assistant.io/integrations/sun",
                "is_built_in": true
            },
            {
                "domain": "hacs",
                "name": "HACS",
                "integration_type": "service",
                "config_flow": true,
                "version": "2.0.5",
                "is_built_in": false
            }
        ])
    }

    #[tokio::test]
    async fn list_integration_manifests_trims_manifests_and_applies_defaults() {
        let e = replying(manifests()).await;
        let out = e.call("list_integration_manifests", json!({})).await;
        assert_eq!(sent(&e), json!({"id": 1, "type": "manifest/list"}));
        let p = parsed(&out);
        assert_eq!(p["count"], 3);
        assert_eq!(
            p["manifests"][0],
            json!({
                "domain": "hue",
                "name": "Philips Hue",
                "integration_type": "hub",
                "config_flow": true,
                "iot_class": "local_push",
                "version": null,
                "is_built_in": true,
                "documentation": "https://www.home-assistant.io/integrations/hue"
            })
        );
        assert_eq!(p["manifests"][1]["domain"], "sun");
        assert_eq!(p["manifests"][1]["integration_type"], "hub");
        assert_eq!(p["manifests"][1]["config_flow"], false);
        assert_eq!(p["manifests"][1]["iot_class"], Value::Null);
        assert!(p["manifests"][0].get("requirements").is_none());
    }

    #[tokio::test]
    async fn list_integration_manifests_passes_domains_and_can_keep_only_custom_integrations() {
        let e = replying(manifests()).await;
        let out = e
            .call(
                "list_integration_manifests",
                json!({"integrations": ["hue", "hacs"], "custom_only": true}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "manifest/list", "integrations": ["hue", "hacs"]})
        );
        let p = parsed(&out);
        assert_eq!(p["count"], 1);
        assert_eq!(p["manifests"][0]["domain"], "hacs");
        assert_eq!(p["manifests"][0]["version"], "2.0.5");
    }

    #[tokio::test]
    async fn list_integration_manifests_propagates_websocket_errors() {
        let e = failing("Home Assistant WebSocket closed").await;
        let out = e.call("list_integration_manifests", json!({})).await;
        assert!(out.is_error);
    }

    #[tokio::test]
    async fn get_integration_manifest_returns_the_full_manifest() {
        let e = replying(manifests()[0].clone()).await;
        let out = e
            .call("get_integration_manifest", json!({"integration": "hue"}))
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "manifest/get", "integration": "hue"})
        );
        assert_eq!(parsed(&out), manifests()[0]);
    }

    #[tokio::test]
    async fn get_integration_manifest_surfaces_an_unknown_integration() {
        let e = failing("Integration not found").await;
        let out = e
            .call("get_integration_manifest", json!({"integration": "nope"}))
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("Integration not found"));
    }

    fn timings() -> Value {
        json!([
            {"domain": "sun", "seconds": 0.01},
            {"domain": "hue", "seconds": 2.5},
            {"domain": "zha", "seconds": 7.25}
        ])
    }

    #[tokio::test]
    async fn list_integration_setup_times_sorts_slowest_first() {
        let e = replying(timings()).await;
        let out = e.call("list_integration_setup_times", json!({})).await;
        assert_eq!(sent(&e), json!({"id": 1, "type": "integration/setup_info"}));
        assert_eq!(
            parsed(&out),
            json!({
                "total": 3,
                "count": 3,
                "integrations": [
                    {"domain": "zha", "seconds": 7.25},
                    {"domain": "hue", "seconds": 2.5},
                    {"domain": "sun", "seconds": 0.01}
                ]
            })
        );
    }

    #[tokio::test]
    async fn list_integration_setup_times_keeps_only_the_slowest_n() {
        let e = replying(timings()).await;
        let out = e
            .call("list_integration_setup_times", json!({"limit": 2}))
            .await;
        let p = parsed(&out);
        assert_eq!(p["total"], 3);
        assert_eq!(p["count"], 2);
        assert_eq!(p["integrations"][0]["domain"], "zha");
        assert_eq!(p["integrations"][1]["domain"], "hue");
    }

    #[tokio::test]
    async fn list_integration_setup_times_follows_the_original_sort_for_equal_and_missing_timings()
    {
        let e = replying(json!([
            {"domain": "a", "seconds": 1},
            {"domain": "b"},
            {"domain": "c", "seconds": 1},
            {"domain": "d", "seconds": "3"},
            {"domain": "e", "seconds": 1}
        ]))
        .await;
        let out = e.call("list_integration_setup_times", json!({})).await;
        let domains: Vec<String> = parsed(&out)["integrations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["domain"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(domains, vec!["a", "b", "d", "c", "e"]);
    }

    #[tokio::test]
    async fn list_integration_setup_times_sorts_many_entries() {
        let list: Vec<Value> = (0..200)
            .map(|i| json!({"domain": format!("d{i}"), "seconds": (i * 37) % 101}))
            .collect();
        let e = replying(Value::Array(list)).await;
        let out = e
            .call("list_integration_setup_times", json!({"limit": 5}))
            .await;
        let p = parsed(&out);
        let seconds: Vec<i64> = p["integrations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["seconds"].as_i64().unwrap())
            .collect();
        assert_eq!(seconds, vec![100, 100, 99, 99, 98]);
        assert_eq!(p["total"], 200);
    }

    #[tokio::test]
    async fn list_integration_setup_times_reports_odd_payloads_like_the_original() {
        let e = replying(json!({"a": 1})).await;
        let out = e.call("list_integration_setup_times", json!({})).await;
        assert_eq!(out.text, "TypeError: list is not iterable");
        let e = replying(json!([null, {"seconds": 1}])).await;
        let out = e.call("list_integration_setup_times", json!({})).await;
        assert_eq!(
            out.text,
            "TypeError: Cannot read properties of null (reading 'seconds')"
        );
        let e = replying(json!([null])).await;
        let out = e.call("list_integration_setup_times", json!({})).await;
        assert_eq!(
            parsed(&out),
            json!({"total": 1, "count": 1, "integrations": [null]})
        );
    }
}

mod application_credentials {
    use super::*;

    fn stored() -> Value {
        json!([
            {"id": "google.abc", "domain": "google", "client_id": "abc", "client_secret": "s3cret-one", "name": "Calendar"},
            {"id": "spotify.def", "domain": "spotify", "client_id": "def", "client_secret": "s3cret-two", "auth_domain": "spotify_custom"}
        ])
    }

    #[tokio::test]
    async fn list_application_credential_integrations_passes_the_config_through() {
        let result = json!({
            "domains": ["google", "spotify"],
            "integrations": {"google": {"description_placeholders": {"more_info_url": "https://x"}}}
        });
        let e = replying(result.clone()).await;
        let out = e
            .call("list_application_credential_integrations", json!({}))
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "application_credentials/config"})
        );
        assert_eq!(parsed(&out), result);
    }

    #[tokio::test]
    async fn list_application_credentials_never_returns_the_client_secret() {
        let e = replying(stored()).await;
        let out = e.call("list_application_credentials", json!({})).await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "application_credentials/list"})
        );
        assert!(!out.text.contains("s3cret"));
        assert_eq!(
            parsed(&out),
            json!({
                "count": 2,
                "credentials": [
                    {"id": "google.abc", "domain": "google", "client_id": "abc", "auth_domain": null, "name": "Calendar"},
                    {"id": "spotify.def", "domain": "spotify", "client_id": "def", "auth_domain": "spotify_custom", "name": null}
                ]
            })
        );
    }

    #[tokio::test]
    async fn list_application_credentials_propagates_websocket_errors() {
        let e = failing("Unauthorized").await;
        let out = e.call("list_application_credentials", json!({})).await;
        assert!(out.is_error);
        assert!(out.text.contains("Unauthorized"));
    }

    #[tokio::test]
    async fn get_config_entry_application_credential_sends_config_entry_id() {
        let e = replying(json!({"application_credentials_id": "google.abc"})).await;
        let out = e
            .call(
                "get_config_entry_application_credential",
                json!({"entry_id": "e1"}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "application_credentials/config_entry", "config_entry_id": "e1"})
        );
        assert_eq!(
            parsed(&out),
            json!({"application_credentials_id": "google.abc"})
        );
    }

    #[tokio::test]
    async fn create_application_credential_sends_the_secret_but_redacts_it_from_the_output() {
        let e = replying(stored()[0].clone()).await;
        let out = e
            .call(
                "create_application_credential",
                json!({"domain": "google", "client_id": "abc", "client_secret": "s3cret-one", "name": "Calendar"}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({
                "id": 1,
                "type": "application_credentials/create",
                "domain": "google",
                "client_id": "abc",
                "client_secret": "s3cret-one",
                "name": "Calendar"
            })
        );
        assert!(!out.text.contains("s3cret"));
        assert_eq!(
            parsed(&out),
            json!({"id": "google.abc", "domain": "google", "client_id": "abc", "auth_domain": null, "name": "Calendar"})
        );
    }

    #[tokio::test]
    async fn create_application_credential_only_sends_optional_fields_that_are_set() {
        let e = replying(stored()[1].clone()).await;
        e.call(
            "create_application_credential",
            json!({"domain": "spotify", "client_id": "def", "client_secret": "s3cret-two", "auth_domain": "spotify_custom"}),
        )
        .await;
        assert_eq!(
            sent(&e),
            json!({
                "id": 1,
                "type": "application_credentials/create",
                "domain": "spotify",
                "client_id": "def",
                "client_secret": "s3cret-two",
                "auth_domain": "spotify_custom"
            })
        );
    }

    #[tokio::test]
    async fn create_application_credential_does_not_leak_the_secret_in_errors() {
        let e = failing("No application_credentials platform for nope").await;
        let out = e
            .call(
                "create_application_credential",
                json!({"domain": "nope", "client_id": "a", "client_secret": "s3cret"}),
            )
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("No application_credentials platform"));
        assert!(!out.text.contains("s3cret"));
    }

    #[tokio::test]
    async fn delete_application_credential_sends_application_credentials_id() {
        let e = replying(Value::Null).await;
        let out = e
            .call(
                "delete_application_credential",
                json!({"credential_id": "google.abc"}),
            )
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "application_credentials/delete", "application_credentials_id": "google.abc"})
        );
        assert_eq!(
            parsed(&out),
            json!({"credential_id": "google.abc", "deleted": true})
        );
    }

    #[tokio::test]
    async fn delete_application_credential_surfaces_an_in_use_refusal() {
        let e = failing("Cannot delete credential in use by integration google").await;
        let out = e
            .call(
                "delete_application_credential",
                json!({"credential_id": "google.abc"}),
            )
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("in use"));
    }
}

mod diagnostics {
    use super::*;

    #[tokio::test]
    async fn list_diagnostics_handlers_flattens_the_handler_flags() {
        let e = replying(json!([
            {"domain": "hue", "handlers": {"config_entry": true, "device": true}},
            {"domain": "met", "handlers": {"config_entry": true, "device": false}}
        ]))
        .await;
        let out = e.call("list_diagnostics_handlers", json!({})).await;
        assert_eq!(sent(&e), json!({"id": 1, "type": "diagnostics/list"}));
        assert_eq!(
            parsed(&out),
            json!({
                "count": 2,
                "integrations": [
                    {"domain": "hue", "config_entry": true, "device": true},
                    {"domain": "met", "config_entry": true, "device": false}
                ]
            })
        );
    }

    #[tokio::test]
    async fn list_diagnostics_handlers_defaults_missing_handlers_to_false() {
        let e = replying(json!([{"domain": "a"}, {"domain": "b", "handlers": null}])).await;
        let out = e.call("list_diagnostics_handlers", json!({})).await;
        assert_eq!(
            parsed(&out)["integrations"],
            json!([
                {"domain": "a", "config_entry": false, "device": false},
                {"domain": "b", "config_entry": false, "device": false}
            ])
        );
    }

    #[tokio::test]
    async fn list_diagnostics_handlers_checks_a_single_domain_with_diagnostics_get() {
        let e =
            replying(json!({"domain": "met", "handlers": {"config_entry": true, "device": false}}))
                .await;
        let out = e
            .call("list_diagnostics_handlers", json!({"domain": "met"}))
            .await;
        assert_eq!(
            sent(&e),
            json!({"id": 1, "type": "diagnostics/get", "domain": "met"})
        );
        assert_eq!(
            parsed(&out),
            json!({"domain": "met", "config_entry": true, "device": false})
        );
    }

    #[tokio::test]
    async fn list_diagnostics_handlers_surfaces_an_unsupported_domain() {
        let e = failing("Domain not supported").await;
        let out = e
            .call("list_diagnostics_handlers", json!({"domain": "sun"}))
            .await;
        assert!(out.is_error);
        assert!(out.text.contains("Domain not supported"));
    }

    #[tokio::test]
    async fn get_diagnostics_downloads_a_config_entrys_diagnostics() {
        let file = json!({
            "home_assistant": {"version": "2026.11.3"},
            "custom_components": {},
            "integration_manifest": {"domain": "met"},
            "setup_times": {},
            "data": {"entry": {"title": "Home"}},
            "issues": []
        });
        let e = rest(vec![ok(file.clone())]).await;
        let out = e.call("get_diagnostics", json!({"entry_id": "e1"})).await;
        assert_eq!(
            e.calls().await,
            vec!["GET /api/diagnostics/config_entry/e1"]
        );
        assert_eq!(parsed(&out), file);
    }

    #[tokio::test]
    async fn get_diagnostics_downloads_a_devices_diagnostics_and_encodes_both_ids() {
        let e = rest(vec![ok(json!({"data": {}}))]).await;
        e.call(
            "get_diagnostics",
            json!({"entry_id": "e 1", "device_id": "d/1"}),
        )
        .await;
        assert_eq!(
            e.requests().await[0].url.path(),
            "/api/diagnostics/config_entry/e%201/device/d%2F1"
        );
    }

    #[tokio::test]
    async fn get_diagnostics_ignores_an_empty_device_id() {
        let e = rest(vec![ok(json!({}))]).await;
        e.call(
            "get_diagnostics",
            json!({"entry_id": "e1", "device_id": ""}),
        )
        .await;
        assert_eq!(
            e.requests().await[0].url.path(),
            "/api/diagnostics/config_entry/e1"
        );
    }

    #[tokio::test]
    async fn get_diagnostics_surfaces_a_404_for_integrations_without_diagnostics() {
        let e = rest(vec![status(404, "")]).await;
        let out = e.call("get_diagnostics", json!({"entry_id": "e1"})).await;
        assert!(out.is_error);
        assert!(out.text.contains("404"));
    }
}
