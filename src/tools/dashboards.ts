import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";

const urlPath = z
  .string()
  .optional()
  .describe(
    "Dashboard url_path as shown in its URL (/<url_path>) and in list_dashboards, e.g. 'energy-overview'. Omit for the default dashboard.",
  );

const dashboardId = z
  .string()
  .describe(
    "The 'id' field from list_dashboards — the slugified url_path with underscores (url_path 'my-dash' has id 'my_dash'), NOT the url_path itself.",
  );

export function registerDashboardTools(server: McpServer, ws: HassWsClient) {
  server.tool(
    "list_dashboards",
    "List the Lovelace dashboards (lovelace/dashboards/list) that have a config entry: UI-managed 'storage' dashboards (id, url_path, title, icon, show_in_sidebar, require_admin, mode 'storage') and dashboards defined in configuration.yaml (mode 'yaml', filename). Use the url_path with get_dashboard_config/save_dashboard_config/delete_dashboard_config and the id with update_dashboard/delete_dashboard. The built-in default dashboard is addressed by omitting url_path.",
    {},
    async () => {
      try {
        return ok(await ws.command("lovelace/dashboards/list"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_dashboard",
    "Create a new UI-managed (storage mode) dashboard entry via lovelace/dashboards/create. Requires an admin token. This only registers the dashboard and its sidebar entry — it has no content until you call save_dashboard_config with its url_path. url_path must be unique, must not collide with an existing panel, and must contain a hyphen unless allow_single_word is true. Config authoring only. Returns the created dashboard including its generated id (needed for update_dashboard/delete_dashboard).",
    {
      url_path: z
        .string()
        .describe("URL slug for the dashboard, e.g. 'energy-overview' (needs a hyphen by default)"),
      title: z.string().describe("Title shown in the sidebar and as the dashboard name"),
      icon: z
        .string()
        .optional()
        .describe("Sidebar icon in 'prefix:name' form, e.g. 'mdi:view-dashboard'"),
      require_admin: z
        .boolean()
        .optional()
        .describe("Only admin users can open the dashboard (default false)"),
      show_in_sidebar: z.boolean().optional().describe("Show it in the sidebar (default true)"),
      allow_single_word: z
        .boolean()
        .optional()
        .describe("Allow a url_path without a hyphen, e.g. 'map'"),
    },
    async ({ url_path, title, icon, require_admin, show_in_sidebar, allow_single_word }) => {
      try {
        const payload: Record<string, unknown> = { url_path, title };
        if (icon !== undefined) payload.icon = icon;
        if (require_admin !== undefined) payload.require_admin = require_admin;
        if (show_in_sidebar !== undefined) payload.show_in_sidebar = show_in_sidebar;
        if (allow_single_word !== undefined) payload.allow_single_word = allow_single_word;
        return ok(await ws.command("lovelace/dashboards/create", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_dashboard",
    "Update a UI-managed dashboard's sidebar metadata (lovelace/dashboards/update): title, icon, require_admin and/or show_in_sidebar. Requires an admin token; only storage-mode dashboards can be updated, and url_path cannot be changed. This does not touch the dashboard's cards/views (use save_dashboard_config). At least one field besides dashboard_id is required. Returns the updated dashboard.",
    {
      dashboard_id: dashboardId,
      title: z.string().optional().describe("New title"),
      icon: z
        .string()
        .nullable()
        .optional()
        .describe("New icon in 'prefix:name' form, e.g. 'mdi:home'; null removes the icon"),
      require_admin: z.boolean().optional().describe("Only admin users can open the dashboard"),
      show_in_sidebar: z.boolean().optional().describe("Show it in the sidebar"),
    },
    async ({ dashboard_id, title, icon, require_admin, show_in_sidebar }) => {
      try {
        if (
          title === undefined &&
          icon === undefined &&
          require_admin === undefined &&
          show_in_sidebar === undefined
        ) {
          throw new Error(
            "Provide at least one of 'title', 'icon', 'require_admin' or 'show_in_sidebar' to update the dashboard",
          );
        }
        const payload: Record<string, unknown> = { dashboard_id };
        if (title !== undefined) payload.title = title;
        if (icon !== undefined) payload.icon = icon;
        if (require_admin !== undefined) payload.require_admin = require_admin;
        if (show_in_sidebar !== undefined) payload.show_in_sidebar = show_in_sidebar;
        return ok(await ws.command("lovelace/dashboards/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_dashboard",
    "Delete a UI-managed dashboard (lovelace/dashboards/delete) — removes its sidebar entry AND its stored cards/views config permanently. Requires an admin token; only storage-mode dashboards can be deleted (YAML dashboards are removed from configuration.yaml). Get the dashboard_id from list_dashboards.",
    {
      dashboard_id: dashboardId,
    },
    async ({ dashboard_id }) => {
      try {
        await ws.command("lovelace/dashboards/delete", { dashboard_id });
        return ok({ dashboard_id, deleted: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_dashboard_config",
    "Get a dashboard's full Lovelace config (title, views, cards, or a strategy) via lovelace/config. Omit url_path for the default dashboard. Fails with config_not_found when the dashboard has no saved config yet (it is auto-generated or newly created) — see list_dashboards for the available url_paths. Call this before save_dashboard_config to edit: the save replaces the whole config.",
    {
      url_path: urlPath,
      force: z
        .boolean()
        .optional()
        .describe(
          "Only matters for YAML-mode dashboards: re-read the file instead of using the cache (default false)",
        ),
    },
    async ({ url_path, force }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (url_path !== undefined) payload.url_path = url_path;
        if (force !== undefined) payload.force = force;
        return ok(await ws.command("lovelace/config", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "save_dashboard_config",
    "Save a dashboard's Lovelace config via lovelace/config/save. Requires an admin token and a storage-mode dashboard (YAML dashboards are read-only: edit the file instead). The config REPLACES the stored one entirely, so to edit call get_dashboard_config first and send back the modified object. Home Assistant does not validate card contents — a bad card config only shows an error in the UI. Config authoring only: it changes what dashboards display, not any device.",
    {
      config: z
        .record(z.unknown())
        .describe(
          "Full dashboard config object, e.g. { title, views: [{ title, path, cards: [...] }] } or a strategy dashboard such as { strategy: { type: 'map' } }",
        ),
      url_path: urlPath,
    },
    async ({ config, url_path }) => {
      try {
        const payload: Record<string, unknown> = { config };
        if (url_path !== undefined) payload.url_path = url_path;
        await ws.command("lovelace/config/save", payload);
        return ok({ url_path: url_path ?? null, saved: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_dashboard_config",
    "Delete a dashboard's stored cards/views config (lovelace/config/delete) while keeping the dashboard entry itself — afterwards it has no stored config (get_dashboard_config fails with config_not_found until you save one again). Requires an admin token; YAML dashboards cannot be deleted this way. Irreversible: call get_dashboard_config first if you may want it back. To remove the dashboard entirely use delete_dashboard.",
    {
      url_path: urlPath,
    },
    async ({ url_path }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (url_path !== undefined) payload.url_path = url_path;
        await ws.command("lovelace/config/delete", payload);
        return ok({ url_path: url_path ?? null, deleted: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_lovelace_info",
    "Get Lovelace info (lovelace/info). Returns { resource_mode: 'storage' | 'yaml' } — how the Lovelace resource registry is managed. The *_lovelace_resource tools only work in 'storage' mode.",
    {},
    async () => {
      try {
        return ok(await ws.command("lovelace/info"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_frontend_panels",
    "List the frontend panels (sidebar entries and dashboards) registered in Home Assistant via the get_panels WebSocket command, keyed by url_path. Each has component_name, title, icon, url_path, require_admin, show_in_sidebar, default_visible, config and config_panel_domain. Panels that require admin are omitted when the token's user is not an admin. Includes custom/UI dashboards, so it is a quick way to see what url_paths exist.",
    {},
    async () => {
      try {
        return ok(await ws.command("get_panels"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_frontend_themes",
    "Get the installed frontend themes (frontend/get_themes): { themes, default_theme, default_dark_theme }. 'themes' maps each theme name to its CSS variables, with optional 'modes' { light, dark } overrides (themes come from the frontend: themes: section of configuration.yaml). 'default_dark_theme' may be null. Useful when styling cards. Returns an empty theme set in safe mode or recovery mode.",
    {},
    async () => {
      try {
        return ok(await ws.command("frontend/get_themes"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_frontend_translations",
    "Get backend translation strings for a language and category (frontend/get_translations): { resources: { '<component.domain.category.key>': 'text' } }. Useful for finding the exact UI wording of entity states, service names or config flow steps. The result can be very large when no integration filter is given (it then covers every loaded integration) — pass 'integration' to limit it.",
    {
      language: z.string().describe("Language code, e.g. 'en' or 'de'"),
      category: z
        .string()
        .describe(
          "Translation category, i.e. a top-level key of an integration's translations: e.g. 'entity', 'entity_component', 'config', 'options', 'services', 'selector', 'exceptions', 'issues', 'title'",
        ),
      integration: z
        .array(z.string())
        .optional()
        .describe("Only these integration domains, e.g. ['hue', 'light']"),
      config_flow: z
        .boolean()
        .optional()
        .describe(
          "When no integration is given, also include integrations that are not yet set up but have a config flow",
        ),
    },
    async ({ language, category, integration, config_flow }) => {
      try {
        const payload: Record<string, unknown> = { language, category };
        if (integration !== undefined) payload.integration = integration;
        if (config_flow !== undefined) payload.config_flow = config_flow;
        return ok(await ws.command("frontend/get_translations", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_persistent_notifications",
    "List the active persistent notifications (the bell icon in the UI) via persistent_notification/get. Each has notification_id, title (may be null), message and created_at. Often where integrations report setup problems, discovered devices or failed automations. Read-only: dismissing them is a service (persistent_notification.dismiss).",
    {},
    async () => {
      try {
        return ok(await ws.command("persistent_notification/get"));
      } catch (e) {
        return err(e);
      }
    },
  );
}
