import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";

const ASSISTANTS = ["conversation", "cloud.alexa", "cloud.google_assistant"] as const;

const ITEM_TYPES = [
  "area",
  "automation",
  "automation_blueprint",
  "config_entry",
  "device",
  "entity",
  "floor",
  "group",
  "integration",
  "label",
  "person",
  "scene",
  "script",
  "script_blueprint",
] as const;

const ENTITY_ID_PARTS = ["area", "device", "entity", "floor", "parent_device"] as const;

function defined(fields: Record<string, unknown>): Record<string, unknown> {
  return Object.fromEntries(Object.entries(fields).filter(([, v]) => v !== undefined));
}

function buildUpdate(ids: Record<string, unknown>, fields: Record<string, unknown>) {
  const changes = defined(fields);
  if (Object.keys(changes).length === 0) {
    const names = Object.keys(fields)
      .map((k) => `'${k}'`)
      .join(", ");
    throw new Error(`Provide at least one of ${names} to update`);
  }
  return { ...ids, ...changes };
}

export function registerOrganizationTools(server: McpServer, ws: HassWsClient) {
  server.tool(
    "create_area",
    "Create an area (room or location) in the area registry via the WebSocket API (config/area_registry/create) and return the new entry; the area_id is generated from the name. The name must not already be in use. Optionally place it on a floor (floor_id from list_floors), add voice aliases, an icon, labels (label_ids from list_labels — unknown ids are silently dropped, so check the returned 'labels'), a picture, and humidity/temperature sensor entity_ids (each must be an existing sensor entity with the humidity / temperature device class, otherwise HA rejects the call). This edits registry config only — it does not control any device.",
    {
      name: z.string().describe("Area name, e.g. 'Kitchen'"),
      floor_id: z
        .string()
        .optional()
        .describe("Floor to put the area on, as returned by list_floors"),
      aliases: z
        .array(z.string())
        .optional()
        .describe("Alternative names for the area (used by voice assistants)"),
      icon: z.string().optional().describe("Icon, e.g. 'mdi:silverware-fork-knife'"),
      labels: z.array(z.string()).optional().describe("label_id(s) to attach, from list_labels"),
      picture: z.string().optional().describe("Picture path or URL for the area"),
      humidity_entity_id: z
        .string()
        .optional()
        .describe("Humidity sensor shown for the area, e.g. 'sensor.kitchen_humidity'"),
      temperature_entity_id: z
        .string()
        .optional()
        .describe("Temperature sensor shown for the area, e.g. 'sensor.kitchen_temperature'"),
    },
    async ({
      name,
      floor_id,
      aliases,
      icon,
      labels,
      picture,
      humidity_entity_id,
      temperature_entity_id,
    }) => {
      try {
        const payload = {
          name,
          ...defined({
            floor_id,
            aliases,
            icon,
            labels,
            picture,
            humidity_entity_id,
            temperature_entity_id,
          }),
        };
        return ok(await ws.command("config/area_registry/create", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_area",
    "Update an area in the area registry via the WebSocket API (config/area_registry/update). Only the fields you pass are changed; pass null to clear floor_id, icon, picture, humidity_entity_id or temperature_entity_id. 'aliases' and 'labels' replace the whole list (unknown label_ids are silently dropped). At least one field besides area_id is required. This is how to rename an area or move it to another floor. This edits registry config only — it does not control any device. Returns the updated area entry.",
    {
      area_id: z.string().describe("Area to update, as returned by list_areas"),
      name: z.string().optional().describe("New area name"),
      floor_id: z
        .string()
        .nullable()
        .optional()
        .describe("Floor to move the area to, from list_floors; null removes it from its floor"),
      aliases: z.array(z.string()).optional().describe("Replacement list of alternative names"),
      icon: z.string().nullable().optional().describe("Icon, e.g. 'mdi:sofa'; null clears it"),
      labels: z
        .array(z.string())
        .optional()
        .describe("Replacement list of label_id(s), from list_labels"),
      picture: z.string().nullable().optional().describe("Picture path or URL; null clears it"),
      humidity_entity_id: z
        .string()
        .nullable()
        .optional()
        .describe("Humidity sensor entity_id; null clears it"),
      temperature_entity_id: z
        .string()
        .nullable()
        .optional()
        .describe("Temperature sensor entity_id; null clears it"),
    },
    async ({
      area_id,
      name,
      floor_id,
      aliases,
      icon,
      labels,
      picture,
      humidity_entity_id,
      temperature_entity_id,
    }) => {
      try {
        const payload = buildUpdate(
          { area_id },
          {
            name,
            floor_id,
            aliases,
            icon,
            labels,
            picture,
            humidity_entity_id,
            temperature_entity_id,
          },
        );
        return ok(await ws.command("config/area_registry/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_area",
    "Delete an area from the area registry via the WebSocket API (config/area_registry/delete). Devices and entities assigned to the area lose their area assignment (area_id becomes null); they are not deleted. Cannot be undone. Use search_related with item_type 'area' first to see which devices, entities, automations and scripts reference it. This edits registry config only — it does not control any device.",
    {
      area_id: z.string().describe("Area to delete, as returned by list_areas"),
    },
    async ({ area_id }) => {
      try {
        await ws.command("config/area_registry/delete", { area_id });
        return ok({ deleted: area_id });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "reorder_areas",
    "Set the display order of areas in the area registry via the WebSocket API (config/area_registry/reorder). 'area_ids' must contain EVERY existing area_id exactly once, in the desired order — Home Assistant rejects partial lists, duplicates and unknown ids. Read the current ids with list_areas first. This edits registry config only.",
    {
      area_ids: z.array(z.string()).describe("All area_ids, in the new order"),
    },
    async ({ area_ids }) => {
      try {
        await ws.command("config/area_registry/reorder", { area_ids });
        return ok({ reordered: true, area_ids });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_floors",
    "List floors from the floor registry via the WebSocket API (config/floor_registry/list): floor_id, name, level, icon, aliases, created_at, modified_at. Areas are assigned to a floor through their floor_id (see list_areas, create_area, update_area).",
    {},
    async () => {
      try {
        return ok(await ws.command("config/floor_registry/list"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_floor",
    "Create a floor in the floor registry via the WebSocket API (config/floor_registry/create) and return the new entry; the floor_id is generated from the name and the name must not already be in use. 'level' is an integer used to order floors (e.g. 0 for the ground floor, -1 for a basement). Assign areas to it afterwards with update_area. This edits registry config only.",
    {
      name: z.string().describe("Floor name, e.g. 'Ground floor'"),
      level: z.number().int().optional().describe("Floor level number, e.g. 0 or -1"),
      icon: z.string().optional().describe("Icon, e.g. 'mdi:home-floor-0'"),
      aliases: z
        .array(z.string())
        .optional()
        .describe("Alternative names for the floor (used by voice assistants)"),
    },
    async ({ name, level, icon, aliases }) => {
      try {
        const payload = { name, ...defined({ level, icon, aliases }) };
        return ok(await ws.command("config/floor_registry/create", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_floor",
    "Update a floor in the floor registry via the WebSocket API (config/floor_registry/update). Only the fields you pass are changed; pass null to clear level or icon. 'aliases' replaces the whole list. At least one field besides floor_id is required. This edits registry config only. Returns the updated floor entry.",
    {
      floor_id: z.string().describe("Floor to update, as returned by list_floors"),
      name: z.string().optional().describe("New floor name"),
      level: z.number().int().nullable().optional().describe("Floor level number; null clears it"),
      icon: z.string().nullable().optional().describe("Icon; null clears it"),
      aliases: z.array(z.string()).optional().describe("Replacement list of alternative names"),
    },
    async ({ floor_id, name, level, icon, aliases }) => {
      try {
        const payload = buildUpdate({ floor_id }, { name, level, icon, aliases });
        return ok(await ws.command("config/floor_registry/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_floor",
    "Delete a floor from the floor registry via the WebSocket API (config/floor_registry/delete). Areas on the floor are kept but lose their floor_id (set to null). Cannot be undone. Use search_related with item_type 'floor' first to see what references it. This edits registry config only.",
    {
      floor_id: z.string().describe("Floor to delete, as returned by list_floors"),
    },
    async ({ floor_id }) => {
      try {
        await ws.command("config/floor_registry/delete", { floor_id });
        return ok({ deleted: floor_id });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "reorder_floors",
    "Set the display order of floors in the floor registry via the WebSocket API (config/floor_registry/reorder). 'floor_ids' must contain EVERY existing floor_id exactly once, in the desired order — Home Assistant rejects partial lists, duplicates and unknown ids. Read the current ids with list_floors first. This edits registry config only.",
    {
      floor_ids: z.array(z.string()).describe("All floor_ids, in the new order"),
    },
    async ({ floor_ids }) => {
      try {
        await ws.command("config/floor_registry/reorder", { floor_ids });
        return ok({ reordered: true, floor_ids });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_label",
    "Create a label in the label registry via the WebSocket API (config/label_registry/create) and return the new entry; the label_id is generated from the name and the name must not already be in use. 'color' is either a '#RRGGBB' hex string or a theme color name (primary, accent, disabled, red, pink, purple, deep-purple, indigo, blue, light-blue, cyan, teal, green, light-green, lime, yellow, amber, orange, deep-orange, brown, light-grey, grey, dark-grey, blue-grey, black, white). 'icon' must be in 'prefix:name' form. Attach labels to things with update_registry_entity, update_device or update_area (labels). This edits registry config only.",
    {
      name: z.string().describe("Label name, e.g. 'Battery powered'"),
      color: z
        .string()
        .optional()
        .describe("'#RRGGBB' hex color or a theme color name such as 'red' or 'light-blue'"),
      icon: z.string().optional().describe("Icon in 'prefix:name' form, e.g. 'mdi:battery'"),
      description: z.string().optional().describe("Free-text description"),
    },
    async ({ name, color, icon, description }) => {
      try {
        const payload = { name, ...defined({ color, icon, description }) };
        return ok(await ws.command("config/label_registry/create", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_label",
    "Update a label in the label registry via the WebSocket API (config/label_registry/update). Only the fields you pass are changed; pass null to clear color, icon or description. 'color' is a '#RRGGBB' hex string or a theme color name (see create_label); 'icon' must be in 'prefix:name' form. At least one field besides label_id is required. This edits registry config only. Returns the updated label entry.",
    {
      label_id: z.string().describe("Label to update, as returned by list_labels"),
      name: z.string().optional().describe("New label name"),
      color: z
        .string()
        .nullable()
        .optional()
        .describe("'#RRGGBB' hex color or theme color name; null clears it"),
      icon: z.string().nullable().optional().describe("Icon in 'prefix:name' form; null clears it"),
      description: z.string().nullable().optional().describe("Description; null clears it"),
    },
    async ({ label_id, name, color, icon, description }) => {
      try {
        const payload = buildUpdate({ label_id }, { name, color, icon, description });
        return ok(await ws.command("config/label_registry/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_label",
    "Delete a label from the label registry via the WebSocket API (config/label_registry/delete). The label is also removed from every area, device and entity that carries it. Cannot be undone. Use search_related with item_type 'label' first to see what uses it. This edits registry config only.",
    {
      label_id: z.string().describe("Label to delete, as returned by list_labels"),
    },
    async ({ label_id }) => {
      try {
        await ws.command("config/label_registry/delete", { label_id });
        return ok({ deleted: label_id });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_categories",
    "List categories for one scope from the category registry via the WebSocket API (config/category_registry/list): category_id, name, icon, created_at, modified_at. Categories group items such as automations or scripts; each category belongs to a 'scope' (a free-form namespace, e.g. 'automation') and an entity joins a category through the 'categories' map on its registry entry (scope -> category_id, see update_registry_entity). An unknown scope returns an empty list.",
    {
      scope: z.string().describe("Category scope, e.g. 'automation'"),
    },
    async ({ scope }) => {
      try {
        return ok(await ws.command("config/category_registry/list", { scope }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_category",
    "Create a category in the category registry via the WebSocket API (config/category_registry/create) and return the new entry; the category_id is generated. The name must be unique within the scope. Put an entity into it with update_registry_entity (categories: { <scope>: <category_id> }). This edits registry config only.",
    {
      scope: z.string().describe("Category scope, e.g. 'automation'"),
      name: z.string().describe("Category name, e.g. 'Lighting'"),
      icon: z.string().optional().describe("Icon in 'prefix:name' form, e.g. 'mdi:lightbulb'"),
    },
    async ({ scope, name, icon }) => {
      try {
        const payload = { scope, name, ...defined({ icon }) };
        return ok(await ws.command("config/category_registry/create", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_category",
    "Update a category in the category registry via the WebSocket API (config/category_registry/update). Only the fields you pass are changed; pass null for icon to clear it. A new name must be unique within the scope. At least one of name or icon is required. This edits registry config only. Returns the updated category entry.",
    {
      scope: z.string().describe("Category scope the category belongs to"),
      category_id: z.string().describe("Category to update, as returned by list_categories"),
      name: z.string().optional().describe("New category name"),
      icon: z.string().nullable().optional().describe("Icon in 'prefix:name' form; null clears it"),
    },
    async ({ scope, category_id, name, icon }) => {
      try {
        const payload = buildUpdate({ scope, category_id }, { name, icon });
        return ok(await ws.command("config/category_registry/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_category",
    "Delete a category from the category registry via the WebSocket API (config/category_registry/delete). Entities that were in this category in that scope are removed from it. Cannot be undone. This edits registry config only.",
    {
      scope: z.string().describe("Category scope the category belongs to"),
      category_id: z.string().describe("Category to delete, as returned by list_categories"),
    },
    async ({ scope, category_id }) => {
      try {
        await ws.command("config/category_registry/delete", { scope, category_id });
        return ok({ deleted: category_id, scope });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_registry_entity",
    "Get the full entity registry entry for one entity via the WebSocket API (config/entity_registry/get). Unlike list_registry_entities (a summary), this returns every field: area_id, categories, config_entry_id, device_id, disabled_by, hidden_by, entity_category, icon, labels, name, original_name, platform, unique_id, aliases, capabilities, device_class, original_device_class, original_icon, options (per-domain settings, including voice-assistant exposure) and timestamps. Works for disabled entities. Fails with 'Entity not found' for entities that are not in the registry (e.g. YAML entities without a unique_id).",
    {
      entity_id: z.string().describe("entity_id to look up, e.g. 'light.kitchen'"),
    },
    async ({ entity_id }) => {
      try {
        return ok(await ws.command("config/entity_registry/get", { entity_id }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_registry_entities",
    "Get the full entity registry entries for several entities in one call via the WebSocket API (config/entity_registry/get_entries). Returns an object keyed by entity_id; the value is the full entry (same fields as get_registry_entity) or null for an entity that is not in the registry.",
    {
      entity_ids: z
        .array(z.string())
        .min(1)
        .describe("entity_id(s) to look up, e.g. ['light.kitchen', 'sensor.temp']"),
    },
    async ({ entity_ids }) => {
      try {
        return ok(await ws.command("config/entity_registry/get_entries", { entity_ids }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_registry_entity",
    "Update entity registry settings other than name, entity_id and enabled state via the WebSocket API (config/entity_registry/update); use rename_entity for name/new_entity_id and set_entity_enabled for disabled_by. Only the fields you pass are changed; pass null to clear area_id, device_class or icon, or to un-hide with hidden_by. 'area_id' overrides the device's area for this entity. 'labels' and 'aliases' replace the whole list (unknown label_ids are silently dropped; a null alias stands for the entity's own full name). 'categories' maps a scope to a category_id (null removes the entity from that scope's category); scopes you do not list are left untouched. 'hidden_by' only accepts 'user' (hide) or null (unhide). 'options_domain' + 'options' replace one domain's registry options (e.g. 'sensor' with { display_precision: 1 }); options null removes that domain's options, and both must be given together. At least one field besides entity_id is required. This edits registry config only — it does not control any device. Returns { entity_entry }.",
    {
      entity_id: z.string().describe("entity_id to update, e.g. 'sensor.kitchen_temperature'"),
      area_id: z
        .string()
        .nullable()
        .optional()
        .describe("Area override from list_areas; null falls back to the device's area"),
      labels: z
        .array(z.string())
        .optional()
        .describe("Replacement list of label_id(s), from list_labels"),
      icon: z
        .string()
        .nullable()
        .optional()
        .describe("Icon override, e.g. 'mdi:flash'; null clears it"),
      hidden_by: z
        .enum(["user"])
        .nullable()
        .optional()
        .describe("'user' hides the entity from default views; null unhides it"),
      device_class: z
        .string()
        .nullable()
        .optional()
        .describe("Device class override, e.g. 'humidity'; null reverts to the original"),
      aliases: z
        .array(z.string().nullable())
        .optional()
        .describe(
          "Replacement list of aliases for voice assistants; null entries mean the entity's full name",
        ),
      categories: z
        .record(z.string().nullable())
        .optional()
        .describe(
          "Scope -> category_id, e.g. { automation: 'lighting' }; null removes the category for that scope",
        ),
      options_domain: z
        .string()
        .optional()
        .describe("Options domain to replace, e.g. 'sensor'; requires 'options'"),
      options: z
        .record(z.unknown())
        .nullable()
        .optional()
        .describe("Options object for options_domain; null removes that domain's options"),
    },
    async ({
      entity_id,
      area_id,
      labels,
      icon,
      hidden_by,
      device_class,
      aliases,
      categories,
      options_domain,
      options,
    }) => {
      try {
        if ((options_domain === undefined) !== (options === undefined)) {
          throw new Error(
            "'options_domain' and 'options' must be provided together (options null removes that domain's options)",
          );
        }
        const payload = buildUpdate(
          { entity_id },
          {
            area_id,
            labels,
            icon,
            hidden_by,
            device_class,
            aliases,
            categories,
            options_domain,
            options,
          },
        );
        return ok(await ws.command("config/entity_registry/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_automatic_entity_ids",
    "Show the entity_id Home Assistant would generate for each given entity from its current device, area and entity names (config/entity_registry/get_automatic_entity_ids). Returns an object entity_id -> proposed entity_id (equal to the current one if it is already automatic), or null for an entity that is not in the registry. Use it to find entity_ids that were customized and reset them with rename_entity (new_entity_id). Read-only: nothing is renamed.",
    {
      entity_ids: z
        .array(z.string())
        .min(1)
        .describe("entity_id(s) to check, e.g. ['light.kitchen_light_2']"),
    },
    async ({ entity_ids }) => {
      try {
        return ok(
          await ws.command("config/entity_registry/get_automatic_entity_ids", { entity_ids }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_entity_registry_settings",
    "Get the global entity registry settings via the WebSocket API (config/entity_registry/settings/get). Returns { entity_id_parts }: the name parts (area, floor, parent_device, device, entity) Home Assistant uses when it generates entity_ids, or null for the default (area, parent_device, device, entity).",
    {},
    async () => {
      try {
        return ok(await ws.command("config/entity_registry/settings/get"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_entity_registry_settings",
    "Change the global entity registry settings via the WebSocket API (config/entity_registry/settings/update). 'entity_id_parts' selects which name parts Home Assistant uses when it generates entity_ids: a list of unique values from area, floor, parent_device, device, entity that must include both 'entity' and 'device'; null resets to the default (area, parent_device, device, entity). This only affects ids generated afterwards (new entities, get_automatic_entity_ids); existing entities are not renamed. This edits registry config only. Returns the resulting { entity_id_parts }.",
    {
      entity_id_parts: z
        .array(z.enum(ENTITY_ID_PARTS))
        .nullable()
        .optional()
        .describe("Name parts for generated entity_ids; null resets to the default"),
    },
    async ({ entity_id_parts }) => {
      try {
        const payload = buildUpdate({}, { entity_id_parts });
        return ok(await ws.command("config/entity_registry/settings/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_device",
    "Update device registry settings other than name and area via the WebSocket API (config/device_registry/update); use rename_device for name_by_user and area_id. Only the fields you pass are changed. 'labels' replaces the whole list (unknown label_ids are silently dropped). 'disabled_by' only accepts 'user' (disable) or null (re-enable): disabling a device also disables its entities, and re-enabling is silently ignored while the owning config entry is disabled, so check 'disabled_by' in the result. At least one of labels or disabled_by is required. Composite device ids (see list_composite_splits) cannot be updated. This edits registry config only — it does not control any device. Returns the updated device entry.",
    {
      device_id: z.string().describe("Device registry id, as returned by list_devices"),
      labels: z
        .array(z.string())
        .optional()
        .describe("Replacement list of label_id(s), from list_labels"),
      disabled_by: z
        .enum(["user"])
        .nullable()
        .optional()
        .describe("'user' disables the device; null re-enables it"),
    },
    async ({ device_id, labels, disabled_by }) => {
      try {
        const payload = buildUpdate({ device_id }, { labels, disabled_by });
        return ok(await ws.command("config/device_registry/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "remove_device",
    "Remove a device from the device registry via the WebSocket API (config/device_registry/remove). Home Assistant asks the owning integration to approve the removal and fails if the integration does not support it or rejects it. On success the device and its entities are deleted from the registries. Some integrations also unpair the physical device when asked to remove it (the Matter integration removes the node from its Matter network), and an integration may rediscover and re-add the device later. Cannot be undone. Composite device ids cannot be removed. Prefer update_device (disabled_by 'user') when you only want a device to stop appearing.",
    {
      device_id: z.string().describe("Device registry id, as returned by list_devices"),
    },
    async ({ device_id }) => {
      try {
        await ws.command("config/device_registry/remove", { device_id });
        return ok({ removed: device_id });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_composite_splits",
    "List pre-migration composite devices that Home Assistant split into one device per config entry (config/device_registry/list_composite_splits). Returns an object keyed by the old composite device id with { split_ids, primary_id }: the ids of the devices that replaced it and which of them belongs to the composite's former primary config entry (null if none). Automations and scripts that still reference an old composite id resolve to these devices. An empty object means no splits.",
    {},
    async () => {
      try {
        return ok(await ws.command("config/device_registry/list_composite_splits"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_linked_devices",
    "List devices linked to a given device via the WebSocket API (config/device_registry/list_linked_devices). Linked devices share at least one connection or identifier with it but belong to other config entries (e.g. one physical device registered by two integrations). Returns { linked_devices: [device_id, ...] }; a child device always has none. Fails if the device does not exist.",
    {
      device_id: z.string().describe("Device registry id, as returned by list_devices"),
    },
    async ({ device_id }) => {
      try {
        return ok(await ws.command("config/device_registry/list_linked_devices", { device_id }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "search_related",
    "Find everything related to an item via the WebSocket API (search/related): the entities, devices, areas, floors, labels, config entries, integrations, automations, scripts, scenes, groups, persons and blueprints connected to it. Use it to see what depends on an entity, device, area, floor or label before renaming, moving or deleting it, or what an automation or script touches. Returns an object keyed by item type with a list of ids per type (types with no results are omitted, and the requested item itself is left out). 'item_id' depends on item_type: area_id, floor_id, label_id, device_id, config entry id, integration domain (e.g. 'hue'), entity_id for entity/automation/script/scene/group/person (e.g. 'automation.morning_lights'), or the blueprint path for automation_blueprint/script_blueprint (e.g. 'homeassistant/motion_light.yaml'). Related automations and scripts are returned as entity_ids.",
    {
      item_type: z.enum(ITEM_TYPES).describe("Kind of item to search from"),
      item_id: z.string().describe("Identifier of the item, in the form item_type requires"),
      include_disabled_entities: z
        .boolean()
        .optional()
        .describe("Also include disabled entities of related devices and areas (default false)"),
    },
    async ({ item_type, item_id, include_disabled_entities }) => {
      try {
        const payload = {
          item_type,
          item_id,
          ...defined({ include_disabled_entities }),
        };
        return ok(await ws.command("search/related", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_exposed_entities",
    "List entities exposed to voice assistants via the WebSocket API (homeassistant/expose_entity/list; needs an admin token). Returns { exposed_entities: { entity_id: { <assistant>: true } } } where the assistants are 'conversation' (Assist), 'cloud.alexa' and 'cloud.google_assistant'. Only entities with a stored 'exposed' setting are listed; an entity that was never evaluated follows the expose-new-entities default (see get_expose_new_entities) and may not appear yet.",
    {},
    async () => {
      try {
        return ok(await ws.command("homeassistant/expose_entity/list"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_entity_exposure",
    "Expose entities to, or hide them from, voice assistants via the WebSocket API (homeassistant/expose_entity; needs an admin token). 'assistants' picks the targets: 'conversation' (Assist), 'cloud.alexa', 'cloud.google_assistant'. should_expose true exposes every listed entity to every listed assistant, false stops exposing them. This changes which entities those assistants can see and control by voice; it does not control any device itself. Returns { changed_entity_ids }: the entities whose exposure actually changed.",
    {
      assistants: z
        .array(z.enum(ASSISTANTS))
        .min(1)
        .describe(
          "Assistant(s) to change: 'conversation', 'cloud.alexa', 'cloud.google_assistant'",
        ),
      entity_ids: z
        .array(z.string())
        .min(1)
        .describe("entity_id(s) to expose or hide, e.g. ['light.kitchen']"),
      should_expose: z.boolean().describe("true to expose, false to stop exposing"),
    },
    async ({ assistants, entity_ids, should_expose }) => {
      try {
        return ok(
          await ws.command("homeassistant/expose_entity", {
            assistants,
            entity_ids,
            should_expose,
          }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_expose_new_entities",
    "Check whether newly added entities are automatically exposed to a voice assistant via the WebSocket API (homeassistant/expose_new_entities/get; needs an admin token). Returns { expose_new }. The default is true for 'conversation' (Assist) and false for 'cloud.alexa' and 'cloud.google_assistant'; even when true, only entities in Home Assistant's default-exposed domains and device classes qualify.",
    {
      assistant: z
        .enum(ASSISTANTS)
        .describe("'conversation', 'cloud.alexa' or 'cloud.google_assistant'"),
    },
    async ({ assistant }) => {
      try {
        return ok(await ws.command("homeassistant/expose_new_entities/get", { assistant }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_expose_new_entities",
    "Set whether newly added entities are automatically exposed to a voice assistant via the WebSocket API (homeassistant/expose_new_entities/set; needs an admin token). Affects only entities added or first evaluated afterwards; existing exposure settings are unchanged (use set_entity_exposure for those).",
    {
      assistant: z
        .enum(ASSISTANTS)
        .describe("'conversation', 'cloud.alexa' or 'cloud.google_assistant'"),
      expose_new: z.boolean().describe("true to expose new entities automatically"),
    },
    async ({ assistant, expose_new }) => {
      try {
        await ws.command("homeassistant/expose_new_entities/set", { assistant, expose_new });
        return ok({ assistant, expose_new });
      } catch (e) {
        return err(e);
      }
    },
  );
}
