mod common;

use common::{Env, WsMock};
use futures_util::{SinkExt, StreamExt};
use homeassistant_mcp::hass::rest::HassClient;
use homeassistant_mcp::hass::ws::HassWsClient;
use homeassistant_mcp::registry::{Ctx, Registry};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;
use wiremock::MockServer;

type WsReply = Result<Value, (Option<String>, String)>;
type Replies = Arc<Mutex<HashMap<String, VecDeque<WsReply>>>>;

fn result(v: Value) -> WsReply {
    Ok(v)
}

fn failure(code: Option<&str>, message: &str) -> WsReply {
    Err((code.map(str::to_string), message.to_string()))
}

async fn env_routed(register: fn(&mut Registry), script: Vec<(&str, WsReply)>) -> Env {
    let replies: Replies = Arc::new(Mutex::new(HashMap::new()));
    for (ty, reply) in script {
        replies
            .lock()
            .unwrap()
            .entry(ty.to_string())
            .or_default()
            .push_back(reply);
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/api/websocket", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(Vec::new()));
    let log = received.clone();
    tokio::spawn(async move {
        loop {
            let Ok((socket, _)) = listener.accept().await else {
                return;
            };
            let Ok(mut ws) = tokio_tungstenite::accept_async(socket).await else {
                continue;
            };
            let _ = ws
                .send(Message::text(json!({"type": "auth_required"}).to_string()))
                .await;
            let _ = ws.next().await;
            let _ = ws
                .send(Message::text(json!({"type": "auth_ok"}).to_string()))
                .await;
            let Some(Ok(Message::Text(t))) = ws.next().await else {
                continue;
            };
            let Ok(cmd) = serde_json::from_str::<Value>(t.as_str()) else {
                continue;
            };
            log.lock().unwrap().push(cmd.clone());
            let ty = cmd["type"].as_str().unwrap_or("").to_string();
            let reply = {
                let mut map = replies.lock().unwrap();
                match map.get_mut(&ty) {
                    Some(q) if q.len() > 1 => q.pop_front(),
                    Some(q) => q.front().cloned(),
                    None => None,
                }
            };
            let out = match reply {
                Some(Ok(v)) => {
                    json!({"id": cmd["id"], "type": "result", "success": true, "result": v})
                }
                Some(Err((code, message))) => {
                    json!({"id": cmd["id"], "type": "result", "success": false, "error": {"code": code, "message": message}})
                }
                None => {
                    json!({"id": cmd["id"], "type": "result", "success": false, "error": {"code": "unknown_command", "message": "Unknown command."}})
                }
            };
            let _ = ws.send(Message::text(out.to_string())).await;
        }
    });
    let server = MockServer::start().await;
    let ctx = Ctx::new(
        HassClient::new(&server.uri(), "test-token"),
        HassWsClient::new(&url, "test-token"),
    );
    let mut registry = Registry::new(ctx);
    register(&mut registry);
    Env {
        server,
        registry,
        ws: Some(WsMock { url, received }),
    }
}

fn sent(e: &Env) -> Vec<Value> {
    e.ws_received()
        .into_iter()
        .map(|mut v| {
            v.as_object_mut().unwrap().remove("id");
            v
        })
        .collect()
}

use homeassistant_mcp::tools::backup::register;

fn older() -> Value {
    json!({
        "backup_id": "b1",
        "name": "Automatic backup 2026.11.2",
        "date": "2026-11-20T04:45:00+00:00",
        "homeassistant_version": "2026.11.2",
        "homeassistant_included": true,
        "database_included": true,
        "folders": [],
        "addons": [],
        "extra_metadata": {"instance_id": "abc", "with_automatic_settings": true},
        "agents": {"backup.local": {"protected": false, "size": 1000}},
        "failed_addons": [],
        "failed_agent_ids": [],
        "failed_folders": [],
        "with_automatic_settings": true,
    })
}

fn newer() -> Value {
    json!({
        "backup_id": "b2",
        "name": "Before upgrade",
        "date": "2026-11-27T10:00:00+00:00",
        "homeassistant_version": "2026.11.3",
        "homeassistant_included": true,
        "database_included": false,
        "folders": ["ssl"],
        "addons": [
            {"name": "Mosquitto", "slug": "core_mosquitto", "version": "6.5.0"},
            {"name": "File editor", "slug": "core_configurator", "version": "5.8.0"},
        ],
        "extra_metadata": {},
        "agents": {
            "backup.local": {"protected": true, "size": 2000},
            "cloud.cloud": {"protected": true, "size": 2000},
        },
        "failed_addons": [],
        "failed_agent_ids": ["nas.nas"],
        "failed_folders": [],
        "with_automatic_settings": false,
    })
}

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

#[tokio::test]
async fn registers_every_tool() {
    let e = env_routed(register, vec![]).await;
    let mut names = e.registry.names();
    names.sort();
    assert_eq!(
        names,
        vec![
            "check_backup_password",
            "create_backup",
            "create_backup_with_automatic_settings",
            "delete_backup",
            "get_backup",
            "get_backup_config",
            "get_supervisor_update_options",
            "list_backup_agents",
            "list_backups",
            "restore_backup",
            "set_supervisor_update_options",
            "update_backup_config",
        ]
    );
}

#[tokio::test]
async fn list_backups_sorts_newest_first_and_trims_each_backup() {
    let e = env_routed(
        register,
        vec![(
            "backup/info",
            result(json!({
                "agent_errors": {"nas.nas": "unreachable"},
                "agent_error_translations": {},
                "backups": [older(), newer()],
                "last_attempted_automatic_backup": "2026-11-20T04:45:00+00:00",
                "last_completed_automatic_backup": "2026-11-20T04:50:00+00:00",
                "last_action_event": {"manager_state": "idle"},
                "next_automatic_backup": "2026-11-28T04:45:00+00:00",
                "next_automatic_backup_additional": false,
                "state": "idle",
            })),
        )],
    )
    .await;
    let out = e.call("list_backups", json!({})).await;
    assert_eq!(sent(&e), vec![json!({"type": "backup/info"})]);
    let p = parsed(&out.text);
    assert_eq!(p["count"], 2);
    assert_eq!(p["state"], "idle");
    assert_eq!(p["agent_errors"], json!({"nas.nas": "unreachable"}));
    assert_eq!(p["next_automatic_backup"], "2026-11-28T04:45:00+00:00");
    let ids: Vec<&str> = p["backups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["backup_id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["b2", "b1"]);
    assert_eq!(
        p["backups"][0],
        json!({
            "backup_id": "b2",
            "name": "Before upgrade",
            "date": "2026-11-27T10:00:00+00:00",
            "homeassistant_version": "2026.11.3",
            "homeassistant_included": true,
            "database_included": false,
            "folders": ["ssl"],
            "addons": ["core_mosquitto", "core_configurator"],
            "agents": newer()["agents"],
            "with_automatic_settings": false,
            "failed_agent_ids": ["nas.nas"],
        })
    );
    assert!(p["backups"][1].get("failed_agent_ids").is_none());
    assert!(p["backups"][1].get("extra_metadata").is_none());
}

#[tokio::test]
async fn list_backups_omits_agent_errors_when_there_are_none() {
    let e = env_routed(
        register,
        vec![(
            "backup/info",
            result(json!({"agent_errors": {}, "backups": [], "state": "idle"})),
        )],
    )
    .await;
    let p = parsed(&e.call("list_backups", json!({})).await.text);
    assert!(p.get("agent_errors").is_none());
    assert_eq!(p["count"], 0);
    assert_eq!(p["last_action_event"], Value::Null);
}

#[tokio::test]
async fn get_backup_returns_the_backup_from_backup_details() {
    let e = env_routed(
        register,
        vec![(
            "backup/details",
            result(json!({"agent_errors": {}, "backup": newer()})),
        )],
    )
    .await;
    let out = e.call("get_backup", json!({"backup_id": "b2"})).await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "backup/details", "backup_id": "b2"})]
    );
    assert_eq!(parsed(&out.text), json!({"backup": newer()}));
}

#[tokio::test]
async fn get_backup_includes_agent_errors_when_present() {
    let e = env_routed(
        register,
        vec![(
            "backup/details",
            result(json!({"agent_errors": {"nas.nas": "timeout"}, "backup": older()})),
        )],
    )
    .await;
    let p = parsed(&e.call("get_backup", json!({"backup_id": "b1"})).await.text);
    assert_eq!(p["agent_errors"], json!({"nas.nas": "timeout"}));
}

#[tokio::test]
async fn get_backup_errors_when_no_location_has_the_backup() {
    let e = env_routed(
        register,
        vec![(
            "backup/details",
            result(json!({"agent_errors": {"nas.nas": "timeout"}, "backup": null})),
        )],
    )
    .await;
    let out = e.call("get_backup", json!({"backup_id": "nope"})).await;
    assert!(out.is_error);
    assert!(out.text.contains("nope"));
    assert!(out.text.contains("nas.nas: timeout"));
}

#[tokio::test]
async fn list_backup_agents_wraps_the_agents() {
    let agents = json!([{"agent_id": "backup.local", "name": "local"}]);
    let e = env_routed(
        register,
        vec![("backup/agents/info", result(json!({"agents": agents})))],
    )
    .await;
    let out = e.call("list_backup_agents", json!({})).await;
    assert_eq!(sent(&e), vec![json!({"type": "backup/agents/info"})]);
    assert_eq!(parsed(&out.text), json!({"count": 1, "agents": agents}));
}

#[tokio::test]
async fn get_backup_config_never_returns_the_stored_password() {
    let e = env_routed(
        register,
        vec![(
            "backup/config/info",
            result(json!({
                "config": {
                    "agents": {},
                    "create_backup": {
                        "agent_ids": ["backup.local"],
                        "include_database": true,
                        "name": null,
                        "password": "hunter2",
                    },
                    "retention": {"copies": 3, "days": null},
                    "schedule": {"days": [], "recurrence": "daily", "time": "04:45:00"},
                    "next_automatic_backup": "2026-11-28T04:45:00+00:00",
                }
            })),
        )],
    )
    .await;
    let out = e.call("get_backup_config", json!({})).await;
    assert_eq!(sent(&e), vec![json!({"type": "backup/config/info"})]);
    assert!(!out.text.contains("hunter2"));
    let p = parsed(&out.text);
    assert_eq!(
        p["config"]["create_backup"],
        json!({
            "agent_ids": ["backup.local"],
            "include_database": true,
            "name": null,
            "password_set": true,
        })
    );
    assert_eq!(p["config"]["schedule"]["recurrence"], "daily");
    assert_eq!(p["config"]["retention"], json!({"copies": 3, "days": null}));
}

#[tokio::test]
async fn get_backup_config_reports_password_set_false_when_none_is_stored() {
    let e = env_routed(
        register,
        vec![(
            "backup/config/info",
            result(json!({"config": {"create_backup": {"agent_ids": [], "password": null}}})),
        )],
    )
    .await;
    let p = parsed(&e.call("get_backup_config", json!({})).await.text);
    assert_eq!(p["config"]["create_backup"]["password_set"], false);
    assert!(p["config"]["create_backup"].get("password").is_none());
}

#[tokio::test]
async fn update_backup_config_sends_only_the_provided_blocks() {
    let e = env_routed(
        register,
        vec![("backup/config/update", result(Value::Null))],
    )
    .await;
    let schedule = json!({"recurrence": "custom_days", "days": ["mon", "thu"], "time": "03:30"});
    let retention = json!({"copies": 5, "days": null});
    let out = e
        .call(
            "update_backup_config",
            json!({"schedule": schedule, "retention": retention}),
        )
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "backup/config/update", "schedule": schedule, "retention": retention})]
    );
    assert_eq!(
        parsed(&out.text),
        json!({"updated": ["schedule", "retention"]})
    );
}

#[tokio::test]
async fn update_backup_config_forwards_create_backup_agents_and_the_configured_flag() {
    let e = env_routed(
        register,
        vec![("backup/config/update", result(Value::Null))],
    )
    .await;
    let body = json!({
        "create_backup": {"agent_ids": ["backup.local"], "password": "secret"},
        "agents": {"backup.local": {"protected": true, "retention": null}},
        "automatic_backups_configured": true,
    });
    let out = e.call("update_backup_config", body.clone()).await;
    let mut expected = body;
    expected["type"] = json!("backup/config/update");
    assert_eq!(sent(&e), vec![expected]);
    assert!(!out.text.contains("secret"));
    assert_eq!(
        parsed(&out.text)["updated"],
        json!(["create_backup", "agents", "automatic_backups_configured"])
    );
}

#[tokio::test]
async fn update_backup_config_requires_at_least_one_setting() {
    let e = env_routed(register, vec![]).await;
    let out = e.call("update_backup_config", json!({})).await;
    assert!(sent(&e).is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("at least one"));
}

#[tokio::test]
async fn create_backup_sends_only_agent_ids_by_default_and_returns_the_job_id() {
    let e = env_routed(
        register,
        vec![("backup/generate", result(json!({"backup_job_id": "job1"})))],
    )
    .await;
    let out = e
        .call("create_backup", json!({"agent_ids": ["backup.local"]}))
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "backup/generate", "agent_ids": ["backup.local"]})]
    );
    let p = parsed(&out.text);
    assert_eq!(p["backup_job_id"], "job1");
    assert!(p["note"].as_str().unwrap().contains("list_backups"));
}

#[tokio::test]
async fn create_backup_forwards_every_option() {
    let e = env_routed(
        register,
        vec![("backup/generate", result(json!({"backup_job_id": "job2"})))],
    )
    .await;
    let args = json!({
        "agent_ids": ["backup.local", "cloud.cloud"],
        "name": "Before upgrade",
        "password": "pw",
        "include_homeassistant": true,
        "include_database": false,
        "include_folders": ["ssl", "media"],
        "include_addons": ["core_mosquitto"],
    });
    e.call("create_backup", args.clone()).await;
    let mut expected = args;
    expected["type"] = json!("backup/generate");
    assert_eq!(sent(&e), vec![expected]);
}

#[tokio::test]
async fn create_backup_rejects_include_all_addons_together_with_include_addons() {
    let e = env_routed(register, vec![]).await;
    let out = e
        .call(
            "create_backup",
            json!({
                "agent_ids": ["backup.local"],
                "include_all_addons": true,
                "include_addons": ["core_mosquitto"],
            }),
        )
        .await;
    assert!(sent(&e).is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("include_all_addons"));
}

#[tokio::test]
async fn create_backup_with_automatic_settings_sends_no_payload() {
    let e = env_routed(
        register,
        vec![(
            "backup/generate_with_automatic_settings",
            result(json!({"backup_job_id": "job3"})),
        )],
    )
    .await;
    let out = e
        .call("create_backup_with_automatic_settings", json!({}))
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "backup/generate_with_automatic_settings"})]
    );
    assert_eq!(parsed(&out.text)["backup_job_id"], "job3");
}

#[tokio::test]
async fn delete_backup_reports_success_when_no_location_failed() {
    let e = env_routed(
        register,
        vec![(
            "backup/delete",
            result(json!({"agent_errors": {}, "agent_error_translations": {}})),
        )],
    )
    .await;
    let out = e.call("delete_backup", json!({"backup_id": "b1"})).await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "backup/delete", "backup_id": "b1"})]
    );
    assert_eq!(
        parsed(&out.text),
        json!({"backup_id": "b1", "deleted": true, "agent_errors": {}})
    );
}

#[tokio::test]
async fn delete_backup_reports_failing_locations() {
    let e = env_routed(
        register,
        vec![(
            "backup/delete",
            result(json!({"agent_errors": {"nas.nas": "denied"}})),
        )],
    )
    .await;
    let p = parsed(
        &e.call("delete_backup", json!({"backup_id": "b1"}))
            .await
            .text,
    );
    assert_eq!(
        p,
        json!({"backup_id": "b1", "deleted": false, "agent_errors": {"nas.nas": "denied"}})
    );
}

#[tokio::test]
async fn restore_backup_sends_the_required_fields_and_warns_about_the_restart() {
    let e = env_routed(register, vec![("backup/restore", result(Value::Null))]).await;
    let out = e
        .call(
            "restore_backup",
            json!({"backup_id": "b1", "agent_id": "backup.local"}),
        )
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "backup/restore", "backup_id": "b1", "agent_id": "backup.local"})]
    );
    let p = parsed(&out.text);
    assert_eq!(p["backup_id"], "b1");
    assert_eq!(p["agent_id"], "backup.local");
    assert_eq!(p["restore"], "started");
    assert!(p["note"].as_str().unwrap().contains("restarting"));
}

#[tokio::test]
async fn restore_backup_forwards_the_optional_restore_selection() {
    let e = env_routed(register, vec![("backup/restore", result(Value::Null))]).await;
    let args = json!({
        "backup_id": "b2",
        "agent_id": "cloud.cloud",
        "password": "pw",
        "restore_homeassistant": true,
        "restore_database": false,
        "restore_folders": ["ssl"],
        "restore_addons": ["core_mosquitto"],
    });
    e.call("restore_backup", args.clone()).await;
    let mut expected = args;
    expected["type"] = json!("backup/restore");
    assert_eq!(sent(&e), vec![expected]);
}

#[tokio::test]
async fn restore_backup_surfaces_a_wrong_password_as_an_error() {
    let e = env_routed(
        register,
        vec![(
            "backup/restore",
            failure(Some("password_incorrect"), "Incorrect password"),
        )],
    )
    .await;
    let out = e
        .call(
            "restore_backup",
            json!({"backup_id": "b1", "agent_id": "backup.local"}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("Incorrect password"));
}

fn check_args() -> Value {
    json!({"backup_id": "b1", "agent_id": "backup.local", "password": "pw"})
}

#[tokio::test]
async fn check_backup_password_returns_can_decrypt_true_on_success() {
    let e = env_routed(
        register,
        vec![("backup/can_decrypt_on_download", result(Value::Null))],
    )
    .await;
    let out = e.call("check_backup_password", check_args()).await;
    let mut expected = check_args();
    expected["type"] = json!("backup/can_decrypt_on_download");
    assert_eq!(sent(&e), vec![expected]);
    assert_eq!(
        parsed(&out.text),
        json!({"backup_id": "b1", "agent_id": "backup.local", "can_decrypt": true})
    );
    assert!(!out.text.contains("pw"));
}

#[tokio::test]
async fn check_backup_password_returns_can_decrypt_false_for_a_wrong_password() {
    let e = env_routed(
        register,
        vec![(
            "backup/can_decrypt_on_download",
            failure(Some("password_incorrect"), "Incorrect password"),
        )],
    )
    .await;
    let out = e.call("check_backup_password", check_args()).await;
    assert!(!out.is_error);
    assert_eq!(parsed(&out.text)["can_decrypt"], false);
}

#[tokio::test]
async fn check_backup_password_propagates_other_errors() {
    let e = env_routed(
        register,
        vec![(
            "backup/can_decrypt_on_download",
            failure(
                Some("decrypt_not_supported"),
                "Decrypt on download not supported",
            ),
        )],
    )
    .await;
    let out = e.call("check_backup_password", check_args()).await;
    assert!(out.is_error);
    assert!(out.text.contains("not supported"));
}

#[tokio::test]
async fn get_supervisor_update_options_returns_the_options() {
    let options = json!({
        "add_on_backup_before_update": false,
        "add_on_backup_retain_copies": 1,
        "core_backup_before_update": false,
    });
    let e = env_routed(
        register,
        vec![("hassio/update/config/info", result(options.clone()))],
    )
    .await;
    let out = e.call("get_supervisor_update_options", json!({})).await;
    assert_eq!(sent(&e), vec![json!({"type": "hassio/update/config/info"})]);
    assert_eq!(parsed(&out.text), options);
}

#[tokio::test]
async fn set_supervisor_update_options_sends_only_the_given_fields() {
    let e = env_routed(
        register,
        vec![("hassio/update/config/update", result(Value::Null))],
    )
    .await;
    let out = e
        .call(
            "set_supervisor_update_options",
            json!({"core_backup_before_update": true, "add_on_backup_retain_copies": 3}),
        )
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({
            "type": "hassio/update/config/update",
            "core_backup_before_update": true,
            "add_on_backup_retain_copies": 3,
        })]
    );
    assert_eq!(
        parsed(&out.text),
        json!({"updated": {"add_on_backup_retain_copies": 3, "core_backup_before_update": true}})
    );
}

#[tokio::test]
async fn set_supervisor_update_options_keeps_an_explicit_false() {
    let e = env_routed(
        register,
        vec![("hassio/update/config/update", result(Value::Null))],
    )
    .await;
    e.call(
        "set_supervisor_update_options",
        json!({"add_on_backup_before_update": false}),
    )
    .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "hassio/update/config/update", "add_on_backup_before_update": false})]
    );
}

#[tokio::test]
async fn set_supervisor_update_options_requires_at_least_one_option() {
    let e = env_routed(register, vec![]).await;
    let out = e.call("set_supervisor_update_options", json!({})).await;
    assert!(sent(&e).is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("at least one"));
}

#[tokio::test]
async fn propagates_websocket_errors_as_error_results() {
    let e = env_routed(
        register,
        vec![
            (
                "backup/generate",
                failure(None, "Backup manager busy: create_backup"),
            ),
            (
                "backup/info",
                failure(None, "Backup manager busy: create_backup"),
            ),
        ],
    )
    .await;
    let out = e
        .call("create_backup", json!({"agent_ids": ["backup.local"]}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("busy"));
    assert!(e.call("list_backups", json!({})).await.is_error);
}
