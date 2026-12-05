use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "list_statistic_ids",
        "List the long-term statistics HA records via the WebSocket API (recorder/list_statistic_ids): sensors with a state_class plus external statistics such as imported energy data. Each row has statistic_id, name, source ('recorder' for entities, otherwise the integration), statistics_unit_of_measurement (the unit the values are STORED in), display_unit_of_measurement, unit_class, mean_type (0 none, 1 arithmetic, 2 circular) and has_sum. Includes statistics of entities that no longer exist, which is how orphaned data is found.",
        shape(vec![("statistic_type", string_enum(&["mean", "sum"]).optional().describe("Only statistics that track a mean (min/max/mean) or a sum (counters, energy)")), ("search", string().optional().describe("Case-insensitive text to find in the statistic_id or name"))]),
        |ctx, args| async move {
    let mut payload = Map::new();
    if let Some(v) = args.get("statistic_type") {
        payload.insert("statistic_type".into(), v.clone());
    }
    let result = ctx
        .ws
        .command("recorder/list_statistic_ids", Value::Object(payload))
        .await?;
    let items = rows(&result, "list.filter")?;
    let needle = args.str("search").map(str::to_lowercase).unwrap_or_default();
    let mut statistics = Vec::new();
    for m in items {
        if needle.is_empty() || matches_search(m, &needle)? {
            statistics.push(summarize(m)?);
        }
    }
    Ok(json!({"count": statistics.len(), "statistics": statistics}))
        },
    );

    r.tool(
        "get_statistics_metadata",
        "Get the metadata of specific statistics via the WebSocket API (recorder/get_statistics_metadata): statistic_id, name, source, statistics_unit_of_measurement (stored unit), display_unit_of_measurement, unit_class, mean_type and has_sum. Omit statistic_ids for all of them (same result as list_statistic_ids). Unknown ids are simply left out.",
        shape(vec![("statistic_ids", array(string()).optional().describe("statistic_ids to look up, e.g. ['sensor.energy_total']"))]),
        |ctx, args| async move {
    let mut payload = Map::new();
    if let Some(v) = args.get("statistic_ids") {
        payload.insert("statistic_ids".into(), v.clone());
    }
    let result = ctx
        .ws
        .command("recorder/get_statistics_metadata", Value::Object(payload))
        .await?;
    let items = rows(&result, "list.map")?;
    let statistics = items.iter().map(summarize).collect::<Result<Vec<_>>>()?;
    Ok(json!({"count": statistics.len(), "statistics": statistics}))
        },
    );

    r.tool(
        "get_statistics",
        "Get long-term statistics time series for one or more statistic_ids via the WebSocket API (recorder/statistics_during_period) — aggregates HA keeps far longer than state history, e.g. daily energy use over a year. Returns { count, statistics: { <statistic_id>: [rows] } }; rows have start, end (and last_reset) as epoch MILLISECONDS plus the requested types: mean/min/max (measurement sensors), state/sum/change (total and total_increasing sensors such as energy), last_reset. period is the bucket size: '5minute' data only exists for the recorder's purge_keep_days (10 by default), the rest is kept indefinitely. Large ranges with fine periods are big — prefer 'day' or coarser, and restrict types.",
        shape(vec![("start_time", string().describe("ISO 8601 start of the range, e.g. '2026-06-01T00:00:00+02:00'")), ("end_time", string().optional().describe("ISO 8601 end of the range (default: now)")), ("statistic_ids", array(string()).min(1).describe("statistic_ids to fetch, e.g. ['sensor.energy_total']")), ("period", string_enum(&["5minute", "hour", "day", "week", "month", "year"]).describe("Bucket size of each row")), ("types", array(string_enum(&["change", "last_reset", "max", "mean", "min", "state", "sum"])).optional().describe("Which values to return per row (default: all that apply)")), ("units", record_of(string()).optional().describe("Convert results to these units, keyed by unit class, e.g. { energy: 'kWh', temperature: '°C' }. Default is the statistic's display unit"))]),
        |ctx, args| async move {
    let payload = defined(
        &args,
        &["start_time", "statistic_ids", "period", "end_time", "types", "units"],
    );
    let result = ctx
        .ws
        .command("recorder/statistics_during_period", Value::Object(payload))
        .await?;
    let statistics = if result.is_null() { json!({}) } else { result };
    Ok(json!({"count": keys_len(&statistics), "statistics": statistics}))
        },
    );

    r.tool(
        "get_statistic_summary",
        "Get ONE aggregate (max, mean, min and/or change) of a single statistic over a period via the WebSocket API (recorder/statistic_during_period) — e.g. 'energy used this month' or 'average temperature of the last 24 hours'. Choose the period with at most one of calendar (current or offset hour/day/week/month/year in local time), fixed_period (explicit start/end) or rolling_window (a duration back from now); with none, the whole recorded history is used. 'change' is the increase of a sum-type statistic (energy, counters). Returns { statistic_id, max?, mean?, min?, change? } or found: false for an unknown statistic_id.",
        shape(vec![("statistic_id", string().describe("The statistic_id, e.g. 'sensor.energy_total'")), ("types", array(string_enum(&["max", "mean", "min", "change"])).optional().describe("Which aggregates to return (default all four)")), ("units", record_of(string()).optional().describe("Convert results to these units, keyed by unit class, e.g. { energy: 'kWh', temperature: '°C' }. Default is the statistic's display unit")), ("calendar", object(vec![("period", string_enum(&["hour", "day", "week", "month", "year"])), ("offset", number().int().optional().describe("Whole periods from the current one; -1 is the previous period")), ("first_weekday", string_enum(&["mon", "tue", "wed", "thu", "fri", "sat", "sun"]).optional().describe("Week start for period 'week' (default mon)"))]).optional().describe("A calendar period in local time, e.g. { period: 'month', offset: -1 }")), ("fixed_period", object(vec![("start_time", string().optional().describe("ISO 8601 start; omit for the beginning")), ("end_time", string().optional().describe("ISO 8601 end; omit for now"))]).optional().describe("An explicit time range")), ("rolling_window", object(vec![("duration", object(vec![("days", number().optional()), ("hours", number().optional()), ("minutes", number().optional()), ("seconds", number().optional()), ("milliseconds", number().optional())]).describe("Window length, e.g. { hours: 24 }")), ("offset", object(vec![("days", number().optional()), ("hours", number().optional()), ("minutes", number().optional()), ("seconds", number().optional()), ("milliseconds", number().optional())]).optional().describe("Shift the window, e.g. { days: -7 } for the same window a week ago"))]).optional().describe("A window of the given length ending now (shifted by offset)"))]),
        |ctx, args| async move {
    let periods = ["calendar", "fixed_period", "rolling_window"]
        .iter()
        .filter(|k| args.has(k))
        .count();
    if periods > 1 {
        return Err(Error::new(
            "Provide at most one of 'calendar', 'fixed_period' or 'rolling_window'",
        ));
    }
    let payload = defined(
        &args,
        &["statistic_id", "types", "units", "calendar", "fixed_period", "rolling_window"],
    );
    let result = ctx
        .ws
        .command("recorder/statistic_during_period", Value::Object(payload))
        .await?;
    let statistic_id = args.req("statistic_id");
    if is_falsy(&result) || keys_len(&result) == 0 {
        return Ok(json!({"statistic_id": statistic_id, "found": false}));
    }
    let mut out = Map::new();
    out.insert("statistic_id".into(), json!(statistic_id));
    for (k, v) in own_entries(&result) {
        out.insert(k, v);
    }
    Ok(Value::Object(out))
        },
    );

    r.tool(
        "validate_statistics",
        "Check the recorded statistics for problems via the WebSocket API (recorder/validate_statistics) — e.g. a sensor whose unit, mean type or state_class changed since statistics were recorded (issue types units_changed, mean_type_changed, state_class_removed), one the recorder filter stopped or never recorded (entity_no_longer_recorded, entity_not_recorded) or one whose sensor is gone (no_state). Returns { count, issues: { <statistic_id>: [{ type, data }] } } where count is the number of affected statistics; an empty result means all is well. Fix unit problems with update_statistics_metadata or change_statistics_unit, and orphaned ones with clear_statistics.",
        shape(vec![]),
        |ctx, _args| async move {
    let result = ctx.ws.command_bare("recorder/validate_statistics").await?;
    let issues = if result.is_null() { json!({}) } else { result };
    Ok(json!({"count": keys_len(&issues), "issues": issues}))
        },
    );

    r.tool(
        "refresh_statistics_issues",
        "Recompute the statistics problems shown on the Repairs dashboard via the WebSocket API (recorder/update_statistics_issues): the same checks as validate_statistics, but they create or clear the matching repair issues in Home Assistant (see list_repairs). Run it after fixing statistics so stale repair entries disappear.",
        shape(vec![]),
        |ctx, _args| async move {
    ctx.ws.command_bare("recorder/update_statistics_issues").await?;
    Ok(json!({"refreshed": true}))
        },
    );

    r.tool(
        "clear_statistics",
        "DELETE long-term statistics via the WebSocket API (recorder/clear_statistics), cannot be undone. With no time range ALL rows and the metadata of each statistic_id are removed; with start_time AND end_time only the 5-minute and hourly rows overlapping that range are removed and the metadata is kept. Use it for statistics of deleted entities or to discard bad data; statistics of entities that still exist start recording again from new states. State history is not touched. Waits up to 10 seconds for the recorder to finish. Requires an admin token.",
        shape(vec![("statistic_ids", array(string()).min(1).describe("statistic_ids to clear, e.g. ['sensor.old_meter']")), ("start_time", string().optional().describe("ISO 8601 start of the range to clear; requires end_time")), ("end_time", string().optional().describe("ISO 8601 end of the range to clear; requires start_time"))]),
        |ctx, args| async move {
    if args.has("start_time") != args.has("end_time") {
        return Err(Error::new("start_time and end_time must be provided together"));
    }
    let payload = defined(&args, &["statistic_ids", "start_time", "end_time"]);
    ctx.ws
        .command("recorder/clear_statistics", Value::Object(payload))
        .await?;
    let mut out = Map::new();
    out.insert("cleared".into(), args.get("statistic_ids").cloned().unwrap_or(Value::Null));
    if args.str("start_time").is_some_and(|s| !s.is_empty()) {
        out.insert("start_time".into(), args.get("start_time").cloned().unwrap_or(Value::Null));
        if let Some(end) = args.get("end_time") {
            out.insert("end_time".into(), end.clone());
        }
    }
    Ok(Value::Object(out))
        },
    );

    r.tool(
        "update_statistics_metadata",
        "Change the unit stored for a statistic WITHOUT converting its values, via the WebSocket API (recorder/update_statistics_metadata) — for when the recorded numbers are already correct but labelled with the wrong unit. To rescale existing values to another unit use change_statistics_unit instead. unit_class (e.g. 'energy', 'power', null for none) selects the conversion family; if omitted HA derives it from the unit, and the unit must be valid for the class. Requires an admin token.",
        shape(vec![("statistic_id", string().describe("The statistic_id to update")), ("unit_of_measurement", string().nullable().describe("The unit the stored values are in, or null for unitless")), ("unit_class", string().nullable().optional().describe("Unit conversion class, e.g. 'energy'; null for none. Omit to let HA derive it"))]),
        |ctx, args| async move {
    let payload = defined(&args, &["statistic_id", "unit_of_measurement", "unit_class"]);
    ctx.ws
        .command("recorder/update_statistics_metadata", Value::Object(payload.clone()))
        .await?;
    Ok(Value::Object(payload))
        },
    );

    r.tool(
        "change_statistics_unit",
        "Convert all stored values of a statistic from one unit to another via the WebSocket API (recorder/change_statistics_unit), e.g. Wh to kWh, and relabel it. old_unit_of_measurement must equal the statistic's current stored unit (statistics_unit_of_measurement in list_statistic_ids) and the two units must be convertible, otherwise HA errors. Only statistics with source 'recorder' (entity statistics) are converted; a mismatch is skipped by the recorder with a log warning and still reports success. The recorder applies the change in the background after the call returns, and it cannot be undone except by converting back. Requires an admin token.",
        shape(vec![("statistic_id", string().describe("The statistic_id to convert")), ("old_unit_of_measurement", string().nullable().describe("The unit the values are currently stored in")), ("new_unit_of_measurement", string().nullable().describe("The unit to convert to"))]),
        |ctx, args| async move {
    ctx.ws
        .command(
            "recorder/change_statistics_unit",
            Value::Object(defined(
                &args,
                &["statistic_id", "new_unit_of_measurement", "old_unit_of_measurement"],
            )),
        )
        .await?;
    let mut out = defined(
        &args,
        &["statistic_id", "old_unit_of_measurement", "new_unit_of_measurement"],
    );
    out.insert("queued".into(), json!(true));
    Ok(Value::Object(out))
        },
    );

    r.tool(
        "import_statistics",
        "Insert or overwrite hourly long-term statistics via the WebSocket API (recorder/import_statistics) — e.g. to backfill energy history from another system. statistic_id is either an entity id ('sensor.x', source must be 'recorder') or an external statistic 'domain:name' (source must equal the domain, e.g. 'my_import:grid'). Each stats row needs 'start' on the hour with a timezone; rows that already exist for the same start are overwritten and the metadata is replaced. Sum-type (energy) rows normally carry state and sum; measurement rows mean/min/max with mean_type 1. The recorder writes in the background after the call returns. Requires an admin token.",
        shape(vec![("metadata", object(vec![("statistic_id", string().describe("'sensor.x' for an entity or 'domain:name' for external")), ("source", string().describe("'recorder' for entity ids, otherwise the domain of the id")), ("name", string().nullable().optional().describe("Display name; null for none")), ("unit_of_measurement", string().nullable().describe("Unit of the values, null for unitless")), ("has_sum", boolean().describe("true if rows carry a sum/state (counters, energy)")), ("mean_type", union(vec![literal(json!(0)), literal(json!(1)), literal(json!(2))]).optional().describe("0 none (default), 1 arithmetic mean, 2 circular mean (e.g. wind direction)")), ("unit_class", string().nullable().optional().describe("Unit conversion class, e.g. 'energy'; omit to let HA derive it"))]).describe("Describes the statistic the rows belong to")), ("stats", array(object(vec![("start", string().describe("Hour start, ISO 8601 with timezone, minutes/seconds 0")), ("mean", number().optional()), ("min", number().optional()), ("max", number().optional()), ("last_reset", string().nullable().optional().describe("ISO 8601 with timezone")), ("state", number().optional()), ("sum", number().optional())])).min(1).describe("The hourly rows to write"))]),
        |ctx, args| async move {
    let metadata = args.object("metadata").cloned().unwrap_or_default();
    let statistic_id = metadata.get("statistic_id").and_then(Value::as_str).unwrap_or("");
    let source = metadata.get("source").and_then(Value::as_str).unwrap_or("");
    if let Some(separator) = statistic_id.find(':') {
        let domain = &statistic_id[..separator];
        if source != domain {
            return Err(Error::new(format!(
                "source must be '{domain}' for the external statistic '{statistic_id}' (got '{source}')"
            )));
        }
    } else if source != "recorder" {
        return Err(Error::new(format!(
            "source must be 'recorder' for the entity statistic '{statistic_id}' (got '{source}')"
        )));
    }
    let name = metadata
        .get("name")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or(Value::Null);
    let mut metadata_out = metadata.clone();
    metadata_out.insert("name".into(), name);
    let stats = args.get("stats").cloned().unwrap_or(Value::Null);
    let rows = stats.as_array().map_or(0, Vec::len);
    ctx.ws
        .command(
            "recorder/import_statistics",
            json!({"metadata": metadata_out, "stats": stats}),
        )
        .await?;
    Ok(json!({"statistic_id": statistic_id, "rows": rows, "queued": true}))
        },
    );

    r.tool(
        "adjust_sum_statistics",
        "Add a constant to the sum of a statistic from a point in time onwards via the WebSocket API (recorder/adjust_sum_statistics) — the fix for a counter or energy meter that reset or jumped and left a spike or negative step in the totals. Every hourly and 5-minute row at or after start_time gets sum += adjustment. adjustment_unit_of_measurement must be the statistic's stored unit or one convertible to it (null for unitless). The recorder applies it in the background after the call returns. Requires an admin token.",
        shape(vec![("statistic_id", string().describe("The statistic_id to adjust")), ("start_time", string().describe("ISO 8601 time from which the adjustment applies")), ("adjustment", number().describe("Amount to add to the sum (negative to subtract)")), ("adjustment_unit_of_measurement", string().nullable().describe("Unit of 'adjustment'; null for unitless statistics"))]),
        |ctx, args| async move {
    let keys = &[
        "statistic_id",
        "start_time",
        "adjustment",
        "adjustment_unit_of_measurement",
    ];
    ctx.ws
        .command(
            "recorder/adjust_sum_statistics",
            Value::Object(defined(&args, keys)),
        )
        .await?;
    let mut out = defined(&args, keys);
    out.insert("queued".into(), json!(true));
    Ok(Value::Object(out))
        },
    );

    r.tool(
        "get_recorder_entity_options",
        "Check whether the recorder records an entity via the WebSocket API (recorder/entity_options/get): returns { recording_disabled_by } — 'user' when the entity is excluded by the recorder's include/exclude configuration, null when it is recorded. Explains why an entity has no history or statistics. Requires an admin token.",
        shape(vec![("entity_id", string().describe("The entity_id to check, e.g. 'sensor.power'"))]),
        |ctx, args| async move {
    ctx.ws
        .command_defined(
            "recorder/entity_options/get",
            Value::Object(defined(&args, &["entity_id"])),
        )
        .await
        },
    );
}

fn defined(args: &Args, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|key| args.get(key).map(|v| ((*key).to_string(), v.clone())))
        .collect()
}

fn rows<'a>(result: &'a Value, method: &str) -> Result<&'a [Value]> {
    match result {
        Value::Null => Ok(&[]),
        Value::Array(items) => Ok(items),
        _ => Err(Error::named(
            "TypeError",
            format!("{method} is not a function"),
        )),
    }
}

fn read<'a>(value: &'a Value, key: &str) -> Result<Option<&'a Value>> {
    match value {
        Value::Null => Err(Error::named(
            "TypeError",
            format!("Cannot read properties of null (reading '{key}')"),
        )),
        Value::Object(map) => Ok(map.get(key)),
        _ => Ok(None),
    }
}

fn matches_search(m: &Value, needle: &str) -> Result<bool> {
    let statistic_id = match read(m, "statistic_id")? {
        Some(Value::String(s)) => s,
        None => {
            return Err(Error::named(
                "TypeError",
                "Cannot read properties of undefined (reading 'toLowerCase')",
            ))
        }
        Some(Value::Null) => {
            return Err(Error::named(
                "TypeError",
                "Cannot read properties of null (reading 'toLowerCase')",
            ))
        }
        Some(_) => {
            return Err(Error::named(
                "TypeError",
                "m.statistic_id.toLowerCase is not a function",
            ))
        }
    };
    if statistic_id.to_lowercase().contains(needle) {
        return Ok(true);
    }
    match read(m, "name")? {
        None | Some(Value::Null) => Ok(false),
        Some(Value::String(name)) => Ok(name.to_lowercase().contains(needle)),
        Some(_) => Err(Error::named(
            "TypeError",
            "(m.name ?? \"\").toLowerCase is not a function",
        )),
    }
}

fn summarize(meta: &Value) -> Result<Value> {
    let field = |key: &str, default: Value| -> Result<Value> {
        Ok(match read(meta, key)? {
            None | Some(Value::Null) => default,
            Some(v) => v.clone(),
        })
    };
    let mut out = Map::new();
    if let Some(v) = read(meta, "statistic_id")? {
        out.insert("statistic_id".into(), v.clone());
    }
    out.insert("name".into(), field("name", Value::Null)?);
    out.insert("source".into(), field("source", Value::Null)?);
    out.insert(
        "statistics_unit_of_measurement".into(),
        field("statistics_unit_of_measurement", Value::Null)?,
    );
    out.insert(
        "display_unit_of_measurement".into(),
        field("display_unit_of_measurement", Value::Null)?,
    );
    out.insert("unit_class".into(), field("unit_class", Value::Null)?);
    out.insert("mean_type".into(), field("mean_type", json!(0))?);
    out.insert("has_sum".into(), field("has_sum", json!(false))?);
    Ok(Value::Object(out))
}

fn keys_len(value: &Value) -> usize {
    match value {
        Value::Object(map) => map.len(),
        Value::Array(items) => items.len(),
        Value::String(s) => s.encode_utf16().count(),
        _ => 0,
    }
}

fn is_falsy(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f == 0.0),
        Value::String(s) => s.is_empty(),
        _ => false,
    }
}

fn own_entries(value: &Value) -> Vec<(String, Value)> {
    match value {
        Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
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
