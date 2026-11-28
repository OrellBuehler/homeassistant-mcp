import { createRequire } from "node:module";
import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import type { HassClient } from "./hass/rest.js";
import type { HassWsClient } from "./hass/ws.js";
import { parseToolOptions, registerToolsets, type ToolOptions } from "./toolsets.js";

const { version } = createRequire(import.meta.url)("../package.json") as { version: string };

export function createServer(
  client: HassClient,
  wsClient: HassWsClient,
  options: ToolOptions = parseToolOptions({}),
): McpServer {
  const server = new McpServer({ name: "homeassistant-mcp", version });
  registerToolsets(server, client, wsClient, options);
  return server;
}
