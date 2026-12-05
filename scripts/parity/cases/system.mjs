import { c, get, post, res, text } from "../lib.mjs";

const log = Array.from({ length: 150 }, (_, i) => `line ${i + 1}`).join("\n");
const ten = Array.from({ length: 10 }, (_, i) => `line ${i + 1}`).join("\n");

export default [
  c("get_config", {}, [
    get("/api/config", {
      version: "2026.6.0",
      latitude: 47.0,
      longitude: 8.5,
      components: ["a", "b"],
      unit_system: { length: "km" },
      elevation: 0,
    }),
  ]),
  c("get_config", {}, [get("/api/config", res(401, "401: Unauthorized"))], "401"),
  c(
    "get_config",
    {},
    [get("/api/config", text("<html>nope</html>", { "Content-Type": "text/html" }))],
    "html response",
  ),
  c("get_config", { ignored: 1 }, [get("/api/config", {})], "arguments are ignored"),
  c("get_core_state", {}, [
    get("/api/core/state", {
      state: "RUNNING",
      recorder_state: { migration_in_progress: false, migration_is_live: false },
    }),
  ]),
  c("get_core_state", {}, [get("/api/core/state", res(404, "404: Not Found"))], "404"),
  c(
    "list_components",
    {},
    [
      get("/api/components", [
        "sensor.template",
        "light",
        "api",
        "Zed",
        "automation",
        "sensor",
        "a.b",
        "ä",
        "z",
      ]),
    ],
    "sorted by code unit",
  ),
  c(
    "list_components",
    {},
    [get("/api/components", ["😀", "～", "a", "ab", "a_b", "A", "10", "9", ""])],
    "sorted by utf-16 unit",
  ),
  c("list_components", {}, [get("/api/components", [])], "empty"),
  c(
    "list_components",
    {},
    [get("/api/components", { not: "an array" })],
    "object instead of an array",
  ),
  c("list_components", {}, [get("/api/components", res(500, "boom"))], "500"),
  c("check_config", {}, [
    post("/api/config/core/check_config", { result: "valid", errors: null, warnings: null }),
  ]),
  c(
    "check_config",
    {},
    [
      post("/api/config/core/check_config", {
        result: "invalid",
        errors: "Integration error: x",
        warnings: [],
      }),
    ],
    "invalid",
  ),
  c(
    "check_config",
    {},
    [post("/api/config/core/check_config", res(400, { message: "bad" }))],
    "400",
  ),
  c("check_config", {}, [post("/api/config/core/check_config", res(204, undefined))], "204"),
  c(
    "check_config",
    {},
    [get("/api/config/core/check_config", { result: "valid" })],
    "wrong method gets 404",
  ),
  c("get_error_log", {}, [get("/api/error_log", log)], "default is the last 100 lines"),
  c("get_error_log", { lines: 3 }, [get("/api/error_log", ten)], "three lines"),
  c("get_error_log", { lines: 1 }, [get("/api/error_log", ten)], "one line"),
  c("get_error_log", { lines: 0 }, [get("/api/error_log", "a\nb\nc")], "zero is the full log"),
  c("get_error_log", { lines: 1000 }, [get("/api/error_log", ten)], "more than there is"),
  c(
    "get_error_log",
    { lines: 2 },
    [get("/api/error_log", "a\nb\nc\n")],
    "trailing newline counts as an empty line",
  ),
  c("get_error_log", { lines: 2 }, [get("/api/error_log", "a\r\nb\r\nc")], "carriage returns stay"),
  c("get_error_log", { lines: 5 }, [get("/api/error_log", "")], "empty log"),
  c("get_error_log", { lines: 5 }, [get("/api/error_log", "ünï\n😀\n日本")], "unicode"),
  c(
    "get_error_log",
    { lines: 2 },
    [
      get(
        "/api/error_log",
        text('{"a":1}\n{"b":2}\n{"c":3}', { "Content-Type": "application/json" }),
      ),
    ],
    "json content type is still text",
  ),
  c("get_error_log", { lines: 2.5 }, [], "fractional lines"),
  c("get_error_log", { lines: -1 }, [], "negative lines"),
  c("get_error_log", { lines: "3" }, [], "string lines"),
  c("get_error_log", { lines: null }, [], "null lines"),
  c("get_error_log", { lines: 1e21 }, [get("/api/error_log", ten)], "huge lines"),
  c("get_error_log", { lines: 1e21 }, [get("/api/error_log", log)], "huge lines on a long log"),
  c(
    "get_error_log",
    { lines: 9007199254740991 },
    [get("/api/error_log", log)],
    "max safe lines on a long log",
  ),
  c("get_error_log", {}, [get("/api/error_log", res(403, "forbidden"))], "403"),
  c("get_error_log", {}, [], "no route"),
];
