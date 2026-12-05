import { c, wsError, wsHang, wsResult, omitted } from "../lib.mjs";

const cfg = { title: "Home", views: [{ title: "Main", path: "main", cards: [] }] };

const cases = [
  c(
    "list_dashboards",
    {},
    [
      wsResult("lovelace/dashboards/list", [
        { id: "map", url_path: "map", title: "Map", mode: "storage" },
        { url_path: "yaml-dash", title: "Yaml", mode: "yaml", filename: "dash.yaml" },
      ]),
    ],
    "list",
  ),
  c("list_dashboards", {}, [wsResult("lovelace/dashboards/list", [])], "empty"),
  c("list_dashboards", {}, [wsResult("lovelace/dashboards/list", null)], "null result"),
  c("list_dashboards", {}, [wsResult("lovelace/dashboards/list", undefined)], "result omitted"),
  c("list_dashboards", {}, [wsResult("lovelace/dashboards/list", "text")], "string result"),
  c(
    "list_dashboards",
    {},
    [wsError("lovelace/dashboards/list", "unauthorized", "Unauthorized")],
    "websocket error",
  ),
  c("list_dashboards", {}, [wsHang("lovelace/dashboards/list")], "hangs", { slow: true }),

  c(
    "create_dashboard",
    { url_path: "energy-overview", title: "Energy" },
    [
      wsResult("lovelace/dashboards/create", {
        id: "energy_overview",
        url_path: "energy-overview",
      }),
    ],
    "required only",
  ),
  c(
    "create_dashboard",
    {
      url_path: "map",
      title: "Map",
      icon: "mdi:map",
      require_admin: true,
      show_in_sidebar: false,
      allow_single_word: true,
    },
    [wsResult("lovelace/dashboards/create", {})],
    "all fields",
  ),
  c(
    "create_dashboard",
    {
      url_path: "a-b",
      title: "T",
      require_admin: false,
      show_in_sidebar: true,
      allow_single_word: false,
    },
    [wsResult("lovelace/dashboards/create", {})],
    "false and true flags",
  ),
  c(
    "create_dashboard",
    { url_path: "", title: "" },
    [wsResult("lovelace/dashboards/create", {})],
    "empty strings",
  ),
  c(
    "create_dashboard",
    { url_path: "map", title: "Map" },
    [wsResult("lovelace/dashboards/create", undefined)],
    "result omitted",
  ),
  c(
    "create_dashboard",
    { url_path: "map", title: "Map" },
    [wsError("lovelace/dashboards/create", "home_assistant_error", "The URL path needs a hyphen")],
    "websocket error",
  ),

  c(
    "update_dashboard",
    { dashboard_id: "energy_overview", title: "Power", show_in_sidebar: false },
    [wsResult("lovelace/dashboards/update", { id: "energy_overview", title: "Power" })],
    "title and sidebar",
  ),
  c(
    "update_dashboard",
    { dashboard_id: "d", icon: null },
    [wsResult("lovelace/dashboards/update", {})],
    "null icon",
  ),
  c(
    "update_dashboard",
    { dashboard_id: "d", icon: "mdi:home" },
    [wsResult("lovelace/dashboards/update", {})],
    "icon",
  ),
  c(
    "update_dashboard",
    { dashboard_id: "d", require_admin: false },
    [wsResult("lovelace/dashboards/update", {})],
    "require_admin false",
  ),
  c(
    "update_dashboard",
    { dashboard_id: "d", title: "T", icon: "mdi:x", require_admin: true, show_in_sidebar: true },
    [wsResult("lovelace/dashboards/update", null)],
    "all fields",
  ),
  c("update_dashboard", { dashboard_id: "d" }, [], "no field"),
  c(
    "update_dashboard",
    { dashboard_id: "d", title: "" },
    [wsResult("lovelace/dashboards/update", {})],
    "empty title",
  ),
  c(
    "update_dashboard",
    { dashboard_id: "d", title: "T" },
    [wsResult("lovelace/dashboards/update", undefined)],
    "result omitted",
  ),
  c(
    "update_dashboard",
    { dashboard_id: "d", title: "T" },
    [wsError("lovelace/dashboards/update", "not_found", "Unable to find dashboard")],
    "websocket error",
  ),

  c(
    "delete_dashboard",
    { dashboard_id: "energy_overview" },
    [wsResult("lovelace/dashboards/delete", null)],
    "deleted",
  ),
  c(
    "delete_dashboard",
    { dashboard_id: "d" },
    [wsResult("lovelace/dashboards/delete", undefined)],
    "no result",
  ),
  c(
    "delete_dashboard",
    { dashboard_id: "d" },
    [wsError("lovelace/dashboards/delete", "not_found", "Unable to find dashboard")],
    "websocket error",
  ),

  c("get_dashboard_config", {}, [wsResult("lovelace/config", cfg)], "default dashboard"),
  c(
    "get_dashboard_config",
    { url_path: "energy-overview", force: true },
    [wsResult("lovelace/config", { views: [] })],
    "url_path and force",
  ),
  c(
    "get_dashboard_config",
    { force: false },
    [wsResult("lovelace/config", { strategy: { type: "map" } })],
    "force false",
  ),
  c("get_dashboard_config", { url_path: "" }, [wsResult("lovelace/config", cfg)], "empty url_path"),
  c("get_dashboard_config", {}, [wsResult("lovelace/config", undefined)], "result omitted"),
  c("get_dashboard_config", {}, [wsResult("lovelace/config", null)], "null result"),
  c(
    "get_dashboard_config",
    { url_path: "new-dash" },
    [wsError("lovelace/config", "config_not_found", "No config found.")],
    "no config yet",
  ),

  c(
    "save_dashboard_config",
    { config: { title: "Home", views: [{ title: "Main", cards: [] }] } },
    [wsResult("lovelace/config/save", null)],
    "default dashboard",
  ),
  c(
    "save_dashboard_config",
    { config: { strategy: { type: "map" } }, url_path: "map" },
    [wsResult("lovelace/config/save", null)],
    "url_path",
  ),
  c(
    "save_dashboard_config",
    { config: {} },
    [wsResult("lovelace/config/save", undefined)],
    "empty config",
  ),
  c(
    "save_dashboard_config",
    { config: { b: 1.0, a: [1, 2.5, null], 2: "two", 1: "one", e: 1e-7, s: 'ü"\n😀' } },
    [wsResult("lovelace/config/save", {})],
    "config formatting",
  ),
  c(
    "save_dashboard_config",
    { config: { views: [] }, url_path: "x-y" },
    [wsError("lovelace/config/save", "unauthorized", "Unauthorized")],
    "websocket error",
  ),

  c("delete_dashboard_config", {}, [wsResult("lovelace/config/delete", null)], "default dashboard"),
  c(
    "delete_dashboard_config",
    { url_path: "energy-overview" },
    [wsResult("lovelace/config/delete", null)],
    "url_path",
  ),
  c(
    "delete_dashboard_config",
    { url_path: "x-y" },
    [wsError("lovelace/config/delete", "config_not_found", "No config found.")],
    "websocket error",
  ),

  c(
    "get_lovelace_info",
    {},
    [wsResult("lovelace/info", { resource_mode: "storage" })],
    "resource mode",
  ),
  c("get_lovelace_info", {}, [wsResult("lovelace/info", undefined)], "result omitted"),
  c("get_lovelace_info", {}, [wsError("lovelace/info", "unauthorized", "Unauthorized")], "error"),

  c(
    "list_frontend_panels",
    {},
    [
      wsResult("get_panels", {
        map: { component_name: "map", title: "map", url_path: "map", require_admin: false },
      }),
    ],
    "panels",
  ),
  c("list_frontend_panels", {}, [wsResult("get_panels", {})], "no panels"),
  c("list_frontend_panels", {}, [wsError("get_panels", "unauthorized", "Unauthorized")], "error"),

  c(
    "get_frontend_themes",
    {},
    [
      wsResult("frontend/get_themes", {
        themes: { dark_blue: { "primary-color": "#123456" } },
        default_theme: "default",
        default_dark_theme: null,
      }),
    ],
    "themes",
  ),
  c("get_frontend_themes", {}, [wsError("frontend/get_themes", "x", "Failed")], "error"),

  c(
    "get_frontend_translations",
    { language: "de", category: "entity" },
    [wsResult("frontend/get_translations", { resources: {} })],
    "language and category",
  ),
  c(
    "get_frontend_translations",
    { language: "en", category: "title", integration: ["hue", "light"], config_flow: false },
    [
      wsResult("frontend/get_translations", {
        resources: { "component.hue.title": "Philips Hue" },
      }),
    ],
    "integration and config_flow",
  ),
  c(
    "get_frontend_translations",
    { language: "en", category: "title", integration: [], config_flow: true },
    [wsResult("frontend/get_translations", { resources: {} })],
    "empty integration list",
  ),
  c(
    "get_frontend_translations",
    { language: "en", category: "title" },
    [wsResult("frontend/get_translations", undefined)],
    "result omitted",
  ),
  c(
    "get_frontend_translations",
    { language: "xx", category: "title" },
    [wsError("frontend/get_translations", "invalid_format", "Invalid language")],
    "websocket error",
  ),

  c(
    "list_persistent_notifications",
    {},
    [
      wsResult("persistent_notification/get", [
        {
          notification_id: "config_entry_discovery",
          title: null,
          message: "New devices discovered",
          created_at: "2026-11-28T08:00:00+00:00",
        },
      ]),
    ],
    "notifications",
  ),
  c("list_persistent_notifications", {}, [wsResult("persistent_notification/get", [])], "none"),
  c(
    "list_persistent_notifications",
    {},
    [wsError("persistent_notification/get", "unauthorized", "Unauthorized")],
    "error",
  ),
];

export default [...cases, ...omitted(cases)];
