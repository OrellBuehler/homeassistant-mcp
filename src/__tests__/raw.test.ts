import { describe, it, expect, vi, afterEach } from "vitest";
import { registerRawTools } from "../tools/raw.js";
import { HassClient } from "../hass/rest.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any = vi.fn()) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerRawTools(server as any, new HassClient("http://localhost:8123", "test-token"), {
    command,
  } as any);
  return tools;
}

function stubFetch(body: unknown) {
  const fetchMock = vi.fn().mockResolvedValue({
    ok: true,
    status: 200,
    headers: new Headers({ "content-type": "application/json" }),
    json: () => Promise.resolve(body),
  });
  vi.stubGlobal("fetch", fetchMock);
  return fetchMock;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("raw tools", () => {
  it("ws_command forwards the type and payload", async () => {
    const command = vi.fn().mockResolvedValue([{ floor_id: "eg" }]);
    const res = await collectTools(command).get("ws_command")!({
      type: "config/floor_registry/update",
      payload: { floor_id: "eg", name: "EG" },
    });
    expect(command).toHaveBeenCalledWith("config/floor_registry/update", {
      floor_id: "eg",
      name: "EG",
    });
    expect(JSON.parse(res.content[0].text)).toEqual([{ floor_id: "eg" }]);
  });

  it("ws_command defaults to an empty payload", async () => {
    const command = vi.fn().mockResolvedValue([]);
    await collectTools(command).get("ws_command")!({ type: "config/floor_registry/list" });
    expect(command).toHaveBeenCalledWith("config/floor_registry/list", {});
  });

  it("ws_command surfaces command errors", async () => {
    const command = vi.fn().mockRejectedValue(new Error("unknown_command"));
    const res = await collectTools(command).get("ws_command")!({ type: "nope" });
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("unknown_command");
  });

  it("rest_request defaults to GET without a body", async () => {
    const fetchMock = stubFetch([{ entity_id: "calendar.home" }]);
    const res = await collectTools().get("rest_request")!({ path: "/api/calendars" });
    const [url, init] = fetchMock.mock.calls[0];
    expect(url).toBe("http://localhost:8123/api/calendars");
    expect(init.method).toBe("GET");
    expect(init.body).toBeUndefined();
    expect(JSON.parse(res.content[0].text)[0].entity_id).toBe("calendar.home");
  });

  it("rest_request sends the method and JSON body", async () => {
    const fetchMock = stubFetch({});
    await collectTools().get("rest_request")!({
      method: "POST",
      path: "/api/config/scene/config/abc",
      body: { name: "Abend" },
    });
    const [, init] = fetchMock.mock.calls[0];
    expect(init.method).toBe("POST");
    expect(JSON.parse(init.body)).toEqual({ name: "Abend" });
  });

  it("rest_request rejects paths outside /api/", async () => {
    const fetchMock = stubFetch({});
    const tools = collectTools();
    for (const path of ["/auth/token", "api/states", "/api/../auth/token"]) {
      const res = await tools.get("rest_request")!({ path });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("/api/");
    }
    expect(fetchMock).not.toHaveBeenCalled();
  });
});
