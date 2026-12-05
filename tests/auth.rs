use futures_util::{SinkExt, StreamExt};
use homeassistant_mcp::hass::rest::HassClient;
use homeassistant_mcp::hass::ws::HassWsClient;
use homeassistant_mcp::registry::{Ctx, Outcome, Registry};
use homeassistant_mcp::tools::auth::register;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message;

struct Env {
    registry: Registry,
    commands: Arc<Mutex<Vec<Value>>>,
}

async fn env(results: Vec<(&str, Value)>) -> Env {
    let results: HashMap<String, Value> = results
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
    let commands = Arc::new(Mutex::new(Vec::new()));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/api/websocket", listener.local_addr().unwrap());
    let log = commands.clone();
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
            let command: Value = serde_json::from_str(t.as_str()).unwrap();
            log.lock().unwrap().push(command.clone());
            let ty = command["type"].as_str().unwrap_or("").to_string();
            let reply = match results.get(&ty) {
                Some(result) => {
                    json!({"id": command["id"], "type": "result", "success": true, "result": result})
                }
                None => {
                    json!({"id": command["id"], "type": "result", "success": false, "error": {"message": format!("unexpected command {ty}")}})
                }
            };
            let _ = ws.send(Message::text(reply.to_string())).await;
        }
    });
    let ctx = Ctx::new(
        HassClient::new("http://127.0.0.1:1", "test-token"),
        HassWsClient::new(&url, "test-token"),
    );
    let mut registry = Registry::new(ctx);
    register(&mut registry);
    Env { registry, commands }
}

impl Env {
    async fn call(&self, name: &str, args: Value) -> Outcome {
        self.registry.call(name, args.as_object().cloned()).await
    }

    fn types(&self) -> Vec<String> {
        self.commands
            .lock()
            .unwrap()
            .iter()
            .map(|c| c["type"].as_str().unwrap().to_string())
            .collect()
    }

    fn last(&self) -> Value {
        let mut c = self.commands.lock().unwrap().last().unwrap().clone();
        c.as_object_mut().unwrap().remove("id");
        c
    }
}

fn payload(out: &Outcome) -> Value {
    serde_json::from_str(&out.text).unwrap()
}

fn tokens() -> Value {
    json!([
        {"id": "t-current", "type": "long_lived_access_token", "client_name": "homeassistant-mcp", "is_current": true, "token": "SECRET-1", "jwt_key": "SECRET-2"},
        {"id": "t-app", "type": "normal", "client_name": "Companion", "is_current": false},
        {"id": "t-ci", "type": "long_lived_access_token", "client_name": "CI", "is_current": false},
        {"id": "t-browser", "type": "normal", "client_name": "Firefox", "is_current": false}
    ])
}

fn user() -> Value {
    json!({
        "id": "u1",
        "username": "anna",
        "name": "Anna",
        "is_owner": false,
        "is_active": true,
        "local_only": false,
        "system_generated": false,
        "group_ids": ["system-users"],
        "credentials": [{"type": "homeassistant"}]
    })
}

#[tokio::test]
async fn registers_every_tool() {
    let e = env(vec![]).await;
    let mut names = e.registry.names();
    names.sort();
    assert_eq!(
        names,
        vec![
            "create_user",
            "delete_all_refresh_tokens",
            "delete_refresh_token",
            "delete_user",
            "get_current_user",
            "list_refresh_tokens",
            "list_users",
            "set_refresh_token_expiry",
            "update_own_profile",
            "update_user",
        ]
    );
}

#[tokio::test]
async fn get_current_user_returns_the_identity() {
    let me = json!({
        "id": "u-me",
        "name": "MCP",
        "is_owner": false,
        "is_admin": true,
        "credentials": [{"auth_provider_type": "homeassistant", "auth_provider_id": null}],
        "mfa_modules": [{"id": "totp", "name": "TOTP", "enabled": false}]
    });
    let e = env(vec![("auth/current_user", me.clone())]).await;
    let out = e.call("get_current_user", json!({})).await;
    assert_eq!(e.last(), json!({"type": "auth/current_user"}));
    assert_eq!(payload(&out), me);
}

#[tokio::test]
async fn list_users_wraps_the_users() {
    let e = env(vec![("config/auth/list", json!([user()]))]).await;
    let out = e.call("list_users", json!({})).await;
    assert_eq!(e.last(), json!({"type": "config/auth/list"}));
    assert_eq!(payload(&out), json!({"count": 1, "users": [user()]}));
}

#[tokio::test]
async fn list_users_without_a_result_is_empty() {
    let e = env(vec![("config/auth/list", json!(null))]).await;
    let out = e.call("list_users", json!({})).await;
    assert_eq!(payload(&out), json!({"count": 0, "users": []}));
}

#[tokio::test]
async fn create_user_sends_only_the_name_by_default() {
    let e = env(vec![("config/auth/create", json!({"user": user()}))]).await;
    let out = e.call("create_user", json!({"name": "Anna"})).await;
    assert_eq!(
        e.last(),
        json!({"type": "config/auth/create", "name": "Anna"})
    );
    assert_eq!(payload(&out), json!({"user": user()}));
}

#[tokio::test]
async fn create_user_forwards_group_ids_and_local_only() {
    let e = env(vec![("config/auth/create", json!({"user": user()}))]).await;
    e.call(
        "create_user",
        json!({"name": "Anna", "group_ids": ["system-read-only"], "local_only": false}),
    )
    .await;
    assert_eq!(
        e.last(),
        json!({"type": "config/auth/create", "name": "Anna", "group_ids": ["system-read-only"], "local_only": false})
    );
}

#[tokio::test]
async fn create_user_rejects_an_unknown_group() {
    let e = env(vec![]).await;
    let out = e
        .call("create_user", json!({"name": "A", "group_ids": ["root"]}))
        .await;
    assert!(out.is_error);
    assert!(e.types().is_empty());
}

#[tokio::test]
async fn update_user_renames_without_looking_up_the_current_user() {
    let e = env(vec![("config/auth/update", json!({"user": user()}))]).await;
    let out = e
        .call("update_user", json!({"user_id": "u1", "name": "Anna B"}))
        .await;
    assert_eq!(e.types(), vec!["config/auth/update"]);
    assert_eq!(
        e.last(),
        json!({"type": "config/auth/update", "user_id": "u1", "name": "Anna B"})
    );
    assert_eq!(payload(&out), json!({"user": user()}));
}

#[tokio::test]
async fn update_user_changes_groups_activation_and_local_only_for_another_user() {
    let e = env(vec![
        ("auth/current_user", json!({"id": "u-me"})),
        ("config/auth/update", json!({"user": user()})),
    ])
    .await;
    e.call(
        "update_user",
        json!({"user_id": "u1", "is_active": false, "group_ids": ["system-users"], "local_only": true}),
    )
    .await;
    assert_eq!(e.types(), vec!["auth/current_user", "config/auth/update"]);
    assert_eq!(
        e.last(),
        json!({"type": "config/auth/update", "user_id": "u1", "is_active": false, "group_ids": ["system-users"], "local_only": true})
    );
}

#[tokio::test]
async fn update_user_refuses_to_change_the_account_this_server_uses() {
    for change in [
        json!({"is_active": false}),
        json!({"group_ids": ["system-users"]}),
        json!({"local_only": true}),
    ] {
        let e = env(vec![("auth/current_user", json!({"id": "u-me"}))]).await;
        let mut args = change.as_object().unwrap().clone();
        args.insert("user_id".into(), json!("u-me"));
        let out = e.call("update_user", Value::Object(args)).await;
        assert!(out.is_error);
        assert!(out.text.contains("lock it out"));
        assert_eq!(e.types(), vec!["auth/current_user"]);
    }
}

#[tokio::test]
async fn update_user_requires_at_least_one_field() {
    let e = env(vec![]).await;
    let out = e.call("update_user", json!({"user_id": "u1"})).await;
    assert!(e.types().is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("at least one"));
}

#[tokio::test]
async fn delete_user_sends_the_user_id() {
    let e = env(vec![("config/auth/delete", json!(null))]).await;
    let out = e.call("delete_user", json!({"user_id": "u1"})).await;
    assert_eq!(
        e.last(),
        json!({"type": "config/auth/delete", "user_id": "u1"})
    );
    assert_eq!(payload(&out), json!({"deleted": "u1"}));
}

#[tokio::test]
async fn list_refresh_tokens_wraps_the_tokens_and_strips_any_secret_fields() {
    let e = env(vec![("auth/refresh_tokens", tokens())]).await;
    let out = e.call("list_refresh_tokens", json!({})).await;
    assert_eq!(e.last(), json!({"type": "auth/refresh_tokens"}));
    assert!(!out.text.contains("SECRET"));
    let p = payload(&out);
    assert_eq!(p["count"], 4);
    assert_eq!(
        p["tokens"][0],
        json!({"id": "t-current", "type": "long_lived_access_token", "client_name": "homeassistant-mcp", "is_current": true})
    );
}

#[tokio::test]
async fn list_refresh_tokens_strips_nested_secrets_too() {
    let e = env(vec![(
        "auth/refresh_tokens",
        json!([{"id": "a", "extra": {"access_token": "SECRET", "keep": 1}}]),
    )])
    .await;
    let out = e.call("list_refresh_tokens", json!({})).await;
    assert!(!out.text.contains("SECRET"));
    assert_eq!(payload(&out)["tokens"][0]["extra"], json!({"keep": 1}));
}

#[tokio::test]
async fn delete_refresh_token_deletes_another_token() {
    let e = env(vec![
        ("auth/refresh_tokens", tokens()),
        ("auth/delete_refresh_token", json!({})),
    ])
    .await;
    let out = e
        .call("delete_refresh_token", json!({"refresh_token_id": "t-app"}))
        .await;
    assert_eq!(
        e.last(),
        json!({"type": "auth/delete_refresh_token", "refresh_token_id": "t-app"})
    );
    assert_eq!(payload(&out), json!({"deleted": "t-app"}));
}

#[tokio::test]
async fn delete_refresh_token_refuses_the_token_this_server_uses() {
    let e = env(vec![("auth/refresh_tokens", tokens())]).await;
    let out = e
        .call(
            "delete_refresh_token",
            json!({"refresh_token_id": "t-current"}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("lock it out"));
    assert_eq!(e.types(), vec!["auth/refresh_tokens"]);
}

#[tokio::test]
async fn delete_refresh_token_lets_home_assistant_reject_an_unknown_token_id() {
    let e = env(vec![("auth/refresh_tokens", tokens())]).await;
    let out = e
        .call("delete_refresh_token", json!({"refresh_token_id": "nope"}))
        .await;
    assert!(out.is_error);
    assert_eq!(
        e.types(),
        vec!["auth/refresh_tokens", "auth/delete_refresh_token"]
    );
}

#[tokio::test]
async fn delete_refresh_token_fails_like_javascript_on_odd_token_lists() {
    let e = env(vec![("auth/refresh_tokens", json!({"id": "a"}))]).await;
    let out = e
        .call("delete_refresh_token", json!({"refresh_token_id": "a"}))
        .await;
    assert_eq!(out.text, "TypeError: tokens.find is not a function");
    let e = env(vec![("auth/refresh_tokens", json!([null, {"id": "a"}]))]).await;
    let out = e
        .call("delete_refresh_token", json!({"refresh_token_id": "a"}))
        .await;
    assert_eq!(
        out.text,
        "TypeError: Cannot read properties of null (reading 'id')"
    );
}

#[tokio::test]
async fn delete_all_refresh_tokens_never_deletes_the_current_token_and_counts_what_goes() {
    let e = env(vec![
        ("auth/refresh_tokens", tokens()),
        ("auth/delete_all_refresh_tokens", json!({})),
    ])
    .await;
    let out = e.call("delete_all_refresh_tokens", json!({})).await;
    assert_eq!(
        e.last(),
        json!({"type": "auth/delete_all_refresh_tokens", "delete_current_token": false})
    );
    assert_eq!(
        payload(&out),
        json!({"deleted_count": 3, "token_type": "all"})
    );
}

#[tokio::test]
async fn delete_all_refresh_tokens_limits_to_a_token_type() {
    let e = env(vec![
        ("auth/refresh_tokens", tokens()),
        ("auth/delete_all_refresh_tokens", json!({})),
    ])
    .await;
    let out = e
        .call(
            "delete_all_refresh_tokens",
            json!({"token_type": "long_lived_access_token"}),
        )
        .await;
    assert_eq!(
        e.last(),
        json!({"type": "auth/delete_all_refresh_tokens", "delete_current_token": false, "token_type": "long_lived_access_token"})
    );
    assert_eq!(
        payload(&out),
        json!({"deleted_count": 1, "token_type": "long_lived_access_token"})
    );
}

#[tokio::test]
async fn set_refresh_token_expiry_sends_the_flag() {
    let e = env(vec![("auth/refresh_token_set_expiry", json!({}))]).await;
    let out = e
        .call(
            "set_refresh_token_expiry",
            json!({"refresh_token_id": "t-ci", "enable_expiry": false}),
        )
        .await;
    assert_eq!(
        e.last(),
        json!({"type": "auth/refresh_token_set_expiry", "refresh_token_id": "t-ci", "enable_expiry": false})
    );
    assert_eq!(
        payload(&out),
        json!({"refresh_token_id": "t-ci", "expiry_enabled": false})
    );
}

#[tokio::test]
async fn update_own_profile_sends_the_name() {
    let result = json!({"user_name": "New Name", "person": null});
    let e = env(vec![("person/update_own_profile", result.clone())]).await;
    let out = e
        .call("update_own_profile", json!({"name": "New Name"}))
        .await;
    assert_eq!(
        e.last(),
        json!({"type": "person/update_own_profile", "name": "New Name"})
    );
    assert_eq!(payload(&out), result);
}

#[tokio::test]
async fn update_own_profile_forwards_a_null_picture_to_remove_it() {
    let e = env(vec![(
        "person/update_own_profile",
        json!({"user_name": "A", "person": {}}),
    )])
    .await;
    e.call("update_own_profile", json!({"picture": null})).await;
    assert_eq!(
        e.last(),
        json!({"type": "person/update_own_profile", "picture": null})
    );
}

#[tokio::test]
async fn update_own_profile_requires_name_or_picture() {
    let e = env(vec![]).await;
    let out = e.call("update_own_profile", json!({})).await;
    assert!(e.types().is_empty());
    assert!(out.is_error);
    assert!(out.text.contains("at least one"));
}

#[tokio::test]
async fn propagates_websocket_errors_as_error_results() {
    let e = env(vec![]).await;
    for (name, args) in [
        ("list_users", json!({})),
        ("delete_user", json!({"user_id": "u1"})),
        ("create_user", json!({"name": "x"})),
        ("get_current_user", json!({})),
    ] {
        let out = e.call(name, args).await;
        assert!(out.is_error);
        assert!(out.text.contains("unexpected command"));
    }
}
