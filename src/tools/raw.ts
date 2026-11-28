import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err } from "../hass/format.js";
import type { HassClient } from "../hass/rest.js";
import type { HassWsClient } from "../hass/ws.js";

export function registerRawTools(server: McpServer, client: HassClient, ws: HassWsClient) {
  server.tool(
    "ws_command",
    "Send any single WebSocket API command to Home Assistant and return its result — an escape hatch for commands without a dedicated tool, including those of custom integrations (e.g. 'zwave_js/network_status', 'matter/commission'). Unrestricted: it can change or delete anything the token is allowed to, so prefer a dedicated tool when one exists. Only request/response commands work; subscription commands that deliver data through later events return just their acknowledgement.",
    {
      type: z.string().describe("Command type, e.g. 'config/floor_registry/list'"),
      payload: z
        .record(z.unknown())
        .optional()
        .describe("Command parameters, without 'id' and 'type'"),
    },
    async ({ type, payload }) => {
      try {
        return ok(await ws.command(type, payload ?? {}));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "rest_request",
    "Send any request to the Home Assistant REST API and return the response (JSON, or text for non-JSON responses) — an escape hatch for routes without a dedicated tool. The path must start with '/api/'. Unrestricted: POST and DELETE can change anything the token is allowed to, so prefer a dedicated tool when one exists.",
    {
      method: z
        .enum(["GET", "POST", "PUT", "DELETE"])
        .optional()
        .describe("HTTP method (default GET)"),
      path: z
        .string()
        .describe(
          "Path including any query string, e.g. '/api/calendars' or '/api/states/sun.sun'",
        ),
      body: z.unknown().optional().describe("JSON body for POST/PUT"),
    },
    async ({ method, path, body }) => {
      try {
        if (!path.startsWith("/api/") || path.split(/[/?#]/).includes("..")) {
          throw new Error(`path must start with '/api/' and must not contain '..' (got '${path}')`);
        }
        const options: RequestInit = { method: method ?? "GET" };
        if (body !== undefined) options.body = JSON.stringify(body);
        return ok(await client.fetch(path, options));
      } catch (e) {
        return err(e);
      }
    },
  );
}
