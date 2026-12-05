mod common;

use common::{ok, status, Env, WsMock};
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

use homeassistant_mcp::tools::scripts::register;

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

fn script_config() -> Value {
    json!({
        "alias": "Goodnight",
        "sequence": [{"action": "light.turn_off", "target": {"area_id": "living_room"}}],
        "mode": "single",
    })
}

fn not_found() -> WsReply {
    failure(Some("not_found"), "Entity not found")
}

#[tokio::test]
async fn registers_script_scene_and_blueprint_tools() {
    let e = env_routed(register, vec![]).await;
    assert_eq!(
        e.registry.names(),
        vec![
            "get_script_config",
            "upsert_script",
            "delete_script",
            "get_scene_config",
            "upsert_scene",
            "delete_scene",
            "list_blueprints",
            "import_blueprint",
            "save_blueprint",
            "delete_blueprint",
            "substitute_blueprint",
        ]
    );
}

#[tokio::test]
async fn get_script_config_reads_a_raw_key_without_any_lookup() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(script_config())]).await;
    let out = e
        .call("get_script_config", json!({"script": "goodnight"}))
        .await;
    assert!(sent(&e).is_empty());
    assert_eq!(
        e.calls().await,
        vec!["GET /api/config/script/config/goodnight"]
    );
    assert_eq!(parsed(&out.text), script_config());
}

#[tokio::test]
async fn get_script_config_resolves_an_entity_id_through_the_registry_unique_id() {
    let e = env_routed(
        register,
        vec![(
            "config/entity_registry/get",
            result(json!({"entity_id": "script.renamed", "unique_id": "goodnight"})),
        )],
    )
    .await;
    e.script(vec![ok(script_config())]).await;
    let out = e
        .call("get_script_config", json!({"script": "script.renamed"}))
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "config/entity_registry/get", "entity_id": "script.renamed"})]
    );
    assert_eq!(
        e.calls().await,
        vec!["GET /api/config/script/config/goodnight"]
    );
    assert_eq!(parsed(&out.text), script_config());
}

#[tokio::test]
async fn falls_back_to_the_object_id_when_the_entity_is_not_in_the_registry() {
    let e = env_routed(register, vec![("config/entity_registry/get", not_found())]).await;
    e.script(vec![ok(script_config())]).await;
    e.call("get_script_config", json!({"script": "script.goodnight"}))
        .await;
    assert_eq!(
        e.calls().await,
        vec!["GET /api/config/script/config/goodnight"]
    );
}

#[tokio::test]
async fn falls_back_to_the_object_id_when_the_registry_entry_has_no_unique_id() {
    let e = env_routed(
        register,
        vec![(
            "config/entity_registry/get",
            result(json!({"entity_id": "script.goodnight"})),
        )],
    )
    .await;
    e.script(vec![ok(script_config())]).await;
    e.call("get_script_config", json!({"script": "script.goodnight"}))
        .await;
    assert_eq!(
        e.calls().await,
        vec!["GET /api/config/script/config/goodnight"]
    );
}

#[tokio::test]
async fn surfaces_other_registry_errors_instead_of_guessing_a_key() {
    let e = env_routed(
        register,
        vec![(
            "config/entity_registry/get",
            failure(None, "Home Assistant authentication failed"),
        )],
    )
    .await;
    let out = e
        .call("delete_script", json!({"script": "script.goodnight"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("authentication failed"));
    assert!(e.calls().await.is_empty());
}

#[tokio::test]
async fn upsert_script_creates_a_script_under_a_new_key() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e
        .call(
            "upsert_script",
            json!({"script": "goodnight", "config": script_config()}),
        )
        .await;
    assert!(sent(&e).is_empty());
    assert_eq!(
        e.calls().await,
        vec!["POST /api/config/script/config/goodnight"]
    );
    assert_eq!(e.body(0).await, script_config());
    assert_eq!(
        e.requests().await[0].body,
        serde_json::to_vec(&script_config()).unwrap()
    );
    assert_eq!(
        parsed(&out.text),
        json!({"key": "goodnight", "result": {"result": "ok"}})
    );
}

#[tokio::test]
async fn upsert_script_replaces_an_existing_script_by_entity_id() {
    let e = env_routed(
        register,
        vec![(
            "config/entity_registry/get",
            result(json!({"unique_id": "goodnight"})),
        )],
    )
    .await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e
        .call(
            "upsert_script",
            json!({"script": "script.goodnight", "config": script_config()}),
        )
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "config/entity_registry/get", "entity_id": "script.goodnight"})]
    );
    assert_eq!(
        e.calls().await,
        vec!["POST /api/config/script/config/goodnight"]
    );
    assert_eq!(e.body(0).await, script_config());
    assert_eq!(parsed(&out.text)["key"], "goodnight");
}

#[tokio::test]
async fn upsert_script_creates_a_script_from_an_entity_id_that_does_not_exist_yet() {
    let e = env_routed(register, vec![("config/entity_registry/get", not_found())]).await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e
        .call(
            "upsert_script",
            json!({"script": "script.brand_new", "config": script_config()}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        vec!["POST /api/config/script/config/brand_new"]
    );
    assert_eq!(parsed(&out.text)["key"], "brand_new");
}

#[tokio::test]
async fn delete_script_deletes_by_key() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e
        .call("delete_script", json!({"script": "goodnight"}))
        .await;
    assert_eq!(
        e.calls().await,
        vec!["DELETE /api/config/script/config/goodnight"]
    );
    assert_eq!(parsed(&out.text), json!({"result": "ok"}));
}

#[tokio::test]
async fn delete_script_resolves_an_entity_id_first() {
    let e = env_routed(
        register,
        vec![(
            "config/entity_registry/get",
            result(json!({"unique_id": "goodnight"})),
        )],
    )
    .await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    e.call("delete_script", json!({"script": "script.late_night"}))
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "config/entity_registry/get", "entity_id": "script.late_night"})]
    );
    assert_eq!(
        e.calls().await,
        vec!["DELETE /api/config/script/config/goodnight"]
    );
}

#[tokio::test]
async fn encodes_the_key_in_the_config_path() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("get_script_config", json!({"script": "my key/1"}))
        .await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/api/config/script/config/my%20key%2F1"
    );
}

#[tokio::test]
async fn returns_an_error_when_the_script_is_missing() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![status(404, "{\"message\":\"Resource not found\"}")])
        .await;
    let out = e.call("get_script_config", json!({"script": "nope"})).await;
    assert!(out.is_error);
    assert!(out.text.contains("404"));
    assert!(out.text.contains("Resource not found"));
}

#[tokio::test]
async fn returns_an_error_when_validation_rejects_the_script() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![status(
        400,
        "{\"message\": \"Message malformed: required key not provided @ sequence\"}",
    )])
    .await;
    let out = e
        .call(
            "upsert_script",
            json!({"script": "broken", "config": {"alias": "X"}}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("400"));
    assert!(out.text.contains("required key not provided"));
}

fn scene_config() -> Value {
    json!({
        "id": "1700000000000",
        "name": "Movie",
        "entities": {"light.tv": {"state": "on", "brightness": 40}, "switch.lamp": "off"},
    })
}

#[tokio::test]
async fn get_scene_config_resolves_an_entity_id_via_its_id_attribute() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![
        ok(json!({"entity_id": "scene.movie", "state": "scening", "attributes": {"id": "1700000000000"}})),
        ok(scene_config()),
    ])
    .await;
    let out = e
        .call("get_scene_config", json!({"scene": "scene.movie"}))
        .await;
    assert_eq!(
        e.calls().await,
        vec![
            "GET /api/states/scene.movie",
            "GET /api/config/scene/config/1700000000000",
        ]
    );
    assert_eq!(parsed(&out.text), scene_config());
}

#[tokio::test]
async fn get_scene_config_accepts_a_raw_id_without_a_states_call() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(scene_config())]).await;
    let out = e
        .call("get_scene_config", json!({"scene": "1700000000000"}))
        .await;
    assert_eq!(
        e.calls().await,
        vec!["GET /api/config/scene/config/1700000000000"]
    );
    assert_eq!(parsed(&out.text), scene_config());
}

#[tokio::test]
async fn upsert_scene_replaces_an_existing_scene_by_entity_id() {
    let next = json!({"name": "Movie v2", "entities": {"light.tv": "off"}});
    let e = env_routed(register, vec![]).await;
    e.script(vec![
        ok(json!({"entity_id": "scene.movie", "state": "scening", "attributes": {"id": "123"}})),
        ok(json!({"result": "ok"})),
    ])
    .await;
    let out = e
        .call(
            "upsert_scene",
            json!({"scene": "scene.movie", "config": next}),
        )
        .await;
    assert_eq!(
        e.calls().await,
        vec![
            "GET /api/states/scene.movie",
            "POST /api/config/scene/config/123"
        ]
    );
    assert_eq!(e.body(1).await, next);
    assert_eq!(
        parsed(&out.text),
        json!({"id": "123", "created": false, "result": {"result": "ok"}})
    );
}

#[tokio::test]
async fn upsert_scene_generates_an_id_when_creating() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e
        .call(
            "upsert_scene",
            json!({"config": {"name": "New", "entities": {"light.tv": "on"}}}),
        )
        .await;
    let p = parsed(&out.text);
    assert_eq!(p["created"], true);
    let id = p["id"].as_str().unwrap();
    assert!(!id.is_empty() && id.chars().all(|c| c.is_ascii_digit()));
    assert_eq!(
        e.calls().await,
        vec![format!("POST /api/config/scene/config/{id}")]
    );
}

#[tokio::test]
async fn upsert_scene_treats_an_empty_scene_as_a_creation() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e
        .call("upsert_scene", json!({"config": {}, "scene": ""}))
        .await;
    assert_eq!(parsed(&out.text)["created"], true);
}

#[tokio::test]
async fn delete_scene_deletes_by_raw_id() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(json!({"result": "ok"}))]).await;
    let out = e.call("delete_scene", json!({"scene": "123"})).await;
    assert_eq!(e.calls().await, vec!["DELETE /api/config/scene/config/123"]);
    assert_eq!(parsed(&out.text), json!({"result": "ok"}));
}

#[tokio::test]
async fn delete_scene_resolves_an_entity_id_first() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![
        ok(json!({"entity_id": "scene.movie", "attributes": {"id": "9"}})),
        ok(json!({"result": "ok"})),
    ])
    .await;
    e.call("delete_scene", json!({"scene": "scene.movie"}))
        .await;
    assert_eq!(
        e.calls().await,
        vec![
            "GET /api/states/scene.movie",
            "DELETE /api/config/scene/config/9"
        ]
    );
}

#[tokio::test]
async fn errors_when_the_scene_has_no_id_attribute() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(
        json!({"entity_id": "scene.yaml_only", "state": "scening", "attributes": {}}),
    )])
    .await;
    let out = e
        .call("get_scene_config", json!({"scene": "scene.yaml_only"}))
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("scenes.yaml"));
    assert_eq!(e.calls().await.len(), 1);
}

#[tokio::test]
async fn encodes_ids_in_the_config_path() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![ok(json!({}))]).await;
    e.call("get_scene_config", json!({"scene": "my id/1"}))
        .await;
    assert_eq!(
        e.requests().await[0].url.path(),
        "/api/config/scene/config/my%20id%2F1"
    );
}

#[tokio::test]
async fn returns_an_error_when_the_config_api_rejects() {
    let e = env_routed(register, vec![]).await;
    e.script(vec![status(
        400,
        "{\"message\": \"Message malformed: required key not provided @ name\"}",
    )])
    .await;
    let out = e
        .call(
            "upsert_scene",
            json!({"scene": "123", "config": {"entities": {}}}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("400"));
    assert!(out.text.contains("Message malformed"));
}

#[tokio::test]
async fn list_blueprints_sends_the_domain_and_passes_the_result_through() {
    let res = json!({
        "homeassistant/motion_light.yaml": {"metadata": {"name": "Motion-activated Light", "domain": "automation"}},
        "broken.yaml": {"error": "Failed to load blueprint"},
    });
    let e = env_routed(register, vec![("blueprint/list", result(res.clone()))]).await;
    let out = e
        .call("list_blueprints", json!({"domain": "automation"}))
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "blueprint/list", "domain": "automation"})]
    );
    assert_eq!(parsed(&out.text), res);
}

#[tokio::test]
async fn import_blueprint_sends_the_url_and_returns_the_full_import_result() {
    let res = json!({
        "suggested_filename": "homeassistant/motion_light",
        "raw_data": "blueprint:\n  name: Motion\n  domain: automation\n",
        "blueprint": {"metadata": {"name": "Motion", "domain": "automation"}},
        "validation_errors": null,
        "exists": false,
    });
    let e = env_routed(register, vec![("blueprint/import", result(res.clone()))]).await;
    let url = "https://github.com/home-assistant/core/blob/dev/motion_light.yaml";
    let out = e.call("import_blueprint", json!({"url": url})).await;
    assert_eq!(
        sent(&e),
        vec![json!({"type": "blueprint/import", "url": url})]
    );
    assert_eq!(parsed(&out.text), res);
}

#[tokio::test]
async fn save_blueprint_sends_only_the_required_fields_by_default() {
    let e = env_routed(
        register,
        vec![(
            "blueprint/save",
            result(json!({"overrides_existing": false})),
        )],
    )
    .await;
    let out = e
        .call(
            "save_blueprint",
            json!({
                "domain": "automation",
                "path": "homeassistant/motion_light.yaml",
                "yaml": "blueprint:\n  name: Motion\n",
            }),
        )
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({
            "type": "blueprint/save",
            "domain": "automation",
            "path": "homeassistant/motion_light.yaml",
            "yaml": "blueprint:\n  name: Motion\n",
        })]
    );
    assert_eq!(
        parsed(&out.text),
        json!({
            "domain": "automation",
            "path": "homeassistant/motion_light.yaml",
            "overrides_existing": false,
        })
    );
}

#[tokio::test]
async fn save_blueprint_forwards_source_url_and_allow_override_and_reports_the_final_path() {
    let e = env_routed(
        register,
        vec![(
            "blueprint/save",
            result(json!({"overrides_existing": true})),
        )],
    )
    .await;
    let out = e
        .call(
            "save_blueprint",
            json!({
                "domain": "script",
                "path": "homeassistant/notify",
                "yaml": "blueprint: {}",
                "source_url": "https://example.com/notify.yaml",
                "allow_override": true,
            }),
        )
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({
            "type": "blueprint/save",
            "domain": "script",
            "path": "homeassistant/notify",
            "yaml": "blueprint: {}",
            "source_url": "https://example.com/notify.yaml",
            "allow_override": true,
        })]
    );
    assert_eq!(
        parsed(&out.text),
        json!({
            "domain": "script",
            "path": "homeassistant/notify.yaml",
            "overrides_existing": true,
        })
    );
}

#[tokio::test]
async fn save_blueprint_sends_allow_override_false_explicitly_when_asked() {
    let e = env_routed(
        register,
        vec![(
            "blueprint/save",
            result(json!({"overrides_existing": false})),
        )],
    )
    .await;
    e.call(
        "save_blueprint",
        json!({"domain": "template", "path": "a/b.yaml", "yaml": "x", "allow_override": false}),
    )
    .await;
    assert_eq!(
        sent(&e),
        vec![json!({
            "type": "blueprint/save",
            "domain": "template",
            "path": "a/b.yaml",
            "yaml": "x",
            "allow_override": false,
        })]
    );
}

#[tokio::test]
async fn save_blueprint_surfaces_the_already_exists_failure() {
    let e = env_routed(
        register,
        vec![(
            "blueprint/save",
            failure(Some("already_exists"), "File already exists"),
        )],
    )
    .await;
    let out = e
        .call(
            "save_blueprint",
            json!({"domain": "automation", "path": "a/b", "yaml": "x"}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("File already exists"));
}

#[tokio::test]
async fn delete_blueprint_sends_domain_and_path_and_reports_success() {
    let e = env_routed(register, vec![("blueprint/delete", result(Value::Null))]).await;
    let out = e
        .call(
            "delete_blueprint",
            json!({"domain": "automation", "path": "homeassistant/motion_light.yaml"}),
        )
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({
            "type": "blueprint/delete",
            "domain": "automation",
            "path": "homeassistant/motion_light.yaml",
        })]
    );
    assert_eq!(
        parsed(&out.text),
        json!({"domain": "automation", "path": "homeassistant/motion_light.yaml", "deleted": true})
    );
}

#[tokio::test]
async fn substitute_blueprint_sends_the_inputs_and_returns_the_substituted_config() {
    let res = json!({
        "substituted_config": {
            "alias": "Hallway light",
            "triggers": [{"trigger": "state", "entity_id": "binary_sensor.hall_motion", "to": "on"}],
            "actions": [{"action": "light.turn_on", "target": {"entity_id": "light.hall"}}],
        }
    });
    let e = env_routed(
        register,
        vec![("blueprint/substitute", result(res.clone()))],
    )
    .await;
    let input = json!({"motion_entity": "binary_sensor.hall_motion", "light_target": "light.hall"});
    let out = e
        .call(
            "substitute_blueprint",
            json!({"domain": "automation", "path": "homeassistant/motion_light.yaml", "input": input}),
        )
        .await;
    assert_eq!(
        sent(&e),
        vec![json!({
            "type": "blueprint/substitute",
            "domain": "automation",
            "path": "homeassistant/motion_light.yaml",
            "input": input,
        })]
    );
    assert_eq!(parsed(&out.text), res);
}

#[tokio::test]
async fn accepts_only_the_blueprint_domains_and_requires_every_mandatory_argument() {
    let e = env_routed(
        register,
        vec![
            ("blueprint/list", result(json!({}))),
            ("blueprint/save", result(json!({}))),
            ("blueprint/delete", result(Value::Null)),
            ("blueprint/substitute", result(json!({}))),
        ],
    )
    .await;
    let cases: Vec<(&str, Value)> = vec![
        ("list_blueprints", json!({})),
        ("save_blueprint", json!({"path": "a/b", "yaml": "x"})),
        ("delete_blueprint", json!({"path": "a/b.yaml"})),
        (
            "substitute_blueprint",
            json!({"path": "a/b.yaml", "input": {}}),
        ),
    ];
    for (tool, rest) in cases {
        for domain in ["automation", "script", "template"] {
            let mut args = rest.clone();
            args["domain"] = json!(domain);
            assert!(!e.call(tool, args).await.is_error, "{tool} {domain}");
        }
        for domain in ["light", "scene", ""] {
            let mut args = rest.clone();
            args["domain"] = json!(domain);
            assert!(e.call(tool, args).await.is_error, "{tool} {domain}");
        }
        assert!(e.call(tool, rest.clone()).await.is_error, "{tool} none");
    }
    assert!(
        e.call(
            "save_blueprint",
            json!({"domain": "automation", "path": "a/b"})
        )
        .await
        .is_error
    );
    assert!(
        e.call(
            "substitute_blueprint",
            json!({"domain": "automation", "path": "a/b.yaml"})
        )
        .await
        .is_error
    );
    assert!(e.call("import_blueprint", json!({})).await.is_error);
}

#[tokio::test]
async fn returns_an_error_when_home_assistant_rejects_a_blueprint_command() {
    let e = env_routed(
        register,
        ["list", "import", "save", "delete", "substitute"]
            .iter()
            .map(|c| {
                (
                    Box::leak(format!("blueprint/{c}").into_boxed_str()) as &str,
                    failure(None, "Blueprint in use"),
                )
            })
            .collect(),
    )
    .await;
    let calls: Vec<(&str, Value)> = vec![
        ("list_blueprints", json!({"domain": "automation"})),
        (
            "import_blueprint",
            json!({"url": "https://example.com/x.yaml"}),
        ),
        (
            "save_blueprint",
            json!({"domain": "automation", "path": "a/b", "yaml": "x"}),
        ),
        (
            "delete_blueprint",
            json!({"domain": "automation", "path": "a/b.yaml"}),
        ),
        (
            "substitute_blueprint",
            json!({"domain": "automation", "path": "a/b.yaml", "input": {}}),
        ),
    ];
    for (tool, args) in calls {
        let out = e.call(tool, args).await;
        assert!(out.is_error, "{tool}");
        assert!(out.text.contains("Blueprint in use"), "{tool}");
    }
}

#[tokio::test]
async fn requires_the_script_and_config_arguments_for_upsert_script_and_a_config_for_upsert_scene()
{
    let e = env_routed(register, vec![]).await;
    e.script(vec![
        ok(json!({})),
        ok(json!({})),
        ok(json!({})),
        ok(json!({})),
    ])
    .await;
    assert!(
        !e.call("upsert_script", json!({"script": "a", "config": {}}))
            .await
            .is_error
    );
    assert!(
        e.call("upsert_script", json!({"config": {}}))
            .await
            .is_error
    );
    assert!(
        e.call("upsert_script", json!({"script": "a"}))
            .await
            .is_error
    );
    assert!(!e.call("upsert_scene", json!({"config": {}})).await.is_error);
    assert!(
        !e.call("upsert_scene", json!({"scene": "x", "config": {}}))
            .await
            .is_error
    );
    assert!(
        e.call("upsert_scene", json!({"scene": "scene.x"}))
            .await
            .is_error
    );
}
