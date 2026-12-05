import {
  c,
  destroy,
  get,
  hang,
  res,
  text,
  wsClose,
  wsError,
  wsHang,
  wsResult,
  omitted,
} from "../lib.mjs";

const prefs = {
  energy_sources: [
    { type: "grid", stat_energy_from: "sensor.grid_in", cost_adjustment_day: 1.5, flow_to: [] },
    { type: "solar", stat_energy_from: "sensor.pv", config_entry_solar_forecast: ["e1"] },
    { type: "battery", stat_energy_from: "sensor.b_out", stat_energy_to: "sensor.b_in" },
  ],
  device_consumption: [
    { stat_consumption: "sensor.fridge_energy", name: "Fridge" },
    { stat_consumption: "sensor.oven_energy" },
  ],
  device_consumption_water: [{ stat_consumption: "sensor.water_a" }],
};

const getPrefs = (r) => wsResult("energy/get_prefs", r);
const save = (r) => wsResult("energy/save_prefs", r);
const noPrefs = wsError("energy/get_prefs", "not_found", "No prefs");
const states = [
  {
    entity_id: "sensor.good",
    state: "1",
    attributes: {
      device_class: "energy",
      state_class: "total_increasing",
      unit_of_measurement: "kWh",
    },
  },
  {
    entity_id: "sensor.bad_all",
    state: "1",
    attributes: { device_class: "power", state_class: "measurement", unit_of_measurement: "W" },
  },
  { entity_id: "sensor.no_attrs", state: "1" },
  {
    entity_id: "sensor.partial",
    state: "1",
    attributes: { device_class: "energy", state_class: "total", unit_of_measurement: 5 },
  },
  {
    entity_id: "sensor.weird",
    state: "1",
    attributes: { device_class: ["a", 1], state_class: { x: 1 }, unit_of_measurement: true },
  },
  { entity_id: "sensor.null_attrs", state: "1", attributes: null },
  { entity_id: "sensor.string_attrs", state: "1", attributes: "abc" },
  {
    entity_id: "sensor.dup",
    state: "1",
    attributes: { device_class: "power", state_class: "total", unit_of_measurement: "kWh" },
  },
  {
    entity_id: "sensor.dup",
    state: "1",
    attributes: { device_class: "energy", state_class: "total", unit_of_measurement: "kWh" },
  },
  {
    entity_id: "sensor.mwh",
    state: "1",
    attributes: { device_class: "energy", state_class: "total", unit_of_measurement: "mWh" },
  },
  {
    entity_id: "sensor.lower",
    state: "1",
    attributes: { device_class: "energy", state_class: "total", unit_of_measurement: "kwh" },
  },
];

const S = get("/api/states", states);

const cases = [
  c("get_energy_prefs", {}, [getPrefs(prefs)], "prefs"),
  c("get_energy_prefs", {}, [getPrefs({})], "empty object"),
  c("get_energy_prefs", {}, [getPrefs(null)], "null"),
  c("get_energy_prefs", {}, [getPrefs("text")], "string result"),
  c("get_energy_prefs", {}, [getPrefs([1, 2])], "array result"),
  c("get_energy_prefs", {}, [noPrefs], "not configured (code ERR_NOT_FOUND)"),
  c(
    "get_energy_prefs",
    {},
    [wsError("energy/get_prefs", "ERR_NOT_FOUND", "x")],
    "ERR_NOT_FOUND code",
  ),
  c(
    "get_energy_prefs",
    {},
    [wsError("energy/get_prefs", "other", "No prefs yet")],
    "message mentions no prefs",
  ),
  c(
    "get_energy_prefs",
    {},
    [wsError("energy/get_prefs", "other", "NO PREFS configured")],
    "message mentions NO PREFS",
  ),
  c("get_energy_prefs", {}, [wsError("energy/get_prefs", undefined, "Nopref")], "no match"),
  c(
    "get_energy_prefs",
    {},
    [wsError("energy/get_prefs", "unauthorized", "Unauthorized")],
    "other error",
  ),
  c("get_energy_prefs", {}, [wsClose("energy/get_prefs")], "closed"),
  c("get_energy_prefs", {}, [], "unknown command"),
  c("get_energy_prefs", {}, [wsHang("energy/get_prefs")], "timeout", { slow: true }),

  c("save_energy_prefs", { prefs }, [save(null)], "full prefs"),
  c("save_energy_prefs", { prefs: {} }, [save({ saved: true })], "empty prefs"),
  c(
    "save_energy_prefs",
    { prefs: { device_consumption: [{ stat_consumption: "a", n: [1, { b: 2 }] }], extra: 1 } },
    [save({ device_consumption: [] })],
    "extra key stripped",
  ),
  c("save_energy_prefs", { prefs: { energy_sources: [] } }, [save("text")], "string result"),
  c(
    "save_energy_prefs",
    { prefs: { energy_sources: [{}] } },
    [wsError("energy/save_prefs", "invalid_format", "bad")],
    "ws error",
  ),
  c("save_energy_prefs", { prefs: { energy_sources: "x" } }, [], "bad energy_sources"),
  c("save_energy_prefs", { prefs: { device_consumption: ["x"] } }, [], "bad item"),
  c("save_energy_prefs", { prefs: { device_consumption_water: [[]] } }, [], "array item"),
  c("save_energy_prefs", { prefs: null }, [], "null prefs"),
  c(
    "save_energy_prefs",
    { prefs: { energy_sources: [{ a: 1.5, b: 1e21, c: null }] } },
    [save(null)],
    "numbers",
  ),

  c(
    "add_energy_devices",
    {
      entity_ids: [
        "sensor.good",
        "sensor.new",
        "sensor.fridge_energy",
        "sensor.new",
        "sensor.bad_all",
      ],
      names: ["Good", "", "Dup", "Again", "Bad"],
    },
    [getPrefs(prefs), S, save({ device_consumption: [{ stat_consumption: "x" }] })],
    "added, skipped, warnings",
  ),
  c(
    "add_energy_devices",
    {
      entity_ids: [
        "sensor.no_attrs",
        "sensor.partial",
        "sensor.weird",
        "sensor.null_attrs",
        "sensor.string_attrs",
        "sensor.dup",
        "sensor.mwh",
        "sensor.lower",
        "sensor.missing",
      ],
    },
    [getPrefs(prefs), S, save({ device_consumption: [] })],
    "every warning variant",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"], names: ["A", "B", "C"] },
    [getPrefs(null), S, save({})],
    "null prefs",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good", "sensor.b"], names: ["Only first"] },
    [noPrefs, S, save({ device_consumption: [{ stat_consumption: "sensor.good" }] })],
    "not configured, fewer names",
  ),
  c(
    "add_energy_devices",
    { entity_ids: [] },
    [getPrefs(prefs), S, save({ device_consumption: [] })],
    "no ids",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), get("/api/states", res(500, "boom")), save({ device_consumption: [] })],
    "states request fails",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), get("/api/states", { not: "array" }), save({ device_consumption: [] })],
    "states not an array",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [
      getPrefs(prefs),
      get("/api/states", text("html", { "Content-Type": "text/html" })),
      save({ device_consumption: [] }),
    ],
    "states not json",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), get("/api/states", [null, ...states]), save({ device_consumption: [] })],
    "null state element",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good", "x"] },
    [
      getPrefs(prefs),
      get("/api/states", [5, "x", [], { entity_id: 7 }, ...states]),
      save({ device_consumption: [] }),
    ],
    "scalar state elements",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), get("/api/states", destroy()), save({ device_consumption: [] })],
    "states connection dropped",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), S, save(null)],
    "null save result",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), S, save({})],
    "save result without list",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), S, save("text")],
    "string save result",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), S, save({ device_consumption: null })],
    "null list in save result",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), S, wsError("energy/save_prefs", "invalid_format", "bad")],
    "save error",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), S],
    "save command unknown",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [wsError("energy/get_prefs", "unauthorized", "Unauthorized"), S, save({})],
    "prefs error",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs({ device_consumption: "abc" }), S, save({})],
    "device_consumption string",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs({ device_consumption: {} }), S, save({})],
    "device_consumption object",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs({ device_consumption: null }), S, save({})],
    "device_consumption null",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs({ device_consumption: 0 }), S, save({})],
    "device_consumption zero",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs({ device_consumption: [null] }), S, save({})],
    "null device",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [
      getPrefs({
        device_consumption: [
          5,
          "a",
          { stat_consumption: 5 },
          { stat_consumption: ["sensor.good"] },
        ],
      }),
      S,
      save({ device_consumption: [] }),
    ],
    "odd devices",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs("text"), S, save({})],
    "string prefs",
  ),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs([1]), S, save({})],
    "array prefs",
  ),
  c("add_energy_devices", { entity_ids: [1] }, [], "bad id"),
  c("add_energy_devices", { entity_ids: ["a"], names: [1] }, [], "bad name"),
  c(
    "add_energy_devices",
    { entity_ids: ["sensor.good"] },
    [getPrefs(prefs), get("/api/states", hang()), save({ device_consumption: [] })],
    "states hang",
    { slow: true },
  ),

  c(
    "remove_energy_devices",
    { entity_ids: ["sensor.fridge_energy", "sensor.nope", "sensor.fridge_energy"] },
    [getPrefs(prefs), save({ device_consumption: [{ stat_consumption: "sensor.oven_energy" }] })],
    "removed",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: [] },
    [getPrefs(prefs), save({ device_consumption: prefs.device_consumption })],
    "none",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [noPrefs, save({ device_consumption: [] })],
    "not configured",
  ),
  c("remove_energy_devices", { entity_ids: ["a"] }, [getPrefs(null), save({})], "null prefs"),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [getPrefs({}), save({})],
    "empty prefs and save result",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [getPrefs({ device_consumption: "abc" }), save({})],
    "string list",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [getPrefs({ device_consumption: {} }), save({})],
    "object list",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [getPrefs({ device_consumption: [null] }), save({})],
    "null device",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a", "b"] },
    [
      getPrefs({
        device_consumption: [{ stat_consumption: "a" }, null, { stat_consumption: "b" }],
      }),
      save({}),
    ],
    "null device after match",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [
      getPrefs({
        device_consumption: [
          5,
          "a",
          { stat_consumption: 5 },
          { x: 1 },
          { stat_consumption: "a", y: 2 },
        ],
      }),
      save({ device_consumption: [] }),
    ],
    "odd devices",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [getPrefs(prefs), save(null)],
    "null save result",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [getPrefs(prefs), save("x")],
    "string save result",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [getPrefs(prefs), wsError("energy/save_prefs", "invalid_format", "bad")],
    "save error",
  ),
  c(
    "remove_energy_devices",
    { entity_ids: ["a"] },
    [wsError("energy/get_prefs", "unauthorized", "no")],
    "prefs error",
  ),

  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs(prefs),
      wsResult("energy/validate", {
        energy_sources: [[{ type: "entity_not_defined" }], [], [{ type: "x" }, { type: "y" }]],
        device_consumption: [[], [{ type: "entity_unavailable", affected_entities: ["a"] }]],
        device_consumption_water: [[{ type: "w" }]],
      }),
    ],
    "issues correlated",
  ),
  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs(prefs),
      wsResult("energy/validate", {
        energy_sources: [],
        device_consumption: [],
        device_consumption_water: [],
      }),
    ],
    "no issues",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(prefs), wsResult("energy/validate", {})],
    "empty result",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(prefs), wsResult("energy/validate", null)],
    "null result",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(prefs), wsResult("energy/validate", "text")],
    "string result",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(prefs), wsResult("energy/validate", { device_consumption: 5 })],
    "number list",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(prefs), wsResult("energy/validate", { device_consumption: {} })],
    "object list",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(prefs), wsResult("energy/validate", { device_consumption: "ab" })],
    "string list",
  ),
  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs(prefs),
      wsResult("energy/validate", { energy_sources: null, device_consumption_water: null }),
    ],
    "null lists",
  ),
  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs(prefs),
      wsResult("energy/validate", { device_consumption: [null, "x", {}, [], [1], 5, { a: 1 }] }),
    ],
    "odd issues",
  ),
  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs(prefs),
      wsResult("energy/validate", {
        device_consumption: [[1], [2], [3], [4]],
        energy_sources: [[1], [2], [3], [4]],
        device_consumption_water: [[1], [2]],
      }),
    ],
    "more issues than prefs",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(null), wsResult("energy/validate", { device_consumption: [[1]] })],
    "null prefs with issues",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(null), wsResult("energy/validate", { device_consumption: [] })],
    "null prefs without issues",
  ),
  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs(null),
      wsResult("energy/validate", { device_consumption: [], energy_sources: [[1]] }),
    ],
    "null prefs, only sources",
  ),
  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs("text"),
      wsResult("energy/validate", { device_consumption: [[1]], energy_sources: [[1]] }),
    ],
    "string prefs",
  ),
  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs({
        device_consumption: [null, { stat_consumption: 5 }, { stat_consumption: null }],
        energy_sources: [5, null],
      }),
      wsResult("energy/validate", {
        device_consumption: [[1], [1], [1]],
        energy_sources: [[1], [1]],
      }),
    ],
    "odd prefs entries",
  ),
  c(
    "validate_energy_prefs",
    {},
    [
      getPrefs({ device_consumption: { 0: { stat_consumption: "k" } }, energy_sources: "ab" }),
      wsResult("energy/validate", { device_consumption: [[1]], energy_sources: [[1]] }),
    ],
    "object and string prefs lists",
  ),
  c(
    "validate_energy_prefs",
    {},
    [noPrefs, wsResult("energy/validate", { device_consumption: [[1]], energy_sources: [[1]] })],
    "not configured",
  ),
  c(
    "validate_energy_prefs",
    {},
    [getPrefs(prefs), wsError("energy/validate", "unknown_command", "Unknown command.")],
    "validate error",
  ),
  c(
    "validate_energy_prefs",
    {},
    [wsError("energy/get_prefs", "unauthorized", "no"), wsResult("energy/validate", {})],
    "prefs error",
  ),

  c(
    "set_energy_grid_source",
    {
      stat_energy_from: "sensor.new_in",
      stat_energy_to: "sensor.out",
      number_energy_price: 0.25,
      power_config: { stat_rate: "sensor.p", extra: 1 },
    },
    [getPrefs(prefs), save({ saved: 1 })],
    "merge onto existing grid",
  ),
  c(
    "set_energy_grid_source",
    {
      stat_energy_from: "sensor.in",
      cost_adjustment_day: 0,
      stat_cost: "c",
      entity_energy_price: "e",
      stat_compensation: "k",
      entity_energy_price_export: "x",
      number_energy_price_export: 0.1,
      stat_rate: "r",
    },
    [getPrefs({ energy_sources: [{ type: "solar" }], device_consumption: [] }), save(null)],
    "no grid yet, every field",
  ),
  c("set_energy_grid_source", {}, [noPrefs, save({})], "not configured, no fields"),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs({ energy_sources: [{ type: "grid", cost_adjustment_day: null }] }), save({})],
    "null cost adjustment",
  ),
  c(
    "set_energy_grid_source",
    { cost_adjustment_day: -2.5 },
    [
      getPrefs({
        energy_sources: [{ type: "grid", x: 1, 2: "two", 1: "one", cost_adjustment_day: 9 }],
      }),
      save({}),
    ],
    "integer keys and negative adjustment",
  ),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs({ energy_sources: [{ type: "grid" }, { type: "grid", second: 1 }] }), save({})],
    "two grids, first updated",
  ),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs({ energy_sources: [{ stat: "a", type: "grid", z: 1 }] }), save({})],
    "type keeps its position",
  ),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs({ energy_sources: [5, "grid", [], { type: "grid" }] }), save({})],
    "scalar sources",
  ),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs({ energy_sources: [null, { type: "grid" }] }), save({})],
    "null source before grid",
  ),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs({ energy_sources: [{ type: "grid" }, null] }), save({})],
    "null source after grid",
  ),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs({ energy_sources: [null] }), save({})],
    "only null source",
  ),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs({ energy_sources: "abc" }), save({})],
    "string sources",
  ),
  c("set_energy_grid_source", {}, [getPrefs({ energy_sources: {} }), save({})], "object sources"),
  c("set_energy_grid_source", {}, [getPrefs({ energy_sources: null }), save({})], "null sources"),
  c("set_energy_grid_source", {}, [getPrefs({}), save({})], "no sources"),
  c("set_energy_grid_source", {}, [getPrefs(null), save({})], "null prefs"),
  c("set_energy_grid_source", {}, [getPrefs("text"), save({})], "string prefs"),
  c(
    "set_energy_grid_source",
    { number_energy_price: 1e21, cost_adjustment_day: 1e-7 },
    [getPrefs(prefs), save({ n: 1.0 })],
    "number formats",
  ),
  c(
    "set_energy_grid_source",
    {},
    [getPrefs(prefs), wsError("energy/save_prefs", "invalid_format", "bad")],
    "save error",
  ),
  c(
    "set_energy_grid_source",
    {},
    [wsError("energy/get_prefs", "unauthorized", "no"), save({})],
    "prefs error",
  ),
  c("set_energy_grid_source", { stat_energy_from: 1 }, [], "bad stat"),
  c("set_energy_grid_source", { power_config: { stat_rate: 1 } }, [], "bad power_config"),
  c("set_energy_grid_source", { power_config: "x" }, [], "power_config string"),
  c("set_energy_grid_source", { cost_adjustment_day: "1" }, [], "bad adjustment"),

  c(
    "set_energy_solar_source",
    { stat_energy_from: "sensor.pv", stat_rate: "sensor.pv_rate" },
    [getPrefs(prefs), save({ saved: 1 })],
    "update existing",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "sensor.pv2", config_entry_solar_forecast: ["a", "b"] },
    [getPrefs(prefs), save(null)],
    "add new",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "sensor.pv" },
    [noPrefs, save({})],
    "not configured",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [getPrefs({ energy_sources: [{ type: "grid", stat_energy_from: "p" }] }), save({})],
    "same stat on another type",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [
      getPrefs({
        energy_sources: [
          { type: "solar", stat_energy_from: "p", extra: 1 },
          { type: "solar", stat_energy_from: "p" },
        ],
      }),
      save({}),
    ],
    "duplicate solar",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [getPrefs({ energy_sources: [null, { type: "solar", stat_energy_from: "p" }] }), save({})],
    "null source first",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [getPrefs({ energy_sources: [{ type: "solar", stat_energy_from: "p" }, null] }), save({})],
    "null source after match",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [getPrefs({ energy_sources: [5, "solar"] }), save({})],
    "scalar sources",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [getPrefs({ energy_sources: "abc" }), save({})],
    "string sources",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [getPrefs({ energy_sources: {} }), save({})],
    "object sources",
  ),
  c("set_energy_solar_source", { stat_energy_from: "p" }, [getPrefs(null), save({})], "null prefs"),
  c("set_energy_solar_source", { stat_energy_from: "p" }, [getPrefs(5), save({})], "number prefs"),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [getPrefs(prefs), wsError("energy/save_prefs", "invalid_format", "bad")],
    "save error",
  ),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p" },
    [wsError("energy/get_prefs", "unauthorized", "no")],
    "prefs error",
  ),
  c("set_energy_solar_source", {}, [], "missing stat"),
  c(
    "set_energy_solar_source",
    { stat_energy_from: "p", config_entry_solar_forecast: [1] },
    [],
    "bad forecast",
  ),
];

export default [...cases, ...omitted(cases)];
