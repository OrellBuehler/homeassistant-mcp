import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";
import { registerListTools } from "../tools/lists.js";
import { HassClient } from "../hass/rest.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any = vi.fn()) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerListTools(server as any, { command } as any, new HassClient("http://ha", "tok"));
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

describe("list tools", () => {
  let mockFetch: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    mockFetch = vi.fn();
    vi.stubGlobal("fetch", mockFetch);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("registers every calendar, to-do and shopping list tool", () => {
    const tools = collectTools();
    expect([...tools.keys()].sort()).toEqual([
      "add_shopping_list_item",
      "clear_completed_shopping_items",
      "create_calendar_event",
      "delete_calendar_event",
      "get_calendar_events",
      "list_calendars",
      "list_shopping_list_items",
      "list_todo_items",
      "move_todo_item",
      "remove_shopping_list_item",
      "reorder_shopping_list",
      "update_calendar_event",
      "update_shopping_list_item",
    ]);
  });

  it("list_calendars requests /api/calendars with the bearer token", async () => {
    const calendars = [
      { name: "Family", entity_id: "calendar.family" },
      { name: "Work", entity_id: "calendar.work" },
    ];
    mockFetch.mockResolvedValueOnce(mockJson(calendars));
    const tools = collectTools();
    const res = await tools.get("list_calendars")!({});
    expect(mockFetch).toHaveBeenCalledTimes(1);
    expect(mockFetch.mock.calls[0][0]).toBe("http://ha/api/calendars");
    expect(mockFetch.mock.calls[0][1].headers.Authorization).toBe("Bearer tok");
    expect(JSON.parse(res.content[0].text)).toEqual(calendars);
  });

  it("get_calendar_events builds the URL with encoded start and end", async () => {
    const events = [
      {
        summary: "Dentist",
        start: { dateTime: "2026-12-01T09:00:00+01:00" },
        end: { dateTime: "2026-12-01T10:00:00+01:00" },
        uid: "abc",
      },
    ];
    mockFetch.mockResolvedValueOnce(mockJson(events));
    const tools = collectTools();
    const res = await tools.get("get_calendar_events")!({
      entity_id: "calendar.family",
      start: "2026-12-01T00:00:00+01:00",
      end: "2026-12-08T00:00:00+01:00",
    });
    expect(mockFetch.mock.calls[0][0]).toBe(
      "http://ha/api/calendars/calendar.family?start=2026-12-01T00%3A00%3A00%2B01%3A00&end=2026-12-08T00%3A00%3A00%2B01%3A00",
    );
    expect(JSON.parse(res.content[0].text)).toEqual(events);
  });

  it("get_calendar_events surfaces HA's bare 400 as an MCP error", async () => {
    mockFetch.mockResolvedValueOnce({
      ok: false,
      status: 400,
      statusText: "Bad Request",
      text: () => Promise.resolve(""),
    });
    const tools = collectTools();
    const res = await tools.get("get_calendar_events")!({
      entity_id: "sensor.not_a_calendar",
      start: "2026-12-01T00:00:00",
      end: "2026-12-02T00:00:00",
    });
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("400");
  });

  it("create_calendar_event maps start/end to dtstart/dtend and sends only provided fields", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("create_calendar_event")!({
      entity_id: "calendar.family",
      summary: "Dentist",
      start: "2026-12-01T09:00:00",
      end: "2026-12-01T10:00:00",
    });
    expect(command).toHaveBeenCalledWith("calendar/event/create", {
      entity_id: "calendar.family",
      event: {
        dtstart: "2026-12-01T09:00:00",
        dtend: "2026-12-01T10:00:00",
        summary: "Dentist",
      },
    });
    expect(JSON.parse(res.content[0].text)).toEqual({
      entity_id: "calendar.family",
      created: true,
    });
  });

  it("create_calendar_event forwards description, location and rrule for an all-day event", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    await tools.get("create_calendar_event")!({
      entity_id: "calendar.family",
      summary: "Bins",
      start: "2026-12-01",
      end: "2026-12-02",
      description: "Put out the green bin",
      location: "Street",
      rrule: "FREQ=WEEKLY;BYDAY=TU",
    });
    expect(command).toHaveBeenCalledWith("calendar/event/create", {
      entity_id: "calendar.family",
      event: {
        dtstart: "2026-12-01",
        dtend: "2026-12-02",
        summary: "Bins",
        description: "Put out the green bin",
        location: "Street",
        rrule: "FREQ=WEEKLY;BYDAY=TU",
      },
    });
  });

  it("update_calendar_event sends the full event under event", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("update_calendar_event")!({
      entity_id: "calendar.family",
      uid: "abc",
      summary: "Dentist (moved)",
      start: "2026-12-02T09:00:00",
      end: "2026-12-02T10:00:00",
      location: "Clinic",
    });
    expect(command).toHaveBeenCalledWith("calendar/event/update", {
      entity_id: "calendar.family",
      uid: "abc",
      event: {
        dtstart: "2026-12-02T09:00:00",
        dtend: "2026-12-02T10:00:00",
        summary: "Dentist (moved)",
        location: "Clinic",
      },
    });
    expect(JSON.parse(res.content[0].text)).toEqual({
      entity_id: "calendar.family",
      uid: "abc",
      updated: true,
    });
  });

  it("update_calendar_event forwards recurrence_id and recurrence_range", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    await tools.get("update_calendar_event")!({
      entity_id: "calendar.family",
      uid: "abc",
      recurrence_id: "20261208T090000",
      recurrence_range: "THISANDFUTURE",
      summary: "Standup",
      start: "2026-12-08T09:30:00",
      end: "2026-12-08T09:45:00",
    });
    expect(command).toHaveBeenCalledWith("calendar/event/update", {
      entity_id: "calendar.family",
      uid: "abc",
      recurrence_id: "20261208T090000",
      recurrence_range: "THISANDFUTURE",
      event: {
        dtstart: "2026-12-08T09:30:00",
        dtend: "2026-12-08T09:45:00",
        summary: "Standup",
      },
    });
  });

  it("delete_calendar_event sends entity_id and uid only by default", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("delete_calendar_event")!({
      entity_id: "calendar.family",
      uid: "abc",
    });
    expect(command).toHaveBeenCalledWith("calendar/event/delete", {
      entity_id: "calendar.family",
      uid: "abc",
    });
    expect(JSON.parse(res.content[0].text)).toEqual({
      entity_id: "calendar.family",
      uid: "abc",
      deleted: true,
    });
  });

  it("delete_calendar_event forwards recurrence_id and recurrence_range", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    await tools.get("delete_calendar_event")!({
      entity_id: "calendar.family",
      uid: "abc",
      recurrence_id: "20261208T090000",
      recurrence_range: "THISANDFUTURE",
    });
    expect(command).toHaveBeenCalledWith("calendar/event/delete", {
      entity_id: "calendar.family",
      uid: "abc",
      recurrence_id: "20261208T090000",
      recurrence_range: "THISANDFUTURE",
    });
  });

  it("list_todo_items passes the items through", async () => {
    const command = vi.fn().mockResolvedValue({
      items: [
        { uid: "u1", summary: "Milk", status: "needs_action" },
        { uid: "u2", summary: "Eggs", status: "completed", completed: "2026-11-28T10:00:00+00:00" },
      ],
    });
    const tools = collectTools(command);
    const res = await tools.get("list_todo_items")!({ entity_id: "todo.shopping_list" });
    expect(command).toHaveBeenCalledWith("todo/item/list", { entity_id: "todo.shopping_list" });
    const payload = JSON.parse(res.content[0].text);
    expect(payload.items).toHaveLength(2);
    expect(payload.items[1].status).toBe("completed");
  });

  it("move_todo_item sends previous_uid when given", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("move_todo_item")!({
      entity_id: "todo.shopping_list",
      uid: "u2",
      previous_uid: "u1",
    });
    expect(command).toHaveBeenCalledWith("todo/item/move", {
      entity_id: "todo.shopping_list",
      uid: "u2",
      previous_uid: "u1",
    });
    expect(JSON.parse(res.content[0].text)).toEqual({
      entity_id: "todo.shopping_list",
      uid: "u2",
      moved: true,
    });
  });

  it("move_todo_item omits previous_uid to move to the top", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    await tools.get("move_todo_item")!({ entity_id: "todo.shopping_list", uid: "u2" });
    expect(command).toHaveBeenCalledWith("todo/item/move", {
      entity_id: "todo.shopping_list",
      uid: "u2",
    });
  });

  it("list_shopping_list_items calls shopping_list/items", async () => {
    const items = [
      { id: "a1", name: "Milk", complete: false },
      { id: "a2", name: "Eggs", complete: true },
    ];
    const command = vi.fn().mockResolvedValue(items);
    const tools = collectTools(command);
    const res = await tools.get("list_shopping_list_items")!({});
    expect(command).toHaveBeenCalledWith("shopping_list/items");
    expect(JSON.parse(res.content[0].text)).toEqual(items);
  });

  it("add_shopping_list_item sends the name and returns the new item", async () => {
    const command = vi.fn().mockResolvedValue({ id: "a3", name: "Bread", complete: false });
    const tools = collectTools(command);
    const res = await tools.get("add_shopping_list_item")!({ name: "Bread" });
    expect(command).toHaveBeenCalledWith("shopping_list/items/add", { name: "Bread" });
    expect(JSON.parse(res.content[0].text)).toEqual({ id: "a3", name: "Bread", complete: false });
  });

  it("update_shopping_list_item sends only the provided fields", async () => {
    const command = vi.fn().mockResolvedValue({ id: "a1", name: "Milk", complete: true });
    const tools = collectTools(command);
    const res = await tools.get("update_shopping_list_item")!({ item_id: "a1", complete: true });
    expect(command).toHaveBeenCalledWith("shopping_list/items/update", {
      item_id: "a1",
      complete: true,
    });
    expect(JSON.parse(res.content[0].text).complete).toBe(true);
  });

  it("update_shopping_list_item forwards name and complete false", async () => {
    const command = vi.fn().mockResolvedValue({});
    const tools = collectTools(command);
    await tools.get("update_shopping_list_item")!({
      item_id: "a1",
      name: "Oat milk",
      complete: false,
    });
    expect(command).toHaveBeenCalledWith("shopping_list/items/update", {
      item_id: "a1",
      name: "Oat milk",
      complete: false,
    });
  });

  it("update_shopping_list_item requires name or complete", async () => {
    const command = vi.fn();
    const tools = collectTools(command);
    const res = await tools.get("update_shopping_list_item")!({ item_id: "a1" });
    expect(command).not.toHaveBeenCalled();
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("at least one");
  });

  it("remove_shopping_list_item sends the item_id and returns the removed item", async () => {
    const command = vi.fn().mockResolvedValue({ id: "a1", name: "Milk", complete: false });
    const tools = collectTools(command);
    const res = await tools.get("remove_shopping_list_item")!({ item_id: "a1" });
    expect(command).toHaveBeenCalledWith("shopping_list/items/remove", { item_id: "a1" });
    expect(JSON.parse(res.content[0].text)).toEqual({ id: "a1", name: "Milk", complete: false });
  });

  it("clear_completed_shopping_items sends no payload", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("clear_completed_shopping_items")!({});
    expect(command).toHaveBeenCalledWith("shopping_list/items/clear");
    expect(JSON.parse(res.content[0].text)).toEqual({ cleared: true });
  });

  it("reorder_shopping_list sends the item_ids in order", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("reorder_shopping_list")!({ item_ids: ["a2", "a1"] });
    expect(command).toHaveBeenCalledWith("shopping_list/items/reorder", {
      item_ids: ["a2", "a1"],
    });
    expect(JSON.parse(res.content[0].text)).toEqual({ reordered: true, count: 2 });
  });

  it("returns an MCP error when a websocket command rejects", async () => {
    const command = vi
      .fn()
      .mockRejectedValue(new Error("Home Assistant WebSocket error: Item not found"));
    const tools = collectTools(command);
    const res = await tools.get("remove_shopping_list_item")!({ item_id: "nope" });
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("Item not found");
  });

  it("returns an MCP error when a calendar websocket command rejects", async () => {
    const command = vi
      .fn()
      .mockRejectedValue(
        new Error("Home Assistant WebSocket error: Calendar does not support event creation"),
      );
    const tools = collectTools(command);
    const res = await tools.get("create_calendar_event")!({
      entity_id: "calendar.holidays",
      summary: "x",
      start: "2026-12-01",
      end: "2026-12-02",
    });
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("does not support event creation");
  });
});
