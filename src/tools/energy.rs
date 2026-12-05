use crate::prelude::*;

const ENERGY_UNITS: [&str; 14] = [
    "Wh", "kWh", "MWh", "GWh", "TWh", "mWh", "J", "kJ", "MJ", "GJ", "cal", "kcal", "Mcal", "Gcal",
];

fn prop<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object().and_then(|m| m.get(key))
}

fn present(v: Option<&Value>) -> Option<&Value> {
    v.filter(|v| !v.is_null())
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

fn spread(v: &Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m.clone(),
        _ => Map::new(),
    }
}

fn show(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => "missing".into(),
        Some(v) => to_js_string(v),
    }
}

async fn get_prefs(ctx: &Ctx) -> Result<Value> {
    match ctx.ws.command_bare("energy/get_prefs").await {
        Ok(v) => Ok(v),
        Err(e) => {
            if e.has_code("ERR_NOT_FOUND")
                || e.to_string().to_ascii_lowercase().contains("no prefs")
            {
                Ok(json!({"energy_sources": [], "device_consumption": []}))
            } else {
                Err(e)
            }
        }
    }
}

fn list_of(prefs: &Value, key: &str, method: &str, name: &str) -> Result<Vec<Value>> {
    match present(read(prefs, key)?) {
        None => Ok(Vec::new()),
        Some(Value::Array(a)) => Ok(a.clone()),
        Some(_) => Err(Error::named(
            "TypeError",
            format!("{name}.{method} is not a function"),
        )),
    }
}

fn eligibility_reasons(state: Option<&Value>, id: &str) -> Vec<String> {
    let Some(state) = state else {
        return vec![format!("{id} not found in current states")];
    };
    let attrs = present(prop(state, "attributes"));
    let a = |key: &str| attrs.and_then(|a| prop(a, key));
    let mut reasons = Vec::new();
    if a("device_class").and_then(Value::as_str) != Some("energy") {
        reasons.push(format!(
            "device_class is {} (expected energy)",
            show(a("device_class"))
        ));
    }
    let class = a("state_class").and_then(Value::as_str);
    if class != Some("total") && class != Some("total_increasing") {
        reasons.push(format!(
            "state_class is {} (expected total or total_increasing)",
            show(a("state_class"))
        ));
    }
    let unit = a("unit_of_measurement");
    if !unit
        .and_then(Value::as_str)
        .is_some_and(|u| ENERGY_UNITS.contains(&u))
    {
        reasons.push(format!(
            "unit is {} (expected an energy unit such as kWh)",
            show(unit)
        ));
    }
    reasons
}

fn str_of(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str)
}

fn index_prop(list: Option<&Value>, i: usize, key: Option<&str>) -> Value {
    let ch;
    let item = match list {
        Some(Value::Array(a)) => a.get(i),
        Some(Value::Object(m)) => m.get(&i.to_string()),
        Some(Value::String(s)) => {
            ch = s.chars().nth(i).map(|c| Value::String(c.to_string()));
            ch.as_ref()
        }
        _ => None,
    };
    let item = present(item);
    match key {
        None => item.cloned().unwrap_or(Value::Null),
        Some(k) => present(item.and_then(|v| prop(v, k)))
            .cloned()
            .unwrap_or(Value::Null),
    }
}

fn correlate(
    result: &Value,
    prefs: &Value,
    key: &str,
    out_key: &str,
    pref_key: &str,
    stat: bool,
) -> Result<Value> {
    let issues_list = match present(read(result, key)?) {
        None => Vec::new(),
        Some(Value::Array(a)) => a.clone(),
        Some(_) => {
            return Err(Error::named(
                "TypeError",
                format!("(result.{key} ?? []).map is not a function"),
            ))
        }
    };
    let mut rows = Vec::new();
    for (i, issues) in issues_list.into_iter().enumerate() {
        let list = read(prefs, pref_key)?;
        let subject = if stat {
            index_prop(list, i, Some("stat_consumption"))
        } else {
            index_prop(list, i, None)
        };
        if issues.as_array().is_some_and(|a| !a.is_empty()) {
            let mut row = Map::new();
            row.insert(out_key.into(), subject);
            row.insert("issues".into(), issues);
            rows.push(Value::Object(row));
        }
    }
    Ok(Value::Array(rows))
}

fn upsert_source(sources: Vec<Value>, idx: Option<usize>, args: &Args, kind: &str) -> Vec<Value> {
    let mut merged = idx.map(|i| spread(&sources[i])).unwrap_or_default();
    for (k, v) in &args.0 {
        merged.insert(k.clone(), v.clone());
    }
    merged.insert("type".into(), json!(kind));
    if kind == "grid" && present(merged.get("cost_adjustment_day")).is_none() {
        merged.insert("cost_adjustment_day".into(), json!(0));
    }
    let merged = Value::Object(merged);
    match idx {
        Some(i) => sources
            .into_iter()
            .enumerate()
            .map(|(j, s)| if j == i { merged.clone() } else { s })
            .collect(),
        None => {
            let mut next = sources;
            next.push(merged);
            next
        }
    }
}

fn find_source(sources: &[Value], kind: &str, stat: Option<&str>) -> Result<Option<usize>> {
    for (i, s) in sources.iter().enumerate() {
        let ty = read(s, "type")?;
        if str_of(ty) != Some(kind) {
            continue;
        }
        match stat {
            None => return Ok(Some(i)),
            Some(want) => {
                if str_of(prop(s, "stat_energy_from")) == Some(want) {
                    return Ok(Some(i));
                }
            }
        }
    }
    Ok(None)
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_energy_prefs",
        "Get the current Energy dashboard preferences (EnergyPreferences) over the WebSocket API: energy_sources (grid/solar/battery/gas/water) and the device_consumption list shown under 'Individual devices'. Returns an empty object if energy has not been configured yet.",
        shape(vec![]),
        |ctx, _args| async move { get_prefs(&ctx).await },
    );

    r.tool(
        "save_energy_prefs",
        "Overwrite Energy dashboard preferences via energy/save_prefs (requires an admin token). Each provided key (energy_sources, device_consumption, device_consumption_water) replaces that key server-side; omitted keys are left untouched. Prefer get_energy_prefs first and send back a modified object (read-modify-write). For the common cases use add_energy_devices / remove_energy_devices / set_energy_grid_source / set_energy_solar_source instead.",
        shape(vec![(
            "prefs",
            object(vec![
                ("energy_sources", array(record()).optional()),
                ("device_consumption", array(record()).optional()),
                ("device_consumption_water", array(record()).optional()),
            ])
            .describe("Partial or full EnergyPreferences object to write"),
        )]),
        |ctx, args| async move {
            let prefs = args.get("prefs").cloned().unwrap_or_else(|| json!({}));
            ctx.ws.command_defined("energy/save_prefs", prefs).await
        },
    );

    r.tool(
        "add_energy_devices",
        "Append entities to the Energy dashboard 'Individual devices' list (device_consumption), deduping by stat_consumption and preserving energy_sources. Optionally warns about entities that are not valid energy statistics (need device_class energy, state_class total/total_increasing and an energy unit) but still adds them. Returns the added/skipped ids, any warnings, and the resulting device_consumption.",
        shape(vec![
            (
                "entity_ids",
                array(string()).describe(
                    "Entity ids to add as device_consumption stats, e.g. ['sensor.fridge_energy']",
                ),
            ),
            (
                "names",
                array(string())
                    .optional()
                    .describe("Optional display names, aligned by index with entity_ids"),
            ),
        ]),
        |ctx, args| async move {
            let entity_ids = args.strings("entity_ids").unwrap_or_default();
            let names = args.strings("names");
            let prefs = get_prefs(&ctx).await?;
            let existing = list_of(&prefs, "device_consumption", "map", "existing")?;
            let mut present_ids: Vec<String> = Vec::new();
            for d in &existing {
                if let Some(s) = read(d, "stat_consumption")?.and_then(Value::as_str) {
                    present_ids.push(s.to_string());
                }
            }

            let states: Option<Vec<Value>> = match ctx.client.get("/api/states").await {
                Ok(Value::Array(items)) if !items.iter().any(Value::is_null) => Some(items),
                _ => None,
            };

            let mut warnings = Vec::new();
            if let Some(states) = &states {
                for id in &entity_ids {
                    let state = states
                        .iter()
                        .rev()
                        .find(|s| prop(s, "entity_id").and_then(Value::as_str) == Some(id));
                    let reasons = eligibility_reasons(state, id);
                    if !reasons.is_empty() {
                        warnings.push(json!({"entity_id": id, "reasons": reasons}));
                    }
                }
            }

            let mut added = Vec::new();
            let mut skipped = Vec::new();
            let mut next = existing;
            for (i, id) in entity_ids.iter().enumerate() {
                if present_ids.contains(id) {
                    skipped.push(id.clone());
                    continue;
                }
                present_ids.push(id.clone());
                let mut entry = Map::new();
                entry.insert("stat_consumption".into(), json!(id));
                if let Some(name) = names.as_ref().and_then(|n| n.get(i)).filter(|n| !n.is_empty())
                {
                    entry.insert("name".into(), json!(name));
                }
                next.push(Value::Object(entry));
                added.push(id.clone());
            }

            let updated = ctx
                .ws
                .command("energy/save_prefs", json!({"device_consumption": next}))
                .await?;
            let mut out = Map::new();
            out.insert("added".into(), json!(added));
            out.insert("skipped".into(), json!(skipped));
            out.insert("warnings".into(), Value::Array(warnings));
            if let Some(v) = read(&updated, "device_consumption")? {
                out.insert("device_consumption".into(), v.clone());
            }
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "remove_energy_devices",
        "Remove entities from the Energy dashboard 'Individual devices' list (device_consumption) by matching stat_consumption, preserving energy_sources. Returns the removed ids and the resulting device_consumption.",
        shape(vec![(
            "entity_ids",
            array(string()).describe("Entity ids to remove from device_consumption"),
        )]),
        |ctx, args| async move {
            let remove = args.strings("entity_ids").unwrap_or_default();
            let prefs = get_prefs(&ctx).await?;
            let existing = list_of(&prefs, "device_consumption", "filter", "existing")?;
            let matches = |d: &Value| -> Result<bool> {
                Ok(read(d, "stat_consumption")?
                    .and_then(Value::as_str)
                    .is_some_and(|s| remove.iter().any(|r| r == s)))
            };
            let mut removed = Vec::new();
            for d in &existing {
                if matches(d)? {
                    removed.push(read(d, "stat_consumption")?.cloned().unwrap_or(Value::Null));
                }
            }
            let mut next = Vec::new();
            for d in &existing {
                if !matches(d)? {
                    next.push(d.clone());
                }
            }
            let updated = ctx
                .ws
                .command("energy/save_prefs", json!({"device_consumption": next}))
                .await?;
            let mut out = Map::new();
            out.insert("removed".into(), Value::Array(removed));
            if let Some(v) = read(&updated, "device_consumption")? {
                out.insert("device_consumption".into(), v.clone());
            }
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "validate_energy_prefs",
        "Run Home Assistant's energy/validate against the current preferences and return per-item issues. device_consumption, device_consumption_water and energy_sources issues are correlated with their stat_consumption / source so you can see which entity each issue belongs to. Includes the raw validation result.",
        shape(vec![]),
        |ctx, _args| async move {
            let prefs = get_prefs(&ctx).await?;
            let result = ctx.ws.command_bare("energy/validate").await?;
            let device_consumption = correlate(
                &result,
                &prefs,
                "device_consumption",
                "stat_consumption",
                "device_consumption",
                true,
            )?;
            let device_consumption_water = correlate(
                &result,
                &prefs,
                "device_consumption_water",
                "stat_consumption",
                "device_consumption_water",
                true,
            )?;
            let energy_sources = correlate(
                &result,
                &prefs,
                "energy_sources",
                "source",
                "energy_sources",
                false,
            )?;
            Ok(json!({
                "device_consumption": device_consumption,
                "device_consumption_water": device_consumption_water,
                "energy_sources": energy_sources,
                "raw": result,
            }))
        },
    );

    r.tool(
        "set_energy_grid_source",
        "Set the single grid source of the Energy dashboard (unified model: import/export stats plus optional cost/price stats), merging onto the existing grid source (unspecified fields are kept) and preserving all other energy_sources and device_consumption. Adds a grid source if none exists; cost_adjustment_day defaults to 0. To clear a field, use save_energy_prefs.",
        shape(vec![
            (
                "stat_energy_from",
                string()
                    .optional()
                    .describe("Statistic for energy imported from the grid"),
            ),
            (
                "stat_energy_to",
                string()
                    .optional()
                    .describe("Statistic for energy returned to the grid"),
            ),
            (
                "stat_cost",
                string().optional().describe("Statistic tracking import cost"),
            ),
            (
                "entity_energy_price",
                string()
                    .optional()
                    .describe("Entity providing the import price"),
            ),
            (
                "number_energy_price",
                number().optional().describe("Fixed import price per unit"),
            ),
            (
                "stat_compensation",
                string()
                    .optional()
                    .describe("Statistic tracking export compensation"),
            ),
            (
                "entity_energy_price_export",
                string()
                    .optional()
                    .describe("Entity providing the export price"),
            ),
            (
                "number_energy_price_export",
                number().optional().describe("Fixed export price per unit"),
            ),
            (
                "cost_adjustment_day",
                number().optional().describe("Daily cost adjustment (default 0)"),
            ),
            (
                "stat_rate",
                string()
                    .optional()
                    .describe("Statistic tracking the current grid energy rate"),
            ),
            (
                "power_config",
                object(vec![
                    ("stat_rate", string().optional()),
                    ("stat_rate_inverted", string().optional()),
                    ("stat_rate_from", string().optional()),
                    ("stat_rate_to", string().optional()),
                ])
                .optional()
                .describe("Live power-flow config; provide exactly one method"),
            ),
        ]),
        |ctx, args| async move {
            let prefs = get_prefs(&ctx).await?;
            let sources = list_of(&prefs, "energy_sources", "findIndex", "sources")?;
            let idx = find_source(&sources, "grid", None)?;
            let next = upsert_source(sources, idx, &args, "grid");
            ctx.ws
                .command_defined("energy/save_prefs", json!({"energy_sources": next}))
                .await
        },
    );

    r.tool(
        "set_energy_solar_source",
        "Add or update a solar production source on the Energy dashboard, upserting by stat_energy_from (unspecified fields on an existing source are kept) and preserving all other energy_sources and device_consumption.",
        shape(vec![
            (
                "stat_energy_from",
                string().describe("Statistic for solar energy production"),
            ),
            (
                "config_entry_solar_forecast",
                array(string())
                    .optional()
                    .describe("Config entry ids providing a solar production forecast"),
            ),
            (
                "stat_rate",
                string()
                    .optional()
                    .describe("Statistic tracking the current solar energy rate"),
            ),
        ]),
        |ctx, args| async move {
            let prefs = get_prefs(&ctx).await?;
            let sources = list_of(&prefs, "energy_sources", "findIndex", "sources")?;
            let idx = find_source(&sources, "solar", Some(args.req("stat_energy_from")))?;
            let next = upsert_source(sources, idx, &args, "solar");
            ctx.ws
                .command_defined("energy/save_prefs", json!({"energy_sources": next}))
                .await
        },
    );
}
