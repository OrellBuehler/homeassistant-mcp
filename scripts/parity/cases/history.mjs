import { c, destroy, get, hang, res, stall, text, truncate } from "../lib.mjs";

const history = [
  [
    { entity_id: "light.kitchen", state: "on", attributes: { brightness: 255 } },
    { entity_id: "light.kitchen", state: "off", attributes: { brightness: 0 } },
  ],
];
const logbook = [
  { when: "2026-06-01T08:00:00+00:00", name: "Kitchen", state: "on", entity_id: "light.kitchen" },
  { when: "2026-06-01T09:00:00+00:00", name: "Automation", message: "triggered" },
];
const period = /^\/api\/history\/period/;
const book = /^\/api\/logbook/;

export default [
  c("get_history", { entity_id: "light.kitchen" }, [get(period, history)], "entity only"),
  c(
    "get_history",
    { entity_id: "light.kitchen,sensor.temp" },
    [get(period, history)],
    "comma-separated entities",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", start: "2026-06-01T00:00:00" },
    [get(period, history)],
    "start is part of the path",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", start: "2026-06-01T00:00:00+02:00", end: "2026-06-02T00:00:00" },
    [get(period, history)],
    "start with offset and end",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", start: "" },
    [get(period, history)],
    "empty start is ignored",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", end: "" },
    [get(period, history)],
    "empty end is still sent",
  ),
  c("get_history", { entity_id: "" }, [get(period, history)], "empty entity_id"),
  c(
    "get_history",
    { entity_id: "light.kitchen", minimal_response: true },
    [get(period, history)],
    "minimal_response",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", minimal_response: false },
    [get(period, history)],
    "minimal_response false is not sent",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", significant_changes_only: true },
    [get(period, history)],
    "significant_changes_only",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", significant_changes_only: false, no_attributes: false },
    [get(period, history)],
    "false flags are not sent",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", no_attributes: true },
    [get(period, history)],
    "no_attributes",
  ),
  c(
    "get_history",
    {
      entity_id: "light.kitchen",
      start: "2026-06-01",
      end: "2026-06-03",
      minimal_response: true,
      significant_changes_only: true,
      no_attributes: true,
    },
    [get(period, history)],
    "everything",
  ),
  c(
    "get_history",
    { entity_id: "a b&c=d,ü😀", start: "x y/z?w#v&ä😀", end: "e&f=g h+i" },
    [get(period, history)],
    "special characters are encoded",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen", extra: "ignored" },
    [get(period, history)],
    "unknown keys are stripped",
  ),
  c("get_history", { entity_id: "light.kitchen" }, [get(period, [])], "empty history"),
  c(
    "get_history",
    { entity_id: "light.kitchen" },
    [get(period, { not: "an array", n: 1.0 })],
    "object response",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen" },
    [get(period, text("plain text", { "Content-Type": "text/plain" }))],
    "text response",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen" },
    [get(period, text("[1,", { "Content-Type": "application/json" }))],
    "truncated json",
  ),
  c(
    "get_history",
    { entity_id: "light.kitchen" },
    [get(period, text("", { "Content-Type": "application/json" }))],
    "empty json body",
  ),
  c("get_history", { entity_id: "light.kitchen" }, [get(period, res(204, undefined))], "204"),
  c("get_history", { entity_id: "light.kitchen" }, [get(period, res(401, "bad token"))], "401"),
  c(
    "get_history",
    { entity_id: "light.kitchen" },
    [get(period, res(500, { message: "boom" }))],
    "500 with a JSON body",
  ),
  c("get_history", { entity_id: "light.kitchen" }, [get(period, res(404, ""))], "404 empty body"),
  c("get_history", { entity_id: "light.kitchen" }, [], "no route"),
  c("get_history", { entity_id: "light.kitchen" }, [get(period, destroy())], "connection dropped"),
  c("get_history", { entity_id: "light.kitchen" }, [get(period, truncate())], "truncated body"),
  c("get_history", { entity_id: "light.kitchen" }, [get(period, hang())], "request timeout", {
    slow: true,
  }),
  c("get_history", { entity_id: "light.kitchen" }, [get(period, stall())], "body timeout", {
    slow: true,
  }),
  c("get_history", { entity_id: "light.kitchen" }, [], "connection refused", { side: "refused" }),
  c("get_history", {}, [], "missing entity_id"),
  c("get_history", { entity_id: "x", minimal_response: "yes" }, [], "string flag"),

  c("get_logbook", {}, [get(book, logbook)], "no arguments"),
  c("get_logbook", { entity_id: "light.kitchen" }, [get(book, logbook)], "entity"),
  c(
    "get_logbook",
    { start: "2026-06-01T00:00:00" },
    [get(book, logbook)],
    "start is part of the path",
  ),
  c(
    "get_logbook",
    { entity_id: "light.kitchen", start: "2026-06-01T00:00:00+02:00", end: "2026-06-02" },
    [get(book, logbook)],
    "entity, start and end",
  ),
  c("get_logbook", { end: "2026-06-02T00:00:00" }, [get(book, logbook)], "end only"),
  c("get_logbook", { start: "", end: "", entity_id: "" }, [get(book, logbook)], "empty strings"),
  c(
    "get_logbook",
    { entity_id: "a b&c=d,ü😀", start: "x y/z?w#v&ä😀", end: "e&f=g h+i" },
    [get(book, logbook)],
    "special characters are encoded",
  ),
  c("get_logbook", { extra: 1 }, [get(book, [])], "empty logbook, unknown key"),
  c("get_logbook", {}, [get(book, { not: "an array" })], "object response"),
  c(
    "get_logbook",
    {},
    [get(book, text("<html>", { "Content-Type": "text/html" }))],
    "html response",
  ),
  c("get_logbook", {}, [get(book, res(204, undefined))], "204"),
  c("get_logbook", {}, [get(book, res(400, "bad time"))], "400"),
  c("get_logbook", {}, [get(book, res(500, { message: "boom" }))], "500 with a JSON body"),
  c("get_logbook", {}, [], "no route"),
  c("get_logbook", {}, [get(book, destroy())], "connection dropped"),
  c("get_logbook", {}, [get(book, hang())], "request timeout", { slow: true }),
  c("get_logbook", {}, [], "connection refused", { side: "refused" }),
  c("get_logbook", { entity_id: 5 }, [], "numeric entity_id"),
];
