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
  wsResult,
  omitted,
} from "../lib.mjs";

const states = [{ entity_id: "light.kitchen", state: "on", attributes: { brightness: 100 } }];

const failures = (tool, args, route, method = post) => [
  c(tool, args, [method(route, res(400, { message: "Service not found" }))], "400"),
  c(tool, args, [method(route, res(401, "401: Unauthorized"))], "401"),
  c(tool, args, [method(route, res(404, "404: Not Found"))], "404"),
  c(tool, args, [method(route, res(500, ""))], "500 without a body"),
  c(tool, args, [], "no route"),
  c(tool, args, [method(route, destroy())], "connection dropped"),
  c(tool, args, [method(route, hang())], "request timeout", { slow: true }),
  c(tool, args, [], "connection refused", { side: "refused" }),
];

const wsFailures = (tool, args, type) => [
  c(tool, args, [wsError(type, "not_found", "Not found")], "error with code"),
  c(tool, args, [wsError(type, undefined, "No code")], "error without code"),
  c(tool, args, [], "unknown command"),
  c(tool, args, [wsClose(type)], "socket closed"),
  c(tool, args, [wsHang(type)], "websocket timeout", { slow: true }),
  c(tool, args, [], "connection refused", { side: "refused" }),
];

const call = (args, routes, label) => c("call_service", args, routes, label);
const svc = "/api/services/light/turn_on";

const cases = [
  call(
    { domain: "light", service: "turn_on", data: { entity_id: "light.kitchen", brightness: 100 } },
    [post(svc, states)],
    "with data",
  ),
  call({ domain: "light", service: "turn_on" }, [post(svc, [])], "without data"),
  call({ domain: "light", service: "turn_on", data: {} }, [post(svc, [])], "empty data"),
  call(
    { domain: "light", service: "turn_on", return_response: true },
    [post(svc, { changed_states: [], service_response: { x: 1 } })],
    "return_response",
  ),
  call(
    { domain: "light", service: "turn_on", return_response: false },
    [post(svc, [])],
    "return_response false",
  ),
  call(
    {
      domain: "weather",
      service: "get_forecasts",
      data: { entity_id: "weather.home", type: "daily" },
      return_response: true,
    },
    [
      post("/api/services/weather/get_forecasts", {
        changed_states: [],
        service_response: { "weather.home": { forecast: [] } },
      }),
    ],
    "forecast",
  ),
  call(
    { domain: "a b/c", service: "d?e#f", data: { n: 1 } },
    [post(/^\/api\/services\//, [])],
    "ids are url-encoded",
  ),
  call(
    { domain: "ünï😀", service: "ä%", data: {} },
    [post(/^\/api\/services\//, [])],
    "unicode ids",
  ),
  call({ domain: "", service: "" }, [post(/^\/api\/services\//, [])], "empty ids"),
  call({ domain: "..", service: "." }, [post(/^\/api\/services\//, [])], "dot ids"),
  call(
    {
      domain: "light",
      service: "turn_on",
      data: {
        b: 1.0,
        a: [1, 2.5, null],
        2: "two",
        1: "one",
        n: { deep: true },
        e: 1e-7,
        big: 12345678901234567890,
        s: 'ünï\n"q"\u0001😀',
        z: null,
      },
    },
    [post(svc, [])],
    "data formatting",
  ),
  call({ domain: "light", service: "turn_on" }, [post(svc, res(204, undefined))], "204"),
  call({ domain: "light", service: "turn_on" }, [post(svc, "ok")], "string response"),
  call(
    { domain: "light", service: "turn_on" },
    [post(svc, text("<html>x</html>", { "Content-Type": "text/html" }))],
    "html response",
  ),
  call(
    { domain: "light", service: "turn_on" },
    [post(svc, text("{broken", { "Content-Type": "application/json" }))],
    "broken json",
  ),
  call({ domain: "light", service: "turn_on" }, [post(svc, null)], "null response"),
  call({ domain: "light", service: "turn_on" }, [post(svc, "")], "empty string response"),
  call({ domain: "light", service: "turn_on" }, [get(svc, [])], "wrong method gets 404"),
  ...failures("call_service", { domain: "light", service: "turn_on" }, svc),

  c(
    "set_state",
    {
      entity_id: "sensor.test",
      state: "21",
      attributes: { unit_of_measurement: "°C" },
      force_update: true,
    },
    [post("/api/states/sensor.test", { entity_id: "sensor.test", state: "21" })],
    "all fields",
  ),
  c(
    "set_state",
    { entity_id: "sensor.test", state: "on" },
    [post("/api/states/sensor.test", {})],
    "only the required fields",
  ),
  c(
    "set_state",
    { entity_id: "sensor.test", state: "on", attributes: {} },
    [post("/api/states/sensor.test", {})],
    "empty attributes",
  ),
  c(
    "set_state",
    { entity_id: "sensor.test", state: "on", force_update: false },
    [post("/api/states/sensor.test", {})],
    "force_update false",
  ),
  c(
    "set_state",
    { entity_id: "sensor.test", state: "" },
    [post("/api/states/sensor.test", {})],
    "empty state",
  ),
  c(
    "set_state",
    { entity_id: "sensor.a b/ä", state: "1", attributes: { 2: 2, 1: 1, a: null } },
    [post(/^\/api\/states\//, {})],
    "encoded entity id and attribute order",
  ),
  c(
    "set_state",
    { entity_id: "sensor.test", state: "1" },
    [post("/api/states/sensor.test", res(201, { entity_id: "sensor.test", state: "1" }))],
    "201",
  ),
  ...failures("set_state", { entity_id: "sensor.test", state: "1" }, "/api/states/sensor.test"),

  c("delete_state", { entity_id: "sensor.test" }, [
    del("/api/states/sensor.test", { message: "Entity removed." }),
  ]),
  c("delete_state", { entity_id: "sensor.a b/ä" }, [del(/^\/api\/states\//, {})], "encoded"),
  c(
    "delete_state",
    { entity_id: "sensor.test" },
    [del("/api/states/sensor.test", res(204, undefined))],
    "204",
  ),
  c(
    "delete_state",
    { entity_id: "sensor.nope" },
    [del("/api/states/sensor.nope", res(404, { message: "Entity not found" }))],
    "unknown entity",
  ),
  ...failures("delete_state", { entity_id: "sensor.test" }, "/api/states/sensor.test", del),

  c(
    "fire_event",
    { event_type: "my_event", event_data: { a: 1 } },
    [post("/api/events/my_event", { message: "Event my_event fired." })],
    "with data",
  ),
  c(
    "fire_event",
    { event_type: "my_event" },
    [post("/api/events/my_event", { message: "Event my_event fired." })],
    "without data",
  ),
  c(
    "fire_event",
    { event_type: "my_event", event_data: {} },
    [post("/api/events/my_event", { message: "x" })],
    "empty data",
  ),
  c(
    "fire_event",
    { event_type: "a b/ä", event_data: { 2: 2, 1: 1 } },
    [post(/^\/api\/events\//, { message: "x" })],
    "encoded event type",
  ),
  ...failures("fire_event", { event_type: "my_event" }, "/api/events/my_event"),

  c(
    "handle_intent",
    { name: "HassTurnOn", data: { name: "Kitchen" }, language: "en", assistant: "conversation" },
    [post("/api/intent/handle", { speech: { plain: { speech: "Turned on" } } })],
    "all fields",
  ),
  c(
    "handle_intent",
    { name: "HassTurnOn" },
    [post("/api/intent/handle", { speech: {} })],
    "only the name",
  ),
  c(
    "handle_intent",
    { name: "HassTurnOn", data: { name: "Kitchen" }, assistant: null },
    [post("/api/intent/handle", { speech: {} })],
    "null assistant",
  ),
  c(
    "handle_intent",
    { name: "HassTurnOn", device_id: null },
    [post("/api/intent/handle", { speech: {} })],
    "null device",
  ),
  c(
    "handle_intent",
    { name: "HassTurnOn", device_id: "abc", assistant: null, language: "de", data: {} },
    [post("/api/intent/handle", { speech: {} })],
    "device, null assistant and empty data",
  ),
  c(
    "handle_intent",
    { name: "HassTurnOn", language: "" },
    [post("/api/intent/handle", { speech: {} })],
    "empty language",
  ),
  c(
    "handle_intent",
    { name: "", assistant: "" },
    [post("/api/intent/handle", { speech: {} })],
    "empty strings",
  ),
  ...failures("handle_intent", { name: "HassTurnOn" }, "/api/intent/handle"),

  c(
    "execute_script",
    {
      sequence: [{ action: "light.turn_on", target: { entity_id: "light.x" } }],
      variables: { a: 1 },
    },
    [wsResult("execute_script", { response: null })],
    "sequence and variables",
  ),
  c(
    "execute_script",
    { sequence: [{ delay: { seconds: 1 } }, { stop: "done", response_variable: "r" }] },
    [wsResult("execute_script", { response: { x: 1 } })],
    "only a sequence",
  ),
  c(
    "execute_script",
    { sequence: [{ delay: 1 }], variables: {} },
    [wsResult("execute_script", null)],
    "empty variables and null result",
  ),
  c(
    "execute_script",
    { sequence: [{}] },
    [wsResult("execute_script", "text")],
    "empty step and string result",
  ),
  c(
    "execute_script",
    { sequence: [{ 2: "b", 1: "a", z: [1, 2.0] }], variables: { n: 1e21 } },
    [wsResult("execute_script", {})],
    "formatting",
  ),
  ...wsFailures("execute_script", { sequence: [{ action: "light.turn_on" }] }, "execute_script"),

  c(
    "process_conversation",
    { text: "turn on the light", language: "en" },
    [wsResult("conversation/process", { conversation_id: "c1", response: {} })],
    "text and language",
  ),
  c(
    "process_conversation",
    { text: "hello" },
    [wsResult("conversation/process", { conversation_id: null })],
    "only the text",
  ),
  c(
    "process_conversation",
    { text: "hello", conversation_id: "c1", language: "de", agent_id: "conversation.home" },
    [wsResult("conversation/process", { conversation_id: "c1" })],
    "all fields",
  ),
  c(
    "process_conversation",
    { text: "hello", conversation_id: null },
    [wsResult("conversation/process", {})],
    "null conversation id",
  ),
  c(
    "process_conversation",
    { text: "", language: "", agent_id: "" },
    [wsResult("conversation/process", null)],
    "empty strings",
  ),
  ...wsFailures("process_conversation", { text: "hello" }, "conversation/process"),
];

export default [...cases, ...omitted(cases)];
