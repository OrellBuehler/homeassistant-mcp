# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

A STDIO MCP server that exposes the Home Assistant REST API plus the WebSocket config registries as
tools for AI agents. Its purpose is to **help an agent author, validate and debug HA configuration
and automations**. The goal is to cover the whole HA API, with every tool group behind a feature
flag; device control exists but is opt-in. A Rust crate (ported from TypeScript in 1.1.0) that builds
the binary `homeassistant-mcp`. It is distributed three ways: GitHub Release assets, the npm package
`@orellbuehler/homeassistant-mcp` (prebuilt binaries for five platforms behind a tiny Node launcher,
`bin/homeassistant-mcp.js`, run via `npx`), and `cargo install --git`. See `README.md` for the tool
catalog and env-var reference, and `TOOLS.md` (generated) for the full per-tool list.

## Commands

```bash
cargo build --release                        # target/release/homeassistant-mcp
cargo test                                   # all unit and integration tests
cargo fmt --check                            # cargo fmt to fix
cargo clippy --all-targets -- -D warnings
node scripts/ha-api.mjs check                # tools only call commands/routes present in ha-api/snapshot.json
scripts/check-api.sh                         # tests with request logging, then the contract check against the snapshot
scripts/update-snapshot.sh [version]         # move ha-api/snapshot.json to a core release (--check: verify the pinned one)
node scripts/tool-docs.mjs                   # regenerate TOOLS.md (CI fails if it is stale)
node scripts/tool-docs.mjs site              # write site/tools.json
scripts/check-npm-package.sh                 # needs binaries/linux-x64/homeassistant-mcp (see below)
```

Run a single test file or pattern:

```bash
cargo test --test entities
cargo test --test entities list_entities
```

CI (`.github/workflows/ci.yml`) runs fmt, clippy, test, `ha-api.mjs check`, the API contract check
and snapshot pin check, a `TOOLS.md` staleness check, a build of all five targets (`build.yml`, a reusable workflow also used by `publish.yml`) and
`scripts/check-npm-package.sh`. The first three gates also run locally on every commit via
[prek](https://github.com/j178/prek) hooks (`.pre-commit-config.yaml`); run `prek install` once per
clone. Run them locally before committing, and run `node scripts/tool-docs.mjs` after adding or
changing a tool.

## Disk hygiene

`target/` grows to several GB. When work in this repo is finished, run `cargo clean`, and remove any
temporary worktrees (`git worktree remove`).

## Architecture

Request flow: `main.rs` reads `Config::from_env()` and `ToolOptions::from_env()`, builds the `Ctx`
(REST and WebSocket clients), builds the `Registry` via `server.rs:build_registry` and serves it over
stdio with `rmcp`. Each tool calls either the REST `ctx.client` or the WebSocket `ctx.ws`.

- **`src/main.rs`** — entry point. Stdio transport only (single-user). The hidden flag `--tool-table`
  prints the toolset table (tools, descriptions, write flags, defaults, parameter names) as JSON and
  exits without needing `HASS_URL`/`HASS_TOKEN`; `scripts/tool-docs.mjs` consumes it.
- **`src/config.rs`** — parses env; `main` exits with a message when `HASS_URL`/`HASS_SERVER` or
  `HASS_TOKEN` is missing. Normalizes the base URL and derives the WebSocket URL (`derive_ws_url`).
  `Config::from_lookup` takes a lookup closure so tests never touch the real environment.
- **`src/hass/rest.rs`** — `HassClient`, a thin `reqwest` wrapper (rustls with the ring provider and
  the platform verifier, no OpenSSL). Auth is `Authorization: Bearer <token>`. `get`/`post`/`put`/
  `delete`/`request` return JSON (or text for non-JSON responses); `get_text`/`request_text` are used
  for the error log and template rendering. Errors on non-2xx carry the response body.
- **`src/hass/ws.rs`** — `HassWsClient`. One **ephemeral** connection per `command()`: connect →
  `auth` handshake → send one command (id 1) → resolve `result` → close. Fails on `auth_invalid`,
  unsuccessful result, or timeout (15 s). `command_defined` errors when the reply has no `result`.
- **`src/hass/format.rs`** — shared helpers: `build_qs` (arrays comma-joined), `summarize_state`,
  `domain_of`.
- **`src/registry.rs`** — `Registry::tool(name, description, schema, handler)`, `Ctx`, `Args`.
  Gating by `HASS_READ_ONLY` (skips every tool in the toolset's `write` list) and
  `HASS_DISABLED_TOOLS` happens at registration. `Registry::call` validates the arguments against the
  schema and turns handler results into the MCP text outcome.
- **`src/schema.rs`** — a schema DSL that mirrors zod 3: emits the JSON Schema `tools/list` serves,
  validates arguments and reproduces zod's error messages. `tools/list` is byte-for-byte what the
  TypeScript original served; do not "tidy" descriptions or key order.
- **`src/js.rs`, `src/jsdate.rs`, `src/jsops.rs`** — JavaScript-compatible number formatting,
  `JSON.stringify` output, `Date` parsing, `localeCompare`, and helpers that reproduce JS semantics
  and error texts (`TypeError: x is not a function`). Tool output is text, so these keep it identical
  to the original; use them (via `src/prelude.rs`) instead of plain `serde_json` formatting when
  producing text a client sees.
- **`src/toolsets.rs`** — the `TOOLSETS` table: one entry per tool group with its name, summary,
  `enabled_by_default`, the list of `write` tool names and its `register` function. `ToolOptions`
  parses `HASS_TOOLSETS` (`default`, `all`, `name`, `-name`), `HASS_READ_ONLY` and
  `HASS_DISABLED_TOOLS`; `register_toolsets` registers the selected toolsets.
- **`src/server.rs`** — the rmcp `ServerHandler`: `tools/list` from the registry, `tools/call`
  through `Registry::call`.
- **`src/tools/*.rs`** — one file per toolset, each exporting `pub fn register(r: &mut Registry)`.
  On by default: `entities`, `services`, `system`, `templates`, `history`, `reload`, `automations`,
  `registry`, `energy`, `trace`, `zha`, `hacs`, `resources`, `integrations`, `organization`,
  `dashboards`, `helpers`, `scripts`, `diagnostics`, `statistics`. Opt-in: `backup`, `auth`,
  `lists`, `control`, `raw`.
- **`scripts/ha-api.mjs`** + **`ha-api/`** — API drift tooling (dependency-free Node). `snapshot.json`
  is every WebSocket command and REST route extracted from the HA core source at a pinned version;
  `allow.json` lists commands that are not in core (`hacs/*`) and, under `used`, commands/routes the
  tools build dynamically so the static scan cannot see them. The scan reads `src/tools/*.rs` for
  `.command("…")` / `.command_bare` / `.command_defined` / `.command_opt` calls with a literal
  first argument and for `"/api/…"` string literals (format placeholders count as `{}`).
  `.github/workflows/ha-api-drift.yml` regenerates the snapshot weekly; see "API coverage and drift".
- **`scripts/tool-docs.mjs`** — generates `TOOLS.md` and `site/tools.json` from the binary's
  `--tool-table` output (`cargo run`, or the binary named by `TOOL_DOCS_BIN`). **`site/`** is the
  GitHub Pages landing page (`.github/workflows/pages.yml`).

## API coverage and drift

- With `HASS_ENDPOINT_LOG` set, the test harness (`Env::call`) logs every REST request and WebSocket
  command a tool makes. `scripts/api-contract.mjs` matches that log against `ha-api/snapshot.json`
  and fails for a command or route that is not in the snapshot, a REST method the route does not
  offer, a WebSocket parameter the snapshot does not list, a tool no test calls, and a snapshot
  operation that has neither a tool nor a line in `api-scope.txt`. CI runs it after the tests;
  locally run `scripts/check-api.sh`. The snapshot has no deprecation flags or REST query
  parameters, so those are not checked.
- `api-scope.txt` accounts for every operation without a tool: `[out of scope]` and
  `[not covered yet]` (the backlog; remove a line when a tool covers it). A line is `ws <command>`
  or `rest <path>`, `*` matches anything, the first matching rule wins and a rule that matches
  nothing fails. `[unchecked tools]` names tools whose commands the caller chooses (`ws_command`,
  `rest_request`). `[spec gaps]` holds the exact problem lines that are the snapshot's fault
  (parameters or methods the extraction misses). Stale lines fail.
- CI also runs `scripts/update-snapshot.sh --check`, which regenerates the snapshot from the core
  source of the pinned version and fails when `ha-api/snapshot.json` differs, so it is never
  hand-edited.
- `ha-api-drift.yml` runs weekly and on demand: when a newer core release exists it regenerates the
  snapshot, pushes it to `ha-api/<version>` (and opens a PR when Actions may), and opens or updates
  the one open `api-drift` issue with what changed for the commands the tools use; it closes the
  issue once the pin is current. Actions cannot create PRs in this repo, so the issue is the signal.
- To move to a new release: `scripts/update-snapshot.sh [version]` (prints what changed), then
  `scripts/check-api.sh`, give every new operation a tool or a line in `api-scope.txt` and adapt the
  tools whose commands changed.

## Release builds and packaging

- `build.yml` (reusable) builds the five targets: linux x64 and arm64 as static musl (native runners,
  `musl-tools`, `CC_<target>=musl-gcc`), macOS x64 and arm64, windows x64 (MSVC).
- The committed version is the placeholder `0.0.0` in `Cargo.toml`, `Cargo.lock` and `package.json`;
  never bump it. A release stamps the real version at build time with `scripts/set-version.sh X.Y.Z`
  (`scripts/check-npm-package.sh` checks both files agree). `pages.yml` stamps the latest release
  version before generating `site/tools.json`, so the site footer shows it.
- Actions are pinned to commit SHAs in every workflow; dependabot (cargo and github-actions) keeps
  them current.

## Releasing

Actions > Publish > Run workflow > version (or `gh workflow run publish.yml -f version=X.Y.Z`),
from `main`. It builds all targets through `build.yml` with that version, lays the binaries out under
`binaries/<platform>-<arch>/`, tests, publishes to npm with trusted publishing (retried on Sigstore
flakes), then creates the tag `vX.Y.Z` and the GitHub release with
`homeassistant-mcp-<platform>[.exe]` and `SHA256SUMS`, and starts `pages.yml` for that version (a
release made with the workflow token does not trigger other workflows, and the `github-pages`
environment only deploys from `main`). After publishing it installs the package with `npx` on Linux,
macOS and Windows and checks `initialize` and `tools/list` (`scripts/smoke-test.mjs`). Tick `dry_run`
to build, test, `npm publish --dry-run` and smoke-test the packed tarball without publishing.
Drafting a release in the GitHub UI also publishes (version = tag without the `v`). Dependabot patch
and minor PRs merge themselves once CI passes (`dependabot-automerge.yml`).

## Conventions

- **Tool handler shape:** `r.tool(name, description, shape(vec![...]), |ctx, args| async move {
  Ok(...) })`. The schema argument is `shape(vec![])` when there are no params; errors convert
  through `?` into the error envelope. Match the surrounding style.
- **Don't add comments, docstrings, or type annotations** unless they already exist in the file you're
  editing (per global preference).
- **Adding a tool:** put it in the matching `src/tools/*.rs` (or a new file plus a `TOOLSETS`
  entry), add it to that toolset's `write` list if it changes anything in Home Assistant, verify the
  command, parameters and result shape against the HA core source rather than from memory, add
  tests, then run `node scripts/tool-docs.mjs` and `node scripts/ha-api.mjs check`. A command or
  path the scan cannot see (name chosen at runtime, passed in a variable) must be added to `used` in
  `ha-api/allow.json`. `tests/toolsets.rs` fails on duplicate tool names and on `write` entries that
  are not registered.
- **Scope and defaults.** Default-on toolsets are config authoring and inspection: registries,
  config entries and flows, helpers, automations/scripts/scenes, dashboards, statistics,
  diagnostics. Anything that operates the home or reaches beyond config stays opt-in:
  `control` (`call_service`, `set_state`, `fire_event`, `execute_script`, intents, conversation),
  `raw` (unrestricted `ws_command`/`rest_request`), `backup` (incl. restore), `auth` (users, tokens)
  and `lists` (calendar, to-do, shopping list data). Keep new device-control or household-data
  tools in an opt-in toolset. `reload` stays limited to the `TARGETS` allowlist in
  `src/tools/reload.rs`. There is no HACS install tool and no tool that installs updates — the
  server never downloads third-party code itself. HA requires an admin token for most writes.
- **Never return secrets.** Strip tokens, passwords and client secrets from tool output (see
  `auth.rs`, `backup.rs`, `integrations.rs`), and do not add tools that mint tokens or set
  passwords/MFA.
- **`HassWsClient::command()` is request/response only.** Commands that deliver data through later
  events (`*/subscribe`, `system_health/info`, `render_template`, streams) cannot be used. Payload
  keys named `id` or `type` would override the message envelope — strip them.
- **Keep the GitHub Pages site in sync.** `site/index.html` lists the install options and downloads
  (asset names must match what `publish.yml` produces); tool counts and the catalog come from the
  generated `site/tools.json`.
- **Secrets:** the repo is public. Never log the token; only read it from env. Tests use fake
  credentials.

## Tests

Integration tests live in `tests/*.rs` and drive the registry against mock servers.
`tests/common/mod.rs` provides `env(register)` (wiremock server plus a registry with one toolset),
`env_ws`/`env_routed` (a scripted WebSocket mock for tools that use `ctx.ws`), the reply builders
`ok`/`text`/`status`, and `parsed` for the JSON payload of an outcome. `e.call(name, args)` returns the
tool outcome and `e.script(...)` queues replies, so tests assert the exact request path, method,
body and the output shaping. Tools that fire requests concurrently must not depend on request order
in their scripted replies. `tests/server.rs` covers the MCP protocol layer, `tests/schema.rs` the
zod-compatible validation messages, `tests/ws.rs` the WebSocket handshake, and the unit tests in
`src/config.rs` the env parsing. Only mock servers are used; never point a test at a real instance.
