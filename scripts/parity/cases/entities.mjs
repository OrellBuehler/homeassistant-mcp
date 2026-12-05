import { c, destroy, get, res, stall, text, truncate, hang } from "../lib.mjs";

const states = [
  {
    entity_id: "light.kitchen",
    state: "on",
    attributes: { friendly_name: "Kitchen Light", brightness: 255 },
  },
  { entity_id: "light.bedroom", state: "off", attributes: { friendly_name: "Bedroom Light" } },
  {
    entity_id: "sensor.temp",
    state: "21.5",
    attributes: {
      friendly_name: "Temp",
      unit_of_measurement: "°C",
      device_class: "temperature",
      extra: 1.0,
    },
  },
  { entity_id: "sensor.number_name", state: "1", attributes: { friendly_name: 42 } },
  {
    entity_id: "sensor.null_name",
    state: "1",
    attributes: { friendly_name: null, device_class: null, unit_of_measurement: null },
  },
  { entity_id: "binary_sensor.door", state: "off", attributes: { device_class: "door" } },
  { entity_id: "switch.no_attrs", state: "on" },
  { entity_id: "Light.Upper", state: "on", attributes: { friendly_name: "ÄÖÜ Straße" } },
  { entity_id: "sensor.object_name", state: "x", attributes: { friendly_name: { a: 1 } } },
  { entity_id: "sensor.array_name", state: "x", attributes: { friendly_name: ["a", "b"] } },
];

const BIG =
  '{"entity_id":"sensor.big","state":"1","attributes":{"friendly_name":"Big","unit_of_measurement":"W","n":12345678901234567890,"f":1.0,"e":1e-7,"2":"two","1":"one"}}';

export default [
  c("list_entities", {}, [get("/api/states", states)], "all"),
  c("list_entities", { domain: "light" }, [get("/api/states", states)], "domain"),
  c("list_entities", { domain: "Light" }, [get("/api/states", states)], "domain is case-sensitive"),
  c("list_entities", { domain: "" }, [get("/api/states", states)], "empty domain does not filter"),
  c("list_entities", { search: "bedroom" }, [get("/api/states", states)], "search"),
  c(
    "list_entities",
    { search: "KITCHEN" },
    [get("/api/states", states)],
    "search is case-insensitive",
  ),
  c("list_entities", { search: "straße" }, [get("/api/states", states)], "search unicode"),
  c(
    "list_entities",
    { search: "42" },
    [get("/api/states", states)],
    "search matches a numeric friendly_name",
  ),
  c(
    "list_entities",
    { search: "object" },
    [get("/api/states", states)],
    "search matches an object friendly_name via entity_id",
  ),
  c(
    "list_entities",
    { search: "[object" },
    [get("/api/states", states)],
    "search on the stringified object",
  ),
  c(
    "list_entities",
    { search: "a,b" },
    [get("/api/states", states)],
    "search on the stringified array",
  ),
  c(
    "list_entities",
    { search: "null" },
    [get("/api/states", states)],
    "null friendly_name is empty text",
  ),
  c("list_entities", { search: "" }, [get("/api/states", states)], "empty search does not filter"),
  c(
    "list_entities",
    { domain: "sensor", search: "temp" },
    [get("/api/states", states)],
    "domain and search",
  ),
  c("list_entities", { domain: "none" }, [get("/api/states", states)], "no match"),
  c("list_entities", {}, [get("/api/states", [])], "empty"),
  c(
    "list_entities",
    { extra: "ignored", domain: "light" },
    [get("/api/states", states)],
    "unknown keys are stripped",
  ),
  c(
    "list_entities",
    {},
    [get("/api/states", text(`[${BIG}]`, { "Content-Type": "application/json" }))],
    "number and key formatting",
  ),
  c("list_entities", {}, [get("/api/states", res(401, "bad token"))], "401"),
  c(
    "list_entities",
    {},
    [get("/api/states", res(500, { message: "boom" }))],
    "500 with a JSON body",
  ),
  c("list_entities", {}, [get("/api/states", res(404, ""))], "404 with an empty body"),
  c("list_entities", {}, [get("/api/states", { not: "an array" })], "object instead of an array"),
  c(
    "list_entities",
    { domain: "light" },
    [get("/api/states", { not: "an array" })],
    "object instead of an array, filtered",
  ),
  c(
    "list_entities",
    {},
    [get("/api/states", text("[]", { "Content-Type": "text/plain" }))],
    "non-json content type",
  ),
  c("list_entities", {}, [], "no route"),
  c(
    "list_entities",
    {},
    [get("/api/states", text("[1,", { "Content-Type": "application/json" }))],
    "truncated json",
  ),
  c(
    "list_entities",
    {},
    [get("/api/states", text("", { "Content-Type": "application/json" }))],
    "empty json body",
  ),
  c(
    "list_entities",
    {},
    [get("/api/states", text("hello world", { "Content-Type": "application/json" }))],
    "invalid json (short)",
  ),
  c(
    "list_entities",
    {},
    [
      get(
        "/api/states",
        text("this is a longer text that is not json at all", {
          "Content-Type": "application/json",
        }),
      ),
    ],
    "invalid json (long)",
  ),
  c(
    "list_entities",
    {},
    [get("/api/states", text("﻿[]", { "Content-Type": "application/json; charset=utf-8" }))],
    "byte order mark",
  ),
  c("list_entities", {}, [get("/api/states", destroy())], "connection dropped"),
  c("list_entities", {}, [get("/api/states", truncate())], "body cut off"),
  c(
    "list_entities",
    {},
    [
      get("/api/states", res(302, "", { Location: "/api/states-moved" })),
      get("/api/states-moved", states),
    ],
    "redirect",
  ),
  c("list_entities", {}, [], "upstream refused", { side: "refused" }),
  c("list_entities", {}, [get("/api/states", hang())], "request timeout", { slow: true }),
  c("list_entities", {}, [get("/api/states", stall())], "body timeout", { slow: true }),

  c("get_entity", { entity_id: "light.kitchen" }, [get("/api/states/light.kitchen", states[0])]),
  c(
    "get_entity",
    { entity_id: "light.kitchen" },
    [get("/api/states/light.kitchen", text(BIG, { "Content-Type": "application/json" }))],
    "number and key formatting",
  ),
  c(
    "get_entity",
    { entity_id: "a b/c:d" },
    [get("/api/states/a%20b%2Fc%3Ad", { ok: true })],
    "id is url-encoded",
  ),
  c(
    "get_entity",
    { entity_id: "ä'()*!~-_." },
    [get("/api/states/%C3%A4'()*!~-_.", { ok: true })],
    "unreserved characters",
  ),
  c(
    "get_entity",
    { entity_id: "x?y#z" },
    [get("/api/states/x%3Fy%23z", { ok: true })],
    "query characters",
  ),
  c("get_entity", { entity_id: "../../x" }, [get("/api/states/..%2F..%2Fx", { ok: true })], "dots"),
  c("get_entity", { entity_id: "" }, [get("/api/states/", { ok: true })], "empty id"),
  c("get_entity", { entity_id: "x.y" }, [get("/api/states/x.y", res(401, "bad token"))], "401"),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [get("/api/states/x.y", res(404, { message: "Entity not found." }))],
    "404",
  ),
  c("get_entity", { entity_id: "x.y" }, [get("/api/states/x.y", res(204, undefined))], "204"),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [get("/api/states/x.y", text("plain", { "Content-Type": "text/plain" }))],
    "text response",
  ),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [get("/api/states/x.y", text('{"a":1}', { "Content-Type": "application/problem+json" }))],
    "problem+json is text",
  ),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [get("/api/states/x.y", text('{"a":1}', { "Content-Type": "Application/JSON" }))],
    "content type is case-sensitive",
  ),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [
      get(
        "/api/states/x.y",
        text('{"a":1}', { "Content-Type": "text/html; profile=application/json" }),
      ),
    ],
    "content type containing application/json",
  ),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [get("/api/states/x.y", text("null", { "Content-Type": "application/json" }))],
    "null body",
  ),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [get("/api/states/x.y", text('"a string"', { "Content-Type": "application/json" }))],
    "json string body",
  ),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [
      get(
        "/api/states/x.y",
        text("[1.0, 2.50, -0, 1e3, 1E21, 0.000001, 1e-7]", { "Content-Type": "application/json" }),
      ),
    ],
    "number forms",
  ),
  c(
    "get_entity",
    { entity_id: "x.y" },
    [
      get(
        "/api/states/x.y",
        text('{"a":1,"a":2,"b":"\\u00e9\\ud83d\\ude00\\u0001\\u007f\\u2028"}', {
          "Content-Type": "application/json",
        }),
      ),
    ],
    "duplicate keys and escapes",
  ),

  c("list_domains", {}, [get("/api/states", states)]),
  c(
    "list_domains",
    {},
    [
      get("/api/states", [
        { entity_id: "input_boolean.a" },
        { entity_id: "input_button.a" },
        { entity_id: "light.a" },
        { entity_id: "Light.b" },
        { entity_id: "binary_sensor.a" },
        { entity_id: "a1.x" },
        { entity_id: "a_1.x" },
        { entity_id: "ab.x" },
        { entity_id: "9.x" },
        { entity_id: "ä.x" },
        { entity_id: "z.x" },
        { entity_id: "light.c" },
      ]),
    ],
    "sort order",
  ),
  c("list_domains", {}, [get("/api/states", [])], "empty"),
  c("list_domains", {}, [get("/api/states", { x: 1 })], "not an array"),
  c("list_domains", {}, [get("/api/states", res(401, "bad token"))], "401"),
  c("list_domains", { ignored: true }, [get("/api/states", states)], "arguments are ignored"),
];
