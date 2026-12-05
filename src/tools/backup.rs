use crate::js::ordered_keys;
use crate::prelude::*;

const JOB_NOTE: &str = "The backup runs in the background; poll list_backups until state is idle and check last_action_event for the outcome.";
const RESTORE_NOTE: &str = "Home Assistant is restarting to restore this backup. The connection normally drops now; wait for it to come back and verify with get_config.";

fn folder() -> S {
    string_enum(&["share", "addons/local", "ssl", "media"])
        .describe("Supervisor folder: share, addons/local, ssl or media")
}

fn retention() -> S {
    object(vec![
        (
            "copies",
            int()
                .min(1)
                .nullable()
                .optional()
                .describe("Keep this many backups"),
        ),
        (
            "days",
            int()
                .min(1)
                .nullable()
                .optional()
                .describe("Keep backups this many days"),
        ),
    ])
    .describe("null (or omitted) means no limit for that field")
}

fn prop<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object().and_then(|m| m.get(key))
}

fn present(v: Option<&Value>) -> Option<&Value> {
    v.filter(|v| !v.is_null())
}

fn or_null(v: Option<&Value>) -> Value {
    present(v).cloned().unwrap_or(Value::Null)
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn read<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Value>> {
    if v.is_null() {
        return Err(Error::named(
            "TypeError",
            format!("Cannot read properties of null (reading '{key}')"),
        ));
    }
    Ok(prop(v, key))
}

fn length(v: Option<&Value>) -> Option<Value> {
    match v {
        Some(Value::Array(a)) => Some(json!(a.len())),
        Some(Value::String(s)) => Some(json!(s.encode_utf16().count())),
        Some(o @ Value::Object(_)) => prop(o, "length").cloned(),
        _ => None,
    }
}

fn entries(v: &Value) -> Vec<(String, Value)> {
    match v {
        Value::Object(m) => ordered_keys(m)
            .into_iter()
            .map(|k| (k.clone(), m[k].clone()))
            .collect(),
        Value::Array(a) => a
            .iter()
            .enumerate()
            .map(|(i, x)| (i.to_string(), x.clone()))
            .collect(),
        Value::String(s) => s
            .chars()
            .enumerate()
            .map(|(i, c)| (i.to_string(), Value::String(c.to_string())))
            .collect(),
        _ => Vec::new(),
    }
}

fn spread(v: Option<&Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(v) = present(v) {
        if !matches!(v, Value::Object(_)) {
            for (k, x) in entries(v) {
                out.insert(k, x);
            }
        } else if let Value::Object(m) = v {
            for k in ordered_keys(m) {
                out.insert(k.clone(), m[k].clone());
            }
        }
    }
    out
}

fn has_entries(v: Option<&Value>) -> bool {
    truthy(v) && v.is_some_and(|v| !entries(v).is_empty())
}

fn summarize(b: &Value) -> Result<Value> {
    let mut row = Map::new();
    let mut put = |key: &str, value: Option<&Value>| {
        if let Some(v) = value {
            row.insert(key.to_string(), v.clone());
        }
    };
    put("backup_id", read(b, "backup_id")?);
    put("name", prop(b, "name"));
    put("date", prop(b, "date"));
    put(
        "homeassistant_version",
        Some(&or_null(prop(b, "homeassistant_version"))),
    );
    put("homeassistant_included", prop(b, "homeassistant_included"));
    put("database_included", prop(b, "database_included"));
    put(
        "folders",
        Some(&present(prop(b, "folders")).cloned().unwrap_or(json!([]))),
    );
    let addons = match present(prop(b, "addons")) {
        None => Vec::new(),
        Some(Value::Array(items)) => {
            let mut slugs = Vec::new();
            for a in items {
                slugs.push(read(a, "slug")?.cloned().unwrap_or(Value::Null));
            }
            slugs
        }
        Some(_) => {
            return Err(Error::named(
                "TypeError",
                "(b.addons ?? []).map is not a function",
            ))
        }
    };
    put("addons", Some(&Value::Array(addons)));
    put(
        "agents",
        Some(&present(prop(b, "agents")).cloned().unwrap_or(json!({}))),
    );
    put(
        "with_automatic_settings",
        Some(&or_null(prop(b, "with_automatic_settings"))),
    );
    for key in ["failed_addons", "failed_agent_ids", "failed_folders"] {
        let v = prop(b, key);
        if truthy(length(v).as_ref()) {
            put(key, v);
        }
    }
    Ok(Value::Object(row))
}

fn date_of(v: &Value) -> String {
    match present(prop(v, "date")) {
        None => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => to_js_string(other),
    }
}

fn take_job(res: &Value) -> Value {
    or_null(prop(res, "backup_job_id"))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_backups",
        "List stored backups and the backup manager's status via the WebSocket API (backup/info). Returns { count, state, last_action_event, last/next automatic backup times, agent_errors?, backups } with backups newest first: backup_id, name, date, homeassistant_version, what it includes (homeassistant_included, database_included, folders, addons as slugs), agents (per backup location: protected = encrypted, size in bytes) and with_automatic_settings. state is 'idle' when nothing is running ('create_backup', 'restore_backup', ... otherwise) — poll it after create_backup. agent_errors names locations that could not be read. Requires an admin token.",
        shape(vec![]),
        |ctx, _args| async move {
            let info = ctx.ws.command_bare("backup/info").await?;
            let info = if info.is_null() { json!({}) } else { info };
            let mut list: Vec<Value> = match present(prop(&info, "backups")) {
                None => Vec::new(),
                Some(Value::Array(a)) => a.clone(),
                Some(Value::String(s)) => s
                    .chars()
                    .map(|c| Value::String(c.to_string()))
                    .collect(),
                Some(_) => {
                    return Err(Error::named(
                        "TypeError",
                        "(info.backups ?? []) is not iterable",
                    ))
                }
            };
            if list.len() >= 2 {
                if list.iter().any(Value::is_null) {
                    return Err(Error::named(
                        "TypeError",
                        "Cannot read properties of null (reading 'date')",
                    ));
                }
                list.sort_by(|a, b| locale_compare(&date_of(b), &date_of(a)));
            }
            let mut backups = Vec::new();
            for b in &list {
                backups.push(summarize(b)?);
            }
            let mut out = Map::new();
            out.insert("count".into(), json!(backups.len()));
            if let Some(state) = prop(&info, "state") {
                out.insert("state".into(), state.clone());
            }
            out.insert(
                "last_action_event".into(),
                or_null(prop(&info, "last_action_event")),
            );
            for key in [
                "last_attempted_automatic_backup",
                "last_completed_automatic_backup",
                "next_automatic_backup",
            ] {
                out.insert(key.into(), or_null(prop(&info, key)));
            }
            out.insert(
                "next_automatic_backup_additional".into(),
                present(prop(&info, "next_automatic_backup_additional"))
                    .cloned()
                    .unwrap_or(json!(false)),
            );
            let agent_errors = prop(&info, "agent_errors");
            if has_entries(agent_errors) {
                out.insert("agent_errors".into(), or_null(agent_errors));
            }
            out.insert("backups".into(), Value::Array(backups));
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_backup",
        "Get the full details of one backup via the WebSocket API (backup/details): everything list_backups shows plus the add-ons with name and version, extra_metadata, failed_addons/failed_folders and per-location agents. Returns { backup, agent_errors? }; errors if no backup location has that backup_id. Requires an admin token.",
        shape(vec![(
            "backup_id",
            string().describe("Backup id from list_backups"),
        )]),
        |ctx, args| async move {
            let backup_id = args.req("backup_id");
            let res = ctx
                .ws
                .command("backup/details", json!({"backup_id": backup_id}))
                .await?;
            let res = if res.is_null() { json!({}) } else { res };
            let backup = prop(&res, "backup");
            if !truthy(backup) {
                let reasons: Vec<String> = match present(prop(&res, "agent_errors")) {
                    None => Vec::new(),
                    Some(v) => entries(v)
                        .into_iter()
                        .map(|(a, m)| format!("{a}: {}", to_js_string(&m)))
                        .collect(),
                };
                let suffix = if reasons.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", reasons.join("; "))
                };
                return Err(Error::new(format!(
                    "Backup {backup_id} was not found in any backup location{suffix}"
                )));
            }
            let mut out = Map::new();
            out.insert("backup".into(), or_null(backup));
            let agent_errors = prop(&res, "agent_errors");
            if has_entries(agent_errors) {
                out.insert("agent_errors".into(), or_null(agent_errors));
            }
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "list_backup_agents",
        "List the backup locations (agents) Home Assistant can store backups in via the WebSocket API (backup/agents/info), e.g. backup.local, hassio.local or a cloud/NAS integration. Returns { count, agents: [{ agent_id, name }] }. The agent_id is what create_backup and restore_backup take. Requires an admin token.",
        shape(vec![]),
        |ctx, _args| async move {
            let res = ctx.ws.command_bare("backup/agents/info").await?;
            let agents = present(prop(&res, "agents"))
                .cloned()
                .unwrap_or(json!([]));
            let mut out = Map::new();
            if let Some(count) = length(Some(&agents)) {
                out.insert("count".into(), count);
            }
            out.insert("agents".into(), agents);
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_backup_config",
        "Get the automatic backup settings via the WebSocket API (backup/config/info): create_backup (agent_ids, include_addons, include_all_addons, include_database, include_folders, name), schedule (recurrence never/daily/custom_days, days, time), global retention (copies, days), per-agent settings (protected, retention), automatic_backups_configured, last_attempted/last_completed automatic backup and next_automatic_backup. The stored encryption password is NEVER returned — create_backup.password_set only says whether one is configured. Requires an admin token.",
        shape(vec![]),
        |ctx, _args| async move {
            let res = ctx.ws.command_bare("backup/config/info").await?;
            let res = if res.is_null() { json!({}) } else { res };
            let mut config = spread(prop(&res, "config"));
            if truthy(config.get("create_backup")) {
                let cb = config["create_backup"].clone();
                let password = prop(&cb, "password");
                let password_set = truthy(password);
                let mut rest = Map::new();
                for (k, v) in spread(Some(&cb)) {
                    if k != "password" {
                        rest.insert(k, v);
                    }
                }
                rest.insert("password_set".into(), json!(password_set));
                config.insert("create_backup".into(), Value::Object(rest));
            }
            Ok(json!({"config": config}))
        },
    );

    r.tool(
        "update_backup_config",
        "Change the automatic backup settings via the WebSocket API (backup/config/update); changes take effect immediately and reschedule the next backup. Provide any of: create_backup (what automatic backups contain and where they go; merged field by field), schedule, retention, agents (per-location settings, merged per agent) and automatic_backups_configured. CAUTION: schedule and retention REPLACE the whole block — omitted fields reset (schedule recurrence to 'never', retention copies/days to no limit), so always send the complete schedule (recurrence, plus days for custom_days, plus time). Current values come from get_backup_config. Requires an admin token.",
        shape(vec![
            (
                "create_backup",
                object(vec![
                    (
                        "agent_ids",
                        array(string())
                            .optional()
                            .describe("Backup locations, from list_backup_agents"),
                    ),
                    (
                        "include_addons",
                        array(string())
                            .nullable()
                            .optional()
                            .describe("Add-on slugs to include"),
                    ),
                    ("include_all_addons", boolean().optional()),
                    ("include_database", boolean().optional()),
                    (
                        "include_folders",
                        array(folder()).nullable().optional(),
                    ),
                    (
                        "name",
                        string()
                            .nullable()
                            .optional()
                            .describe("Backup name; null for the default"),
                    ),
                    (
                        "password",
                        string().nullable().optional().describe(
                            "Encryption password for automatic backups; null disables encryption",
                        ),
                    ),
                ])
                .optional()
                .describe("What automatic backups contain; only the given fields change"),
            ),
            (
                "schedule",
                object(vec![
                    (
                        "recurrence",
                        string_enum(&["never", "daily", "custom_days"]),
                    ),
                    (
                        "days",
                        array(string_enum(&[
                            "mon", "tue", "wed", "thu", "fri", "sat", "sun",
                        ]))
                        .optional()
                        .describe("Weekdays for custom_days"),
                    ),
                    (
                        "time",
                        string().nullable().optional().describe(
                            "Local time 'HH:MM' or 'HH:MM:SS'; null for the default (about 04:45)",
                        ),
                    ),
                ])
                .optional()
                .describe("When automatic backups run; replaces the whole schedule"),
            ),
            ("retention", retention().optional()),
            (
                "agents",
                record_of(object(vec![
                    (
                        "protected",
                        boolean()
                            .optional()
                            .describe("Encrypt backups stored at this location"),
                    ),
                    (
                        "retention",
                        retention()
                            .nullable()
                            .optional()
                            .describe("Per-location retention; null removes it"),
                    ),
                ]))
                .optional()
                .describe("Per-location settings keyed by agent_id"),
            ),
            (
                "automatic_backups_configured",
                boolean()
                    .optional()
                    .describe("Whether automatic backups were set up (used by the UI)"),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            for key in [
                "create_backup",
                "schedule",
                "retention",
                "agents",
                "automatic_backups_configured",
            ] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            if payload.is_empty() {
                return Err(Error::new(
                    "Provide at least one of 'create_backup', 'schedule', 'retention', 'agents' or 'automatic_backups_configured'",
                ));
            }
            let updated: Vec<Value> = payload.keys().map(|k| json!(k)).collect();
            ctx.ws
                .command("backup/config/update", Value::Object(payload))
                .await?;
            Ok(json!({"updated": updated}))
        },
    );

    r.tool(
        "create_backup",
        "Create a backup NOW via the WebSocket API (backup/generate). It copies the Home Assistant configuration (and optionally the database, folders and add-ons) to the chosen backup locations, then returns immediately with { backup_job_id } while the backup runs in the background — poll list_backups (state back to 'idle', last_action_event) for the outcome. Only one backup or restore can run at a time. Add-ons and folders are only available on Supervisor installs. Take one before risky changes such as bulk registry edits, restores or updates. Requires an admin token.",
        shape(vec![
            (
                "agent_ids",
                array(string())
                    .min(1)
                    .describe(
                        "Backup locations to store it in, from list_backup_agents, e.g. ['backup.local']",
                    ),
            ),
            (
                "name",
                string()
                    .nullable()
                    .optional()
                    .describe("Backup name (default 'Custom backup <version>')"),
            ),
            (
                "password",
                string()
                    .nullable()
                    .optional()
                    .describe("Encrypt the backup with this password; keep it, restoring needs it"),
            ),
            (
                "include_homeassistant",
                boolean()
                    .optional()
                    .describe("Include the Home Assistant configuration (default true)"),
            ),
            (
                "include_database",
                boolean()
                    .optional()
                    .describe("Include the recorder database (default true)"),
            ),
            (
                "include_folders",
                array(folder())
                    .optional()
                    .describe("Extra folders (Supervisor only)"),
            ),
            (
                "include_addons",
                array(string()).optional().describe(
                    "Add-on slugs to include (Supervisor only); exclusive with include_all_addons",
                ),
            ),
            (
                "include_all_addons",
                boolean()
                    .optional()
                    .describe("Include every add-on (Supervisor only; default false)"),
            ),
        ]),
        |ctx, args| async move {
            let has_addons = args
                .get("include_addons")
                .and_then(Value::as_array)
                .is_some_and(|a| !a.is_empty());
            if args.bool("include_all_addons") == Some(true) && has_addons {
                return Err(Error::new(
                    "Use either include_all_addons or include_addons, not both",
                ));
            }
            let mut payload = Map::new();
            for key in [
                "agent_ids",
                "name",
                "password",
                "include_homeassistant",
                "include_database",
                "include_folders",
                "include_addons",
                "include_all_addons",
            ] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            let res = ctx
                .ws
                .command("backup/generate", Value::Object(payload))
                .await?;
            Ok(json!({"backup_job_id": take_job(&res), "note": JOB_NOTE}))
        },
    );

    r.tool(
        "create_backup_with_automatic_settings",
        "Create a backup NOW using the stored automatic backup settings via the WebSocket API (backup/generate_with_automatic_settings) — same contents, locations, name and encryption as the scheduled backup (see get_backup_config; Home Assistant itself is always included), and it counts as an automatic backup for retention. Returns { backup_job_id } immediately while the backup runs in the background — poll list_backups. Fails if no backup location is configured. Requires an admin token.",
        shape(vec![]),
        |ctx, _args| async move {
            let res = ctx
                .ws
                .command_bare("backup/generate_with_automatic_settings")
                .await?;
            Ok(json!({"backup_job_id": take_job(&res), "note": JOB_NOTE}))
        },
    );

    r.tool(
        "delete_backup",
        "DELETE a backup via the WebSocket API (backup/delete). It is removed from EVERY backup location that holds it (local, cloud, NAS...) and cannot be recovered. Returns { backup_id, deleted, agent_errors } — deleted is false and agent_errors names the locations where removal failed (the backup may then still exist there, or be gone from the others). Requires an admin token.",
        shape(vec![(
            "backup_id",
            string().describe("Backup id from list_backups"),
        )]),
        |ctx, args| async move {
            let backup_id = args.req("backup_id");
            let res = ctx
                .ws
                .command("backup/delete", json!({"backup_id": backup_id}))
                .await?;
            let agent_errors = present(prop(&res, "agent_errors"))
                .cloned()
                .unwrap_or(json!({}));
            Ok(json!({
                "backup_id": backup_id,
                "deleted": entries(&agent_errors).is_empty(),
                "agent_errors": agent_errors,
            }))
        },
    );

    r.tool(
        "restore_backup",
        "RESTORE a backup via the WebSocket API (backup/restore). DESTRUCTIVE: this RESTARTS Home Assistant and OVERWRITES its current configuration (and, unless restore_database is false, its database) with the contents of the backup; anything changed since the backup was made is lost, and Home Assistant is unavailable for the restart. The WebSocket connection normally drops while it restarts, so an error such as 'closed before a result was received' can mean the restore started — wait, then check get_config. Take a fresh create_backup first unless the current state is already lost. On Core installs only the configuration and database can be restored; add-ons and folders need Supervisor. Errors if the backup is not found, the password is wrong or another backup/restore is running. Requires an admin token.",
        shape(vec![
            (
                "backup_id",
                string().describe("Backup id from list_backups"),
            ),
            (
                "agent_id",
                string().describe("The backup location to restore from, one of the agents of that backup"),
            ),
            (
                "password",
                string()
                    .optional()
                    .describe("Encryption password, required for protected backups"),
            ),
            (
                "restore_homeassistant",
                boolean()
                    .optional()
                    .describe("Restore the Home Assistant configuration (default true)"),
            ),
            (
                "restore_database",
                boolean()
                    .optional()
                    .describe("Restore the recorder database (default true)"),
            ),
            (
                "restore_folders",
                array(folder())
                    .optional()
                    .describe("Folders to restore (Supervisor only)"),
            ),
            (
                "restore_addons",
                array(string())
                    .optional()
                    .describe("Add-on slugs to restore (Supervisor only)"),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            for key in [
                "backup_id",
                "agent_id",
                "password",
                "restore_homeassistant",
                "restore_database",
                "restore_folders",
                "restore_addons",
            ] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            ctx.ws
                .command("backup/restore", Value::Object(payload))
                .await?;
            Ok(json!({
                "backup_id": args.req("backup_id"),
                "agent_id": args.req("agent_id"),
                "restore": "started",
                "note": RESTORE_NOTE,
            }))
        },
    );

    r.tool(
        "check_backup_password",
        "Check whether a password decrypts a protected backup via the WebSocket API (backup/can_decrypt_on_download). Returns { can_decrypt: true } or { can_decrypt: false } for a wrong password; errors if the backup is not found or on-the-fly decryption is not supported for it. Changes nothing — use it before restore_backup to avoid a failed restore. Requires an admin token.",
        shape(vec![
            (
                "backup_id",
                string().describe("Backup id from list_backups"),
            ),
            (
                "agent_id",
                string().describe("The backup location holding the backup"),
            ),
            ("password", string().describe("The password to test")),
        ]),
        |ctx, args| async move {
            let backup_id = args.req("backup_id");
            let agent_id = args.req("agent_id");
            let can_decrypt = match ctx
                .ws
                .command(
                    "backup/can_decrypt_on_download",
                    json!({
                        "backup_id": backup_id,
                        "agent_id": agent_id,
                        "password": args.req("password"),
                    }),
                )
                .await
            {
                Ok(_) => true,
                Err(e) if e.has_code("password_incorrect") => false,
                Err(e) => return Err(e),
            };
            Ok(json!({
                "backup_id": backup_id,
                "agent_id": agent_id,
                "can_decrypt": can_decrypt,
            }))
        },
    );

    r.tool(
        "get_supervisor_update_options",
        "Get the 'back up before updating' options of Home Assistant OS / Supervised installs via the WebSocket API (hassio/update/config/info): { add_on_backup_before_update, add_on_backup_retain_copies, core_backup_before_update }. Only available when the Supervisor integration is loaded; on Core/Container installs Home Assistant reports an unknown command. Requires an admin token.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("hassio/update/config/info", Value::Null).await },
    );

    r.tool(
        "set_supervisor_update_options",
        "Change the 'back up before updating' options of Home Assistant OS / Supervised installs via the WebSocket API (hassio/update/config/update): whether a backup is taken automatically before updating an add-on or Home Assistant Core, and how many add-on backups are kept. Only the given fields change; at least one is required. Config only — it does not install any update. Not available on Core/Container installs. Requires an admin token.",
        shape(vec![
            (
                "add_on_backup_before_update",
                boolean()
                    .optional()
                    .describe("Back up an add-on before updating it"),
            ),
            (
                "add_on_backup_retain_copies",
                int()
                    .min(1)
                    .optional()
                    .describe("How many pre-update backups to keep per add-on"),
            ),
            (
                "core_backup_before_update",
                boolean()
                    .optional()
                    .describe("Back up Home Assistant Core before updating it"),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            for key in [
                "add_on_backup_before_update",
                "add_on_backup_retain_copies",
                "core_backup_before_update",
            ] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            if payload.is_empty() {
                return Err(Error::new(
                    "Provide at least one of 'add_on_backup_before_update', 'add_on_backup_retain_copies' or 'core_backup_before_update'",
                ));
            }
            ctx.ws
                .command(
                    "hassio/update/config/update",
                    Value::Object(payload.clone()),
                )
                .await?;
            Ok(json!({"updated": payload}))
        },
    );
}
