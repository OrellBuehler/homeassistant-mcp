import { c, wsClose, wsError, wsHang, wsResult, omitted } from "../lib.mjs";

const GROUPS = "zha/groups";
const GROUPABLE = "zha/devices/groupable";
const ADD = "zha/group/add";
const MEMBERS_ADD = "zha/group/members/add";
const MEMBERS_REMOVE = "zha/group/members/remove";
const REMOVE = "zha/group/remove";

const groupable = [
  {
    endpoint_id: 11,
    entities: [null, null],
    device: {
      ieee: "00:11:22:33:44:55:66:01",
      name: "Iris Left",
      entities: [
        { entity_id: "button.iris_left_identify", name: "Iris Left" },
        { entity_id: "light.philips_iris_tv_left", name: "Iris Left" },
      ],
    },
  },
  {
    endpoint_id: 11,
    entities: [null, null],
    device: {
      ieee: "00:11:22:33:44:55:66:02",
      name: "Iris Right",
      user_given_name: "Right",
      entities: [{ entity_id: "light.philips_iris_tv_right", name: "Iris Right" }],
    },
  },
  {
    endpoint_id: 1,
    name: "Endpoint with its own entities",
    entities: [{ entity_id: "light.own", name: "Own" }, { entity_id: "light.shared" }],
    device: {
      ieee: "00:11:22:33:44:55:66:03",
      user_given_name: null,
      name: "Third",
      entities: [{ entity_id: "light.shared" }, { entity_id: "light.device_only" }, null, {}],
    },
  },
  {
    endpoint_id: 2,
    device: { ieee: "00:11:22:33:44:55:66:04" },
  },
  { endpoint_id: 3, entities: null, device: null },
  { endpoint_id: 4, entities: [{ entity_id: "light.no_device" }] },
  { endpoint_id: 5, device: { ieee: "ff", entities: [{ entity_id: "light.no_endpoint_id" }] } },
  { entities: [{ entity_id: "light.no_endpoint" }], device: { name: "no ieee" } },
];

const odd = (label, result, tool = "list_zha_groupable", args = {}) =>
  c(tool, args, [wsResult(GROUPABLE, result)], label);

const createWith = (members, label) =>
  c(
    "create_zha_group",
    { name: "Iris TV", members },
    [wsResult(GROUPABLE, groupable), wsResult(ADD, { group_id: 7, name: "Iris TV", members: [] })],
    label,
  );

const cases = [
  c("list_zha_groups", {}, [wsResult(GROUPS, [{ group_id: 1, name: "Iris TV", members: [] }])]),
  c("list_zha_groups", {}, [wsResult(GROUPS, [])], "empty"),
  c("list_zha_groups", {}, [wsResult(GROUPS, null)], "null result"),
  c("list_zha_groups", {}, [wsResult(GROUPS, { a: 1 })], "object result"),
  c("list_zha_groups", {}, [wsError(GROUPS, "unknown_error", "ZHA is not running")], "error"),
  c("list_zha_groups", {}, [], "unknown command"),
  c("list_zha_groups", {}, [wsClose(GROUPS)], "socket closed"),
  c("list_zha_groups", { x: 1 }, [wsResult(GROUPS, [])], "arguments are ignored"),
  c("list_zha_groups", {}, [wsHang(GROUPS)], "websocket timeout", { slow: true }),
  c("list_zha_groups", {}, [], "connection refused", { side: "refused" }),

  c("list_zha_groupable", {}, [wsResult(GROUPABLE, groupable)], "mixed endpoints"),
  odd("empty", []),
  odd("null result", null),
  odd("object result", { not: "an array" }),
  odd("string result", "text"),
  odd("number result", 5),
  odd("null endpoint", [null]),
  odd("string endpoint", ["text"]),
  odd("number endpoint", [5]),
  odd("empty endpoint", [{}]),
  odd("entities as a string", [{ entities: "ab", device: { entities: "cd" } }]),
  odd("entities as a number", [{ entities: 5 }]),
  odd("device entities as a number", [{ entities: [], device: { entities: 5 } }]),
  odd("entities as an object", [{ entities: { a: 1 } }]),
  odd("device entities as an object", [{ device: { entities: { a: 1 } } }]),
  odd("device entities as a boolean", [{ device: { entities: true } }]),
  odd("device as a string", [{ endpoint_id: 1, device: "text" }]),
  odd("device as a number", [{ endpoint_id: 1, device: 5 }]),
  odd("device as an array", [{ endpoint_id: 1, device: [1] }]),
  odd("names", [
    { endpoint_id: 1, device: { user_given_name: "Given", name: "Name" } },
    { endpoint_id: 2, device: { user_given_name: "", name: "Name" } },
    { endpoint_id: 3, device: { user_given_name: null, name: null } },
    { endpoint_id: 4, device: { name: 5 } },
    { endpoint_id: 5, device: { user_given_name: 0, name: "zero" } },
  ]),
  odd("entity ids", [
    {
      endpoint_id: 1,
      entities: [
        { entity_id: "a" },
        { entity_id: "a" },
        { entity_id: 5 },
        { entity_id: 5.0 },
        { entity_id: "5" },
        { entity_id: 0 },
        { entity_id: "" },
        { entity_id: false },
        { entity_id: true },
        { entity_id: null },
        { entity_id: [] },
        { entity_id: [] },
        { entity_id: { x: 1 } },
        { entity_id: { x: 1 } },
        "string",
        5,
        null,
        [],
      ],
      device: { entities: [{ entity_id: "b" }, { entity_id: "a" }] },
    },
  ]),
  odd("odd endpoint ids", [
    { endpoint_id: "x", device: { ieee: 5 } },
    { endpoint_id: null, device: { ieee: null } },
    { endpoint_id: { a: 1 }, device: { ieee: [1] } },
  ]),
  c("list_zha_groupable", {}, [wsError(GROUPABLE, "not_found", "No coordinator")], "error"),
  c("list_zha_groupable", {}, [], "unknown command"),
  c("list_zha_groupable", {}, [wsClose(GROUPABLE)], "socket closed"),
  c("list_zha_groupable", {}, [wsHang(GROUPABLE)], "websocket timeout", { slow: true }),

  c(
    "create_zha_group",
    { name: "Empty" },
    [wsResult(ADD, { group_id: 9, name: "Empty", members: [] })],
    "no members",
  ),
  c(
    "create_zha_group",
    { name: "Empty", members: [] },
    [wsResult(ADD, { group_id: 9, name: "Empty", members: [] })],
    "empty members are not sent",
  ),
  createWith(
    ["light.philips_iris_tv_left", "light.philips_iris_tv_right"],
    "entity ids resolve through the device",
  ),
  createWith(["light.own"], "entity id on the endpoint"),
  createWith(["light.shared", "light.device_only"], "entity id on endpoint and device"),
  createWith(["light.no_device"], "endpoint without a device is a type error"),
  createWith(["light.no_endpoint_id"], "endpoint without an id"),
  createWith(["light.no_endpoint"], "device without an ieee"),
  createWith(["light.philips_iris_tv_left", "light.philips_iris_tv_left"], "duplicate members"),
  createWith(["switch.licht_keller"], "not groupable"),
  createWith(["light.philips_iris_tv_left", "switch.licht_keller"], "second member not groupable"),
  createWith(["switch.licht_keller", "light.philips_iris_tv_left"], "first member not groupable"),
  createWith([""], "empty entity id"),
  createWith(["button.iris_left_identify"], "button entity"),
  c(
    "create_zha_group",
    { name: "Manual", members: [{ ieee: "aa:bb", endpoint_id: 1 }] },
    [wsResult(ADD, { group_id: 8, name: "Manual", members: [] })],
    "explicit members need no lookup",
  ),
  c(
    "create_zha_group",
    {
      name: "Manual",
      members: [
        { ieee: "aa:bb", endpoint_id: 1 },
        { ieee: "cc:dd", endpoint_id: 0, extra: "dropped" },
      ],
    },
    [wsResult(ADD, { group_id: 8, name: "Manual", members: [] })],
    "extra keys are stripped",
  ),
  c(
    "create_zha_group",
    {
      name: "Mixed",
      members: [
        { ieee: "aa:bb", endpoint_id: 1 },
        "light.philips_iris_tv_right",
        { ieee: "cc:dd", endpoint_id: 3 },
        "light.own",
      ],
    },
    [wsResult(GROUPABLE, groupable), wsResult(ADD, { group_id: 8 })],
    "mixed members keep their order",
  ),
  c(
    "create_zha_group",
    { name: "Mixed", members: [{ ieee: "aa:bb", endpoint_id: 1 }, "switch.nope"] },
    [wsResult(GROUPABLE, groupable), wsResult(ADD, { group_id: 8 })],
    "mixed members with an unknown entity",
  ),
  c(
    "create_zha_group",
    { name: "Zero", members: [{ ieee: "", endpoint_id: 0 }] },
    [wsResult(ADD, { group_id: 1 })],
    "empty ieee and endpoint zero",
  ),
  c(
    "create_zha_group",
    { name: "Unicode ünï 😀", members: [] },
    [wsResult(ADD, null)],
    "unicode name and null result",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsError(GROUPABLE, "not_found", "No coordinator")],
    "lookup fails",
  ),
  c("create_zha_group", { name: "x", members: ["light.a"] }, [], "lookup command unknown"),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, [])],
    "nothing is groupable",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, null)],
    "null groupable list",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, { not: "an array" })],
    "object groupable list",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, "text")],
    "string groupable list",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, [null])],
    "null endpoint",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, ["text", 5])],
    "primitive endpoints",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, [{ entities: "light.a" }])],
    "entities as a string",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, [{ entities: [], device: { entities: 5 } }])],
    "device entities as a number",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, [{ entities: [{ entity_id: "light.a" }], device: { entities: 5 } }])],
    "device entities fail even after an endpoint match",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, [{ entities: 5, device: {} }])],
    "endpoint entities as a number",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [wsResult(GROUPABLE, [{ entities: { a: 1 } }])],
    "endpoint entities as an object",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [
      wsResult(GROUPABLE, [{ entities: [{ entity_id: "light.a" }], device: null }]),
      wsResult(ADD, 1),
    ],
    "match with a null device",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [
      wsResult(GROUPABLE, [
        { endpoint_id: 1, entities: [{ entity_id: "light.a" }], device: "text" },
      ]),
    ],
    "match with a string device",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [
      wsResult(GROUPABLE, [
        { endpoint_id: 1, device: { ieee: "i", entities: [{ entity_id: "light.a" }] } },
      ]),
      wsResult(ADD, 1),
    ],
    "match on the device only",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [
      wsResult(GROUPABLE, [{ endpoint_id: 1, device: { entities: [{ entity_id: "light.a" }] } }]),
      wsResult(ADD, 1),
    ],
    "match without an ieee",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [
      wsResult(GROUPABLE, [
        { endpoint_id: 1, device: { ieee: "first", entities: [{ entity_id: "light.a" }] } },
        { endpoint_id: 2, device: { ieee: "second", entities: [{ entity_id: "light.a" }] } },
      ]),
      wsResult(ADD, 1),
    ],
    "first match wins",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [
      wsResult(GROUPABLE, [
        { endpoint_id: 1, entities: [{ entity_id: "light.a" }], device: { ieee: "ok" } },
        null,
      ]),
      wsResult(ADD, 1),
    ],
    "search stops at the first match",
  ),
  c(
    "create_zha_group",
    { name: "x", members: ["light.a"] },
    [
      wsResult(GROUPABLE, [
        { endpoint_id: 1, device: { ieee: "i", entities: [{ entity_id: "light.a" }] } },
      ]),
      wsError(ADD, "home_assistant_error", "Failed to create group"),
    ],
    "group add fails",
  ),
  c(
    "create_zha_group",
    { name: "x", members: [{ ieee: "a", endpoint_id: 1 }] },
    [],
    "group add command unknown",
  ),
  c("create_zha_group", { name: "x" }, [wsClose(ADD)], "socket closed"),
  c("create_zha_group", { name: "x" }, [wsHang(ADD)], "websocket timeout", { slow: true }),
  c("create_zha_group", { name: "x" }, [], "connection refused", { side: "refused" }),

  ...[
    ["add_zha_group_members", MEMBERS_ADD],
    ["remove_zha_group_members", MEMBERS_REMOVE],
  ].flatMap(([tool, type]) => [
    c(
      tool,
      { group_id: 7, members: ["light.philips_iris_tv_right"] },
      [wsResult(GROUPABLE, groupable), wsResult(type, { group_id: 7 })],
      "entity id",
    ),
    c(
      tool,
      { group_id: 7, members: ["light.philips_iris_tv_left", "light.own", "light.shared"] },
      [wsResult(GROUPABLE, groupable), wsResult(type, { group_id: 7 })],
      "several entity ids",
    ),
    c(
      tool,
      { group_id: 0, members: [{ ieee: "aa:bb", endpoint_id: 1 }] },
      [wsResult(type, { group_id: 0 })],
      "explicit member, group zero",
    ),
    c(
      tool,
      { group_id: 7, members: [{ ieee: "aa:bb", endpoint_id: 1, extra: true }, "light.own"] },
      [wsResult(GROUPABLE, groupable), wsResult(type, null)],
      "mixed members",
    ),
    c(
      tool,
      { group_id: 7, members: ["switch.nope"] },
      [wsResult(GROUPABLE, groupable)],
      "not groupable",
    ),
    c(tool, { group_id: 7, members: ["light.a"] }, [], "lookup command unknown"),
    c(
      tool,
      { group_id: 7, members: ["light.a"] },
      [wsResult(GROUPABLE, null)],
      "null groupable list",
    ),
    c(tool, { group_id: 7, members: ["light.a"] }, [wsResult(GROUPABLE, [null])], "null endpoint"),
    c(
      tool,
      { group_id: 7, members: [{ ieee: "a", endpoint_id: 1 }] },
      [wsError(type, "not_found", "Group not found")],
      "error with code",
    ),
    c(
      tool,
      { group_id: 7, members: [{ ieee: "a", endpoint_id: 1 }] },
      [wsError(type, undefined, "No code")],
      "error without code",
    ),
    c(tool, { group_id: 7, members: [{ ieee: "a", endpoint_id: 1 }] }, [], "unknown command"),
    c(
      tool,
      { group_id: 7, members: [{ ieee: "a", endpoint_id: 1 }] },
      [wsClose(type)],
      "socket closed",
    ),
    c(
      tool,
      { group_id: 7, members: [{ ieee: "a", endpoint_id: 1 }] },
      [wsHang(type)],
      "websocket timeout",
      { slow: true },
    ),
    c(tool, { group_id: 7, members: [{ ieee: "a", endpoint_id: 1 }] }, [], "connection refused", {
      side: "refused",
    }),
  ]),

  c("remove_zha_group", { group_ids: [7] }, [wsResult(REMOVE, [])], "one group"),
  c("remove_zha_group", { group_ids: [7, 8, 0] }, [wsResult(REMOVE, [{ group_id: 1 }])], "several"),
  c("remove_zha_group", { group_ids: [1.0, 2] }, [wsResult(REMOVE, null)], "integral floats"),
  c("remove_zha_group", { group_ids: [1e21] }, [wsResult(REMOVE, null)], "huge group id"),
  c(
    "remove_zha_group",
    { group_ids: [9007199254740993] },
    [wsResult(REMOVE, null)],
    "beyond the safe integer range",
  ),
  c("remove_zha_group", { group_ids: [-1] }, [wsResult(REMOVE, null)], "negative group id"),
  c(
    "remove_zha_group",
    { group_ids: [7] },
    [wsError(REMOVE, "not_found", "Group not found")],
    "error",
  ),
  c("remove_zha_group", { group_ids: [7] }, [], "unknown command"),
  c("remove_zha_group", { group_ids: [7] }, [wsClose(REMOVE)], "socket closed"),
  c("remove_zha_group", { group_ids: [7] }, [wsHang(REMOVE)], "websocket timeout", { slow: true }),
  c("remove_zha_group", { group_ids: [7] }, [], "connection refused", { side: "refused" }),
];

export default [...cases, ...omitted(cases)];
