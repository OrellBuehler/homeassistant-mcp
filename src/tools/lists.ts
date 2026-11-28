import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { buildQS, ok, err } from "../hass/format.js";
import type { HassClient } from "../hass/rest.js";
import type { HassWsClient } from "../hass/ws.js";

const calendarEntity = z.string().describe("Calendar entity_id, e.g. 'calendar.family'");

const recurrenceId = z
  .string()
  .optional()
  .describe(
    "recurrence_id of one occurrence of a recurring event (from get_calendar_events). Omit to address the whole event.",
  );

const recurrenceRange = z
  .string()
  .optional()
  .describe(
    "Which occurrences with recurrence_id: 'THISANDFUTURE' for that occurrence and all later ones; omit for just that occurrence.",
  );

const eventShape = {
  summary: z.string().describe("Event title"),
  start: z
    .string()
    .describe(
      "Start: 'YYYY-MM-DD' for an all-day event, otherwise an ISO 8601 datetime like '2026-12-01T09:00:00' or '2026-12-01T09:00:00+01:00' (no offset = Home Assistant's time zone). Sent as dtstart.",
    ),
  end: z
    .string()
    .describe(
      "End, same kind as start and with the same offset. Must be after start; for an all-day event it is the day after the last day (a one-day event ends the next day). Sent as dtend.",
    ),
  description: z.string().optional().describe("Event description"),
  location: z.string().optional().describe("Event location"),
  rrule: z
    .string()
    .optional()
    .describe(
      "Recurrence rule, e.g. 'FREQ=WEEKLY;BYDAY=MO'; FREQ must be DAILY, WEEKLY, MONTHLY or YEARLY",
    ),
};

interface EventFields {
  summary: string;
  start: string;
  end: string;
  description?: string;
  location?: string;
  rrule?: string;
}

function buildEvent({ summary, start, end, description, location, rrule }: EventFields) {
  const event: Record<string, unknown> = { dtstart: start, dtend: end, summary };
  if (description !== undefined) event.description = description;
  if (location !== undefined) event.location = location;
  if (rrule !== undefined) event.rrule = rrule;
  return event;
}

const todoEntity = z.string().describe("To-do list entity_id, e.g. 'todo.shopping_list'");

const shoppingItemId = z.string().describe("The item 'id' from list_shopping_list_items");

export function registerListTools(server: McpServer, ws: HassWsClient, client: HassClient) {
  server.tool(
    "list_calendars",
    "List the calendar entities readable by the token (GET /api/calendars) as [{ name, entity_id }], sorted by name. Use the entity_id with get_calendar_events and the calendar event tools.",
    {},
    async () => {
      try {
        return ok(await client.fetch("/api/calendars"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_calendar_events",
    "Get the events of a calendar entity between two instants (GET /api/calendars/{entity_id}?start=&end=). Returns [{ summary, start, end, description, location, uid, recurrence_id, rrule, status }] where start/end are { date } (all-day) or { dateTime } objects in Home Assistant's time zone. Calendar integrations return recurring events as individual occurrences. Both start and end are required; Home Assistant answers a missing or invalid range, start after end, or an entity that is not a calendar with a bare '400 Bad Request'.",
    {
      entity_id: calendarEntity,
      start: z
        .string()
        .describe(
          "Range start as ISO 8601 datetime, e.g. '2026-12-01T00:00:00+01:00' (no offset = Home Assistant's time zone)",
        ),
      end: z.string().describe("Range end as ISO 8601 datetime, e.g. '2026-12-08T00:00:00+01:00'"),
    },
    async ({ entity_id, start, end }) => {
      try {
        return ok(
          await client.fetch(
            `/api/calendars/${encodeURIComponent(entity_id)}${buildQS({ start, end })}`,
          ),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_calendar_event",
    "Create an event on a calendar entity via the calendar/event/create WebSocket command. Only calendars that support event creation work (e.g. Local Calendar); read-only calendars fail with 'Calendar does not support event creation'. Changes calendar data only, it does not control any device. Home Assistant returns no result for the new event, so call get_calendar_events afterwards to find its uid.",
    {
      entity_id: calendarEntity,
      ...eventShape,
    },
    async ({ entity_id, ...fields }) => {
      try {
        const event = buildEvent(fields);
        await ws.command("calendar/event/create", { entity_id, event });
        return ok({ entity_id, created: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_calendar_event",
    "Update an event on a calendar entity via calendar/event/update. summary, start and end are always required (Home Assistant validates the full event), so read the event with get_calendar_events first and resend the unchanged fields; whether an omitted description/location/rrule is cleared or kept depends on the calendar integration. Only calendars that support event updates work. For one occurrence of a recurring event pass recurrence_id (and recurrence_range 'THISANDFUTURE' to also change all later ones). Get the uid from get_calendar_events.",
    {
      entity_id: calendarEntity,
      uid: z.string().describe("The event uid from get_calendar_events"),
      recurrence_id: recurrenceId,
      recurrence_range: recurrenceRange,
      ...eventShape,
    },
    async ({ entity_id, uid, recurrence_id, recurrence_range, ...fields }) => {
      try {
        const payload: Record<string, unknown> = { entity_id, uid, event: buildEvent(fields) };
        if (recurrence_id !== undefined) payload.recurrence_id = recurrence_id;
        if (recurrence_range !== undefined) payload.recurrence_range = recurrence_range;
        await ws.command("calendar/event/update", payload);
        return ok({ entity_id, uid, updated: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_calendar_event",
    "Delete an event from a calendar entity via calendar/event/delete. Only calendars that support event deletion work. Irreversible. For one occurrence of a recurring event pass recurrence_id (and recurrence_range 'THISANDFUTURE' to also delete all later ones); without recurrence_id the whole event is addressed. Get the uid from get_calendar_events.",
    {
      entity_id: calendarEntity,
      uid: z.string().describe("The event uid from get_calendar_events"),
      recurrence_id: recurrenceId,
      recurrence_range: recurrenceRange,
    },
    async ({ entity_id, uid, recurrence_id, recurrence_range }) => {
      try {
        const payload: Record<string, unknown> = { entity_id, uid };
        if (recurrence_id !== undefined) payload.recurrence_id = recurrence_id;
        if (recurrence_range !== undefined) payload.recurrence_range = recurrence_range;
        await ws.command("calendar/event/delete", payload);
        return ok({ entity_id, uid, deleted: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_todo_items",
    "List the items of a to-do list entity via todo/item/list: { items: [{ uid, summary, status ('needs_action' or 'completed'), due, description, completed }] } in list order (empty fields are omitted). Find to-do entities with list_entities (domain 'todo'). Adding, renaming, completing and removing items are Home Assistant services (todo.add_item, todo.update_item, todo.remove_item, todo.remove_completed_items, todo.get_items), not WebSocket commands, so they are not part of this tool group.",
    {
      entity_id: todoEntity,
    },
    async ({ entity_id }) => {
      try {
        return ok(await ws.command("todo/item/list", { entity_id }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "move_todo_item",
    "Move an item within a to-do list entity via todo/item/move, to the position right after previous_uid or to the first position when previous_uid is omitted. Only lists that support reordering work; others fail with 'To-do list does not support To-do item reordering'. Get uids from list_todo_items.",
    {
      entity_id: todoEntity,
      uid: z.string().describe("uid of the item to move"),
      previous_uid: z
        .string()
        .optional()
        .describe("uid of the item it should come after; omit to move it to the top"),
    },
    async ({ entity_id, uid, previous_uid }) => {
      try {
        const payload: Record<string, unknown> = { entity_id, uid };
        if (previous_uid !== undefined) payload.previous_uid = previous_uid;
        await ws.command("todo/item/move", payload);
        return ok({ entity_id, uid, moved: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_shopping_list_items",
    "List all items of the Shopping list integration via shopping_list/items: [{ id, name, complete }] in list order. Requires the Shopping list integration to be set up; the same list is also exposed as a to-do entity (typically todo.shopping_list, with uid = id and summary = name).",
    {},
    async () => {
      try {
        return ok(await ws.command("shopping_list/items"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "add_shopping_list_item",
    "Add an item to the shopping list via shopping_list/items/add. Appends it as not complete and returns the new item { id, name, complete }. Does not de-duplicate: check list_shopping_list_items first if the name may already be on the list.",
    {
      name: z.string().describe("Item name, e.g. 'Milk'"),
    },
    async ({ name }) => {
      try {
        return ok(await ws.command("shopping_list/items/add", { name }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_shopping_list_item",
    "Rename a shopping list item and/or tick it off or untick it via shopping_list/items/update. At least one of name or complete is required. Returns the updated item { id, name, complete }; an unknown id fails with 'Item not found'.",
    {
      item_id: shoppingItemId,
      name: z.string().optional().describe("New item name"),
      complete: z
        .boolean()
        .optional()
        .describe("true to mark the item as bought/completed, false to put it back on the list"),
    },
    async ({ item_id, name, complete }) => {
      try {
        if (name === undefined && complete === undefined) {
          throw new Error("Provide at least one of 'name' or 'complete' to update the item");
        }
        const payload: Record<string, unknown> = { item_id };
        if (name !== undefined) payload.name = name;
        if (complete !== undefined) payload.complete = complete;
        return ok(await ws.command("shopping_list/items/update", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "remove_shopping_list_item",
    "Remove one item from the shopping list via shopping_list/items/remove. Returns the removed item { id, name, complete }; an unknown id fails with 'Item not found'. To drop every ticked-off item at once use clear_completed_shopping_items.",
    {
      item_id: shoppingItemId,
    },
    async ({ item_id }) => {
      try {
        return ok(await ws.command("shopping_list/items/remove", { item_id }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "clear_completed_shopping_items",
    "Remove all completed (ticked-off) items from the shopping list via shopping_list/items/clear. Irreversible; incomplete items are untouched. Check list_shopping_list_items first to see what will go.",
    {},
    async () => {
      try {
        await ws.command("shopping_list/items/clear");
        return ok({ cleared: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "reorder_shopping_list",
    "Reorder the shopping list via shopping_list/items/reorder: the items come out in the order of item_ids. item_ids must contain EVERY incomplete item (otherwise Home Assistant rejects it with 'doesn't contain all the unchecked shopping list items'); completed items may be omitted and are then appended at the end in their current order. An unknown id fails with 'One or more item id(s) not found'. To move a single item use move_todo_item on the shopping list's to-do entity instead.",
    {
      item_ids: z
        .array(z.string())
        .describe("Item ids from list_shopping_list_items in the desired order, first = top"),
    },
    async ({ item_ids }) => {
      try {
        await ws.command("shopping_list/items/reorder", { item_ids });
        return ok({ reordered: true, count: item_ids.length });
      } catch (e) {
        return err(e);
      }
    },
  );
}
