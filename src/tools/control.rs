use crate::prelude::*;

fn put(map: &mut Map<String, Value>, args: &Args, key: &str) {
    if let Some(v) = args.get(key) {
        map.insert(key.to_string(), v.clone());
    }
}

fn or_empty(args: &Args, key: &str) -> Value {
    args.get(key).cloned().unwrap_or_else(|| json!({}))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "call_service",
        "Call a Home Assistant service/action (POST /api/services/{domain}/{service}) — this CONTROLS DEVICES and runs for real (lights switch, covers move, notifications send). Put the target (entity_id / device_id / area_id / label_id) and the service fields together in 'data'. Returns the states that changed during the call; set return_response for services that return data (e.g. weather.get_forecasts, calendar.get_events), which then returns { changed_states, service_response }. Use list_services to discover services and their fields.",
        shape(vec![
            ("domain", string().describe("Service domain, e.g. 'light'")),
            ("service", string().describe("Service name, e.g. 'turn_on'")),
            (
                "data",
                record().optional().describe(
                    "Service data including the target, e.g. { entity_id: 'light.kitchen' }",
                ),
            ),
            (
                "return_response",
                boolean().optional().describe(
                    "Request the service response; required for response-only services",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut path = format!(
                "/api/services/{}/{}",
                enc(args.req("domain")),
                enc(args.req("service"))
            );
            if args.bool("return_response") == Some(true) {
                path.push_str("?return_response");
            }
            ctx.client.post(&path, Some(&or_empty(&args, "data"))).await
        },
    );

    r.tool(
        "set_state",
        "Set or create an entity's state in the state machine (POST /api/states/{entity_id}). This only overwrites Home Assistant's representation — it does NOT talk to the device, and an integration-backed entity overwrites it again on its next update. Useful for testing automations against a state or for virtual entities. Attributes are replaced, not merged. Returns the stored state.",
        shape(vec![
            ("entity_id", string().describe("Entity to set, e.g. 'sensor.test_temperature'")),
            ("state", string().describe("New state value")),
            ("attributes", record().optional().describe("Full attribute set to store")),
            (
                "force_update",
                boolean().optional().describe(
                    "Fire state_changed even if the state and attributes are unchanged",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut body = Map::new();
            body.insert("state".into(), json!(args.req("state")));
            put(&mut body, &args, "attributes");
            put(&mut body, &args, "force_update");
            ctx.client
                .post(
                    &format!("/api/states/{}", enc(args.req("entity_id"))),
                    Some(&Value::Object(body)),
                )
                .await
        },
    );

    r.tool(
        "delete_state",
        "Remove an entity's state from the state machine (DELETE /api/states/{entity_id}). This does not delete the entity from the registry or its integration — an integration-backed entity reappears on its next update. Meant for cleaning up states created with set_state.",
        shape(vec![("entity_id", string().describe("Entity whose state to remove"))]),
        |ctx, args| async move {
            ctx.client
                .delete(&format!("/api/states/{}", enc(args.req("entity_id"))))
                .await
        },
    );

    r.tool(
        "fire_event",
        "Fire an event on the Home Assistant event bus (POST /api/events/{event_type}). Any automation or integration listening for that event type reacts for real. Useful for testing event-triggered automations.",
        shape(vec![
            ("event_type", string().describe("Event type to fire, e.g. 'my_custom_event'")),
            ("event_data", record().optional().describe("Event data object")),
        ]),
        |ctx, args| async move {
            ctx.client
                .post(
                    &format!("/api/events/{}", enc(args.req("event_type"))),
                    Some(&or_empty(&args, "event_data")),
                )
                .await
        },
    );

    r.tool(
        "handle_intent",
        "Handle an intent (POST /api/intent/handle), e.g. HassTurnOn with slot data — this can control devices. Requires the 'intent' integration. Returns the intent response.",
        shape(vec![
            ("name", string().describe("Intent name, e.g. 'HassTurnOn'")),
            ("data", record().optional().describe("Slot values, e.g. { name: 'Kitchen light' }")),
            ("language", string().optional().describe("Language code, e.g. 'en'")),
            (
                "assistant",
                string().nullable().optional().describe("Assistant id, e.g. 'conversation'"),
            ),
            (
                "device_id",
                string().nullable().optional().describe("Device the intent originates from"),
            ),
        ]),
        |ctx, args| async move {
            let mut body = Map::new();
            body.insert("name".into(), json!(args.req("name")));
            for key in ["data", "language", "assistant", "device_id"] {
                put(&mut body, &args, key);
            }
            ctx.client
                .post("/api/intent/handle", Some(&Value::Object(body)))
                .await
        },
    );

    r.tool(
        "execute_script",
        "Run an ad-hoc action sequence via the WebSocket API (execute_script) — the same syntax as an automation's 'actions' list, executed immediately and for real. Use it to test a sequence before saving it in an automation or script. Returns the script's response variable, if any. Sequences that run longer than the WebSocket timeout report a timeout although they keep running.",
        shape(vec![
            (
                "sequence",
                array(record()).min(1).describe(
                    "Action list, e.g. [{ action: 'light.turn_on', target: { entity_id: 'light.x' } }]",
                ),
            ),
            ("variables", record().optional().describe("Variables available to the sequence")),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            put(&mut payload, &args, "sequence");
            put(&mut payload, &args, "variables");
            ctx.ws
                .command_defined("execute_script", Value::Object(payload))
                .await
        },
    );

    r.tool(
        "process_conversation",
        "Send a sentence to a conversation agent via the WebSocket API (conversation/process), as if spoken to Assist — the agent may control devices. Returns the agent's response and the conversation_id to continue the dialogue.",
        shape(vec![
            ("text", string().describe("Sentence to process, e.g. 'turn on the kitchen light'")),
            (
                "conversation_id",
                string().nullable().optional().describe("Continue this conversation"),
            ),
            ("language", string().optional().describe("Language code, e.g. 'en'")),
            (
                "agent_id",
                string().optional().describe(
                    "Conversation agent entity_id; defaults to the built-in agent",
                ),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            payload.insert("text".into(), json!(args.req("text")));
            for key in ["conversation_id", "language", "agent_id"] {
                put(&mut payload, &args, key);
            }
            ctx.ws
                .command_defined("conversation/process", Value::Object(payload))
                .await
        },
    );
}
