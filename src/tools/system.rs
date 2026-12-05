use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "get_config",
        "Get the running Home Assistant configuration: version, location, unit system, time zone, currency, config directory, and the list of loaded components/integrations. Also serves as a connectivity/token check.",
        shape(vec![]),
        |ctx, _args| async move { ctx.client.get("/api/config").await },
    );

    r.tool(
        "get_core_state",
        "Get the Home Assistant core run state (GET /api/core/state): { state: 'RUNNING' | 'STARTING' | 'NOT_RUNNING' | ..., recorder_state: { migration_in_progress, migration_is_live } }. A lightweight way to check whether HA has finished starting, e.g. after a restart.",
        shape(vec![]),
        |ctx, _args| async move { ctx.client.get("/api/core/state").await },
    );

    r.tool(
        "list_components",
        "List the currently loaded components (GET /api/components), including platform entries such as 'sensor.template'. Use it to check whether an integration is loaded.",
        shape(vec![]),
        |ctx, _args| async move {
            let components = ctx.client.get("/api/components").await?;
            let Some(items) = components.as_array() else {
                return Err(Error::named(
                    "TypeError",
                    "components is not iterable".to_string(),
                ));
            };
            let mut sorted: Vec<String> = items.iter().map(to_js_string).collect();
            sort_strings(&mut sorted);
            Ok(json!({"count": items.len(), "components": sorted}))
        },
    );

    r.tool(
        "check_config",
        "Validate the Home Assistant YAML configuration currently on the server (POST /api/config/core/check_config). Returns { result: 'valid' | 'invalid', errors }. Requires the 'config' integration (included in default_config). Run this after editing YAML and before reloading or restarting.",
        shape(vec![]),
        |ctx, _args| async move { ctx.client.post("/api/config/core/check_config", None).await },
    );

    r.tool(
        "get_error_log",
        "Get the Home Assistant error log as plain text. Returns the most recent lines (default 100). Useful for diagnosing why a config or automation failed to load.",
        shape(vec![(
            "lines",
            int().min(0).optional().describe(
                "Number of trailing lines to return (default 100; use 0 for the full log)",
            ),
        )]),
        |ctx, args| async move {
            let text = ctx.client.get_text("/api/error_log").await?;
            let n = args.f64("lines").unwrap_or(100.0);
            if n > 0.0 {
                let lines: Vec<&str> = text.split('\n').collect();
                let keep = n.min(lines.len() as f64) as usize;
                return Ok(Value::String(lines[lines.len() - keep..].join("\n")));
            }
            Ok(Value::String(text))
        },
    );
}
