use crate::prelude::*;

const ENABLE_NOTE: &str = "Enabled entities are not available immediately: Home Assistant loads them after the config entry reloads ('reload_delay' seconds, usually 30) or after a restart where 'require_restart' is set.";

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

fn items<'a>(list: &'a Value, method: &str, name: &str) -> Result<&'a Vec<Value>> {
    match list {
        Value::Array(a) => Ok(a),
        Value::Null => Err(Error::named(
            "TypeError",
            format!("Cannot read properties of null (reading '{method}')"),
        )),
        _ => Err(Error::named(
            "TypeError",
            format!("{name}.{method} is not a function"),
        )),
    }
}

fn domain_of_value(v: Option<&Value>) -> Result<String> {
    match v {
        Some(Value::String(s)) => Ok(domain_of(s).to_string()),
        None => Err(Error::named(
            "TypeError",
            "Cannot read properties of undefined (reading 'split')",
        )),
        Some(Value::Null) => Err(Error::named(
            "TypeError",
            "Cannot read properties of null (reading 'split')",
        )),
        Some(_) => Err(Error::named(
            "TypeError",
            "entityId.split is not a function",
        )),
    }
}

fn template(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(v) => to_js_string(v),
    }
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_registry_entities",
        "List ALL registered entities from the entity registry via the WebSocket API — including disabled and currently-unavailable entities that GET /api/states (list_entities) omits. Includes name, platform, area_id, device_id, entity_category and disabled_by. Optionally filter by domain.",
        shape(vec![
            (
                "domain",
                string()
                    .optional()
                    .describe("Only entities in this domain, e.g. 'light', 'sensor'"),
            ),
            (
                "include_disabled",
                boolean()
                    .optional()
                    .describe("Include disabled entities (default true)"),
            ),
        ]),
        |ctx, args| async move {
            let list = ctx.ws.command_bare("config/entity_registry/list").await?;
            let domain = args.str("domain").filter(|d| !d.is_empty());
            let drop_disabled = args.bool("include_disabled") == Some(false);
            let mut rows: Vec<&Value> = Vec::new();
            if domain.is_some() || drop_disabled {
                rows = items(&list, "filter", "rows")?.iter().collect();
            }
            if let Some(domain) = domain {
                let mut kept = Vec::new();
                for e in rows {
                    if domain_of_value(read(e, "entity_id")?)? == domain {
                        kept.push(e);
                    }
                }
                rows = kept;
            }
            if drop_disabled {
                let mut kept = Vec::new();
                for e in rows {
                    if !truthy(read(e, "disabled_by")?) {
                        kept.push(e);
                    }
                }
                rows = kept;
            }
            if domain.is_none() && !drop_disabled {
                rows = items(&list, "map", "rows")?.iter().collect();
            }
            let mut entities = Vec::new();
            for e in rows {
                let mut row = Map::new();
                if let Some(id) = read(e, "entity_id")? {
                    row.insert("entity_id".into(), id.clone());
                }
                let name = present(prop(e, "name")).or_else(|| present(prop(e, "original_name")));
                row.insert("name".into(), or_null(name));
                for key in [
                    "platform",
                    "area_id",
                    "device_id",
                    "entity_category",
                    "disabled_by",
                    "hidden_by",
                ] {
                    row.insert(key.into(), or_null(prop(e, key)));
                }
                entities.push(Value::Object(row));
            }
            Ok(json!({"count": entities.len(), "entities": entities}))
        },
    );

    r.tool(
        "rename_entity",
        "Rename an entity in the entity registry via the WebSocket API (config/entity_registry/update). Set 'name' to override the friendly name (pass null to revert to the integration's original_name) and/or 'new_entity_id' to change the entity_id itself (must keep the same domain). At least one of name or new_entity_id is required. This edits registry config only — it does not control any device. Returns the updated entity_entry.",
        shape(vec![
            (
                "entity_id",
                string().describe("Current entity_id to rename, e.g. 'cover.storen_wohnzimmer_links'"),
            ),
            (
                "name",
                string()
                    .nullable()
                    .optional()
                    .describe("New friendly name; null reverts to the integration's original_name"),
            ),
            (
                "new_entity_id",
                string()
                    .optional()
                    .describe("New entity_id; must keep the same domain, e.g. 'cover.wohnzimmer_links'"),
            ),
        ]),
        |ctx, args| async move {
            let entity_id = args.req("entity_id");
            if !args.has("name") && !args.has("new_entity_id") {
                return Err(Error::new(
                    "Provide at least one of 'name' or 'new_entity_id' to rename the entity",
                ));
            }
            if let Some(new_id) = args.str("new_entity_id") {
                if domain_of(new_id) != domain_of(entity_id) {
                    return Err(Error::new(format!(
                        "new_entity_id must stay in the '{}' domain (got '{new_id}')",
                        domain_of(entity_id)
                    )));
                }
            }
            let mut payload = Map::new();
            payload.insert("entity_id".into(), json!(entity_id));
            for key in ["name", "new_entity_id"] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            ctx.ws
                .command_defined("config/entity_registry/update", Value::Object(payload))
                .await
        },
    );

    r.tool(
        "set_entity_enabled",
        "Enable or disable one or more entities in the entity registry via the WebSocket API (config/entity_registry/update with disabled_by = null to enable, 'user' to disable). This edits registry config only — it does not control any device. Each entity is updated independently: a failure on one is reported in its row and the rest still run. Enabling is NOT instant — HA only loads and starts polling a re-enabled entity after its config entry reloads (see 'reload_delay', usually 30 seconds) or, for integrations that cannot be unloaded, after a full restart ('require_restart'). Re-read list_registry_entities or list_entities after that delay.",
        shape(vec![
            (
                "entity_ids",
                array(string())
                    .min(1)
                    .describe("entity_id(s) to enable or disable, e.g. ['sensor.temp', 'light.kitchen']"),
            ),
            (
                "enabled",
                boolean().describe(
                    "true to enable (disabled_by null), false to disable (disabled_by 'user')",
                ),
            ),
        ]),
        |ctx, args| async move {
            let enabled = args.bool("enabled").unwrap_or(false);
            let entity_ids = args.strings("entity_ids").unwrap_or_default();
            let mut results: Vec<Value> = Vec::new();
            for entity_id in &entity_ids {
                let disabled_by = if enabled { Value::Null } else { json!("user") };
                let outcome = ctx
                    .ws
                    .command(
                        "config/entity_registry/update",
                        json!({"entity_id": entity_id, "disabled_by": disabled_by}),
                    )
                    .await;
                match outcome {
                    Ok(res) => {
                        let entry = present(prop(&res, "entity_entry")).unwrap_or(&res);
                        let mut row = Map::new();
                        row.insert("entity_id".into(), json!(entity_id));
                        row.insert("ok".into(), json!(true));
                        row.insert("disabled_by".into(), or_null(prop(entry, "disabled_by")));
                        if truthy(prop(&res, "require_restart")) {
                            row.insert("require_restart".into(), json!(true));
                        }
                        if let Some(delay) = prop(&res, "reload_delay") {
                            row.insert("reload_delay".into(), delay.clone());
                        }
                        results.push(Value::Object(row));
                    }
                    Err(e) => results.push(json!({
                        "entity_id": entity_id,
                        "ok": false,
                        "error": e.to_string(),
                    })),
                }
            }
            let failed = results
                .iter()
                .filter(|r| prop(r, "ok") != Some(&json!(true)))
                .count();
            let mut payload = Map::new();
            payload.insert("enabled".into(), json!(enabled));
            payload.insert("count".into(), json!(results.len()));
            payload.insert("succeeded".into(), json!(results.len() - failed));
            payload.insert("failed".into(), json!(failed));
            let note = enabled && failed < results.len();
            payload.insert("results".into(), Value::Array(results));
            if note {
                payload.insert("note".into(), json!(ENABLE_NOTE));
            }
            Ok(Value::Object(payload))
        },
    );

    r.tool(
        "remove_entity",
        "Remove an orphaned entity from the entity registry via the WebSocket API (config/entity_registry/remove). Only for leftover entries no integration provides any more — e.g. a deleted template entity or a stale device entity shown as restored/unavailable. Refuses to remove an entity that is still provided by a loaded integration (it has a live state that is not marked 'restored'); remove or reconfigure that integration instead. This deletes registry config only — it does not control any device — and cannot be undone.",
        shape(vec![(
            "entity_id",
            string().describe("entity_id to remove, e.g. 'light.licht_keller_wc'"),
        )]),
        |ctx, args| async move {
            let entity_id = args.req("entity_id");
            let states = ctx.ws.command_bare("get_states").await?;
            let mut found: Option<&Value> = None;
            for s in items(&states, "find", "states")? {
                if read(s, "entity_id")?.and_then(Value::as_str) == Some(entity_id) {
                    found = Some(s);
                    break;
                }
            }
            if let Some(state) = found {
                let restored = prop(state, "attributes").and_then(|a| prop(a, "restored"));
                if restored != Some(&json!(true)) {
                    return Err(Error::new(format!(
                        "{entity_id} is still provided by a loaded integration (state '{}'), so it is not orphaned and was not removed. Remove it from its integration or config first.",
                        template(prop(state, "state"))
                    )));
                }
            }
            ctx.ws
                .command("config/entity_registry/remove", json!({"entity_id": entity_id}))
                .await?;
            Ok(json!({"removed": entity_id}))
        },
    );

    r.tool(
        "rename_device",
        "Rename a device in the device registry via the WebSocket API (config/device_registry/update). Set 'name_by_user' to override the device name (pass null to revert to the integration's name) and/or 'area_id' to move it to another area (pass null to clear the area). At least one of name_by_user or area_id is required. Entities with has_entity_name derive their friendly names from the device name, so this is how to fix their display names. This edits registry config only — it does not control any device. Returns the updated device entry.",
        shape(vec![
            (
                "device_id",
                string().describe("Device registry id, as returned by list_devices"),
            ),
            (
                "name_by_user",
                string()
                    .nullable()
                    .optional()
                    .describe("New user-facing device name; null reverts to the integration's name"),
            ),
            (
                "area_id",
                string()
                    .nullable()
                    .optional()
                    .describe("Area to assign, as returned by list_areas; null clears the area"),
            ),
        ]),
        |ctx, args| async move {
            if !args.has("name_by_user") && !args.has("area_id") {
                return Err(Error::new(
                    "Provide at least one of 'name_by_user' or 'area_id' to update the device",
                ));
            }
            let mut payload = Map::new();
            payload.insert("device_id".into(), json!(args.req("device_id")));
            for key in ["name_by_user", "area_id"] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            ctx.ws
                .command_defined("config/device_registry/update", Value::Object(payload))
                .await
        },
    );

    r.tool(
        "list_devices",
        "List devices from the device registry via the WebSocket API (id, name, name_by_user, manufacturer, model, area_id, config_entries). 'name' is the effective name (name_by_user if set, else the integration's name); 'name_by_user' is the user override or null; 'config_entries' are the entry_ids of the integrations providing the device (see list_config_entries). Useful for grouping entities by physical device when writing automations.",
        shape(vec![]),
        |ctx, _args| async move {
            let list = ctx.ws.command_bare("config/device_registry/list").await?;
            let mut devices = Vec::new();
            for d in items(&list, "map", "list")? {
                let mut row = Map::new();
                if let Some(id) = read(d, "id")? {
                    row.insert("id".into(), id.clone());
                }
                let name = present(prop(d, "name_by_user")).or_else(|| present(prop(d, "name")));
                row.insert("name".into(), or_null(name));
                row.insert("name_by_user".into(), or_null(prop(d, "name_by_user")));
                row.insert("manufacturer".into(), or_null(prop(d, "manufacturer")));
                row.insert("model".into(), or_null(prop(d, "model")));
                row.insert("area_id".into(), or_null(prop(d, "area_id")));
                row.insert(
                    "config_entries".into(),
                    present(prop(d, "config_entries"))
                        .cloned()
                        .unwrap_or_else(|| json!([])),
                );
                devices.push(Value::Object(row));
            }
            Ok(json!({"count": devices.len(), "devices": devices}))
        },
    );

    r.tool(
        "list_areas",
        "List areas from the area registry via the WebSocket API (area_id, name, floor_id, icon). Areas group devices and entities by room or location.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("config/area_registry/list", Value::Null).await },
    );

    r.tool(
        "list_labels",
        "List labels from the label registry via the WebSocket API (label_id, name, color, icon). Labels are cross-cutting tags applied to entities, devices and areas.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("config/label_registry/list", Value::Null).await },
    );
}
