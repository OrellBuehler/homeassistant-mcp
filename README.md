# Home Assistant MCP Server

[![npm](https://img.shields.io/npm/v/@orellbuehler/homeassistant-mcp.svg)](https://www.npmjs.com/package/@orellbuehler/homeassistant-mcp)
[![npm downloads](https://img.shields.io/npm/dm/@orellbuehler/homeassistant-mcp.svg)](https://www.npmjs.com/package/@orellbuehler/homeassistant-mcp)
[![CI](https://github.com/OrellBuehler/homeassistant-mcp/actions/workflows/ci.yml/badge.svg)](https://github.com/OrellBuehler/homeassistant-mcp/actions/workflows/ci.yml)
[![node](https://img.shields.io/node/v/@orellbuehler/homeassistant-mcp.svg)](https://nodejs.org)
[![license: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](./LICENSE)
[![HA API drift](https://github.com/OrellBuehler/homeassistant-mcp/actions/workflows/ha-api-drift.yml/badge.svg)](https://github.com/OrellBuehler/homeassistant-mcp/actions/workflows/ha-api-drift.yml)

**[Website](https://orellbuehler.github.io/homeassistant-mcp/)** ·
**[Tool reference](TOOLS.md)** ·
**[Compared with the built-in MCP server](#compared-with-home-assistants-built-in-mcp-server)**

A [Model Context Protocol](https://modelcontextprotocol.io/) server that gives AI agents the
[Home Assistant](https://www.home-assistant.io/) admin surface — built to **author, validate and
debug your setup**, not just to flip switches.

Point Claude (or any MCP client) at it and the agent can:

- **See what exists, live** — entities, services, devices, areas, floors, labels, integrations,
  state history, logbook, long-term statistics.
- **Author configuration** — automations, scripts, scenes, helpers, dashboards, blueprints, the
  Energy dashboard, Zigbee (ZHA) groups; set up and reconfigure integrations through their config
  flows.
- **Organise the home** — rename devices and entities, assign areas, floors, labels and
  categories, enable/disable entities, remove orphaned registry entries.
- **Validate and debug its own work** — render Jinja2 templates against live state, validate
  trigger/condition/action snippets, run HA's config check, read logs and repairs, and step through
  automation traces.
- **Stay inside the surface you choose** — every tool group is a toolset behind a
  [feature flag](#toolsets-and-feature-flags). Device control (`call_service`, `set_state`,
  `fire_event`) and the raw API passthrough are **off by default**; a read-only mode removes every
  write tool.

216 tools in 25 toolsets (172 enabled by default), zero install (`npx`), works with Claude
Code, Claude Desktop, Cursor, and any other MCP client. The tools are
[checked against every Home Assistant release](#api-drift-detection).

## Example prompts

> "Create an automation that turns on the porch light 30 minutes before sunset, but only when
> someone is home."

> "My 'goodnight' automation didn't fire last night. Figure out why."

> "Write a template sensor for net grid power and validate it against live state before I put it
> in my YAML."

> "Set up my Energy dashboard: grid import/export from these two sensors, solar from the inverter,
> and add every smart plug as an individual device."

> "Group the three living-room bulbs into one Zigbee group so they dim in sync."

> "I uninstalled a HACS card — find and remove the dangling Lovelace resource."

> "The new lamp shows up as 'Licht WC'. Rename the device, fix its entity ids and put it in the
> basement area."

> "The Shelly integration failed to load after the update — find out why and reload it."

## Compared with Home Assistant's built-in MCP server

Home Assistant ships its own [MCP server integration](https://www.home-assistant.io/integrations/mcp_server/).
It is built for **using** the home (read state, call actions); this project is built for
**changing how the home is set up**. They work well side by side.

| Capability                                          | Built-in `mcp_server`                               | `homeassistant-mcp`                                         |
| --------------------------------------------------- | --------------------------------------------------- | ----------------------------------------------------------- |
| Read states, history, logs, render templates        | yes                                                 | yes                                                         |
| Call actions and control devices                    | yes (its main purpose)                              | opt-in (`control` toolset, off by default)                  |
| List and reload integrations                        | yes                                                 | yes, plus config flows, enable/disable, delete, diagnostics |
| Write automations, scripts and scenes               | no                                                  | yes                                                         |
| Debug with automation traces                        | no                                                  | yes                                                         |
| Rename, enable, remove entities and devices         | no                                                  | yes                                                         |
| Areas, floors, labels, categories                   | no                                                  | yes                                                         |
| Helpers, dashboards, Lovelace resources, blueprints | no                                                  | yes                                                         |
| Check config, Energy dashboard, ZHA groups, HACS    | no                                                  | yes                                                         |
| Limit access to entities exposed to Assist          | yes (Device control set)                            | no (sees what the token's user sees)                        |
| Choose which tools the agent gets                   | per tool set, plus read-only mode                   | per toolset and per tool, plus read-only mode               |
| Connection                                          | HTTP at `/api/mcp`, OAuth (Claude Code needs HTTPS) | local stdio via `npx`, long-lived token                     |

Compared against the built-in tool sets as of Home Assistant 2026.11.3. Use the built-in server for an
assistant that operates the home, scoped to the entities you expose to voice assistants. Use this
one for an agent that maintains it — most of that work has no action to call, only an admin API.

## Install

The package is published as
[`@orellbuehler/homeassistant-mcp`](https://www.npmjs.com/package/@orellbuehler/homeassistant-mcp)
and runs directly with `npx` — no clone or build needed:

```bash
claude mcp add homeassistant \
  --env HASS_URL=http://homeassistant.local:8123 \
  --env HASS_TOKEN=your-long-lived-access-token \
  -- npx -y @orellbuehler/homeassistant-mcp
```

See [Usage with Claude Code](#usage-with-claude-code) for the equivalent JSON config. For any other
MCP client, run the package directly — `npx -y @orellbuehler/homeassistant-mcp` with `HASS_URL` and
`HASS_TOKEN` set in the environment. Requires Node.js 20+.

## Getting a token

`HASS_TOKEN` must be a **Long-Lived Access Token**:

1. In Home Assistant, open your profile (click your username, bottom-left).
2. Go to the **Security** tab → **Long-lived access tokens** → **Create token**.
3. Copy the token (it is shown only once) and treat it like a password.

The token inherits your user's permissions. To limit what the agent can see, create a dedicated HA
user with the access you want and generate the token as that user.

## Configuration

| Variable              | Required | Description                                                                                |
| --------------------- | -------- | ------------------------------------------------------------------------------------------ |
| `HASS_URL`            | yes\*    | Base URL of your instance, e.g. `http://homeassistant.local:8123`. `https` works.          |
| `HASS_SERVER`         | no       | Alias for `HASS_URL` (compatible with `hass-cli`). Used if `HASS_URL` is unset.            |
| `HASS_TOKEN`          | yes      | Long-lived access token.                                                                   |
| `HASS_TOOLSETS`       | no       | Which toolsets to register. See [Toolsets and feature flags](#toolsets-and-feature-flags). |
| `HASS_READ_ONLY`      | no       | `true` removes every tool that changes anything in Home Assistant.                         |
| `HASS_DISABLED_TOOLS` | no       | Comma-separated tool names to hide.                                                        |

\* Either `HASS_URL` or `HASS_SERVER` must be set. The WebSocket URL is derived automatically
(`http`→`ws`, `https`→`wss`, plus `/api/websocket`).

## Usage with Claude Code

Add the server to `~/.claude/settings.json` (or a project `.mcp.json`):

```json
{
  "mcpServers": {
    "homeassistant": {
      "command": "npx",
      "args": ["-y", "@orellbuehler/homeassistant-mcp"],
      "env": {
        "HASS_URL": "http://homeassistant.local:8123",
        "HASS_TOKEN": "your-long-lived-access-token"
      }
    }
  }
}
```

If you built from source instead, use `"command": "node"` with
`"args": ["/path/to/homeassistant-mcp/dist/index.js"]`. Restart Claude Code and the tools are
available immediately. Verify with `claude mcp list` (should show `homeassistant ✓ connected`) or
`/mcp` inside a session.

## Toolsets and feature flags

Tools are grouped into toolsets. Config authoring and inspection are on by default; device control,
the raw API passthrough, backups, user management and household lists are opt-in.

| Toolset                                 | Default | Tools | What it covers                                                                  |
| --------------------------------------- | ------- | ----- | ------------------------------------------------------------------------------- |
| [`entities`](TOOLS.md#entities)         | on      | 3     | Entity states and domains                                                       |
| [`services`](TOOLS.md#services)         | on      | 2     | Service and event catalog                                                       |
| [`system`](TOOLS.md#system)             | on      | 5     | Core config, config check, error log                                            |
| [`templates`](TOOLS.md#templates)       | on      | 1     | Jinja2 template rendering                                                       |
| [`history`](TOOLS.md#history)           | on      | 2     | State history and logbook                                                       |
| [`reload`](TOOLS.md#reload)             | on      | 1     | Reload YAML config domains                                                      |
| [`automations`](TOOLS.md#automations)   | on      | 3     | Automation config authoring                                                     |
| [`registry`](TOOLS.md#registry)         | on      | 8     | Entity, device, area and label registries                                       |
| [`energy`](TOOLS.md#energy)             | on      | 7     | Energy dashboard preferences                                                    |
| [`trace`](TOOLS.md#trace)               | on      | 3     | Automation and script traces                                                    |
| [`zha`](TOOLS.md#zha)                   | on      | 6     | ZHA Zigbee groups                                                               |
| [`hacs`](TOOLS.md#hacs)                 | on      | 2     | HACS repositories                                                               |
| [`resources`](TOOLS.md#resources)       | on      | 4     | Lovelace resources                                                              |
| [`integrations`](TOOLS.md#integrations) | on      | 28    | Config entries, config/options flows, manifests, credentials, diagnostics       |
| [`organization`](TOOLS.md#organization) | on      | 31    | Areas, floors, labels, categories, full registry entries, voice exposure        |
| [`dashboards`](TOOLS.md#dashboards)     | on      | 12    | Lovelace dashboards and configs, frontend panels, themes, notifications         |
| [`diagnostics`](TOOLS.md#diagnostics)   | on      | 27    | System log, repairs, log levels, config validation, targets, device automations |
| [`statistics`](TOOLS.md#statistics)     | on      | 12    | Recorder long-term statistics: query, validate, repair                          |
| [`backup`](TOOLS.md#backup)             | opt-in  | 12    | Backups: list, create, configure, delete, restore                               |
| [`auth`](TOOLS.md#auth)                 | opt-in  | 10    | Users and refresh tokens                                                        |
| [`lists`](TOOLS.md#lists)               | opt-in  | 13    | Household data: calendars, to-do lists, shopping list                           |
| [`helpers`](TOOLS.md#helpers)           | on      | 4     | UI-managed helpers: input\_\*, counter, timer, schedule, zone, person, tag      |
| [`scripts`](TOOLS.md#scripts)           | on      | 11    | Script and scene config authoring, blueprints                                   |
| [`control`](TOOLS.md#control)           | opt-in  | 7     | Device control: call services, set states, fire events                          |
| [`raw`](TOOLS.md#raw)                   | opt-in  | 2     | Unrestricted REST and WebSocket passthrough                                     |

`HASS_TOOLSETS` is a comma-separated list. `default` stands for the default toolsets, `all` for
every toolset, a name adds that toolset and `-name` removes it. Unset means `default`.

```bash
HASS_TOOLSETS=default,control          # the defaults plus device control
HASS_TOOLSETS=all,-raw                 # everything except the raw passthrough
HASS_TOOLSETS=-zha,-hacs               # the defaults without ZHA and HACS
HASS_TOOLSETS=entities,templates,automations,trace   # only these four
HASS_READ_ONLY=true                    # drop every write tool from the selected toolsets
HASS_DISABLED_TOOLS=delete_automation,remove_entity  # hide individual tools
```

A smaller surface also means fewer tool definitions in the agent's context — worth trimming if you
only need a few groups.

## Tools

The complete list of all 216 tools, generated from the code, is in **[TOOLS.md](TOOLS.md)** and
searchable on the [website](https://orellbuehler.github.io/homeassistant-mcp/#tools). The sections
below describe the original core groups in more detail. REST tools go through the
[Home Assistant REST API](https://www.home-assistant.io/integrations/api/); WebSocket tools use the
admin commands that are not exposed over REST.

**Entities & state** (REST)

| Tool            | Description                                                            |
| --------------- | ---------------------------------------------------------------------- |
| `list_entities` | Compact summary of live entities (filter by `domain` and/or `search`). |
| `get_entity`    | Full state object for one entity, including all attributes.            |
| `list_domains`  | Distinct entity domains present, with counts.                          |

**Services & events** (REST)

| Tool            | Description                                                                         |
| --------------- | ----------------------------------------------------------------------------------- |
| `list_services` | Callable services (actions for automations/scripts). Pass `domain` for full fields. |
| `list_events`   | Event types being listened for, with listener counts (for `event` triggers).        |

**System & validation** (REST)

| Tool              | Description                                                                    |
| ----------------- | ------------------------------------------------------------------------------ |
| `get_config`      | Running config: version, components, unit system, time zone, etc.              |
| `check_config`    | Validate the YAML config on the server (`/api/config/core/check_config`).      |
| `get_error_log`   | Error log as text (tail to `lines`, default 100).                              |
| `render_template` | Render a Jinja2 template against live state — for template sensors/conditions. |

**History** (REST)

| Tool          | Description                                                |
| ------------- | ---------------------------------------------------------- |
| `get_history` | State history for one or more entities over a time window. |
| `get_logbook` | Human-readable logbook entries.                            |

**Reload** (REST, curated allowlist)

| Tool     | Description                                                                                |
| -------- | ------------------------------------------------------------------------------------------ |
| `reload` | Reload a reloadable domain so YAML edits apply without a restart (`all`, `automation`, …). |

**Automations** (REST, `/api/config/automation`)

| Tool                    | Description                                                                    |
| ----------------------- | ------------------------------------------------------------------------------ |
| `get_automation_config` | Stored config (triggers/conditions/actions/mode) of one automation.            |
| `upsert_automation`     | Create a new automation or replace an existing one's config (validated by HA). |
| `delete_automation`     | Delete a UI-managed automation.                                                |

All three accept the `automation.*` entity id (the internal id is resolved automatically) or the
internal id itself. Writes require an **admin token**; HA validates the config, stores it in
`automations.yaml` and reloads automations automatically. `upsert_automation` replaces the whole
config, so edit via `get_automation_config` → modify → `upsert_automation`. Only automations with
an `id` (UI-created / `automations.yaml`) are reachable — automations defined elsewhere in YAML are
not. Debug the result with the trace tools below.

**Registries** (WebSocket)

| Tool                     | Description                                                                              |
| ------------------------ | ---------------------------------------------------------------------------------------- |
| `list_registry_entities` | ALL registered entities, incl. disabled/unavailable (area, device, status).              |
| `rename_entity`          | Set an entity's registry `name` and/or `new_entity_id` (config edit, no device control). |
| `set_entity_enabled`     | Enable/disable entities in the registry (batch, per-entity results).                     |
| `remove_entity`          | Delete an orphaned (restored/stateless) entity from the registry; refuses live entities. |
| `rename_device`          | Set a device's `name_by_user` and/or `area_id` (config edit, no device control).         |
| `list_devices`           | Devices (id, name, name_by_user, manufacturer, model, area).                             |
| `list_areas`             | Areas (area_id, name, floor).                                                            |
| `list_labels`            | Labels (label_id, name, color, icon).                                                    |

`list_entities` (REST) shows entities that currently have state; `list_registry_entities`
(WebSocket) shows everything registered, including disabled entities, with area/device grouping.
`rename_entity` writes the registry via `config/entity_registry/update` (requires an admin token):
`name` overrides the friendly name (null reverts to the integration's `original_name`) and
`new_entity_id` renames the entity_id within the same domain.
`remove_entity` deletes a leftover registry entry via `config/entity_registry/remove` (admin-only,
not undoable). It first checks the live states and refuses any entity that still has a state not
marked `restored` — i.e. one a loaded integration still provides — so it only cleans up orphans such
as a deleted template entity. A disabled entity has no state and is therefore removable too.
`rename_device` writes the device registry via `config/device_registry/update` (admin-only):
`name_by_user` overrides the device name (null reverts to the integration's name) and `area_id`
moves the device to another area. Entities that take their name from the device (`has_entity_name`)
follow the device name, so rename the device to fix their friendly names.
`set_entity_enabled` uses `config/entity_registry/update` as well (also admin-only) to set `disabled_by` to `null`
(enable) or `"user"` (disable) for a batch of entity_ids; one failure does not abort the rest, and
each entity comes back with its own `ok`/`error` and resulting `disabled_by`. Enabling is not
instant — HA loads the entity after its config entry reloads (`reload_delay`, usually 30 seconds) or
after a restart when the response sets `require_restart`.

**Energy dashboard** (WebSocket)

| Tool                      | Description                                                                         |
| ------------------------- | ----------------------------------------------------------------------------------- |
| `get_energy_prefs`        | Current Energy dashboard preferences (sources + the Individual-devices list).       |
| `save_energy_prefs`       | Overwrite preferences (read-modify-write; replaces each provided key).              |
| `add_energy_devices`      | Append entities to Individual devices, deduped, with optional eligibility warnings. |
| `remove_energy_devices`   | Remove entities from Individual devices by `stat_consumption`.                      |
| `validate_energy_prefs`   | Run `energy/validate` and correlate issues with each entity/source.                 |
| `set_energy_grid_source`  | Set the single grid source (import/export plus optional cost/price stats).          |
| `set_energy_solar_source` | Add or update a solar production source (upsert by `stat_energy_from`).             |

The Energy dashboard config lives in `.storage/energy` and is only reachable over WebSocket (not
REST). The write tools (`save_energy_prefs`, `add_`/`remove_energy_devices`, `set_energy_*`) call
`energy/save_prefs`, which **requires an admin token**. They are read-modify-write (fetch the current
prefs, then save), so editing the Energy dashboard in the HA UI at the same moment can be overwritten
— this is fine for the intended single-agent use.

**Traces** (WebSocket, read-only)

| Tool                 | Description                                                                         |
| -------------------- | ----------------------------------------------------------------------------------- |
| `list_traces`        | Recent execution traces (newest first) for an `automation.*`/`script.*` entity.     |
| `get_trace`          | Full step-by-step trace for one run (config, variables, context, error).            |
| `get_trace_contexts` | Map context ids to the trace run that produced them (causality across automations). |

Pass an `automation.*` or `script.*` entity id; the trace key is resolved automatically. Use these
to debug **whether and how** an automation you authored actually ran.

**ZHA / Zigbee groups** (WebSocket)

| Tool                       | Description                                                                         |
| -------------------------- | ----------------------------------------------------------------------------------- |
| `list_zha_groups`          | Existing ZHA groups (group_id, name, members).                                      |
| `list_zha_groupable`       | Endpoints that can join a group (ieee + endpoint_id + their entities).              |
| `create_zha_group`         | Create a group on the coordinator; members by `entity_id` or `{ieee, endpoint_id}`. |
| `add_zha_group_members`    | Add members to a group.                                                             |
| `remove_zha_group_members` | Remove members from a group.                                                        |
| `remove_zha_group`         | Delete group(s) by id (member devices untouched).                                   |

A ZHA group lives on the Zigbee coordinator and is exposed to HA as one group entity (e.g. a single
`light.*` that drives all members together via Zigbee multicast). This is **configuration
authoring**, not device control — like creating a helper, it changes what entities exist, not their
on/off state. The write tools call `zha/group/*` and **require an admin token**. Members must be
groupable ZHA endpoints (devices that support the Zigbee Groups cluster); `create_zha_group` /
`add_zha_group_members` accept `entity_id`s and resolve them to `{ieee, endpoint_id}` via
`list_zha_groupable`, or you can pass the `{ieee, endpoint_id}` pairs directly. The HA group entity
is created asynchronously, so read its final `entity_id` from the entity registry afterwards.

**Lovelace resources** (WebSocket)

| Tool                       | Description                                                                |
| -------------------------- | -------------------------------------------------------------------------- |
| `list_lovelace_resources`  | Registered dashboard resources (id, type, url), e.g. `/hacsfiles/…`.       |
| `create_lovelace_resource` | Register a JS/CSS URL loaded on every dashboard (defaults to module).      |
| `update_lovelace_resource` | Change a resource's url and/or type by id.                                 |
| `delete_lovelace_resource` | Remove a resource by id (e.g. the dangling one left after a HACS removal). |

Resources are the JS/CSS bundles loaded into every dashboard (Settings → Dashboards → Resources).
The write tools call `lovelace/resources/*`, **require an admin token**, and only work when the
resource registry is in **storage mode** (`lovelace: mode: storage`); they are disabled if Lovelace
is globally in YAML mode. This is config authoring, not device control.

**HACS** (WebSocket)

| Tool                     | Description                                                                     |
| ------------------------ | ------------------------------------------------------------------------------- |
| `list_hacs_repositories` | HACS repositories (installed-only by default): id, category, versions, paths.   |
| `remove_hacs_repository` | Uninstall a repository by id — deletes its downloaded files and unregisters it. |

`list_hacs_repositories` maps each repo to `id` + `local_path`/`file_name`, so you can tell which
`/hacsfiles/…` Lovelace resource belongs to a plugin. `remove_hacs_repository` calls
`hacs/repository/remove` (**admin token**) and deletes the plugin's files; when HACS manages
resources (storage mode) it also drops the plugin's Lovelace resource for you, so verify with
`list_lovelace_resources` and only `delete_lovelace_resource` one that's left behind. Removing an
integration you still reference in YAML will break that config, so check usage first.

## Safety boundary

- **No device control by default.** `call_service`, `set_state`, `fire_event`, `execute_script` and
  the conversation/intent tools live in the `control` toolset, which is off unless you add it to
  `HASS_TOOLSETS`. Without it the server cannot turn anything on or off directly.
- **No unrestricted API access by default.** `ws_command` and `rest_request` (the `raw` toolset)
  can send any command the token allows and are opt-in.
- **Written config does run.** An automation, script or scene the agent writes executes its actions
  when triggered — that is the point of authoring them. Review what gets written.
- **Some default tools are destructive.** Deleting config entries, devices, areas, dashboards or
  registry entries cannot be undone, and removing a device can unpair it from its integration (for
  example Matter). Use `HASS_READ_ONLY=true` or `HASS_DISABLED_TOOLS` to take them away.
- **`reload` is restricted** to a fixed allowlist of `*.reload` / `homeassistant.reload_*` services.
- **Blueprint import fetches a URL from Home Assistant**, and config flows can install an
  integration's requirements. The server itself never downloads code, and there is no HACS install
  tool.
- **Secrets are not returned.** OAuth client secrets and refresh-token values are stripped from tool
  output.
- **Writes need an admin token.** Home Assistant rejects them otherwise.
- **Read tools expose your home's data** (entity names, states, areas) to the agent/LLM. Use a
  dedicated HA user if that matters to you.
- Prefer `https` and a trusted network path to your instance.

## Development

```bash
npm install
npm run build         # tsc -> dist/
npm test              # vitest run
npm run typecheck     # tsc --noEmit
npm run lint          # eslint src
npm run format:check  # prettier --check .
npm run api:check     # every command/route the tools call exists in ha-api/snapshot.json
npm run api:uncovered # Home Assistant commands/routes no tool uses yet
npm run docs          # regenerate TOOLS.md from the registered tools
npm run site          # write site/tools.json for the website (after a build)
```

Run a single test file:

```bash
npx vitest run src/__tests__/entities.test.ts
```

## CI / Releasing

- **CI** (`.github/workflows/ci.yml`) runs on every push to `main` and on pull requests:
  `format:check`, `lint`, `typecheck`, `api:check` (once) and `test` + `build` on Node 20 and 22,
  plus a check that `TOOLS.md` is up to date.
- **HA API drift** (`.github/workflows/ha-api-drift.yml`) — see [below](#api-drift-detection).
- **Pages** (`.github/workflows/pages.yml`) builds the tool data and deploys `site/` to GitHub
  Pages on pushes to `main`.
- **Publish** (`.github/workflows/publish.yml`) runs when a GitHub Release is published. It builds,
  tests, and publishes to npm using [trusted publishing](https://docs.npmjs.com/trusted-publishers)
  (OIDC) — **no `NPM_TOKEN` secret required**, with provenance generated automatically. It skips
  publishing if that version is already on npm.

One-time setup on npmjs.com: open the package's **Settings → Trusted Publisher** and add a GitHub
Actions publisher for repository `OrellBuehler/homeassistant-mcp` with workflow `publish.yml`. If the
package doesn't exist on npm yet, do one manual `npm publish --access public` (after `npm login`) to
create it, then add the trusted publisher for all future releases.

Cut a release:

```bash
npm version patch          # bumps package.json + creates a vX.Y.Z tag (use minor/major as needed)
git push --follow-tags
gh release create "v$(node -p "require('./package.json').version")" --generate-notes
```

## API drift detection

Home Assistant's WebSocket API has no published schema, so `scripts/ha-api.mjs` reads it from the
Home Assistant core source: every WebSocket command with its parameters and every REST route. The
result is committed as `ha-api/snapshot.json`, pinned to a Home Assistant version.

- `npm run api:check` (part of CI) fails if a tool calls a command or route that is not in the
  snapshot. Commands from custom integrations that are not in core (HACS) are listed in
  `ha-api/allow.json`.
- The weekly **HA API drift** workflow compares the snapshot with the latest Home Assistant release.
  When something changed it opens a pull request that updates the snapshot and lists added, removed
  and changed commands, and it fails if a command this server uses was removed or changed. It needs
  _Settings → Actions → General → Allow GitHub Actions to create and approve pull requests_; without
  it the report is filed as an issue instead.
- Run it for a specific version from the Actions tab (`workflow_dispatch`, input `version`).

The extraction is static, so commands whose names are built at runtime can be missed, and a changed
parameter type shows up only as "schema body changed".

## License

[MIT](./LICENSE) © Orell Bühler
