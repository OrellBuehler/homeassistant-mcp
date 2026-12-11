use crate::js::ordered_keys;
use crate::prelude::*;

const TARGET_KEYS: [&str; 5] = ["entity_id", "device_id", "area_id", "floor_id", "label_id"];

fn level_name(key: &str) -> Option<&'static str> {
    match key {
        "0" => Some("NOTSET"),
        "10" => Some("DEBUG"),
        "20" => Some("INFO"),
        "30" => Some("WARNING"),
        "40" => Some("ERROR"),
        "50" => Some("CRITICAL"),
        _ => None,
    }
}

fn id_list() -> S {
    union(vec![string(), array(string())])
}

fn target_ids() -> Vec<(&'static str, S)> {
    vec![
        (
            "entity_id",
            id_list()
                .optional()
                .describe("entity_id or list of entity_ids"),
        ),
        (
            "device_id",
            id_list()
                .optional()
                .describe("device registry id or list (see list_devices)"),
        ),
        (
            "area_id",
            id_list()
                .optional()
                .describe("area_id or list (see list_areas)"),
        ),
        (
            "floor_id",
            id_list().optional().describe("floor_id or list"),
        ),
        (
            "label_id",
            id_list()
                .optional()
                .describe("label_id or list (see list_labels)"),
        ),
    ]
}

fn target_schema() -> S {
    let mut fields = target_ids();
    fields.push((
        "exclude",
        object(target_ids())
            .optional()
            .describe("Same keys; entities these resolve to are removed from the target"),
    ));
    object(fields).describe(
        "Target selection as used in an action's 'target:' block: entity_id, device_id, area_id, floor_id and/or label_id",
    )
}

fn log_level_schema() -> S {
    string_enum(&["CRITICAL", "ERROR", "WARNING", "INFO", "DEBUG", "NOTSET"]).describe(
        "Log level; NOTSET removes the override so the logger inherits its parent's level",
    )
}

fn persistence_schema() -> S {
    string_enum(&["none", "once", "permanent"]).optional().describe(
        "How long the level lasts: 'none' (default) until Home Assistant restarts, 'once' for the next restart only, 'permanent' across all restarts",
    )
}

fn not_a_function(path: &str) -> Error {
    type_error(format!("{path} is not a function"))
}

fn not_iterable(expr: &str) -> Error {
    type_error(format!("{expr} is not iterable"))
}

fn chain<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    match value {
        Value::Object(map) => map.get(key),
        _ => None,
    }
}

fn or_empty_list(value: Value) -> Value {
    match value {
        Value::Null => json!([]),
        other => other,
    }
}

fn or_empty_object(value: Value) -> Value {
    match value {
        Value::Null => json!({}),
        other => other,
    }
}

fn list_or_default(value: Option<&Value>) -> Value {
    match value {
        None | Some(Value::Null) => json!([]),
        Some(v) => v.clone(),
    }
}

fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

fn length_of(value: &Value) -> Option<Value> {
    match value {
        Value::Array(items) => Some(json!(items.len())),
        Value::String(s) => Some(json!(utf16_len(s))),
        Value::Object(map) => map.get("length").cloned(),
        _ => None,
    }
}

fn spread(value: &Value, expr: &str) -> Result<Vec<Value>> {
    match value {
        Value::Array(items) => Ok(items.clone()),
        Value::String(s) => Ok(s.chars().map(|c| Value::String(c.to_string())).collect()),
        _ => Err(not_iterable(expr)),
    }
}

fn own_entries(value: &Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(map) => ordered_keys(map)
            .into_iter()
            .map(|k| (k.clone(), map[k].clone()))
            .collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v.clone()))
            .collect(),
        Value::String(s) => s
            .chars()
            .enumerate()
            .map(|(i, c)| (i.to_string(), Value::String(c.to_string())))
            .collect(),
        _ => Vec::new(),
    }
}

fn sort_default(items: &mut [Value]) {
    items.sort_by(|a, b| cmp_utf16(&to_js_string(a), &to_js_string(b)));
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn iso(value: Option<&Value>) -> Result<Value> {
    let Some(Value::Number(n)) = value else {
        return Ok(Value::Null);
    };
    let seconds = n.as_f64().unwrap_or(f64::NAN);
    if seconds.is_nan() {
        return Ok(Value::Null);
    }
    let ms = seconds * 1000.0;
    if !ms.is_finite() || ms.abs() > 8.64e15 {
        return Err(Error::named("RangeError", "Invalid time value"));
    }
    let ms = ms.trunc() as i64;
    let days = ms.div_euclid(86_400_000);
    let rem = ms.rem_euclid(86_400_000);
    let (year, month, day) = civil_from_days(days);
    let year = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else if year < 0 {
        format!("-{:06}", -year)
    } else {
        format!("+{year:06}")
    };
    Ok(Value::String(format!(
        "{year}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3_600_000,
        rem / 60_000 % 60,
        rem / 1000 % 60,
        rem % 1000
    )))
}

fn require_target(target: &Value) -> Result<()> {
    let present = TARGET_KEYS.iter().any(|key| match chain(target, key) {
        Some(Value::Array(items)) => !items.is_empty(),
        Some(Value::String(s)) => !s.is_empty(),
        _ => false,
    });
    if !present {
        return Err(Error::new(
            "target needs at least one of entity_id, device_id, area_id, floor_id or label_id",
        ));
    }
    Ok(())
}

fn target_payload(
    args: &Args,
    expand_group: Option<bool>,
    primary_entities_only: Option<bool>,
) -> Result<Value> {
    let target = args.get("target").cloned().unwrap_or(Value::Null);
    require_target(&target)?;
    let mut payload = Map::new();
    payload.insert("target".into(), target);
    if let Some(v) = expand_group {
        payload.insert("expand_group".into(), json!(v));
    }
    if let Some(v) = primary_entities_only {
        payload.insert("primary_entities_only".into(), json!(v));
    }
    Ok(Value::Object(payload))
}

fn device_kind() -> S {
    string_enum(&["trigger", "condition", "action"]).describe("Which kind of device automation")
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_system_log",
        "List the Home Assistant system log via the WebSocket API (system_log/list): de-duplicated WARNING-and-above entries since the last restart, newest first (HA keeps 50 distinct entries by default). Each entry has the logger name, level, up to 5 distinct message texts, source [file, line], count, first_occurred, timestamp and has_exception. Structured alternative to get_error_log — good first stop for why an integration or automation misbehaves. Tracebacks are only included with include_exceptions. Requires an admin token.",
        shape(vec![
            (
                "level",
                string_enum(&["WARNING", "ERROR", "CRITICAL"])
                    .optional()
                    .describe("Only entries of exactly this level"),
            ),
            (
                "search",
                string().optional().describe(
                    "Case-insensitive text to find in the logger name, messages or source file",
                ),
            ),
            (
                "limit",
                int()
                    .min(1)
                    .optional()
                    .describe("Max entries to return (default 20, newest first)"),
            ),
            (
                "include_exceptions",
                boolean()
                    .optional()
                    .describe("Include the full traceback text of each entry (can be long)"),
            ),
        ]),
        |ctx, args| async move {
            let list = or_empty_list(ctx.ws.command_bare("system_log/list").await?);
            let Value::Array(items) = &list else {
                return Err(not_a_function("list.filter"));
            };
            let level = args.str("level");
            let needle = args.str("search").map(str::to_lowercase);
            let needle = needle.as_deref().filter(|n| !n.is_empty());
            let mut matched: Vec<&Value> = Vec::new();
            for e in items {
                if let Some(level) = level {
                    if !matches!(read(e, "level")?, Some(Value::String(s)) if s == level) {
                        continue;
                    }
                }
                if let Some(needle) = needle {
                    let name = read(e, "name")?;
                    let mut haystack: Vec<Value> = vec![match name {
                        None | Some(Value::Null) => Value::String(String::new()),
                        Some(v) => v.clone(),
                    }];
                    match read(e, "message")? {
                        None | Some(Value::Null) => {}
                        Some(v) => haystack.extend(spread(v, "(e.message ?? [])")?),
                    }
                    let first = match chain(e, "source") {
                        Some(Value::Array(items)) => items.first().cloned(),
                        Some(Value::String(s)) => {
                            s.chars().next().map(|c| Value::String(c.to_string()))
                        }
                        Some(Value::Object(map)) => map.get("0").cloned(),
                        _ => None,
                    };
                    haystack.push(Value::String(match first {
                        None | Some(Value::Null) => String::new(),
                        Some(v) => to_js_string(&v),
                    }));
                    let mut hit = false;
                    for part in &haystack {
                        match part {
                            Value::String(s) => {
                                if s.to_lowercase().contains(needle) {
                                    hit = true;
                                    break;
                                }
                            }
                            Value::Null => {
                                return Err(type_error(
                                    "Cannot read properties of null (reading 'toLowerCase')",
                                ))
                            }
                            _ => return Err(not_a_function("part.toLowerCase")),
                        }
                    }
                    if !hit {
                        continue;
                    }
                }
                matched.push(e);
            }
            let limit = args.f64("limit").unwrap_or(20.0);
            let include = args.bool("include_exceptions").unwrap_or(false);
            let mut entries = Vec::new();
            for e in matched.iter().take(limit.min(matched.len() as f64) as usize) {
                let mut row = Map::new();
                for key in ["name", "level", "message", "source", "count"] {
                    if let Some(v) = read(e, key)? {
                        row.insert(key.into(), v.clone());
                    }
                }
                row.insert("first_occurred".into(), iso(read(e, "first_occurred")?)?);
                row.insert("timestamp".into(), iso(read(e, "timestamp")?)?);
                let exception = read(e, "exception")?;
                row.insert("has_exception".into(), json!(truthy(exception)));
                if include && truthy(exception) {
                    if let Some(v) = exception {
                        row.insert("exception".into(), v.clone());
                    }
                }
                entries.push(Value::Object(row));
            }
            Ok(json!({"count": entries.len(), "total": matched.len(), "entries": entries}))
        },
    );

    r.tool(
        "list_repairs",
        "List the active issues on Home Assistant's Repairs dashboard via the WebSocket API (repairs/list_issues): domain, issue_id, severity (critical/error/warning), translation_key and translation_placeholders (what the issue is about), is_fixable, ignored, breaks_in_ha_version, learn_more_url and created. Check this after upgrades or when an integration misbehaves. Use get_repair_issue_data for an issue's payload.",
        shape(vec![(
            "include_ignored",
            boolean()
                .optional()
                .describe("Include issues the user has ignored (default true)"),
        )]),
        |ctx, args| async move {
            let res = ctx.ws.command_bare("repairs/list_issues").await?;
            let mut issues = list_or_default(chain(&res, "issues"));
            if args.bool("include_ignored") == Some(false) {
                let Value::Array(items) = &issues else {
                    return Err(not_a_function("issues.filter"));
                };
                let mut kept = Vec::new();
                for i in items {
                    if !truthy(read(i, "ignored")?) {
                        kept.push(i.clone());
                    }
                }
                issues = Value::Array(kept);
            }
            let mut out = Map::new();
            if let Some(count) = length_of(&issues) {
                out.insert("count".into(), count);
            }
            out.insert("issues".into(), issues);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_repair_issue_data",
        "Get the data payload attached to one repair issue via the WebSocket API (repairs/get_issue_data) — the integration-specific details behind an entry from list_repairs. Returns { issue_data } (null when the integration attached none). Errors with unknown_issue if the domain/issue_id pair does not exist.",
        shape(vec![
            ("domain", string().describe("The issue's 'domain' from list_repairs")),
            ("issue_id", string().describe("The issue's 'issue_id' from list_repairs")),
        ]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(
                    "repairs/get_issue_data",
                    json!({"domain": args.req("domain"), "issue_id": args.req("issue_id")}),
                )
                .await
        },
    );

    r.tool(
        "ignore_repair",
        "Ignore or un-ignore a repair issue via the WebSocket API (repairs/ignore_issue). Ignoring only hides the issue from the Repairs dashboard (it records the current HA version as dismissed_version); it does not fix the underlying problem, and ignore=false restores it. Get domain and issue_id from list_repairs.",
        shape(vec![
            ("domain", string().describe("The issue's 'domain' from list_repairs")),
            ("issue_id", string().describe("The issue's 'issue_id' from list_repairs")),
            (
                "ignore",
                boolean()
                    .optional()
                    .describe("true to ignore (default), false to un-ignore the issue"),
            ),
        ]),
        |ctx, args| async move {
            let value = args.bool("ignore").unwrap_or(true);
            ctx.ws
                .command(
                    "repairs/ignore_issue",
                    json!({"domain": args.req("domain"), "issue_id": args.req("issue_id"), "ignore": value}),
                )
                .await?;
            Ok(json!({"domain": args.req("domain"), "issue_id": args.req("issue_id"), "ignored": value}))
        },
    );

    r.tool(
        "list_log_levels",
        "List the effective log level of every loaded or discovered integration via the WebSocket API (logger/log_info), sorted by domain. level is the numeric Python level and level_name its name (DEBUG 10, INFO 20, WARNING 30, ERROR 40, CRITICAL 50). Use before set_integration_log_level to see what is already verbose.",
        shape(vec![(
            "search",
            string()
                .optional()
                .describe("Case-insensitive text to find in the integration domain"),
        )]),
        |ctx, args| async move {
            let list = or_empty_list(ctx.ws.command_bare("logger/log_info").await?);
            let Value::Array(items) = &list else {
                return Err(not_a_function("list.filter"));
            };
            let needle = args.str("search").map(str::to_lowercase);
            let needle = needle.as_deref().filter(|n| !n.is_empty());
            let mut rows: Vec<(Option<Value>, Option<Value>, String)> = Vec::new();
            for row in items {
                if let Some(needle) = needle {
                    match read(row, "domain")? {
                        Some(Value::String(s)) => {
                            if !s.to_lowercase().contains(needle) {
                                continue;
                            }
                        }
                        Some(Value::Null) => {
                            return Err(type_error(
                                "Cannot read properties of null (reading 'toLowerCase')",
                            ))
                        }
                        None => {
                            return Err(type_error(
                                "Cannot read properties of undefined (reading 'toLowerCase')",
                            ))
                        }
                        Some(_) => return Err(not_a_function("row.domain.toLowerCase")),
                    }
                }
                let domain = read(row, "domain")?.cloned();
                let level = read(row, "level")?.cloned();
                let key = level
                    .as_ref()
                    .map(to_js_string)
                    .unwrap_or_else(|| "undefined".into());
                let name = level_name(&key).map(str::to_string).unwrap_or(key);
                rows.push((domain, level, name));
            }
            rows.sort_by(|a, b| {
                let key = |v: &Option<Value>| match v {
                    None => "undefined".to_string(),
                    Some(v) => to_js_string(v),
                };
                locale_compare(&key(&a.0), &key(&b.0))
            });
            let integrations: Vec<Value> = rows
                .into_iter()
                .map(|(domain, level, name)| {
                    let mut m = Map::new();
                    if let Some(d) = domain {
                        m.insert("domain".into(), d);
                    }
                    if let Some(l) = level {
                        m.insert("level".into(), l);
                    }
                    m.insert("level_name".into(), Value::String(name));
                    Value::Object(m)
                })
                .collect();
            Ok(json!({"count": integrations.len(), "integrations": integrations}))
        },
    );

    r.tool(
        "set_integration_log_level",
        "Set the log level of an integration (all of its loggers) at runtime via the WebSocket API (logger/integration_log_level) — the equivalent of the Enable debug logging button. Set DEBUG, reproduce the problem, then read the output with get_error_log or list_system_log and set it back (NOTSET removes the override). Changes logging only, not device state. Requires an admin token; errors if the integration does not exist.",
        shape(vec![
            (
                "integration",
                string().describe("Integration domain, e.g. 'zha', 'hue', 'mqtt'"),
            ),
            ("level", log_level_schema()),
            ("persistence", persistence_schema()),
        ]),
        |ctx, args| async move {
            let value = args.str("persistence").unwrap_or("none");
            ctx.ws
                .command(
                    "logger/integration_log_level",
                    json!({"integration": args.req("integration"), "level": args.req("level"), "persistence": value}),
                )
                .await?;
            Ok(json!({"integration": args.req("integration"), "level": args.req("level"), "persistence": value}))
        },
    );

    r.tool(
        "set_module_log_level",
        "Set the log level of a single Python logger/module at runtime via the WebSocket API (logger/log_level), e.g. 'homeassistant.components.mqtt.client' or a third-party library name — finer grained than set_integration_log_level. Changes logging only, not device state; use NOTSET to remove the override. Requires an admin token.",
        shape(vec![
            (
                "module",
                string().describe("Logger name, e.g. 'homeassistant.components.zha.core.gateway'"),
            ),
            ("level", log_level_schema()),
            ("persistence", persistence_schema()),
        ]),
        |ctx, args| async move {
            let value = args.str("persistence").unwrap_or("none");
            ctx.ws
                .command(
                    "logger/log_level",
                    json!({"module": args.req("module"), "level": args.req("level"), "persistence": value}),
                )
                .await?;
            Ok(json!({"module": args.req("module"), "level": args.req("level"), "persistence": value}))
        },
    );

    r.tool(
        "get_hardware_info",
        "Get information about the hardware Home Assistant runs on via the WebSocket API (hardware/info): entries with name, board (hassio_board_id, manufacturer, model, revision), dongle (USB vid, pid, serial_number, manufacturer, description), config_entries and url — e.g. a Raspberry Pi/Green/Yellow board or a Zigbee/Z-Wave stick. Returns { hardware: [...] }, empty on generic installs. Requires the hardware integration (part of default_config).",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("hardware/info", Value::Null).await },
    );

    r.tool(
        "get_network_config",
        "Get Home Assistant's network adapters and which of them are configured for discovery and local services via the WebSocket API (network): { adapters: [{ name, index, enabled, auto, default, ipv4, ipv6 }], configured_adapters }. Read-only. Requires an admin token.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("network", Value::Null).await },
    );

    r.tool(
        "get_network_urls",
        "Get the URLs Home Assistant considers its own via the WebSocket API (network/url): { internal, external, cloud }, each a URL or null when not available. Useful when generating links or checking that the Home Assistant URL settings are correct.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("network/url", Value::Null).await },
    );

    r.tool(
        "list_labs_features",
        "List Home Assistant Labs preview features for the loaded integrations via the WebSocket API (labs/list): preview_feature, domain, enabled, is_built_in and the feedback/learn_more/report_issue URLs. Read-only — this server does not toggle them. Requires an admin token.",
        shape(vec![(
            "enabled",
            boolean()
                .optional()
                .describe("Only features that are enabled (true) or disabled (false)"),
        )]),
        |ctx, args| async move {
            let res = ctx.ws.command_bare("labs/list").await?;
            let mut features = list_or_default(chain(&res, "features"));
            if let Some(enabled) = args.bool("enabled") {
                let Value::Array(items) = &features else {
                    return Err(not_a_function("features.filter"));
                };
                let mut kept = Vec::new();
                for f in items {
                    if matches!(read(f, "enabled")?, Some(Value::Bool(b)) if *b == enabled) {
                        kept.push(f.clone());
                    }
                }
                features = Value::Array(kept);
            }
            let mut out = Map::new();
            if let Some(count) = length_of(&features) {
                out.insert("count".into(), count);
            }
            out.insert("features".into(), features);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_update_release_notes",
        "Get the full release notes of an update entity via the WebSocket API (update/release_notes) — e.g. to read what changes before updating a core, add-on or HACS item. Only update.* entities that advertise release-notes support and are available; otherwise Home Assistant returns an error. Returns { entity_id, release_notes } (usually Markdown). Requires an admin token.",
        shape(vec![
            (
                "entity_id",
                string().describe("An update.* entity id, e.g. 'update.home_assistant_core_update'"),
            ),
            (
                "language",
                string().optional().describe("Language of the translated release notes, e.g. 'de' (Home Assistant 2026.12+; defaults to the configured language)"),
            ),
        ]),
        |ctx, args| async move {
            let entity_id = args.req("entity_id");
            if domain_of(entity_id) != "update" {
                return Err(Error::new(format!(
                    "Release notes are only available for update.* entities, got {entity_id}"
                )));
            }
            let notes = ctx
                .ws
                .command("update/release_notes", Value::Object(defined(&args, &["entity_id", "language"])))
                .await?;
            Ok(json!({"entity_id": entity_id, "release_notes": notes}))
        },
    );

    r.tool(
        "get_analytics_preferences",
        "Get Home Assistant's analytics settings via the WebSocket API (analytics): { preferences: { base, usage, statistics, diagnostics }, onboarded } — which anonymous data categories are shared with the Home Assistant project. Read-only. Requires an admin token.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("analytics", Value::Null).await },
    );

    r.tool(
        "get_recorder_info",
        "Get the status of the recorder (the database behind history and statistics) via the WebSocket API (recorder/info): recording, thread_running, backlog and max_backlog (events queued for the database), migration_in_progress, migration_is_live and db_in_default_location. A growing backlog or recording=false explains missing history.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("recorder/info", Value::Null).await },
    );

    r.tool(
        "get_recorder_database_usage",
        "Get how much space the recorder database uses via the WebSocket API (recorder/database_usage, Home Assistant 2026.12+, requires an admin token): { generated_at, duration, total_bytes, free_bytes, wal_bytes, tables, entities, statistics } with the estimated size per table, per entity (states) and per statistic. Returns the last report; with refresh=true the database is analyzed first, which can take a while on a large database. Use it to find the entities that bloat the database.",
        shape(vec![(
            "refresh",
            boolean().optional().describe("Analyze the database now instead of returning the last report (default false)"),
        )]),
        |ctx, args| async move {
            ctx.ws
                .command_defined("recorder/database_usage", Value::Object(defined(&args, &["refresh"])))
                .await
        },
    );

    r.tool(
        "list_timer_list_timers",
        "List the timers of a timer list entity via the WebSocket API (timer_list/item/list, Home Assistant 2026.12+) — e.g. the timers of a voice assistant. Returns { timers: [{ timer_id, name, status, created_duration, total_duration, created_at, finishes_at, paused_remaining, ended_at, remaining }] } with durations in seconds. Read-only.",
        shape(vec![(
            "entity_id",
            string().describe("A timer_list.* entity id"),
        )]),
        |ctx, args| async move {
            ctx.ws
                .command_defined("timer_list/item/list", Value::Object(defined(&args, &["entity_id"])))
                .await
        },
    );

    r.tool(
        "validate_automation_config",
        "Validate trigger, condition and/or action snippets against Home Assistant's own schemas via the WebSocket API (validate_config) WITHOUT saving or running anything. Pass any of triggers, conditions, actions in the same shape as in automations.yaml (a single item or a list); sections you omit are not checked. Returns { valid, triggers?, conditions?, actions? } where each section is { valid, error } and error is HA's message (unknown option, bad template, invalid device trigger, ...). Run this before upsert_automation.",
        shape(vec![
            (
                "triggers",
                unknown()
                    .optional()
                    .describe("Trigger(s), e.g. [{ trigger: 'state', entity_id: 'light.kitchen', to: 'on' }]"),
            ),
            (
                "conditions",
                unknown().optional().describe(
                    "Condition(s), e.g. [{ condition: 'state', entity_id: 'light.kitchen', state: 'on' }]",
                ),
            ),
            (
                "actions",
                unknown().optional().describe(
                    "Action(s), e.g. [{ action: 'light.turn_on', target: { entity_id: 'light.kitchen' } }]",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            for key in ["triggers", "conditions", "actions"] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            if payload.is_empty() {
                return Err(Error::new(
                    "Provide at least one of 'triggers', 'conditions' or 'actions' to validate",
                ));
            }
            let result = or_empty_object(
                ctx.ws
                    .command("validate_config", Value::Object(payload))
                    .await?,
            );
            let entries = own_entries(&result);
            let mut valid = true;
            for (_, section) in &entries {
                if !truthy(read(section, "valid")?) {
                    valid = false;
                    break;
                }
            }
            let mut out = Map::new();
            out.insert("valid".into(), json!(valid));
            for (k, v) in entries {
                out.insert(k, v);
            }
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "test_condition",
        "Evaluate ONE condition against live Home Assistant state right now via the WebSocket API (test_condition) and return { result: true|false, template_errors? }. Nothing is executed or changed — use it to check whether a state/numeric_state/template/time/sun/zone/and/or/not condition would pass at this moment, or why a template condition errors. Optional variables are exposed to templates (e.g. a mock 'trigger' object). Invalid conditions return HA's validation error. Requires an admin token.",
        shape(vec![
            (
                "condition",
                record().describe(
                    "A single condition, e.g. { condition: 'numeric_state', entity_id: 'sensor.temp', above: 20 }",
                ),
            ),
            (
                "variables",
                record()
                    .optional()
                    .describe("Variables available to templates in the condition"),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            payload.insert(
                "condition".into(),
                args.get("condition").cloned().unwrap_or(Value::Null),
            );
            if let Some(v) = args.get("variables") {
                payload.insert("variables".into(), v.clone());
            }
            ctx.ws.command_defined("test_condition", Value::Object(payload)).await
        },
    );

    r.tool(
        "get_entity_sources",
        "Find which integration provides each entity via the WebSocket API (entity/source): rows of { entity_id, integration }. Covers entities set up through an integration platform, including ones missing from the entity registry. Filter by entity_ids or integration, otherwise every entity is returned.",
        shape(vec![
            (
                "entity_ids",
                array(string()).optional().describe("Only these entity_ids"),
            ),
            (
                "integration",
                string().optional().describe(
                    "Only entities provided by this integration domain, e.g. 'template', 'mqtt'",
                ),
            ),
        ]),
        |ctx, args| async move {
            let sources = or_empty_object(ctx.ws.command_bare("entity/source").await?);
            let wanted = args.strings("entity_ids");
            let integration = args.str("integration").filter(|s| !s.is_empty());
            let mut entities = Vec::new();
            for (entity_id, source) in own_entries(&sources) {
                let provided = match chain(&source, "domain") {
                    None | Some(Value::Null) => Value::Null,
                    Some(v) => v.clone(),
                };
                if let Some(wanted) = &wanted {
                    if !wanted.contains(&entity_id) {
                        continue;
                    }
                }
                if let Some(integration) = integration {
                    if !matches!(&provided, Value::String(s) if s == integration) {
                        continue;
                    }
                }
                entities.push(json!({"entity_id": entity_id, "integration": provided}));
            }
            Ok(json!({"count": entities.len(), "entities": entities}))
        },
    );

    r.tool(
        "list_target_components",
        "List which triggers, conditions or services can be used with the entities in a target, via the WebSocket API (get_triggers_for_target / get_conditions_for_target / get_services_for_target). Resolves the target (entities, devices, areas, floors, labels) like an action's target: block and returns the sorted ids of every component that applies to at least one resulting entity, e.g. 'light.turn_on'. Use it to find valid trigger/condition/action types when authoring automations for an area or device.",
        shape(vec![
            (
                "kind",
                string_enum(&["triggers", "conditions", "services"]).describe("What to list"),
            ),
            ("target", target_schema()),
            (
                "expand_group",
                boolean()
                    .optional()
                    .describe("Expand group entities into their members (HA default true)"),
            ),
        ]),
        |ctx, args| async move {
            let payload = target_payload(&args, args.bool("expand_group"), None)?;
            let kind = args.req("kind");
            let command = match kind {
                "triggers" => "get_triggers_for_target",
                "conditions" => "get_conditions_for_target",
                _ => "get_services_for_target",
            };
            let result = or_empty_list(ctx.ws.command(command, payload).await?);
            let mut items = spread(&result, "(result ?? [])")?;
            sort_default(&mut items);
            Ok(json!({"kind": kind, "count": items.len(), "items": items}))
        },
    );

    r.tool(
        "resolve_target",
        "Resolve a target to the concrete entities, devices and areas it refers to via the WebSocket API (extract_from_target) — what an action's target: block would actually hit. Returns referenced_entities, referenced_devices, referenced_areas and missing_devices/missing_areas/missing_floors/missing_labels (ids that do not exist). Use explain_target to see which part of the target contributes which entities.",
        shape(vec![
            ("target", target_schema()),
            (
                "expand_group",
                boolean()
                    .optional()
                    .describe("Expand group entities into their members (HA default false)"),
            ),
            (
                "primary_entities_only",
                boolean().optional().describe(
                    "Skip config/diagnostic entities reached through a device or area (HA default true)",
                ),
            ),
        ]),
        |ctx, args| async move {
            let payload = target_payload(
                &args,
                args.bool("expand_group"),
                args.bool("primary_entities_only"),
            )?;
            ctx.ws.command_defined("extract_from_target", payload).await
        },
    );

    r.tool(
        "explain_target",
        "Explain how a target resolves via the WebSocket API (explain_target): for each included item (entity, device, area, floor, label) the entities it contributes, and for each exclude the entities it removed. Returns { includes: [{ type, id, entities, referenced_areas, referenced_devices }], excludes: [{ type, id, removed }] }. An exclude whose removed list is empty has no effect. Useful for debugging why an action hits too many or too few entities.",
        shape(vec![
            ("target", target_schema()),
            (
                "expand_group",
                boolean()
                    .optional()
                    .describe("Expand group entities into their members (HA default true)"),
            ),
            (
                "primary_entities_only",
                boolean().optional().describe(
                    "Skip config/diagnostic entities reached through a device or area (HA default true)",
                ),
            ),
        ]),
        |ctx, args| async move {
            let payload = target_payload(
                &args,
                args.bool("expand_group"),
                args.bool("primary_entities_only"),
            )?;
            ctx.ws.command_defined("explain_target", payload).await
        },
    );

    r.tool(
        "slugify_text",
        "Slugify text exactly the way Home Assistant does via the WebSocket API (slugify): lowercase, transliterated, non-alphanumerics to underscores. Returns { slug }. Use it to predict the entity_id of a UI-created automation, script or helper from its name (e.g. 'Kitchen Light On' -> automation.kitchen_light_on) before referencing it.",
        shape(vec![(
            "text",
            string().describe("Text to slugify, e.g. an automation alias"),
        )]),
        |ctx, args| async move {
            ctx.ws
                .command_defined("slugify", json!({"text": args.req("text")}))
                .await
        },
    );

    r.tool(
        "list_device_automations",
        "List the device triggers, conditions or actions an integration offers for a device via the WebSocket API (device_automation/trigger|condition|action/list). Each item is a ready-to-use device trigger/condition/action config (domain, device_id, type, entity_id where applicable, plus metadata). Use get_device_automation_capabilities for the extra options an item accepts. Errors if the device does not exist.",
        shape(vec![
            ("kind", device_kind()),
            (
                "device_id",
                string().describe("Device registry id, as returned by list_devices"),
            ),
        ]),
        |ctx, args| async move {
            let kind = args.req("kind");
            let device_id = args.req("device_id");
            let command = match kind {
                "trigger" => "device_automation/trigger/list",
                "condition" => "device_automation/condition/list",
                _ => "device_automation/action/list",
            };
            let automations = or_empty_list(
                ctx.ws
                    .command(command, json!({"device_id": device_id}))
                    .await?,
            );
            let mut out = Map::new();
            out.insert("device_id".into(), json!(device_id));
            out.insert("kind".into(), json!(kind));
            if let Some(count) = length_of(&automations) {
                out.insert("count".into(), count);
            }
            out.insert("automations".into(), automations);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_device_automation_capabilities",
        "Get the extra options a device trigger, condition or action accepts via the WebSocket API (device_automation/trigger|condition|action/capabilities): returns { extra_fields: [...] } describing additional fields such as 'for' durations or above/below thresholds, or {} if there are none. Pass an item returned by list_device_automations.",
        shape(vec![
            ("kind", device_kind()),
            (
                "automation",
                record().describe(
                    "One item exactly as returned by list_device_automations (platform/domain/device_id/type/...)",
                ),
            ),
        ]),
        |ctx, args| async move {
            let automation = args.get("automation").cloned().unwrap_or(Value::Null);
            let (command, key) = match args.req("kind") {
                "trigger" => ("device_automation/trigger/capabilities", "trigger"),
                "condition" => ("device_automation/condition/capabilities", "condition"),
                _ => ("device_automation/action/capabilities", "action"),
            };
            let mut payload = Map::new();
            payload.insert(key.into(), automation);
            ctx.ws.command_defined(command, Value::Object(payload)).await
        },
    );

    r.tool(
        "get_sensor_convertible_units",
        "List the units a sensor device class can be converted between via the WebSocket API (sensor/device_class_convertible_units), e.g. energy -> Wh, kWh, MWh, MJ... Returns { device_class, units }; units is empty when the device class has no unit conversion. These are the units a user may pick as a sensor's display unit.",
        shape(vec![(
            "device_class",
            string().describe("Sensor device class, e.g. 'energy', 'temperature', 'power'"),
        )]),
        |ctx, args| async move {
            let device_class = args.req("device_class");
            let res = ctx
                .ws
                .command(
                    "sensor/device_class_convertible_units",
                    json!({"device_class": device_class}),
                )
                .await?;
            Ok(json!({"device_class": device_class, "units": list_or_default(chain(&res, "units"))}))
        },
    );

    r.tool(
        "list_numeric_sensor_device_classes",
        "List the sensor device classes that report numeric values via the WebSocket API (sensor/numeric_device_classes), sorted. Sensors of these classes can have a state_class and unit_of_measurement; non-numeric ones (enum, date, timestamp, ...) cannot. Returns { count, device_classes }.",
        shape(vec![]),
        |ctx, _args| async move {
            let res = ctx.ws.command_bare("sensor/numeric_device_classes").await?;
            let classes = list_or_default(chain(&res, "numeric_device_classes"));
            let mut items = spread(&classes, "((intermediate value) ?? [])")?;
            sort_default(&mut items);
            Ok(json!({"count": items.len(), "device_classes": items}))
        },
    );

    r.tool(
        "get_weather_convertible_units",
        "List the units weather entities can be converted between via the WebSocket API (weather/convertible_units): { units: { pressure_unit, temperature_unit, visibility_unit, precipitation_unit, wind_speed_unit } }, each a sorted list — the valid values for a weather entity's unit options.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("weather/convertible_units", Value::Null).await },
    );

    r.tool(
        "get_logbook_events",
        "Get logbook events through the WebSocket API (logbook/get_events). Compared to get_logbook it can also filter by device_ids; context_id finds everything caused by one context (e.g. the automation run or user action behind a state change — take it from a state's context or get_trace_contexts), and cannot be combined with entity_ids/device_ids. Rows have 'when' as an ISO timestamp, the entity_id/domain and state or message, and context_* fields. start_time is required; end_time defaults to now. Unlike get_logbook, entity names are not filled in, and (like get_logbook) state changes of continuous sensors are omitted.",
        shape(vec![
            (
                "start_time",
                string().describe("ISO 8601 start timestamp, e.g. '2026-06-01T00:00:00+02:00'"),
            ),
            (
                "end_time",
                string().optional().describe("ISO 8601 end timestamp (default now)"),
            ),
            (
                "entity_ids",
                array(string())
                    .optional()
                    .describe("Only events for these entities"),
            ),
            (
                "device_ids",
                array(string())
                    .optional()
                    .describe("Only events for these device ids"),
            ),
            (
                "context_id",
                string().optional().describe(
                    "Only events with this context id; not combinable with entity_ids/device_ids",
                ),
            ),
        ]),
        |ctx, args| async move {
            let entity_ids = args.get("entity_ids").filter(|v| v.is_array());
            let device_ids = args.get("device_ids").filter(|v| v.is_array());
            let non_empty = |v: Option<&Value>| {
                v.and_then(Value::as_array)
                    .is_some_and(|items| !items.is_empty())
            };
            if args.str("context_id").is_some_and(|c| !c.is_empty())
                && (non_empty(entity_ids) || non_empty(device_ids))
            {
                return Err(Error::new(
                    "context_id cannot be combined with entity_ids or device_ids",
                ));
            }
            let mut payload = Map::new();
            payload.insert("start_time".into(), json!(args.req("start_time")));
            for key in ["end_time", "entity_ids", "device_ids", "context_id"] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            let list =
                or_empty_list(ctx.ws.command("logbook/get_events", Value::Object(payload)).await?);
            let Value::Array(items) = &list else {
                return Err(not_a_function("list.map"));
            };
            let mut events = Vec::new();
            for event in items {
                let mut row = Map::new();
                for (k, v) in own_entries(event) {
                    row.insert(k, v);
                }
                match read(event, "when")? {
                    Some(Value::Number(_)) => {
                        row.insert("when".into(), iso(read(event, "when")?)?);
                    }
                    Some(v) => {
                        row.insert("when".into(), v.clone());
                    }
                    None => {}
                }
                events.push(Value::Object(row));
            }
            Ok(json!({"count": events.len(), "events": events}))
        },
    );
}
