import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err, buildQS } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";
import type { HassClient } from "../hass/rest.js";

interface ConfigEntry {
  entry_id: string;
  domain: string;
  title?: string;
  state?: string;
  source?: string;
  disabled_by?: string | null;
  reason?: string | null;
  error_reason_translation_domain?: string | null;
  error_reason_translation_key?: string | null;
  error_reason_translation_placeholders?: Record<string, unknown> | null;
  supports_options?: boolean;
  supports_reconfigure?: boolean;
  supports_unload?: boolean;
  supports_remove_device?: boolean;
  supported_subentry_types?: Record<string, unknown>;
  num_subentries?: number;
  pref_disable_new_entities?: boolean;
  pref_disable_polling?: boolean;
}

interface ConfigSubentry {
  subentry_id: string;
  subentry_type?: string;
  title?: string;
  unique_id?: string | null;
}

interface FlowInProgress {
  flow_id: string;
  handler: unknown;
  step_id?: string;
  context?: {
    source?: string;
    unique_id?: string | null;
    title_placeholders?: Record<string, string>;
    entry_id?: string;
  };
}

interface Manifest {
  domain: string;
  name?: string;
  integration_type?: string;
  config_flow?: boolean;
  iot_class?: string;
  version?: string;
  documentation?: string;
  is_built_in?: boolean;
}

interface SetupTiming {
  domain: string;
  seconds: number;
}

interface ApplicationCredential {
  id: string;
  domain: string;
  client_id: string;
  auth_domain?: string;
  name?: string;
}

interface DiagnosticsInfo {
  domain: string;
  handlers?: { config_entry?: boolean; device?: boolean };
}

const INTEGRATION_TYPES = [
  "device",
  "entity",
  "hardware",
  "helper",
  "hub",
  "service",
  "system",
  "virtual",
] as const;

const FLOW_PATHS = {
  config: "/api/config/config_entries/flow",
  options: "/api/config/config_entries/options/flow",
  subentry: "/api/config/config_entries/subentries/flow",
} as const;

const flowTypeSchema = z
  .enum(["config", "options", "subentry"])
  .optional()
  .describe(
    "Which kind of flow flow_id belongs to: 'config' (default; start_config_flow or a flow from list_config_flows_in_progress), 'options' (start_options_flow) or 'subentry' (start_subentry_flow)",
  );

function entryPath(entryId: string): string {
  return `/api/config/config_entries/entry/${encodeURIComponent(entryId)}`;
}

function flowPath(flowType: keyof typeof FLOW_PATHS | undefined, flowId: string): string {
  return `${FLOW_PATHS[flowType ?? "config"]}/${encodeURIComponent(flowId)}`;
}

function summarizeEntry(e: ConfigEntry) {
  const row: Record<string, unknown> = {
    entry_id: e.entry_id,
    domain: e.domain,
    title: e.title ?? null,
    state: e.state ?? null,
    source: e.source ?? null,
    disabled_by: e.disabled_by ?? null,
    reason: e.reason ?? null,
    supports_options: e.supports_options ?? false,
    supports_reconfigure: e.supports_reconfigure ?? false,
    supports_unload: e.supports_unload ?? false,
    supports_remove_device: e.supports_remove_device ?? false,
    num_subentries: e.num_subentries ?? 0,
    pref_disable_new_entities: e.pref_disable_new_entities ?? false,
    pref_disable_polling: e.pref_disable_polling ?? false,
  };
  if (e.supported_subentry_types && Object.keys(e.supported_subentry_types).length > 0) {
    row.supported_subentry_types = e.supported_subentry_types;
  }
  if (e.error_reason_translation_key) {
    row.error_reason_translation_key = e.error_reason_translation_key;
    row.error_reason_translation_domain = e.error_reason_translation_domain ?? null;
    row.error_reason_translation_placeholders = e.error_reason_translation_placeholders ?? null;
  }
  return row;
}

function summarizeFlow(f: FlowInProgress) {
  return {
    flow_id: f.flow_id,
    handler: f.handler,
    step_id: f.step_id ?? null,
    source: f.context?.source ?? null,
    unique_id: f.context?.unique_id ?? null,
    title_placeholders: f.context?.title_placeholders ?? null,
    entry_id: f.context?.entry_id ?? null,
  };
}

function summarizeManifest(m: Manifest) {
  return {
    domain: m.domain,
    name: m.name ?? null,
    integration_type: m.integration_type ?? "hub",
    config_flow: m.config_flow ?? false,
    iot_class: m.iot_class ?? null,
    version: m.version ?? null,
    is_built_in: m.is_built_in ?? null,
    documentation: m.documentation ?? null,
  };
}

function summarizeCredential(c: ApplicationCredential) {
  return {
    id: c.id,
    domain: c.domain,
    client_id: c.client_id,
    auth_domain: c.auth_domain ?? null,
    name: c.name ?? null,
  };
}

function summarizeDiagnostics(d: DiagnosticsInfo) {
  return {
    domain: d.domain,
    config_entry: d.handlers?.config_entry ?? false,
    device: d.handlers?.device ?? false,
  };
}

export function registerIntegrationTools(server: McpServer, ws: HassWsClient, client: HassClient) {
  server.tool(
    "list_config_entries",
    "List config entries — the configured integrations — via the WebSocket API (config_entries/get). Each row has entry_id, domain, title, state ('loaded', 'setup_error', 'setup_retry', 'not_loaded', 'migration_error', 'failed_unload', ...), source ('user', 'zeroconf', 'ignore', ...), disabled_by, reason (the error text when setup failed), supports_options / supports_reconfigure / supports_unload / supports_remove_device, num_subentries, supported_subentry_types and the pref_disable_new_entities / pref_disable_polling flags. The entry's data and options (which can hold credentials) are never included. Filter by integration domain, integration type and/or state, e.g. state 'setup_error' to find broken integrations. Use the entry_id with get_config_entry, reload_config_entry, set_config_entry_enabled, start_options_flow and the other entry tools.",
    {
      domain: z.string().optional().describe("Only entries of this integration domain, e.g. 'hue'"),
      type_filter: z
        .array(z.enum(INTEGRATION_TYPES))
        .optional()
        .describe(
          "Only entries whose integration has one of these types, e.g. ['helper'] for UI-created helpers",
        ),
      state: z
        .string()
        .optional()
        .describe("Only entries in this state, e.g. 'loaded', 'setup_error', 'not_loaded'"),
    },
    async ({ domain, type_filter, state }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (domain) payload.domain = domain;
        if (type_filter && type_filter.length > 0) payload.type_filter = type_filter;
        const list = (await ws.command("config_entries/get", payload)) as ConfigEntry[];
        const rows = state ? list.filter((e) => e.state === state) : list;
        const entries = rows.map(summarizeEntry);
        return ok({ count: entries.length, entries });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_config_entry",
    "Get one config entry by entry_id via the WebSocket API (config_entries/get_single; requires an admin token). Returns { config_entry } with the full record: domain, title, state, source, disabled_by, reason and its translation fields, supports_* flags, supported_subentry_types, num_subentries, the pref_* flags and created_at / modified_at. The entry's data and options are not included. Use it to check the outcome after reload_config_entry or set_config_entry_enabled.",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
    },
    async ({ entry_id }) => {
      try {
        return ok(await ws.command("config_entries/get_single", { entry_id }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_config_subentries",
    "List the subentries of a config entry via the WebSocket API (config_entries/subentries/list; requires an admin token). Subentries are child items some integrations keep under one entry (e.g. conversation agents or AI tasks). Each row has subentry_id, subentry_type, title and unique_id. The subentry types an entry can add are in supported_subentry_types from list_config_entries.",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
    },
    async ({ entry_id }) => {
      try {
        const list = (await ws.command("config_entries/subentries/list", {
          entry_id,
        })) as ConfigSubentry[];
        const subentries = list.map((s) => ({
          subentry_id: s.subentry_id,
          subentry_type: s.subentry_type ?? null,
          title: s.title ?? null,
          unique_id: s.unique_id ?? null,
        }));
        return ok({ count: subentries.length, subentries });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_config_entry",
    "Update a config entry's title and/or preference flags via the WebSocket API (config_entries/update; requires an admin token). 'title' renames the entry. 'pref_disable_new_entities' makes entities the integration adds later start out disabled. 'pref_disable_polling' stops the integration from polling for updates; changing it reloads a loaded entry. At least one field is required. This does not edit the integration's own settings — use start_options_flow or start_config_flow with entry_id for that. Returns { config_entry, require_restart }.",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
      title: z.string().optional().describe("New entry title"),
      pref_disable_new_entities: z
        .boolean()
        .optional()
        .describe("true to disable newly added entities by default"),
      pref_disable_polling: z
        .boolean()
        .optional()
        .describe("true to stop the integration from polling for updates"),
    },
    async ({ entry_id, title, pref_disable_new_entities, pref_disable_polling }) => {
      try {
        if (
          title === undefined &&
          pref_disable_new_entities === undefined &&
          pref_disable_polling === undefined
        ) {
          throw new Error(
            "Provide at least one of 'title', 'pref_disable_new_entities' or 'pref_disable_polling' to update the config entry",
          );
        }
        const payload: Record<string, unknown> = { entry_id };
        if (title !== undefined) payload.title = title;
        if (pref_disable_new_entities !== undefined) {
          payload.pref_disable_new_entities = pref_disable_new_entities;
        }
        if (pref_disable_polling !== undefined) payload.pref_disable_polling = pref_disable_polling;
        return ok(await ws.command("config_entries/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_config_entry_enabled",
    "Enable or disable a config entry via the WebSocket API (config_entries/disable with disabled_by = null to enable, 'user' to disable; requires an admin token). Disabling unloads the integration instance and disables its devices and entities; enabling sets it up again. 'require_restart' is true when Home Assistant could not unload it or set it up without a restart. Setup can still fail without require_restart (the entry ends in 'setup_error' or 'setup_retry'), so check state and reason with get_config_entry afterwards.",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
      enabled: z
        .boolean()
        .describe("true to enable (disabled_by null), false to disable (disabled_by 'user')"),
    },
    async ({ entry_id, enabled }) => {
      try {
        const res = (await ws.command("config_entries/disable", {
          entry_id,
          disabled_by: enabled ? null : "user",
        })) as { require_restart?: boolean };
        return ok({ entry_id, enabled, require_restart: res?.require_restart === true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "reload_config_entry",
    "Reload one config entry — unload and set it up again — via POST /api/config/config_entries/entry/{entry_id}/reload (requires an admin token). Use it to make an integration pick up changed files, or to retry one in 'setup_error' / 'setup_retry'. A disabled entry is not set up again. 'require_restart' is true when the entry ended in a state that cannot be recovered without restarting Home Assistant. The response does NOT say whether setup succeeded: read state and reason with get_config_entry afterwards. Fails with 403 'Entry cannot be reloaded' when Home Assistant refuses (e.g. state 'migration_error' or 'failed_unload') and 404 for an unknown entry.",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
    },
    async ({ entry_id }) => {
      try {
        const res = (await client.fetch(`${entryPath(entry_id)}/reload`, {
          method: "POST",
        })) as { require_restart?: boolean };
        return ok({ entry_id, require_restart: res?.require_restart === true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_config_entry",
    "Permanently delete a config entry via DELETE /api/config/config_entries/entry/{entry_id} (requires an admin token). Home Assistant unloads it, runs the integration's removal cleanup and removes the entry's devices, entities and repair issues from the registries. This cannot be undone — to stop an integration temporarily use set_config_entry_enabled instead. It is also how to un-ignore an ignored discovery (an entry with source 'ignore'). 'require_restart' is true when the entry could not be unloaded cleanly. 404 for an unknown entry.",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
    },
    async ({ entry_id }) => {
      try {
        const res = (await client.fetch(entryPath(entry_id), { method: "DELETE" })) as {
          require_restart?: boolean;
        };
        return ok({ entry_id, deleted: true, require_restart: res?.require_restart === true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "ignore_config_flow",
    "Ignore a discovered device or service via the WebSocket API (config_entries/ignore_flow; requires an admin token). Takes a flow from list_config_flows_in_progress, creates a config entry with source 'ignore' and the given title so the discovery is no longer offered, and removes the flow. Only works for flows that have a unique_id. Undo it with delete_config_entry on the ignored entry. To merely dismiss a flow for now use abort_config_flow.",
    {
      flow_id: z.string().describe("flow_id from list_config_flows_in_progress"),
      title: z.string().describe("Title to give the ignored entry, e.g. the device name"),
    },
    async ({ flow_id, title }) => {
      try {
        await ws.command("config_entries/ignore_flow", { flow_id, title });
        return ok({ flow_id, title, ignored: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "rename_config_subentry",
    "Rename a subentry of a config entry via the WebSocket API (config_entries/subentries/update; requires an admin token). Only the title can be changed here; use start_subentry_flow with subentry_id to reconfigure a subentry's settings. Get subentry ids from list_config_subentries.",
    {
      entry_id: z.string().describe("Config entry id that owns the subentry"),
      subentry_id: z.string().describe("Subentry id, as returned by list_config_subentries"),
      title: z.string().describe("New subentry title"),
    },
    async ({ entry_id, subentry_id, title }) => {
      try {
        await ws.command("config_entries/subentries/update", { entry_id, subentry_id, title });
        return ok({ entry_id, subentry_id, title });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_config_subentry",
    "Delete a subentry of a config entry via the WebSocket API (config_entries/subentries/delete; requires an admin token). The integration is updated to drop it (its entities and devices go with it) and this cannot be undone. Get subentry ids from list_config_subentries.",
    {
      entry_id: z.string().describe("Config entry id that owns the subentry"),
      subentry_id: z.string().describe("Subentry id, as returned by list_config_subentries"),
    },
    async ({ entry_id, subentry_id }) => {
      try {
        await ws.command("config_entries/subentries/delete", { entry_id, subentry_id });
        return ok({ entry_id, subentry_id, deleted: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_config_flow_handlers",
    "List the integration domains that can be set up through a config flow, via GET /api/config/config_entries/flow_handlers — the valid 'handler' values for start_config_flow. Includes custom integrations that declare a config_flow. Returns a sorted { count, handlers } list of domains. The full list has close to a thousand entries, so narrow it with a case-insensitive substring search, or with helpers_only for the UI helpers (the route's type=helper filter; Home Assistant's other type values currently fail with a server error, so they are not exposed).",
    {
      search: z
        .string()
        .optional()
        .describe("Only domains containing this text (case-insensitive), e.g. 'hue'"),
      helpers_only: z
        .boolean()
        .optional()
        .describe(
          "true to list only the UI helper integrations (template, group, derivative, ...)",
        ),
    },
    async ({ search, helpers_only }) => {
      try {
        const list = (await client.fetch(
          `/api/config/config_entries/flow_handlers${buildQS({ type: helpers_only ? "helper" : undefined })}`,
        )) as string[];
        const needle = search?.toLowerCase();
        const handlers = [...list]
          .filter((h) => !needle || h.toLowerCase().includes(needle))
          .sort();
        return ok({ count: handlers.length, handlers });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_config_flows_in_progress",
    "List config flows waiting for input that Home Assistant started itself, via the WebSocket API (config_entries/flow/progress; requires an admin token): discovered devices and services ('zeroconf', 'ssdp', 'dhcp', 'bluetooth', ...), reauth requests for broken credentials and similar. Flows you started with start_config_flow or as reconfigure are not listed — keep their flow_id from the start response. Each row has flow_id, handler (the integration domain), step_id, source, unique_id, title_placeholders (usually the device name) and entry_id (for reauth). Continue one with get_config_flow_state and submit_config_flow_step, dismiss it with abort_config_flow, or hide it for good with ignore_config_flow.",
    {},
    async () => {
      try {
        const list = (await ws.command("config_entries/flow/progress")) as FlowInProgress[];
        const flows = list.map(summarizeFlow);
        return ok({ count: flows.length, flows });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "start_config_flow",
    "Start a config flow via POST /api/config/config_entries/flow (requires an admin token) — the first step of adding an integration, or of reconfiguring an existing entry when 'entry_id' is set. 'handler' is the integration domain (see list_config_flow_handlers). Returns the first step as Home Assistant sends it: { type, flow_id, step_id, data_schema (list of fields), errors, description_placeholders, ... }. Follow it with submit_config_flow_step using the flow_id: type 'form' needs user_input keyed by the data_schema field names, 'menu' needs { next_step_id } chosen from menu_options, 'progress' is polled with get_config_flow_state, 'external' needs the user to open its 'url' in a browser, 'create_entry' means the integration was added (the new entry is in 'result'; a 'next_flow' [flow type, flow_id] means another flow must be continued), and 'abort' ends the flow without changes ('reason' says why). The flow lives in memory until it ends, so abort_config_flow any you abandon. Setting up an integration can contact devices and cloud services and creates a config entry. Reauth flows cannot be started here; Home Assistant creates them (list_config_flows_in_progress). 404 for an unknown handler.",
    {
      handler: z.string().describe("Integration domain to set up, e.g. 'met' or 'template'"),
      entry_id: z
        .string()
        .optional()
        .describe(
          "Existing config entry id to reconfigure (handler must be that entry's domain; the integration must support reconfigure); omit to add a new entry",
        ),
    },
    async ({ handler, entry_id }) => {
      try {
        const body: Record<string, unknown> = { handler };
        if (entry_id) body.entry_id = entry_id;
        return ok(
          await client.fetch(FLOW_PATHS.config, { method: "POST", body: JSON.stringify(body) }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "start_options_flow",
    "Start the options flow of a config entry via POST /api/config/config_entries/options/flow (requires an admin token) — the integration's 'Configure' dialog, for entries with supports_options true in list_config_entries. Returns the first step in the same shape as start_config_flow. Continue it with submit_config_flow_step, get_config_flow_state and abort_config_flow, passing flow_type 'options' every time. When the flow ends with type 'create_entry' the submitted data becomes the entry's options (and some integrations reload the entry). Abort any flow you abandon.",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
    },
    async ({ entry_id }) => {
      try {
        return ok(
          await client.fetch(FLOW_PATHS.options, {
            method: "POST",
            body: JSON.stringify({ handler: entry_id }),
          }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "start_subentry_flow",
    "Start a subentry flow via POST /api/config/config_entries/subentries/flow (requires an admin token) — adds a subentry of the given type to a config entry, or reconfigures one when 'subentry_id' is set. Valid subentry types are the keys of supported_subentry_types in list_config_entries. Returns the first step in the same shape as start_config_flow. Continue it with submit_config_flow_step, get_config_flow_state and abort_config_flow, passing flow_type 'subentry' every time. A 'create_entry' result adds the subentry. Abort any flow you abandon.",
    {
      entry_id: z.string().describe("Config entry id that owns the subentry"),
      subentry_type: z
        .string()
        .describe("Subentry type to add or reconfigure, from supported_subentry_types"),
      subentry_id: z
        .string()
        .optional()
        .describe("Existing subentry id to reconfigure; omit to add a new subentry"),
    },
    async ({ entry_id, subentry_type, subentry_id }) => {
      try {
        const body: Record<string, unknown> = { handler: [entry_id, subentry_type] };
        if (subentry_id) body.subentry_id = subentry_id;
        return ok(
          await client.fetch(FLOW_PATHS.subentry, {
            method: "POST",
            body: JSON.stringify(body),
          }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_config_flow_state",
    "Get the current step of a flow in progress via GET on the flow route (/api/config/config_entries/flow/{flow_id}, .../options/flow/{flow_id} or .../subentries/flow/{flow_id} by flow_type; requires an admin token). Home Assistant re-runs the current step with no input and returns it, so a form comes back with its data_schema again and a 'progress' step is polled; some integrations repeat discovery work on every call. Same shape as start_config_flow. Use it to resume a flow from list_config_flows_in_progress or to wait on a progress step. 404 when the flow does not exist (finished, aborted, or wrong flow_type).",
    {
      flow_id: z
        .string()
        .describe("flow_id from a start_*_flow result or list_config_flows_in_progress"),
      flow_type: flowTypeSchema,
    },
    async ({ flow_id, flow_type }) => {
      try {
        return ok(await client.fetch(flowPath(flow_type, flow_id)));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "submit_config_flow_step",
    "Submit input for the current step of a flow in progress via POST on the flow route (/api/config/config_entries/flow/{flow_id}, .../options/flow/{flow_id} or .../subentries/flow/{flow_id} by flow_type; requires an admin token). 'user_input' is an object keyed by the field names in the step's data_schema; omit it (or send {}) for a step without fields, such as a confirmation. For a 'menu' step send { next_step_id: <one of menu_options> }. Returns the next step in the same shape as start_config_flow, or type 'create_entry' / 'abort' when the flow ends — a 'create_entry' applies the change to Home Assistant. Invalid input fails with 400 and { errors: { field: message } }; 404 means the flow no longer exists or flow_type is wrong.",
    {
      flow_id: z
        .string()
        .describe("flow_id from a start_*_flow result or list_config_flows_in_progress"),
      user_input: z
        .record(z.unknown())
        .optional()
        .describe(
          "Field values for the step's data_schema, or { next_step_id } for a menu step; omit for steps without fields",
        ),
      flow_type: flowTypeSchema,
    },
    async ({ flow_id, user_input, flow_type }) => {
      try {
        return ok(
          await client.fetch(flowPath(flow_type, flow_id), {
            method: "POST",
            body: JSON.stringify(user_input ?? {}),
          }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "abort_config_flow",
    "Abort a flow in progress via DELETE on the flow route (/api/config/config_entries/flow/{flow_id}, .../options/flow/{flow_id} or .../subentries/flow/{flow_id} by flow_type). Cancels it without creating or changing anything — use it for flows you started and no longer need, or to dismiss a discovery for now (the device may be offered again; ignore_config_flow hides it permanently). 404 when the flow does not exist.",
    {
      flow_id: z
        .string()
        .describe("flow_id from a start_*_flow result or list_config_flows_in_progress"),
      flow_type: flowTypeSchema,
    },
    async ({ flow_id, flow_type }) => {
      try {
        await client.fetch(flowPath(flow_type, flow_id), { method: "DELETE" });
        return ok({ flow_id, aborted: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_integration_manifests",
    "List integration manifests via the WebSocket API (manifest/list), trimmed to domain, name, integration_type (defaults to 'hub'), config_flow, iot_class, version, is_built_in and documentation. By default covers the integrations currently loaded in Home Assistant; pass 'integrations' to look up specific domains whether or not they are loaded (unknown domains are silently left out). 'custom_only' keeps only custom integrations (is_built_in false). Use get_integration_manifest for the full manifest of one integration.",
    {
      integrations: z
        .array(z.string())
        .optional()
        .describe("Only these integration domains, e.g. ['hue', 'zha']"),
      custom_only: z
        .boolean()
        .optional()
        .describe("true to list only custom integrations from custom_components"),
    },
    async ({ integrations, custom_only }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (integrations && integrations.length > 0) payload.integrations = integrations;
        const list = (await ws.command("manifest/list", payload)) as Manifest[];
        const rows = custom_only ? list.filter((m) => m.is_built_in === false) : list;
        const manifests = rows.map(summarizeManifest);
        return ok({ count: manifests.length, manifests });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_integration_manifest",
    "Get the full manifest of one integration via the WebSocket API (manifest/get): name, documentation and issue tracker links, integration_type, iot_class, config_flow, requirements, dependencies, after_dependencies, codeowners, quality_scale, discovery matchers (zeroconf, ssdp, dhcp, bluetooth, usb, ...), version for custom integrations and is_built_in. Fails with 'Integration not found' for an unknown domain.",
    {
      integration: z.string().describe("Integration domain, e.g. 'hue'"),
    },
    async ({ integration }) => {
      try {
        return ok(await ws.command("manifest/get", { integration }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_integration_setup_times",
    "List how long each integration took to set up since Home Assistant started, via the WebSocket API (integration/setup_info), slowest first, as { domain, seconds }. Useful for finding the integrations that slow down startup. Returns { total, count, integrations }; 'limit' keeps only the slowest N.",
    {
      limit: z.number().int().min(1).optional().describe("Only the N slowest integrations"),
    },
    async ({ limit }) => {
      try {
        const list = (await ws.command("integration/setup_info")) as SetupTiming[];
        const sorted = [...list].sort((a, b) => b.seconds - a.seconds);
        const integrations = limit ? sorted.slice(0, limit) : sorted;
        return ok({ total: sorted.length, count: integrations.length, integrations });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_application_credential_integrations",
    "List the integrations that accept OAuth application credentials (a client ID and client secret you register with the service) via the WebSocket API (application_credentials/config). Returns { domains, integrations } where integrations maps each domain to its description_placeholders (links and hints for obtaining credentials from the service, when the integration provides them). Add credentials with create_application_credential before starting that integration's config flow.",
    {},
    async () => {
      try {
        return ok(await ws.command("application_credentials/config"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_application_credentials",
    "List stored OAuth application credentials via the WebSocket API (application_credentials/list; requires an admin token). Each row has id, domain, client_id, auth_domain and name. The client_secret is deliberately never returned. Use the id with delete_application_credential.",
    {},
    async () => {
      try {
        const list = (await ws.command("application_credentials/list")) as ApplicationCredential[];
        const credentials = list.map(summarizeCredential);
        return ok({ count: credentials.length, credentials });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_config_entry_application_credential",
    "Find which stored application credential a config entry uses, via the WebSocket API (application_credentials/config_entry; requires an admin token). Returns { application_credentials_id } (the id as listed by list_application_credentials), or an empty object when the entry does not use one. Fails when the config entry does not exist.",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
    },
    async ({ entry_id }) => {
      try {
        return ok(
          await ws.command("application_credentials/config_entry", { config_entry_id: entry_id }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_application_credential",
    "Store an OAuth application credential for an integration via the WebSocket API (application_credentials/create; requires an admin token). 'domain' must be an integration listed by list_application_credential_integrations. The client_secret is write-only: it is sent to Home Assistant and never returned or logged by this tool. Home Assistant derives the id from domain and client_id. Existing credentials cannot be edited — delete and recreate them. Returns the stored credential without its secret.",
    {
      domain: z.string().describe("Integration domain, e.g. 'google'"),
      client_id: z.string().describe("OAuth client ID from the service's developer console"),
      client_secret: z
        .string()
        .describe("OAuth client secret from the service's developer console"),
      name: z.string().optional().describe("Display name for the credential"),
      auth_domain: z
        .string()
        .optional()
        .describe("Authentication domain override; leave unset unless the integration requires it"),
    },
    async ({ domain, client_id, client_secret, name, auth_domain }) => {
      try {
        const payload: Record<string, unknown> = { domain, client_id, client_secret };
        if (name !== undefined) payload.name = name;
        if (auth_domain !== undefined) payload.auth_domain = auth_domain;
        const created = (await ws.command(
          "application_credentials/create",
          payload,
        )) as ApplicationCredential;
        return ok(summarizeCredential(created));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_application_credential",
    "Delete a stored OAuth application credential via the WebSocket API (application_credentials/delete; requires an admin token). Home Assistant refuses to delete a credential that a config entry still uses — remove or reconfigure that entry first (get_config_entry_application_credential finds the link). Get ids from list_application_credentials.",
    {
      credential_id: z
        .string()
        .describe("Application credential id, as returned by list_application_credentials"),
    },
    async ({ credential_id }) => {
      try {
        await ws.command("application_credentials/delete", {
          application_credentials_id: credential_id,
        });
        return ok({ credential_id, deleted: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_diagnostics_handlers",
    "List which integrations provide diagnostics via the WebSocket API (diagnostics/list, or diagnostics/get when 'domain' is set; requires an admin token). Each row has domain, config_entry (can download diagnostics for a config entry) and device (can download diagnostics for a single device). Use get_diagnostics to download them. With 'domain' fails with 'Domain not supported' when the integration provides none.",
    {
      domain: z.string().optional().describe("Check just this integration domain, e.g. 'hue'"),
    },
    async ({ domain }) => {
      try {
        if (domain) {
          const info = (await ws.command("diagnostics/get", { domain })) as DiagnosticsInfo;
          return ok(summarizeDiagnostics(info));
        }
        const list = (await ws.command("diagnostics/list")) as DiagnosticsInfo[];
        const integrations = list.map(summarizeDiagnostics);
        return ok({ count: integrations.length, integrations });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_diagnostics",
    "Download the diagnostics of a config entry — or of one of its devices when 'device_id' is set — via GET /api/diagnostics/config_entry/{entry_id}[/device/{device_id}] (requires an admin token). Returns the diagnostics file Home Assistant offers as a download: home_assistant system info, custom_components, integration_manifest, setup_times, the integration's own 'data', and open 'issues'. The integration decides what is redacted, so treat it as sensitive, and it can be very large. 404 when the entry or device does not exist, the device does not belong to the entry, or the integration has no diagnostics for it (see list_diagnostics_handlers).",
    {
      entry_id: z.string().describe("Config entry id, as returned by list_config_entries"),
      device_id: z
        .string()
        .optional()
        .describe(
          "Device registry id (from list_devices) to download that device's diagnostics instead; the device must belong to the entry",
        ),
    },
    async ({ entry_id, device_id }) => {
      try {
        const base = `/api/diagnostics/config_entry/${encodeURIComponent(entry_id)}`;
        const path = device_id ? `${base}/device/${encodeURIComponent(device_id)}` : base;
        return ok(await client.fetch(path));
      } catch (e) {
        return err(e);
      }
    },
  );
}
