use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "list_entities",
        "List entities with their current state as a compact summary (entity_id, state, friendly_name, device_class, unit). Use get_entity for full attributes. Optionally filter by domain and/or a search substring matched against entity_id and friendly_name.",
        shape(vec![
            (
                "domain",
                string()
                    .optional()
                    .describe("Only entities in this domain, e.g. 'light', 'sensor', 'binary_sensor'"),
            ),
            (
                "search",
                string()
                    .optional()
                    .describe("Case-insensitive substring matched against entity_id and friendly_name"),
            ),
        ]),
        |ctx, args| async move {
            let states = ctx.client.get("/api/states").await?;
            let Some(items) = states.as_array() else {
                let method = if args.str("domain").is_some_and(|d| !d.is_empty())
                    || args.str("search").is_some_and(|s| !s.is_empty())
                {
                    "rows.filter"
                } else {
                    "rows.map"
                };
                return Err(Error::named(
                    "TypeError",
                    format!("{method} is not a function"),
                ));
            };
            let mut rows: Vec<&Value> = items.iter().collect();
            if let Some(domain) = args.str("domain").filter(|d| !d.is_empty()) {
                rows.retain(|s| domain_of(entity_id(s)) == domain);
            }
            if let Some(search) = args.str("search").filter(|s| !s.is_empty()) {
                let q = search.to_lowercase();
                rows.retain(|s| {
                    entity_id(s).to_lowercase().contains(&q)
                        || friendly_name(s).to_lowercase().contains(&q)
                });
            }
            Ok(json!({
                "count": rows.len(),
                "entities": rows.iter().map(|s| summarize_state(s)).collect::<Vec<_>>(),
            }))
        },
    );

    r.tool(
        "get_entity",
        "Get the full state object for a single entity, including all attributes, last_changed and last_updated.",
        shape(vec![(
            "entity_id",
            string().describe("Entity ID, e.g. 'light.kitchen'"),
        )]),
        |ctx, args| async move {
            ctx.client
                .get(&format!("/api/states/{}", enc(args.req("entity_id"))))
                .await
        },
    );

    r.tool(
        "list_domains",
        "List the distinct entity domains present on this instance with a count of entities in each. Useful for discovering what kinds of entities exist before drilling in with list_entities.",
        shape(vec![]),
        |ctx, _args| async move {
            let states = ctx.client.get("/api/states").await?;
            let Some(items) = states.as_array() else {
                return Err(Error::named(
                    "TypeError",
                    "states is not iterable".to_string(),
                ));
            };
            let mut counts: Vec<(String, i64)> = Vec::new();
            for s in items {
                let d = domain_of(entity_id(s));
                match counts.iter_mut().find(|(k, _)| k == d) {
                    Some(slot) => slot.1 += 1,
                    None => counts.push((d.to_string(), 1)),
                }
            }
            counts.sort_by(|a, b| locale_compare(&a.0, &b.0));
            Ok(json!({
                "count": counts.len(),
                "domains": counts
                    .iter()
                    .map(|(domain, count)| json!({"domain": domain, "count": count}))
                    .collect::<Vec<_>>(),
            }))
        },
    );
}

fn entity_id(state: &Value) -> &str {
    state.get("entity_id").and_then(Value::as_str).unwrap_or("")
}

fn friendly_name(state: &Value) -> String {
    match state.pointer("/attributes/friendly_name") {
        None | Some(Value::Null) => String::new(),
        Some(v) => to_js_string(v),
    }
}
