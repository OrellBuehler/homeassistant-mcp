use crate::prelude::*;

const NO_UPDATE_FIELDS: &str = "Provide at least one of 'title', 'pref_disable_new_entities' or 'pref_disable_polling' to update the config entry";

pub(crate) fn type_error(message: impl Into<String>) -> Error {
    Error::named("TypeError", message)
}

pub(crate) fn read<'a>(value: &'a Value, key: &str) -> Result<Option<&'a Value>> {
    read_in(Some(value), key)
}

pub(crate) fn read_in<'a>(value: Option<&'a Value>, key: &str) -> Result<Option<&'a Value>> {
    match value {
        None => Err(type_error(format!(
            "Cannot read properties of undefined (reading '{key}')"
        ))),
        Some(Value::Null) => Err(type_error(format!(
            "Cannot read properties of null (reading '{key}')"
        ))),
        Some(Value::Object(map)) => Ok(map.get(key)),
        Some(_) => Ok(None),
    }
}

pub(crate) fn peek<'a>(value: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    match value {
        Some(Value::Object(map)) => map.get(key),
        _ => None,
    }
}

pub(crate) fn or_null(value: Option<&Value>) -> Value {
    or_else(value, Value::Null)
}

pub(crate) fn or_else(value: Option<&Value>, default: Value) -> Value {
    match value {
        None | Some(Value::Null) => default,
        Some(v) => v.clone(),
    }
}

pub(crate) fn truthy(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

pub(crate) fn object_of(fields: Vec<(&str, Option<Value>)>) -> Value {
    let mut map = Map::new();
    for (key, value) in fields {
        if let Some(value) = value {
            map.insert(key.to_string(), value);
        }
    }
    Value::Object(map)
}

pub(crate) fn array_of<'a>(value: &'a Value, var: &str, method: &str) -> Result<&'a Vec<Value>> {
    match value {
        Value::Array(items) => Ok(items),
        Value::Null => Err(type_error(format!(
            "Cannot read properties of null (reading '{method}')"
        ))),
        _ => Err(type_error(format!("{var}.{method} is not a function"))),
    }
}

fn spread(value: &Value, var: &str) -> Result<Vec<Value>> {
    match value {
        Value::Array(items) => Ok(items.clone()),
        Value::String(s) => Ok(s.chars().map(|c| json!(c.to_string())).collect()),
        _ => Err(type_error(format!("{var} is not iterable"))),
    }
}

fn is_true(value: Option<&Value>) -> bool {
    matches!(value, Some(Value::Bool(true)))
}

fn require_restart(res: &Value) -> bool {
    is_true(peek(Some(res), "require_restart"))
}

fn has_keys(value: Option<&Value>) -> bool {
    match value {
        Some(Value::Object(map)) => !map.is_empty(),
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        _ => false,
    }
}

fn to_number(value: Option<&Value>) -> f64 {
    match value {
        None => f64::NAN,
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(other) => string_to_number(&to_js_string(other)),
    }
}

fn string_to_number(text: &str) -> f64 {
    let s = text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
    if s.is_empty() {
        return 0.0;
    }
    match s {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = s.strip_prefix(prefix) {
            return if digits.is_empty() {
                f64::NAN
            } else {
                digits
                    .chars()
                    .try_fold(0.0f64, |acc, c| {
                        c.to_digit(radix)
                            .map(|d| acc * f64::from(radix) + f64::from(d))
                    })
                    .unwrap_or(f64::NAN)
            };
        }
    }
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    let (mantissa, exponent) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let (int, frac) = match mantissa.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (mantissa, None),
    };
    let digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = digits(int)
        && frac.is_none_or(digits)
        && !(int.is_empty() && frac.is_none_or(str::is_empty));
    let exponent_ok = exponent.is_none_or(|e| {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        !e.is_empty() && digits(e)
    });
    if mantissa_ok && exponent_ok {
        s.parse().unwrap_or(f64::NAN)
    } else {
        f64::NAN
    }
}

fn compare_seconds(a: &Value, b: &Value) -> Result<f64> {
    let b_seconds = to_number(read(b, "seconds")?);
    let a_seconds = to_number(read(a, "seconds")?);
    let order = b_seconds - a_seconds;
    Ok(if order.is_nan() { 0.0 } else { order })
}

fn sort_slowest_first(items: &mut [Value]) -> Result<()> {
    let len = items.len();
    if len < 2 {
        return Ok(());
    }
    let mut run = 2;
    let descending = compare_seconds(&items[1], &items[0])? < 0.0;
    for i in 2..len {
        let order = compare_seconds(&items[i], &items[i - 1])?;
        if descending {
            if order >= 0.0 {
                break;
            }
        } else if order < 0.0 {
            break;
        }
        run += 1;
    }
    if descending {
        items[..run].reverse();
    }
    for start in run..len {
        let (mut left, mut right) = (0, start);
        while left < right {
            let mid = left + ((right - left) >> 1);
            if compare_seconds(&items[start], &items[mid])? < 0.0 {
                right = mid;
            } else {
                left = mid + 1;
            }
        }
        items[left..=start].rotate_right(1);
    }
    Ok(())
}

fn entry_path(entry_id: &str) -> String {
    format!("/api/config/config_entries/entry/{}", enc(entry_id))
}

fn flow_path(flow_type: Option<&str>, flow_id: &str) -> String {
    let base = match flow_type {
        Some("options") => OPTIONS_FLOW,
        Some("subentry") => SUBENTRY_FLOW,
        _ => CONFIG_FLOW,
    };
    format!("{base}/{}", enc(flow_id))
}

const CONFIG_FLOW: &str = "/api/config/config_entries/flow";
const OPTIONS_FLOW: &str = "/api/config/config_entries/options/flow";
const SUBENTRY_FLOW: &str = "/api/config/config_entries/subentries/flow";

fn summarize_entry(e: &Value) -> Result<Value> {
    let entry_id = read(e, "entry_id")?;
    let p = |key: &str| peek(Some(e), key);
    let mut row = object_of(vec![
        ("entry_id", entry_id.cloned()),
        ("domain", p("domain").cloned()),
        ("title", Some(or_null(p("title")))),
        ("state", Some(or_null(p("state")))),
        ("source", Some(or_null(p("source")))),
        ("disabled_by", Some(or_null(p("disabled_by")))),
        ("reason", Some(or_null(p("reason")))),
        (
            "supports_options",
            Some(or_else(p("supports_options"), json!(false))),
        ),
        (
            "supports_reconfigure",
            Some(or_else(p("supports_reconfigure"), json!(false))),
        ),
        (
            "supports_unload",
            Some(or_else(p("supports_unload"), json!(false))),
        ),
        (
            "supports_remove_device",
            Some(or_else(p("supports_remove_device"), json!(false))),
        ),
        (
            "num_subentries",
            Some(or_else(p("num_subentries"), json!(0))),
        ),
        (
            "pref_disable_new_entities",
            Some(or_else(p("pref_disable_new_entities"), json!(false))),
        ),
        (
            "pref_disable_polling",
            Some(or_else(p("pref_disable_polling"), json!(false))),
        ),
    ]);
    if let Value::Object(map) = &mut row {
        if has_keys(p("supported_subentry_types")) {
            map.insert(
                "supported_subentry_types".into(),
                or_null(p("supported_subentry_types")),
            );
        }
        if truthy(p("error_reason_translation_key")) {
            map.insert(
                "error_reason_translation_key".into(),
                or_null(p("error_reason_translation_key")),
            );
            map.insert(
                "error_reason_translation_domain".into(),
                or_null(p("error_reason_translation_domain")),
            );
            map.insert(
                "error_reason_translation_placeholders".into(),
                or_null(p("error_reason_translation_placeholders")),
            );
        }
    }
    Ok(row)
}

fn summarize_flow(f: &Value) -> Result<Value> {
    let flow_id = read(f, "flow_id")?;
    let p = |key: &str| peek(Some(f), key);
    let context = p("context");
    Ok(object_of(vec![
        ("flow_id", flow_id.cloned()),
        ("handler", p("handler").cloned()),
        ("step_id", Some(or_null(p("step_id")))),
        ("source", Some(or_null(peek(context, "source")))),
        ("unique_id", Some(or_null(peek(context, "unique_id")))),
        (
            "title_placeholders",
            Some(or_null(peek(context, "title_placeholders"))),
        ),
        ("entry_id", Some(or_null(peek(context, "entry_id")))),
    ]))
}

fn summarize_manifest(m: &Value) -> Result<Value> {
    let domain = read(m, "domain")?;
    let p = |key: &str| peek(Some(m), key);
    Ok(object_of(vec![
        ("domain", domain.cloned()),
        ("name", Some(or_null(p("name")))),
        (
            "integration_type",
            Some(or_else(p("integration_type"), json!("hub"))),
        ),
        ("config_flow", Some(or_else(p("config_flow"), json!(false)))),
        ("iot_class", Some(or_null(p("iot_class")))),
        ("version", Some(or_null(p("version")))),
        ("is_built_in", Some(or_null(p("is_built_in")))),
        ("documentation", Some(or_null(p("documentation")))),
    ]))
}

fn summarize_credential(c: &Value) -> Result<Value> {
    let id = read(c, "id")?;
    let p = |key: &str| peek(Some(c), key);
    Ok(object_of(vec![
        ("id", id.cloned()),
        ("domain", p("domain").cloned()),
        ("client_id", p("client_id").cloned()),
        ("auth_domain", Some(or_null(p("auth_domain")))),
        ("name", Some(or_null(p("name")))),
    ]))
}

fn summarize_diagnostics(d: &Value) -> Result<Value> {
    let domain = read(d, "domain")?;
    let handlers = peek(Some(d), "handlers");
    Ok(object_of(vec![
        ("domain", domain.cloned()),
        (
            "config_entry",
            Some(or_else(peek(handlers, "config_entry"), json!(false))),
        ),
        (
            "device",
            Some(or_else(peek(handlers, "device"), json!(false))),
        ),
    ]))
}

fn map_rows(rows: &[Value], f: fn(&Value) -> Result<Value>) -> Result<Vec<Value>> {
    rows.iter().map(f).collect()
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_config_entries",
        "List config entries — the configured integrations — via the WebSocket API (config_entries/get). Each row has entry_id, domain, title, state ('loaded', 'setup_error', 'setup_retry', 'not_loaded', 'migration_error', 'failed_unload', ...), source ('user', 'zeroconf', 'ignore', ...), disabled_by, reason (the error text when setup failed), supports_options / supports_reconfigure / supports_unload / supports_remove_device, num_subentries, supported_subentry_types and the pref_disable_new_entities / pref_disable_polling flags. The entry's data and options (which can hold credentials) are never included. Filter by integration domain, integration type and/or state, e.g. state 'setup_error' to find broken integrations. Use the entry_id with get_config_entry, reload_config_entry, set_config_entry_enabled, start_options_flow and the other entry tools.",
        shape(vec![
            (
                "domain",
                string().optional().describe("Only entries of this integration domain, e.g. 'hue'"),
            ),
            (
                "type_filter",
                array(string_enum(&[
                    "device", "entity", "hardware", "helper", "hub", "service", "system", "virtual",
                ]))
                .optional()
                .describe("Only entries whose integration has one of these types, e.g. ['helper'] for UI-created helpers"),
            ),
            (
                "state",
                string().optional().describe(
                    "Only entries in this state, e.g. 'loaded', 'setup_error', 'not_loaded'",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            if let Some(domain) = args.str("domain").filter(|d| !d.is_empty()) {
                payload.insert("domain".into(), json!(domain));
            }
            if let Some(Value::Array(types)) = args.get("type_filter") {
                if !types.is_empty() {
                    payload.insert("type_filter".into(), Value::Array(types.clone()));
                }
            }
            let list = ctx
                .ws
                .command("config_entries/get", Value::Object(payload))
                .await?;
            let rows: Vec<Value> = match args.str("state").filter(|s| !s.is_empty()) {
                Some(state) => {
                    let mut kept = Vec::new();
                    for e in array_of(&list, "list", "filter")? {
                        if matches!(read(e, "state")?, Some(Value::String(s)) if s == state) {
                            kept.push(e.clone());
                        }
                    }
                    kept
                }
                None => array_of(&list, "rows", "map")?.clone(),
            };
            let entries = map_rows(&rows, summarize_entry)?;
            Ok(json!({"count": entries.len(), "entries": entries}))
        },
    );

    r.tool(
        "get_config_entry",
        "Get one config entry by entry_id via the WebSocket API (config_entries/get_single; requires an admin token). Returns { config_entry } with the full record: domain, title, state, source, disabled_by, reason and its translation fields, supports_* flags, supported_subentry_types, num_subentries, the pref_* flags and created_at / modified_at. The entry's data and options are not included. Use it to check the outcome after reload_config_entry or set_config_entry_enabled.",
        shape(vec![("entry_id", string().describe("Config entry id, as returned by list_config_entries"))]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(
                    "config_entries/get_single",
                    json!({"entry_id": args.req("entry_id")}),
                )
                .await
        },
    );

    r.tool(
        "list_config_subentries",
        "List the subentries of a config entry via the WebSocket API (config_entries/subentries/list; requires an admin token). Subentries are child items some integrations keep under one entry (e.g. conversation agents or AI tasks). Each row has subentry_id, subentry_type, title and unique_id. The subentry types an entry can add are in supported_subentry_types from list_config_entries.",
        shape(vec![("entry_id", string().describe("Config entry id, as returned by list_config_entries"))]),
        |ctx, args| async move {
            let list = ctx
                .ws
                .command(
                    "config_entries/subentries/list",
                    json!({"entry_id": args.req("entry_id")}),
                )
                .await?;
            let mut subentries = Vec::new();
            for s in array_of(&list, "list", "map")? {
                let subentry_id = read(s, "subentry_id")?;
                let p = |key: &str| peek(Some(s), key);
                subentries.push(object_of(vec![
                    ("subentry_id", subentry_id.cloned()),
                    ("subentry_type", Some(or_null(p("subentry_type")))),
                    ("title", Some(or_null(p("title")))),
                    ("unique_id", Some(or_null(p("unique_id")))),
                ]));
            }
            Ok(json!({"count": subentries.len(), "subentries": subentries}))
        },
    );

    r.tool(
        "update_config_entry",
        "Update a config entry's title and/or preference flags via the WebSocket API (config_entries/update; requires an admin token). 'title' renames the entry. 'pref_disable_new_entities' makes entities the integration adds later start out disabled. 'pref_disable_polling' stops the integration from polling for updates; changing it reloads a loaded entry. At least one field is required. This does not edit the integration's own settings — use start_options_flow or start_config_flow with entry_id for that. Returns { config_entry, require_restart }.",
        shape(vec![
            ("entry_id", string().describe("Config entry id, as returned by list_config_entries")),
            ("title", string().optional().describe("New entry title")),
            (
                "pref_disable_new_entities",
                boolean().optional().describe("true to disable newly added entities by default"),
            ),
            (
                "pref_disable_polling",
                boolean().optional().describe("true to stop the integration from polling for updates"),
            ),
        ]),
        |ctx, args| async move {
            if !["title", "pref_disable_new_entities", "pref_disable_polling"]
                .iter()
                .any(|k| args.has(k))
            {
                return Err(Error::new(NO_UPDATE_FIELDS));
            }
            let mut payload = Map::new();
            payload.insert("entry_id".into(), json!(args.req("entry_id")));
            for key in ["title", "pref_disable_new_entities", "pref_disable_polling"] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            ctx.ws
                .command_defined("config_entries/update", Value::Object(payload))
                .await
        },
    );

    r.tool(
        "set_config_entry_enabled",
        "Enable or disable a config entry via the WebSocket API (config_entries/disable with disabled_by = null to enable, 'user' to disable; requires an admin token). Disabling unloads the integration instance and disables its devices and entities; enabling sets it up again. 'require_restart' is true when Home Assistant could not unload it or set it up without a restart. Setup can still fail without require_restart (the entry ends in 'setup_error' or 'setup_retry'), so check state and reason with get_config_entry afterwards.",
        shape(vec![
            (
                "entry_id",
                string().describe("Config entry id, as returned by list_config_entries"),
            ),
            (
                "enabled",
                boolean().describe("true to enable (disabled_by null), false to disable (disabled_by 'user')"),
            ),
        ]),
        |ctx, args| async move {
            let entry_id = args.req("entry_id");
            let enabled = args.bool("enabled") == Some(true);
            let res = ctx
                .ws
                .command(
                    "config_entries/disable",
                    json!({"entry_id": entry_id, "disabled_by": if enabled { Value::Null } else { json!("user") }}),
                )
                .await?;
            Ok(json!({"entry_id": entry_id, "enabled": enabled, "require_restart": require_restart(&res)}))
        },
    );

    r.tool(
        "reload_config_entry",
        "Reload one config entry — unload and set it up again — via POST /api/config/config_entries/entry/{entry_id}/reload (requires an admin token). Use it to make an integration pick up changed files, or to retry one in 'setup_error' / 'setup_retry'. A disabled entry is not set up again. 'require_restart' is true when the entry ended in a state that cannot be recovered without restarting Home Assistant. The response does NOT say whether setup succeeded: read state and reason with get_config_entry afterwards. Fails with 403 'Entry cannot be reloaded' when Home Assistant refuses (e.g. state 'migration_error' or 'failed_unload') and 404 for an unknown entry.",
        shape(vec![("entry_id", string().describe("Config entry id, as returned by list_config_entries"))]),
        |ctx, args| async move {
            let entry_id = args.req("entry_id");
            let res = ctx
                .client
                .post(&format!("{}/reload", entry_path(entry_id)), None)
                .await?;
            Ok(json!({"entry_id": entry_id, "require_restart": require_restart(&res)}))
        },
    );

    r.tool(
        "delete_config_entry",
        "Permanently delete a config entry via DELETE /api/config/config_entries/entry/{entry_id} (requires an admin token). Home Assistant unloads it, runs the integration's removal cleanup and removes the entry's devices, entities and repair issues from the registries. This cannot be undone — to stop an integration temporarily use set_config_entry_enabled instead. It is also how to un-ignore an ignored discovery (an entry with source 'ignore'). 'require_restart' is true when the entry could not be unloaded cleanly. 404 for an unknown entry.",
        shape(vec![
            (
                "entry_id",
                string().describe("Config entry id, as returned by list_config_entries"),
            ),
        ]),
        |ctx, args| async move {
            let entry_id = args.req("entry_id");
            let res = ctx.client.delete(&entry_path(entry_id)).await?;
            Ok(json!({"entry_id": entry_id, "deleted": true, "require_restart": require_restart(&res)}))
        },
    );

    r.tool(
        "ignore_config_flow",
        "Ignore a discovered device or service via the WebSocket API (config_entries/ignore_flow; requires an admin token). Takes a flow from list_config_flows_in_progress, creates a config entry with source 'ignore' and the given title so the discovery is no longer offered, and removes the flow. Only works for flows that have a unique_id. Undo it with delete_config_entry on the ignored entry. To merely dismiss a flow for now use abort_config_flow.",
        shape(vec![
            ("flow_id", string().describe("flow_id from list_config_flows_in_progress")),
            ("title", string().describe("Title to give the ignored entry, e.g. the device name")),
        ]),
        |ctx, args| async move {
            let flow_id = args.req("flow_id");
            let title = args.req("title");
            ctx.ws
                .command(
                    "config_entries/ignore_flow",
                    json!({"flow_id": flow_id, "title": title}),
                )
                .await?;
            Ok(json!({"flow_id": flow_id, "title": title, "ignored": true}))
        },
    );

    r.tool(
        "rename_config_subentry",
        "Rename a subentry of a config entry via the WebSocket API (config_entries/subentries/update; requires an admin token). Only the title can be changed here; use start_subentry_flow with subentry_id to reconfigure a subentry's settings. Get subentry ids from list_config_subentries.",
        shape(vec![
            ("entry_id", string().describe("Config entry id that owns the subentry")),
            (
                "subentry_id",
                string().describe("Subentry id, as returned by list_config_subentries"),
            ),
            ("title", string().describe("New subentry title")),
        ]),
        |ctx, args| async move {
            let entry_id = args.req("entry_id");
            let subentry_id = args.req("subentry_id");
            let title = args.req("title");
            ctx.ws
                .command(
                    "config_entries/subentries/update",
                    json!({"entry_id": entry_id, "subentry_id": subentry_id, "title": title}),
                )
                .await?;
            Ok(json!({"entry_id": entry_id, "subentry_id": subentry_id, "title": title}))
        },
    );

    r.tool(
        "delete_config_subentry",
        "Delete a subentry of a config entry via the WebSocket API (config_entries/subentries/delete; requires an admin token). The integration is updated to drop it (its entities and devices go with it) and this cannot be undone. Get subentry ids from list_config_subentries.",
        shape(vec![
            ("entry_id", string().describe("Config entry id that owns the subentry")),
            (
                "subentry_id",
                string().describe("Subentry id, as returned by list_config_subentries"),
            ),
        ]),
        |ctx, args| async move {
            let entry_id = args.req("entry_id");
            let subentry_id = args.req("subentry_id");
            ctx.ws
                .command(
                    "config_entries/subentries/delete",
                    json!({"entry_id": entry_id, "subentry_id": subentry_id}),
                )
                .await?;
            Ok(json!({"entry_id": entry_id, "subentry_id": subentry_id, "deleted": true}))
        },
    );

    r.tool(
        "list_config_flow_handlers",
        "List the integration domains that can be set up through a config flow, via GET /api/config/config_entries/flow_handlers — the valid 'handler' values for start_config_flow. Includes custom integrations that declare a config_flow. Returns a sorted { count, handlers } list of domains. The full list has close to a thousand entries, so narrow it with a case-insensitive substring search, or with helpers_only for the UI helpers (the route's type=helper filter; Home Assistant's other type values currently fail with a server error, so they are not exposed).",
        shape(vec![
            (
                "search",
                string().optional().describe(
                    "Only domains containing this text (case-insensitive), e.g. 'hue'",
                ),
            ),
            (
                "helpers_only",
                boolean().optional().describe(
                    "true to list only the UI helper integrations (template, group, derivative, ...)",
                ),
            ),
        ]),
        |ctx, args| async move {
            let query = if args.bool("helpers_only") == Some(true) {
                "?type=helper"
            } else {
                ""
            };
            let list = ctx
                .client
                .get(&format!("/api/config/config_entries/flow_handlers{query}"))
                .await?;
            let needle = args
                .str("search")
                .map(str::to_lowercase)
                .filter(|n| !n.is_empty());
            let mut handlers = Vec::new();
            for h in spread(&list, "list")? {
                let Some(needle) = &needle else {
                    handlers.push(h);
                    continue;
                };
                let lower = match &h {
                    Value::String(s) => s.to_lowercase(),
                    Value::Null => {
                        return Err(type_error(
                            "Cannot read properties of null (reading 'toLowerCase')",
                        ))
                    }
                    _ => return Err(type_error("h.toLowerCase is not a function")),
                };
                if lower.contains(needle.as_str()) {
                    handlers.push(h);
                }
            }
            handlers.sort_by(|a, b| cmp_utf16(&to_js_string(a), &to_js_string(b)));
            Ok(json!({"count": handlers.len(), "handlers": handlers}))
        },
    );

    r.tool(
        "list_config_flows_in_progress",
        "List config flows waiting for input that Home Assistant started itself, via the WebSocket API (config_entries/flow/progress; requires an admin token): discovered devices and services ('zeroconf', 'ssdp', 'dhcp', 'bluetooth', ...), reauth requests for broken credentials and similar. Flows you started with start_config_flow or as reconfigure are not listed — keep their flow_id from the start response. Each row has flow_id, handler (the integration domain), step_id, source, unique_id, title_placeholders (usually the device name) and entry_id (for reauth). Continue one with get_config_flow_state and submit_config_flow_step, dismiss it with abort_config_flow, or hide it for good with ignore_config_flow.",
        shape(vec![]),
        |ctx, _args| async move {
            let list = ctx.ws.command_bare("config_entries/flow/progress").await?;
            let flows = map_rows(array_of(&list, "list", "map")?, summarize_flow)?;
            Ok(json!({"count": flows.len(), "flows": flows}))
        },
    );

    r.tool(
        "start_config_flow",
        "Start a config flow via POST /api/config/config_entries/flow (requires an admin token) — the first step of adding an integration, or of reconfiguring an existing entry when 'entry_id' is set. 'handler' is the integration domain (see list_config_flow_handlers). Returns the first step as Home Assistant sends it: { type, flow_id, step_id, data_schema (list of fields), errors, description_placeholders, ... }. Follow it with submit_config_flow_step using the flow_id: type 'form' needs user_input keyed by the data_schema field names, 'menu' needs { next_step_id } chosen from menu_options, 'progress' is polled with get_config_flow_state, 'external' needs the user to open its 'url' in a browser, 'create_entry' means the integration was added (the new entry is in 'result'; a 'next_flow' [flow type, flow_id] means another flow must be continued), and 'abort' ends the flow without changes ('reason' says why). The flow lives in memory until it ends, so abort_config_flow any you abandon. Setting up an integration can contact devices and cloud services and creates a config entry. Reauth flows cannot be started here; Home Assistant creates them (list_config_flows_in_progress). 404 for an unknown handler.",
        shape(vec![
            (
                "handler",
                string().describe("Integration domain to set up, e.g. 'met' or 'template'"),
            ),
            (
                "entry_id",
                string().optional().describe(
                    "Existing config entry id to reconfigure (handler must be that entry's domain; the integration must support reconfigure); omit to add a new entry",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut body = Map::new();
            body.insert("handler".into(), json!(args.req("handler")));
            if let Some(entry_id) = args.str("entry_id").filter(|e| !e.is_empty()) {
                body.insert("entry_id".into(), json!(entry_id));
            }
            ctx.client
                .post(CONFIG_FLOW, Some(&Value::Object(body)))
                .await
        },
    );

    r.tool(
        "start_options_flow",
        "Start the options flow of a config entry via POST /api/config/config_entries/options/flow (requires an admin token) — the integration's 'Configure' dialog, for entries with supports_options true in list_config_entries. Returns the first step in the same shape as start_config_flow. Continue it with submit_config_flow_step, get_config_flow_state and abort_config_flow, passing flow_type 'options' every time. When the flow ends with type 'create_entry' the submitted data becomes the entry's options (and some integrations reload the entry). Abort any flow you abandon.",
        shape(vec![("entry_id", string().describe("Config entry id, as returned by list_config_entries"))]),
        |ctx, args| async move {
            ctx.client
                .post(
                    OPTIONS_FLOW,
                    Some(&json!({"handler": args.req("entry_id")})),
                )
                .await
        },
    );

    r.tool(
        "start_subentry_flow",
        "Start a subentry flow via POST /api/config/config_entries/subentries/flow (requires an admin token) — adds a subentry of the given type to a config entry, or reconfigures one when 'subentry_id' is set. Valid subentry types are the keys of supported_subentry_types in list_config_entries. Returns the first step in the same shape as start_config_flow. Continue it with submit_config_flow_step, get_config_flow_state and abort_config_flow, passing flow_type 'subentry' every time. A 'create_entry' result adds the subentry. Abort any flow you abandon.",
        shape(vec![
            ("entry_id", string().describe("Config entry id that owns the subentry")),
            (
                "subentry_type",
                string().describe(
                    "Subentry type to add or reconfigure, from supported_subentry_types",
                ),
            ),
            (
                "subentry_id",
                string().optional().describe(
                    "Existing subentry id to reconfigure; omit to add a new subentry",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut body = Map::new();
            body.insert(
                "handler".into(),
                json!([args.req("entry_id"), args.req("subentry_type")]),
            );
            if let Some(subentry_id) = args.str("subentry_id").filter(|s| !s.is_empty()) {
                body.insert("subentry_id".into(), json!(subentry_id));
            }
            ctx.client
                .post(SUBENTRY_FLOW, Some(&Value::Object(body)))
                .await
        },
    );

    r.tool(
        "get_config_flow_state",
        "Get the current step of a flow in progress via GET on the flow route (/api/config/config_entries/flow/{flow_id}, .../options/flow/{flow_id} or .../subentries/flow/{flow_id} by flow_type; requires an admin token). Home Assistant re-runs the current step with no input and returns it, so a form comes back with its data_schema again and a 'progress' step is polled; some integrations repeat discovery work on every call. Same shape as start_config_flow. Use it to resume a flow from list_config_flows_in_progress or to wait on a progress step. 404 when the flow does not exist (finished, aborted, or wrong flow_type).",
        shape(vec![
            (
                "flow_id",
                string().describe(
                    "flow_id from a start_*_flow result or list_config_flows_in_progress",
                ),
            ),
            (
                "flow_type",
                string_enum(&["config", "options", "subentry"])
                    .optional()
                    .describe("Which kind of flow flow_id belongs to: 'config' (default; start_config_flow or a flow from list_config_flows_in_progress), 'options' (start_options_flow) or 'subentry' (start_subentry_flow)"),
            ),
        ]),
        |ctx, args| async move {
            ctx.client
                .get(&flow_path(args.str("flow_type"), args.req("flow_id")))
                .await
        },
    );

    r.tool(
        "submit_config_flow_step",
        "Submit input for the current step of a flow in progress via POST on the flow route (/api/config/config_entries/flow/{flow_id}, .../options/flow/{flow_id} or .../subentries/flow/{flow_id} by flow_type; requires an admin token). 'user_input' is an object keyed by the field names in the step's data_schema; omit it (or send {}) for a step without fields, such as a confirmation. For a 'menu' step send { next_step_id: <one of menu_options> }. Returns the next step in the same shape as start_config_flow, or type 'create_entry' / 'abort' when the flow ends — a 'create_entry' applies the change to Home Assistant. Invalid input fails with 400 and { errors: { field: message } }; 404 means the flow no longer exists or flow_type is wrong.",
        shape(vec![
            (
                "flow_id",
                string().describe(
                    "flow_id from a start_*_flow result or list_config_flows_in_progress",
                ),
            ),
            (
                "user_input",
                record().optional().describe(
                    "Field values for the step's data_schema, or { next_step_id } for a menu step; omit for steps without fields",
                ),
            ),
            (
                "flow_type",
                string_enum(&["config", "options", "subentry"])
                    .optional()
                    .describe("Which kind of flow flow_id belongs to: 'config' (default; start_config_flow or a flow from list_config_flows_in_progress), 'options' (start_options_flow) or 'subentry' (start_subentry_flow)"),
            ),
        ]),
        |ctx, args| async move {
            let input = args.get("user_input").cloned().unwrap_or_else(|| json!({}));
            ctx.client
                .post(
                    &flow_path(args.str("flow_type"), args.req("flow_id")),
                    Some(&input),
                )
                .await
        },
    );

    r.tool(
        "abort_config_flow",
        "Abort a flow in progress via DELETE on the flow route (/api/config/config_entries/flow/{flow_id}, .../options/flow/{flow_id} or .../subentries/flow/{flow_id} by flow_type). Cancels it without creating or changing anything — use it for flows you started and no longer need, or to dismiss a discovery for now (the device may be offered again; ignore_config_flow hides it permanently). 404 when the flow does not exist.",
        shape(vec![
            (
                "flow_id",
                string().describe(
                    "flow_id from a start_*_flow result or list_config_flows_in_progress",
                ),
            ),
            (
                "flow_type",
                string_enum(&["config", "options", "subentry"])
                    .optional()
                    .describe("Which kind of flow flow_id belongs to: 'config' (default; start_config_flow or a flow from list_config_flows_in_progress), 'options' (start_options_flow) or 'subentry' (start_subentry_flow)"),
            ),
        ]),
        |ctx, args| async move {
            ctx.client
                .delete(&flow_path(args.str("flow_type"), args.req("flow_id")))
                .await?;
            Ok(json!({"flow_id": args.req("flow_id"), "aborted": true}))
        },
    );

    r.tool(
        "list_integration_manifests",
        "List integration manifests via the WebSocket API (manifest/list), trimmed to domain, name, integration_type (defaults to 'hub'), config_flow, iot_class, version, is_built_in and documentation. By default covers the integrations currently loaded in Home Assistant; pass 'integrations' to look up specific domains whether or not they are loaded (unknown domains are silently left out). 'custom_only' keeps only custom integrations (is_built_in false). Use get_integration_manifest for the full manifest of one integration.",
        shape(vec![
            (
                "integrations",
                array(string()).optional().describe("Only these integration domains, e.g. ['hue', 'zha']"),
            ),
            (
                "custom_only",
                boolean().optional().describe(
                    "true to list only custom integrations from custom_components",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            if let Some(Value::Array(domains)) = args.get("integrations") {
                if !domains.is_empty() {
                    payload.insert("integrations".into(), Value::Array(domains.clone()));
                }
            }
            let list = ctx
                .ws
                .command("manifest/list", Value::Object(payload))
                .await?;
            let rows: Vec<Value> = if args.bool("custom_only") == Some(true) {
                let mut kept = Vec::new();
                for m in array_of(&list, "list", "filter")? {
                    if matches!(read(m, "is_built_in")?, Some(Value::Bool(false))) {
                        kept.push(m.clone());
                    }
                }
                kept
            } else {
                array_of(&list, "rows", "map")?.clone()
            };
            let manifests = map_rows(&rows, summarize_manifest)?;
            Ok(json!({"count": manifests.len(), "manifests": manifests}))
        },
    );

    r.tool(
        "get_integration_manifest",
        "Get the full manifest of one integration via the WebSocket API (manifest/get): name, documentation and issue tracker links, integration_type, iot_class, config_flow, requirements, dependencies, after_dependencies, codeowners, quality_scale, discovery matchers (zeroconf, ssdp, dhcp, bluetooth, usb, ...), version for custom integrations and is_built_in. Fails with 'Integration not found' for an unknown domain.",
        shape(vec![("integration", string().describe("Integration domain, e.g. 'hue'"))]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(
                    "manifest/get",
                    json!({"integration": args.req("integration")}),
                )
                .await
        },
    );

    r.tool(
        "list_integration_setup_times",
        "List how long each integration took to set up since Home Assistant started, via the WebSocket API (integration/setup_info), slowest first, as { domain, seconds }. Useful for finding the integrations that slow down startup. Returns { total, count, integrations }; 'limit' keeps only the slowest N.",
        shape(vec![(
            "limit",
            number().int().min(1).optional().describe("Only the N slowest integrations"),
        )]),
        |ctx, args| async move {
            let list = ctx.ws.command_bare("integration/setup_info").await?;
            let mut sorted = spread(&list, "list")?;
            sort_slowest_first(&mut sorted)?;
            let total = sorted.len();
            if let Some(limit) = args.f64("limit").filter(|l| *l != 0.0) {
                sorted.truncate(limit.min(total as f64) as usize);
            }
            Ok(json!({"total": total, "count": sorted.len(), "integrations": sorted}))
        },
    );

    r.tool(
        "list_application_credential_integrations",
        "List the integrations that accept OAuth application credentials (a client ID and client secret you register with the service) via the WebSocket API (application_credentials/config). Returns { domains, integrations } where integrations maps each domain to its description_placeholders (links and hints for obtaining credentials from the service, when the integration provides them). Add credentials with create_application_credential before starting that integration's config flow.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("application_credentials/config", Value::Null).await },
    );

    r.tool(
        "list_application_credentials",
        "List stored OAuth application credentials via the WebSocket API (application_credentials/list; requires an admin token). Each row has id, domain, client_id, auth_domain and name. The client_secret is deliberately never returned. Use the id with delete_application_credential.",
        shape(vec![]),
        |ctx, _args| async move {
            let list = ctx.ws.command_bare("application_credentials/list").await?;
            let credentials = map_rows(array_of(&list, "list", "map")?, summarize_credential)?;
            Ok(json!({"count": credentials.len(), "credentials": credentials}))
        },
    );

    r.tool(
        "get_config_entry_application_credential",
        "Find which stored application credential a config entry uses, via the WebSocket API (application_credentials/config_entry; requires an admin token). Returns { application_credentials_id } (the id as listed by list_application_credentials), or an empty object when the entry does not use one. Fails when the config entry does not exist.",
        shape(vec![("entry_id", string().describe("Config entry id, as returned by list_config_entries"))]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(
                    "application_credentials/config_entry",
                    json!({"config_entry_id": args.req("entry_id")}),
                )
                .await
        },
    );

    r.tool(
        "create_application_credential",
        "Store an OAuth application credential for an integration via the WebSocket API (application_credentials/create; requires an admin token). 'domain' must be an integration listed by list_application_credential_integrations. The client_secret is write-only: it is sent to Home Assistant and never returned or logged by this tool. Home Assistant derives the id from domain and client_id. Existing credentials cannot be edited — delete and recreate them. Returns the stored credential without its secret.",
        shape(vec![
            ("domain", string().describe("Integration domain, e.g. 'google'")),
            (
                "client_id",
                string().describe("OAuth client ID from the service's developer console"),
            ),
            (
                "client_secret",
                string().describe("OAuth client secret from the service's developer console"),
            ),
            ("name", string().optional().describe("Display name for the credential")),
            (
                "auth_domain",
                string().optional().describe(
                    "Authentication domain override; leave unset unless the integration requires it",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            for key in [
                "domain",
                "client_id",
                "client_secret",
                "name",
                "auth_domain",
            ] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            let created = ctx
                .ws
                .command("application_credentials/create", Value::Object(payload))
                .await?;
            summarize_credential(&created)
        },
    );

    r.tool(
        "delete_application_credential",
        "Delete a stored OAuth application credential via the WebSocket API (application_credentials/delete; requires an admin token). Home Assistant refuses to delete a credential that a config entry still uses — remove or reconfigure that entry first (get_config_entry_application_credential finds the link). Get ids from list_application_credentials.",
        shape(vec![("credential_id", string().describe("Application credential id, as returned by list_application_credentials"))]),
        |ctx, args| async move {
            let credential_id = args.req("credential_id");
            ctx.ws
                .command(
                    "application_credentials/delete",
                    json!({"application_credentials_id": credential_id}),
                )
                .await?;
            Ok(json!({"credential_id": credential_id, "deleted": true}))
        },
    );

    r.tool(
        "list_diagnostics_handlers",
        "List which integrations provide diagnostics via the WebSocket API (diagnostics/list, or diagnostics/get when 'domain' is set; requires an admin token). Each row has domain, config_entry (can download diagnostics for a config entry) and device (can download diagnostics for a single device). Use get_diagnostics to download them. With 'domain' fails with 'Domain not supported' when the integration provides none.",
        shape(vec![("domain", string().optional().describe("Check just this integration domain, e.g. 'hue'"))]),
        |ctx, args| async move {
            if let Some(domain) = args.str("domain").filter(|d| !d.is_empty()) {
                let info = ctx
                    .ws
                    .command("diagnostics/get", json!({"domain": domain}))
                    .await?;
                return summarize_diagnostics(&info);
            }
            let list = ctx.ws.command_bare("diagnostics/list").await?;
            let integrations = map_rows(array_of(&list, "list", "map")?, summarize_diagnostics)?;
            Ok(json!({"count": integrations.len(), "integrations": integrations}))
        },
    );

    r.tool(
        "get_diagnostics",
        "Download the diagnostics of a config entry — or of one of its devices when 'device_id' is set — via GET /api/diagnostics/config_entry/{entry_id}[/device/{device_id}] (requires an admin token). Returns the diagnostics file Home Assistant offers as a download: home_assistant system info, custom_components, integration_manifest, setup_times, the integration's own 'data', and open 'issues'. The integration decides what is redacted, so treat it as sensitive, and it can be very large. 404 when the entry or device does not exist, the device does not belong to the entry, or the integration has no diagnostics for it (see list_diagnostics_handlers).",
        shape(vec![
            ("entry_id", string().describe("Config entry id, as returned by list_config_entries")),
            (
                "device_id",
                string().optional().describe(
                    "Device registry id (from list_devices) to download that device's diagnostics instead; the device must belong to the entry",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut path = format!(
                "/api/diagnostics/config_entry/{}",
                enc(args.req("entry_id"))
            );
            if let Some(device_id) = args.str("device_id").filter(|d| !d.is_empty()) {
                path.push_str(&format!("/device/{}", enc(device_id)));
            }
            ctx.client.get(&path).await
        },
    );
}
