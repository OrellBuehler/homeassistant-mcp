import { c, wsClose, wsError, wsHang, wsResult, wsSend, omitted } from "../lib.mjs";

const registryError = (type) => wsError(type, "not_found", "Entry not found");
const fieldCases = (tool, type, base, samples, result = { ok: true }) =>
  Object.entries(samples).map(([key, value]) =>
    c(tool, { ...base, [key]: value }, [wsResult(type, result)], `only ${key}`),
  );
const nullCases = (tool, type, base, keys) =>
  keys.map((key) =>
    c(tool, { ...base, [key]: null }, [wsResult(type, { ok: true })], `${key} null`),
  );
const odd = (tool, args, type) => [
  c(tool, args, [wsResult(type, null)], "null result"),
  c(tool, args, [wsResult(type, "text result")], "string result"),
  c(tool, args, [wsResult(type, [])], "empty array result"),
  c(tool, args, [wsResult(type, { a: 1.0, b: [1, 2.5, null], 2: "two", 1: "one" })], "odd object"),
  c(tool, args, [wsResult(type, 0)], "zero result"),
  c(tool, args, [wsResult(type, false)], "false result"),
  c(tool, args, [registryError(type)], "upstream error"),
  c(tool, args, [wsError(type, undefined, "No code")], "upstream error without code"),
  c(tool, args, [wsClose(type)], "closed before a result"),
];
const noFields = (tool, args, mentioned) => c(tool, args, [], `no field to change (${mentioned})`);

const area = {
  floor_id: "ground",
  aliases: ["Küche", "Cuisine 🍳"],
  icon: "mdi:silverware-fork-knife",
  labels: ["battery", "smart"],
  picture: "/local/kitchen.jpg",
  humidity_entity_id: "sensor.kitchen_humidity",
  temperature_entity_id: "sensor.kitchen_temperature",
};
const areaNullable = ["floor_id", "icon", "picture", "humidity_entity_id", "temperature_entity_id"];
const floor = { level: 0, icon: "mdi:home-floor-0", aliases: ["EG", "Erdgeschoss"] };
const label = { color: "#ff0000", icon: "mdi:battery", description: "Battery powered" };
const registryEntity = {
  area_id: "kitchen",
  labels: ["battery"],
  icon: "mdi:thermometer",
  hidden_by: "user",
  device_class: "temperature",
  aliases: ["Kitchen temperature", null, ""],
  categories: { automation: "lighting", script: null },
  options_domain: "sensor",
  options: { display_precision: 1 },
};
const entry = { entity_id: "light.kitchen", labels: ["battery"], options: {}, aliases: [] };

const cases = [
  c(
    "create_area",
    { name: "Kitchen", ...area },
    [wsResult("config/area_registry/create", { area_id: "kitchen", name: "Kitchen", ...area })],
    "all fields",
  ),
  c(
    "create_area",
    { temperature_entity_id: "sensor.t", name: 'Küche 🍳 "quoted" \\ back', labels: [] },
    [wsResult("config/area_registry/create", { area_id: "kueche" })],
    "argument order and unicode name",
  ),
  c("create_area", { name: "" }, [wsResult("config/area_registry/create", {})], "empty name"),
  c(
    "create_area",
    { name: "Kitchen", unknown_field: 1 },
    [wsResult("config/area_registry/create", {})],
    "unknown field is dropped",
  ),
  c(
    "create_area",
    { name: "Kitchen", aliases: [] },
    [wsResult("config/area_registry/create", {})],
    "empty aliases are sent",
  ),
  c("create_area", { name: "Kitchen" }, [wsResult("config/area_registry/create", {})], "name only"),
  ...fieldCases("create_area", "config/area_registry/create", { name: "Kitchen" }, area),
  ...odd("create_area", { name: "Kitchen" }, "config/area_registry/create"),
  c(
    "create_area",
    { name: "Kitchen" },
    [
      wsSend("config/area_registry/create", {
        id: "$id",
        type: "result",
        success: true,
        result: { a: 1 },
      }),
    ],
    "raw success message",
  ),

  c(
    "update_area",
    { area_id: "kitchen", name: "Küche", ...area },
    [wsResult("config/area_registry/update", { area_id: "kitchen" })],
    "all fields",
  ),
  c(
    "update_area",
    { area_id: "kitchen", aliases: ["Küche"], labels: [] },
    [wsResult("config/area_registry/update", { area_id: "kitchen" })],
    "list fields",
  ),
  c(
    "update_area",
    {
      area_id: "kitchen",
      floor_id: null,
      icon: null,
      picture: null,
      humidity_entity_id: null,
      temperature_entity_id: null,
    },
    [wsResult("config/area_registry/update", { area_id: "kitchen" })],
    "all nullable fields cleared",
  ),
  c(
    "update_area",
    { name: "Küche", area_id: "kitchen" },
    [wsResult("config/area_registry/update", { area_id: "kitchen" })],
    "argument order",
  ),
  c(
    "update_area",
    { area_id: "kitchen", name: "" },
    [wsResult("config/area_registry/update", {})],
    "empty name is a change",
  ),
  ...fieldCases(
    "update_area",
    "config/area_registry/update",
    { area_id: "kitchen" },
    { name: "Küche", ...area },
  ),
  ...nullCases("update_area", "config/area_registry/update", { area_id: "kitchen" }, areaNullable),
  noFields("update_area", { area_id: "kitchen" }, "ids only"),
  noFields("update_area", { area_id: "kitchen", unknown_field: 1 }, "unknown field only"),
  c("update_area", { area_id: "kitchen", name: null }, [], "name null is invalid"),
  c("update_area", { area_id: "kitchen", aliases: null }, [], "aliases null is invalid"),
  ...odd("update_area", { area_id: "kitchen", name: "Küche" }, "config/area_registry/update"),

  c(
    "delete_area",
    { area_id: "kitchen" },
    [wsResult("config/area_registry/delete", null)],
    "null result",
  ),
  c(
    "delete_area",
    { area_id: "kitchen" },
    [wsResult("config/area_registry/delete", "success")],
    "string result",
  ),
  c(
    "delete_area",
    { area_id: "küche 🍳" },
    [wsResult("config/area_registry/delete", {})],
    "unicode id",
  ),
  c("delete_area", { area_id: "" }, [wsResult("config/area_registry/delete", {})], "empty id"),
  c(
    "delete_area",
    { area_id: "kitchen", extra: 1 },
    [wsResult("config/area_registry/delete", {})],
    "extra field",
  ),
  c(
    "delete_area",
    { area_id: "nope" },
    [wsError("config/area_registry/delete", "not_found", "Area not found")],
    "unknown area",
  ),
  c("delete_area", { area_id: "kitchen" }, [wsClose("config/area_registry/delete")], "closed"),

  c(
    "reorder_areas",
    { area_ids: ["b", "a", "ä"] },
    [wsResult("config/area_registry/reorder", null)],
    "order",
  ),
  c(
    "reorder_areas",
    { area_ids: [] },
    [wsResult("config/area_registry/reorder", null)],
    "empty list",
  ),
  c(
    "reorder_areas",
    { area_ids: ["a", "a"] },
    [wsError("config/area_registry/reorder", "invalid_format", "Duplicate ids")],
    "rejected by HA",
  ),
  c(
    "reorder_areas",
    { area_ids: ["a"] },
    [wsResult("config/area_registry/reorder", { ignored: true })],
    "object result is ignored",
  ),

  c(
    "list_floors",
    {},
    [wsResult("config/floor_registry/list", [{ floor_id: "ground", name: "Ground", level: 0 }])],
    "floors",
  ),
  c(
    "list_floors",
    { ignored: 1 },
    [wsResult("config/floor_registry/list", [])],
    "arguments are ignored",
  ),
  ...odd("list_floors", {}, "config/floor_registry/list"),

  c(
    "create_floor",
    { name: "Ground", ...floor },
    [wsResult("config/floor_registry/create", { floor_id: "ground" })],
    "all fields",
  ),
  c(
    "create_floor",
    { name: "Basement", level: -1 },
    [wsResult("config/floor_registry/create", { floor_id: "basement" })],
    "negative level",
  ),
  c(
    "create_floor",
    { name: "Roof", level: 1e21 },
    [wsResult("config/floor_registry/create", { floor_id: "roof" })],
    "huge level",
  ),
  c(
    "create_floor",
    { name: "Roof", level: 9007199254740991 },
    [wsResult("config/floor_registry/create", { floor_id: "roof" })],
    "max safe level",
  ),
  c("create_floor", { name: "Roof", level: 1.5 }, [], "fractional level"),
  c(
    "create_floor",
    { name: "Roof", level: 2.0 },
    [wsResult("config/floor_registry/create", {})],
    "integral float",
  ),
  c("create_floor", { name: "Roof", level: "1" }, [], "string level"),
  c("create_floor", { name: "Roof", level: null }, [], "null level"),
  ...fieldCases("create_floor", "config/floor_registry/create", { name: "Ground" }, floor),
  c(
    "create_floor",
    { name: "Ground" },
    [wsResult("config/floor_registry/create", {})],
    "name only",
  ),
  ...odd("create_floor", { name: "Ground" }, "config/floor_registry/create"),

  c(
    "update_floor",
    { floor_id: "ground", name: "EG", ...floor },
    [wsResult("config/floor_registry/update", { floor_id: "ground" })],
    "all fields",
  ),
  c(
    "update_floor",
    { floor_id: "ground", level: null, icon: null },
    [wsResult("config/floor_registry/update", { floor_id: "ground" })],
    "nullable fields cleared",
  ),
  c(
    "update_floor",
    { floor_id: "ground", level: 0 },
    [wsResult("config/floor_registry/update", { floor_id: "ground" })],
    "level zero is a change",
  ),
  ...fieldCases(
    "update_floor",
    "config/floor_registry/update",
    { floor_id: "ground" },
    { name: "EG", ...floor },
  ),
  ...nullCases("update_floor", "config/floor_registry/update", { floor_id: "ground" }, [
    "level",
    "icon",
  ]),
  noFields("update_floor", { floor_id: "ground" }, "ids only"),
  c("update_floor", { floor_id: "ground", aliases: null }, [], "aliases null is invalid"),
  c("update_floor", { floor_id: "ground", level: 0.5 }, [], "fractional level"),
  ...odd("update_floor", { floor_id: "ground", name: "EG" }, "config/floor_registry/update"),

  c(
    "delete_floor",
    { floor_id: "ground" },
    [wsResult("config/floor_registry/delete", null)],
    "deleted",
  ),
  c(
    "delete_floor",
    { floor_id: "ground" },
    [wsResult("config/floor_registry/delete", { x: 1 })],
    "object result is ignored",
  ),
  c(
    "delete_floor",
    { floor_id: "nope" },
    [wsError("config/floor_registry/delete", "not_found", "Floor not found")],
    "unknown floor",
  ),
  c(
    "reorder_floors",
    { floor_ids: ["b", "a"] },
    [wsResult("config/floor_registry/reorder", null)],
    "order",
  ),
  c(
    "reorder_floors",
    { floor_ids: [] },
    [wsResult("config/floor_registry/reorder", null)],
    "empty list",
  ),
  c(
    "reorder_floors",
    { floor_ids: ["b"] },
    [wsError("config/floor_registry/reorder", "invalid_format", "Partial list")],
    "rejected by HA",
  ),

  c(
    "create_label",
    { name: "Battery", ...label },
    [wsResult("config/label_registry/create", { label_id: "battery" })],
    "all fields",
  ),
  c(
    "create_label",
    { name: "Battery" },
    [wsResult("config/label_registry/create", { label_id: "battery" })],
    "name only",
  ),
  ...fieldCases("create_label", "config/label_registry/create", { name: "Battery" }, label),
  ...odd("create_label", { name: "Battery" }, "config/label_registry/create"),

  c(
    "update_label",
    { label_id: "battery", name: "Batt", ...label },
    [wsResult("config/label_registry/update", { label_id: "battery" })],
    "all fields",
  ),
  c(
    "update_label",
    { label_id: "battery", color: null, icon: null, description: null },
    [wsResult("config/label_registry/update", { label_id: "battery" })],
    "all cleared",
  ),
  ...fieldCases(
    "update_label",
    "config/label_registry/update",
    { label_id: "battery" },
    { name: "Batt", ...label },
  ),
  ...nullCases("update_label", "config/label_registry/update", { label_id: "battery" }, [
    "color",
    "icon",
    "description",
  ]),
  noFields("update_label", { label_id: "battery" }, "ids only"),
  c("update_label", { label_id: "battery", name: null }, [], "name null is invalid"),
  ...odd("update_label", { label_id: "battery", name: "Batt" }, "config/label_registry/update"),

  c(
    "delete_label",
    { label_id: "battery" },
    [wsResult("config/label_registry/delete", null)],
    "deleted",
  ),
  c(
    "delete_label",
    { label_id: "battery" },
    [wsResult("config/label_registry/delete", [1])],
    "array result is ignored",
  ),
  c(
    "delete_label",
    { label_id: "nope" },
    [wsError("config/label_registry/delete", "not_found", "Label not found")],
    "unknown label",
  ),

  c(
    "list_categories",
    { scope: "automation" },
    [
      wsResult("config/category_registry/list", [
        { category_id: "lighting", name: "Lighting", icon: null },
      ]),
    ],
    "categories",
  ),
  c(
    "list_categories",
    { scope: "" },
    [wsResult("config/category_registry/list", [])],
    "empty scope",
  ),
  ...odd("list_categories", { scope: "automation" }, "config/category_registry/list"),

  c(
    "create_category",
    { scope: "script", name: "Lighting", icon: "mdi:lightbulb" },
    [wsResult("config/category_registry/create", { category_id: "c1" })],
    "all fields",
  ),
  c(
    "create_category",
    { icon: "mdi:x", name: "Lighting", scope: "script" },
    [wsResult("config/category_registry/create", { category_id: "c1" })],
    "argument order",
  ),
  c(
    "create_category",
    { scope: "script", name: "Lighting" },
    [wsResult("config/category_registry/create", { category_id: "c1" })],
    "no icon",
  ),
  ...odd(
    "create_category",
    { scope: "script", name: "Lighting" },
    "config/category_registry/create",
  ),

  c(
    "update_category",
    { scope: "automation", category_id: "lighting", name: "Lights", icon: "mdi:lamp" },
    [wsResult("config/category_registry/update", { category_id: "lighting" })],
    "all fields",
  ),
  c(
    "update_category",
    { scope: "automation", category_id: "lighting", icon: null },
    [wsResult("config/category_registry/update", { category_id: "lighting" })],
    "icon null",
  ),
  c(
    "update_category",
    { category_id: "lighting", name: "Lights", scope: "automation" },
    [wsResult("config/category_registry/update", { category_id: "lighting" })],
    "argument order",
  ),
  c(
    "update_category",
    { scope: "automation", category_id: "lighting", name: "Lights" },
    [wsResult("config/category_registry/update", { category_id: "lighting" })],
    "name only",
  ),
  c(
    "update_category",
    { scope: "automation", category_id: "lighting", icon: "mdi:lamp" },
    [wsResult("config/category_registry/update", { category_id: "lighting" })],
    "icon only",
  ),
  noFields("update_category", { scope: "automation", category_id: "lighting" }, "ids only"),
  c("update_category", { scope: "automation", category_id: "x", name: null }, [], "name null"),
  ...odd(
    "update_category",
    { scope: "automation", category_id: "lighting", name: "Lights" },
    "config/category_registry/update",
  ),

  c(
    "delete_category",
    { scope: "automation", category_id: "lighting" },
    [wsResult("config/category_registry/delete", null)],
    "deleted",
  ),
  c(
    "delete_category",
    { category_id: "lighting", scope: "automation" },
    [wsResult("config/category_registry/delete", { ignored: 1 })],
    "argument order",
  ),
  c(
    "delete_category",
    { scope: "automation", category_id: "nope" },
    [wsError("config/category_registry/delete", "not_found", "Category not found")],
    "unknown category",
  ),

  c(
    "get_registry_entity",
    { entity_id: "light.kitchen" },
    [wsResult("config/entity_registry/get", entry)],
    "entry",
  ),
  c(
    "get_registry_entity",
    { entity_id: "light.nope" },
    [wsError("config/entity_registry/get", "not_found", "Entity not found")],
    "not in the registry",
  ),
  ...odd("get_registry_entity", { entity_id: "light.kitchen" }, "config/entity_registry/get"),

  c(
    "get_registry_entities",
    { entity_ids: ["light.kitchen", "light.nope"] },
    [
      wsResult("config/entity_registry/get_entries", {
        "light.kitchen": entry,
        "light.nope": null,
      }),
    ],
    "entries with an unknown entity",
  ),
  c(
    "get_registry_entities",
    { entity_ids: ["light.kitchen"] },
    [wsResult("config/entity_registry/get_entries", {})],
    "empty result",
  ),
  ...odd(
    "get_registry_entities",
    { entity_ids: ["light.kitchen"] },
    "config/entity_registry/get_entries",
  ),

  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", ...registryEntity },
    [wsResult("config/entity_registry/update", { entity_entry: { entity_id: "sensor.temp" } })],
    "all fields",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", area_id: null, icon: null, hidden_by: null, device_class: null },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "nullable fields cleared",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", options_domain: "sensor", options: null },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "options null removes the domain",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", options_domain: "sensor", options: {} },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "empty options",
  ),
  c(
    "update_registry_entity",
    {
      entity_id: "sensor.temp",
      options_domain: "sensor",
      options: { display_precision: 1.0, nested: { a: [1, 2.5, null], e: 1e-7 }, text: "ü" },
    },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "nested options",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", categories: {} },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "empty categories",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", categories: { 2: "b", automation: "a", 1: null } },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "numeric category scopes",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", aliases: [] },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "empty aliases",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", aliases: [null] },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "null alias",
  ),
  c(
    "update_registry_entity",
    {
      entity_id: "sensor.temp",
      name: "x",
      new_entity_id: "sensor.x",
      disabled_by: "user",
      icon: "mdi:flash",
    },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "name, new_entity_id and disabled_by are dropped",
  ),
  ...fieldCases(
    "update_registry_entity",
    "config/entity_registry/update",
    { entity_id: "sensor.temp" },
    {
      area_id: "kitchen",
      labels: ["battery"],
      icon: "mdi:thermometer",
      hidden_by: "user",
      device_class: "temperature",
      aliases: ["x"],
      categories: { automation: "lighting" },
    },
  ),
  ...nullCases(
    "update_registry_entity",
    "config/entity_registry/update",
    { entity_id: "sensor.temp" },
    ["area_id", "icon", "hidden_by", "device_class"],
  ),
  noFields("update_registry_entity", { entity_id: "sensor.temp" }, "ids only"),
  noFields(
    "update_registry_entity",
    { entity_id: "sensor.temp", name: "x", disabled_by: "user" },
    "dropped fields only",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", options_domain: "sensor" },
    [],
    "options_domain without options",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", options: { a: 1 } },
    [],
    "options without options_domain",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", options: null },
    [],
    "options null without options_domain",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", options_domain: "sensor", options: null, icon: "mdi:x" },
    [wsResult("config/entity_registry/update", { entity_entry: {} })],
    "options null with other fields",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", hidden_by: "integration" },
    [],
    "bad hidden_by",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", labels: null },
    [],
    "labels null is invalid",
  ),
  c(
    "update_registry_entity",
    { entity_id: "sensor.temp", categories: { a: 1 } },
    [],
    "category value of the wrong type",
  ),
  ...odd(
    "update_registry_entity",
    { entity_id: "sensor.temp", icon: "mdi:flash" },
    "config/entity_registry/update",
  ),

  c(
    "get_automatic_entity_ids",
    { entity_ids: ["light.kitchen_2", "light.nope"] },
    [
      wsResult("config/entity_registry/get_automatic_entity_ids", {
        "light.kitchen_2": "light.kitchen",
        "light.nope": null,
      }),
    ],
    "proposed ids",
  ),
  ...odd(
    "get_automatic_entity_ids",
    { entity_ids: ["light.kitchen_2"] },
    "config/entity_registry/get_automatic_entity_ids",
  ),

  c(
    "get_entity_registry_settings",
    {},
    [wsResult("config/entity_registry/settings/get", { entity_id_parts: null })],
    "default",
  ),
  c(
    "get_entity_registry_settings",
    {},
    [
      wsResult("config/entity_registry/settings/get", {
        entity_id_parts: ["area", "device", "entity"],
      }),
    ],
    "custom parts",
  ),
  ...odd("get_entity_registry_settings", {}, "config/entity_registry/settings/get"),

  c(
    "update_entity_registry_settings",
    { entity_id_parts: ["area", "floor", "parent_device", "device", "entity"] },
    [wsResult("config/entity_registry/settings/update", { entity_id_parts: [] })],
    "all parts",
  ),
  c(
    "update_entity_registry_settings",
    { entity_id_parts: null },
    [wsResult("config/entity_registry/settings/update", { entity_id_parts: null })],
    "reset to the default",
  ),
  c(
    "update_entity_registry_settings",
    { entity_id_parts: [] },
    [wsError("config/entity_registry/settings/update", "invalid_format", "Must include device")],
    "empty list rejected by HA",
  ),
  c(
    "update_entity_registry_settings",
    { entity_id_parts: ["device", "entity"] },
    [wsResult("config/entity_registry/settings/update", { entity_id_parts: ["device", "entity"] })],
    "required parts",
  ),
  noFields("update_entity_registry_settings", {}, "nothing given"),
  c("update_entity_registry_settings", { entity_id_parts: ["bad"] }, [], "unknown part"),
  ...odd(
    "update_entity_registry_settings",
    { entity_id_parts: ["device", "entity"] },
    "config/entity_registry/settings/update",
  ),

  c(
    "update_device",
    { device_id: "d1", labels: ["battery"], disabled_by: "user" },
    [wsResult("config/device_registry/update", { id: "d1", labels: ["battery"] })],
    "all fields",
  ),
  c(
    "update_device",
    { device_id: "d1", disabled_by: "user" },
    [wsResult("config/device_registry/update", { id: "d1", disabled_by: "user" })],
    "disable",
  ),
  c(
    "update_device",
    { device_id: "d1", disabled_by: null },
    [wsResult("config/device_registry/update", { id: "d1", disabled_by: null })],
    "re-enable",
  ),
  c(
    "update_device",
    { device_id: "d1", labels: [] },
    [wsResult("config/device_registry/update", { id: "d1" })],
    "empty labels",
  ),
  c(
    "update_device",
    { device_id: "d1", labels: [], name_by_user: "x", area_id: "kitchen" },
    [wsResult("config/device_registry/update", { id: "d1" })],
    "name_by_user and area_id are dropped",
  ),
  noFields("update_device", { device_id: "d1" }, "ids only"),
  noFields("update_device", { device_id: "d1", name_by_user: "x" }, "dropped field only"),
  c("update_device", { device_id: "d1", disabled_by: "integration" }, [], "bad disabled_by"),
  c("update_device", { device_id: "d1", labels: null }, [], "labels null is invalid"),
  ...odd(
    "update_device",
    { device_id: "d1", labels: ["battery"] },
    "config/device_registry/update",
  ),

  c(
    "remove_device",
    { device_id: "d1" },
    [wsResult("config/device_registry/remove", null)],
    "removed",
  ),
  c(
    "remove_device",
    { device_id: "d1" },
    [wsResult("config/device_registry/remove", { ignored: true })],
    "object result is ignored",
  ),
  c(
    "remove_device",
    { device_id: "d1" },
    [
      wsError(
        "config/device_registry/remove",
        "home_assistant_error",
        "Config entry does not support device removal",
      ),
    ],
    "refused by the integration",
  ),
  c("remove_device", { device_id: "d1" }, [wsClose("config/device_registry/remove")], "closed"),

  c(
    "list_composite_splits",
    {},
    [
      wsResult("config/device_registry/list_composite_splits", {
        old1: { split_ids: ["a", "b"], primary_id: "a" },
      }),
    ],
    "splits",
  ),
  c(
    "list_composite_splits",
    {},
    [wsResult("config/device_registry/list_composite_splits", {})],
    "no splits",
  ),
  ...odd("list_composite_splits", {}, "config/device_registry/list_composite_splits"),

  c(
    "list_linked_devices",
    { device_id: "d1" },
    [wsResult("config/device_registry/list_linked_devices", { linked_devices: ["d2"] })],
    "linked",
  ),
  ...odd("list_linked_devices", { device_id: "d1" }, "config/device_registry/list_linked_devices"),

  ...[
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
  ].map((item_type) =>
    c(
      "search_related",
      { item_type, item_id: "x" },
      [wsResult("search/related", { entity: ["light.kitchen"] })],
      `item_type ${item_type}`,
    ),
  ),
  c(
    "search_related",
    { item_type: "area", item_id: "kitchen", include_disabled_entities: true },
    [wsResult("search/related", { entity: ["light.kitchen"], automation: ["automation.morning"] })],
    "include_disabled_entities true",
  ),
  c(
    "search_related",
    { item_type: "device", item_id: "d1", include_disabled_entities: false },
    [wsResult("search/related", {})],
    "include_disabled_entities false",
  ),
  c(
    "search_related",
    {
      include_disabled_entities: true,
      item_id: "homeassistant/motion_light.yaml",
      item_type: "automation_blueprint",
    },
    [wsResult("search/related", { automation: ["automation.x"] })],
    "argument order and blueprint path",
  ),
  c("search_related", { item_type: "nope", item_id: "x" }, [], "unknown item_type"),
  ...odd("search_related", { item_type: "area", item_id: "kitchen" }, "search/related"),

  c(
    "list_exposed_entities",
    {},
    [
      wsResult("homeassistant/expose_entity/list", {
        exposed_entities: { "light.kitchen": { conversation: true } },
      }),
    ],
    "exposed",
  ),
  ...odd("list_exposed_entities", {}, "homeassistant/expose_entity/list"),

  c(
    "set_entity_exposure",
    {
      assistants: ["conversation", "cloud.alexa", "cloud.google_assistant"],
      entity_ids: ["light.kitchen", "switch.fan"],
      should_expose: true,
    },
    [wsResult("homeassistant/expose_entity", { changed_entity_ids: ["light.kitchen"] })],
    "all assistants",
  ),
  c(
    "set_entity_exposure",
    { assistants: ["cloud.google_assistant"], entity_ids: ["light.kitchen"], should_expose: false },
    [wsResult("homeassistant/expose_entity", { changed_entity_ids: [] })],
    "hide",
  ),
  c(
    "set_entity_exposure",
    { should_expose: false, entity_ids: ["light.kitchen"], assistants: ["conversation"] },
    [wsResult("homeassistant/expose_entity", { changed_entity_ids: [] })],
    "argument order",
  ),
  c(
    "set_entity_exposure",
    { assistants: ["conversation"], entity_ids: ["light.kitchen"], should_expose: "true" },
    [],
    "string should_expose",
  ),
  c(
    "set_entity_exposure",
    { assistants: ["alexa"], entity_ids: ["light.kitchen"], should_expose: true },
    [],
    "unknown assistant",
  ),
  ...odd(
    "set_entity_exposure",
    { assistants: ["conversation"], entity_ids: ["light.kitchen"], should_expose: true },
    "homeassistant/expose_entity",
  ),

  ...["conversation", "cloud.alexa", "cloud.google_assistant"].map((assistant) =>
    c(
      "get_expose_new_entities",
      { assistant },
      [
        wsResult("homeassistant/expose_new_entities/get", {
          expose_new: assistant === "conversation",
        }),
      ],
      assistant,
    ),
  ),
  ...odd(
    "get_expose_new_entities",
    { assistant: "conversation" },
    "homeassistant/expose_new_entities/get",
  ),

  ...["conversation", "cloud.alexa", "cloud.google_assistant"].flatMap((assistant) =>
    [true, false].map((expose_new) =>
      c(
        "set_expose_new_entities",
        { assistant, expose_new },
        [wsResult("homeassistant/expose_new_entities/set", null)],
        `${assistant} ${expose_new}`,
      ),
    ),
  ),
  c(
    "set_expose_new_entities",
    { expose_new: true, assistant: "conversation" },
    [wsResult("homeassistant/expose_new_entities/set", { ignored: 1 })],
    "argument order and object result",
  ),
  c(
    "set_expose_new_entities",
    { assistant: "conversation", expose_new: true },
    [wsError("homeassistant/expose_new_entities/set", "unauthorized", "Unauthorized")],
    "not an admin",
  ),
  c(
    "set_expose_new_entities",
    { assistant: "conversation", expose_new: 1 },
    [],
    "numeric expose_new",
  ),

  c(
    "get_registry_entity",
    { entity_id: "light.kitchen" },
    [wsHang("config/entity_registry/get")],
    "no reply times out",
    {
      slow: true,
    },
  ),
  c("delete_area", { area_id: "kitchen" }, [], "connection refused", { side: "refused" }),
  c("create_area", { name: "Kitchen" }, [], "connection refused", { side: "refused" }),
];

export default [...cases, ...omitted(cases)];
