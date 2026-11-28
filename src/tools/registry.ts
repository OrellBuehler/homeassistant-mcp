import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err, domainOf } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";

interface RegistryEntity {
  entity_id: string;
  name?: string | null;
  original_name?: string | null;
  platform?: string;
  area_id?: string | null;
  device_id?: string | null;
  entity_category?: string | null;
  disabled_by?: string | null;
  hidden_by?: string | null;
}

interface EntityRegistryUpdateResult {
  entity_entry?: RegistryEntity;
  require_restart?: boolean;
  reload_delay?: number;
  disabled_by?: string | null;
}

interface LiveState {
  entity_id: string;
  state: string;
  attributes?: { restored?: boolean };
}

interface RegistryDevice {
  id: string;
  name?: string | null;
  name_by_user?: string | null;
  manufacturer?: string | null;
  model?: string | null;
  area_id?: string | null;
  config_entries?: string[];
}

export function registerRegistryTools(server: McpServer, ws: HassWsClient) {
  server.tool(
    "list_registry_entities",
    "List ALL registered entities from the entity registry via the WebSocket API — including disabled and currently-unavailable entities that GET /api/states (list_entities) omits. Includes name, platform, area_id, device_id, entity_category and disabled_by. Optionally filter by domain.",
    {
      domain: z
        .string()
        .optional()
        .describe("Only entities in this domain, e.g. 'light', 'sensor'"),
      include_disabled: z.boolean().optional().describe("Include disabled entities (default true)"),
    },
    async ({ domain, include_disabled }) => {
      try {
        const list = (await ws.command("config/entity_registry/list")) as RegistryEntity[];
        let rows = list;
        if (domain) rows = rows.filter((e) => domainOf(e.entity_id) === domain);
        if (include_disabled === false) rows = rows.filter((e) => !e.disabled_by);
        const entities = rows.map((e) => ({
          entity_id: e.entity_id,
          name: e.name ?? e.original_name ?? null,
          platform: e.platform ?? null,
          area_id: e.area_id ?? null,
          device_id: e.device_id ?? null,
          entity_category: e.entity_category ?? null,
          disabled_by: e.disabled_by ?? null,
          hidden_by: e.hidden_by ?? null,
        }));
        return ok({ count: entities.length, entities });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "rename_entity",
    "Rename an entity in the entity registry via the WebSocket API (config/entity_registry/update). Set 'name' to override the friendly name (pass null to revert to the integration's original_name) and/or 'new_entity_id' to change the entity_id itself (must keep the same domain). At least one of name or new_entity_id is required. This edits registry config only — it does not control any device. Returns the updated entity_entry.",
    {
      entity_id: z
        .string()
        .describe("Current entity_id to rename, e.g. 'cover.storen_wohnzimmer_links'"),
      name: z
        .string()
        .nullable()
        .optional()
        .describe("New friendly name; null reverts to the integration's original_name"),
      new_entity_id: z
        .string()
        .optional()
        .describe("New entity_id; must keep the same domain, e.g. 'cover.wohnzimmer_links'"),
    },
    async ({ entity_id, name, new_entity_id }) => {
      try {
        if (name === undefined && new_entity_id === undefined) {
          throw new Error("Provide at least one of 'name' or 'new_entity_id' to rename the entity");
        }
        if (new_entity_id !== undefined && domainOf(new_entity_id) !== domainOf(entity_id)) {
          throw new Error(
            `new_entity_id must stay in the '${domainOf(entity_id)}' domain (got '${new_entity_id}')`,
          );
        }
        const payload: Record<string, unknown> = { entity_id };
        if (name !== undefined) payload.name = name;
        if (new_entity_id !== undefined) payload.new_entity_id = new_entity_id;
        return ok(await ws.command("config/entity_registry/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_entity_enabled",
    "Enable or disable one or more entities in the entity registry via the WebSocket API (config/entity_registry/update with disabled_by = null to enable, 'user' to disable). This edits registry config only — it does not control any device. Each entity is updated independently: a failure on one is reported in its row and the rest still run. Enabling is NOT instant — HA only loads and starts polling a re-enabled entity after its config entry reloads (see 'reload_delay', usually 30 seconds) or, for integrations that cannot be unloaded, after a full restart ('require_restart'). Re-read list_registry_entities or list_entities after that delay.",
    {
      entity_ids: z
        .array(z.string())
        .min(1)
        .describe("entity_id(s) to enable or disable, e.g. ['sensor.temp', 'light.kitchen']"),
      enabled: z
        .boolean()
        .describe("true to enable (disabled_by null), false to disable (disabled_by 'user')"),
    },
    async ({ entity_ids, enabled }) => {
      try {
        const results: Record<string, unknown>[] = [];
        for (const entity_id of entity_ids) {
          try {
            const res = (await ws.command("config/entity_registry/update", {
              entity_id,
              disabled_by: enabled ? null : "user",
            })) as EntityRegistryUpdateResult;
            const entry = res?.entity_entry ?? (res as RegistryEntity | undefined);
            const row: Record<string, unknown> = {
              entity_id,
              ok: true,
              disabled_by: entry?.disabled_by ?? null,
            };
            if (res?.require_restart) row.require_restart = true;
            if (res?.reload_delay !== undefined) row.reload_delay = res.reload_delay;
            results.push(row);
          } catch (e) {
            results.push({ entity_id, ok: false, error: String(e) });
          }
        }
        const failed = results.filter((r) => r.ok !== true).length;
        const payload: Record<string, unknown> = {
          enabled,
          count: results.length,
          succeeded: results.length - failed,
          failed,
          results,
        };
        if (enabled && failed < results.length) {
          payload.note =
            "Enabled entities are not available immediately: Home Assistant loads them after the config entry reloads ('reload_delay' seconds, usually 30) or after a restart where 'require_restart' is set.";
        }
        return ok(payload);
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "remove_entity",
    "Remove an orphaned entity from the entity registry via the WebSocket API (config/entity_registry/remove). Only for leftover entries no integration provides any more — e.g. a deleted template entity or a stale device entity shown as restored/unavailable. Refuses to remove an entity that is still provided by a loaded integration (it has a live state that is not marked 'restored'); remove or reconfigure that integration instead. This deletes registry config only — it does not control any device — and cannot be undone.",
    {
      entity_id: z.string().describe("entity_id to remove, e.g. 'light.licht_keller_wc'"),
    },
    async ({ entity_id }) => {
      try {
        const states = (await ws.command("get_states")) as LiveState[];
        const state = states.find((s) => s.entity_id === entity_id);
        if (state && state.attributes?.restored !== true) {
          throw new Error(
            `${entity_id} is still provided by a loaded integration (state '${state.state}'), so it is not orphaned and was not removed. Remove it from its integration or config first.`,
          );
        }
        await ws.command("config/entity_registry/remove", { entity_id });
        return ok({ removed: entity_id });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "rename_device",
    "Rename a device in the device registry via the WebSocket API (config/device_registry/update). Set 'name_by_user' to override the device name (pass null to revert to the integration's name) and/or 'area_id' to move it to another area (pass null to clear the area). At least one of name_by_user or area_id is required. Entities with has_entity_name derive their friendly names from the device name, so this is how to fix their display names. This edits registry config only — it does not control any device. Returns the updated device entry.",
    {
      device_id: z.string().describe("Device registry id, as returned by list_devices"),
      name_by_user: z
        .string()
        .nullable()
        .optional()
        .describe("New user-facing device name; null reverts to the integration's name"),
      area_id: z
        .string()
        .nullable()
        .optional()
        .describe("Area to assign, as returned by list_areas; null clears the area"),
    },
    async ({ device_id, name_by_user, area_id }) => {
      try {
        if (name_by_user === undefined && area_id === undefined) {
          throw new Error(
            "Provide at least one of 'name_by_user' or 'area_id' to update the device",
          );
        }
        const payload: Record<string, unknown> = { device_id };
        if (name_by_user !== undefined) payload.name_by_user = name_by_user;
        if (area_id !== undefined) payload.area_id = area_id;
        return ok(await ws.command("config/device_registry/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_devices",
    "List devices from the device registry via the WebSocket API (id, name, name_by_user, manufacturer, model, area_id, config_entries). 'name' is the effective name (name_by_user if set, else the integration's name); 'name_by_user' is the user override or null; 'config_entries' are the entry_ids of the integrations providing the device (see list_config_entries). Useful for grouping entities by physical device when writing automations.",
    {},
    async () => {
      try {
        const list = (await ws.command("config/device_registry/list")) as RegistryDevice[];
        const devices = list.map((d) => ({
          id: d.id,
          name: d.name_by_user ?? d.name ?? null,
          name_by_user: d.name_by_user ?? null,
          manufacturer: d.manufacturer ?? null,
          model: d.model ?? null,
          area_id: d.area_id ?? null,
          config_entries: d.config_entries ?? [],
        }));
        return ok({ count: devices.length, devices });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_areas",
    "List areas from the area registry via the WebSocket API (area_id, name, floor_id, icon). Areas group devices and entities by room or location.",
    {},
    async () => {
      try {
        return ok(await ws.command("config/area_registry/list"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_labels",
    "List labels from the label registry via the WebSocket API (label_id, name, color, icon). Labels are cross-cutting tags applied to entities, devices and areas.",
    {},
    async () => {
      try {
        return ok(await ws.command("config/label_registry/list"));
      } catch (e) {
        return err(e);
      }
    },
  );
}
