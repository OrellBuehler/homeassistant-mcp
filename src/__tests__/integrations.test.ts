import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { registerIntegrationTools } from "../tools/integrations.js";
import { HassClient } from "../hass/rest.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any = vi.fn()) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerIntegrationTools(server as any, { command } as any, new HassClient("http://ha", "tok"));
  return tools;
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

function mockFailure(status: number, statusText: string, body: string) {
  return {
    ok: false,
    status,
    statusText,
    text: () => Promise.resolve(body),
  };
}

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

const BROKEN_ENTRY = {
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

describe("integration tools", () => {
  let mockFetch: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    mockFetch = vi.fn();
    vi.stubGlobal("fetch", mockFetch);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("registers every tool exactly once", () => {
    const names: string[] = [];
    const server = { tool: (name: string) => names.push(name) };
    registerIntegrationTools(
      server as any,
      { command: vi.fn() } as any,
      new HassClient("http://ha", "t"),
    );
    expect(names.sort()).toEqual(
      [
        "abort_config_flow",
        "create_application_credential",
        "delete_application_credential",
        "delete_config_entry",
        "delete_config_subentry",
        "get_config_entry",
        "get_config_entry_application_credential",
        "get_config_flow_state",
        "get_diagnostics",
        "get_integration_manifest",
        "ignore_config_flow",
        "list_application_credential_integrations",
        "list_application_credentials",
        "list_config_entries",
        "list_config_flow_handlers",
        "list_config_flows_in_progress",
        "list_config_subentries",
        "list_diagnostics_handlers",
        "list_integration_manifests",
        "list_integration_setup_times",
        "reload_config_entry",
        "rename_config_subentry",
        "set_config_entry_enabled",
        "start_config_flow",
        "start_options_flow",
        "start_subentry_flow",
        "submit_config_flow_step",
        "update_config_entry",
      ].sort(),
    );
  });

  describe("config entries", () => {
    it("list_config_entries trims entries and sends an empty payload without filters", async () => {
      const command = vi.fn().mockResolvedValue([ENTRY, BROKEN_ENTRY]);
      const tools = collectTools(command);
      const res = await tools.get("list_config_entries")!({});
      expect(command).toHaveBeenCalledWith("config_entries/get", {});
      const p = payload(res);
      expect(p.count).toBe(2);
      expect(p.entries[0]).toEqual({
        entry_id: "e1",
        domain: "hue",
        title: "Hue Bridge",
        state: "loaded",
        source: "zeroconf",
        disabled_by: null,
        reason: null,
        supports_options: true,
        supports_reconfigure: false,
        supports_unload: true,
        supports_remove_device: true,
        num_subentries: 0,
        pref_disable_new_entities: false,
        pref_disable_polling: false,
      });
      expect(p.entries[1]).toMatchObject({
        entry_id: "e2",
        state: "setup_error",
        reason: "Invalid API key",
        num_subentries: 2,
        supported_subentry_types: { conversation: { supports_reconfigure: true } },
        error_reason_translation_key: "invalid_auth",
        error_reason_translation_domain: "openai_conversation",
        error_reason_translation_placeholders: { host: "api.openai.com" },
      });
      expect(p.entries[0]).not.toHaveProperty("created_at");
      expect(p.entries[0]).not.toHaveProperty("error_reason_translation_key");
      expect(p.entries[0]).not.toHaveProperty("supported_subentry_types");
    });

    it("list_config_entries passes domain and type_filter and filters by state", async () => {
      const command = vi.fn().mockResolvedValue([ENTRY, BROKEN_ENTRY]);
      const tools = collectTools(command);
      const res = await tools.get("list_config_entries")!({
        domain: "hue",
        type_filter: ["hub", "device"],
        state: "setup_error",
      });
      expect(command).toHaveBeenCalledWith("config_entries/get", {
        domain: "hue",
        type_filter: ["hub", "device"],
      });
      const p = payload(res);
      expect(p.count).toBe(1);
      expect(p.entries[0].entry_id).toBe("e2");
    });

    it("list_config_entries ignores an empty type_filter", async () => {
      const command = vi.fn().mockResolvedValue([]);
      const tools = collectTools(command);
      const res = await tools.get("list_config_entries")!({ type_filter: [] });
      expect(command).toHaveBeenCalledWith("config_entries/get", {});
      expect(payload(res)).toEqual({ count: 0, entries: [] });
    });

    it("list_config_entries propagates websocket errors", async () => {
      const command = vi.fn().mockRejectedValue(new Error("Home Assistant WebSocket timed out"));
      const tools = collectTools(command);
      const res = await tools.get("list_config_entries")!({});
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("timed out");
    });

    it("get_config_entry sends entry_id to config_entries/get_single", async () => {
      const command = vi.fn().mockResolvedValue({ config_entry: ENTRY });
      const tools = collectTools(command);
      const res = await tools.get("get_config_entry")!({ entry_id: "e1" });
      expect(command).toHaveBeenCalledWith("config_entries/get_single", { entry_id: "e1" });
      expect(payload(res).config_entry).toMatchObject({ entry_id: "e1", state: "loaded" });
    });

    it("get_config_entry surfaces not-found errors", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(new Error("Home Assistant WebSocket error: Config entry not found"));
      const tools = collectTools(command);
      const res = await tools.get("get_config_entry")!({ entry_id: "nope" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Config entry not found");
    });

    it("list_config_subentries returns a counted, trimmed list", async () => {
      const command = vi.fn().mockResolvedValue([
        { subentry_id: "s1", subentry_type: "conversation", title: "Assistant", unique_id: null },
        { subentry_id: "s2", subentry_type: "ai_task" },
      ]);
      const tools = collectTools(command);
      const res = await tools.get("list_config_subentries")!({ entry_id: "e2" });
      expect(command).toHaveBeenCalledWith("config_entries/subentries/list", { entry_id: "e2" });
      expect(payload(res)).toEqual({
        count: 2,
        subentries: [
          { subentry_id: "s1", subentry_type: "conversation", title: "Assistant", unique_id: null },
          { subentry_id: "s2", subentry_type: "ai_task", title: null, unique_id: null },
        ],
      });
    });

    it("update_config_entry sends only the provided fields, including false booleans", async () => {
      const command = vi.fn().mockResolvedValue({
        config_entry: { ...ENTRY, title: "Renamed" },
        require_restart: false,
      });
      const tools = collectTools(command);
      const res = await tools.get("update_config_entry")!({
        entry_id: "e1",
        title: "Renamed",
        pref_disable_polling: false,
      });
      expect(command).toHaveBeenCalledWith("config_entries/update", {
        entry_id: "e1",
        title: "Renamed",
        pref_disable_polling: false,
      });
      expect(payload(res)).toMatchObject({ require_restart: false });
      expect(payload(res).config_entry.title).toBe("Renamed");
    });

    it("update_config_entry forwards pref_disable_new_entities", async () => {
      const command = vi.fn().mockResolvedValue({ config_entry: ENTRY, require_restart: false });
      const tools = collectTools(command);
      await tools.get("update_config_entry")!({ entry_id: "e1", pref_disable_new_entities: true });
      expect(command).toHaveBeenCalledWith("config_entries/update", {
        entry_id: "e1",
        pref_disable_new_entities: true,
      });
    });

    it("update_config_entry requires at least one field", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("update_config_entry")!({ entry_id: "e1" });
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("at least one");
    });

    it("set_config_entry_enabled sends disabled_by null to enable", async () => {
      const command = vi.fn().mockResolvedValue({ require_restart: false });
      const tools = collectTools(command);
      const res = await tools.get("set_config_entry_enabled")!({ entry_id: "e1", enabled: true });
      expect(command).toHaveBeenCalledWith("config_entries/disable", {
        entry_id: "e1",
        disabled_by: null,
      });
      expect(payload(res)).toEqual({ entry_id: "e1", enabled: true, require_restart: false });
    });

    it("set_config_entry_enabled sends disabled_by 'user' to disable and reports require_restart", async () => {
      const command = vi.fn().mockResolvedValue({ require_restart: true });
      const tools = collectTools(command);
      const res = await tools.get("set_config_entry_enabled")!({ entry_id: "e1", enabled: false });
      expect(command).toHaveBeenCalledWith("config_entries/disable", {
        entry_id: "e1",
        disabled_by: "user",
      });
      expect(payload(res)).toEqual({ entry_id: "e1", enabled: false, require_restart: true });
    });

    it("reload_config_entry POSTs to the reload route and encodes the id", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ require_restart: false }));
      const tools = collectTools();
      const res = await tools.get("reload_config_entry")!({ entry_id: "01 ABC/x" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/entry/01%20ABC%2Fx/reload",
        expect.objectContaining({ method: "POST" }),
      );
      expect(payload(res)).toEqual({ entry_id: "01 ABC/x", require_restart: false });
    });

    it("reload_config_entry surfaces a refused reload", async () => {
      mockFetch.mockResolvedValueOnce(
        mockFailure(403, "Forbidden", '{"message":"Entry cannot be reloaded"}'),
      );
      const tools = collectTools();
      const res = await tools.get("reload_config_entry")!({ entry_id: "e1" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("403");
      expect(res.content[0].text).toContain("Entry cannot be reloaded");
    });

    it("delete_config_entry sends DELETE and reports require_restart", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ require_restart: true }));
      const tools = collectTools();
      const res = await tools.get("delete_config_entry")!({ entry_id: "e1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/entry/e1",
        expect.objectContaining({ method: "DELETE" }),
      );
      expect(payload(res)).toEqual({ entry_id: "e1", deleted: true, require_restart: true });
    });

    it("delete_config_entry surfaces an unknown entry", async () => {
      mockFetch.mockResolvedValueOnce(
        mockFailure(404, "Not Found", '{"message":"Invalid entry specified"}'),
      );
      const tools = collectTools();
      const res = await tools.get("delete_config_entry")!({ entry_id: "nope" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Invalid entry specified");
    });

    it("ignore_config_flow sends flow_id and title", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("ignore_config_flow")!({ flow_id: "f1", title: "Kitchen Plug" });
      expect(command).toHaveBeenCalledWith("config_entries/ignore_flow", {
        flow_id: "f1",
        title: "Kitchen Plug",
      });
      expect(payload(res)).toEqual({ flow_id: "f1", title: "Kitchen Plug", ignored: true });
    });

    it("ignore_config_flow surfaces a flow without unique id", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(
          new Error("Home Assistant WebSocket error: Specified flow has no unique ID."),
        );
      const tools = collectTools(command);
      const res = await tools.get("ignore_config_flow")!({ flow_id: "f1", title: "x" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("no unique ID");
    });

    it("rename_config_subentry sends the new title", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("rename_config_subentry")!({
        entry_id: "e2",
        subentry_id: "s1",
        title: "Kitchen assistant",
      });
      expect(command).toHaveBeenCalledWith("config_entries/subentries/update", {
        entry_id: "e2",
        subentry_id: "s1",
        title: "Kitchen assistant",
      });
      expect(payload(res)).toEqual({
        entry_id: "e2",
        subentry_id: "s1",
        title: "Kitchen assistant",
      });
    });

    it("delete_config_subentry sends entry_id and subentry_id", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("delete_config_subentry")!({ entry_id: "e2", subentry_id: "s1" });
      expect(command).toHaveBeenCalledWith("config_entries/subentries/delete", {
        entry_id: "e2",
        subentry_id: "s1",
      });
      expect(payload(res)).toEqual({ entry_id: "e2", subentry_id: "s1", deleted: true });
    });

    it("delete_config_subentry surfaces a missing subentry", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(new Error("Home Assistant WebSocket error: Config subentry not found"));
      const tools = collectTools(command);
      const res = await tools.get("delete_config_subentry")!({ entry_id: "e2", subentry_id: "x" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("subentry not found");
    });
  });

  describe("config flows", () => {
    it("list_config_flow_handlers sorts the domains and needs no query by default", async () => {
      mockFetch.mockResolvedValueOnce(mockJson(["zha", "hue", "abode"]));
      const tools = collectTools();
      const res = await tools.get("list_config_flow_handlers")!({});
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/flow_handlers",
        expect.any(Object),
      );
      expect(payload(res)).toEqual({ count: 3, handlers: ["abode", "hue", "zha"] });
    });

    it("list_config_flow_handlers searches case-insensitively", async () => {
      mockFetch.mockResolvedValueOnce(mockJson(["hue", "philips_js", "hue_ble", "zha"]));
      const tools = collectTools();
      const res = await tools.get("list_config_flow_handlers")!({ search: "HUE" });
      expect(payload(res)).toEqual({ count: 2, handlers: ["hue", "hue_ble"] });
    });

    it("list_config_flow_handlers maps helpers_only to type=helper", async () => {
      mockFetch.mockResolvedValueOnce(mockJson(["template", "group"]));
      const tools = collectTools();
      const res = await tools.get("list_config_flow_handlers")!({ helpers_only: true });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/flow_handlers?type=helper",
        expect.any(Object),
      );
      expect(payload(res).handlers).toEqual(["group", "template"]);
    });

    it("list_config_flow_handlers surfaces server errors", async () => {
      mockFetch.mockResolvedValueOnce(mockFailure(500, "Internal Server Error", "boom"));
      const tools = collectTools();
      const res = await tools.get("list_config_flow_handlers")!({});
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("500");
    });

    it("list_config_flows_in_progress flattens the useful context", async () => {
      const command = vi.fn().mockResolvedValue([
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
      ]);
      const tools = collectTools(command);
      const res = await tools.get("list_config_flows_in_progress")!({});
      expect(command).toHaveBeenCalledWith("config_entries/flow/progress");
      expect(payload(res)).toEqual({
        count: 2,
        flows: [
          {
            flow_id: "f1",
            handler: "hue",
            step_id: "confirm",
            source: "zeroconf",
            unique_id: "abc",
            title_placeholders: { name: "Hue Bridge" },
            entry_id: null,
          },
          {
            flow_id: "f2",
            handler: "openai_conversation",
            step_id: null,
            source: "reauth",
            unique_id: null,
            title_placeholders: null,
            entry_id: "e2",
          },
        ],
      });
    });

    it("start_config_flow POSTs the handler", async () => {
      const step = {
        type: "form",
        flow_id: "f9",
        handler: "met",
        step_id: "user",
        data_schema: [{ name: "latitude", type: "float", required: true }],
        errors: null,
      };
      mockFetch.mockResolvedValueOnce(mockJson(step));
      const tools = collectTools();
      const res = await tools.get("start_config_flow")!({ handler: "met" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/flow",
        expect.objectContaining({ method: "POST", body: JSON.stringify({ handler: "met" }) }),
      );
      expect(payload(res)).toEqual(step);
    });

    it("start_config_flow sends entry_id to reconfigure an existing entry", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ type: "form", flow_id: "f9" }));
      const tools = collectTools();
      await tools.get("start_config_flow")!({ handler: "hue", entry_id: "e1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/flow",
        expect.objectContaining({
          method: "POST",
          body: JSON.stringify({ handler: "hue", entry_id: "e1" }),
        }),
      );
    });

    it("start_config_flow surfaces an unknown handler", async () => {
      mockFetch.mockResolvedValueOnce(
        mockFailure(404, "Not Found", '{"message":"Invalid handler specified"}'),
      );
      const tools = collectTools();
      const res = await tools.get("start_config_flow")!({ handler: "nope" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Invalid handler specified");
    });

    it("start_options_flow POSTs the entry id as the handler", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ type: "form", flow_id: "o1", step_id: "init" }));
      const tools = collectTools();
      const res = await tools.get("start_options_flow")!({ entry_id: "e1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/options/flow",
        expect.objectContaining({ method: "POST", body: JSON.stringify({ handler: "e1" }) }),
      );
      expect(payload(res).flow_id).toBe("o1");
    });

    it("start_subentry_flow POSTs [entry_id, subentry_type] as the handler", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ type: "form", flow_id: "s1", step_id: "user" }));
      const tools = collectTools();
      await tools.get("start_subentry_flow")!({ entry_id: "e2", subentry_type: "conversation" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/subentries/flow",
        expect.objectContaining({
          method: "POST",
          body: JSON.stringify({ handler: ["e2", "conversation"] }),
        }),
      );
    });

    it("start_subentry_flow includes subentry_id to reconfigure", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ type: "form", flow_id: "s2" }));
      const tools = collectTools();
      await tools.get("start_subentry_flow")!({
        entry_id: "e2",
        subentry_type: "conversation",
        subentry_id: "sub1",
      });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/subentries/flow",
        expect.objectContaining({
          body: JSON.stringify({ handler: ["e2", "conversation"], subentry_id: "sub1" }),
        }),
      );
    });

    it("get_config_flow_state uses the config route by default", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ type: "form", flow_id: "f1" }));
      const tools = collectTools();
      const res = await tools.get("get_config_flow_state")!({ flow_id: "f1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/flow/f1",
        expect.any(Object),
      );
      const init = mockFetch.mock.calls[0][1];
      expect(init.method).toBeUndefined();
      expect(payload(res).flow_id).toBe("f1");
    });

    it("get_config_flow_state picks the options and subentry routes by flow_type", async () => {
      mockFetch.mockResolvedValue(mockJson({ type: "form" }));
      const tools = collectTools();
      await tools.get("get_config_flow_state")!({ flow_id: "o1", flow_type: "options" });
      await tools.get("get_config_flow_state")!({ flow_id: "s 1", flow_type: "subentry" });
      expect(mockFetch).toHaveBeenNthCalledWith(
        1,
        "http://ha/api/config/config_entries/options/flow/o1",
        expect.any(Object),
      );
      expect(mockFetch).toHaveBeenNthCalledWith(
        2,
        "http://ha/api/config/config_entries/subentries/flow/s%201",
        expect.any(Object),
      );
    });

    it("get_config_flow_state surfaces an unknown flow", async () => {
      mockFetch.mockResolvedValueOnce(
        mockFailure(404, "Not Found", '{"message":"Invalid flow specified"}'),
      );
      const tools = collectTools();
      const res = await tools.get("get_config_flow_state")!({ flow_id: "gone" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Invalid flow specified");
    });

    it("submit_config_flow_step POSTs the user input", async () => {
      const done = {
        type: "create_entry",
        flow_id: "f1",
        title: "Home",
        result: { entry_id: "e9", domain: "met" },
      };
      mockFetch.mockResolvedValueOnce(mockJson(done));
      const tools = collectTools();
      const res = await tools.get("submit_config_flow_step")!({
        flow_id: "f1",
        user_input: { latitude: 47.1, longitude: 8.2 },
      });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/flow/f1",
        expect.objectContaining({
          method: "POST",
          body: JSON.stringify({ latitude: 47.1, longitude: 8.2 }),
        }),
      );
      expect(payload(res)).toEqual(done);
    });

    it("submit_config_flow_step sends an empty object when no input is given", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ type: "create_entry", flow_id: "f1" }));
      const tools = collectTools();
      await tools.get("submit_config_flow_step")!({ flow_id: "f1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/flow/f1",
        expect.objectContaining({ method: "POST", body: "{}" }),
      );
    });

    it("submit_config_flow_step answers a menu and honours flow_type", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ type: "form", step_id: "reconfigure" }));
      const tools = collectTools();
      await tools.get("submit_config_flow_step")!({
        flow_id: "o1",
        user_input: { next_step_id: "reconfigure" },
        flow_type: "options",
      });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/options/flow/o1",
        expect.objectContaining({
          method: "POST",
          body: JSON.stringify({ next_step_id: "reconfigure" }),
        }),
      );
    });

    it("submit_config_flow_step surfaces schema validation errors", async () => {
      mockFetch.mockResolvedValueOnce(
        mockFailure(400, "Bad Request", '{"errors":{"latitude":"expected float"}}'),
      );
      const tools = collectTools();
      const res = await tools.get("submit_config_flow_step")!({
        flow_id: "f1",
        user_input: { latitude: "x" },
      });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("400");
      expect(res.content[0].text).toContain("expected float");
    });

    it("abort_config_flow sends DELETE to the matching route", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ message: "Flow aborted" }));
      const tools = collectTools();
      const res = await tools.get("abort_config_flow")!({ flow_id: "s1", flow_type: "subentry" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/subentries/flow/s1",
        expect.objectContaining({ method: "DELETE" }),
      );
      expect(payload(res)).toEqual({ flow_id: "s1", aborted: true });
    });

    it("abort_config_flow defaults to the config route and surfaces an unknown flow", async () => {
      mockFetch.mockResolvedValueOnce(
        mockFailure(404, "Not Found", '{"message":"Invalid flow specified"}'),
      );
      const tools = collectTools();
      const res = await tools.get("abort_config_flow")!({ flow_id: "gone" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/config/config_entries/flow/gone",
        expect.objectContaining({ method: "DELETE" }),
      );
      expect(res.isError).toBe(true);
    });
  });

  describe("manifests", () => {
    const MANIFESTS = [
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
      {
        domain: "sun",
        name: "Sun",
        documentation: "https://www.home-assistant.io/integrations/sun",
        is_built_in: true,
      },
      {
        domain: "hacs",
        name: "HACS",
        integration_type: "service",
        config_flow: true,
        version: "2.0.5",
        is_built_in: false,
      },
    ];

    it("list_integration_manifests trims manifests and applies defaults", async () => {
      const command = vi.fn().mockResolvedValue(MANIFESTS);
      const tools = collectTools(command);
      const res = await tools.get("list_integration_manifests")!({});
      expect(command).toHaveBeenCalledWith("manifest/list", {});
      const p = payload(res);
      expect(p.count).toBe(3);
      expect(p.manifests[0]).toEqual({
        domain: "hue",
        name: "Philips Hue",
        integration_type: "hub",
        config_flow: true,
        iot_class: "local_push",
        version: null,
        is_built_in: true,
        documentation: "https://www.home-assistant.io/integrations/hue",
      });
      expect(p.manifests[1]).toMatchObject({
        domain: "sun",
        integration_type: "hub",
        config_flow: false,
        iot_class: null,
      });
      expect(p.manifests[0]).not.toHaveProperty("requirements");
    });

    it("list_integration_manifests passes domains and can keep only custom integrations", async () => {
      const command = vi.fn().mockResolvedValue(MANIFESTS);
      const tools = collectTools(command);
      const res = await tools.get("list_integration_manifests")!({
        integrations: ["hue", "hacs"],
        custom_only: true,
      });
      expect(command).toHaveBeenCalledWith("manifest/list", { integrations: ["hue", "hacs"] });
      const p = payload(res);
      expect(p.count).toBe(1);
      expect(p.manifests[0]).toMatchObject({ domain: "hacs", version: "2.0.5" });
    });

    it("list_integration_manifests propagates websocket errors", async () => {
      const command = vi.fn().mockRejectedValue(new Error("Home Assistant WebSocket closed"));
      const tools = collectTools(command);
      const res = await tools.get("list_integration_manifests")!({});
      expect(res.isError).toBe(true);
    });

    it("get_integration_manifest returns the full manifest", async () => {
      const command = vi.fn().mockResolvedValue(MANIFESTS[0]);
      const tools = collectTools(command);
      const res = await tools.get("get_integration_manifest")!({ integration: "hue" });
      expect(command).toHaveBeenCalledWith("manifest/get", { integration: "hue" });
      expect(payload(res)).toEqual(MANIFESTS[0]);
    });

    it("get_integration_manifest surfaces an unknown integration", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(new Error("Home Assistant WebSocket error: Integration not found"));
      const tools = collectTools(command);
      const res = await tools.get("get_integration_manifest")!({ integration: "nope" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Integration not found");
    });

    it("list_integration_setup_times sorts slowest first", async () => {
      const command = vi.fn().mockResolvedValue([
        { domain: "sun", seconds: 0.01 },
        { domain: "hue", seconds: 2.5 },
        { domain: "zha", seconds: 7.25 },
      ]);
      const tools = collectTools(command);
      const res = await tools.get("list_integration_setup_times")!({});
      expect(command).toHaveBeenCalledWith("integration/setup_info");
      expect(payload(res)).toEqual({
        total: 3,
        count: 3,
        integrations: [
          { domain: "zha", seconds: 7.25 },
          { domain: "hue", seconds: 2.5 },
          { domain: "sun", seconds: 0.01 },
        ],
      });
    });

    it("list_integration_setup_times keeps only the slowest N", async () => {
      const command = vi.fn().mockResolvedValue([
        { domain: "sun", seconds: 0.01 },
        { domain: "hue", seconds: 2.5 },
        { domain: "zha", seconds: 7.25 },
      ]);
      const tools = collectTools(command);
      const res = await tools.get("list_integration_setup_times")!({ limit: 2 });
      const p = payload(res);
      expect(p.total).toBe(3);
      expect(p.count).toBe(2);
      expect(p.integrations.map((i: { domain: string }) => i.domain)).toEqual(["zha", "hue"]);
    });
  });

  describe("application credentials", () => {
    const STORED = [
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
        auth_domain: "spotify_custom",
      },
    ];

    it("list_application_credential_integrations passes the config through", async () => {
      const result = {
        domains: ["google", "spotify"],
        integrations: { google: { description_placeholders: { more_info_url: "https://x" } } },
      };
      const command = vi.fn().mockResolvedValue(result);
      const tools = collectTools(command);
      const res = await tools.get("list_application_credential_integrations")!({});
      expect(command).toHaveBeenCalledWith("application_credentials/config");
      expect(payload(res)).toEqual(result);
    });

    it("list_application_credentials never returns the client secret", async () => {
      const command = vi.fn().mockResolvedValue(STORED);
      const tools = collectTools(command);
      const res = await tools.get("list_application_credentials")!({});
      expect(command).toHaveBeenCalledWith("application_credentials/list");
      expect(res.content[0].text).not.toContain("s3cret");
      expect(payload(res)).toEqual({
        count: 2,
        credentials: [
          {
            id: "google.abc",
            domain: "google",
            client_id: "abc",
            auth_domain: null,
            name: "Calendar",
          },
          {
            id: "spotify.def",
            domain: "spotify",
            client_id: "def",
            auth_domain: "spotify_custom",
            name: null,
          },
        ],
      });
    });

    it("list_application_credentials propagates websocket errors", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(new Error("Home Assistant WebSocket error: Unauthorized"));
      const tools = collectTools(command);
      const res = await tools.get("list_application_credentials")!({});
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Unauthorized");
    });

    it("get_config_entry_application_credential sends config_entry_id", async () => {
      const command = vi.fn().mockResolvedValue({ application_credentials_id: "google.abc" });
      const tools = collectTools(command);
      const res = await tools.get("get_config_entry_application_credential")!({ entry_id: "e1" });
      expect(command).toHaveBeenCalledWith("application_credentials/config_entry", {
        config_entry_id: "e1",
      });
      expect(payload(res)).toEqual({ application_credentials_id: "google.abc" });
    });

    it("create_application_credential sends the secret but redacts it from the output", async () => {
      const command = vi.fn().mockResolvedValue(STORED[0]);
      const tools = collectTools(command);
      const res = await tools.get("create_application_credential")!({
        domain: "google",
        client_id: "abc",
        client_secret: "s3cret-one",
        name: "Calendar",
      });
      expect(command).toHaveBeenCalledWith("application_credentials/create", {
        domain: "google",
        client_id: "abc",
        client_secret: "s3cret-one",
        name: "Calendar",
      });
      expect(res.content[0].text).not.toContain("s3cret");
      expect(payload(res)).toEqual({
        id: "google.abc",
        domain: "google",
        client_id: "abc",
        auth_domain: null,
        name: "Calendar",
      });
    });

    it("create_application_credential only sends optional fields that are set", async () => {
      const command = vi.fn().mockResolvedValue(STORED[1]);
      const tools = collectTools(command);
      await tools.get("create_application_credential")!({
        domain: "spotify",
        client_id: "def",
        client_secret: "s3cret-two",
        auth_domain: "spotify_custom",
      });
      expect(command).toHaveBeenCalledWith("application_credentials/create", {
        domain: "spotify",
        client_id: "def",
        client_secret: "s3cret-two",
        auth_domain: "spotify_custom",
      });
    });

    it("create_application_credential does not leak the secret in errors it raises itself", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(
          new Error("Home Assistant WebSocket error: No application_credentials platform for nope"),
        );
      const tools = collectTools(command);
      const res = await tools.get("create_application_credential")!({
        domain: "nope",
        client_id: "a",
        client_secret: "s3cret",
      });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("No application_credentials platform");
      expect(res.content[0].text).not.toContain("s3cret");
    });

    it("delete_application_credential sends application_credentials_id", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("delete_application_credential")!({
        credential_id: "google.abc",
      });
      expect(command).toHaveBeenCalledWith("application_credentials/delete", {
        application_credentials_id: "google.abc",
      });
      expect(payload(res)).toEqual({ credential_id: "google.abc", deleted: true });
    });

    it("delete_application_credential surfaces an in-use refusal", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(
          new Error(
            "Home Assistant WebSocket error: Cannot delete credential in use by integration google",
          ),
        );
      const tools = collectTools(command);
      const res = await tools.get("delete_application_credential")!({
        credential_id: "google.abc",
      });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("in use");
    });
  });

  describe("diagnostics", () => {
    it("list_diagnostics_handlers flattens the handler flags", async () => {
      const command = vi.fn().mockResolvedValue([
        { domain: "hue", handlers: { config_entry: true, device: true } },
        { domain: "met", handlers: { config_entry: true, device: false } },
      ]);
      const tools = collectTools(command);
      const res = await tools.get("list_diagnostics_handlers")!({});
      expect(command).toHaveBeenCalledWith("diagnostics/list");
      expect(payload(res)).toEqual({
        count: 2,
        integrations: [
          { domain: "hue", config_entry: true, device: true },
          { domain: "met", config_entry: true, device: false },
        ],
      });
    });

    it("list_diagnostics_handlers checks a single domain with diagnostics/get", async () => {
      const command = vi
        .fn()
        .mockResolvedValue({ domain: "met", handlers: { config_entry: true, device: false } });
      const tools = collectTools(command);
      const res = await tools.get("list_diagnostics_handlers")!({ domain: "met" });
      expect(command).toHaveBeenCalledWith("diagnostics/get", { domain: "met" });
      expect(payload(res)).toEqual({ domain: "met", config_entry: true, device: false });
    });

    it("list_diagnostics_handlers surfaces an unsupported domain", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(new Error("Home Assistant WebSocket error: Domain not supported"));
      const tools = collectTools(command);
      const res = await tools.get("list_diagnostics_handlers")!({ domain: "sun" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Domain not supported");
    });

    it("get_diagnostics downloads a config entry's diagnostics", async () => {
      const file = {
        home_assistant: { version: "2026.11.3" },
        custom_components: {},
        integration_manifest: { domain: "met" },
        setup_times: {},
        data: { entry: { title: "Home" } },
        issues: [],
      };
      mockFetch.mockResolvedValueOnce(mockJson(file));
      const tools = collectTools();
      const res = await tools.get("get_diagnostics")!({ entry_id: "e1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/diagnostics/config_entry/e1",
        expect.any(Object),
      );
      expect(payload(res)).toEqual(file);
    });

    it("get_diagnostics downloads a device's diagnostics and encodes both ids", async () => {
      mockFetch.mockResolvedValueOnce(mockJson({ data: {} }));
      const tools = collectTools();
      await tools.get("get_diagnostics")!({ entry_id: "e 1", device_id: "d/1" });
      expect(mockFetch).toHaveBeenCalledWith(
        "http://ha/api/diagnostics/config_entry/e%201/device/d%2F1",
        expect.any(Object),
      );
    });

    it("get_diagnostics surfaces a 404 for integrations without diagnostics", async () => {
      mockFetch.mockResolvedValueOnce(mockFailure(404, "Not Found", ""));
      const tools = collectTools();
      const res = await tools.get("get_diagnostics")!({ entry_id: "e1" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("404");
    });
  });
});
