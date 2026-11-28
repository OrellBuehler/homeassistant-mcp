import { describe, it, expect, vi } from "vitest";
import { registerOrganizationTools } from "../tools/organization.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerOrganizationTools(server as any, { command } as any);
  return tools;
}

async function run(tool: string, args: any, result: unknown = {}) {
  const command = vi.fn().mockResolvedValue(result);
  const res = await collectTools(command).get(tool)!(args);
  return { command, res, body: res.content[0].text };
}

const cases: [string, any, string, Record<string, unknown> | undefined][] = [
  ["create_area", { name: "Kitchen" }, "config/area_registry/create", { name: "Kitchen" }],
  [
    "update_area",
    { area_id: "kitchen", name: "Küche" },
    "config/area_registry/update",
    { area_id: "kitchen", name: "Küche" },
  ],
  ["delete_area", { area_id: "kitchen" }, "config/area_registry/delete", { area_id: "kitchen" }],
  [
    "reorder_areas",
    { area_ids: ["b", "a"] },
    "config/area_registry/reorder",
    { area_ids: ["b", "a"] },
  ],
  ["list_floors", {}, "config/floor_registry/list", undefined],
  ["create_floor", { name: "Ground" }, "config/floor_registry/create", { name: "Ground" }],
  [
    "update_floor",
    { floor_id: "ground", name: "EG" },
    "config/floor_registry/update",
    { floor_id: "ground", name: "EG" },
  ],
  ["delete_floor", { floor_id: "ground" }, "config/floor_registry/delete", { floor_id: "ground" }],
  [
    "reorder_floors",
    { floor_ids: ["b", "a"] },
    "config/floor_registry/reorder",
    { floor_ids: ["b", "a"] },
  ],
  ["create_label", { name: "Battery" }, "config/label_registry/create", { name: "Battery" }],
  [
    "update_label",
    { label_id: "battery", name: "Batt" },
    "config/label_registry/update",
    { label_id: "battery", name: "Batt" },
  ],
  [
    "delete_label",
    { label_id: "battery" },
    "config/label_registry/delete",
    { label_id: "battery" },
  ],
  [
    "list_categories",
    { scope: "automation" },
    "config/category_registry/list",
    { scope: "automation" },
  ],
  [
    "create_category",
    { scope: "automation", name: "Lighting" },
    "config/category_registry/create",
    { scope: "automation", name: "Lighting" },
  ],
  [
    "update_category",
    { scope: "automation", category_id: "lighting", name: "Lights" },
    "config/category_registry/update",
    { scope: "automation", category_id: "lighting", name: "Lights" },
  ],
  [
    "delete_category",
    { scope: "automation", category_id: "lighting" },
    "config/category_registry/delete",
    { scope: "automation", category_id: "lighting" },
  ],
  [
    "get_registry_entity",
    { entity_id: "light.kitchen" },
    "config/entity_registry/get",
    { entity_id: "light.kitchen" },
  ],
  [
    "get_registry_entities",
    { entity_ids: ["light.kitchen", "sensor.temp"] },
    "config/entity_registry/get_entries",
    { entity_ids: ["light.kitchen", "sensor.temp"] },
  ],
  [
    "update_registry_entity",
    { entity_id: "light.kitchen", icon: "mdi:flash" },
    "config/entity_registry/update",
    { entity_id: "light.kitchen", icon: "mdi:flash" },
  ],
  [
    "get_automatic_entity_ids",
    { entity_ids: ["light.kitchen_2"] },
    "config/entity_registry/get_automatic_entity_ids",
    { entity_ids: ["light.kitchen_2"] },
  ],
  ["get_entity_registry_settings", {}, "config/entity_registry/settings/get", undefined],
  [
    "update_entity_registry_settings",
    { entity_id_parts: ["area", "device", "entity"] },
    "config/entity_registry/settings/update",
    { entity_id_parts: ["area", "device", "entity"] },
  ],
  [
    "update_device",
    { device_id: "d1", labels: ["battery"] },
    "config/device_registry/update",
    { device_id: "d1", labels: ["battery"] },
  ],
  ["remove_device", { device_id: "d1" }, "config/device_registry/remove", { device_id: "d1" }],
  ["list_composite_splits", {}, "config/device_registry/list_composite_splits", undefined],
  [
    "list_linked_devices",
    { device_id: "d1" },
    "config/device_registry/list_linked_devices",
    { device_id: "d1" },
  ],
  [
    "search_related",
    { item_type: "area", item_id: "kitchen" },
    "search/related",
    { item_type: "area", item_id: "kitchen" },
  ],
  ["list_exposed_entities", {}, "homeassistant/expose_entity/list", undefined],
  [
    "set_entity_exposure",
    { assistants: ["conversation"], entity_ids: ["light.kitchen"], should_expose: true },
    "homeassistant/expose_entity",
    { assistants: ["conversation"], entity_ids: ["light.kitchen"], should_expose: true },
  ],
  [
    "get_expose_new_entities",
    { assistant: "conversation" },
    "homeassistant/expose_new_entities/get",
    { assistant: "conversation" },
  ],
  [
    "set_expose_new_entities",
    { assistant: "cloud.alexa", expose_new: false },
    "homeassistant/expose_new_entities/set",
    { assistant: "cloud.alexa", expose_new: false },
  ],
];

describe("organization tools", () => {
  it("registers every tool exactly once", () => {
    const names = cases.map(([name]) => name);
    expect(new Set(names).size).toBe(names.length);
    expect([...collectTools(vi.fn()).keys()].sort()).toEqual([...names].sort());
  });

  it.each(cases)("%s sends the exact command and payload", async (tool, args, type, payload) => {
    const { command, res } = await run(tool, args);
    expect(command).toHaveBeenCalledTimes(1);
    expect(command.mock.calls[0]).toEqual(payload === undefined ? [type] : [type, payload]);
    expect(res.isError).toBeUndefined();
  });

  it.each(cases)("%s returns an MCP error when the command rejects", async (tool, args) => {
    const command = vi.fn().mockRejectedValue(new Error("Home Assistant WebSocket error: boom"));
    const res = await collectTools(command).get(tool)!(args);
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("boom");
  });

  describe("areas", () => {
    it("create_area sends every provided field and returns the new entry", async () => {
      const entry = { area_id: "kitchen", name: "Kitchen", floor_id: "ground" };
      const { command, body } = await run(
        "create_area",
        {
          name: "Kitchen",
          floor_id: "ground",
          aliases: ["Küche"],
          icon: "mdi:silverware-fork-knife",
          labels: ["battery"],
          picture: "/local/kitchen.jpg",
          humidity_entity_id: "sensor.kitchen_humidity",
          temperature_entity_id: "sensor.kitchen_temperature",
        },
        entry,
      );
      expect(command).toHaveBeenCalledWith("config/area_registry/create", {
        name: "Kitchen",
        floor_id: "ground",
        aliases: ["Küche"],
        icon: "mdi:silverware-fork-knife",
        labels: ["battery"],
        picture: "/local/kitchen.jpg",
        humidity_entity_id: "sensor.kitchen_humidity",
        temperature_entity_id: "sensor.kitchen_temperature",
      });
      expect(JSON.parse(body)).toEqual(entry);
    });

    it("update_area sends only the provided fields", async () => {
      const { command } = await run("update_area", {
        area_id: "kitchen",
        aliases: ["Küche"],
        labels: [],
      });
      expect(command).toHaveBeenCalledWith("config/area_registry/update", {
        area_id: "kitchen",
        aliases: ["Küche"],
        labels: [],
      });
    });

    it("update_area forwards null to clear nullable fields", async () => {
      const { command } = await run("update_area", {
        area_id: "kitchen",
        floor_id: null,
        icon: null,
        picture: null,
        humidity_entity_id: null,
        temperature_entity_id: null,
      });
      expect(command).toHaveBeenCalledWith("config/area_registry/update", {
        area_id: "kitchen",
        floor_id: null,
        icon: null,
        picture: null,
        humidity_entity_id: null,
        temperature_entity_id: null,
      });
    });

    it("delete_area and reorder_areas report what they did", async () => {
      const deleted = await run("delete_area", { area_id: "kitchen" }, "success");
      expect(JSON.parse(deleted.body)).toEqual({ deleted: "kitchen" });
      const reordered = await run("reorder_areas", { area_ids: ["b", "a"] }, null);
      expect(JSON.parse(reordered.body)).toEqual({ reordered: true, area_ids: ["b", "a"] });
    });
  });

  describe("floors", () => {
    it("list_floors passes the registry result through", async () => {
      const floors = [{ floor_id: "ground", name: "Ground", level: 0 }];
      const { body } = await run("list_floors", {}, floors);
      expect(JSON.parse(body)).toEqual(floors);
    });

    it("create_floor sends every provided field, including level 0 and negative levels", async () => {
      const ground = await run("create_floor", {
        name: "Ground",
        level: 0,
        icon: "mdi:home-floor-0",
        aliases: ["EG"],
      });
      expect(ground.command).toHaveBeenCalledWith("config/floor_registry/create", {
        name: "Ground",
        level: 0,
        icon: "mdi:home-floor-0",
        aliases: ["EG"],
      });
      const basement = await run("create_floor", { name: "Basement", level: -1 });
      expect(basement.command).toHaveBeenCalledWith("config/floor_registry/create", {
        name: "Basement",
        level: -1,
      });
    });

    it("update_floor forwards null for level and icon", async () => {
      const { command } = await run("update_floor", {
        floor_id: "ground",
        level: null,
        icon: null,
      });
      expect(command).toHaveBeenCalledWith("config/floor_registry/update", {
        floor_id: "ground",
        level: null,
        icon: null,
      });
    });

    it("delete_floor and reorder_floors report what they did", async () => {
      const deleted = await run("delete_floor", { floor_id: "ground" }, null);
      expect(JSON.parse(deleted.body)).toEqual({ deleted: "ground" });
      const reordered = await run("reorder_floors", { floor_ids: ["b", "a"] }, null);
      expect(JSON.parse(reordered.body)).toEqual({ reordered: true, floor_ids: ["b", "a"] });
    });
  });

  describe("labels", () => {
    it("create_label sends every provided field", async () => {
      const { command } = await run("create_label", {
        name: "Battery",
        color: "#ff0000",
        icon: "mdi:battery",
        description: "Battery powered",
      });
      expect(command).toHaveBeenCalledWith("config/label_registry/create", {
        name: "Battery",
        color: "#ff0000",
        icon: "mdi:battery",
        description: "Battery powered",
      });
    });

    it("update_label forwards null to clear color, icon and description", async () => {
      const { command } = await run("update_label", {
        label_id: "battery",
        color: null,
        icon: null,
        description: null,
      });
      expect(command).toHaveBeenCalledWith("config/label_registry/update", {
        label_id: "battery",
        color: null,
        icon: null,
        description: null,
      });
    });

    it("delete_label reports what it did", async () => {
      const { body } = await run("delete_label", { label_id: "battery" }, null);
      expect(JSON.parse(body)).toEqual({ deleted: "battery" });
    });
  });

  describe("categories", () => {
    it("list_categories passes the registry result through", async () => {
      const categories = [{ category_id: "lighting", name: "Lighting", icon: null }];
      const { body } = await run("list_categories", { scope: "automation" }, categories);
      expect(JSON.parse(body)).toEqual(categories);
    });

    it("create_category sends the icon when provided", async () => {
      const { command } = await run("create_category", {
        scope: "script",
        name: "Lighting",
        icon: "mdi:lightbulb",
      });
      expect(command).toHaveBeenCalledWith("config/category_registry/create", {
        scope: "script",
        name: "Lighting",
        icon: "mdi:lightbulb",
      });
    });

    it("update_category forwards a null icon", async () => {
      const { command } = await run("update_category", {
        scope: "automation",
        category_id: "lighting",
        icon: null,
      });
      expect(command).toHaveBeenCalledWith("config/category_registry/update", {
        scope: "automation",
        category_id: "lighting",
        icon: null,
      });
    });

    it("delete_category reports the scope and id it removed", async () => {
      const { body } = await run(
        "delete_category",
        { scope: "automation", category_id: "lighting" },
        null,
      );
      expect(JSON.parse(body)).toEqual({ deleted: "lighting", scope: "automation" });
    });
  });

  describe("entity registry", () => {
    it("get_registry_entity returns the full entry untouched", async () => {
      const entry = { entity_id: "light.kitchen", labels: ["battery"], options: {}, aliases: [] };
      const { body } = await run("get_registry_entity", { entity_id: "light.kitchen" }, entry);
      expect(JSON.parse(body)).toEqual(entry);
    });

    it("get_registry_entities keeps null for unknown entities", async () => {
      const result = { "light.kitchen": { entity_id: "light.kitchen" }, "light.nope": null };
      const { body } = await run(
        "get_registry_entities",
        { entity_ids: ["light.kitchen", "light.nope"] },
        result,
      );
      expect(JSON.parse(body)).toEqual(result);
    });

    it("update_registry_entity sends every supported field", async () => {
      const { command, body } = await run(
        "update_registry_entity",
        {
          entity_id: "sensor.temp",
          area_id: "kitchen",
          labels: ["battery"],
          icon: "mdi:thermometer",
          hidden_by: "user",
          device_class: "temperature",
          aliases: ["Kitchen temperature", null],
          categories: { automation: "lighting", script: null },
          options_domain: "sensor",
          options: { display_precision: 1 },
        },
        { entity_entry: { entity_id: "sensor.temp" } },
      );
      expect(command).toHaveBeenCalledWith("config/entity_registry/update", {
        entity_id: "sensor.temp",
        area_id: "kitchen",
        labels: ["battery"],
        icon: "mdi:thermometer",
        hidden_by: "user",
        device_class: "temperature",
        aliases: ["Kitchen temperature", null],
        categories: { automation: "lighting", script: null },
        options_domain: "sensor",
        options: { display_precision: 1 },
      });
      expect(JSON.parse(body).entity_entry.entity_id).toBe("sensor.temp");
    });

    it("update_registry_entity forwards null to clear nullable fields", async () => {
      const { command } = await run("update_registry_entity", {
        entity_id: "sensor.temp",
        area_id: null,
        icon: null,
        hidden_by: null,
        device_class: null,
      });
      expect(command).toHaveBeenCalledWith("config/entity_registry/update", {
        entity_id: "sensor.temp",
        area_id: null,
        icon: null,
        hidden_by: null,
        device_class: null,
      });
    });

    it("update_registry_entity can remove a domain's options with options null", async () => {
      const { command } = await run("update_registry_entity", {
        entity_id: "sensor.temp",
        options_domain: "sensor",
        options: null,
      });
      expect(command).toHaveBeenCalledWith("config/entity_registry/update", {
        entity_id: "sensor.temp",
        options_domain: "sensor",
        options: null,
      });
    });

    it("update_registry_entity does not send name, new_entity_id or disabled_by", async () => {
      const { command } = await run("update_registry_entity", {
        entity_id: "sensor.temp",
        icon: "mdi:flash",
        name: "x",
        new_entity_id: "sensor.x",
        disabled_by: "user",
      });
      expect(command).toHaveBeenCalledWith("config/entity_registry/update", {
        entity_id: "sensor.temp",
        icon: "mdi:flash",
      });
    });

    it("update_registry_entity requires options_domain and options together", async () => {
      const onlyDomain = await run("update_registry_entity", {
        entity_id: "sensor.temp",
        options_domain: "sensor",
      });
      expect(onlyDomain.command).not.toHaveBeenCalled();
      expect(onlyDomain.res.isError).toBe(true);
      expect(onlyDomain.body).toContain("together");

      const onlyOptions = await run("update_registry_entity", {
        entity_id: "sensor.temp",
        options: { display_precision: 1 },
      });
      expect(onlyOptions.command).not.toHaveBeenCalled();
      expect(onlyOptions.res.isError).toBe(true);
      expect(onlyOptions.body).toContain("together");
    });

    it("get_automatic_entity_ids returns the proposed ids", async () => {
      const result = { "light.kitchen_2": "light.kitchen", "light.nope": null };
      const { body } = await run(
        "get_automatic_entity_ids",
        { entity_ids: ["light.kitchen_2", "light.nope"] },
        result,
      );
      expect(JSON.parse(body)).toEqual(result);
    });

    it("get_entity_registry_settings returns the settings", async () => {
      const { body } = await run("get_entity_registry_settings", {}, { entity_id_parts: null });
      expect(JSON.parse(body)).toEqual({ entity_id_parts: null });
    });

    it("update_entity_registry_settings forwards null to reset to the default", async () => {
      const { command, body } = await run(
        "update_entity_registry_settings",
        { entity_id_parts: null },
        { entity_id_parts: null },
      );
      expect(command).toHaveBeenCalledWith("config/entity_registry/settings/update", {
        entity_id_parts: null,
      });
      expect(JSON.parse(body)).toEqual({ entity_id_parts: null });
    });
  });

  describe("device registry", () => {
    it("update_device forwards disabled_by user and null separately from labels", async () => {
      const disable = await run("update_device", { device_id: "d1", disabled_by: "user" });
      expect(disable.command).toHaveBeenCalledWith("config/device_registry/update", {
        device_id: "d1",
        disabled_by: "user",
      });
      const enable = await run("update_device", { device_id: "d1", disabled_by: null });
      expect(enable.command).toHaveBeenCalledWith("config/device_registry/update", {
        device_id: "d1",
        disabled_by: null,
      });
    });

    it("update_device returns the updated device entry", async () => {
      const { body } = await run(
        "update_device",
        { device_id: "d1", labels: ["battery"] },
        { id: "d1", labels: ["battery"] },
      );
      expect(JSON.parse(body)).toEqual({ id: "d1", labels: ["battery"] });
    });

    it("update_device does not send name_by_user or area_id", async () => {
      const { command } = await run("update_device", {
        device_id: "d1",
        labels: [],
        name_by_user: "x",
        area_id: "kitchen",
      });
      expect(command).toHaveBeenCalledWith("config/device_registry/update", {
        device_id: "d1",
        labels: [],
      });
    });

    it("remove_device reports the removed id", async () => {
      const { body } = await run("remove_device", { device_id: "d1" }, null);
      expect(JSON.parse(body)).toEqual({ removed: "d1" });
    });

    it("remove_device surfaces the integration's refusal", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(
          new Error("Home Assistant WebSocket error: Config entry does not support device removal"),
        );
      const res = await collectTools(command).get("remove_device")!({ device_id: "d1" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("does not support device removal");
    });

    it("list_composite_splits passes the mapping through", async () => {
      const splits = { old1: { split_ids: ["a", "b"], primary_id: "a" } };
      const { body } = await run("list_composite_splits", {}, splits);
      expect(JSON.parse(body)).toEqual(splits);
    });

    it("list_linked_devices passes the result through", async () => {
      const { body } = await run(
        "list_linked_devices",
        { device_id: "d1" },
        {
          linked_devices: ["d2"],
        },
      );
      expect(JSON.parse(body)).toEqual({ linked_devices: ["d2"] });
    });
  });

  describe("search_related", () => {
    it("sends include_disabled_entities only when provided", async () => {
      const without = await run("search_related", { item_type: "label", item_id: "battery" });
      expect(without.command).toHaveBeenCalledWith("search/related", {
        item_type: "label",
        item_id: "battery",
      });
      const withFlag = await run("search_related", {
        item_type: "device",
        item_id: "d1",
        include_disabled_entities: false,
      });
      expect(withFlag.command).toHaveBeenCalledWith("search/related", {
        item_type: "device",
        item_id: "d1",
        include_disabled_entities: false,
      });
    });

    it("returns the grouped related ids untouched", async () => {
      const related = { entity: ["light.kitchen"], automation: ["automation.morning"] };
      const { body } = await run(
        "search_related",
        { item_type: "area", item_id: "kitchen" },
        related,
      );
      expect(JSON.parse(body)).toEqual(related);
    });
  });

  describe("voice assistant exposure", () => {
    it("list_exposed_entities passes the result through", async () => {
      const result = { exposed_entities: { "light.kitchen": { conversation: true } } };
      const { body } = await run("list_exposed_entities", {}, result);
      expect(JSON.parse(body)).toEqual(result);
    });

    it("set_entity_exposure sends several assistants and entities and returns the changes", async () => {
      const { command, body } = await run(
        "set_entity_exposure",
        {
          assistants: ["conversation", "cloud.google_assistant"],
          entity_ids: ["light.kitchen", "switch.fan"],
          should_expose: false,
        },
        { changed_entity_ids: ["light.kitchen"] },
      );
      expect(command).toHaveBeenCalledWith("homeassistant/expose_entity", {
        assistants: ["conversation", "cloud.google_assistant"],
        entity_ids: ["light.kitchen", "switch.fan"],
        should_expose: false,
      });
      expect(JSON.parse(body)).toEqual({ changed_entity_ids: ["light.kitchen"] });
    });

    it("get_expose_new_entities returns the setting", async () => {
      const { body } = await run(
        "get_expose_new_entities",
        { assistant: "cloud.alexa" },
        { expose_new: false },
      );
      expect(JSON.parse(body)).toEqual({ expose_new: false });
    });

    it("set_expose_new_entities reports the applied setting", async () => {
      const { body } = await run(
        "set_expose_new_entities",
        { assistant: "conversation", expose_new: true },
        null,
      );
      expect(JSON.parse(body)).toEqual({ assistant: "conversation", expose_new: true });
    });
  });

  describe("update validation", () => {
    const updates: [string, any, string[]][] = [
      ["update_area", { area_id: "kitchen" }, ["name", "floor_id", "temperature_entity_id"]],
      ["update_floor", { floor_id: "ground" }, ["name", "level", "icon", "aliases"]],
      ["update_label", { label_id: "battery" }, ["name", "color", "icon", "description"]],
      ["update_category", { scope: "automation", category_id: "x" }, ["name", "icon"]],
      ["update_registry_entity", { entity_id: "sensor.temp" }, ["area_id", "labels", "options"]],
      ["update_entity_registry_settings", {}, ["entity_id_parts"]],
      ["update_device", { device_id: "d1" }, ["labels", "disabled_by"]],
    ];

    it.each(updates)("%s requires at least one field to change", async (tool, args, mentioned) => {
      const { command, res, body } = await run(tool, args);
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(body).toContain("at least one");
      for (const name of mentioned) expect(body).toContain(`'${name}'`);
    });
  });
});
