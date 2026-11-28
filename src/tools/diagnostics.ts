import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err, domainOf } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";

interface SystemLogEntry {
  name?: string;
  level?: string;
  message?: string[];
  source?: [string, number];
  count?: number;
  timestamp?: number;
  first_occurred?: number;
  exception?: string;
}

interface RepairIssue {
  ignored?: boolean;
}

interface LogLevelRow {
  domain: string;
  level: number;
}

interface LabsFeature {
  domain: string;
  preview_feature: string;
  enabled: boolean;
}

interface ValidationSection {
  valid: boolean;
  error: string | null;
}

interface LogbookEvent {
  when?: number | string;
}

const LEVEL_NAMES: Record<number, string> = {
  0: "NOTSET",
  10: "DEBUG",
  20: "INFO",
  30: "WARNING",
  40: "ERROR",
  50: "CRITICAL",
};

const TARGET_KEYS = ["entity_id", "device_id", "area_id", "floor_id", "label_id"];

const idList = () => z.union([z.string(), z.array(z.string())]);

const targetIds = () => ({
  entity_id: idList().optional().describe("entity_id or list of entity_ids"),
  device_id: idList().optional().describe("device registry id or list (see list_devices)"),
  area_id: idList().optional().describe("area_id or list (see list_areas)"),
  floor_id: idList().optional().describe("floor_id or list"),
  label_id: idList().optional().describe("label_id or list (see list_labels)"),
});

const targetSchema = () =>
  z
    .object({
      ...targetIds(),
      exclude: z
        .object(targetIds())
        .optional()
        .describe("Same keys; entities these resolve to are removed from the target"),
    })
    .describe(
      "Target selection as used in an action's 'target:' block: entity_id, device_id, area_id, floor_id and/or label_id",
    );

const logLevelSchema = z
  .enum(["CRITICAL", "ERROR", "WARNING", "INFO", "DEBUG", "NOTSET"])
  .describe("Log level; NOTSET removes the override so the logger inherits its parent's level");

const persistenceSchema = z
  .enum(["none", "once", "permanent"])
  .optional()
  .describe(
    "How long the level lasts: 'none' (default) until Home Assistant restarts, 'once' for the next restart only, 'permanent' across all restarts",
  );

const capabilitiesAutomation = z
  .record(z.unknown())
  .describe(
    "One item exactly as returned by list_device_automations (platform/domain/device_id/type/...)",
  );

function iso(seconds: unknown): string | null {
  if (typeof seconds !== "number" || Number.isNaN(seconds)) return null;
  return new Date(seconds * 1000).toISOString();
}

function requireTarget(target: Record<string, unknown>) {
  const present = TARGET_KEYS.some((key) => {
    const value = target[key];
    return Array.isArray(value) ? value.length > 0 : typeof value === "string" && value !== "";
  });
  if (!present) {
    throw new Error(
      "target needs at least one of entity_id, device_id, area_id, floor_id or label_id",
    );
  }
}

function targetPayload(
  target: Record<string, unknown>,
  expand_group: boolean | undefined,
  primary_entities_only?: boolean,
) {
  requireTarget(target);
  const payload: Record<string, unknown> = { target };
  if (expand_group !== undefined) payload.expand_group = expand_group;
  if (primary_entities_only !== undefined) payload.primary_entities_only = primary_entities_only;
  return payload;
}

export function registerDiagnosticsTools(server: McpServer, ws: HassWsClient) {
  server.tool(
    "list_system_log",
    "List the Home Assistant system log via the WebSocket API (system_log/list): de-duplicated WARNING-and-above entries since the last restart, newest first (HA keeps 50 distinct entries by default). Each entry has the logger name, level, up to 5 distinct message texts, source [file, line], count, first_occurred, timestamp and has_exception. Structured alternative to get_error_log — good first stop for why an integration or automation misbehaves. Tracebacks are only included with include_exceptions. Requires an admin token.",
    {
      level: z
        .enum(["WARNING", "ERROR", "CRITICAL"])
        .optional()
        .describe("Only entries of exactly this level"),
      search: z
        .string()
        .optional()
        .describe("Case-insensitive text to find in the logger name, messages or source file"),
      limit: z
        .number()
        .int()
        .min(1)
        .optional()
        .describe("Max entries to return (default 20, newest first)"),
      include_exceptions: z
        .boolean()
        .optional()
        .describe("Include the full traceback text of each entry (can be long)"),
    },
    async ({ level, search, limit, include_exceptions }) => {
      try {
        const list = ((await ws.command("system_log/list")) ?? []) as SystemLogEntry[];
        const needle = search?.toLowerCase();
        const matched = list.filter((e) => {
          if (level && e.level !== level) return false;
          if (!needle) return true;
          const haystack = [e.name ?? "", ...(e.message ?? []), String(e.source?.[0] ?? "")];
          return haystack.some((part) => part.toLowerCase().includes(needle));
        });
        const entries = matched.slice(0, limit ?? 20).map((e) => {
          const row: Record<string, unknown> = {
            name: e.name,
            level: e.level,
            message: e.message,
            source: e.source,
            count: e.count,
            first_occurred: iso(e.first_occurred),
            timestamp: iso(e.timestamp),
            has_exception: Boolean(e.exception),
          };
          if (include_exceptions && e.exception) row.exception = e.exception;
          return row;
        });
        return ok({ count: entries.length, total: matched.length, entries });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_repairs",
    "List the active issues on Home Assistant's Repairs dashboard via the WebSocket API (repairs/list_issues): domain, issue_id, severity (critical/error/warning), translation_key and translation_placeholders (what the issue is about), is_fixable, ignored, breaks_in_ha_version, learn_more_url and created. Check this after upgrades or when an integration misbehaves. Use get_repair_issue_data for an issue's payload.",
    {
      include_ignored: z
        .boolean()
        .optional()
        .describe("Include issues the user has ignored (default true)"),
    },
    async ({ include_ignored }) => {
      try {
        const res = (await ws.command("repairs/list_issues")) as { issues?: RepairIssue[] };
        let issues = res?.issues ?? [];
        if (include_ignored === false) issues = issues.filter((i) => !i.ignored);
        return ok({ count: issues.length, issues });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_repair_issue_data",
    "Get the data payload attached to one repair issue via the WebSocket API (repairs/get_issue_data) — the integration-specific details behind an entry from list_repairs. Returns { issue_data } (null when the integration attached none). Errors with unknown_issue if the domain/issue_id pair does not exist.",
    {
      domain: z.string().describe("The issue's 'domain' from list_repairs"),
      issue_id: z.string().describe("The issue's 'issue_id' from list_repairs"),
    },
    async ({ domain, issue_id }) => {
      try {
        return ok(await ws.command("repairs/get_issue_data", { domain, issue_id }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "ignore_repair",
    "Ignore or un-ignore a repair issue via the WebSocket API (repairs/ignore_issue). Ignoring only hides the issue from the Repairs dashboard (it records the current HA version as dismissed_version); it does not fix the underlying problem, and ignore=false restores it. Get domain and issue_id from list_repairs.",
    {
      domain: z.string().describe("The issue's 'domain' from list_repairs"),
      issue_id: z.string().describe("The issue's 'issue_id' from list_repairs"),
      ignore: z
        .boolean()
        .optional()
        .describe("true to ignore (default), false to un-ignore the issue"),
    },
    async ({ domain, issue_id, ignore }) => {
      try {
        const value = ignore ?? true;
        await ws.command("repairs/ignore_issue", { domain, issue_id, ignore: value });
        return ok({ domain, issue_id, ignored: value });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_log_levels",
    "List the effective log level of every loaded or discovered integration via the WebSocket API (logger/log_info), sorted by domain. level is the numeric Python level and level_name its name (DEBUG 10, INFO 20, WARNING 30, ERROR 40, CRITICAL 50). Use before set_integration_log_level to see what is already verbose.",
    {
      search: z
        .string()
        .optional()
        .describe("Case-insensitive text to find in the integration domain"),
    },
    async ({ search }) => {
      try {
        const list = ((await ws.command("logger/log_info")) ?? []) as LogLevelRow[];
        const needle = search?.toLowerCase();
        const integrations = list
          .filter((row) => !needle || row.domain.toLowerCase().includes(needle))
          .map((row) => ({
            domain: row.domain,
            level: row.level,
            level_name: LEVEL_NAMES[row.level] ?? String(row.level),
          }))
          .sort((a, b) => a.domain.localeCompare(b.domain));
        return ok({ count: integrations.length, integrations });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_integration_log_level",
    "Set the log level of an integration (all of its loggers) at runtime via the WebSocket API (logger/integration_log_level) — the equivalent of the Enable debug logging button. Set DEBUG, reproduce the problem, then read the output with get_error_log or list_system_log and set it back (NOTSET removes the override). Changes logging only, not device state. Requires an admin token; errors if the integration does not exist.",
    {
      integration: z.string().describe("Integration domain, e.g. 'zha', 'hue', 'mqtt'"),
      level: logLevelSchema,
      persistence: persistenceSchema,
    },
    async ({ integration, level, persistence }) => {
      try {
        const value = persistence ?? "none";
        await ws.command("logger/integration_log_level", {
          integration,
          level,
          persistence: value,
        });
        return ok({ integration, level, persistence: value });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_module_log_level",
    "Set the log level of a single Python logger/module at runtime via the WebSocket API (logger/log_level), e.g. 'homeassistant.components.mqtt.client' or a third-party library name — finer grained than set_integration_log_level. Changes logging only, not device state; use NOTSET to remove the override. Requires an admin token.",
    {
      module: z.string().describe("Logger name, e.g. 'homeassistant.components.zha.core.gateway'"),
      level: logLevelSchema,
      persistence: persistenceSchema,
    },
    async ({ module, level, persistence }) => {
      try {
        const value = persistence ?? "none";
        await ws.command("logger/log_level", { module, level, persistence: value });
        return ok({ module, level, persistence: value });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_hardware_info",
    "Get information about the hardware Home Assistant runs on via the WebSocket API (hardware/info): entries with name, board (hassio_board_id, manufacturer, model, revision), dongle (USB vid, pid, serial_number, manufacturer, description), config_entries and url — e.g. a Raspberry Pi/Green/Yellow board or a Zigbee/Z-Wave stick. Returns { hardware: [...] }, empty on generic installs. Requires the hardware integration (part of default_config).",
    {},
    async () => {
      try {
        return ok(await ws.command("hardware/info"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_network_config",
    "Get Home Assistant's network adapters and which of them are configured for discovery and local services via the WebSocket API (network): { adapters: [{ name, index, enabled, auto, default, ipv4, ipv6 }], configured_adapters }. Read-only. Requires an admin token.",
    {},
    async () => {
      try {
        return ok(await ws.command("network"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_network_urls",
    "Get the URLs Home Assistant considers its own via the WebSocket API (network/url): { internal, external, cloud }, each a URL or null when not available. Useful when generating links or checking that the Home Assistant URL settings are correct.",
    {},
    async () => {
      try {
        return ok(await ws.command("network/url"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_labs_features",
    "List Home Assistant Labs preview features for the loaded integrations via the WebSocket API (labs/list): preview_feature, domain, enabled, is_built_in and the feedback/learn_more/report_issue URLs. Read-only — this server does not toggle them. Requires an admin token.",
    {
      enabled: z
        .boolean()
        .optional()
        .describe("Only features that are enabled (true) or disabled (false)"),
    },
    async ({ enabled }) => {
      try {
        const res = (await ws.command("labs/list")) as { features?: LabsFeature[] };
        let features = res?.features ?? [];
        if (enabled !== undefined) features = features.filter((f) => f.enabled === enabled);
        return ok({ count: features.length, features });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_update_release_notes",
    "Get the full release notes of an update entity via the WebSocket API (update/release_notes) — e.g. to read what changes before updating a core, add-on or HACS item. Only update.* entities that advertise release-notes support and are available; otherwise Home Assistant returns an error. Returns { entity_id, release_notes } (usually Markdown). Requires an admin token.",
    {
      entity_id: z
        .string()
        .describe("An update.* entity id, e.g. 'update.home_assistant_core_update'"),
    },
    async ({ entity_id }) => {
      try {
        if (domainOf(entity_id) !== "update") {
          throw new Error(
            `Release notes are only available for update.* entities, got ${entity_id}`,
          );
        }
        const notes = await ws.command("update/release_notes", { entity_id });
        return ok({ entity_id, release_notes: notes ?? null });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_analytics_preferences",
    "Get Home Assistant's analytics settings via the WebSocket API (analytics): { preferences: { base, usage, statistics, diagnostics }, onboarded } — which anonymous data categories are shared with the Home Assistant project. Read-only. Requires an admin token.",
    {},
    async () => {
      try {
        return ok(await ws.command("analytics"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_recorder_info",
    "Get the status of the recorder (the database behind history and statistics) via the WebSocket API (recorder/info): recording, thread_running, backlog and max_backlog (events queued for the database), migration_in_progress, migration_is_live and db_in_default_location. A growing backlog or recording=false explains missing history.",
    {},
    async () => {
      try {
        return ok(await ws.command("recorder/info"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "validate_automation_config",
    "Validate trigger, condition and/or action snippets against Home Assistant's own schemas via the WebSocket API (validate_config) WITHOUT saving or running anything. Pass any of triggers, conditions, actions in the same shape as in automations.yaml (a single item or a list); sections you omit are not checked. Returns { valid, triggers?, conditions?, actions? } where each section is { valid, error } and error is HA's message (unknown option, bad template, invalid device trigger, ...). Run this before upsert_automation.",
    {
      triggers: z
        .unknown()
        .optional()
        .describe("Trigger(s), e.g. [{ trigger: 'state', entity_id: 'light.kitchen', to: 'on' }]"),
      conditions: z
        .unknown()
        .optional()
        .describe(
          "Condition(s), e.g. [{ condition: 'state', entity_id: 'light.kitchen', state: 'on' }]",
        ),
      actions: z
        .unknown()
        .optional()
        .describe(
          "Action(s), e.g. [{ action: 'light.turn_on', target: { entity_id: 'light.kitchen' } }]",
        ),
    },
    async ({ triggers, conditions, actions }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (triggers !== undefined) payload.triggers = triggers;
        if (conditions !== undefined) payload.conditions = conditions;
        if (actions !== undefined) payload.actions = actions;
        if (Object.keys(payload).length === 0) {
          throw new Error(
            "Provide at least one of 'triggers', 'conditions' or 'actions' to validate",
          );
        }
        const result = ((await ws.command("validate_config", payload)) ?? {}) as Record<
          string,
          ValidationSection
        >;
        const valid = Object.values(result).every((section) => section.valid);
        return ok({ valid, ...result });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "test_condition",
    "Evaluate ONE condition against live Home Assistant state right now via the WebSocket API (test_condition) and return { result: true|false, template_errors? }. Nothing is executed or changed — use it to check whether a state/numeric_state/template/time/sun/zone/and/or/not condition would pass at this moment, or why a template condition errors. Optional variables are exposed to templates (e.g. a mock 'trigger' object). Invalid conditions return HA's validation error. Requires an admin token.",
    {
      condition: z
        .record(z.unknown())
        .describe(
          "A single condition, e.g. { condition: 'numeric_state', entity_id: 'sensor.temp', above: 20 }",
        ),
      variables: z
        .record(z.unknown())
        .optional()
        .describe("Variables available to templates in the condition"),
    },
    async ({ condition, variables }) => {
      try {
        const payload: Record<string, unknown> = { condition };
        if (variables !== undefined) payload.variables = variables;
        return ok(await ws.command("test_condition", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_entity_sources",
    "Find which integration provides each entity via the WebSocket API (entity/source): rows of { entity_id, integration }. Covers entities set up through an integration platform, including ones missing from the entity registry. Filter by entity_ids or integration, otherwise every entity is returned.",
    {
      entity_ids: z.array(z.string()).optional().describe("Only these entity_ids"),
      integration: z
        .string()
        .optional()
        .describe("Only entities provided by this integration domain, e.g. 'template', 'mqtt'"),
    },
    async ({ entity_ids, integration }) => {
      try {
        const sources = ((await ws.command("entity/source")) ?? {}) as Record<
          string,
          { domain?: string }
        >;
        const wanted = entity_ids ? new Set(entity_ids) : undefined;
        const entities = Object.entries(sources)
          .map(([entity_id, source]) => ({ entity_id, integration: source?.domain ?? null }))
          .filter((row) => !wanted || wanted.has(row.entity_id))
          .filter((row) => !integration || row.integration === integration);
        return ok({ count: entities.length, entities });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_target_components",
    "List which triggers, conditions or services can be used with the entities in a target, via the WebSocket API (get_triggers_for_target / get_conditions_for_target / get_services_for_target). Resolves the target (entities, devices, areas, floors, labels) like an action's target: block and returns the sorted ids of every component that applies to at least one resulting entity, e.g. 'light.turn_on'. Use it to find valid trigger/condition/action types when authoring automations for an area or device.",
    {
      kind: z.enum(["triggers", "conditions", "services"]).describe("What to list"),
      target: targetSchema(),
      expand_group: z
        .boolean()
        .optional()
        .describe("Expand group entities into their members (HA default true)"),
    },
    async ({ kind, target, expand_group }) => {
      try {
        const payload = targetPayload(target, expand_group);
        let result: unknown;
        if (kind === "triggers") {
          result = await ws.command("get_triggers_for_target", payload);
        } else if (kind === "conditions") {
          result = await ws.command("get_conditions_for_target", payload);
        } else {
          result = await ws.command("get_services_for_target", payload);
        }
        const items = [...((result ?? []) as string[])].sort();
        return ok({ kind, count: items.length, items });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "resolve_target",
    "Resolve a target to the concrete entities, devices and areas it refers to via the WebSocket API (extract_from_target) — what an action's target: block would actually hit. Returns referenced_entities, referenced_devices, referenced_areas and missing_devices/missing_areas/missing_floors/missing_labels (ids that do not exist). Use explain_target to see which part of the target contributes which entities.",
    {
      target: targetSchema(),
      expand_group: z
        .boolean()
        .optional()
        .describe("Expand group entities into their members (HA default false)"),
      primary_entities_only: z
        .boolean()
        .optional()
        .describe(
          "Skip config/diagnostic entities reached through a device or area (HA default true)",
        ),
    },
    async ({ target, expand_group, primary_entities_only }) => {
      try {
        return ok(
          await ws.command(
            "extract_from_target",
            targetPayload(target, expand_group, primary_entities_only),
          ),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "explain_target",
    "Explain how a target resolves via the WebSocket API (explain_target): for each included item (entity, device, area, floor, label) the entities it contributes, and for each exclude the entities it removed. Returns { includes: [{ type, id, entities, referenced_areas, referenced_devices }], excludes: [{ type, id, removed }] }. An exclude whose removed list is empty has no effect. Useful for debugging why an action hits too many or too few entities.",
    {
      target: targetSchema(),
      expand_group: z
        .boolean()
        .optional()
        .describe("Expand group entities into their members (HA default true)"),
      primary_entities_only: z
        .boolean()
        .optional()
        .describe(
          "Skip config/diagnostic entities reached through a device or area (HA default true)",
        ),
    },
    async ({ target, expand_group, primary_entities_only }) => {
      try {
        return ok(
          await ws.command(
            "explain_target",
            targetPayload(target, expand_group, primary_entities_only),
          ),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "slugify_text",
    "Slugify text exactly the way Home Assistant does via the WebSocket API (slugify): lowercase, transliterated, non-alphanumerics to underscores. Returns { slug }. Use it to predict the entity_id of a UI-created automation, script or helper from its name (e.g. 'Kitchen Light On' -> automation.kitchen_light_on) before referencing it.",
    { text: z.string().describe("Text to slugify, e.g. an automation alias") },
    async ({ text }) => {
      try {
        return ok(await ws.command("slugify", { text }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_device_automations",
    "List the device triggers, conditions or actions an integration offers for a device via the WebSocket API (device_automation/trigger|condition|action/list). Each item is a ready-to-use device trigger/condition/action config (domain, device_id, type, entity_id where applicable, plus metadata). Use get_device_automation_capabilities for the extra options an item accepts. Errors if the device does not exist.",
    {
      kind: z.enum(["trigger", "condition", "action"]).describe("Which kind of device automation"),
      device_id: z.string().describe("Device registry id, as returned by list_devices"),
    },
    async ({ kind, device_id }) => {
      try {
        let result: unknown;
        if (kind === "trigger") {
          result = await ws.command("device_automation/trigger/list", { device_id });
        } else if (kind === "condition") {
          result = await ws.command("device_automation/condition/list", { device_id });
        } else {
          result = await ws.command("device_automation/action/list", { device_id });
        }
        const automations = (result ?? []) as unknown[];
        return ok({ device_id, kind, count: automations.length, automations });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_device_automation_capabilities",
    "Get the extra options a device trigger, condition or action accepts via the WebSocket API (device_automation/trigger|condition|action/capabilities): returns { extra_fields: [...] } describing additional fields such as 'for' durations or above/below thresholds, or {} if there are none. Pass an item returned by list_device_automations.",
    {
      kind: z.enum(["trigger", "condition", "action"]).describe("Which kind of device automation"),
      automation: capabilitiesAutomation,
    },
    async ({ kind, automation }) => {
      try {
        if (kind === "trigger") {
          return ok(
            await ws.command("device_automation/trigger/capabilities", { trigger: automation }),
          );
        }
        if (kind === "condition") {
          return ok(
            await ws.command("device_automation/condition/capabilities", { condition: automation }),
          );
        }
        return ok(
          await ws.command("device_automation/action/capabilities", { action: automation }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_sensor_convertible_units",
    "List the units a sensor device class can be converted between via the WebSocket API (sensor/device_class_convertible_units), e.g. energy -> Wh, kWh, MWh, MJ... Returns { device_class, units }; units is empty when the device class has no unit conversion. These are the units a user may pick as a sensor's display unit.",
    {
      device_class: z
        .string()
        .describe("Sensor device class, e.g. 'energy', 'temperature', 'power'"),
    },
    async ({ device_class }) => {
      try {
        const res = (await ws.command("sensor/device_class_convertible_units", {
          device_class,
        })) as { units?: string[] };
        return ok({ device_class, units: res?.units ?? [] });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_numeric_sensor_device_classes",
    "List the sensor device classes that report numeric values via the WebSocket API (sensor/numeric_device_classes), sorted. Sensors of these classes can have a state_class and unit_of_measurement; non-numeric ones (enum, date, timestamp, ...) cannot. Returns { count, device_classes }.",
    {},
    async () => {
      try {
        const res = (await ws.command("sensor/numeric_device_classes")) as {
          numeric_device_classes?: string[];
        };
        const device_classes = [...(res?.numeric_device_classes ?? [])].sort();
        return ok({ count: device_classes.length, device_classes });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_weather_convertible_units",
    "List the units weather entities can be converted between via the WebSocket API (weather/convertible_units): { units: { pressure_unit, temperature_unit, visibility_unit, precipitation_unit, wind_speed_unit } }, each a sorted list — the valid values for a weather entity's unit options.",
    {},
    async () => {
      try {
        return ok(await ws.command("weather/convertible_units"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_logbook_events",
    "Get logbook events through the WebSocket API (logbook/get_events). Compared to get_logbook it can also filter by device_ids; context_id finds everything caused by one context (e.g. the automation run or user action behind a state change — take it from a state's context or get_trace_contexts), and cannot be combined with entity_ids/device_ids. Rows have 'when' as an ISO timestamp, the entity_id/domain and state or message, and context_* fields. start_time is required; end_time defaults to now. Unlike get_logbook, entity names are not filled in, and (like get_logbook) state changes of continuous sensors are omitted.",
    {
      start_time: z.string().describe("ISO 8601 start timestamp, e.g. '2026-06-01T00:00:00+02:00'"),
      end_time: z.string().optional().describe("ISO 8601 end timestamp (default now)"),
      entity_ids: z.array(z.string()).optional().describe("Only events for these entities"),
      device_ids: z.array(z.string()).optional().describe("Only events for these device ids"),
      context_id: z
        .string()
        .optional()
        .describe("Only events with this context id; not combinable with entity_ids/device_ids"),
    },
    async ({ start_time, end_time, entity_ids, device_ids, context_id }) => {
      try {
        if (context_id && (entity_ids?.length || device_ids?.length)) {
          throw new Error("context_id cannot be combined with entity_ids or device_ids");
        }
        const payload: Record<string, unknown> = { start_time };
        if (end_time !== undefined) payload.end_time = end_time;
        if (entity_ids !== undefined) payload.entity_ids = entity_ids;
        if (device_ids !== undefined) payload.device_ids = device_ids;
        if (context_id !== undefined) payload.context_id = context_id;
        const list = ((await ws.command("logbook/get_events", payload)) ?? []) as LogbookEvent[];
        const events = list.map((event) => ({
          ...event,
          when: typeof event.when === "number" ? iso(event.when) : event.when,
        }));
        return ok({ count: events.length, events });
      } catch (e) {
        return err(e);
      }
    },
  );
}
