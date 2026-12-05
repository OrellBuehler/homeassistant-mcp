use crate::prelude::*;

fn res_type() -> S {
    string_enum(&["module", "css", "js", "html"]).describe(
        "Resource type. Lovelace cards use 'module'; 'css' for stylesheets. Rarely 'js'/'html'.",
    )
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_lovelace_resources",
        "List registered Lovelace (dashboard) resources (lovelace/resources) — the JS/CSS URLs, e.g. /hacsfiles/… bundles, loaded into every dashboard. Each item has an id (use it with update/delete), a type (module/css/js/html) and a url. Only works when the resource registry is in storage mode (lovelace: mode: storage); it is disabled if Lovelace is globally in YAML mode.",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("lovelace/resources/list", Value::Null).await },
    );

    r.tool(
        "create_lovelace_resource",
        "Register a new Lovelace resource (lovelace/resources/create) so a card bundle/stylesheet loads on every dashboard. Config authoring (like adding it under Settings → Dashboards → Resources); requires an admin token and storage-mode resources. Returns the created resource incl. its new id.",
        shape(vec![
            (
                "url",
                string().describe(
                    "Resource URL, e.g. '/hacsfiles/my-card/my-card.js' or '/local/aurora-cards.js'.",
                ),
            ),
            (
                "res_type",
                res_type()
                    .optional()
                    .describe("Defaults to 'module' (the type Lovelace cards use)."),
            ),
        ]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(
                    "lovelace/resources/create",
                    json!({"url": args.req("url"), "res_type": args.str("res_type").unwrap_or("module")}),
                )
                .await
        },
    );

    r.tool(
        "update_lovelace_resource",
        "Update an existing Lovelace resource (lovelace/resources/update) — change its url and/or type. Config authoring; requires an admin token and storage-mode resources. Get the resource_id from list_lovelace_resources.",
        shape(vec![
            (
                "resource_id",
                string().describe("The resource id from list_lovelace_resources."),
            ),
            (
                "url",
                string()
                    .optional()
                    .describe("New URL. Omit to keep the current one."),
            ),
            (
                "res_type",
                res_type()
                    .optional()
                    .describe("New type. Omit to keep the current one."),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            payload.insert("resource_id".into(), json!(args.req("resource_id")));
            for key in ["url", "res_type"] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            ctx.ws
                .command_defined("lovelace/resources/update", Value::Object(payload))
                .await
        },
    );

    r.tool(
        "delete_lovelace_resource",
        "Delete a Lovelace resource (lovelace/resources/delete) by id — removes the JS/CSS URL from every dashboard. Config authoring; requires an admin token and storage-mode resources. Use this for manually-registered resources (e.g. /local/…) or a /hacsfiles/… resource that HACS did not auto-remove after remove_hacs_repository. Get the resource_id from list_lovelace_resources.",
        shape(vec![(
            "resource_id",
            string().describe("The resource id from list_lovelace_resources."),
        )]),
        |ctx, args| async move {
            let resource_id = args.req("resource_id");
            ctx.ws
                .command(
                    "lovelace/resources/delete",
                    json!({"resource_id": resource_id}),
                )
                .await?;
            Ok(json!({"resource_id": resource_id, "deleted": true}))
        },
    );
}
