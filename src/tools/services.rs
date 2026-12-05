use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "list_services",
        "List services that can be called — the actions available in automations and scripts. With no domain, returns a compact map of domain -> service names. Pass a domain to get full detail (description, fields, target, selectors) for that domain's services.",
        shape(vec![(
            "domain",
            string().optional().describe(
                "Only this domain, e.g. 'light', 'notify', 'automation'. Returns full field/target detail when set.",
            ),
        )]),
        |ctx, args| async move {
            let data = ctx.client.get("/api/services").await?;
            let Some(items) = data.as_array() else {
                let method = if args.str("domain").is_some_and(|d| !d.is_empty()) {
                    "data.find"
                } else {
                    "data.map"
                };
                return Err(Error::named(
                    "TypeError",
                    format!("{method} is not a function"),
                ));
            };
            if let Some(domain) = args.str("domain").filter(|d| !d.is_empty()) {
                let entry = items
                    .iter()
                    .find(|d| d.get("domain").and_then(Value::as_str) == Some(domain));
                return Ok(entry
                    .cloned()
                    .unwrap_or_else(|| json!({"domain": domain, "services": {}})));
            }
            let mut domains: Vec<(String, Value)> = items
                .iter()
                .map(|d| {
                    let name = d.get("domain").and_then(Value::as_str).unwrap_or("");
                    let services = match d.get("services").and_then(Value::as_object) {
                        Some(m) => m.keys().map(|k| json!(k)).collect::<Vec<_>>(),
                        None => Vec::new(),
                    };
                    (name.to_string(), json!({"domain": d.get("domain").cloned().unwrap_or(Value::Null), "services": services}))
                })
                .collect();
            domains.sort_by(|a, b| locale_compare(&a.0, &b.0));
            Ok(json!({
                "count": domains.len(),
                "domains": domains.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
            }))
        },
    );

    r.tool(
        "list_events",
        "List the event types the instance is currently listening for, with listener counts. Useful for discovering events to use as automation triggers (the 'event' trigger platform).",
        shape(vec![]),
        |ctx, _args| async move { ctx.client.get("/api/events").await },
    );
}
