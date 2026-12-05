use crate::prelude::*;
use crate::tools::raw::INVALID_RESULT;

async fn pass(ctx: &Ctx, ty: &str, payload: Value) -> Result<Value> {
    ctx.ws
        .command_opt(ty, payload)
        .await?
        .ok_or_else(|| Error::named("InvalidToolResult", INVALID_RESULT))
}

fn url_path() -> S {
    string().optional().describe(
        "Dashboard url_path as shown in its URL (/<url_path>) and in list_dashboards, e.g. 'energy-overview'. Omit for the default dashboard.",
    )
}

fn dashboard_id() -> S {
    string().describe(
        "The 'id' field from list_dashboards — the slugified url_path with underscores (url_path 'my-dash' has id 'my_dash'), NOT the url_path itself.",
    )
}

fn pick(args: &Args, keys: &[&str], base: Vec<(&str, Value)>) -> Value {
    let mut payload = Map::new();
    for (k, v) in base {
        payload.insert(k.to_string(), v);
    }
    for key in keys {
        if let Some(v) = args.get(key) {
            payload.insert((*key).to_string(), v.clone());
        }
    }
    Value::Object(payload)
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_dashboards",
        "List the Lovelace dashboards (lovelace/dashboards/list) that have a config entry: UI-managed 'storage' dashboards (id, url_path, title, icon, show_in_sidebar, require_admin, mode 'storage') and dashboards defined in configuration.yaml (mode 'yaml', filename). Use the url_path with get_dashboard_config/save_dashboard_config/delete_dashboard_config and the id with update_dashboard/delete_dashboard. The built-in default dashboard is addressed by omitting url_path.",
        shape(vec![]),
        |ctx, _args| async move { pass(&ctx, "lovelace/dashboards/list", Value::Null).await },
    );

    r.tool(
        "create_dashboard",
        "Create a new UI-managed (storage mode) dashboard entry via lovelace/dashboards/create. Requires an admin token. This only registers the dashboard and its sidebar entry — it has no content until you call save_dashboard_config with its url_path. url_path must be unique, must not collide with an existing panel, and must contain a hyphen unless allow_single_word is true. Config authoring only. Returns the created dashboard including its generated id (needed for update_dashboard/delete_dashboard).",
        shape(vec![
            (
                "url_path",
                string().describe(
                    "URL slug for the dashboard, e.g. 'energy-overview' (needs a hyphen by default)",
                ),
            ),
            (
                "title",
                string().describe("Title shown in the sidebar and as the dashboard name"),
            ),
            (
                "icon",
                string()
                    .optional()
                    .describe("Sidebar icon in 'prefix:name' form, e.g. 'mdi:view-dashboard'"),
            ),
            (
                "require_admin",
                boolean()
                    .optional()
                    .describe("Only admin users can open the dashboard (default false)"),
            ),
            (
                "show_in_sidebar",
                boolean()
                    .optional()
                    .describe("Show it in the sidebar (default true)"),
            ),
            (
                "allow_single_word",
                boolean()
                    .optional()
                    .describe("Allow a url_path without a hyphen, e.g. 'map'"),
            ),
        ]),
        |ctx, args| async move {
            let payload = pick(
                &args,
                &["icon", "require_admin", "show_in_sidebar", "allow_single_word"],
                vec![
                    ("url_path", json!(args.req("url_path"))),
                    ("title", json!(args.req("title"))),
                ],
            );
            pass(&ctx, "lovelace/dashboards/create", payload).await
        },
    );

    r.tool(
        "update_dashboard",
        "Update a UI-managed dashboard's sidebar metadata (lovelace/dashboards/update): title, icon, require_admin and/or show_in_sidebar. Requires an admin token; only storage-mode dashboards can be updated, and url_path cannot be changed. This does not touch the dashboard's cards/views (use save_dashboard_config). At least one field besides dashboard_id is required. Returns the updated dashboard.",
        shape(vec![
            ("dashboard_id", dashboard_id()),
            ("title", string().optional().describe("New title")),
            (
                "icon",
                string()
                    .nullable()
                    .optional()
                    .describe("New icon in 'prefix:name' form, e.g. 'mdi:home'; null removes the icon"),
            ),
            (
                "require_admin",
                boolean()
                    .optional()
                    .describe("Only admin users can open the dashboard"),
            ),
            (
                "show_in_sidebar",
                boolean().optional().describe("Show it in the sidebar"),
            ),
        ]),
        |ctx, args| async move {
            let fields = ["title", "icon", "require_admin", "show_in_sidebar"];
            if !fields.iter().any(|k| args.has(k)) {
                return Err(Error::new(
                    "Provide at least one of 'title', 'icon', 'require_admin' or 'show_in_sidebar' to update the dashboard",
                ));
            }
            let payload = pick(
                &args,
                &fields,
                vec![("dashboard_id", json!(args.req("dashboard_id")))],
            );
            pass(&ctx, "lovelace/dashboards/update", payload).await
        },
    );

    r.tool(
        "delete_dashboard",
        "Delete a UI-managed dashboard (lovelace/dashboards/delete) — removes its sidebar entry AND its stored cards/views config permanently. Requires an admin token; only storage-mode dashboards can be deleted (YAML dashboards are removed from configuration.yaml). Get the dashboard_id from list_dashboards.",
        shape(vec![("dashboard_id", dashboard_id())]),
        |ctx, args| async move {
            let id = args.req("dashboard_id");
            ctx.ws
                .command("lovelace/dashboards/delete", json!({"dashboard_id": id}))
                .await?;
            Ok(json!({"dashboard_id": id, "deleted": true}))
        },
    );

    r.tool(
        "get_dashboard_config",
        "Get a dashboard's full Lovelace config (title, views, cards, or a strategy) via lovelace/config. Omit url_path for the default dashboard. Fails with config_not_found when the dashboard has no saved config yet (it is auto-generated or newly created) — see list_dashboards for the available url_paths. Call this before save_dashboard_config to edit: the save replaces the whole config.",
        shape(vec![
            ("url_path", url_path()),
            (
                "force",
                boolean().optional().describe(
                    "Only matters for YAML-mode dashboards: re-read the file instead of using the cache (default false)",
                ),
            ),
        ]),
        |ctx, args| async move {
            let payload = pick(&args, &["url_path", "force"], vec![]);
            pass(&ctx, "lovelace/config", payload).await
        },
    );

    r.tool(
        "save_dashboard_config",
        "Save a dashboard's Lovelace config via lovelace/config/save. Requires an admin token and a storage-mode dashboard (YAML dashboards are read-only: edit the file instead). The config REPLACES the stored one entirely, so to edit call get_dashboard_config first and send back the modified object. Home Assistant does not validate card contents — a bad card config only shows an error in the UI. Config authoring only: it changes what dashboards display, not any device.",
        shape(vec![
            (
                "config",
                record().describe(
                    "Full dashboard config object, e.g. { title, views: [{ title, path, cards: [...] }] } or a strategy dashboard such as { strategy: { type: 'map' } }",
                ),
            ),
            ("url_path", url_path()),
        ]),
        |ctx, args| async move {
            let config = args.get("config").cloned().unwrap_or(Value::Null);
            let payload = pick(&args, &["url_path"], vec![("config", config)]);
            ctx.ws.command("lovelace/config/save", payload).await?;
            Ok(json!({"url_path": args.str("url_path"), "saved": true}))
        },
    );

    r.tool(
        "delete_dashboard_config",
        "Delete a dashboard's stored cards/views config (lovelace/config/delete) while keeping the dashboard entry itself — afterwards it has no stored config (get_dashboard_config fails with config_not_found until you save one again). Requires an admin token; YAML dashboards cannot be deleted this way. Irreversible: call get_dashboard_config first if you may want it back. To remove the dashboard entirely use delete_dashboard.",
        shape(vec![("url_path", url_path())]),
        |ctx, args| async move {
            let payload = pick(&args, &["url_path"], vec![]);
            ctx.ws.command("lovelace/config/delete", payload).await?;
            Ok(json!({"url_path": args.str("url_path"), "deleted": true}))
        },
    );

    r.tool(
        "get_lovelace_info",
        "Get Lovelace info (lovelace/info). Returns { resource_mode: 'storage' | 'yaml' } — how the Lovelace resource registry is managed. The *_lovelace_resource tools only work in 'storage' mode.",
        shape(vec![]),
        |ctx, _args| async move { pass(&ctx, "lovelace/info", Value::Null).await },
    );

    r.tool(
        "list_frontend_panels",
        "List the frontend panels (sidebar entries and dashboards) registered in Home Assistant via the get_panels WebSocket command, keyed by url_path. Each has component_name, title, icon, url_path, require_admin, show_in_sidebar, default_visible, config and config_panel_domain. Panels that require admin are omitted when the token's user is not an admin. Includes custom/UI dashboards, so it is a quick way to see what url_paths exist.",
        shape(vec![]),
        |ctx, _args| async move { pass(&ctx, "get_panels", Value::Null).await },
    );

    r.tool(
        "get_frontend_themes",
        "Get the installed frontend themes (frontend/get_themes): { themes, default_theme, default_dark_theme }. 'themes' maps each theme name to its CSS variables, with optional 'modes' { light, dark } overrides (themes come from the frontend: themes: section of configuration.yaml). 'default_dark_theme' may be null. Useful when styling cards. Returns an empty theme set in safe mode or recovery mode.",
        shape(vec![]),
        |ctx, _args| async move { pass(&ctx, "frontend/get_themes", Value::Null).await },
    );

    r.tool(
        "get_frontend_translations",
        "Get backend translation strings for a language and category (frontend/get_translations): { resources: { '<component.domain.category.key>': 'text' } }. Useful for finding the exact UI wording of entity states, service names or config flow steps. The result can be very large when no integration filter is given (it then covers every loaded integration) — pass 'integration' to limit it.",
        shape(vec![
            (
                "language",
                string().describe("Language code, e.g. 'en' or 'de'"),
            ),
            (
                "category",
                string().describe(
                    "Translation category, i.e. a top-level key of an integration's translations: e.g. 'entity', 'entity_component', 'config', 'options', 'services', 'selector', 'exceptions', 'issues', 'title'",
                ),
            ),
            (
                "integration",
                array(string())
                    .optional()
                    .describe("Only these integration domains, e.g. ['hue', 'light']"),
            ),
            (
                "config_flow",
                boolean().optional().describe(
                    "When no integration is given, also include integrations that are not yet set up but have a config flow",
                ),
            ),
        ]),
        |ctx, args| async move {
            let payload = pick(
                &args,
                &["integration", "config_flow"],
                vec![
                    ("language", json!(args.req("language"))),
                    ("category", json!(args.req("category"))),
                ],
            );
            pass(&ctx, "frontend/get_translations", payload).await
        },
    );

    r.tool(
        "list_persistent_notifications",
        "List the active persistent notifications (the bell icon in the UI) via persistent_notification/get. Each has notification_id, title (may be null), message and created_at. Often where integrations report setup problems, discovered devices or failed automations. Read-only: dismissing them is a service (persistent_notification.dismiss).",
        shape(vec![]),
        |ctx, _args| async move { pass(&ctx, "persistent_notification/get", Value::Null).await },
    );
}
