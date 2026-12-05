use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "get_history",
        "Get state history for one or more entities (GET /api/history/period). Returns arrays of past state changes — useful for understanding how an entity behaves before writing triggers and conditions.",
        shape(vec![
            (
                "entity_id",
                string().describe(
                    "Entity ID, or a comma-separated list of entity IDs, to fetch history for",
                ),
            ),
            (
                "start",
                string().optional().describe(
                    "ISO 8601 start timestamp, e.g. '2026-06-01T00:00:00'. Defaults to 1 day ago on the HA side.",
                ),
            ),
            (
                "end",
                string().optional().describe("ISO 8601 end timestamp"),
            ),
            (
                "minimal_response",
                boolean()
                    .optional()
                    .describe("Return only last_changed and state for most entries (smaller payload)"),
            ),
            (
                "significant_changes_only",
                boolean()
                    .optional()
                    .describe("Only return significant state changes"),
            ),
            (
                "no_attributes",
                boolean().optional().describe("Omit attributes from the response"),
            ),
        ]),
        |ctx, args| async move {
            let base = match args.str("start").filter(|s| !s.is_empty()) {
                Some(start) => format!("/api/history/period/{}", enc(start)),
                None => "/api/history/period".to_string(),
            };
            let flag = |key: &str| (args.bool(key) == Some(true)).then_some(true);
            let qs = Qs::new()
                .add("filter_entity_id", args.req("entity_id"))
                .add("end_time", args.str("end"))
                .add("minimal_response", flag("minimal_response"))
                .add("significant_changes_only", flag("significant_changes_only"))
                .add("no_attributes", flag("no_attributes"))
                .finish();
            ctx.client.get(&format!("{base}{qs}")).await
        },
    );

    r.tool(
        "get_logbook",
        "Get logbook entries — human-readable events such as state changes and automation triggers (GET /api/logbook). Useful for seeing what happened and when.",
        shape(vec![
            (
                "entity_id",
                string().optional().describe("Limit to a single entity"),
            ),
            (
                "start",
                string()
                    .optional()
                    .describe("ISO 8601 start timestamp. Defaults to 1 day ago on the HA side."),
            ),
            (
                "end",
                string().optional().describe("ISO 8601 end timestamp"),
            ),
        ]),
        |ctx, args| async move {
            let base = match args.str("start").filter(|s| !s.is_empty()) {
                Some(start) => format!("/api/logbook/{}", enc(start)),
                None => "/api/logbook".to_string(),
            };
            let qs = Qs::new()
                .add("entity", args.str("entity_id"))
                .add("end_time", args.str("end"))
                .finish();
            ctx.client.get(&format!("{base}{qs}")).await
        },
    );
}
