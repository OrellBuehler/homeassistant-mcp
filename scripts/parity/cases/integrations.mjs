import {
  c,
  del,
  destroy,
  get,
  hang,
  post,
  res,
  text,
  wsClose,
  wsError,
  wsHang,
  wsOptions,
  wsResult,
  wsTerminate,
  omitted,
} from "../lib.mjs";

const ENTRY = {
  created_at: 1700000000,
  entry_id: "e1",
  domain: "hue",
  modified_at: 1700000100,
  title: "Hue Bridge",
  source: "zeroconf",
  state: "loaded",
  supports_options: true,
  supports_remove_device: true,
  supports_unload: true,
  supports_reconfigure: false,
  supported_subentry_types: {},
  pref_disable_new_entities: false,
  pref_disable_polling: false,
  disabled_by: null,
  reason: null,
  error_reason_translation_domain: null,
  error_reason_translation_key: null,
  error_reason_translation_placeholders: null,
  num_subentries: 0,
};

const BROKEN = {
  ...ENTRY,
  entry_id: "e2",
  domain: "openai_conversation",
  title: "OpenAI",
  source: "user",
  state: "setup_error",
  reason: "Invalid API key",
  error_reason_translation_domain: "openai_conversation",
  error_reason_translation_key: "invalid_auth",
  error_reason_translation_placeholders: { host: "api.openai.com" },
  supported_subentry_types: { conversation: { supports_reconfigure: true } },
  num_subentries: 2,
};

const entries = [
  ENTRY,
  BROKEN,
  { entry_id: "e3", domain: "min" },
  { entry_id: "e4", domain: "off", state: "not_loaded", disabled_by: "user", title: "" },
  {
    entry_id: "e5",
    domain: "odd",
    supported_subentry_types: "ab",
    error_reason_translation_key: "k",
  },
  { entry_id: "e6", domain: "odd", supported_subentry_types: [1], error_reason_translation_key: 5 },
  { entry_id: "e7", domain: "odd", supported_subentry_types: 5, error_reason_translation_key: "" },
  {
    entry_id: "e8",
    domain: "odd",
    supported_subentry_types: [],
    error_reason_translation_key: false,
  },
  {
    entry_id: "e9",
    domain: "odd",
    supported_subentry_types: true,
    error_reason_translation_key: {},
  },
  {
    entry_id: "e10",
    domain: "odd",
    supported_subentry_types: "",
    num_subentries: 0,
    supports_options: 0,
    reason: "",
  },
  { entry_id: "e11", domain: "odd", supports_unload: null, pref_disable_polling: 0, title: null },
  { domain: "no id", state: "loaded" },
  { entry_id: { n: 1 }, domain: ["x"], 2: "two", 1: "one" },
];

const GET = "config_entries/get";
const ws = (type, result) => wsResult(type, result);

const entryFailures = (tool, args, route, method) => [
  c(tool, args, [method(route, res(400, { message: "bad" }))], "400"),
  c(tool, args, [method(route, res(401, "401: Unauthorized"))], "401"),
  c(tool, args, [method(route, res(403, { message: "Entry cannot be reloaded" }))], "403"),
  c(tool, args, [method(route, res(404, { message: "Invalid entry specified" }))], "404"),
  c(tool, args, [method(route, res(500, ""))], "500 without a body"),
  c(tool, args, [], "no route"),
  c(tool, args, [method(route, destroy())], "connection dropped"),
  c(tool, args, [method(route, hang())], "request timeout", { slow: true }),
  c(tool, args, [], "connection refused", { side: "refused" }),
];

const wsFailures = (tool, args, type) => [
  c(tool, args, [wsError(type, "not_found", "Config entry not found")], "error with code"),
  c(tool, args, [wsError(type, undefined, "No code")], "error without code"),
  c(tool, args, [], "unknown command"),
  c(tool, args, [wsClose(type)], "socket closed"),
  c(tool, args, [wsTerminate(type)], "socket terminated"),
  c(tool, args, [wsHang(type)], "websocket timeout", { slow: true }),
  c(tool, args, [wsOptions({ auth: "invalid" })], "authentication failure"),
  c(tool, args, [], "connection refused", { side: "refused" }),
];

const oddResults = (tool, args, type) => [
  c(tool, args, [ws(type, { not: "an array" })], "object result"),
  c(tool, args, [ws(type, "text")], "string result"),
  c(tool, args, [ws(type, 5)], "number result"),
  c(tool, args, [ws(type, true)], "boolean result"),
  c(tool, args, [ws(type, null)], "null result"),
  c(tool, args, [ws(type, [])], "empty"),
  c(tool, args, [ws(type, [null])], "null entry"),
  c(tool, args, [ws(type, ["text", 5, true, [1]])], "primitive entries"),
  c(tool, args, [ws(type, [{}])], "empty object entry"),
];

const FLOW = "/api/config/config_entries/flow";
const OPTIONS = "/api/config/config_entries/options/flow";
const SUBENTRY = "/api/config/config_entries/subentries/flow";
const step = {
  type: "form",
  flow_id: "f9",
  handler: "met",
  step_id: "user",
  data_schema: [{ name: "latitude", type: "float", required: true }],
  errors: null,
};

const manifests = [
  {
    domain: "hue",
    name: "Philips Hue",
    integration_type: "hub",
    config_flow: true,
    iot_class: "local_push",
    documentation: "https://www.home-assistant.io/integrations/hue",
    requirements: ["aiohue==4.7.0"],
    codeowners: ["@balloob"],
    is_built_in: true,
  },
  { domain: "sun", name: "Sun", is_built_in: true },
  {
    domain: "hacs",
    name: "HACS",
    integration_type: "service",
    config_flow: true,
    version: "2.0.5",
    is_built_in: false,
  },
  { domain: "nulls", name: null, integration_type: null, config_flow: null, is_built_in: null },
  { domain: "falsy", integration_type: "", config_flow: 0, is_built_in: 0, version: "" },
  { name: "no domain" },
  { domain: "str", is_built_in: "false" },
];

const stored = [
  {
    id: "google.abc",
    domain: "google",
    client_id: "abc",
    client_secret: "s3cret-one",
    name: "Calendar",
  },
  {
    id: "spotify.def",
    domain: "spotify",
    client_id: "def",
    client_secret: "s3cret-two",
    auth_domain: "x",
  },
  { domain: "no id" },
  { id: null, domain: null, client_id: null, auth_domain: null, name: null },
];

const cases = [
  c("list_config_entries", {}, [ws(GET, [ENTRY, BROKEN])], "default"),
  c("list_config_entries", {}, [ws(GET, entries)], "odd entries"),
  c("list_config_entries", { state: "setup_error" }, [ws(GET, entries)], "state filter"),
  c("list_config_entries", { state: "loaded" }, [ws(GET, entries)], "state filter loaded"),
  c("list_config_entries", { state: "nope" }, [ws(GET, entries)], "state matches nothing"),
  c("list_config_entries", { state: "" }, [ws(GET, entries)], "empty state is no filter"),
  c(
    "list_config_entries",
    { domain: "hue", type_filter: ["hub", "device"], state: "setup_error" },
    [ws(GET, [ENTRY, BROKEN])],
    "all filters",
  ),
  c("list_config_entries", { domain: "hue" }, [ws(GET, [ENTRY])], "domain filter"),
  c("list_config_entries", { domain: "" }, [ws(GET, [ENTRY])], "empty domain is not sent"),
  c("list_config_entries", { type_filter: [] }, [ws(GET, [])], "empty type filter is not sent"),
  c(
    "list_config_entries",
    {
      type_filter: [
        "device",
        "entity",
        "hardware",
        "helper",
        "hub",
        "service",
        "system",
        "virtual",
      ],
    },
    [ws(GET, [ENTRY])],
    "every type",
  ),
  c("list_config_entries", { type_filter: ["helper"] }, [ws(GET, [])], "helpers"),
  ...oddResults("list_config_entries", {}, GET),
  ...oddResults("list_config_entries", { state: "loaded" }, GET).map((x) => ({
    ...x,
    label: `${x.label}, state filter`,
  })),
  c("list_config_entries", {}, [ws(GET, [ENTRY, null])], "null entry after a valid one"),
  c(
    "list_config_entries",
    { state: "loaded" },
    [ws(GET, [ENTRY, null])],
    "null entry with a state filter",
  ),
  c(
    "list_config_entries",
    { state: "loaded" },
    [ws(GET, ["text", 5, { state: "loaded", entry_id: "x" }])],
    "primitive entries with a state filter",
  ),
  ...wsFailures("list_config_entries", {}, GET),

  c("get_config_entry", { entry_id: "e1" }, [
    ws("config_entries/get_single", { config_entry: ENTRY }),
  ]),
  c("get_config_entry", { entry_id: "" }, [ws("config_entries/get_single", null)], "empty id"),
  c(
    "get_config_entry",
    { entry_id: "x" },
    [ws("config_entries/get_single", "text")],
    "string result",
  ),
  ...wsFailures("get_config_entry", { entry_id: "nope" }, "config_entries/get_single"),

  c(
    "list_config_subentries",
    { entry_id: "e2" },
    [
      ws("config_entries/subentries/list", [
        { subentry_id: "s1", subentry_type: "conversation", title: "Assistant", unique_id: null },
        { subentry_id: "s2", subentry_type: "ai_task" },
        { subentry_id: "s3", title: "", unique_id: "u" },
        { title: "no id" },
        { subentry_id: null, subentry_type: null },
      ]),
    ],
    "trimmed list",
  ),
  ...oddResults("list_config_subentries", { entry_id: "e2" }, "config_entries/subentries/list"),
  ...wsFailures("list_config_subentries", { entry_id: "e2" }, "config_entries/subentries/list"),

  c(
    "update_config_entry",
    { entry_id: "e1", title: "Renamed", pref_disable_polling: false },
    [ws("config_entries/update", { config_entry: ENTRY, require_restart: false })],
    "title and false flag",
  ),
  c(
    "update_config_entry",
    { entry_id: "e1", pref_disable_new_entities: true },
    [ws("config_entries/update", { config_entry: ENTRY, require_restart: false })],
    "new entities flag",
  ),
  c(
    "update_config_entry",
    { entry_id: "e1", title: "", pref_disable_new_entities: false, pref_disable_polling: true },
    [ws("config_entries/update", null)],
    "all fields, empty title",
  ),
  c(
    "update_config_entry",
    { entry_id: "e1", title: "T" },
    [ws("config_entries/update", {})],
    "title",
  ),
  c(
    "update_config_entry",
    { entry_id: "e1" },
    [ws("config_entries/update", {})],
    "nothing to update",
  ),
  ...wsFailures("update_config_entry", { entry_id: "e1", title: "T" }, "config_entries/update"),

  ...[true, false].map((enabled) =>
    c(
      "set_config_entry_enabled",
      { entry_id: "e1", enabled },
      [ws("config_entries/disable", { require_restart: !enabled })],
      `enabled ${enabled}`,
    ),
  ),
  ...[
    ["false", { require_restart: false }],
    ["missing", {}],
    ["null", null],
    ["string", "true"],
    ["number", 1],
    ["truthy string", { require_restart: "yes" }],
    ["array", [true]],
    ["boolean result", true],
  ].map(([label, result]) =>
    c(
      "set_config_entry_enabled",
      { entry_id: "e1", enabled: true },
      [ws("config_entries/disable", result)],
      `require_restart ${label}`,
    ),
  ),
  ...wsFailures(
    "set_config_entry_enabled",
    { entry_id: "e1", enabled: true },
    "config_entries/disable",
  ),

  c(
    "reload_config_entry",
    { entry_id: "e1" },
    [post("/api/config/config_entries/entry/e1/reload", { require_restart: false })],
    "reloaded",
  ),
  c(
    "reload_config_entry",
    { entry_id: "01 ABC/x" },
    [post("/api/config/config_entries/entry/01%20ABC%2Fx/reload", { require_restart: true })],
    "encoded id",
  ),
  c(
    "reload_config_entry",
    { entry_id: "ünï?#" },
    [post(/^\/api\/config\/config_entries\/entry\//, {})],
    "unicode id",
  ),
  ...[
    ["204", res(204, undefined)],
    ["text", "ok"],
    ["null", null],
    ["number", 5],
    ["string flag", { require_restart: "true" }],
    ["list", [{ require_restart: true }]],
    ["html", text("<html></html>", { "Content-Type": "text/html" })],
    ["empty text", ""],
    ["broken json", text("{broken", { "Content-Type": "application/json" })],
  ].map(([label, response]) =>
    c(
      "reload_config_entry",
      { entry_id: "e1" },
      [post("/api/config/config_entries/entry/e1/reload", response)],
      label,
    ),
  ),
  c(
    "reload_config_entry",
    { entry_id: "e1" },
    [get("/api/config/config_entries/entry/e1/reload", {})],
    "wrong method gets 404",
  ),
  ...entryFailures(
    "reload_config_entry",
    { entry_id: "e1" },
    "/api/config/config_entries/entry/e1/reload",
    post,
  ),

  c(
    "delete_config_entry",
    { entry_id: "e1" },
    [del("/api/config/config_entries/entry/e1", { require_restart: true })],
    "restart needed",
  ),
  c(
    "delete_config_entry",
    { entry_id: "a b/c" },
    [del("/api/config/config_entries/entry/a%20b%2Fc", { require_restart: false })],
    "encoded id",
  ),
  ...[
    ["204", res(204, undefined)],
    ["text", "ok"],
    ["null", null],
    ["missing flag", {}],
    ["string flag", { require_restart: "true" }],
  ].map(([label, response]) =>
    c(
      "delete_config_entry",
      { entry_id: "e1" },
      [del("/api/config/config_entries/entry/e1", response)],
      label,
    ),
  ),
  ...entryFailures(
    "delete_config_entry",
    { entry_id: "e1" },
    "/api/config/config_entries/entry/e1",
    del,
  ),

  c(
    "ignore_config_flow",
    { flow_id: "f1", title: "Kitchen Plug" },
    [ws("config_entries/ignore_flow", null)],
    "ignored",
  ),
  c(
    "ignore_config_flow",
    { flow_id: "", title: "" },
    [ws("config_entries/ignore_flow", { ignored: "result is not used" })],
    "empty strings",
  ),
  c(
    "ignore_config_flow",
    { flow_id: "f1", title: 'ünï "q"\n😀' },
    [ws("config_entries/ignore_flow", null)],
    "special characters",
  ),
  ...wsFailures("ignore_config_flow", { flow_id: "f1", title: "x" }, "config_entries/ignore_flow"),

  c(
    "rename_config_subentry",
    { entry_id: "e2", subentry_id: "s1", title: "Kitchen assistant" },
    [ws("config_entries/subentries/update", null)],
    "renamed",
  ),
  c(
    "rename_config_subentry",
    { entry_id: "", subentry_id: "", title: "" },
    [ws("config_entries/subentries/update", { x: 1 })],
    "empty strings",
  ),
  ...wsFailures(
    "rename_config_subentry",
    { entry_id: "e2", subentry_id: "s1", title: "x" },
    "config_entries/subentries/update",
  ),

  c(
    "delete_config_subentry",
    { entry_id: "e2", subentry_id: "s1" },
    [ws("config_entries/subentries/delete", null)],
    "deleted",
  ),
  ...wsFailures(
    "delete_config_subentry",
    { entry_id: "e2", subentry_id: "s1" },
    "config_entries/subentries/delete",
  ),

  c(
    "list_config_flow_handlers",
    {},
    [get("/api/config/config_entries/flow_handlers", ["zha", "hue", "abode"])],
    "sorted",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [
      get("/api/config/config_entries/flow_handlers", [
        "zha",
        "Zed",
        "hue_ble",
        "Hue",
        "ä",
        "z",
        "_x",
        "10",
        "9",
        "",
        "a b",
      ]),
    ],
    "sorted by code unit",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [
      get("/api/config/config_entries/flow_handlers", [
        "😀",
        "～",
        "a",
        "ab",
        "a_b",
        "A",
        "ｚ",
        "",
      ]),
    ],
    "sorted by utf-16 unit",
  ),
  c(
    "list_config_flow_handlers",
    { search: "HUE" },
    [
      get("/api/config/config_entries/flow_handlers", [
        "hue",
        "philips_js",
        "hue_ble",
        "zha",
        "HUE_X",
      ]),
    ],
    "case-insensitive search",
  ),
  c(
    "list_config_flow_handlers",
    { search: "" },
    [get("/api/config/config_entries/flow_handlers", ["b", "a"])],
    "empty search",
  ),
  c(
    "list_config_flow_handlers",
    { search: "İ" },
    [get("/api/config/config_entries/flow_handlers", ["i̇x", "İ", "i"])],
    "unicode search",
  ),
  c(
    "list_config_flow_handlers",
    { search: "zzz" },
    [get("/api/config/config_entries/flow_handlers", ["a"])],
    "search matches nothing",
  ),
  c(
    "list_config_flow_handlers",
    { helpers_only: true },
    [get("/api/config/config_entries/flow_handlers", ["template", "group"])],
    "helpers only",
  ),
  c(
    "list_config_flow_handlers",
    { helpers_only: false },
    [get("/api/config/config_entries/flow_handlers", ["template", "group"])],
    "helpers_only false",
  ),
  c(
    "list_config_flow_handlers",
    { helpers_only: true, search: "T" },
    [get("/api/config/config_entries/flow_handlers", ["template", "group", "utility_meter"])],
    "helpers only and search",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [get("/api/config/config_entries/flow_handlers", [])],
    "empty",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [
      get("/api/config/config_entries/flow_handlers", [
        "b",
        10,
        9,
        null,
        true,
        [1, 2],
        { a: 1 },
        "a",
      ]),
    ],
    "mixed entries sorted as text",
  ),
  c(
    "list_config_flow_handlers",
    { search: "a" },
    [get("/api/config/config_entries/flow_handlers", ["b", "a"])],
    "search",
  ),
  c(
    "list_config_flow_handlers",
    { search: "a" },
    [get("/api/config/config_entries/flow_handlers", ["a", 5])],
    "number entry with a search",
  ),
  c(
    "list_config_flow_handlers",
    { search: "a" },
    [get("/api/config/config_entries/flow_handlers", ["a", null])],
    "null entry with a search",
  ),
  c(
    "list_config_flow_handlers",
    { search: "a" },
    [get("/api/config/config_entries/flow_handlers", ["a", { x: 1 }])],
    "object entry with a search",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [get("/api/config/config_entries/flow_handlers", { not: "an array" })],
    "object response",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [get("/api/config/config_entries/flow_handlers", "text")],
    "string response",
  ),
  c(
    "list_config_flow_handlers",
    { search: "b" },
    [
      get(
        "/api/config/config_entries/flow_handlers",
        text("abc", { "Content-Type": "text/plain" }),
      ),
    ],
    "text response is spread into characters",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [get("/api/config/config_entries/flow_handlers", null)],
    "null",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [get("/api/config/config_entries/flow_handlers", 5)],
    "number",
  ),
  c(
    "list_config_flow_handlers",
    {},
    [get("/api/config/config_entries/flow_handlers", res(204, undefined))],
    "204",
  ),
  ...entryFailures(
    "list_config_flow_handlers",
    {},
    "/api/config/config_entries/flow_handlers",
    get,
  ),

  c(
    "list_config_flows_in_progress",
    {},
    [
      ws("config_entries/flow/progress", [
        {
          flow_id: "f1",
          handler: "hue",
          step_id: "confirm",
          context: {
            source: "zeroconf",
            unique_id: "abc",
            title_placeholders: { name: "Hue Bridge" },
            discovery_key: { domain: "zeroconf" },
          },
        },
        {
          flow_id: "f2",
          handler: "openai_conversation",
          context: { source: "reauth", entry_id: "e2" },
        },
        { flow_id: "f3" },
        { flow_id: "f4", context: null, step_id: null },
        { flow_id: "f5", context: "text" },
        { flow_id: "f6", context: 5 },
        { flow_id: "f7", context: [] },
        { handler: ["a", "b"], context: { source: null, unique_id: 0, entry_id: "" } },
        { flow_id: null, handler: null },
      ]),
    ],
    "flattened context",
  ),
  ...oddResults("list_config_flows_in_progress", {}, "config_entries/flow/progress"),
  ...wsFailures("list_config_flows_in_progress", {}, "config_entries/flow/progress"),

  c("start_config_flow", { handler: "met" }, [post(FLOW, step)], "handler only"),
  c("start_config_flow", { handler: "hue", entry_id: "e1" }, [post(FLOW, step)], "reconfigure"),
  c("start_config_flow", { handler: "hue", entry_id: "" }, [post(FLOW, step)], "empty entry id"),
  c("start_config_flow", { handler: "" }, [post(FLOW, step)], "empty handler"),
  c(
    "start_config_flow",
    { handler: "met" },
    [post(FLOW, { type: "abort", reason: "already_configured" })],
    "abort step",
  ),
  c("start_config_flow", { handler: "met" }, [post(FLOW, res(204, undefined))], "204"),
  c("start_config_flow", { handler: "met" }, [post(FLOW, "text")], "text response"),
  c(
    "start_config_flow",
    { handler: "nope" },
    [post(FLOW, res(404, { message: "Invalid handler specified" }))],
    "unknown handler",
  ),
  c(
    "start_config_flow",
    { handler: "met" },
    [post(FLOW, res(500, "Internal Server Error"))],
    "500",
  ),
  c("start_config_flow", { handler: "met" }, [], "no route"),
  c("start_config_flow", { handler: "met" }, [post(FLOW, destroy())], "connection dropped"),
  c("start_config_flow", { handler: "met" }, [post(FLOW, hang())], "request timeout", {
    slow: true,
  }),
  c("start_config_flow", { handler: "met" }, [], "connection refused", { side: "refused" }),

  c("start_options_flow", { entry_id: "e1" }, [post(OPTIONS, { type: "form", flow_id: "o1" })]),
  c("start_options_flow", { entry_id: "" }, [post(OPTIONS, step)], "empty id"),
  c(
    "start_options_flow",
    { entry_id: "e1" },
    [post(OPTIONS, res(404, { message: "Invalid handler specified" }))],
    "404",
  ),
  c("start_options_flow", { entry_id: "e1" }, [post(OPTIONS, res(500, "boom"))], "500"),
  c("start_options_flow", { entry_id: "e1" }, [], "no route"),
  c("start_options_flow", { entry_id: "e1" }, [post(OPTIONS, hang())], "request timeout", {
    slow: true,
  }),
  c("start_options_flow", { entry_id: "e1" }, [], "connection refused", { side: "refused" }),

  c(
    "start_subentry_flow",
    { entry_id: "e2", subentry_type: "conversation" },
    [post(SUBENTRY, step)],
    "add",
  ),
  c(
    "start_subentry_flow",
    { entry_id: "e2", subentry_type: "conversation", subentry_id: "sub1" },
    [post(SUBENTRY, step)],
    "reconfigure",
  ),
  c(
    "start_subentry_flow",
    { entry_id: "e2", subentry_type: "conversation", subentry_id: "" },
    [post(SUBENTRY, step)],
    "empty subentry id",
  ),
  c(
    "start_subentry_flow",
    { entry_id: "", subentry_type: "" },
    [post(SUBENTRY, step)],
    "empty strings",
  ),
  c(
    "start_subentry_flow",
    { entry_id: "e2", subentry_type: "x" },
    [post(SUBENTRY, res(404, { message: "Invalid handler specified" }))],
    "404",
  ),
  c("start_subentry_flow", { entry_id: "e2", subentry_type: "x" }, [], "no route"),
  c(
    "start_subentry_flow",
    { entry_id: "e2", subentry_type: "x" },
    [post(SUBENTRY, hang())],
    "request timeout",
    { slow: true },
  ),
  c("start_subentry_flow", { entry_id: "e2", subentry_type: "x" }, [], "connection refused", {
    side: "refused",
  }),

  ...[
    [undefined, FLOW],
    ["config", FLOW],
    ["options", OPTIONS],
    ["subentry", SUBENTRY],
  ].flatMap(([flow_type, base]) => {
    const extra = flow_type === undefined ? {} : { flow_type };
    const tag = flow_type ?? "default";
    return [
      c(
        "get_config_flow_state",
        { flow_id: "f1", ...extra },
        [get(`${base}/f1`, { type: "form", flow_id: "f1" })],
        `get ${tag}`,
      ),
      c(
        "get_config_flow_state",
        { flow_id: "s 1/é", ...extra },
        [get(new RegExp(`^${base.replaceAll("/", "\\/")}\\/`), step)],
        `get encoded ${tag}`,
      ),
      c(
        "get_config_flow_state",
        { flow_id: "gone", ...extra },
        [get(`${base}/gone`, res(404, { message: "Invalid flow specified" }))],
        `get unknown ${tag}`,
      ),
      c(
        "submit_config_flow_step",
        { flow_id: "f1", user_input: { latitude: 47.1, longitude: 8.2 }, ...extra },
        [post(`${base}/f1`, { type: "create_entry", flow_id: "f1", result: { entry_id: "e9" } })],
        `submit ${tag}`,
      ),
      c(
        "submit_config_flow_step",
        { flow_id: "f1", ...extra },
        [post(`${base}/f1`, { type: "create_entry", flow_id: "f1" })],
        `submit without input ${tag}`,
      ),
      c(
        "submit_config_flow_step",
        { flow_id: "f1", user_input: { next_step_id: "reconfigure" }, ...extra },
        [post(`${base}/f1`, { type: "form", step_id: "reconfigure" })],
        `submit menu ${tag}`,
      ),
      c(
        "submit_config_flow_step",
        { flow_id: "f1", user_input: { latitude: "x" }, ...extra },
        [post(`${base}/f1`, res(400, { errors: { latitude: "expected float" } }))],
        `submit invalid ${tag}`,
      ),
      c(
        "abort_config_flow",
        { flow_id: "s1", ...extra },
        [del(`${base}/s1`, { message: "Flow aborted" })],
        `abort ${tag}`,
      ),
      c(
        "abort_config_flow",
        { flow_id: "gone", ...extra },
        [del(`${base}/gone`, res(404, { message: "Invalid flow specified" }))],
        `abort unknown ${tag}`,
      ),
    ];
  }),
  c(
    "get_config_flow_state",
    { flow_id: "f1" },
    [get(`${FLOW}/f1`, res(204, undefined))],
    "get 204",
  ),
  c("get_config_flow_state", { flow_id: "f1" }, [get(`${FLOW}/f1`, "text")], "get text"),
  c("get_config_flow_state", { flow_id: "" }, [get(`${FLOW}/`, step)], "get empty id"),
  c("get_config_flow_state", { flow_id: "f1" }, [], "get no route"),
  c(
    "get_config_flow_state",
    { flow_id: "f1" },
    [get(`${FLOW}/f1`, destroy())],
    "get connection dropped",
  ),
  c(
    "get_config_flow_state",
    { flow_id: "f1" },
    [get(`${FLOW}/f1`, hang())],
    "get request timeout",
    {
      slow: true,
    },
  ),
  c("get_config_flow_state", { flow_id: "f1" }, [], "get connection refused", { side: "refused" }),
  c(
    "submit_config_flow_step",
    { flow_id: "f1", user_input: {} },
    [post(`${FLOW}/f1`, step)],
    "empty input",
  ),
  c(
    "submit_config_flow_step",
    {
      flow_id: "f1",
      user_input: {
        b: 1.0,
        a: [1, 2.5, null],
        2: "two",
        1: "one",
        e: 1e-7,
        s: 'ünï\n"q"\u0001😀',
        n: null,
      },
    },
    [post(`${FLOW}/f1`, step)],
    "input formatting",
  ),
  c(
    "submit_config_flow_step",
    { flow_id: "f1" },
    [post(`${FLOW}/f1`, res(204, undefined))],
    "submit 204",
  ),
  c("submit_config_flow_step", { flow_id: "f1" }, [post(`${FLOW}/f1`, "text")], "submit text"),
  c("submit_config_flow_step", { flow_id: "f1" }, [], "submit no route"),
  c(
    "submit_config_flow_step",
    { flow_id: "f1" },
    [post(`${FLOW}/f1`, destroy())],
    "submit connection dropped",
  ),
  c(
    "submit_config_flow_step",
    { flow_id: "f1" },
    [post(`${FLOW}/f1`, hang())],
    "submit request timeout",
    { slow: true },
  ),
  c("submit_config_flow_step", { flow_id: "f1" }, [], "submit connection refused", {
    side: "refused",
  }),
  c("abort_config_flow", { flow_id: "f1" }, [del(`${FLOW}/f1`, res(204, undefined))], "abort 204"),
  c("abort_config_flow", { flow_id: "f1" }, [del(`${FLOW}/f1`, "text")], "abort text"),
  c("abort_config_flow", { flow_id: "f1" }, [del(`${FLOW}/f1`, null)], "abort null"),
  c(
    "abort_config_flow",
    { flow_id: "ä b" },
    [del(/^\/api\/config\/config_entries\/flow\//, {})],
    "abort encoded",
  ),
  c("abort_config_flow", { flow_id: "f1" }, [], "abort no route"),
  c(
    "abort_config_flow",
    { flow_id: "f1" },
    [del(`${FLOW}/f1`, destroy())],
    "abort connection dropped",
  ),
  c("abort_config_flow", { flow_id: "f1" }, [del(`${FLOW}/f1`, hang())], "abort request timeout", {
    slow: true,
  }),
  c("abort_config_flow", { flow_id: "f1" }, [], "abort connection refused", { side: "refused" }),

  c("list_integration_manifests", {}, [ws("manifest/list", manifests)], "trimmed"),
  c(
    "list_integration_manifests",
    { integrations: ["hue", "hacs"], custom_only: true },
    [ws("manifest/list", manifests)],
    "domains and custom only",
  ),
  c(
    "list_integration_manifests",
    { custom_only: true },
    [ws("manifest/list", manifests)],
    "custom only",
  ),
  c(
    "list_integration_manifests",
    { custom_only: false },
    [ws("manifest/list", manifests)],
    "custom_only false",
  ),
  c(
    "list_integration_manifests",
    { integrations: ["hue"] },
    [ws("manifest/list", [manifests[0]])],
    "domains",
  ),
  c(
    "list_integration_manifests",
    { integrations: [] },
    [ws("manifest/list", [])],
    "empty domains are not sent",
  ),
  ...oddResults("list_integration_manifests", {}, "manifest/list"),
  ...oddResults("list_integration_manifests", { custom_only: true }, "manifest/list").map((x) => ({
    ...x,
    label: `${x.label}, custom only`,
  })),
  c(
    "list_integration_manifests",
    { custom_only: true },
    [ws("manifest/list", ["text", 5, { is_built_in: false, domain: "x" }])],
    "primitive entries, custom only",
  ),
  ...wsFailures("list_integration_manifests", {}, "manifest/list"),

  c("get_integration_manifest", { integration: "hue" }, [ws("manifest/get", manifests[0])]),
  c("get_integration_manifest", { integration: "" }, [ws("manifest/get", null)], "null result"),
  ...wsFailures("get_integration_manifest", { integration: "nope" }, "manifest/get"),

  c(
    "list_integration_setup_times",
    {},
    [
      ws("integration/setup_info", [
        { domain: "sun", seconds: 0.01 },
        { domain: "hue", seconds: 2.5 },
        { domain: "zha", seconds: 7.25 },
        { domain: "tie1", seconds: 2.5 },
        { domain: "tie2", seconds: 2.5 },
      ]),
    ],
    "slowest first",
  ),
  ...[1, 2, 3, 100].map((limit) =>
    c(
      "list_integration_setup_times",
      { limit },
      [
        ws("integration/setup_info", [
          { domain: "sun", seconds: 0.01 },
          { domain: "hue", seconds: 2.5 },
          { domain: "zha", seconds: 7.25 },
        ]),
      ],
      `limit ${limit}`,
    ),
  ),
  c(
    "list_integration_setup_times",
    {},
    [
      ws("integration/setup_info", [
        { domain: "a", seconds: 3 },
        { domain: "b", seconds: 2 },
        { domain: "c", seconds: 1 },
      ]),
    ],
    "already sorted",
  ),
  c(
    "list_integration_setup_times",
    {},
    [
      ws("integration/setup_info", [
        { domain: "a", seconds: 1 },
        { domain: "b", seconds: 2 },
        { domain: "c", seconds: 3 },
      ]),
    ],
    "ascending",
  ),
  c(
    "list_integration_setup_times",
    {},
    [
      ws("integration/setup_info", [
        { domain: "a", seconds: 1 },
        { domain: "b", seconds: 1 },
        { domain: "c", seconds: 1 },
      ]),
    ],
    "all equal keeps the order",
  ),
  c(
    "list_integration_setup_times",
    {},
    [
      ws("integration/setup_info", [
        { domain: "none" },
        { domain: "null", seconds: null },
        { domain: "string", seconds: "3" },
        { domain: "hex", seconds: "0x10" },
        { domain: "blank", seconds: " " },
        { domain: "word", seconds: "abc" },
        { domain: "true", seconds: true },
        { domain: "array", seconds: [5] },
        { domain: "nested", seconds: [[7]] },
        { domain: "object", seconds: {} },
        { domain: "inf", seconds: "Infinity" },
        { domain: "exp", seconds: "1e1" },
        { domain: "neg", seconds: -4 },
        { domain: "dot", seconds: ".5" },
        { domain: "plain", seconds: 6 },
      ]),
    ],
    "odd seconds",
  ),
  c(
    "list_integration_setup_times",
    { limit: 4 },
    [
      ws("integration/setup_info", [
        { domain: "a", seconds: "x" },
        { domain: "b", seconds: 2 },
        { domain: "c", seconds: "y" },
        { domain: "d", seconds: 9 },
        { domain: "e" },
        { domain: "f", seconds: 1 },
      ]),
    ],
    "unordered values with a limit",
  ),
  c(
    "list_integration_setup_times",
    {},
    [
      ws(
        "integration/setup_info",
        Array.from({ length: 70 }, (_, i) => ({ domain: `d${i}`, seconds: (i * 37) % 11 })),
      ),
    ],
    "seventy entries",
  ),
  ...[1e21, 9007199254740991].map((limit) =>
    c(
      "list_integration_setup_times",
      { limit },
      [
        ws("integration/setup_info", [
          { domain: "a", seconds: 1 },
          { domain: "b", seconds: 2 },
        ]),
      ],
      `huge limit ${limit}`,
    ),
  ),
  c(
    "list_integration_setup_times",
    {},
    [ws("integration/setup_info", [{ domain: "a", seconds: 1 }])],
    "one entry",
  ),
  c(
    "list_integration_setup_times",
    {},
    [ws("integration/setup_info", [null])],
    "a single null entry",
  ),
  c(
    "list_integration_setup_times",
    {},
    [ws("integration/setup_info", [{ seconds: 1 }, null])],
    "null entry among two",
  ),
  c(
    "list_integration_setup_times",
    {},
    [ws("integration/setup_info", [null, null])],
    "two null entries",
  ),
  c(
    "list_integration_setup_times",
    {},
    [ws("integration/setup_info", ["b", "a", 5, true])],
    "primitive entries keep their order",
  ),
  c(
    "list_integration_setup_times",
    {},
    [ws("integration/setup_info", "abc")],
    "string result is spread",
  ),
  c(
    "list_integration_setup_times",
    { limit: 2 },
    [ws("integration/setup_info", "abc")],
    "string result with a limit",
  ),
  c("list_integration_setup_times", {}, [ws("integration/setup_info", [])], "empty"),
  c(
    "list_integration_setup_times",
    {},
    [ws("integration/setup_info", { not: "an array" })],
    "object result",
  ),
  c("list_integration_setup_times", {}, [ws("integration/setup_info", 5)], "number result"),
  c("list_integration_setup_times", {}, [ws("integration/setup_info", true)], "boolean result"),
  c("list_integration_setup_times", {}, [ws("integration/setup_info", null)], "null result"),
  ...wsFailures("list_integration_setup_times", {}, "integration/setup_info"),

  c(
    "list_application_credential_integrations",
    {},
    [
      ws("application_credentials/config", {
        domains: ["google", "spotify"],
        integrations: { google: { description_placeholders: { more_info_url: "https://x" } } },
      }),
    ],
    "config",
  ),
  c(
    "list_application_credential_integrations",
    {},
    [ws("application_credentials/config", null)],
    "null",
  ),
  ...wsFailures("list_application_credential_integrations", {}, "application_credentials/config"),

  c("list_application_credentials", {}, [ws("application_credentials/list", stored)], "no secrets"),
  ...oddResults("list_application_credentials", {}, "application_credentials/list"),
  ...wsFailures("list_application_credentials", {}, "application_credentials/list"),

  c(
    "get_config_entry_application_credential",
    { entry_id: "e1" },
    [ws("application_credentials/config_entry", { application_credentials_id: "google.abc" })],
    "linked",
  ),
  c(
    "get_config_entry_application_credential",
    { entry_id: "e1" },
    [ws("application_credentials/config_entry", {})],
    "none",
  ),
  ...wsFailures(
    "get_config_entry_application_credential",
    { entry_id: "e1" },
    "application_credentials/config_entry",
  ),

  c(
    "create_application_credential",
    { domain: "google", client_id: "abc", client_secret: "s3cret-one", name: "Calendar" },
    [ws("application_credentials/create", stored[0])],
    "with name",
  ),
  c(
    "create_application_credential",
    { domain: "spotify", client_id: "def", client_secret: "s3cret-two", auth_domain: "x" },
    [ws("application_credentials/create", stored[1])],
    "with auth domain",
  ),
  c(
    "create_application_credential",
    { domain: "d", client_id: "c", client_secret: "s", name: "", auth_domain: "" },
    [ws("application_credentials/create", stored[1])],
    "empty optional strings are sent",
  ),
  c(
    "create_application_credential",
    { domain: "d", client_id: "c", client_secret: "s" },
    [ws("application_credentials/create", { id: "d.c", domain: "d", client_id: "c" })],
    "required fields only",
  ),
  ...[
    ["no id", { domain: "no id" }],
    ["null fields", stored[3]],
    ["empty object", {}],
    ["null", null],
    ["string", "text"],
    ["number", 5],
    ["array", [1]],
  ].map(([label, result]) =>
    c(
      "create_application_credential",
      { domain: "d", client_id: "c", client_secret: "s" },
      [ws("application_credentials/create", result)],
      `result ${label}`,
    ),
  ),
  ...wsFailures(
    "create_application_credential",
    { domain: "nope", client_id: "a", client_secret: "s3cret" },
    "application_credentials/create",
  ),

  c(
    "delete_application_credential",
    { credential_id: "google.abc" },
    [ws("application_credentials/delete", null)],
    "deleted",
  ),
  c(
    "delete_application_credential",
    { credential_id: "" },
    [ws("application_credentials/delete", { x: 1 })],
    "empty id",
  ),
  ...wsFailures(
    "delete_application_credential",
    { credential_id: "google.abc" },
    "application_credentials/delete",
  ),

  c(
    "list_diagnostics_handlers",
    {},
    [
      ws("diagnostics/list", [
        { domain: "hue", handlers: { config_entry: true, device: true } },
        { domain: "met", handlers: { config_entry: true, device: false } },
        { domain: "none" },
        { domain: "nulls", handlers: null },
        { domain: "str", handlers: "text" },
        { domain: "odd", handlers: { config_entry: 0, device: "yes" } },
        { domain: "partial", handlers: { device: true } },
        { handlers: { config_entry: null, device: null } },
      ]),
    ],
    "flattened",
  ),
  ...oddResults("list_diagnostics_handlers", {}, "diagnostics/list"),
  c(
    "list_diagnostics_handlers",
    { domain: "met" },
    [ws("diagnostics/get", { domain: "met", handlers: { config_entry: true, device: false } })],
    "one domain",
  ),
  c(
    "list_diagnostics_handlers",
    { domain: "" },
    [ws("diagnostics/list", [])],
    "empty domain lists all",
  ),
  ...[
    ["empty", {}],
    ["null", null],
    ["string", "text"],
    ["number", 5],
    ["array", [1]],
    ["null handlers", { domain: "x", handlers: null }],
  ].map(([label, result]) =>
    c(
      "list_diagnostics_handlers",
      { domain: "met" },
      [ws("diagnostics/get", result)],
      `one domain, result ${label}`,
    ),
  ),
  ...wsFailures("list_diagnostics_handlers", {}, "diagnostics/list"),
  ...wsFailures("list_diagnostics_handlers", { domain: "sun" }, "diagnostics/get").map((x) => ({
    ...x,
    label: `${x.label}, one domain`,
  })),

  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [
      get("/api/diagnostics/config_entry/e1", {
        home_assistant: { version: "2026.11.3" },
        data: {},
        issues: [],
      }),
    ],
    "config entry",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e 1", device_id: "d/1" },
    [get("/api/diagnostics/config_entry/e%201/device/d%2F1", { data: {} })],
    "device with encoded ids",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e1", device_id: "" },
    [get("/api/diagnostics/config_entry/e1", { data: {} })],
    "empty device id",
  ),
  c(
    "get_diagnostics",
    { entry_id: "" },
    [get("/api/diagnostics/config_entry/", { data: {} })],
    "empty entry id",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [get("/api/diagnostics/config_entry/e1", res(204, undefined))],
    "204",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [get("/api/diagnostics/config_entry/e1", "text")],
    "text",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [
      get(
        "/api/diagnostics/config_entry/e1",
        text('{"a":1}', { "Content-Type": "application/json" }),
      ),
    ],
    "json",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [
      get(
        "/api/diagnostics/config_entry/e1",
        text("{broken", { "Content-Type": "application/json" }),
      ),
    ],
    "broken json",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [get("/api/diagnostics/config_entry/e1", res(404, ""))],
    "404",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [get("/api/diagnostics/config_entry/e1", res(401, "401: Unauthorized"))],
    "401",
  ),
  c("get_diagnostics", { entry_id: "e1" }, [], "no route"),
  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [get("/api/diagnostics/config_entry/e1", destroy())],
    "connection dropped",
  ),
  c(
    "get_diagnostics",
    { entry_id: "e1" },
    [get("/api/diagnostics/config_entry/e1", hang())],
    "request timeout",
    {
      slow: true,
    },
  ),
  c("get_diagnostics", { entry_id: "e1" }, [], "connection refused", { side: "refused" }),
];

export default [...cases, ...omitted(cases)];
