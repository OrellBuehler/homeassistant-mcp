import { describe, it, expect, vi } from "vitest";
import { z } from "zod";
import { registerHelperTools } from "../tools/helpers.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

const DOMAINS = [
  "input_boolean",
  "input_number",
  "input_text",
  "input_select",
  "input_datetime",
  "input_button",
  "counter",
  "timer",
  "schedule",
  "zone",
  "person",
  "tag",
];

function collectTools(command: any) {
  const tools = new Map<string, ToolHandler>();
  const schemas = new Map<string, z.ZodRawShape>();
  const server = {
    tool: (name: string, _desc: string, schema: z.ZodRawShape, handler: ToolHandler) => {
      tools.set(name, handler);
      schemas.set(name, schema);
    },
  };
  registerHelperTools(server as any, { command } as any);
  return { tools, schemas };
}

function payload(res: { content: { text: string }[] }) {
  return JSON.parse(res.content[0].text);
}

describe("helper tools", () => {
  it("registers the four generic tools", () => {
    const { tools } = collectTools(vi.fn());
    expect([...tools.keys()]).toEqual([
      "list_helpers",
      "create_helper",
      "update_helper",
      "delete_helper",
    ]);
  });

  it("accepts exactly the storage-collection helper domains", () => {
    const { schemas } = collectTools(vi.fn());
    for (const tool of ["list_helpers", "create_helper", "update_helper", "delete_helper"]) {
      const schema = z.object(schemas.get(tool)!);
      const base = { id: "x", config: {} };
      for (const domain of DOMAINS) {
        expect(schema.safeParse({ ...base, domain }).success).toBe(true);
      }
      for (const domain of ["light", "template", "group", "input_boolean/list", ""]) {
        expect(schema.safeParse({ ...base, domain }).success).toBe(false);
      }
      expect(schema.safeParse(base).success).toBe(false);
    }
  });

  it("update_helper and delete_helper require an id; create/update require a config", () => {
    const { schemas } = collectTools(vi.fn());
    expect(
      z.object(schemas.get("update_helper")!).safeParse({ domain: "zone", config: {} }).success,
    ).toBe(false);
    expect(
      z.object(schemas.get("update_helper")!).safeParse({ domain: "zone", id: "home" }).success,
    ).toBe(false);
    expect(z.object(schemas.get("delete_helper")!).safeParse({ domain: "zone" }).success).toBe(
      false,
    );
    expect(z.object(schemas.get("create_helper")!).safeParse({ domain: "zone" }).success).toBe(
      false,
    );
  });

  it.each(DOMAINS)("list_helpers sends %s/list and passes the items through", async (domain) => {
    const items = [{ id: "a", name: "A" }];
    const command = vi.fn().mockResolvedValue(items);
    const { tools } = collectTools(command);
    const res = await tools.get("list_helpers")!({ domain });
    expect(command).toHaveBeenCalledTimes(1);
    expect(command).toHaveBeenCalledWith(`${domain}/list`);
    expect(payload(res)).toEqual(items);
  });

  it("list_helpers passes the person storage/config split through", async () => {
    const result = {
      storage: [{ id: "orell", name: "Orell", device_trackers: ["device_tracker.phone"] }],
      config: [{ id: "guest", name: "Guest" }],
    };
    const command = vi.fn().mockResolvedValue(result);
    const { tools } = collectTools(command);
    const res = await tools.get("list_helpers")!({ domain: "person" });
    expect(command).toHaveBeenCalledWith("person/list");
    expect(payload(res)).toEqual(result);
  });

  it("list_helpers returns an empty list as-is", async () => {
    const command = vi.fn().mockResolvedValue([]);
    const { tools } = collectTools(command);
    const res = await tools.get("list_helpers")!({ domain: "counter" });
    expect(res.isError).toBeUndefined();
    expect(payload(res)).toEqual([]);
  });

  it("create_helper sends the config to <domain>/create and returns the created item", async () => {
    const created = { id: "vacation_mode", name: "Vacation mode", icon: "mdi:beach" };
    const command = vi.fn().mockResolvedValue(created);
    const { tools } = collectTools(command);
    const res = await tools.get("create_helper")!({
      domain: "input_boolean",
      config: { name: "Vacation mode", icon: "mdi:beach" },
    });
    expect(command).toHaveBeenCalledWith("input_boolean/create", {
      name: "Vacation mode",
      icon: "mdi:beach",
    });
    expect(payload(res)).toEqual(created);
  });

  it("create_helper forwards nested schedule and number configs unchanged", async () => {
    const command = vi.fn().mockResolvedValue({});
    const { tools } = collectTools(command);
    const schedule = {
      name: "Heating",
      monday: [{ from: "06:00:00", to: "08:00:00", data: { temp: 21 } }],
      sunday: [{ from: "08:00", to: "24:00:00" }],
    };
    await tools.get("create_helper")!({ domain: "schedule", config: schedule });
    expect(command).toHaveBeenLastCalledWith("schedule/create", schedule);
    await tools.get("create_helper")!({
      domain: "input_number",
      config: { name: "Target", min: 5, max: 30, step: 0.5, mode: "box" },
    });
    expect(command).toHaveBeenLastCalledWith("input_number/create", {
      name: "Target",
      min: 5,
      max: 30,
      step: 0.5,
      mode: "box",
    });
  });

  it("create_helper drops id and type keys so they cannot override the command", async () => {
    const command = vi.fn().mockResolvedValue({});
    const { tools } = collectTools(command);
    await tools.get("create_helper")!({
      domain: "counter",
      config: { id: "old", type: "evil/command", name: "Visitors" },
    });
    expect(command).toHaveBeenCalledWith("counter/create", { name: "Visitors" });
  });

  it("create_helper does not mutate the caller's config", async () => {
    const command = vi.fn().mockResolvedValue({});
    const { tools } = collectTools(command);
    const config = { id: "old", name: "Visitors" };
    await tools.get("create_helper")!({ domain: "counter", config });
    expect(config).toEqual({ id: "old", name: "Visitors" });
  });

  it("create_helper generates a tag_id for tags when none is given", async () => {
    const command = vi.fn().mockResolvedValue({ id: "x", name: "Door" });
    const { tools } = collectTools(command);
    await tools.get("create_helper")!({ domain: "tag", config: { name: "Door" } });
    const [type, sent] = command.mock.calls[0];
    expect(type).toBe("tag/create");
    expect(sent.name).toBe("Door");
    expect(sent.tag_id).toMatch(/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/);
  });

  it("create_helper keeps an explicit tag_id", async () => {
    const command = vi.fn().mockResolvedValue({});
    const { tools } = collectTools(command);
    await tools.get("create_helper")!({
      domain: "tag",
      config: { tag_id: "04-AB-CD", name: "Keys" },
    });
    expect(command).toHaveBeenCalledWith("tag/create", { tag_id: "04-AB-CD", name: "Keys" });
  });

  it("create_helper does not add a tag_id to other domains", async () => {
    const command = vi.fn().mockResolvedValue({});
    const { tools } = collectTools(command);
    await tools.get("create_helper")!({ domain: "zone", config: { name: "Work" } });
    expect(command).toHaveBeenCalledWith("zone/create", { name: "Work" });
  });

  it.each(DOMAINS)("update_helper sends the id as %s_id", async (domain) => {
    const updated = { id: "abc", name: "New" };
    const command = vi.fn().mockResolvedValue(updated);
    const { tools } = collectTools(command);
    const res = await tools.get("update_helper")!({ domain, id: "abc", config: { name: "New" } });
    expect(command).toHaveBeenCalledWith(`${domain}/update`, {
      name: "New",
      [`${domain}_id`]: "abc",
    });
    expect(payload(res)).toEqual(updated);
  });

  it("update_helper cannot be redirected by id, type or its own *_id key in the config", async () => {
    const command = vi.fn().mockResolvedValue({});
    const { tools } = collectTools(command);
    await tools.get("update_helper")!({
      domain: "input_select",
      id: "mode",
      config: {
        id: "mode",
        type: "evil/command",
        input_select_id: "other",
        name: "Mode",
        options: ["a", "b"],
      },
    });
    expect(command).toHaveBeenCalledWith("input_select/update", {
      name: "Mode",
      options: ["a", "b"],
      input_select_id: "mode",
    });
  });

  it("update_helper forwards a partial zone config and a person with device_trackers", async () => {
    const command = vi.fn().mockResolvedValue({});
    const { tools } = collectTools(command);
    await tools.get("update_helper")!({ domain: "zone", id: "work", config: { radius: 250 } });
    expect(command).toHaveBeenLastCalledWith("zone/update", { radius: 250, zone_id: "work" });
    await tools.get("update_helper")!({
      domain: "person",
      id: "orell",
      config: { name: "Orell", device_trackers: ["device_tracker.phone"], user_id: null },
    });
    expect(command).toHaveBeenLastCalledWith("person/update", {
      name: "Orell",
      device_trackers: ["device_tracker.phone"],
      user_id: null,
      person_id: "orell",
    });
  });

  it.each(DOMAINS)("delete_helper sends the id as %s_id and reports success", async (domain) => {
    const command = vi.fn().mockResolvedValue(null);
    const { tools } = collectTools(command);
    const res = await tools.get("delete_helper")!({ domain, id: "abc" });
    expect(command).toHaveBeenCalledWith(`${domain}/delete`, { [`${domain}_id`]: "abc" });
    expect(payload(res)).toEqual({ domain, id: "abc", deleted: true });
  });

  it("returns an MCP error when Home Assistant rejects the command", async () => {
    const command = vi
      .fn()
      .mockRejectedValue(
        new Error("Home Assistant WebSocket error: Unable to find input_boolean_id nope"),
      );
    const { tools } = collectTools(command);
    for (const [tool, args] of [
      ["list_helpers", { domain: "input_boolean" }],
      ["create_helper", { domain: "input_boolean", config: { name: "X" } }],
      ["update_helper", { domain: "input_boolean", id: "nope", config: { name: "X" } }],
      ["delete_helper", { domain: "input_boolean", id: "nope" }],
    ] as const) {
      const res = await tools.get(tool)!(args);
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Unable to find input_boolean_id nope");
    }
  });
});
