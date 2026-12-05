use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "list_traces",
        "List recent execution traces (newest first) for an automation or script via the WebSocket trace API — to debug whether and how it ran. Each summary has run_id, state, script_execution (finished/error/aborted/cancelled/…), last_step, timestamp and any error. Use get_trace with a run_id for the full step-by-step trace.",
        shape(vec![("entity_id", string().describe("An automation.* or script.* entity id"))]),
        |ctx, args| async move {
    let (domain, item_id) = resolve_target(args.req("entity_id"), &ctx).await?;
    let result = ctx
        .ws
        .command("trace/list", json!({"domain": domain, "item_id": item_id}))
        .await?;
    let items: Vec<Value> = match result {
        Value::Null => Vec::new(),
        Value::Array(items) => items,
        Value::String(s) => s.chars().map(|c| Value::String(c.to_string())).collect(),
        _ => return Err(Error::named("TypeError", "list is not iterable")),
    };
    let mut keyed = Vec::with_capacity(items.len());
    for item in items.iter() {
        if items.len() > 1 && item.is_null() {
            return Err(Error::named(
                "TypeError",
                "Cannot read properties of null (reading 'timestamp')",
            ));
        }
        keyed.push((start_ms(item), item));
    }
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut traces = Vec::with_capacity(keyed.len());
    for (_, t) in keyed {
        let Value::Object(fields) = t else {
            if t.is_null() {
                return Err(Error::named(
                    "TypeError",
                    "Cannot read properties of null (reading 'run_id')",
                ));
            }
            traces.push(json!({}));
            continue;
        };
        let mut row = Map::new();
        for key in ["run_id", "state", "script_execution", "last_step", "timestamp", "error"] {
            if let Some(v) = fields.get(key) {
                row.insert(key.into(), v.clone());
            }
        }
        traces.push(Value::Object(row));
    }
    Ok(json!({
        "entity_id": args.req("entity_id"),
        "domain": domain,
        "item_id": item_id,
        "count": traces.len(),
        "traces": traces,
    }))
        },
    );

    r.tool(
        "get_trace",
        "Get the full execution trace for one run of an automation or script: the per-step path with each step's result, the config, variables, context and any error. Find run_id with list_traces.",
        shape(vec![("entity_id", string().describe("An automation.* or script.* entity id")), ("run_id", string().describe("Run id from list_traces"))]),
        |ctx, args| async move {
    let (domain, item_id) = resolve_target(args.req("entity_id"), &ctx).await?;
    ctx.ws
        .command(
            "trace/get",
            json!({"domain": domain, "item_id": item_id, "run_id": args.req("run_id")}),
        )
        .await
        },
    );

    r.tool(
        "get_trace_contexts",
        "Map Home Assistant context ids to the trace run that produced them for an automation or script (trace/contexts) — useful for tracing causality, e.g. which automation run triggered another.",
        shape(vec![("entity_id", string().describe("An automation.* or script.* entity id"))]),
        |ctx, args| async move {
    let (domain, item_id) = resolve_target(args.req("entity_id"), &ctx).await?;
    ctx.ws
        .command("trace/contexts", json!({"domain": domain, "item_id": item_id}))
        .await
        },
    );
}

async fn resolve_target(entity_id: &str, ctx: &Ctx) -> Result<(String, String)> {
    let domain = domain_of(entity_id);
    if domain != "automation" && domain != "script" {
        return Err(Error::new(format!(
            "Traces are only available for automation.* or script.* entities, got {entity_id}"
        )));
    }
    let object_id = entity_id.get(domain.len() + 1..).unwrap_or("");
    if object_id.is_empty() {
        return Err(Error::new(format!(
            "Invalid {domain} entity id: {entity_id}"
        )));
    }
    if domain == "script" {
        return Ok((domain.to_string(), object_id.to_string()));
    }
    let state = ctx
        .client
        .get(&format!("/api/states/{}", enc(entity_id)))
        .await?;
    let id = match &state {
        Value::Null => {
            return Err(Error::named(
                "TypeError",
                "Cannot read properties of null (reading 'attributes')",
            ))
        }
        Value::Object(map) => match map.get("attributes") {
            Some(Value::Object(attributes)) => attributes.get("id"),
            _ => None,
        },
        _ => None,
    };
    match id {
        None | Some(Value::Null) => Err(missing_id(entity_id)),
        Some(Value::String(s)) if s.is_empty() => Err(missing_id(entity_id)),
        Some(id) => Ok((domain.to_string(), to_js_string(id))),
    }
}

fn missing_id(entity_id: &str) -> Error {
    Error::new(format!(
        "Automation {entity_id} has no 'id' attribute, so Home Assistant stores no traces for it"
    ))
}

fn start_ms(item: &Value) -> f64 {
    let start = item
        .get("timestamp")
        .and_then(|t| t.get("start"))
        .filter(|s| !is_falsy(s));
    match start {
        None => 0.0,
        Some(Value::String(s)) => date_parse(s).map_or(0.0, |ms| ms as f64),
        Some(other) => date_parse(&to_js_string(other)).map_or(0.0, |ms| ms as f64),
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

fn date_parse(text: &str) -> Option<i64> {
    let b = text.as_bytes();
    let mut i = 0;
    let digits = |i: &mut usize, n: usize| -> Option<i64> {
        let part = b.get(*i..*i + n)?;
        if !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        *i += n;
        part.iter()
            .try_fold(0i64, |acc, d| Some(acc * 10 + i64::from(d - b'0')))
    };
    let year = match b.first()? {
        b'+' | b'-' => {
            let negative = b[0] == b'-';
            i = 1;
            let y = digits(&mut i, 6)?;
            if negative {
                if y == 0 {
                    return None;
                }
                -y
            } else {
                y
            }
        }
        _ => digits(&mut i, 4)?,
    };
    let mut month = 1;
    let mut day = 1;
    if b.get(i) == Some(&b'-') {
        i += 1;
        month = digits(&mut i, 2)?;
        if !(1..=12).contains(&month) {
            return None;
        }
        if b.get(i) == Some(&b'-') {
            i += 1;
            day = digits(&mut i, 2)?;
            if !(1..=31).contains(&day) {
                return None;
            }
        }
    }
    let (mut hour, mut minute, mut second, mut millis, mut offset) = (0, 0, 0, 0, 0);
    if matches!(b.get(i), Some(b'T' | b't' | b' ')) {
        i += 1;
        hour = digits(&mut i, 2)?;
        if b.get(i) != Some(&b':') {
            return None;
        }
        i += 1;
        minute = digits(&mut i, 2)?;
        if b.get(i) == Some(&b':') {
            i += 1;
            second = digits(&mut i, 2)?;
            if b.get(i) == Some(&b'.') {
                i += 1;
                let start = i;
                while b.get(i).is_some_and(u8::is_ascii_digit) {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                let mut fraction = 0;
                for k in 0..3 {
                    fraction = fraction * 10
                        + b.get(start + k)
                            .filter(|_| start + k < i)
                            .map_or(0, |d| i64::from(d - b'0'));
                }
                millis = fraction;
            }
        }
        if minute > 59
            || second > 59
            || hour > 24
            || (hour == 24 && (minute, second, millis) != (0, 0, 0))
        {
            return None;
        }
        match b.get(i) {
            Some(b'Z' | b'z') => i += 1,
            Some(sign @ (b'+' | b'-')) => {
                i += 1;
                let h = digits(&mut i, 2)?;
                if b.get(i) == Some(&b':') {
                    i += 1;
                }
                let m = digits(&mut i, 2)?;
                offset = (h * 60 + m) * if *sign == b'-' { -1 } else { 1 };
            }
            _ => {}
        }
    }
    if i != b.len() {
        return None;
    }
    let days = days_from_civil(year, month, 1) + day - 1;
    let ms = ((days * 24 + hour) * 60 + minute - offset) * 60_000 + second * 1000 + millis;
    (ms.abs() <= 8_640_000_000_000_000).then_some(ms)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
