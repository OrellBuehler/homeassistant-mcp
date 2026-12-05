import { c, get, hang, res, text } from "../lib.mjs";

const services = [
  {
    domain: "light",
    services: {
      turn_on: { name: "Turn on", fields: { brightness: { example: 255 } } },
      turn_off: {},
      toggle: {},
    },
  },
  { domain: "automation", services: { reload: {}, trigger: {} } },
  { domain: "notify", services: { 2: {}, 1: {}, mobile_app_phone: {}, notify: {} } },
  { domain: "Notify", services: {} },
  { domain: "input_boolean", services: { turn_on: {} } },
  { domain: "input_button", services: { press: {} } },
  { domain: "homeassistant", services: null },
  { domain: "empty" },
];

export default [
  c("list_services", {}, [get("/api/services", services)], "compact map"),
  c("list_services", { domain: "automation" }, [get("/api/services", services)], "one domain"),
  c(
    "list_services",
    { domain: "light" },
    [get("/api/services", services)],
    "full detail with nested numbers",
  ),
  c(
    "list_services",
    { domain: "notify" },
    [get("/api/services", services)],
    "integer-like service names",
  ),
  c("list_services", { domain: "nope" }, [get("/api/services", services)], "unknown domain"),
  c(
    "list_services",
    { domain: "Light" },
    [get("/api/services", services)],
    "domain is case-sensitive",
  ),
  c(
    "list_services",
    { domain: "" },
    [get("/api/services", services)],
    "empty domain gives the map",
  ),
  c(
    "list_services",
    { domain: "empty" },
    [get("/api/services", services)],
    "domain without services",
  ),
  c("list_services", {}, [get("/api/services", [])], "empty"),
  c("list_services", {}, [get("/api/services", { not: "an array" })], "object instead of an array"),
  c(
    "list_services",
    { domain: "x" },
    [get("/api/services", { not: "an array" })],
    "object instead of an array, with domain",
  ),
  c("list_services", {}, [get("/api/services", res(401, "bad token"))], "401"),
  c(
    "list_services",
    {},
    [get("/api/services", text("[]", { "Content-Type": "text/plain" }))],
    "text response",
  ),
  c("list_services", {}, [], "no route"),
  c("list_events", {}, [
    get("/api/events", [
      { event: "state_changed", listener_count: 5 },
      { event: "x", listener_count: 1.0 },
    ]),
  ]),
  c("list_events", {}, [get("/api/events", [])], "empty"),
  c("list_events", {}, [get("/api/events", res(500, "boom"))], "500"),
  c("list_events", { x: 1 }, [get("/api/events", { a: 1 })], "arguments are ignored"),
  c("list_events", {}, [get("/api/events", hang())], "request timeout", { slow: true }),
];
