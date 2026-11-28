import { describe, it, expect, vi } from "vitest";
import { registerDiagnosticsTools } from "../tools/diagnostics.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerDiagnosticsTools(server as any, { command } as any);
  return tools;
}

function payload(res: { content: { text: string }[] }) {
  return JSON.parse(res.content[0].text);
}

describe("diagnostics tools", () => {
  it("registers every tool", () => {
    const tools = collectTools(vi.fn());
    expect([...tools.keys()].sort()).toEqual(
      [
        "explain_target",
        "get_analytics_preferences",
        "get_device_automation_capabilities",
        "get_entity_sources",
        "get_hardware_info",
        "get_logbook_events",
        "get_network_config",
        "get_network_urls",
        "get_recorder_info",
        "get_repair_issue_data",
        "get_sensor_convertible_units",
        "get_update_release_notes",
        "get_weather_convertible_units",
        "ignore_repair",
        "list_device_automations",
        "list_labs_features",
        "list_log_levels",
        "list_numeric_sensor_device_classes",
        "list_repairs",
        "list_system_log",
        "list_target_components",
        "resolve_target",
        "set_integration_log_level",
        "set_module_log_level",
        "slugify_text",
        "test_condition",
        "validate_automation_config",
      ].sort(),
    );
  });

  describe("list_system_log", () => {
    const entries = [
      {
        name: "homeassistant.components.zha",
        level: "ERROR",
        message: ["Failed to connect"],
        source: ["components/zha/core/gateway.py", 120],
        count: 3,
        timestamp: 1780000000,
        first_occurred: 1779990000,
        exception: "Traceback (most recent call last): ...",
      },
      {
        name: "homeassistant.components.mqtt",
        level: "WARNING",
        message: ["Connection lost"],
        source: ["components/mqtt/client.py", 7],
        count: 1,
        timestamp: 1779000000,
        first_occurred: 1779000000,
        exception: "",
      },
    ];

    it("shapes entries with ISO timestamps and omits tracebacks by default", async () => {
      const command = vi.fn().mockResolvedValue(entries);
      const tools = collectTools(command);
      const res = await tools.get("list_system_log")!({});
      expect(command).toHaveBeenCalledWith("system_log/list");
      const p = payload(res);
      expect(p.count).toBe(2);
      expect(p.total).toBe(2);
      expect(p.entries[0]).toEqual({
        name: "homeassistant.components.zha",
        level: "ERROR",
        message: ["Failed to connect"],
        source: ["components/zha/core/gateway.py", 120],
        count: 3,
        first_occurred: new Date(1779990000 * 1000).toISOString(),
        timestamp: new Date(1780000000 * 1000).toISOString(),
        has_exception: true,
      });
      expect(p.entries[1].has_exception).toBe(false);
    });

    it("includes tracebacks when asked", async () => {
      const command = vi.fn().mockResolvedValue(entries);
      const tools = collectTools(command);
      const p = payload(await tools.get("list_system_log")!({ include_exceptions: true }));
      expect(p.entries[0].exception).toContain("Traceback");
      expect(p.entries[1].exception).toBeUndefined();
    });

    it("filters by level and search, then applies the limit", async () => {
      const command = vi.fn().mockResolvedValue(entries);
      const tools = collectTools(command);
      const byLevel = payload(await tools.get("list_system_log")!({ level: "WARNING" }));
      expect(byLevel.entries.map((e: any) => e.level)).toEqual(["WARNING"]);
      const bySearch = payload(await tools.get("list_system_log")!({ search: "GATEWAY.PY" }));
      expect(bySearch.count).toBe(1);
      expect(bySearch.entries[0].name).toBe("homeassistant.components.zha");
      const limited = payload(await tools.get("list_system_log")!({ limit: 1 }));
      expect(limited.count).toBe(1);
      expect(limited.total).toBe(2);
    });

    it("tolerates a null result", async () => {
      const tools = collectTools(vi.fn().mockResolvedValue(null));
      const p = payload(await tools.get("list_system_log")!({}));
      expect(p).toEqual({ count: 0, total: 0, entries: [] });
    });
  });

  describe("repairs", () => {
    const issues = [
      { domain: "zha", issue_id: "a", ignored: false, severity: "warning" },
      { domain: "hue", issue_id: "b", ignored: true, severity: "error" },
    ];

    it("list_repairs wraps the issues and can drop ignored ones", async () => {
      const command = vi.fn().mockResolvedValue({ issues });
      const tools = collectTools(command);
      const all = payload(await tools.get("list_repairs")!({}));
      expect(command).toHaveBeenCalledWith("repairs/list_issues");
      expect(all).toEqual({ count: 2, issues });
      const active = payload(await tools.get("list_repairs")!({ include_ignored: false }));
      expect(active.count).toBe(1);
      expect(active.issues[0].issue_id).toBe("a");
    });

    it("get_repair_issue_data sends domain and issue_id", async () => {
      const command = vi.fn().mockResolvedValue({ issue_data: { foo: 1 } });
      const tools = collectTools(command);
      const res = await tools.get("get_repair_issue_data")!({ domain: "zha", issue_id: "a" });
      expect(command).toHaveBeenCalledWith("repairs/get_issue_data", {
        domain: "zha",
        issue_id: "a",
      });
      expect(payload(res)).toEqual({ issue_data: { foo: 1 } });
    });

    it("ignore_repair ignores by default and can un-ignore", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("ignore_repair")!({ domain: "zha", issue_id: "a" });
      expect(command).toHaveBeenLastCalledWith("repairs/ignore_issue", {
        domain: "zha",
        issue_id: "a",
        ignore: true,
      });
      expect(payload(res)).toEqual({ domain: "zha", issue_id: "a", ignored: true });
      const undo = await tools.get("ignore_repair")!({
        domain: "zha",
        issue_id: "a",
        ignore: false,
      });
      expect(command).toHaveBeenLastCalledWith("repairs/ignore_issue", {
        domain: "zha",
        issue_id: "a",
        ignore: false,
      });
      expect(payload(undo).ignored).toBe(false);
    });
  });

  describe("logger", () => {
    it("list_log_levels names the levels, sorts by domain and filters", async () => {
      const command = vi.fn().mockResolvedValue([
        { domain: "zha", level: 10 },
        { domain: "hue", level: 30 },
        { domain: "mqtt", level: 25 },
      ]);
      const tools = collectTools(command);
      const p = payload(await tools.get("list_log_levels")!({}));
      expect(command).toHaveBeenCalledWith("logger/log_info");
      expect(p.count).toBe(3);
      expect(p.integrations).toEqual([
        { domain: "hue", level: 30, level_name: "WARNING" },
        { domain: "mqtt", level: 25, level_name: "25" },
        { domain: "zha", level: 10, level_name: "DEBUG" },
      ]);
      const filtered = payload(await tools.get("list_log_levels")!({ search: "ZH" }));
      expect(filtered.integrations.map((r: any) => r.domain)).toEqual(["zha"]);
    });

    it("set_integration_log_level defaults persistence to none", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("set_integration_log_level")!({
        integration: "zha",
        level: "DEBUG",
      });
      expect(command).toHaveBeenCalledWith("logger/integration_log_level", {
        integration: "zha",
        level: "DEBUG",
        persistence: "none",
      });
      expect(payload(res)).toEqual({ integration: "zha", level: "DEBUG", persistence: "none" });
    });

    it("set_integration_log_level forwards an explicit persistence", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      await tools.get("set_integration_log_level")!({
        integration: "zha",
        level: "NOTSET",
        persistence: "permanent",
      });
      expect(command).toHaveBeenCalledWith("logger/integration_log_level", {
        integration: "zha",
        level: "NOTSET",
        persistence: "permanent",
      });
    });

    it("set_module_log_level sends module, level and persistence", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("set_module_log_level")!({
        module: "homeassistant.components.mqtt.client",
        level: "INFO",
        persistence: "once",
      });
      expect(command).toHaveBeenCalledWith("logger/log_level", {
        module: "homeassistant.components.mqtt.client",
        level: "INFO",
        persistence: "once",
      });
      expect(payload(res)).toEqual({
        module: "homeassistant.components.mqtt.client",
        level: "INFO",
        persistence: "once",
      });
    });

    it("set_module_log_level defaults persistence to none", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      await tools.get("set_module_log_level")!({ module: "aiohttp", level: "DEBUG" });
      expect(command).toHaveBeenCalledWith("logger/log_level", {
        module: "aiohttp",
        level: "DEBUG",
        persistence: "none",
      });
    });
  });

  describe("system information", () => {
    it.each([
      ["get_hardware_info", "hardware/info", { hardware: [{ name: "Green" }] }],
      ["get_network_config", "network", { adapters: [], configured_adapters: [] }],
      ["get_network_urls", "network/url", { internal: "http://ha:8123", external: null }],
      ["get_analytics_preferences", "analytics", { preferences: { base: true }, onboarded: true }],
      ["get_recorder_info", "recorder/info", { recording: true, backlog: 0 }],
      ["get_weather_convertible_units", "weather/convertible_units", { units: {} }],
    ])("%s sends %s and returns the result", async (tool, type, result) => {
      const command = vi.fn().mockResolvedValue(result);
      const tools = collectTools(command);
      const res = await tools.get(tool)!({});
      expect(command).toHaveBeenCalledWith(type);
      expect(payload(res)).toEqual(result);
    });

    it("list_labs_features wraps features and filters by enabled", async () => {
      const features = [
        { domain: "kitchen_sink", preview_feature: "special_repair", enabled: true },
        { domain: "analytics", preview_feature: "x", enabled: false },
      ];
      const command = vi.fn().mockResolvedValue({ features });
      const tools = collectTools(command);
      const all = payload(await tools.get("list_labs_features")!({}));
      expect(command).toHaveBeenCalledWith("labs/list");
      expect(all).toEqual({ count: 2, features });
      const on = payload(await tools.get("list_labs_features")!({ enabled: true }));
      expect(on.features.map((f: any) => f.domain)).toEqual(["kitchen_sink"]);
      const off = payload(await tools.get("list_labs_features")!({ enabled: false }));
      expect(off.features.map((f: any) => f.domain)).toEqual(["analytics"]);
    });

    it("get_update_release_notes sends the entity and wraps the notes", async () => {
      const command = vi.fn().mockResolvedValue("## Changes");
      const tools = collectTools(command);
      const res = await tools.get("get_update_release_notes")!({
        entity_id: "update.home_assistant_core_update",
      });
      expect(command).toHaveBeenCalledWith("update/release_notes", {
        entity_id: "update.home_assistant_core_update",
      });
      expect(payload(res)).toEqual({
        entity_id: "update.home_assistant_core_update",
        release_notes: "## Changes",
      });
    });

    it("get_update_release_notes returns null notes when HA has none", async () => {
      const tools = collectTools(vi.fn().mockResolvedValue(null));
      const p = payload(await tools.get("get_update_release_notes")!({ entity_id: "update.x" }));
      expect(p.release_notes).toBeNull();
    });

    it("get_update_release_notes rejects non-update entities", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("get_update_release_notes")!({ entity_id: "light.kitchen" });
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("update.*");
    });
  });

  describe("validate_automation_config", () => {
    it("sends only the provided sections and reports overall validity", async () => {
      const command = vi.fn().mockResolvedValue({
        triggers: { valid: true, error: null },
        actions: { valid: false, error: "extra keys not allowed @ data['foo']" },
      });
      const tools = collectTools(command);
      const triggers = [{ trigger: "state", entity_id: "light.kitchen" }];
      const actions = [{ action: "light.turn_on", foo: 1 }];
      const res = await tools.get("validate_automation_config")!({ triggers, actions });
      expect(command).toHaveBeenCalledWith("validate_config", { triggers, actions });
      expect(payload(res)).toEqual({
        valid: false,
        triggers: { valid: true, error: null },
        actions: { valid: false, error: "extra keys not allowed @ data['foo']" },
      });
    });

    it("reports valid when every section is valid", async () => {
      const command = vi.fn().mockResolvedValue({ conditions: { valid: true, error: null } });
      const tools = collectTools(command);
      const conditions = [{ condition: "state", entity_id: "light.kitchen", state: "on" }];
      const p = payload(await tools.get("validate_automation_config")!({ conditions }));
      expect(command).toHaveBeenCalledWith("validate_config", { conditions });
      expect(p).toEqual({ valid: true, conditions: { valid: true, error: null } });
    });

    it("requires at least one section", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("validate_automation_config")!({});
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("at least one");
    });
  });

  describe("test_condition", () => {
    it("sends the condition without variables when none are given", async () => {
      const command = vi.fn().mockResolvedValue({ result: true });
      const tools = collectTools(command);
      const condition = { condition: "numeric_state", entity_id: "sensor.temp", above: 20 };
      const res = await tools.get("test_condition")!({ condition });
      expect(command).toHaveBeenCalledWith("test_condition", { condition });
      expect(payload(res)).toEqual({ result: true });
    });

    it("forwards variables and template errors", async () => {
      const command = vi.fn().mockResolvedValue({
        result: false,
        template_errors: ["UndefinedError: 'trigger' is undefined"],
      });
      const tools = collectTools(command);
      const condition = { condition: "template", value_template: "{{ trigger.to_state }}" };
      const res = await tools.get("test_condition")!({ condition, variables: { x: 1 } });
      expect(command).toHaveBeenCalledWith("test_condition", { condition, variables: { x: 1 } });
      expect(payload(res).template_errors).toHaveLength(1);
    });
  });

  describe("get_entity_sources", () => {
    const sources = {
      "light.kitchen": { domain: "hue" },
      "sensor.template_a": { domain: "template" },
      "sensor.template_b": { domain: "template" },
    };

    it("returns every entity with its integration", async () => {
      const command = vi.fn().mockResolvedValue(sources);
      const tools = collectTools(command);
      const p = payload(await tools.get("get_entity_sources")!({}));
      expect(command).toHaveBeenCalledWith("entity/source");
      expect(p.count).toBe(3);
      expect(p.entities[0]).toEqual({ entity_id: "light.kitchen", integration: "hue" });
    });

    it("filters by integration and by entity_ids", async () => {
      const command = vi.fn().mockResolvedValue(sources);
      const tools = collectTools(command);
      const byIntegration = payload(
        await tools.get("get_entity_sources")!({ integration: "template" }),
      );
      expect(byIntegration.entities.map((e: any) => e.entity_id)).toEqual([
        "sensor.template_a",
        "sensor.template_b",
      ]);
      const byIds = payload(
        await tools.get("get_entity_sources")!({ entity_ids: ["light.kitchen", "nope.x"] }),
      );
      expect(byIds.entities).toEqual([{ entity_id: "light.kitchen", integration: "hue" }]);
    });
  });

  describe("target tools", () => {
    const target = { area_id: "kitchen", exclude: { entity_id: ["light.cabinet"] } };

    it("list_target_components uses the command that matches the kind", async () => {
      const command = vi.fn().mockResolvedValue(["light.turn_on", "homeassistant.turn_off"]);
      const tools = collectTools(command);
      const cases: [string, string][] = [
        ["triggers", "get_triggers_for_target"],
        ["conditions", "get_conditions_for_target"],
        ["services", "get_services_for_target"],
      ];
      for (const [kind, type] of cases) {
        const res = await tools.get("list_target_components")!({ kind, target });
        expect(command).toHaveBeenLastCalledWith(type, { target });
        expect(payload(res)).toEqual({
          kind,
          count: 2,
          items: ["homeassistant.turn_off", "light.turn_on"],
        });
      }
    });

    it("list_target_components forwards expand_group", async () => {
      const command = vi.fn().mockResolvedValue([]);
      const tools = collectTools(command);
      await tools.get("list_target_components")!({
        kind: "services",
        target: { entity_id: "group.lights" },
        expand_group: false,
      });
      expect(command).toHaveBeenCalledWith("get_services_for_target", {
        target: { entity_id: "group.lights" },
        expand_group: false,
      });
    });

    it("resolve_target sends extract_from_target with the optional flags", async () => {
      const result = {
        referenced_entities: ["light.a"],
        referenced_devices: [],
        referenced_areas: ["kitchen"],
        missing_devices: [],
        missing_areas: [],
        missing_floors: [],
        missing_labels: [],
      };
      const command = vi.fn().mockResolvedValue(result);
      const tools = collectTools(command);
      const res = await tools.get("resolve_target")!({
        target: { area_id: "kitchen" },
        expand_group: true,
        primary_entities_only: false,
      });
      expect(command).toHaveBeenCalledWith("extract_from_target", {
        target: { area_id: "kitchen" },
        expand_group: true,
        primary_entities_only: false,
      });
      expect(payload(res)).toEqual(result);
    });

    it("explain_target sends explain_target without unset flags", async () => {
      const result = {
        includes: [{ type: "area", id: "kitchen", entities: ["light.a"] }],
        excludes: [],
      };
      const command = vi.fn().mockResolvedValue(result);
      const tools = collectTools(command);
      const res = await tools.get("explain_target")!({ target });
      expect(command).toHaveBeenCalledWith("explain_target", { target });
      expect(payload(res)).toEqual(result);
    });

    it.each(["list_target_components", "resolve_target", "explain_target"])(
      "%s rejects a target with no ids",
      async (tool) => {
        const command = vi.fn();
        const tools = collectTools(command);
        const res = await tools.get(tool)!({
          kind: "triggers",
          target: { exclude: { entity_id: "light.a" }, entity_id: [] },
        });
        expect(command).not.toHaveBeenCalled();
        expect(res.isError).toBe(true);
        expect(res.content[0].text).toContain("at least one of entity_id");
      },
    );
  });

  it("slugify_text sends the text", async () => {
    const command = vi.fn().mockResolvedValue({ slug: "kitchen_light_on" });
    const tools = collectTools(command);
    const res = await tools.get("slugify_text")!({ text: "Kitchen Light On" });
    expect(command).toHaveBeenCalledWith("slugify", { text: "Kitchen Light On" });
    expect(payload(res)).toEqual({ slug: "kitchen_light_on" });
  });

  describe("device automations", () => {
    it("list_device_automations picks the command by kind", async () => {
      const command = vi.fn().mockResolvedValue([{ type: "turned_on", device_id: "d1" }]);
      const tools = collectTools(command);
      for (const kind of ["trigger", "condition", "action"]) {
        const res = await tools.get("list_device_automations")!({ kind, device_id: "d1" });
        expect(command).toHaveBeenLastCalledWith(`device_automation/${kind}/list`, {
          device_id: "d1",
        });
        expect(payload(res)).toEqual({
          device_id: "d1",
          kind,
          count: 1,
          automations: [{ type: "turned_on", device_id: "d1" }],
        });
      }
    });

    it("list_device_automations treats a null result as empty", async () => {
      const tools = collectTools(vi.fn().mockResolvedValue(null));
      const p = payload(
        await tools.get("list_device_automations")!({ kind: "action", device_id: "d1" }),
      );
      expect(p).toEqual({ device_id: "d1", kind: "action", count: 0, automations: [] });
    });

    it("get_device_automation_capabilities uses the kind as the payload key", async () => {
      const command = vi.fn().mockResolvedValue({ extra_fields: [{ name: "for" }] });
      const tools = collectTools(command);
      const automation = { domain: "light", device_id: "d1", type: "turned_on" };
      for (const kind of ["trigger", "condition", "action"]) {
        const res = await tools.get("get_device_automation_capabilities")!({ kind, automation });
        expect(command).toHaveBeenLastCalledWith(`device_automation/${kind}/capabilities`, {
          [kind]: automation,
        });
        expect(payload(res)).toEqual({ extra_fields: [{ name: "for" }] });
      }
    });
  });

  describe("units", () => {
    it("get_sensor_convertible_units sends the device class", async () => {
      const command = vi.fn().mockResolvedValue({ units: ["Wh", "kWh"] });
      const tools = collectTools(command);
      const res = await tools.get("get_sensor_convertible_units")!({ device_class: "energy" });
      expect(command).toHaveBeenCalledWith("sensor/device_class_convertible_units", {
        device_class: "energy",
      });
      expect(payload(res)).toEqual({ device_class: "energy", units: ["Wh", "kWh"] });
    });

    it("list_numeric_sensor_device_classes sorts and counts", async () => {
      const command = vi
        .fn()
        .mockResolvedValue({ numeric_device_classes: ["power", "energy", "battery"] });
      const tools = collectTools(command);
      const p = payload(await tools.get("list_numeric_sensor_device_classes")!({}));
      expect(command).toHaveBeenCalledWith("sensor/numeric_device_classes");
      expect(p).toEqual({ count: 3, device_classes: ["battery", "energy", "power"] });
    });
  });

  describe("get_logbook_events", () => {
    it("sends only the provided filters and converts 'when' to ISO", async () => {
      const command = vi.fn().mockResolvedValue([
        { when: 1780000000.5, entity_id: "light.a", state: "on" },
        { when: "2026-06-01T00:00:00+00:00", message: "x" },
      ]);
      const tools = collectTools(command);
      const res = await tools.get("get_logbook_events")!({
        start_time: "2026-06-01T00:00:00+00:00",
        end_time: "2026-06-02T00:00:00+00:00",
        device_ids: ["d1"],
      });
      expect(command).toHaveBeenCalledWith("logbook/get_events", {
        start_time: "2026-06-01T00:00:00+00:00",
        end_time: "2026-06-02T00:00:00+00:00",
        device_ids: ["d1"],
      });
      const p = payload(res);
      expect(p.count).toBe(2);
      expect(p.events[0]).toEqual({
        when: new Date(1780000000.5 * 1000).toISOString(),
        entity_id: "light.a",
        state: "on",
      });
      expect(p.events[1].when).toBe("2026-06-01T00:00:00+00:00");
    });

    it("supports a context_id on its own", async () => {
      const command = vi.fn().mockResolvedValue([]);
      const tools = collectTools(command);
      await tools.get("get_logbook_events")!({
        start_time: "2026-06-01T00:00:00Z",
        context_id: "c1",
      });
      expect(command).toHaveBeenCalledWith("logbook/get_events", {
        start_time: "2026-06-01T00:00:00Z",
        context_id: "c1",
      });
    });

    it("rejects context_id combined with entity_ids or device_ids", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("get_logbook_events")!({
        start_time: "2026-06-01T00:00:00Z",
        context_id: "c1",
        entity_ids: ["light.a"],
      });
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("context_id");
    });
  });

  it("propagates WebSocket errors as isError results", async () => {
    const command = vi.fn().mockRejectedValue(new Error("Home Assistant WebSocket error: boom"));
    const tools = collectTools(command);
    const res = await tools.get("list_system_log")!({});
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("boom");
    const res2 = await tools.get("slugify_text")!({ text: "x" });
    expect(res2.isError).toBe(true);
  });
});
