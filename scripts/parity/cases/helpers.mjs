import { c, wsClose, wsError, wsHang, wsOptions, wsResult, wsTerminate, omitted } from "../lib.mjs";

const DOMAINS = [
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
];

const configs = {
  input_boolean: { name: "Vacation mode", icon: "mdi:beach", initial: false },
  input_number: { name: "Target", min: 5, max: 30, step: 0.5, mode: "box" },
  input_text: { name: "Note", min: 0, max: 100, pattern: "^a+$", mode: "password" },
  input_select: { name: "Mode", options: ["a", "b"], initial: "a" },
  input_datetime: { name: "Alarm", has_date: false, has_time: true, initial: "07:00:00" },
  input_button: { name: "Ring" },
  counter: { name: "Visitors", initial: 0, minimum: null, maximum: 10, step: 1, restore: true },
  timer: { name: "Oven", duration: "00:30:00", restore: false },
  schedule: {
    name: "Heating",
    monday: [{ from: "06:00:00", to: "08:00:00", data: { temp: 21 } }],
    sunday: [{ from: "08:00", to: "24:00:00" }],
  },
  zone: { name: "Work", latitude: 47.1, longitude: 8.2, radius: 250, passive: false },
  person: { name: "Orell", user_id: null, device_trackers: ["device_tracker.phone"] },
  tag: { tag_id: "04-AB-CD", name: "Keys", description: "front door", last_scanned: "2026-01-01" },
};

const idKey = (domain) => `${domain}_id`;

const cases = [
  ...DOMAINS.flatMap((domain) => [
    c(
      "list_helpers",
      { domain },
      [wsResult(`${domain}/list`, [{ id: "a", name: "A" }])],
      `list ${domain}`,
    ),
    c(
      "create_helper",
      { domain, config: configs[domain] },
      [wsResult(`${domain}/create`, { id: "x", ...configs[domain] })],
      `create ${domain}`,
    ),
    c(
      "update_helper",
      { domain, id: "abc", config: configs[domain] },
      [wsResult(`${domain}/update`, { id: "abc", ...configs[domain] })],
      `update ${domain}`,
    ),
    c(
      "delete_helper",
      { domain, id: "abc" },
      [wsResult(`${domain}/delete`, null)],
      `delete ${domain}`,
    ),
  ]),

  c(
    "list_helpers",
    { domain: "person" },
    [
      wsResult("person/list", {
        storage: [{ id: "orell", name: "Orell", device_trackers: ["device_tracker.phone"] }],
        config: [{ id: "guest", name: "Guest" }],
      }),
    ],
    "person storage and config split",
  ),
  c("list_helpers", { domain: "counter" }, [wsResult("counter/list", [])], "empty"),
  c("list_helpers", { domain: "counter" }, [wsResult("counter/list", null)], "null result"),
  c("list_helpers", { domain: "counter" }, [wsResult("counter/list", "text")], "string result"),
  c("list_helpers", { domain: "counter" }, [wsResult("counter/list", 0)], "number result"),
  c(
    "list_helpers",
    { domain: "counter" },
    [wsResult("counter/list", [{ 2: "b", 1: "a", z: 1.0, y: [1e21] }])],
    "result formatting",
  ),
  c(
    "list_helpers",
    { domain: "zone" },
    [wsError("zone/list", "unauthorized", "Unauthorized")],
    "error with code",
  ),
  c("list_helpers", { domain: "zone" }, [wsError("zone/list", undefined, "No code")], "error"),
  c("list_helpers", { domain: "zone" }, [], "unknown command"),
  c("list_helpers", { domain: "zone" }, [wsClose("zone/list")], "socket closed"),
  c("list_helpers", { domain: "zone" }, [wsTerminate("zone/list")], "socket terminated"),
  c("list_helpers", { domain: "zone" }, [wsHang("zone/list")], "websocket timeout", {
    slow: true,
  }),
  c("list_helpers", { domain: "zone" }, [wsOptions({ auth: "invalid" })], "authentication failure"),
  c("list_helpers", { domain: "zone" }, [], "connection refused", { side: "refused" }),

  c(
    "create_helper",
    { domain: "counter", config: { id: "old", type: "evil/command", name: "Visitors" } },
    [wsResult("counter/create", {})],
    "id and type are dropped",
  ),
  c(
    "create_helper",
    { domain: "counter", config: { name: "Visitors", id: "old", type: "evil/command", step: 2 } },
    [wsResult("counter/create", {})],
    "id and type in the middle",
  ),
  c(
    "create_helper",
    { domain: "input_boolean", config: {} },
    [wsResult("input_boolean/create", {})],
    "empty config",
  ),
  c(
    "create_helper",
    { domain: "input_boolean", config: { id: 5, type: null } },
    [wsResult("input_boolean/create", {})],
    "only dropped keys",
  ),
  c(
    "create_helper",
    { domain: "tag", config: { name: "Generated id" } },
    [wsResult("tag/create", {})],
    "tag_id generated",
    { normalize: /[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}/g },
  ),
  c(
    "create_helper",
    { domain: "tag", config: { tag_id: null, name: "Null id" } },
    [wsResult("tag/create", {})],
    "tag_id null is kept",
  ),
  c(
    "create_helper",
    { domain: "tag", config: { tag_id: "", name: "Empty id" } },
    [wsResult("tag/create", {})],
    "empty tag_id is kept",
  ),
  c(
    "create_helper",
    { domain: "zone", config: { name: "Work", tag_id: "x" } },
    [wsResult("zone/create", {})],
    "tag_id on another domain",
  ),
  c(
    "create_helper",
    { domain: "zone", config: { name: "Work" } },
    [wsResult("zone/create", {})],
    "no tag_id added to other domains",
  ),
  c(
    "create_helper",
    {
      domain: "input_select",
      config: {
        b: 1.0,
        a: [1, 2.5, null],
        2: "two",
        1: "one",
        n: { deep: true },
        e: 1e-7,
        big: 12345678901234567890,
        s: 'ünï\n"q"\u0001😀',
      },
    },
    [wsResult("input_select/create", {})],
    "config formatting",
  ),
  c(
    "create_helper",
    { domain: "input_text", config: { name: "x" } },
    [wsResult("input_text/create", null)],
    "null result",
  ),
  c(
    "create_helper",
    { domain: "input_text", config: { name: "x" } },
    [
      wsError(
        "input_text/create",
        "invalid_format",
        "expected str for dictionary value @ data['name']",
      ),
    ],
    "error with code",
  ),
  c(
    "create_helper",
    { domain: "input_text", config: { name: "x" } },
    [wsError("input_text/create", undefined, "No code")],
    "error",
  ),
  c("create_helper", { domain: "input_text", config: {} }, [], "unknown command"),
  c(
    "create_helper",
    { domain: "input_text", config: {} },
    [wsClose("input_text/create")],
    "socket closed",
  ),
  c(
    "create_helper",
    { domain: "input_text", config: {} },
    [wsHang("input_text/create")],
    "websocket timeout",
    { slow: true },
  ),
  c("create_helper", { domain: "input_text", config: {} }, [], "connection refused", {
    side: "refused",
  }),

  ...["input_select", "counter"].map((domain) =>
    c(
      "update_helper",
      {
        domain,
        id: "mode",
        config: {
          id: "mode",
          type: "evil/command",
          [idKey(domain)]: "other",
          name: "Mode",
          options: ["a", "b"],
        },
      },
      [wsResult(`${domain}/update`, {})],
      `${domain}: the config cannot redirect the id`,
    ),
  ),
  c(
    "update_helper",
    { domain: "zone", id: "work", config: { radius: 250 } },
    [wsResult("zone/update", {})],
    "partial zone",
  ),
  c(
    "update_helper",
    { domain: "zone", id: "work", config: { zone_id: "first", name: "x" } },
    [wsResult("zone/update", {})],
    "id key keeps its position",
  ),
  c(
    "update_helper",
    {
      domain: "person",
      id: "orell",
      config: { name: "Orell", device_trackers: ["device_tracker.phone"], user_id: null },
    },
    [wsResult("person/update", {})],
    "person with device_trackers",
  ),
  c(
    "update_helper",
    { domain: "tag", id: "t1", config: {} },
    [wsResult("tag/update", {})],
    "empty config adds no tag_id",
  ),
  c(
    "update_helper",
    { domain: "tag", id: "", config: { 2: 2, 1: 1 } },
    [wsResult("tag/update", null)],
    "empty id and integer keys",
  ),
  c(
    "update_helper",
    { domain: "counter", id: 'ünï "q"\n😀', config: { name: "x" } },
    [wsResult("counter/update", {})],
    "special characters",
  ),
  c(
    "update_helper",
    { domain: "counter", id: "nope", config: { name: "x" } },
    [wsError("counter/update", "not_found", "Unable to find counter_id nope")],
    "error with code",
  ),
  c("update_helper", { domain: "counter", id: "a", config: {} }, [], "unknown command"),
  c(
    "update_helper",
    { domain: "counter", id: "a", config: {} },
    [wsClose("counter/update")],
    "socket closed",
  ),
  c(
    "update_helper",
    { domain: "counter", id: "a", config: {} },
    [wsHang("counter/update")],
    "websocket timeout",
    { slow: true },
  ),
  c("update_helper", { domain: "counter", id: "a", config: {} }, [], "connection refused", {
    side: "refused",
  }),

  c(
    "delete_helper",
    { domain: "counter", id: "nope" },
    [wsError("counter/delete", "not_found", "Unable to find counter_id nope")],
    "error with code",
  ),
  c(
    "delete_helper",
    { domain: "counter", id: "nope" },
    [wsError("counter/delete", undefined, "No code")],
    "error",
  ),
  c(
    "delete_helper",
    { domain: "counter", id: "ünï" },
    [wsResult("counter/delete", { ignored: true })],
    "result is ignored",
  ),
  c("delete_helper", { domain: "counter", id: "" }, [wsResult("counter/delete", null)], "empty id"),
  c("delete_helper", { domain: "counter", id: "a" }, [], "unknown command"),
  c("delete_helper", { domain: "counter", id: "a" }, [wsClose("counter/delete")], "socket closed"),
  c(
    "delete_helper",
    { domain: "counter", id: "a" },
    [wsHang("counter/delete")],
    "websocket timeout",
    { slow: true },
  ),
  c("delete_helper", { domain: "counter", id: "a" }, [], "connection refused", {
    side: "refused",
  }),
];

export default [...cases, ...omitted(cases)];
