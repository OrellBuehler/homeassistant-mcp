use crate::prelude::*;

fn fields_of(config: Option<&Value>) -> Map<String, Value> {
    let mut fields = Map::new();
    if let Some(Value::Object(map)) = config {
        for (k, v) in map {
            if k != "id" && k != "type" {
                fields.insert(k.clone(), v.clone());
            }
        }
    }
    fields
}

fn uuid() -> String {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut bytes = [0u8; 16];
    for chunk in bytes.chunks_mut(8) {
        let n = RandomState::new().build_hasher().finish();
        chunk.copy_from_slice(&n.to_le_bytes());
    }
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        hex[0..4].concat(),
        hex[4..6].concat(),
        hex[6..8].concat(),
        hex[8..10].concat(),
        hex[10..16].concat()
    )
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_helpers",
        "List the UI-managed (storage) helpers of one domain via the WebSocket API (<domain>/list, e.g. input_boolean/list). Each item has an 'id' — the storage id that update_helper and delete_helper take; it is NOT the entity_id, which Home Assistant derives from the name — plus its config fields. Helpers defined in YAML are not listed and cannot be edited through this API (for 'person' the result is {storage: [...], config: [...]} where 'config' holds the read-only YAML persons). Config-entry based helpers (template, group, utility_meter, derivative, threshold, min_max, ...) are created through config flows and are not covered by these tools.",
        shape(vec![(
            "domain",
            string_enum(&[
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
            ])
            .describe("Helper domain: input_boolean, input_number, input_text, input_select, input_datetime, input_button, counter, timer, schedule, zone, person or tag"),
        )]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(&format!("{}/list", args.req("domain")), Value::Null)
                .await
        },
    );

    r.tool(
        "create_helper",
        "Create a UI-managed helper via the WebSocket API (<domain>/create, requires an admin token). Home Assistant validates the config, stores it and creates the entity automatically; the item id is generated from the name (slugified, suffixed _2, _3 on collision) and returned with the stored config. Config authoring only — it does not control any device. Config fields per domain (* = required, Home Assistant validates the rest):\n- input_boolean: name*, initial (bool), icon\n- input_button: name*, icon\n- input_text: name*, min (0-255, default 0), max (1-255, default 100), initial, pattern (regex), mode ('text'|'password'), unit_of_measurement, icon\n- input_number: name*, min*, max* (min < max), initial, step (default 1), mode ('slider'|'box'), unit_of_measurement, device_class, icon\n- input_select: name*, options* (non-empty list of unique strings), initial (one of options), icon\n- input_datetime: name*, has_date, has_time (default false; at least one must be true), initial (string), icon\n- counter: name*, initial (int, default 0), minimum, maximum (int or null), step (positive int, default 1), restore (default true), icon\n- timer: name*, duration ('HH:MM:SS' or seconds, default 0), restore (default false), icon\n- schedule: name*, icon, and monday..sunday: a list of {from: 'HH:MM[:SS]', to: 'HH:MM[:SS]' ('24:00:00' allowed), data?: {key: bool|string|number}} ranges that must not overlap\n- zone: name*, latitude*, longitude*, radius (metres, default 100), passive (default false), icon\n- person: name*, user_id (HA user id or null), device_trackers (list of device_tracker.* entity ids), picture\n- tag: tag_id (any unique string, e.g. the NFC tag's id; a UUID is generated if omitted), name, description, last_scanned (ISO datetime), device_id\nConfig-entry based helpers (template, group, utility_meter, derivative, threshold, min_max, ...) are created through config flows and are not covered by these tools.",
        shape(vec![
            (
                "domain",
                string_enum(&[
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
                ])
                .describe("Helper domain: input_boolean, input_number, input_text, input_select, input_datetime, input_button, counter, timer, schedule, zone, person or tag"),
            ),
            (
                "config",
                record().describe(
                    "Helper config for the chosen domain, e.g. {name: 'Vacation mode', icon: 'mdi:beach'} for input_boolean. 'id' and 'type' keys are ignored.",
                ),
            ),
        ]),
        |ctx, args| async move {
            let domain = args.req("domain");
            let mut payload = fields_of(args.get("config"));
            if domain == "tag" && !payload.contains_key("tag_id") {
                payload.insert("tag_id".into(), json!(uuid()));
            }
            ctx.ws
                .command_defined(&format!("{domain}/create"), Value::Object(payload))
                .await
        },
    );

    r.tool(
        "update_helper",
        "Update a UI-managed helper via the WebSocket API (<domain>/update, requires an admin token). The item id cannot change. Update semantics differ by domain: input_*, counter, timer and schedule REPLACE the stored config (required fields must be sent again and omitted optional fields revert to their defaults), so call list_helpers first and send back the full modified config. zone and tag MERGE: only the fields you send change. person merges too, EXCEPT device_trackers, which is reset to [] when omitted — always resend it. Returns the updated item. Config fields per domain (* = required on create):\n- input_boolean: name*, initial (bool), icon\n- input_button: name*, icon\n- input_text: name*, min (0-255, default 0), max (1-255, default 100), initial, pattern (regex), mode ('text'|'password'), unit_of_measurement, icon\n- input_number: name*, min*, max* (min < max), initial, step (default 1), mode ('slider'|'box'), unit_of_measurement, device_class, icon\n- input_select: name*, options* (non-empty list of unique strings), initial (one of options), icon\n- input_datetime: name*, has_date, has_time (default false; at least one must be true), initial (string), icon\n- counter: name*, initial (int, default 0), minimum, maximum (int or null), step (positive int, default 1), restore (default true), icon\n- timer: name*, duration ('HH:MM:SS' or seconds, default 0), restore (default false), icon\n- schedule: name*, icon, and monday..sunday: a list of {from: 'HH:MM[:SS]', to: 'HH:MM[:SS]' ('24:00:00' allowed), data?: {key: bool|string|number}} ranges that must not overlap\n- zone: name*, latitude*, longitude*, radius (metres, default 100), passive (default false), icon\n- person: name*, user_id (HA user id or null), device_trackers (list of device_tracker.* entity ids), picture\n- tag: tag_id (any unique string, e.g. the NFC tag's id; a UUID is generated if omitted), name, description, last_scanned (ISO datetime), device_id",
        shape(vec![
            (
                "domain",
                string_enum(&[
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
                ])
                .describe("Helper domain: input_boolean, input_number, input_text, input_select, input_datetime, input_button, counter, timer, schedule, zone, person or tag"),
            ),
            (
                "id",
                string().describe(
                    "The helper's storage id — the 'id' field from list_helpers, not its entity_id",
                ),
            ),
            (
                "config",
                record().describe(
                    "Helper config (see the field list; full config for input_*/counter/timer/schedule, changed fields for zone/tag/person). 'id' and 'type' keys are ignored.",
                ),
            ),
        ]),
        |ctx, args| async move {
            let domain = args.req("domain");
            let mut payload = fields_of(args.get("config"));
            payload.insert(format!("{domain}_id"), json!(args.req("id")));
            ctx.ws
                .command_defined(&format!("{domain}/update"), Value::Object(payload))
                .await
        },
    );

    r.tool(
        "delete_helper",
        "Delete a UI-managed helper via the WebSocket API (<domain>/delete, requires an admin token). Its entity is removed from the entity registry too; automations, scripts and dashboards that reference it are NOT updated. Only helpers listed by list_helpers can be deleted — YAML-defined ones cannot.",
        shape(vec![
            (
                "domain",
                string_enum(&[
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
                ])
                .describe("Helper domain: input_boolean, input_number, input_text, input_select, input_datetime, input_button, counter, timer, schedule, zone, person or tag"),
            ),
            (
                "id",
                string().describe(
                    "The helper's storage id — the 'id' field from list_helpers, not its entity_id",
                ),
            ),
        ]),
        |ctx, args| async move {
            let domain = args.req("domain");
            let id = args.req("id");
            let mut payload = Map::new();
            payload.insert(format!("{domain}_id"), json!(id));
            ctx.ws
                .command(&format!("{domain}/delete"), Value::Object(payload))
                .await?;
            Ok(json!({"domain": domain, "id": id, "deleted": true}))
        },
    );
}
