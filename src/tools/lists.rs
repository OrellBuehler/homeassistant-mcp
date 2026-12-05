use crate::prelude::*;

fn calendar_entity() -> S {
    string().describe("Calendar entity_id, e.g. 'calendar.family'")
}

fn recurrence_id() -> S {
    string().optional().describe(
        "recurrence_id of one occurrence of a recurring event (from get_calendar_events). Omit to address the whole event.",
    )
}

fn recurrence_range() -> S {
    string().optional().describe(
        "Which occurrences with recurrence_id: 'THISANDFUTURE' for that occurrence and all later ones; omit for just that occurrence.",
    )
}

fn event_shape() -> Vec<(&'static str, S)> {
    vec![
        ("summary", string().describe("Event title")),
        (
            "start",
            string().describe(
                "Start: 'YYYY-MM-DD' for an all-day event, otherwise an ISO 8601 datetime like '2026-12-01T09:00:00' or '2026-12-01T09:00:00+01:00' (no offset = Home Assistant's time zone). Sent as dtstart.",
            ),
        ),
        (
            "end",
            string().describe(
                "End, same kind as start and with the same offset. Must be after start; for an all-day event it is the day after the last day (a one-day event ends the next day). Sent as dtend.",
            ),
        ),
        (
            "description",
            string().optional().describe("Event description"),
        ),
        ("location", string().optional().describe("Event location")),
        (
            "rrule",
            string().optional().describe(
                "Recurrence rule, e.g. 'FREQ=WEEKLY;BYDAY=MO'; FREQ must be DAILY, WEEKLY, MONTHLY or YEARLY",
            ),
        ),
    ]
}

fn build_event(args: &Args) -> Value {
    let mut event = Map::new();
    event.insert("dtstart".into(), json!(args.req("start")));
    event.insert("dtend".into(), json!(args.req("end")));
    event.insert("summary".into(), json!(args.req("summary")));
    for key in ["description", "location", "rrule"] {
        if let Some(v) = args.get(key) {
            event.insert(key.into(), v.clone());
        }
    }
    Value::Object(event)
}

fn todo_entity() -> S {
    string().describe("To-do list entity_id, e.g. 'todo.shopping_list'")
}

fn shopping_item_id() -> S {
    string().describe("The item 'id' from list_shopping_list_items")
}

fn recurrence(args: &Args, payload: &mut Map<String, Value>) {
    for key in ["recurrence_id", "recurrence_range"] {
        if let Some(v) = args.get(key) {
            payload.insert(key.into(), v.clone());
        }
    }
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_calendars",
        "List the calendar entities readable by the token (GET /api/calendars) as [{ name, entity_id }], sorted by name. Use the entity_id with get_calendar_events and the calendar event tools.",
        shape(vec![]),
        |ctx, _args| async move { ctx.client.get("/api/calendars").await },
    );

    r.tool(
        "get_calendar_events",
        "Get the events of a calendar entity between two instants (GET /api/calendars/{entity_id}?start=&end=). Returns [{ summary, start, end, description, location, uid, recurrence_id, rrule, status }] where start/end are { date } (all-day) or { dateTime } objects in Home Assistant's time zone. Calendar integrations return recurring events as individual occurrences. Both start and end are required; Home Assistant answers a missing or invalid range, start after end, or an entity that is not a calendar with a bare '400 Bad Request'.",
        shape(vec![
            ("entity_id", calendar_entity()),
            (
                "start",
                string().describe(
                    "Range start as ISO 8601 datetime, e.g. '2026-12-01T00:00:00+01:00' (no offset = Home Assistant's time zone)",
                ),
            ),
            (
                "end",
                string().describe(
                    "Range end as ISO 8601 datetime, e.g. '2026-12-08T00:00:00+01:00'",
                ),
            ),
        ]),
        |ctx, args| async move {
            let qs = Qs::new()
                .add("start", args.req("start"))
                .add("end", args.req("end"))
                .finish();
            ctx.client
                .get(&format!(
                    "/api/calendars/{}{qs}",
                    enc(args.req("entity_id"))
                ))
                .await
        },
    );

    r.tool(
        "create_calendar_event",
        "Create an event on a calendar entity via the calendar/event/create WebSocket command. Only calendars that support event creation work (e.g. Local Calendar); read-only calendars fail with 'Calendar does not support event creation'. Changes calendar data only, it does not control any device. Home Assistant returns no result for the new event, so call get_calendar_events afterwards to find its uid.",
        shape({
            let mut fields = vec![("entity_id", calendar_entity())];
            fields.extend(event_shape());
            fields
        }),
        |ctx, args| async move {
            let entity_id = args.req("entity_id");
            ctx.ws
                .command(
                    "calendar/event/create",
                    json!({"entity_id": entity_id, "event": build_event(&args)}),
                )
                .await?;
            Ok(json!({"entity_id": entity_id, "created": true}))
        },
    );

    r.tool(
        "update_calendar_event",
        "Update an event on a calendar entity via calendar/event/update. summary, start and end are always required (Home Assistant validates the full event), so read the event with get_calendar_events first and resend the unchanged fields; whether an omitted description/location/rrule is cleared or kept depends on the calendar integration. Only calendars that support event updates work. For one occurrence of a recurring event pass recurrence_id (and recurrence_range 'THISANDFUTURE' to also change all later ones). Get the uid from get_calendar_events.",
        shape({
            let mut fields = vec![
                ("entity_id", calendar_entity()),
                ("uid", string().describe("The event uid from get_calendar_events")),
                ("recurrence_id", recurrence_id()),
                ("recurrence_range", recurrence_range()),
            ];
            fields.extend(event_shape());
            fields
        }),
        |ctx, args| async move {
            let entity_id = args.req("entity_id");
            let uid = args.req("uid");
            let mut payload = Map::new();
            payload.insert("entity_id".into(), json!(entity_id));
            payload.insert("uid".into(), json!(uid));
            payload.insert("event".into(), build_event(&args));
            recurrence(&args, &mut payload);
            ctx.ws
                .command("calendar/event/update", Value::Object(payload))
                .await?;
            Ok(json!({"entity_id": entity_id, "uid": uid, "updated": true}))
        },
    );

    r.tool(
        "delete_calendar_event",
        "Delete an event from a calendar entity via calendar/event/delete. Only calendars that support event deletion work. Irreversible. For one occurrence of a recurring event pass recurrence_id (and recurrence_range 'THISANDFUTURE' to also delete all later ones); without recurrence_id the whole event is addressed. Get the uid from get_calendar_events.",
        shape(vec![
            ("entity_id", calendar_entity()),
            ("uid", string().describe("The event uid from get_calendar_events")),
            ("recurrence_id", recurrence_id()),
            ("recurrence_range", recurrence_range()),
        ]),
        |ctx, args| async move {
            let entity_id = args.req("entity_id");
            let uid = args.req("uid");
            let mut payload = Map::new();
            payload.insert("entity_id".into(), json!(entity_id));
            payload.insert("uid".into(), json!(uid));
            recurrence(&args, &mut payload);
            ctx.ws
                .command("calendar/event/delete", Value::Object(payload))
                .await?;
            Ok(json!({"entity_id": entity_id, "uid": uid, "deleted": true}))
        },
    );

    r.tool(
        "list_todo_items",
        "List the items of a to-do list entity via todo/item/list: { items: [{ uid, summary, status ('needs_action' or 'completed'), due, description, completed }] } in list order (empty fields are omitted). Find to-do entities with list_entities (domain 'todo'). Adding, renaming, completing and removing items are Home Assistant services (todo.add_item, todo.update_item, todo.remove_item, todo.remove_completed_items, todo.get_items), not WebSocket commands, so they are not part of this tool group.",
        shape(vec![("entity_id", todo_entity())]),
        |ctx, args| async move {
            ctx.ws
                .command_defined("todo/item/list", json!({"entity_id": args.req("entity_id")}))
                .await
        },
    );

    r.tool(
        "move_todo_item",
        "Move an item within a to-do list entity via todo/item/move, to the position right after previous_uid or to the first position when previous_uid is omitted. Only lists that support reordering work; others fail with 'To-do list does not support To-do item reordering'. Get uids from list_todo_items.",
        shape(vec![
            ("entity_id", todo_entity()),
            ("uid", string().describe("uid of the item to move")),
            (
                "previous_uid",
                string()
                    .optional()
                    .describe("uid of the item it should come after; omit to move it to the top"),
            ),
        ]),
        |ctx, args| async move {
            let entity_id = args.req("entity_id");
            let uid = args.req("uid");
            let mut payload = Map::new();
            payload.insert("entity_id".into(), json!(entity_id));
            payload.insert("uid".into(), json!(uid));
            if let Some(v) = args.get("previous_uid") {
                payload.insert("previous_uid".into(), v.clone());
            }
            ctx.ws
                .command("todo/item/move", Value::Object(payload))
                .await?;
            Ok(json!({"entity_id": entity_id, "uid": uid, "moved": true}))
        },
    );

    r.tool(
        "list_shopping_list_items",
        "List all items of the Shopping list integration via shopping_list/items: [{ id, name, complete }] in list order. Requires the Shopping list integration to be set up; the same list is also exposed as a to-do entity (typically todo.shopping_list, with uid = id and summary = name).",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("shopping_list/items", Value::Null).await },
    );

    r.tool(
        "add_shopping_list_item",
        "Add an item to the shopping list via shopping_list/items/add. Appends it as not complete and returns the new item { id, name, complete }. Does not de-duplicate: check list_shopping_list_items first if the name may already be on the list.",
        shape(vec![("name", string().describe("Item name, e.g. 'Milk'"))]),
        |ctx, args| async move {
            ctx.ws
                .command_defined("shopping_list/items/add", json!({"name": args.req("name")}))
                .await
        },
    );

    r.tool(
        "update_shopping_list_item",
        "Rename a shopping list item and/or tick it off or untick it via shopping_list/items/update. At least one of name or complete is required. Returns the updated item { id, name, complete }; an unknown id fails with 'Item not found'.",
        shape(vec![
            ("item_id", shopping_item_id()),
            ("name", string().optional().describe("New item name")),
            (
                "complete",
                boolean().optional().describe(
                    "true to mark the item as bought/completed, false to put it back on the list",
                ),
            ),
        ]),
        |ctx, args| async move {
            if !args.has("name") && !args.has("complete") {
                return Err(Error::new(
                    "Provide at least one of 'name' or 'complete' to update the item",
                ));
            }
            let mut payload = Map::new();
            payload.insert("item_id".into(), json!(args.req("item_id")));
            for key in ["name", "complete"] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            ctx.ws
                .command_defined("shopping_list/items/update", Value::Object(payload))
                .await
        },
    );

    r.tool(
        "remove_shopping_list_item",
        "Remove one item from the shopping list via shopping_list/items/remove. Returns the removed item { id, name, complete }; an unknown id fails with 'Item not found'. To drop every ticked-off item at once use clear_completed_shopping_items.",
        shape(vec![("item_id", shopping_item_id())]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(
                    "shopping_list/items/remove",
                    json!({"item_id": args.req("item_id")}),
                )
                .await
        },
    );

    r.tool(
        "clear_completed_shopping_items",
        "Remove all completed (ticked-off) items from the shopping list via shopping_list/items/clear. Irreversible; incomplete items are untouched. Check list_shopping_list_items first to see what will go.",
        shape(vec![]),
        |ctx, _args| async move {
            ctx.ws.command_bare("shopping_list/items/clear").await?;
            Ok(json!({"cleared": true}))
        },
    );

    r.tool(
        "reorder_shopping_list",
        "Reorder the shopping list via shopping_list/items/reorder: the items come out in the order of item_ids. item_ids must contain EVERY incomplete item (otherwise Home Assistant rejects it with 'doesn't contain all the unchecked shopping list items'); completed items may be omitted and are then appended at the end in their current order. An unknown id fails with 'One or more item id(s) not found'. To move a single item use move_todo_item on the shopping list's to-do entity instead.",
        shape(vec![(
            "item_ids",
            array(string()).describe(
                "Item ids from list_shopping_list_items in the desired order, first = top",
            ),
        )]),
        |ctx, args| async move {
            let item_ids = args.get("item_ids").cloned().unwrap_or(json!([]));
            let count = item_ids.as_array().map(Vec::len).unwrap_or(0);
            ctx.ws
                .command("shopping_list/items/reorder", json!({"item_ids": item_ids}))
                .await?;
            Ok(json!({"reordered": true, "count": count}))
        },
    );
}
