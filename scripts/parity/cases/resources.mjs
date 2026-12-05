import {
  c,
  wsClose,
  wsError,
  wsHang,
  wsOptions,
  wsResult,
  wsSend,
  wsTerminate,
  omitted,
} from "../lib.mjs";

const resources = [
  { id: "a1b2", type: "module", url: "/hacsfiles/my-card/my-card.js" },
  { id: "c3d4", type: "css", url: "/local/style.css" },
];

const cases = [
  c("list_lovelace_resources", {}, [wsResult("lovelace/resources/list", resources)], "list"),
  c("list_lovelace_resources", {}, [wsResult("lovelace/resources/list", [])], "empty"),
  c("list_lovelace_resources", {}, [wsResult("lovelace/resources/list", null)], "null result"),
  c(
    "list_lovelace_resources",
    {},
    [wsResult("lovelace/resources/list", { a: 1.0, 2: "b", 1: "a" })],
    "object result",
  ),
  c(
    "list_lovelace_resources",
    { ignored: 1 },
    [wsResult("lovelace/resources/list", resources)],
    "arguments are ignored",
  ),
  c(
    "list_lovelace_resources",
    {},
    [wsError("lovelace/resources/list", "unknown_error", "Resources are not in storage mode")],
    "error with code",
  ),
  c(
    "list_lovelace_resources",
    {},
    [wsError("lovelace/resources/list", undefined, "No code")],
    "error without code",
  ),
  c("list_lovelace_resources", {}, [], "unknown command"),
  c("list_lovelace_resources", {}, [wsClose("lovelace/resources/list")], "closed before a result"),
  c("list_lovelace_resources", {}, [wsTerminate("lovelace/resources/list")], "connection reset"),
  c(
    "list_lovelace_resources",
    {},
    [
      wsSend("lovelace/resources/list", "not json", {
        id: "$id",
        type: "result",
        success: true,
        result: 1,
      }),
    ],
    "invalid json message",
  ),
  c("list_lovelace_resources", {}, [wsOptions({ auth: "invalid" })], "authentication failed"),
  c("list_lovelace_resources", {}, [wsOptions({ connect: "http401" })], "upgrade rejected"),
  c("list_lovelace_resources", {}, [], "connection refused", { side: "refused" }),
  c("list_lovelace_resources", {}, [wsHang("lovelace/resources/list")], "no reply times out", {
    slow: true,
  }),

  c(
    "create_lovelace_resource",
    { url: "/hacsfiles/my-card/my-card.js" },
    [wsResult("lovelace/resources/create", resources[0])],
    "default type is module",
  ),
  ...["module", "css", "js", "html"].map((res_type) =>
    c(
      "create_lovelace_resource",
      { url: "/local/x", res_type },
      [wsResult("lovelace/resources/create", { id: "n1", type: res_type, url: "/local/x" })],
      `type ${res_type}`,
    ),
  ),
  c(
    "create_lovelace_resource",
    { url: "" },
    [wsResult("lovelace/resources/create", resources[0])],
    "empty url",
  ),
  c(
    "create_lovelace_resource",
    { url: 'ünï "q" 😀 /a b?c=d&e#f' },
    [wsResult("lovelace/resources/create", resources[0])],
    "special characters",
  ),
  c(
    "create_lovelace_resource",
    { url: "/x", extra: 1 },
    [wsResult("lovelace/resources/create", "created")],
    "unknown keys, string result",
  ),
  c(
    "create_lovelace_resource",
    { url: "/x" },
    [wsResult("lovelace/resources/create", null)],
    "null result",
  ),
  c(
    "create_lovelace_resource",
    { url: "/x" },
    [wsError("lovelace/resources/create", "unauthorized", "Unauthorized")],
    "error",
  ),
  c("create_lovelace_resource", { url: "/x" }, [], "unknown command"),
  c("create_lovelace_resource", { url: "/x" }, [], "connection refused", { side: "refused" }),
  c(
    "create_lovelace_resource",
    { url: "/x" },
    [wsHang("lovelace/resources/create")],
    "no reply times out",
    { slow: true },
  ),
  c("create_lovelace_resource", {}, [], "missing url"),
  c("create_lovelace_resource", { url: "/x", res_type: "pdf" }, [], "invalid type"),

  c(
    "update_lovelace_resource",
    { resource_id: "a1b2" },
    [wsResult("lovelace/resources/update", resources[0])],
    "id only",
  ),
  c(
    "update_lovelace_resource",
    { resource_id: "a1b2", url: "/local/new.js" },
    [wsResult("lovelace/resources/update", { ...resources[0], url: "/local/new.js" })],
    "url only",
  ),
  c(
    "update_lovelace_resource",
    { resource_id: "a1b2", res_type: "css" },
    [wsResult("lovelace/resources/update", { ...resources[0], type: "css" })],
    "type only",
  ),
  c(
    "update_lovelace_resource",
    { resource_id: "a1b2", url: "", res_type: "js" },
    [wsResult("lovelace/resources/update", resources[0])],
    "empty url and a type",
  ),
  c(
    "update_lovelace_resource",
    { resource_id: "", url: "/x" },
    [wsResult("lovelace/resources/update", null)],
    "empty id, null result",
  ),
  c(
    "update_lovelace_resource",
    { resource_id: "zz", url: "/x" },
    [wsError("lovelace/resources/update", "not_found", "Unable to find resource")],
    "not found",
  ),
  c("update_lovelace_resource", { resource_id: "a" }, [], "unknown command"),
  c("update_lovelace_resource", { resource_id: "a" }, [], "connection refused", {
    side: "refused",
  }),
  c(
    "update_lovelace_resource",
    { resource_id: "a" },
    [wsHang("lovelace/resources/update")],
    "no reply times out",
    { slow: true },
  ),
  c("update_lovelace_resource", {}, [], "missing id"),
  c("update_lovelace_resource", { resource_id: "a", res_type: "x" }, [], "invalid type"),

  c(
    "delete_lovelace_resource",
    { resource_id: "a1b2" },
    [wsResult("lovelace/resources/delete", null)],
    "delete",
  ),
  c(
    "delete_lovelace_resource",
    { resource_id: "a1b2" },
    [wsResult("lovelace/resources/delete", { ignored: true })],
    "result is ignored",
  ),
  c(
    "delete_lovelace_resource",
    { resource_id: "" },
    [wsResult("lovelace/resources/delete", null)],
    "empty id",
  ),
  c(
    "delete_lovelace_resource",
    { resource_id: "nope" },
    [wsError("lovelace/resources/delete", "not_found", "Unable to find resource")],
    "not found",
  ),
  c("delete_lovelace_resource", { resource_id: "a" }, [], "unknown command"),
  c(
    "delete_lovelace_resource",
    { resource_id: "a" },
    [wsClose("lovelace/resources/delete")],
    "closed before a result",
  ),
  c("delete_lovelace_resource", { resource_id: "a" }, [], "connection refused", {
    side: "refused",
  }),
  c(
    "delete_lovelace_resource",
    { resource_id: "a" },
    [wsHang("lovelace/resources/delete")],
    "no reply times out",
    { slow: true },
  ),
  c("delete_lovelace_resource", {}, [], "missing id"),
];

export default [...cases, ...omitted(cases)];
