import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err } from "../hass/format.js";
import type { HassClient } from "../hass/rest.js";
import type { HassWsClient } from "../hass/ws.js";

const json = (body: unknown) => ({ method: "POST", body: JSON.stringify(body) });

export function registerControlTools(server: McpServer, client: HassClient, ws: HassWsClient) {
  server.tool(
    "call_service",
    "Call a Home Assistant service/action (POST /api/services/{domain}/{service}) — this CONTROLS DEVICES and runs for real (lights switch, covers move, notifications send). Put the target (entity_id / device_id / area_id / label_id) and the service fields together in 'data'. Returns the states that changed during the call; set return_response for services that return data (e.g. weather.get_forecasts, calendar.get_events), which then returns { changed_states, service_response }. Use list_services to discover services and their fields.",
    {
      domain: z.string().describe("Service domain, e.g. 'light'"),
      service: z.string().describe("Service name, e.g. 'turn_on'"),
      data: z
        .record(z.unknown())
        .optional()
        .describe("Service data including the target, e.g. { entity_id: 'light.kitchen' }"),
      return_response: z
        .boolean()
        .optional()
        .describe("Request the service response; required for response-only services"),
    },
    async ({ domain, service, data, return_response }) => {
      try {
        const path = `/api/services/${encodeURIComponent(domain)}/${encodeURIComponent(service)}`;
        return ok(
          await client.fetch(
            `${path}${return_response ? "?return_response" : ""}`,
            json(data ?? {}),
          ),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_state",
    "Set or create an entity's state in the state machine (POST /api/states/{entity_id}). This only overwrites Home Assistant's representation — it does NOT talk to the device, and an integration-backed entity overwrites it again on its next update. Useful for testing automations against a state or for virtual entities. Attributes are replaced, not merged. Returns the stored state.",
    {
      entity_id: z.string().describe("Entity to set, e.g. 'sensor.test_temperature'"),
      state: z.string().describe("New state value"),
      attributes: z.record(z.unknown()).optional().describe("Full attribute set to store"),
      force_update: z
        .boolean()
        .optional()
        .describe("Fire state_changed even if the state and attributes are unchanged"),
    },
    async ({ entity_id, state, attributes, force_update }) => {
      try {
        const body: Record<string, unknown> = { state };
        if (attributes !== undefined) body.attributes = attributes;
        if (force_update !== undefined) body.force_update = force_update;
        return ok(await client.fetch(`/api/states/${encodeURIComponent(entity_id)}`, json(body)));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_state",
    "Remove an entity's state from the state machine (DELETE /api/states/{entity_id}). This does not delete the entity from the registry or its integration — an integration-backed entity reappears on its next update. Meant for cleaning up states created with set_state.",
    {
      entity_id: z.string().describe("Entity whose state to remove"),
    },
    async ({ entity_id }) => {
      try {
        return ok(
          await client.fetch(`/api/states/${encodeURIComponent(entity_id)}`, { method: "DELETE" }),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "fire_event",
    "Fire an event on the Home Assistant event bus (POST /api/events/{event_type}). Any automation or integration listening for that event type reacts for real. Useful for testing event-triggered automations.",
    {
      event_type: z.string().describe("Event type to fire, e.g. 'my_custom_event'"),
      event_data: z.record(z.unknown()).optional().describe("Event data object"),
    },
    async ({ event_type, event_data }) => {
      try {
        return ok(
          await client.fetch(
            `/api/events/${encodeURIComponent(event_type)}`,
            json(event_data ?? {}),
          ),
        );
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "handle_intent",
    "Handle an intent (POST /api/intent/handle), e.g. HassTurnOn with slot data — this can control devices. Requires the 'intent' integration. Returns the intent response.",
    {
      name: z.string().describe("Intent name, e.g. 'HassTurnOn'"),
      data: z
        .record(z.unknown())
        .optional()
        .describe("Slot values, e.g. { name: 'Kitchen light' }"),
      language: z.string().optional().describe("Language code, e.g. 'en'"),
      assistant: z.string().nullable().optional().describe("Assistant id, e.g. 'conversation'"),
      device_id: z.string().nullable().optional().describe("Device the intent originates from"),
    },
    async ({ name, data, language, assistant, device_id }) => {
      try {
        const body: Record<string, unknown> = { name };
        if (data !== undefined) body.data = data;
        if (language !== undefined) body.language = language;
        if (assistant !== undefined) body.assistant = assistant;
        if (device_id !== undefined) body.device_id = device_id;
        return ok(await client.fetch("/api/intent/handle", json(body)));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "execute_script",
    "Run an ad-hoc action sequence via the WebSocket API (execute_script) — the same syntax as an automation's 'actions' list, executed immediately and for real. Use it to test a sequence before saving it in an automation or script. Returns the script's response variable, if any. Sequences that run longer than the WebSocket timeout report a timeout although they keep running.",
    {
      sequence: z
        .array(z.record(z.unknown()))
        .min(1)
        .describe(
          "Action list, e.g. [{ action: 'light.turn_on', target: { entity_id: 'light.x' } }]",
        ),
      variables: z.record(z.unknown()).optional().describe("Variables available to the sequence"),
    },
    async ({ sequence, variables }) => {
      try {
        const payload: Record<string, unknown> = { sequence };
        if (variables !== undefined) payload.variables = variables;
        return ok(await ws.command("execute_script", payload));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "process_conversation",
    "Send a sentence to a conversation agent via the WebSocket API (conversation/process), as if spoken to Assist — the agent may control devices. Returns the agent's response and the conversation_id to continue the dialogue.",
    {
      text: z.string().describe("Sentence to process, e.g. 'turn on the kitchen light'"),
      conversation_id: z.string().nullable().optional().describe("Continue this conversation"),
      language: z.string().optional().describe("Language code, e.g. 'en'"),
      agent_id: z
        .string()
        .optional()
        .describe("Conversation agent entity_id; defaults to the built-in agent"),
    },
    async ({ text, conversation_id, language, agent_id }) => {
      try {
        const payload: Record<string, unknown> = { text };
        if (conversation_id !== undefined) payload.conversation_id = conversation_id;
        if (language !== undefined) payload.language = language;
        if (agent_id !== undefined) payload.agent_id = agent_id;
        return ok(await ws.command("conversation/process", payload));
      } catch (e) {
        return err(e);
      }
    },
  );
}
