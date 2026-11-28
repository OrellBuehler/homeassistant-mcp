import { randomUUID } from "node:crypto";
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";

const HELPER_DOMAINS = [
  "input_boolean",
  "input_number",
  "input_text",
  "input_select",
  "input_datetime",
  "input_button",
  "counter",
  "timer",
  "schedule",
  "zone",
  "person",
  "tag",
] as const;

const FIELDS = [
  "input_boolean: name*, initial (bool), icon",
  "input_button: name*, icon",
  "input_text: name*, min (0-255, default 0), max (1-255, default 100), initial, pattern (regex), mode ('text'|'password'), unit_of_measurement, icon",
  "input_number: name*, min*, max* (min < max), initial, step (default 1), mode ('slider'|'box'), unit_of_measurement, device_class, icon",
  "input_select: name*, options* (non-empty list of unique strings), initial (one of options), icon",
  "input_datetime: name*, has_date, has_time (default false; at least one must be true), initial (string), icon",
  "counter: name*, initial (int, default 0), minimum, maximum (int or null), step (positive int, default 1), restore (default true), icon",
  "timer: name*, duration ('HH:MM:SS' or seconds, default 0), restore (default false), icon",
  "schedule: name*, icon, and monday..sunday: a list of {from: 'HH:MM[:SS]', to: 'HH:MM[:SS]' ('24:00:00' allowed), data?: {key: bool|string|number}} ranges that must not overlap",
  "zone: name*, latitude*, longitude*, radius (metres, default 100), passive (default false), icon",
  "person: name*, user_id (HA user id or null), device_trackers (list of device_tracker.* entity ids), picture",
  "tag: tag_id (any unique string, e.g. the NFC tag's id; a UUID is generated if omitted), name, description, last_scanned (ISO datetime), device_id",
]
  .map((line) => `- ${line}`)
  .join("\n");

const NOT_COVERED =
  "Config-entry based helpers (template, group, utility_meter, derivative, threshold, min_max, ...) are created through config flows and are not covered by these tools.";

const domainSchema = z
  .enum(HELPER_DOMAINS)
  .describe(
    "Helper domain: input_boolean, input_number, input_text, input_select, input_datetime, input_button, counter, timer, schedule, zone, person or tag",
  );

const idKey = (domain: string) => `${domain}_id`;

function fieldsOf(config: Record<string, unknown>): Record<string, unknown> {
  const { id: _id, type: _type, ...fields } = config;
  return fields;
}

export function registerHelperTools(server: McpServer, ws: HassWsClient) {
  server.tool(
    "list_helpers",
    `List the UI-managed (storage) helpers of one domain via the WebSocket API (<domain>/list, e.g. input_boolean/list). Each item has an 'id' — the storage id that update_helper and delete_helper take; it is NOT the entity_id, which Home Assistant derives from the name — plus its config fields. Helpers defined in YAML are not listed and cannot be edited through this API (for 'person' the result is {storage: [...], config: [...]} where 'config' holds the read-only YAML persons). ${NOT_COVERED}`,
    { domain: domainSchema },
    async ({ domain }) => {
      try {
        return ok(await ws.command(`${domain}/list`));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_helper",
    `Create a UI-managed helper via the WebSocket API (<domain>/create, requires an admin token). Home Assistant validates the config, stores it and creates the entity automatically; the item id is generated from the name (slugified, suffixed _2, _3 on collision) and returned with the stored config. Config authoring only — it does not control any device. Config fields per domain (* = required, Home Assistant validates the rest):\n${FIELDS}\n${NOT_COVERED}`,
    {
      domain: domainSchema,
      config: z
        .record(z.unknown())
        .describe(
          "Helper config for the chosen domain, e.g. {name: 'Vacation mode', icon: 'mdi:beach'} for input_boolean. 'id' and 'type' keys are ignored.",
        ),
    },
    async ({ domain, config }) => {
      try {
        const payload = fieldsOf(config);
        if (domain === "tag" && payload.tag_id === undefined) payload.tag_id = randomUUID();
        return ok(await ws.command(`${domain}/create`, payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_helper",
    `Update a UI-managed helper via the WebSocket API (<domain>/update, requires an admin token). The item id cannot change. Update semantics differ by domain: input_*, counter, timer and schedule REPLACE the stored config (required fields must be sent again and omitted optional fields revert to their defaults), so call list_helpers first and send back the full modified config. zone and tag MERGE: only the fields you send change. person merges too, EXCEPT device_trackers, which is reset to [] when omitted — always resend it. Returns the updated item. Config fields per domain (* = required on create):\n${FIELDS}`,
    {
      domain: domainSchema,
      id: z
        .string()
        .describe("The helper's storage id — the 'id' field from list_helpers, not its entity_id"),
      config: z
        .record(z.unknown())
        .describe(
          "Helper config (see the field list; full config for input_*/counter/timer/schedule, changed fields for zone/tag/person). 'id' and 'type' keys are ignored.",
        ),
    },
    async ({ domain, id, config }) => {
      try {
        return ok(
          await ws.command(`${domain}/update`, { ...fieldsOf(config), [idKey(domain)]: id }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_helper",
    "Delete a UI-managed helper via the WebSocket API (<domain>/delete, requires an admin token). Its entity is removed from the entity registry too; automations, scripts and dashboards that reference it are NOT updated. Only helpers listed by list_helpers can be deleted — YAML-defined ones cannot.",
    {
      domain: domainSchema,
      id: z
        .string()
        .describe("The helper's storage id — the 'id' field from list_helpers, not its entity_id"),
    },
    async ({ domain, id }) => {
      try {
        await ws.command(`${domain}/delete`, { [idKey(domain)]: id });
        return ok({ domain, id, deleted: true });
      } catch (e) {
        return err(e);
      }
    },
  );
}
