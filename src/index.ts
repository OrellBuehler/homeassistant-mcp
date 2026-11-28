#!/usr/bin/env node
import { StdioServerTransport } from "@modelcontextprotocol/sdk/server/stdio.js";
import { client, wsClient } from "./config.js";
import { createServer } from "./server.js";
import { parseToolOptions } from "./toolsets.js";

const options = parseToolOptions(process.env);
for (const warning of options.warnings) console.error(warning);
const server = createServer(client, wsClient, options);
const transport = new StdioServerTransport();
try {
  await server.connect(transport);
} catch (e) {
  console.error(`Failed to start homeassistant-mcp: ${String(e)}`);
  process.exit(1);
}
