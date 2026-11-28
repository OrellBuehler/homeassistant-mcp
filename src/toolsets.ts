import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import type { HassClient } from "./hass/rest.js";
import type { HassWsClient } from "./hass/ws.js";
import { registerEntityTools } from "./tools/entities.js";
import { registerServiceTools } from "./tools/services.js";
import { registerSystemTools } from "./tools/system.js";
import { registerTemplateTools } from "./tools/templates.js";
import { registerHistoryTools } from "./tools/history.js";
import { registerReloadTools } from "./tools/reload.js";
import { registerAutomationTools } from "./tools/automations.js";
import { registerRegistryTools } from "./tools/registry.js";
import { registerEnergyTools } from "./tools/energy.js";
import { registerTraceTools } from "./tools/trace.js";
import { registerZhaTools } from "./tools/zha.js";
import { registerHacsTools } from "./tools/hacs.js";
import { registerResourceTools } from "./tools/resources.js";
import { registerOrganizationTools } from "./tools/organization.js";
import { registerDashboardTools } from "./tools/dashboards.js";
import { registerListTools } from "./tools/lists.js";
import { registerHelperTools } from "./tools/helpers.js";
import { registerScriptTools } from "./tools/scripts.js";
import { registerIntegrationTools } from "./tools/integrations.js";
import { registerDiagnosticsTools } from "./tools/diagnostics.js";
import { registerStatisticsTools } from "./tools/statistics.js";
import { registerBackupTools } from "./tools/backup.js";
import { registerAuthTools } from "./tools/auth.js";
import { registerControlTools } from "./tools/control.js";
import { registerRawTools } from "./tools/raw.js";

export interface Toolset {
  name: string;
  summary: string;
  enabledByDefault: boolean;
  write: string[];
  register: (server: McpServer, client: HassClient, ws: HassWsClient) => void;
}

export const TOOLSETS: Toolset[] = [
  {
    name: "entities",
    summary: "Entity states and domains",
    enabledByDefault: true,
    write: [],
    register: (s, c) => registerEntityTools(s, c),
  },
  {
    name: "services",
    summary: "Service and event catalog",
    enabledByDefault: true,
    write: [],
    register: (s, c) => registerServiceTools(s, c),
  },
  {
    name: "system",
    summary: "Core config, config check, error log",
    enabledByDefault: true,
    write: [],
    register: (s, c) => registerSystemTools(s, c),
  },
  {
    name: "templates",
    summary: "Jinja2 template rendering",
    enabledByDefault: true,
    write: [],
    register: (s, c) => registerTemplateTools(s, c),
  },
  {
    name: "history",
    summary: "State history and logbook",
    enabledByDefault: true,
    write: [],
    register: (s, c) => registerHistoryTools(s, c),
  },
  {
    name: "reload",
    summary: "Reload YAML config domains",
    enabledByDefault: true,
    write: ["reload"],
    register: (s, c) => registerReloadTools(s, c),
  },
  {
    name: "automations",
    summary: "Automation config authoring",
    enabledByDefault: true,
    write: ["upsert_automation", "delete_automation"],
    register: (s, c) => registerAutomationTools(s, c),
  },
  {
    name: "registry",
    summary: "Entity, device, area and label registries",
    enabledByDefault: true,
    write: ["rename_entity", "set_entity_enabled", "remove_entity", "rename_device"],
    register: (s, _c, w) => registerRegistryTools(s, w),
  },
  {
    name: "energy",
    summary: "Energy dashboard preferences",
    enabledByDefault: true,
    write: [
      "save_energy_prefs",
      "add_energy_devices",
      "remove_energy_devices",
      "set_energy_grid_source",
      "set_energy_solar_source",
    ],
    register: (s, c, w) => registerEnergyTools(s, w, c),
  },
  {
    name: "trace",
    summary: "Automation and script traces",
    enabledByDefault: true,
    write: [],
    register: (s, c, w) => registerTraceTools(s, w, c),
  },
  {
    name: "zha",
    summary: "ZHA Zigbee groups",
    enabledByDefault: true,
    write: [
      "create_zha_group",
      "add_zha_group_members",
      "remove_zha_group_members",
      "remove_zha_group",
    ],
    register: (s, _c, w) => registerZhaTools(s, w),
  },
  {
    name: "hacs",
    summary: "HACS repositories",
    enabledByDefault: true,
    write: ["remove_hacs_repository"],
    register: (s, _c, w) => registerHacsTools(s, w),
  },
  {
    name: "resources",
    summary: "Lovelace resources",
    enabledByDefault: true,
    write: ["create_lovelace_resource", "update_lovelace_resource", "delete_lovelace_resource"],
    register: (s, _c, w) => registerResourceTools(s, w),
  },
  {
    name: "integrations",
    summary: "Config entries, config/options flows, manifests, credentials, diagnostics",
    enabledByDefault: true,
    write: [
      "update_config_entry",
      "set_config_entry_enabled",
      "reload_config_entry",
      "delete_config_entry",
      "ignore_config_flow",
      "rename_config_subentry",
      "delete_config_subentry",
      "start_config_flow",
      "start_options_flow",
      "start_subentry_flow",
      "get_config_flow_state",
      "submit_config_flow_step",
      "abort_config_flow",
      "create_application_credential",
      "delete_application_credential",
    ],
    register: (s, c, w) => registerIntegrationTools(s, w, c),
  },
  {
    name: "organization",
    summary: "Areas, floors, labels, categories, full registry entries, voice exposure",
    enabledByDefault: true,
    write: [
      "create_area",
      "update_area",
      "delete_area",
      "reorder_areas",
      "create_floor",
      "update_floor",
      "delete_floor",
      "reorder_floors",
      "create_label",
      "update_label",
      "delete_label",
      "create_category",
      "update_category",
      "delete_category",
      "update_registry_entity",
      "update_entity_registry_settings",
      "update_device",
      "remove_device",
      "set_entity_exposure",
      "set_expose_new_entities",
    ],
    register: (s, _c, w) => registerOrganizationTools(s, w),
  },
  {
    name: "dashboards",
    summary: "Lovelace dashboards and configs, frontend panels, themes, notifications",
    enabledByDefault: true,
    write: [
      "create_dashboard",
      "update_dashboard",
      "delete_dashboard",
      "save_dashboard_config",
      "delete_dashboard_config",
    ],
    register: (s, _c, w) => registerDashboardTools(s, w),
  },
  {
    name: "diagnostics",
    summary: "System log, repairs, log levels, config validation, targets, device automations",
    enabledByDefault: true,
    write: ["ignore_repair", "set_integration_log_level", "set_module_log_level"],
    register: (s, _c, w) => registerDiagnosticsTools(s, w),
  },
  {
    name: "statistics",
    summary: "Recorder long-term statistics: query, validate, repair",
    enabledByDefault: true,
    write: [
      "refresh_statistics_issues",
      "clear_statistics",
      "update_statistics_metadata",
      "change_statistics_unit",
      "import_statistics",
      "adjust_sum_statistics",
    ],
    register: (s, _c, w) => registerStatisticsTools(s, w),
  },
  {
    name: "backup",
    summary: "Backups: list, create, configure, delete, restore",
    enabledByDefault: false,
    write: [
      "update_backup_config",
      "create_backup",
      "create_backup_with_automatic_settings",
      "delete_backup",
      "restore_backup",
      "set_supervisor_update_options",
    ],
    register: (s, _c, w) => registerBackupTools(s, w),
  },
  {
    name: "auth",
    summary: "Users and refresh tokens",
    enabledByDefault: false,
    write: [
      "create_user",
      "update_user",
      "delete_user",
      "delete_refresh_token",
      "delete_all_refresh_tokens",
      "set_refresh_token_expiry",
      "update_own_profile",
    ],
    register: (s, _c, w) => registerAuthTools(s, w),
  },
  {
    name: "lists",
    summary: "Household data: calendars, to-do lists, shopping list",
    enabledByDefault: false,
    write: [
      "create_calendar_event",
      "update_calendar_event",
      "delete_calendar_event",
      "move_todo_item",
      "add_shopping_list_item",
      "update_shopping_list_item",
      "remove_shopping_list_item",
      "clear_completed_shopping_items",
      "reorder_shopping_list",
    ],
    register: (s, c, w) => registerListTools(s, w, c),
  },
  {
    name: "helpers",
    summary: "UI-managed helpers: input_*, counter, timer, schedule, zone, person, tag",
    enabledByDefault: true,
    write: ["create_helper", "update_helper", "delete_helper"],
    register: (s, _c, w) => registerHelperTools(s, w),
  },
  {
    name: "scripts",
    summary: "Script and scene config authoring, blueprints",
    enabledByDefault: true,
    write: [
      "upsert_script",
      "delete_script",
      "upsert_scene",
      "delete_scene",
      "save_blueprint",
      "delete_blueprint",
    ],
    register: (s, c, w) => registerScriptTools(s, c, w),
  },
  {
    name: "control",
    summary: "Device control: call services, set states, fire events",
    enabledByDefault: false,
    write: [
      "call_service",
      "set_state",
      "delete_state",
      "fire_event",
      "handle_intent",
      "execute_script",
      "process_conversation",
    ],
    register: (s, c, w) => registerControlTools(s, c, w),
  },
  {
    name: "raw",
    summary: "Unrestricted REST and WebSocket passthrough",
    enabledByDefault: false,
    write: ["ws_command", "rest_request"],
    register: (s, c, w) => registerRawTools(s, c, w),
  },
];

export interface ToolOptions {
  toolsets: Set<string>;
  readOnly: boolean;
  disabledTools: Set<string>;
  warnings: string[];
}

function splitList(value: string | undefined): string[] {
  return (value ?? "")
    .split(",")
    .map((s) => s.trim().toLowerCase())
    .filter(Boolean);
}

export function parseToolOptions(env: Record<string, string | undefined>): ToolOptions {
  const known = new Set(TOOLSETS.map((t) => t.name));
  const defaults = TOOLSETS.filter((t) => t.enabledByDefault).map((t) => t.name);
  const warnings: string[] = [];
  const tokens = splitList(env.HASS_TOOLSETS);
  const added = tokens.filter((t) => !t.startsWith("-"));
  const removed = tokens.filter((t) => t.startsWith("-")).map((t) => t.slice(1));
  const toolsets = new Set<string>(added.length === 0 ? defaults : []);
  for (const token of added) {
    if (token === "default") defaults.forEach((n) => toolsets.add(n));
    else if (token === "all") known.forEach((n) => toolsets.add(n));
    else if (known.has(token)) toolsets.add(token);
    else warnings.push(`HASS_TOOLSETS: unknown toolset '${token}' ignored`);
  }
  for (const token of removed) {
    if (!known.has(token)) warnings.push(`HASS_TOOLSETS: unknown toolset '${token}' ignored`);
    toolsets.delete(token);
  }
  return {
    toolsets,
    readOnly: /^(1|true|yes|on)$/i.test((env.HASS_READ_ONLY ?? "").trim()),
    disabledTools: new Set(splitList(env.HASS_DISABLED_TOOLS)),
    warnings,
  };
}

export function registerToolsets(
  server: McpServer,
  client: HassClient,
  ws: HassWsClient,
  options: ToolOptions,
) {
  const target = server as unknown as { tool: (...args: unknown[]) => unknown };
  for (const toolset of TOOLSETS) {
    if (!options.toolsets.has(toolset.name)) continue;
    const gated = {
      tool: (name: string, ...rest: unknown[]) => {
        if (options.disabledTools.has(name)) return;
        if (options.readOnly && toolset.write.includes(name)) return;
        target.tool(name, ...rest);
      },
    };
    toolset.register(gated as unknown as McpServer, client, ws);
  }
}
