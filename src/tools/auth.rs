use crate::prelude::*;
use crate::tools::raw::INVALID_RESULT;

const SECRET_KEYS: [&str; 6] = [
    "token",
    "access_token",
    "refresh_token",
    "jwt_key",
    "password",
    "client_secret",
];

fn strip_secrets(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.into_iter().map(strip_secrets).collect()),
        Value::Object(map) => Value::Object(
            map.into_iter()
                .filter(|(k, _)| !SECRET_KEYS.contains(&k.as_str()))
                .map(|(k, v)| (k, strip_secrets(v)))
                .collect(),
        ),
        other => other,
    }
}

async fn fetch(ctx: &Ctx, ty: &str, payload: Value) -> Result<Value> {
    ctx.ws
        .command_opt(ty, payload)
        .await?
        .ok_or_else(|| Error::named("InvalidToolResult", INVALID_RESULT))
}

fn group_ids() -> S {
    array(string_enum(&["system-admin", "system-users", "system-read-only"])).describe(
        "Permission groups: 'system-admin' (administrator), 'system-users' (regular user), 'system-read-only' (read-only)",
    )
}

fn payload(args: &Args, base: Vec<(&str, Value)>, keys: &[&str]) -> Value {
    let mut out = Map::new();
    for (k, v) in base {
        out.insert(k.to_string(), v);
    }
    for key in keys {
        if let Some(v) = args.get(key) {
            out.insert((*key).to_string(), v.clone());
        }
    }
    Value::Object(out)
}

fn js_length(value: &Value) -> Option<Value> {
    match value {
        Value::Array(a) => Some(json!(a.len())),
        Value::String(s) => Some(json!(s.encode_utf16().count())),
        Value::Object(m) => m.get("length").cloned(),
        _ => None,
    }
}

fn counted(key: &str, list: Value) -> Value {
    let mut out = Map::new();
    if let Some(count) = js_length(&list) {
        out.insert("count".into(), count);
    }
    out.insert(key.into(), list);
    Value::Object(out)
}

fn read_prop<'a>(item: &'a Value, prop: &str) -> Result<Option<&'a Value>> {
    if item.is_null() {
        return Err(Error::named(
            "TypeError",
            format!("Cannot read properties of null (reading '{prop}')"),
        ));
    }
    Ok(item.get(prop))
}

fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

async fn tokens(ctx: &Ctx, method: &str) -> Result<Vec<Value>> {
    match ctx.ws.command("auth/refresh_tokens", Value::Null).await? {
        Value::Null => Ok(Vec::new()),
        Value::Array(items) => Ok(items),
        _ => Err(Error::named(
            "TypeError",
            format!("tokens.{method} is not a function"),
        )),
    }
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_current_user",
        "Get the Home Assistant user this server authenticates as via the WebSocket API (auth/current_user): id, name, is_owner, is_admin, the login credentials it has (auth_provider_type/id) and its multi-factor modules. Use it to confirm the token's identity and whether it is an administrator before attempting config writes.",
        shape(vec![]),
        |ctx, _args| async move {
            Ok(strip_secrets(
                fetch(&ctx, "auth/current_user", Value::Null).await?,
            ))
        },
    );

    r.tool(
        "list_users",
        "List all Home Assistant users via the WebSocket API (config/auth/list): id, username (null if the user has no username/password login), name, is_owner, is_active, local_only (may only log in from the local network), system_generated (Supervisor, add-on and other internal users), group_ids and credentials types. Passwords and tokens are never part of it. Requires an admin token.",
        shape(vec![]),
        |ctx, _args| async move {
            let list = match strip_secrets(ctx.ws.command("config/auth/list", Value::Null).await?) {
                Value::Null => json!([]),
                other => other,
            };
            Ok(counted("users", list))
        },
    );

    r.tool(
        "create_user",
        "Create a Home Assistant user via the WebSocket API (config/auth/create) with a name, optional permission groups and an optional local-only restriction. The new user has NO login credentials yet, so it cannot sign in until a username/password (or another login method) is added in the Home Assistant UI — this server cannot set passwords. Granting 'system-admin' makes the user an administrator. Returns { user }. Requires an admin token.",
        shape(vec![
            ("name", string().describe("Display name of the new user")),
            (
                "group_ids",
                group_ids()
                    .optional()
                    .describe("Permission groups; normally set one (default: none)"),
            ),
            (
                "local_only",
                boolean()
                    .optional()
                    .describe("Only allow this user to log in from the local network"),
            ),
        ]),
        |ctx, args| async move {
            let body = payload(
                &args,
                vec![("name", json!(args.req("name")))],
                &["group_ids", "local_only"],
            );
            Ok(strip_secrets(fetch(&ctx, "config/auth/create", body).await?))
        },
    );

    r.tool(
        "update_user",
        "Update a Home Assistant user via the WebSocket API (config/auth/update): rename, activate/deactivate (is_active), change permission groups or the local-only restriction. Only the given fields change. Refuses system-generated users, deactivating the owner, and — to avoid locking this server out — changing is_active, group_ids or local_only of the account this server authenticates as (see get_current_user); renaming that account is fine. Returns { user }. Requires an admin token.",
        shape(vec![
            ("user_id", string().describe("User id from list_users")),
            ("name", string().optional().describe("New display name")),
            (
                "is_active",
                boolean()
                    .optional()
                    .describe("false deactivates (blocks login), true reactivates"),
            ),
            (
                "group_ids",
                group_ids()
                    .optional()
                    .describe("Replaces the user's permission groups"),
            ),
            (
                "local_only",
                boolean()
                    .optional()
                    .describe("Only allow login from the local network"),
            ),
        ]),
        |ctx, args| async move {
            let user_id = args.req("user_id");
            if !["name", "is_active", "group_ids", "local_only"]
                .iter()
                .any(|k| args.has(k))
            {
                return Err(Error::new(
                    "Provide at least one of 'name', 'is_active', 'group_ids' or 'local_only' to update",
                ));
            }
            if ["is_active", "group_ids", "local_only"]
                .iter()
                .any(|k| args.has(k))
            {
                let me = ctx.ws.command("auth/current_user", Value::Null).await?;
                if me.get("id").and_then(Value::as_str) == Some(user_id) {
                    return Err(Error::new(
                        "Refusing to change is_active, group_ids or local_only of the account this server authenticates as — that could lock it out. Change it in the Home Assistant UI instead.",
                    ));
                }
            }
            let body = payload(
                &args,
                vec![("user_id", json!(user_id))],
                &["name", "is_active", "group_ids", "local_only"],
            );
            Ok(strip_secrets(fetch(&ctx, "config/auth/update", body).await?))
        },
    );

    r.tool(
        "delete_user",
        "DELETE a Home Assistant user via the WebSocket API (config/auth/delete) together with its credentials and all of its refresh/long-lived tokens, so everything signed in as that user is logged out. Cannot be undone. Home Assistant refuses to delete your own account, the owner and system-generated users. A linked person entry is kept but unlinked from the user. Requires an admin token.",
        shape(vec![("user_id", string().describe("User id from list_users"))]),
        |ctx, args| async move {
            let user_id = args.req("user_id");
            ctx.ws
                .command("config/auth/delete", json!({"user_id": user_id}))
                .await?;
            Ok(json!({"deleted": user_id}))
        },
    );

    r.tool(
        "list_refresh_tokens",
        "List the refresh and long-lived access tokens of the user this server authenticates as via the WebSocket API (auth/refresh_tokens) — metadata only: id, type (normal/long_lived_access_token/system), client_name, client_id, client_icon, created_at, last_used_at, last_used_ip, expire_at, auth_provider_type and is_current (true for the token this server itself uses). The token secrets are never returned. Only the calling user's own tokens are listed, not other users'.",
        shape(vec![]),
        |ctx, _args| async move {
            let list = match strip_secrets(ctx.ws.command("auth/refresh_tokens", Value::Null).await?) {
                Value::Null => json!([]),
                other => other,
            };
            Ok(counted("tokens", list))
        },
    );

    r.tool(
        "delete_refresh_token",
        "Revoke one refresh or long-lived access token of the user this server authenticates as via the WebSocket API (auth/delete_refresh_token): whatever uses it (a browser session, the companion app, an integration) is logged out and must sign in again; it cannot be undone. Refuses the token this server itself uses (is_current in list_refresh_tokens) because that would lock it out. Get the id from list_refresh_tokens.",
        shape(vec![(
            "refresh_token_id",
            string().describe("The token's 'id' from list_refresh_tokens"),
        )]),
        |ctx, args| async move {
            let id = args.req("refresh_token_id");
            let mut current = false;
            for t in tokens(&ctx, "find").await? {
                if read_prop(&t, "id")?.and_then(Value::as_str) == Some(id) {
                    current = truthy(t.get("is_current"));
                    break;
                }
            }
            if current {
                return Err(Error::new(
                    "Refusing to revoke the token this server authenticates with — that would lock it out. Revoke it from the Home Assistant profile page instead.",
                ));
            }
            ctx.ws
                .command("auth/delete_refresh_token", json!({"refresh_token_id": id}))
                .await?;
            Ok(json!({"deleted": id}))
        },
    );

    r.tool(
        "delete_all_refresh_tokens",
        "Revoke ALL refresh and long-lived access tokens of the user this server authenticates as, EXCEPT the one this server itself uses, via the WebSocket API (auth/delete_all_refresh_tokens with delete_current_token=false). Every other session, the companion apps and integrations using that user's tokens are logged out and must sign in again. Optionally limit it to one token_type. Cannot be undone. Returns { deleted_count, token_type }.",
        shape(vec![(
            "token_type",
            string_enum(&["normal", "long_lived_access_token"])
                .optional()
                .describe(
                    "Only this type: 'normal' (login sessions and app tokens) or 'long_lived_access_token'",
                ),
        )]),
        |ctx, args| async move {
            let token_type = args.str("token_type");
            let mut deleted_count = 0;
            for t in tokens(&ctx, "filter").await? {
                if truthy(read_prop(&t, "is_current")?) {
                    continue;
                }
                if token_type.is_none() || t.get("type").and_then(Value::as_str) == token_type {
                    deleted_count += 1;
                }
            }
            let mut body = Map::new();
            body.insert("delete_current_token".into(), json!(false));
            if let Some(tt) = token_type {
                body.insert("token_type".into(), json!(tt));
            }
            ctx.ws
                .command("auth/delete_all_refresh_tokens", Value::Object(body))
                .await?;
            Ok(json!({"deleted_count": deleted_count, "token_type": token_type.unwrap_or("all")}))
        },
    );

    r.tool(
        "set_refresh_token_expiry",
        "Enable or disable automatic expiry of a refresh/long-lived token of the user this server authenticates as via the WebSocket API (auth/refresh_token_set_expiry). Enabling makes the token expire 90 days after it was last used (an existing expiry is kept); disabling removes the expiry so it never expires. Get the id from list_refresh_tokens (expire_at shows the current state).",
        shape(vec![
            (
                "refresh_token_id",
                string().describe("The token's 'id' from list_refresh_tokens"),
            ),
            (
                "enable_expiry",
                boolean().describe("true to let it expire after 90 days unused, false to never expire"),
            ),
        ]),
        |ctx, args| async move {
            let id = args.req("refresh_token_id");
            let enable = args.bool("enable_expiry").unwrap_or(false);
            ctx.ws
                .command(
                    "auth/refresh_token_set_expiry",
                    json!({"refresh_token_id": id, "enable_expiry": enable}),
                )
                .await?;
            Ok(json!({"refresh_token_id": id, "expiry_enabled": enable}))
        },
    );

    r.tool(
        "update_own_profile",
        "Update the display name and/or picture of the user this server authenticates as, and of the person entry linked to it, via the WebSocket API (person/update_own_profile). name is trimmed and must not be empty; picture must be an image already uploaded to Home Assistant ('/api/image/serve/<32-hex id>/512x512' style path) or null to remove it, and needs a storage-managed person linked to the user. Returns { user_name, person }. Not allowed for system-generated users.",
        shape(vec![
            ("name", string().optional().describe("New display name")),
            (
                "picture",
                string()
                    .nullable()
                    .optional()
                    .describe("Uploaded image path such as '/api/image/serve/<id>/512x512', or null to remove"),
            ),
        ]),
        |ctx, args| async move {
            if !args.has("name") && !args.has("picture") {
                return Err(Error::new(
                    "Provide at least one of 'name' or 'picture' to update",
                ));
            }
            let body = payload(&args, vec![], &["name", "picture"]);
            fetch(&ctx, "person/update_own_profile", body).await
        },
    );
}
