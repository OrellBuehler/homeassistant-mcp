# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A STDIO MCP server that exposes the Home Assistant REST API plus the WebSocket config registries as
tools for AI agents. Its purpose is to **help an agent author, validate and debug HA configuration
and automations**. The goal is to cover the whole HA API, with every tool group behind a feature
flag; device control exists but is opt-in. Published to npm as `@orellbuehler/homeassistant-mcp` and run
via `npx`; the compiled `dist/index.js` is the `bin` entry. See `README.md` for the tool catalog and
env-var reference, and `TOOLS.md` (generated) for the full per-tool list.

## Commands

```bash
npm run build         # tsc -> dist/
npm test              # vitest run (all tests)
npm run test:watch    # vitest watch
npm run lint          # eslint src
npm run typecheck     # tsc --noEmit
npm run format        # prettier --write .
npm run format:check  # prettier --check . (what CI runs)
npm run api:check     # tools only call commands/routes present in ha-api/snapshot.json
npm run docs          # build + regenerate TOOLS.md (CI fails if it is stale)
```

Run a single test file or pattern:

```bash
npx vitest run src/__tests__/entities.test.ts
npx vitest run -t "reload 'all'"
```

CI (`.github/workflows/ci.yml`) runs `format:check`, `lint`, `typecheck`, `api:check`, `test`,
`build` and a `TOOLS.md` staleness check — all must pass. Run them locally before committing, and run
`npm run docs` after adding or changing a tool.

## Architecture

Request flow: `index.ts` reads config and the tool options (`parseToolOptions(process.env)`), builds
the server via `server.ts:createServer(client, wsClient, options)`, and connects it over stdio. Each tool calls either the REST `client` or the WebSocket `wsClient`.

- **`src/index.ts`** — entry point. Stdio transport only (single-user).
- **`src/config.ts`** — reads env at import time and **exits the process** if `HASS_URL`/`HASS_SERVER`
  or `HASS_TOKEN` is missing. Normalizes the base URL and derives the WebSocket URL (`deriveWsUrl`).
  Exports `client` and `wsClient`.
- **`src/hass/rest.ts`** — `HassClient`, a thin `fetch` wrapper. Auth is `Authorization: Bearer
<token>`. `fetch()` returns JSON (or text for non-JSON responses); `fetchText()` is used for the
  error log and template rendering. Throws on non-2xx with the response body in the message.
- **`src/hass/ws.ts`** — `HassWsClient`. One **ephemeral** connection per `command()`: connect → `auth`
  handshake → send one command (id 1) → resolve `result` → close. Rejects on `auth_invalid`,
  unsuccessful result, or timeout. Uses the `ws` package (Node 18 has no global WebSocket).
- **`src/hass/format.ts`** — shared helpers: `buildQS` (arrays comma-joined), `ok`/`err` (MCP content
  envelopes; `ok` passes strings through unquoted), `summarizeState`, `domainOf`, and the `HassState`
  type.
- **`src/toolsets.ts`** — the `TOOLSETS` table: one entry per tool group with its name, summary,
  `enabledByDefault`, the list of `write` tool names and a `register` closure. `parseToolOptions`
  reads `HASS_TOOLSETS` (`default`, `all`, `name`, `-name`), `HASS_READ_ONLY` and
  `HASS_DISABLED_TOOLS`; `registerToolsets` registers the selected toolsets through a gated server
  that skips disabled tools and, in read-only mode, every tool listed in `write`.
- **`src/tools/*.ts`** — one file per toolset, each exporting a `register*Tools(server, ...)`
  function taking the REST `client`, the WebSocket `ws` client, or both (argument order varies per
  file; the closure in `toolsets.ts` adapts it). On by default: `entities`, `services`, `system`,
  `templates`, `history`, `reload`, `automations`, `registry`, `energy`, `trace`, `zha`, `hacs`,
  `resources`, `integrations`, `organization`, `dashboards`, `helpers`, `scripts`, `diagnostics`,
  `statistics`. Opt-in: `backup`, `auth`, `lists`, `control`, `raw`.
- **`scripts/ha-api.mjs`** + **`ha-api/`** — API drift tooling. `snapshot.json` is every WebSocket
  command and REST route extracted from the HA core source at a pinned version; `allow.json` lists
  commands that are not in core (`hacs/*`) and, under `used`, commands/routes the tools build
  dynamically so the static scan cannot see them. `.github/workflows/ha-api-drift.yml` regenerates
  the snapshot weekly and opens a PR with the diff.
- **`scripts/tool-docs.mjs`** — generates `TOOLS.md` and `site/tools.json` from the built
  `dist/toolsets.js`. **`site/`** is the GitHub Pages landing page (`.github/workflows/pages.yml`).

## Conventions

- **ESM with Node16 module resolution: all relative imports must end in `.js`** (e.g.
  `import { ok } from "../hass/format.js"`), even though the source is `.ts`.
- **Tool handler shape:** `server.tool(name, description, zodShape, async (args) => { try { return
ok(await client.fetch(...)); } catch (e) { return err(e); } })`. The third argument is a raw Zod
  shape object (`{}` when there are no params). Match this try/catch-`ok`/`err` style exactly.
- **Don't add comments, docstrings, or type annotations** unless they already exist in the file you're
  editing (per global preference).
- **Adding a tool:** put it in the matching `src/tools/*.ts` (or a new file plus a `TOOLSETS`
  entry), add it to that toolset's `write` list if it changes anything in Home Assistant, verify the
  command, parameters and result shape against the HA core source rather than from memory, add
  tests, then run `npm run docs` and `npm run api:check`. A command or path built with a template
  literal must be added to `used` in `ha-api/allow.json`. `toolsets.test.ts` fails on duplicate tool
  names and on `write` entries that are not registered.
- **Scope and defaults.** Default-on toolsets are config authoring and inspection: registries,
  config entries and flows, helpers, automations/scripts/scenes, dashboards, statistics,
  diagnostics. Anything that operates the home or reaches beyond config stays opt-in:
  `control` (`call_service`, `set_state`, `fire_event`, `execute_script`, intents, conversation),
  `raw` (unrestricted `ws_command`/`rest_request`), `backup` (incl. restore), `auth` (users, tokens)
  and `lists` (calendar, to-do, shopping list data). Keep new device-control or household-data
  tools in an opt-in toolset. `reload` stays limited to the `RELOAD_TARGETS` allowlist in
  `src/tools/reload.ts`. There is no HACS install tool and no tool that installs updates — the
  server never downloads third-party code itself. HA requires an admin token for most writes.
- **Never return secrets.** Strip tokens, passwords and client secrets from tool output (see
  `auth.ts`, `backup.ts`, `integrations.ts`), and do not add tools that mint tokens or set
  passwords/MFA.
- **`HassWsClient.command()` is request/response only.** Commands that deliver data through later
  events (`*/subscribe`, `system_health/info`, `render_template`, streams) cannot be used. Payload
  keys named `id` or `type` would override the message envelope — strip them.
- **Secrets:** the repo is public. Never log the token; only read it from env. Tests use fake
  credentials.

## Tests

Tests live in `src/__tests__/*.test.ts`. Tool tests pass a fake `{ tool: (name, desc, schema, handler)
=> ... }` server to the `register*Tools` function to capture handlers, then stub global `fetch` (REST)
or pass a fake `{ command }` (WebSocket tools) to assert the exact request path/method/body
and the output shaping. `ws.test.ts` mocks the `ws` module to drive the auth handshake. `config.ts`
reads env at import time and exits if it's missing, so `config.test.ts` `vi.stubEnv(...)` then
dynamically `import()`s it.
