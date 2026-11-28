import { describe, it, expect, vi, afterEach } from "vitest";
import { registerControlTools } from "../tools/control.js";
import { HassClient } from "../hass/rest.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any = vi.fn()) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerControlTools(server as any, new HassClient("http://localhost:8123", "test-token"), {
    command,
  } as any);
  return tools;
}

function mockJson(body: unknown) {
  return {
    ok: true,
    status: 200,
    headers: new Headers({ "content-type": "application/json" }),
    json: () => Promise.resolve(body),
  };
}

function stubFetch(body: unknown) {
  const fetchMock = vi.fn().mockResolvedValue(mockJson(body));
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("control tools", () => {
  it("call_service posts the data to the service route", async () => {
    const fetchMock = stubFetch([{ entity_id: "light.kitchen", state: "on" }]);
    const res = await collectTools().get("call_service")!({
      domain: "light",
      service: "turn_on",
      data: { entity_id: "light.kitchen", brightness: 100 },
    });
    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("http://localhost:8123/api/services/light/turn_on");
    expect(init.method).toBe("POST");
    expect(JSON.parse(init.body)).toEqual({ entity_id: "light.kitchen", brightness: 100 });
    expect(JSON.parse(res.content[0].text)[0].state).toBe("on");
  });

  it("call_service sends an empty object and ?return_response when asked", async () => {
    const fetchMock = stubFetch({ changed_states: [], service_response: { x: 1 } });
    await collectTools().get("call_service")!({
      domain: "weather",
      service: "get_forecasts",
      return_response: true,
    });
    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("http://localhost:8123/api/services/weather/get_forecasts?return_response");
    expect(JSON.parse(init.body)).toEqual({});
  });

  it("set_state posts state, attributes and force_update", async () => {
    const fetchMock = stubFetch({ entity_id: "sensor.test", state: "21" });
    await collectTools().get("set_state")!({
      entity_id: "sensor.test",
      state: "21",
      attributes: { unit_of_measurement: "°C" },
      force_update: true,
    });
    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("http://localhost:8123/api/states/sensor.test");
    expect(init.method).toBe("POST");
    expect(JSON.parse(init.body)).toEqual({
      state: "21",
      attributes: { unit_of_measurement: "°C" },
      force_update: true,
    });
  });

  it("set_state omits optional fields that were not given", async () => {
    const fetchMock = stubFetch({});
    await collectTools().get("set_state")!({ entity_id: "sensor.test", state: "on" });
    expect(JSON.parse(fetchMock.mock.calls[0][1].body)).toEqual({ state: "on" });
  });

  it("delete_state sends DELETE to the state route", async () => {
    const fetchMock = stubFetch({ message: "Entity removed." });
    await collectTools().get("delete_state")!({ entity_id: "sensor.test" });
    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("http://localhost:8123/api/states/sensor.test");
    expect(init.method).toBe("DELETE");
  });

  it("fire_event posts the event data", async () => {
    const fetchMock = stubFetch({ message: "Event my_event fired." });
    await collectTools().get("fire_event")!({ event_type: "my_event", event_data: { a: 1 } });
    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("http://localhost:8123/api/events/my_event");
    expect(init.method).toBe("POST");
    expect(JSON.parse(init.body)).toEqual({ a: 1 });
  });

  it("handle_intent posts only the provided fields", async () => {
    const fetchMock = stubFetch({ speech: {} });
    await collectTools().get("handle_intent")!({
      name: "HassTurnOn",
      data: { name: "Kitchen" },
      assistant: null,
    });
    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("http://localhost:8123/api/intent/handle");
    expect(JSON.parse(init.body)).toEqual({
      name: "HassTurnOn",
      data: { name: "Kitchen" },
      assistant: null,
    });
  });

  it("execute_script sends the sequence and variables over WebSocket", async () => {
    const command = vi.fn().mockResolvedValue({ response: null });
    const sequence = [{ action: "light.turn_on", target: { entity_id: "light.x" } }];
    await collectTools(command).get("execute_script")!({ sequence, variables: { a: 1 } });
    expect(command).toHaveBeenCalledWith("execute_script", { sequence, variables: { a: 1 } });
  });

  it("process_conversation sends the text and optional fields", async () => {
    const command = vi.fn().mockResolvedValue({ conversation_id: "c1" });
    const res = await collectTools(command).get("process_conversation")!({
      text: "turn on the light",
      language: "en",
    });
    expect(command).toHaveBeenCalledWith("conversation/process", {
      text: "turn on the light",
      language: "en",
    });
    expect(JSON.parse(res.content[0].text).conversation_id).toBe("c1");
  });

  it("returns an MCP error when Home Assistant rejects the request", async () => {
    vi.stubGlobal(
      "fetch",
      vi.fn().mockResolvedValue({
        ok: false,
        status: 400,
        statusText: "Bad Request",
        text: () => Promise.resolve("Service not found"),
      }),
    );
    const res = await collectTools().get("call_service")!({ domain: "x", service: "y" });
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("Service not found");
  });
});
