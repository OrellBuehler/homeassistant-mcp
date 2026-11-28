import { describe, it, expect, vi } from "vitest";
import { registerStatisticsTools } from "../tools/statistics.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerStatisticsTools(server as any, { command } as any);
  return tools;
}

function payload(res: { content: { text: string }[] }) {
  return JSON.parse(res.content[0].text);
}

const metadata = [
  {
    statistic_id: "sensor.energy_total",
    display_unit_of_measurement: "kWh",
    has_mean: false,
    mean_type: 0,
    has_sum: true,
    name: null,
    source: "recorder",
    statistics_unit_of_measurement: "Wh",
    unit_class: "energy",
  },
  {
    statistic_id: "sensor.outdoor_temp",
    display_unit_of_measurement: "°C",
    has_mean: true,
    mean_type: 1,
    has_sum: false,
    name: "Outdoor temperature",
    source: "recorder",
    statistics_unit_of_measurement: "°C",
    unit_class: "temperature",
  },
];

describe("statistics tools", () => {
  it("registers every tool", () => {
    const tools = collectTools(vi.fn());
    expect([...tools.keys()].sort()).toEqual(
      [
        "adjust_sum_statistics",
        "change_statistics_unit",
        "clear_statistics",
        "get_recorder_entity_options",
        "get_statistic_summary",
        "get_statistics",
        "get_statistics_metadata",
        "import_statistics",
        "list_statistic_ids",
        "refresh_statistics_issues",
        "update_statistics_metadata",
        "validate_statistics",
      ].sort(),
    );
  });

  describe("list_statistic_ids", () => {
    it("lists all statistics without a payload and shapes the rows", async () => {
      const command = vi.fn().mockResolvedValue(metadata);
      const tools = collectTools(command);
      const p = payload(await tools.get("list_statistic_ids")!({}));
      expect(command).toHaveBeenCalledWith("recorder/list_statistic_ids", {});
      expect(p.count).toBe(2);
      expect(p.statistics[0]).toEqual({
        statistic_id: "sensor.energy_total",
        name: null,
        source: "recorder",
        statistics_unit_of_measurement: "Wh",
        display_unit_of_measurement: "kWh",
        unit_class: "energy",
        mean_type: 0,
        has_sum: true,
      });
    });

    it("sends statistic_type and filters by search", async () => {
      const command = vi.fn().mockResolvedValue(metadata);
      const tools = collectTools(command);
      const p = payload(
        await tools.get("list_statistic_ids")!({ statistic_type: "mean", search: "OUTDOOR" }),
      );
      expect(command).toHaveBeenCalledWith("recorder/list_statistic_ids", {
        statistic_type: "mean",
      });
      expect(p.statistics.map((s: any) => s.statistic_id)).toEqual(["sensor.outdoor_temp"]);
      const byName = payload(await tools.get("list_statistic_ids")!({ search: "temperature" }));
      expect(byName.count).toBe(1);
    });

    it("treats a null result as empty", async () => {
      const tools = collectTools(vi.fn().mockResolvedValue(null));
      expect(payload(await tools.get("list_statistic_ids")!({}))).toEqual({
        count: 0,
        statistics: [],
      });
    });
  });

  describe("get_statistics_metadata", () => {
    it("sends the ids when given", async () => {
      const command = vi.fn().mockResolvedValue([metadata[0]]);
      const tools = collectTools(command);
      const p = payload(
        await tools.get("get_statistics_metadata")!({ statistic_ids: ["sensor.energy_total"] }),
      );
      expect(command).toHaveBeenCalledWith("recorder/get_statistics_metadata", {
        statistic_ids: ["sensor.energy_total"],
      });
      expect(p.count).toBe(1);
      expect(p.statistics[0].statistics_unit_of_measurement).toBe("Wh");
    });

    it("omits statistic_ids when not given", async () => {
      const command = vi.fn().mockResolvedValue(metadata);
      const tools = collectTools(command);
      await tools.get("get_statistics_metadata")!({});
      expect(command).toHaveBeenCalledWith("recorder/get_statistics_metadata", {});
    });
  });

  describe("get_statistics", () => {
    it("sends the required fields only when no options are given", async () => {
      const result = {
        "sensor.energy_total": [{ start: 1780000000000, end: 1780003600000, sum: 12.5 }],
      };
      const command = vi.fn().mockResolvedValue(result);
      const tools = collectTools(command);
      const res = await tools.get("get_statistics")!({
        start_time: "2026-06-01T00:00:00+02:00",
        statistic_ids: ["sensor.energy_total"],
        period: "day",
      });
      expect(command).toHaveBeenCalledWith("recorder/statistics_during_period", {
        start_time: "2026-06-01T00:00:00+02:00",
        statistic_ids: ["sensor.energy_total"],
        period: "day",
      });
      expect(payload(res)).toEqual({ count: 1, statistics: result });
    });

    it("forwards end_time, types and units", async () => {
      const command = vi.fn().mockResolvedValue({});
      const tools = collectTools(command);
      await tools.get("get_statistics")!({
        start_time: "2026-06-01T00:00:00Z",
        end_time: "2026-06-30T00:00:00Z",
        statistic_ids: ["sensor.a", "sensor.b"],
        period: "hour",
        types: ["change", "sum"],
        units: { energy: "kWh" },
      });
      expect(command).toHaveBeenCalledWith("recorder/statistics_during_period", {
        start_time: "2026-06-01T00:00:00Z",
        end_time: "2026-06-30T00:00:00Z",
        statistic_ids: ["sensor.a", "sensor.b"],
        period: "hour",
        types: ["change", "sum"],
        units: { energy: "kWh" },
      });
    });
  });

  describe("get_statistic_summary", () => {
    it("merges the aggregates with the statistic_id", async () => {
      const command = vi.fn().mockResolvedValue({ max: 5, mean: 3, min: 1, change: null });
      const tools = collectTools(command);
      const res = await tools.get("get_statistic_summary")!({
        statistic_id: "sensor.outdoor_temp",
        types: ["max", "mean", "min"],
        units: { temperature: "°F" },
        calendar: { period: "month", offset: -1 },
      });
      expect(command).toHaveBeenCalledWith("recorder/statistic_during_period", {
        statistic_id: "sensor.outdoor_temp",
        types: ["max", "mean", "min"],
        units: { temperature: "°F" },
        calendar: { period: "month", offset: -1 },
      });
      expect(payload(res)).toEqual({
        statistic_id: "sensor.outdoor_temp",
        max: 5,
        mean: 3,
        min: 1,
        change: null,
      });
    });

    it.each([
      ["fixed_period", { start_time: "2026-06-01T00:00:00Z", end_time: "2026-06-02T00:00:00Z" }],
      ["rolling_window", { duration: { hours: 24 }, offset: { days: -7 } }],
    ])("forwards a %s", async (key, value) => {
      const command = vi.fn().mockResolvedValue({ change: 2 });
      const tools = collectTools(command);
      await tools.get("get_statistic_summary")!({ statistic_id: "sensor.e", [key]: value });
      expect(command).toHaveBeenCalledWith("recorder/statistic_during_period", {
        statistic_id: "sensor.e",
        [key]: value,
      });
    });

    it("reports found: false when HA returns nothing", async () => {
      const tools = collectTools(vi.fn().mockResolvedValue({}));
      const p = payload(await tools.get("get_statistic_summary")!({ statistic_id: "sensor.nope" }));
      expect(p).toEqual({ statistic_id: "sensor.nope", found: false });
    });

    it("rejects more than one period definition", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("get_statistic_summary")!({
        statistic_id: "sensor.e",
        calendar: { period: "day" },
        rolling_window: { duration: { hours: 1 } },
      });
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("at most one");
    });
  });

  describe("validate_statistics", () => {
    it("counts affected statistics", async () => {
      const issues = {
        "sensor.energy_total": [{ type: "units_changed", data: { metadata_unit: "Wh" } }],
      };
      const command = vi.fn().mockResolvedValue(issues);
      const tools = collectTools(command);
      const res = await tools.get("validate_statistics")!({});
      expect(command).toHaveBeenCalledWith("recorder/validate_statistics");
      expect(payload(res)).toEqual({ count: 1, issues });
    });

    it("returns an empty envelope when everything is fine", async () => {
      const tools = collectTools(vi.fn().mockResolvedValue({}));
      expect(payload(await tools.get("validate_statistics")!({}))).toEqual({
        count: 0,
        issues: {},
      });
    });
  });

  it("refresh_statistics_issues sends update_statistics_issues", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("refresh_statistics_issues")!({});
    expect(command).toHaveBeenCalledWith("recorder/update_statistics_issues");
    expect(payload(res)).toEqual({ refreshed: true });
  });

  describe("clear_statistics", () => {
    it("clears everything for the ids when no range is given", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("clear_statistics")!({ statistic_ids: ["sensor.old"] });
      expect(command).toHaveBeenCalledWith("recorder/clear_statistics", {
        statistic_ids: ["sensor.old"],
      });
      expect(payload(res)).toEqual({ cleared: ["sensor.old"] });
    });

    it("sends a time range when both bounds are given", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("clear_statistics")!({
        statistic_ids: ["sensor.old"],
        start_time: "2026-06-01T00:00:00Z",
        end_time: "2026-06-02T00:00:00Z",
      });
      expect(command).toHaveBeenCalledWith("recorder/clear_statistics", {
        statistic_ids: ["sensor.old"],
        start_time: "2026-06-01T00:00:00Z",
        end_time: "2026-06-02T00:00:00Z",
      });
      expect(payload(res).start_time).toBe("2026-06-01T00:00:00Z");
    });

    it.each([{ start_time: "2026-06-01T00:00:00Z" }, { end_time: "2026-06-02T00:00:00Z" }])(
      "requires start_time and end_time together (%j)",
      async (range) => {
        const command = vi.fn();
        const tools = collectTools(command);
        const res = await tools.get("clear_statistics")!({
          statistic_ids: ["sensor.old"],
          ...range,
        });
        expect(command).not.toHaveBeenCalled();
        expect(res.isError).toBe(true);
        expect(res.content[0].text).toContain("together");
      },
    );
  });

  describe("update_statistics_metadata", () => {
    it("sends the unit and unit_class", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("update_statistics_metadata")!({
        statistic_id: "sensor.energy_total",
        unit_of_measurement: "kWh",
        unit_class: "energy",
      });
      expect(command).toHaveBeenCalledWith("recorder/update_statistics_metadata", {
        statistic_id: "sensor.energy_total",
        unit_of_measurement: "kWh",
        unit_class: "energy",
      });
      expect(payload(res)).toEqual({
        statistic_id: "sensor.energy_total",
        unit_of_measurement: "kWh",
        unit_class: "energy",
      });
    });

    it("omits unit_class when not given and forwards an explicit null", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      await tools.get("update_statistics_metadata")!({
        statistic_id: "sensor.x",
        unit_of_measurement: null,
      });
      expect(command).toHaveBeenLastCalledWith("recorder/update_statistics_metadata", {
        statistic_id: "sensor.x",
        unit_of_measurement: null,
      });
      await tools.get("update_statistics_metadata")!({
        statistic_id: "sensor.x",
        unit_of_measurement: null,
        unit_class: null,
      });
      expect(command).toHaveBeenLastCalledWith("recorder/update_statistics_metadata", {
        statistic_id: "sensor.x",
        unit_of_measurement: null,
        unit_class: null,
      });
    });
  });

  it("change_statistics_unit sends both units", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("change_statistics_unit")!({
      statistic_id: "sensor.energy_total",
      old_unit_of_measurement: "Wh",
      new_unit_of_measurement: "kWh",
    });
    expect(command).toHaveBeenCalledWith("recorder/change_statistics_unit", {
      statistic_id: "sensor.energy_total",
      new_unit_of_measurement: "kWh",
      old_unit_of_measurement: "Wh",
    });
    expect(payload(res)).toEqual({
      statistic_id: "sensor.energy_total",
      old_unit_of_measurement: "Wh",
      new_unit_of_measurement: "kWh",
      queued: true,
    });
  });

  describe("import_statistics", () => {
    const stats = [
      { start: "2026-06-01T00:00:00+02:00", state: 10, sum: 10 },
      { start: "2026-06-01T01:00:00+02:00", state: 11, sum: 11 },
    ];

    it("imports an entity statistic with source recorder and defaults the name to null", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("import_statistics")!({
        metadata: {
          statistic_id: "sensor.energy_total",
          source: "recorder",
          unit_of_measurement: "kWh",
          has_sum: true,
          mean_type: 0,
          unit_class: "energy",
        },
        stats,
      });
      expect(command).toHaveBeenCalledWith("recorder/import_statistics", {
        metadata: {
          statistic_id: "sensor.energy_total",
          source: "recorder",
          name: null,
          unit_of_measurement: "kWh",
          has_sum: true,
          mean_type: 0,
          unit_class: "energy",
        },
        stats,
      });
      expect(payload(res)).toEqual({
        statistic_id: "sensor.energy_total",
        rows: 2,
        queued: true,
      });
    });

    it("imports an external statistic whose source equals its domain", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      await tools.get("import_statistics")!({
        metadata: {
          statistic_id: "my_import:grid",
          source: "my_import",
          name: "Grid import",
          unit_of_measurement: "kWh",
          has_sum: true,
        },
        stats,
      });
      expect(command).toHaveBeenCalledWith("recorder/import_statistics", {
        metadata: {
          statistic_id: "my_import:grid",
          source: "my_import",
          name: "Grid import",
          unit_of_measurement: "kWh",
          has_sum: true,
        },
        stats,
      });
    });

    it("rejects an entity statistic with a source other than recorder", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("import_statistics")!({
        metadata: {
          statistic_id: "sensor.energy_total",
          source: "my_import",
          unit_of_measurement: "kWh",
          has_sum: true,
        },
        stats,
      });
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("'recorder'");
    });

    it("rejects an external statistic whose source differs from its domain", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("import_statistics")!({
        metadata: {
          statistic_id: "my_import:grid",
          source: "recorder",
          unit_of_measurement: "kWh",
          has_sum: true,
        },
        stats,
      });
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("'my_import'");
    });
  });

  it("adjust_sum_statistics sends the adjustment and its unit", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("adjust_sum_statistics")!({
      statistic_id: "sensor.energy_total",
      start_time: "2026-06-01T12:00:00+02:00",
      adjustment: -3.5,
      adjustment_unit_of_measurement: "kWh",
    });
    expect(command).toHaveBeenCalledWith("recorder/adjust_sum_statistics", {
      statistic_id: "sensor.energy_total",
      start_time: "2026-06-01T12:00:00+02:00",
      adjustment: -3.5,
      adjustment_unit_of_measurement: "kWh",
    });
    expect(payload(res).queued).toBe(true);
  });

  it("get_recorder_entity_options sends the entity", async () => {
    const command = vi.fn().mockResolvedValue({ recording_disabled_by: "user" });
    const tools = collectTools(command);
    const res = await tools.get("get_recorder_entity_options")!({ entity_id: "sensor.power" });
    expect(command).toHaveBeenCalledWith("recorder/entity_options/get", {
      entity_id: "sensor.power",
    });
    expect(payload(res)).toEqual({ recording_disabled_by: "user" });
  });

  it("propagates WebSocket errors as isError results", async () => {
    const command = vi
      .fn()
      .mockRejectedValue(new Error("Home Assistant WebSocket error: unknown_statistic_id"));
    const tools = collectTools(command);
    for (const [name, args] of [
      ["list_statistic_ids", {}],
      ["clear_statistics", { statistic_ids: ["sensor.x"] }],
      [
        "adjust_sum_statistics",
        {
          statistic_id: "sensor.x",
          start_time: "2026-06-01T00:00:00Z",
          adjustment: 1,
          adjustment_unit_of_measurement: null,
        },
      ],
    ] as [string, any][]) {
      const res = await tools.get(name)!(args);
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("unknown_statistic_id");
    }
  });
});
