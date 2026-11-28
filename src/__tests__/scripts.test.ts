import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { z } from "zod";
import { registerScriptTools } from "../tools/scripts.js";
import { HassClient } from "../hass/rest.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any = vi.fn()) {
  const tools = new Map<string, ToolHandler>();
  const schemas = new Map<string, z.ZodRawShape>();
  const server = {
    tool: (name: string, _desc: string, schema: z.ZodRawShape, handler: ToolHandler) => {
      tools.set(name, handler);
      schemas.set(name, schema);
    },
  };
  registerScriptTools(server as any, new HassClient("http://ha", "tok"), { command } as any);
  return { tools, schemas };
}

function payload(res: { content: { text: string }[] }) {
  return JSON.parse(res.content[0].text);
}

function mockJson(body: unknown) {
  return {
    ok: true,
    status: 200,
    headers: new Headers({ "content-type": "application/json" }),
    json: () => Promise.resolve(body),
  };
}

function wsError(message: string, code?: string) {
  const error = new Error(`Home Assistant WebSocket error: ${message}`) as Error & {
    code?: string;
  };
  if (code) error.code = code;
  return error;
}

describe("script tools", () => {
  let mockFetch: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    mockFetch = vi.fn();
    vi.stubGlobal("fetch", mockFetch);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("registers script, scene and blueprint tools", () => {
    const { tools } = collectTools();
    expect([...tools.keys()]).toEqual([
      "get_script_config",
      "upsert_script",
      "delete_script",
      "get_scene_config",
      "upsert_scene",
      "delete_scene",
      "list_blueprints",
      "import_blueprint",
      "save_blueprint",
      "delete_blueprint",
      "substitute_blueprint",
    ]);
  });

  describe("scripts", () => {
    const config = {
      alias: "Goodnight",
      sequence: [{ action: "light.turn_off", target: { area_id: "living_room" } }],
      mode: "single",
    };

    it("get_script_config reads a raw key without any lookup", async () => {
      mockFetch.mockResolvedValueOnce(mockJson(config));
      const command = vi.fn();
      const { tools } = collectTools(command);
      const res = await tools.get("get_script_config")!({ script: "goodnight" });
      expect(command).not.toHaveBeenCalled();
      expect(mockFetch).toHaveBeenCalledTimes(1);
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/goodnight",
        expect.any(Object),
      );
      expect(payload(res)).toEqual(config);
    });

    it("get_script_config resolves an entity id through the entity registry unique_id", async () => {
      mockFetch.mockResolvedValueOnce(mockJson(config));
      const command = vi
        .fn()
        .mockResolvedValue({ entity_id: "script.renamed", unique_id: "goodnight" });
      const { tools } = collectTools(command);
      const res = await tools.get("get_script_config")!({ script: "script.renamed" });
      expect(command).toHaveBeenCalledWith("config/entity_registry/get", {
        entity_id: "script.renamed",
      });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/goodnight",
        expect.any(Object),
      );
      expect(payload(res)).toEqual(config);
    });

    it("falls back to the object id when the entity is not in the registry", async () => {
      mockFetch.mockResolvedValueOnce(mockJson(config));
      const command = vi.fn().mockRejectedValue(wsError("Entity not found", "not_found"));
      const { tools } = collectTools(command);
      await tools.get("get_script_config")!({ script: "script.goodnight" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/goodnight",
        expect.any(Object),
      );
    });

    it("falls back to the object id when the registry entry has no unique_id", async () => {
      mockFetch.mockResolvedValueOnce(mockJson(config));
      const command = vi.fn().mockResolvedValue({ entity_id: "script.goodnight" });
      const { tools } = collectTools(command);
      await tools.get("get_script_config")!({ script: "script.goodnight" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/goodnight",
        expect.any(Object),
      );
    });

    it("surfaces other registry errors instead of guessing a key", async () => {
      const command = vi.fn().mockRejectedValue(new Error("Home Assistant authentication failed"));
      const { tools } = collectTools(command);
      const res = await tools.get("delete_script")!({ script: "script.goodnight" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("authentication failed");
      expect(mockFetch).not.toHaveBeenCalled();
    });

    it("upsert_script creates a script under a new key", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ result: "ok" }));
      const command = vi.fn();
      const { tools } = collectTools(command);
      const res = await tools.get("upsert_script")!({ script: "goodnight", config });
      expect(command).not.toHaveBeenCalled();
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/goodnight",
        expect.objectContaining({ method: "POST", body: JSON.stringify(config) }),
      );
      expect(payload(res)).toEqual({ key: "goodnight", result: { result: "ok" } });
    });

    it("upsert_script replaces an existing script by entity id", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ result: "ok" }));
      const command = vi.fn().mockResolvedValue({ unique_id: "goodnight" });
      const { tools } = collectTools(command);
      const res = await tools.get("upsert_script")!({ script: "script.goodnight", config });
      expect(command).toHaveBeenCalledWith("config/entity_registry/get", {
        entity_id: "script.goodnight",
      });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/goodnight",
        expect.objectContaining({ method: "POST", body: JSON.stringify(config) }),
      );
      expect(payload(res).key).toBe("goodnight");
    });

    it("upsert_script creates a script from an entity id that does not exist yet", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ result: "ok" }));
      const command = vi.fn().mockRejectedValue(wsError("Entity not found", "not_found"));
      const { tools } = collectTools(command);
      const res = await tools.get("upsert_script")!({ script: "script.brand_new", config });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/brand_new",
        expect.objectContaining({ method: "POST" }),
      );
      expect(payload(res).key).toBe("brand_new");
    });

    it("delete_script deletes by key", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ result: "ok" }));
      const { tools } = collectTools();
      const res = await tools.get("delete_script")!({ script: "goodnight" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/goodnight",
        expect.objectContaining({ method: "DELETE" }),
      );
      expect(payload(res)).toEqual({ result: "ok" });
    });

    it("delete_script resolves an entity id first", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ result: "ok" }));
      const command = vi.fn().mockResolvedValue({ unique_id: "goodnight" });
      const { tools } = collectTools(command);
      await tools.get("delete_script")!({ script: "script.late_night" });
      expect(command).toHaveBeenCalledWith("config/entity_registry/get", {
        entity_id: "script.late_night",
      });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/goodnight",
        expect.objectContaining({ method: "DELETE" }),
      );
    });

    it("encodes the key in the config path", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({}));
      const { tools } = collectTools();
      await tools.get("get_script_config")!({ script: "my key/1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/script/config/my%20key%2F1",
        expect.any(Object),
      );
    });

    it("returns an MCP error when the script is missing", async () => {
      mockFetch.mockResolvedValueOnce({
        ok: false,
        status: 404,
        statusText: "Not Found",
        text: () => Promise.resolve('{"message":"Resource not found"}'),
      });
      const { tools } = collectTools();
      const res = await tools.get("get_script_config")!({ script: "nope" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("404");
      expect(res.content[0].text).toContain("Resource not found");
    });

    it("returns an MCP error when validation rejects the script", async () => {
      mockFetch.mockResolvedValueOnce({
        ok: false,
        status: 400,
        statusText: "Bad Request",
        text: () =>
          Promise.resolve('{"message": "Message malformed: required key not provided @ sequence"}'),
      });
      const { tools } = collectTools();
      const res = await tools.get("upsert_script")!({ script: "broken", config: { alias: "X" } });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("400");
      expect(res.content[0].text).toContain("required key not provided");
    });
  });

  describe("scenes", () => {
    const config = {
      id: "1700000000000",
      name: "Movie",
      entities: { "light.tv": { state: "on", brightness: 40 }, "switch.lamp": "off" },
    };

    it("get_scene_config resolves an entity id via its id attribute", async () => {
      mockFetch
        .mockResolvedValueOnce(
          mockJson({
            entity_id: "scene.movie",
            state: "scening",
            attributes: { id: "1700000000000" },
          }),
        )
        .mockResolvedValueOnce(mockJson(config));
      const { tools } = collectTools();
      const res = await tools.get("get_scene_config")!({ scene: "scene.movie" });
      expect(mockFetch).toHaveBeenNthCalledWith(
        1,
        "http://ha/api/states/scene.movie",
        expect.any(Object),
      );
      expect(mockFetch).toHaveBeenNthCalledWith(
        2,
        "http://ha/api/config/scene/config/1700000000000",
        expect.any(Object),
      );
      expect(payload(res)).toEqual(config);
    });

    it("get_scene_config accepts a raw id without a states call", async () => {
      mockFetch.mockResolvedValueOnce(mockJson(config));
      const { tools } = collectTools();
      const res = await tools.get("get_scene_config")!({ scene: "1700000000000" });
      expect(mockFetch).toHaveBeenCalledTimes(1);
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/scene/config/1700000000000",
        expect.any(Object),
      );
      expect(payload(res)).toEqual(config);
    });

    it("upsert_scene replaces an existing scene by entity id", async () => {
      const next = { name: "Movie v2", entities: { "light.tv": "off" } };
      mockFetch
        .mockResolvedValueOnce(
          mockJson({ entity_id: "scene.movie", state: "scening", attributes: { id: "123" } }),
        )
        .mockResolvedValueOnce(mockJson({ result: "ok" }));
      const { tools } = collectTools();
      const res = await tools.get("upsert_scene")!({ scene: "scene.movie", config: next });
      expect(mockFetch).toHaveBeenNthCalledWith(
        2,
        "http://ha/api/config/scene/config/123",
        expect.objectContaining({ method: "POST", body: JSON.stringify(next) }),
      );
      expect(payload(res)).toEqual({ id: "123", created: false, result: { result: "ok" } });
    });

    it("upsert_scene generates an id when creating", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ result: "ok" }));
      const { tools } = collectTools();
      const res = await tools.get("upsert_scene")!({
        config: { name: "New", entities: { "light.tv": "on" } },
      });
      const p = payload(res);
      expect(p.created).toBe(true);
      expect(p.id).toMatch(/^\d+$/);
      expect(mockFetch).toHaveBeenCalledTimes(1);
      expect(mockFetch).toHaveBeenCalledWith(
        `http://ha/api/config/scene/config/${p.id}`,
        expect.objectContaining({ method: "POST" }),
      );
    });

    it("delete_scene deletes by raw id", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ result: "ok" }));
      const { tools } = collectTools();
      const res = await tools.get("delete_scene")!({ scene: "123" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/scene/config/123",
        expect.objectContaining({ method: "DELETE" }),
      );
      expect(payload(res)).toEqual({ result: "ok" });
    });

    it("delete_scene resolves an entity id first", async () => {
      mockFetch
        .mockResolvedValueOnce(mockJson({ entity_id: "scene.movie", attributes: { id: "9" } }))
        .mockResolvedValueOnce(mockJson({ result: "ok" }));
      const { tools } = collectTools();
      await tools.get("delete_scene")!({ scene: "scene.movie" });
      expect(mockFetch).toHaveBeenNthCalledWith(
        2,
        "http://ha/api/config/scene/config/9",
        expect.objectContaining({ method: "DELETE" }),
      );
    });

    it("errors when the scene has no id attribute", async () => {
      mockFetch.mockResolvedValueOnce(
        mockJson({ entity_id: "scene.yaml_only", state: "scening", attributes: {} }),
      );
      const { tools } = collectTools();
      const res = await tools.get("get_scene_config")!({ scene: "scene.yaml_only" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toMatch(/scenes\.yaml/);
      expect(mockFetch).toHaveBeenCalledTimes(1);
    });

    it("encodes ids in the config path", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({}));
      const { tools } = collectTools();
      await tools.get("get_scene_config")!({ scene: "my id/1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/scene/config/my%20id%2F1",
        expect.any(Object),
      );
    });

    it("returns an MCP error when the config API rejects", async () => {
      mockFetch.mockResolvedValueOnce({
        ok: false,
        status: 400,
        statusText: "Bad Request",
        text: () =>
          Promise.resolve('{"message": "Message malformed: required key not provided @ name"}'),
      });
      const { tools } = collectTools();
      const res = await tools.get("upsert_scene")!({ scene: "123", config: { entities: {} } });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("400");
      expect(res.content[0].text).toContain("Message malformed");
    });
  });

  describe("blueprints", () => {
    it("list_blueprints sends blueprint/list with the domain and passes the result through", async () => {
      const result = {
        "homeassistant/motion_light.yaml": {
          metadata: { name: "Motion-activated Light", domain: "automation" },
        },
        "broken.yaml": { error: "Failed to load blueprint" },
      };
      const command = vi.fn().mockResolvedValue(result);
      const { tools } = collectTools(command);
      const res = await tools.get("list_blueprints")!({ domain: "automation" });
      expect(command).toHaveBeenCalledWith("blueprint/list", { domain: "automation" });
      expect(payload(res)).toEqual(result);
    });

    it("import_blueprint sends the url and returns the full import result", async () => {
      const result = {
        suggested_filename: "homeassistant/motion_light",
        raw_data: "blueprint:\n  name: Motion\n  domain: automation\n",
        blueprint: { metadata: { name: "Motion", domain: "automation" } },
        validation_errors: null,
        exists: false,
      };
      const command = vi.fn().mockResolvedValue(result);
      const { tools } = collectTools(command);
      const url = "https://github.com/home-assistant/core/blob/dev/motion_light.yaml";
      const res = await tools.get("import_blueprint")!({ url });
      expect(command).toHaveBeenCalledTimes(1);
      expect(command).toHaveBeenCalledWith("blueprint/import", { url });
      expect(payload(res)).toEqual(result);
    });

    it("save_blueprint sends only the required fields by default", async () => {
      const command = vi.fn().mockResolvedValue({ overrides_existing: false });
      const { tools } = collectTools(command);
      const res = await tools.get("save_blueprint")!({
        domain: "automation",
        path: "homeassistant/motion_light.yaml",
        yaml: "blueprint:\n  name: Motion\n",
      });
      expect(command).toHaveBeenCalledWith("blueprint/save", {
        domain: "automation",
        path: "homeassistant/motion_light.yaml",
        yaml: "blueprint:\n  name: Motion\n",
      });
      expect(payload(res)).toEqual({
        domain: "automation",
        path: "homeassistant/motion_light.yaml",
        overrides_existing: false,
      });
    });

    it("save_blueprint forwards source_url and allow_override and reports the final path", async () => {
      const command = vi.fn().mockResolvedValue({ overrides_existing: true });
      const { tools } = collectTools(command);
      const res = await tools.get("save_blueprint")!({
        domain: "script",
        path: "homeassistant/notify",
        yaml: "blueprint: {}",
        source_url: "https://example.com/notify.yaml",
        allow_override: true,
      });
      expect(command).toHaveBeenCalledWith("blueprint/save", {
        domain: "script",
        path: "homeassistant/notify",
        yaml: "blueprint: {}",
        source_url: "https://example.com/notify.yaml",
        allow_override: true,
      });
      expect(payload(res)).toEqual({
        domain: "script",
        path: "homeassistant/notify.yaml",
        overrides_existing: true,
      });
    });

    it("save_blueprint sends allow_override false explicitly when asked", async () => {
      const command = vi.fn().mockResolvedValue({ overrides_existing: false });
      const { tools } = collectTools(command);
      await tools.get("save_blueprint")!({
        domain: "template",
        path: "a/b.yaml",
        yaml: "x",
        allow_override: false,
      });
      expect(command).toHaveBeenCalledWith("blueprint/save", {
        domain: "template",
        path: "a/b.yaml",
        yaml: "x",
        allow_override: false,
      });
    });

    it("save_blueprint surfaces the already_exists failure", async () => {
      const command = vi.fn().mockRejectedValue(wsError("File already exists", "already_exists"));
      const { tools } = collectTools(command);
      const res = await tools.get("save_blueprint")!({
        domain: "automation",
        path: "a/b",
        yaml: "x",
      });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("File already exists");
    });

    it("delete_blueprint sends domain and path and reports success", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const { tools } = collectTools(command);
      const res = await tools.get("delete_blueprint")!({
        domain: "automation",
        path: "homeassistant/motion_light.yaml",
      });
      expect(command).toHaveBeenCalledWith("blueprint/delete", {
        domain: "automation",
        path: "homeassistant/motion_light.yaml",
      });
      expect(payload(res)).toEqual({
        domain: "automation",
        path: "homeassistant/motion_light.yaml",
        deleted: true,
      });
    });

    it("substitute_blueprint sends the inputs and returns the substituted config", async () => {
      const result = {
        substituted_config: {
          alias: "Hallway light",
          triggers: [{ trigger: "state", entity_id: "binary_sensor.hall_motion", to: "on" }],
          actions: [{ action: "light.turn_on", target: { entity_id: "light.hall" } }],
        },
      };
      const command = vi.fn().mockResolvedValue(result);
      const { tools } = collectTools(command);
      const input = { motion_entity: "binary_sensor.hall_motion", light_target: "light.hall" };
      const res = await tools.get("substitute_blueprint")!({
        domain: "automation",
        path: "homeassistant/motion_light.yaml",
        input,
      });
      expect(command).toHaveBeenCalledWith("blueprint/substitute", {
        domain: "automation",
        path: "homeassistant/motion_light.yaml",
        input,
      });
      expect(payload(res)).toEqual(result);
    });

    it("accepts only the blueprint domains and requires every mandatory argument", () => {
      const { schemas } = collectTools();
      const args: Record<string, Record<string, unknown>> = {
        list_blueprints: {},
        save_blueprint: { path: "a/b", yaml: "x" },
        delete_blueprint: { path: "a/b.yaml" },
        substitute_blueprint: { path: "a/b.yaml", input: {} },
      };
      for (const [tool, rest] of Object.entries(args)) {
        const schema = z.object(schemas.get(tool)!);
        for (const domain of ["automation", "script", "template"]) {
          expect(schema.safeParse({ domain, ...rest }).success).toBe(true);
        }
        for (const domain of ["light", "scene", ""]) {
          expect(schema.safeParse({ domain, ...rest }).success).toBe(false);
        }
        expect(schema.safeParse(rest).success).toBe(false);
      }
      expect(
        z.object(schemas.get("save_blueprint")!).safeParse({ domain: "automation", path: "a/b" })
          .success,
      ).toBe(false);
      expect(
        z.object(schemas.get("substitute_blueprint")!).safeParse({
          domain: "automation",
          path: "a/b.yaml",
        }).success,
      ).toBe(false);
      expect(z.object(schemas.get("import_blueprint")!).safeParse({}).success).toBe(false);
    });

    it("returns an MCP error when Home Assistant rejects a blueprint command", async () => {
      const command = vi.fn().mockRejectedValue(wsError("Blueprint in use"));
      const { tools } = collectTools(command);
      for (const [tool, args] of [
        ["list_blueprints", { domain: "automation" }],
        ["import_blueprint", { url: "https://example.com/x.yaml" }],
        ["save_blueprint", { domain: "automation", path: "a/b", yaml: "x" }],
        ["delete_blueprint", { domain: "automation", path: "a/b.yaml" }],
        ["substitute_blueprint", { domain: "automation", path: "a/b.yaml", input: {} }],
      ] as const) {
        const res = await tools.get(tool)!(args);
        expect(res.isError).toBe(true);
        expect(res.content[0].text).toContain("Blueprint in use");
      }
    });
  });

  it("requires the script and config arguments for upsert_script and a config for upsert_scene", () => {
    const { schemas } = collectTools();
    const upsertScript = z.object(schemas.get("upsert_script")!);
    expect(upsertScript.safeParse({ script: "a", config: {} }).success).toBe(true);
    expect(upsertScript.safeParse({ config: {} }).success).toBe(false);
    expect(upsertScript.safeParse({ script: "a" }).success).toBe(false);
    const upsertScene = z.object(schemas.get("upsert_scene")!);
    expect(upsertScene.safeParse({ config: {} }).success).toBe(true);
    expect(upsertScene.safeParse({ scene: "scene.x", config: {} }).success).toBe(true);
    expect(upsertScene.safeParse({ scene: "scene.x" }).success).toBe(false);
  });
});
