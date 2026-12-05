#!/usr/bin/env node
import { existsSync } from "node:fs";
import { createConnection } from "node:net";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { startMock, TOKEN } from "./parity/mock.mjs";
import { Rpc } from "./parity/rpc.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const argv = process.argv.slice(2);
const flag = (name) => argv.includes(name);
const option = (name, fallback) => {
  const i = argv.indexOf(name);
  return i >= 0 ? argv[i + 1] : fallback;
};
const valueFlags = new Set(["--rust", "--node", "--only"]);
const positional = argv.filter((a, i) => !a.startsWith("--") && !valueFlags.has(argv[i - 1]));

if (flag("--help")) {
  console.log(`usage: node scripts/parity.mjs [toolset ...] [--rust <binary>] [--node <dist/index.js>] [--only <substring>] [--verbose] [--strict]
  toolset    only this toolset (module): its gating modes, validation errors and cases/<toolset>.mjs; default is everything
  --rust     Rust binary (default: target/release/homeassistant-mcp, else target/debug/homeassistant-mcp)
  --node     built TypeScript original (default: $PARITY_NODE_ENTRY, else dist/index.js)
  --trace    print each case before it runs
  --skip-slow  skip the cases that wait for the 15 s upstream timeout
  --only     only tools or cases whose tool name, case file or label contains the substring
  --verbose  print every difference in full
  --strict   exit 1 when a tool is missing in Rust (default: only real differences fail)`);
  process.exit(0);
}

const rustBinary =
  option("--rust") ??
  ["target/release/homeassistant-mcp", "target/debug/homeassistant-mcp"]
    .map((p) => join(root, p))
    .find(existsSync);
const nodeEntry = resolve(
  option("--node") ?? process.env.PARITY_NODE_ENTRY ?? join(root, "dist/index.js"),
);
const only = option("--only");
const verbose = flag("--verbose");

if (!rustBinary || !existsSync(rustBinary)) {
  console.error("Rust binary not found: run `cargo build` or pass --rust");
  process.exit(2);
}
if (!existsSync(nodeEntry)) {
  console.error(
    "Original not found: run `npm ci && npm run build`, or pass --node <path to dist/index.js> / set PARITY_NODE_ENTRY",
  );
  process.exit(2);
}

const { TOOLSETS } = await import(pathToFileURL(join(dirname(nodeEntry), "toolsets.js")));
const meta = new Map();
for (const toolset of TOOLSETS) {
  const server = {
    tool: (name, description, schema) =>
      meta.set(name, { toolset: toolset.name, write: toolset.write.includes(name) }),
  };
  toolset.register(server, {}, {});
}
const toolsetNames = TOOLSETS.map((t) => t.name);
for (const name of positional)
  if (!toolsetNames.includes(name)) {
    console.error(`unknown toolset '${name}'; known: ${toolsetNames.join(", ")}`);
    process.exit(2);
  }
const scope = positional.length ? positional : toolsetNames;
const fullRun = positional.length === 0;
const inScope = (tool) => scope.includes(meta.get(tool)?.toolset);

const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const canon = (value) => {
  if (Array.isArray(value)) return value.map(canon);
  if (value && typeof value === "object")
    return Object.fromEntries(
      Object.keys(value)
        .sort()
        .map((k) => [k, canon(value[k])]),
    );
  return value;
};
const firstDiff = (a, b, path = "") => {
  if (JSON.stringify(a) === JSON.stringify(b)) return null;
  if (
    a &&
    b &&
    typeof a === "object" &&
    typeof b === "object" &&
    Array.isArray(a) === Array.isArray(b)
  ) {
    const keysA = Object.keys(a);
    const keysB = Object.keys(b);
    for (const k of new Set([...keysA, ...keysB])) {
      const d = firstDiff(a[k], b[k], `${path}/${k}`);
      if (d) return d;
    }
    if (!Array.isArray(a) && JSON.stringify(keysA) !== JSON.stringify(keysB))
      return `${path || "/"}: key order node=${JSON.stringify(keysA)} rust=${JSON.stringify(keysB)}`;
  }
  return `${path || "/"}: node=${JSON.stringify(a)} rust=${JSON.stringify(b)}`;
};
const parseMaybe = (t) => {
  try {
    return JSON.parse(t);
  } catch {
    return t;
  }
};

const failures = [];
const known = [];
const fail = (where, detail) => failures.push({ where, detail });

const baseEnv = (mock, extra) => ({
  PATH: process.env.PATH,
  HOME: process.env.HOME,
  ...(process.env.TZ ? { TZ: process.env.TZ } : {}),
  HASS_URL: mock.origin,
  HASS_TOKEN: TOKEN,
  ...extra,
});

const spawnRpc = (kind, env) =>
  kind === "node" ? new Rpc(process.execPath, [nodeEntry], env) : new Rpc(rustBinary, [], env);

async function startSide(kind, extra) {
  const mock = await startMock(nodeEntry);
  const rpc = spawnRpc(kind, baseEnv(mock, extra));
  const init = await rpc.initialize();
  const listed = await rpc.request("tools/list");
  return { kind, mock, rpc, init, tools: listed.result?.tools ?? [] };
}

async function stopSide(side) {
  await side.rpc.close();
  await side.mock.close();
}

async function startPair(extra) {
  const [node, rust] = await Promise.all([startSide("node", extra), startSide("rust", extra)]);
  return { node, rust };
}

async function stopPair(pair) {
  await Promise.all([stopSide(pair.node), stopSide(pair.rust)]);
}

async function call(side, tool, toolArgs, routes = []) {
  side.mock.setCase(routes);
  let message;
  try {
    message = await side.rpc.request("tools/call", { name: tool, arguments: toolArgs });
  } catch (e) {
    message = { error: { message: String(e) } };
  }
  return { message, log: await side.mock.take() };
}

const rawCall = async (side, method, params) => {
  try {
    return await side.rpc.request(method, params);
  } catch (e) {
    return { error: { message: String(e) } };
  }
};

const payloadOf = (message) => message.result ?? message.error;
const textOf = (message) => message.result?.content?.[0]?.text;
const logKey = (entry) => JSON.stringify(entry);

function compareCalls(a, b, unordered, normalize) {
  if (normalize) {
    const apply = (call) => ({
      message: JSON.parse(JSON.stringify(call.message).replace(normalize, "<id>")),
      log: JSON.parse(JSON.stringify(call.log).replace(normalize, "<id>")),
    });
    a = apply(a);
    b = apply(b);
  }
  const problems = [];
  const pa = payloadOf(a.message);
  const pb = payloadOf(b.message);
  if (!same(pa, pb)) {
    const ta = textOf(a.message);
    const tb = textOf(b.message);
    problems.push(
      ta !== undefined || tb !== undefined
        ? `response text: node=${JSON.stringify(ta)} rust=${JSON.stringify(tb)}${same({ ...pa, content: 0 }, { ...pb, content: 0 }) ? "" : ` (envelope node=${JSON.stringify(pa)} rust=${JSON.stringify(pb)})`}`
        : `response: node=${JSON.stringify(pa)} rust=${JSON.stringify(pb)}`,
    );
  }
  const la = unordered ? a.log.map(logKey).sort() : a.log.map(logKey);
  const lb = unordered ? b.log.map(logKey).sort() : b.log.map(logKey);
  if (!same(la, lb))
    problems.push(`upstream: node=${JSON.stringify(a.log)} rust=${JSON.stringify(b.log)}`);
  return problems;
}

const stripTool = (tool) => {
  const { execution, ...rest } = tool;
  return rest;
};

function badValues(prop, depth = 0) {
  const out = [];
  const add = (label, value) => out.push([label, value]);
  const typeOk = (t, v) =>
    (t === "string" && typeof v === "string") ||
    ((t === "number" || t === "integer") && typeof v === "number") ||
    (t === "boolean" && typeof v === "boolean") ||
    (t === "null" && v === null) ||
    (t === "array" && Array.isArray(v)) ||
    (t === "object" && v !== null && typeof v === "object" && !Array.isArray(v));
  if (prop.anyOf) {
    for (const [label, v] of [
      ["number", 5],
      ["bool", true],
      ["null", null],
      ["object", {}],
      ["array", []],
      ["string", "bad"],
    ]) {
      const fits = prop.anyOf.some((m) => {
        const types = Array.isArray(m.type) ? m.type : [m.type];
        return types.some((t) => typeOk(t, v)) && !(m.enum && !m.enum.includes(v));
      });
      if (!fits) add(`anyOf-${label}`, v);
    }
    for (const m of prop.anyOf) {
      if (m.type === "array" && m.items?.type === "string") add("anyOf-items", [1]);
      if (m.type === "object" && m.properties && depth < 2)
        for (const [label, v] of badValues(m, depth + 1)) add(`anyOf-${label}`, v);
    }
    return out;
  }
  const types = Array.isArray(prop.type) ? prop.type : [prop.type];
  const nullable = types.includes("null");
  const t = types.find((x) => x !== "null");
  if (prop.enum) {
    add("enum", "__bad__");
    add("enum-type", 5);
    add("enum-bool", true);
    if (!nullable) add("enum-null", null);
    return out;
  }
  if (t === "string") {
    add("type", 123);
    add("array", []);
    add("object", {});
    if (!nullable) add("null", null);
    if (prop.minLength >= 1) add("minLength", "");
    if (prop.maxLength != null && prop.maxLength < 5000)
      add("maxLength", "x".repeat(prop.maxLength + 1));
  } else if (t === "integer" || t === "number") {
    add("type", "x");
    add("bool", true);
    if (!nullable) add("null", null);
    add("object", {});
    if (t === "integer") add("int", 1.5);
    if (prop.minimum != null) add("minimum", prop.minimum - 1);
    if (prop.maximum != null) add("maximum", prop.maximum + 1);
    if (prop.minimum != null && t === "integer") add("minimum-float", prop.minimum - 0.5);
  } else if (t === "boolean") {
    add("type", "x");
    add("number", 0);
    if (!nullable) add("null", null);
  } else if (t === "array") {
    add("type", "x");
    add("object", {});
    if (!nullable) add("null", null);
    if (prop.minItems >= 1) add("minItems", []);
    if (prop.maxItems != null) add("maxItems", Array(prop.maxItems + 1).fill("x"));
    const item = prop.items ?? {};
    if (depth < 2)
      for (const [label, v] of badValues(item, depth + 1).slice(0, 4)) add(`item-${label}`, [v]);
  } else if (t === "object") {
    add("type", 5);
    add("array", []);
    add("string", "x");
    if (!nullable) add("null", null);
    if (prop.properties && depth < 2) {
      if (prop.required?.length) add("missing-required", {});
      for (const [name, sub] of Object.entries(prop.properties))
        for (const [label, v] of badValues(sub, depth + 1).slice(0, 3))
          add(`${name}-${label}`, {
            ...Object.fromEntries((prop.required ?? []).map((r) => [r, undefined])),
            [name]: v,
          });
    } else if (
      prop.additionalProperties &&
      typeof prop.additionalProperties === "object" &&
      depth < 2
    ) {
      for (const [label, v] of badValues(prop.additionalProperties, depth + 1).slice(0, 2))
        add(`value-${label}`, { k: v });
    }
  }
  return out;
}

function badArguments(schema) {
  const out = [{ label: "empty", value: {} }];
  const first = {};
  for (const [name, prop] of Object.entries(schema.properties ?? {})) {
    const bad = badValues(prop);
    for (const [label, value] of bad)
      out.push({ label: `${name}:${label}`, value: JSON.parse(JSON.stringify({ [name]: value })) });
    if (bad.length) first[name] = bad[0][1];
  }
  if (Object.keys(first).length > 1) out.push({ label: "all-bad", value: first });
  return out;
}

const MODES = [
  ["default", {}],
  ["all", { HASS_TOOLSETS: "all" }],
  ["read-only", { HASS_READ_ONLY: "true" }],
  ["all, read-only", { HASS_TOOLSETS: "all", HASS_READ_ONLY: "1" }],
  ["read-only yes", { HASS_TOOLSETS: "all", HASS_READ_ONLY: " YES " }],
  ["read-only on", { HASS_TOOLSETS: "all", HASS_READ_ONLY: "on" }],
  ["read-only false", { HASS_TOOLSETS: "all", HASS_READ_ONLY: "false" }],
  ["read-only 0", { HASS_TOOLSETS: "all", HASS_READ_ONLY: "0" }],
  ["default,control", { HASS_TOOLSETS: "default,control" }],
  ["all,-raw", { HASS_TOOLSETS: "all,-raw" }],
  ["-zha,-hacs", { HASS_TOOLSETS: "-zha,-hacs" }],
  ["mixed case and spaces", { HASS_TOOLSETS: " Entities, TEMPLATES ,raw" }],
  ["unknown names", { HASS_TOOLSETS: "entities,nope,-alsonope,templates" }],
  ["only unknown", { HASS_TOOLSETS: "nope" }],
  ["only removals", { HASS_TOOLSETS: "-entities,-templates,-" }],
  ["add then remove", { HASS_TOOLSETS: "entities,system,-entities" }],
  [
    "disabled tools",
    { HASS_TOOLSETS: "all", HASS_DISABLED_TOOLS: "list_entities, REMOVE_ENTITY,ws_command,,nope" },
  ],
  [
    "disabled, read-only",
    { HASS_TOOLSETS: "all", HASS_DISABLED_TOOLS: "get_config", HASS_READ_ONLY: "true" },
  ],
];

async function runMode(label, extra, isFirst) {
  const pair = await startPair(extra);
  const { node, rust } = pair;
  const result = { label, node: node.tools.length, rust: rust.tools.length };
  if (isFirst) {
    const strip = (r) => ({ ...r, serverInfo: { ...r.serverInfo, version: "<ignored>" } });
    const a = strip(node.init.result);
    const b = strip(rust.init.result);
    if (!same(canon(a), canon(b))) fail("initialize", firstDiff(canon(a), canon(b)));
  }
  await Promise.all([node.rpc.close(), rust.rpc.close()]);
  if (node.rpc.stderr !== rust.rpc.stderr)
    fail(
      `stderr [${label}]`,
      `node=${JSON.stringify(node.rpc.stderr)} rust=${JSON.stringify(rust.rpc.stderr)}`,
    );
  const nodeNames = node.tools.map((t) => t.name);
  const rustNames = rust.tools.map((t) => t.name);
  const nodeSet = new Set(nodeNames);
  const rustSet = new Set(rustNames);
  for (const name of rustNames)
    if (!nodeSet.has(name)) fail(`tools/list [${label}]`, `extra in Rust: ${name}`);
  const common = nodeNames.filter((n) => rustSet.has(n));
  if (
    !same(
      common,
      rustNames.filter((n) => nodeSet.has(n)),
    )
  )
    fail(`tools/list [${label}]`, "tool order differs among shared tools");
  for (const t of node.tools) {
    const r = rust.tools.find((x) => x.name === t.name);
    if (!r) continue;
    const a = stripTool(t);
    const b = stripTool(r);
    if (!same(a, b)) fail(`tools/list [${label}] ${t.name}`, firstDiff(a, b));
  }
  result.missing = nodeNames.filter((n) => !rustSet.has(n));
  await Promise.all([node.mock.close(), rust.mock.close()]);
  return { result, nodeNames, rustNames, node, rust };
}

async function inBatches(items, size, fn) {
  const out = [];
  for (let i = 0; i < items.length; i += size)
    out.push(...(await Promise.all(items.slice(i, i + size).map(fn))));
  return out;
}

const REFUSED = async () => {
  for (;;) {
    const mock = await startMock(nodeEntry);
    const origin = mock.origin;
    await mock.close();
    const refused = await new Promise((resolve) => {
      const socket = createConnection({ port: Number(new URL(origin).port), host: "127.0.0.1" });
      socket.on("connect", () => {
        socket.destroy();
        resolve(false);
      });
      socket.on("error", (e) => resolve(e.code === "ECONNREFUSED"));
      socket.setTimeout(500, () => {
        socket.destroy();
        resolve(false);
      });
    });
    if (refused) return origin;
  }
};

async function main() {
  const modeSummary = [];
  const modes = fullRun ? [...MODES] : [];
  for (const name of scope) {
    modes.push([`${name} alone`, { HASS_TOOLSETS: name }]);
    modes.push([`${name} alone, read-only`, { HASS_TOOLSETS: name, HASS_READ_ONLY: "true" }]);
  }
  const results = await inBatches(modes, 6, ([label, extra]) =>
    runMode(label, extra, label === "default"),
  );
  for (const r of results) modeSummary.push(r.result);

  const pairs = {
    all: await startPair({ HASS_TOOLSETS: "all" }),
    default: await startPair({}),
    readOnly: await startPair({ HASS_TOOLSETS: "all", HASS_READ_ONLY: "true" }),
  };
  const refusedMocks = { node: await startMock(nodeEntry), rust: await startMock(nodeEntry) };
  const refusedOrigin = await REFUSED();
  const refused = await (async () => {
    const mk = async (kind) => {
      const mock = refusedMocks[kind];
      const rpc = spawnRpc(kind, {
        PATH: process.env.PATH,
        HOME: process.env.HOME,
        ...(process.env.TZ ? { TZ: process.env.TZ } : {}),
        HASS_URL: refusedOrigin,
        HASS_TOKEN: TOKEN,
        HASS_TOOLSETS: "all",
      });
      await rpc.initialize();
      return { kind, mock, rpc };
    };
    return { node: await mk("node"), rust: await mk("rust") };
  })();

  const nodeAll = pairs.all.node;
  const rustAll = pairs.all.rust;
  const rustNames = new Set(rustAll.tools.map((t) => t.name));
  const rows = new Map();
  const row = (name) => {
    if (!rows.has(name)) rows.set(name, { name });
    return rows.get(name);
  };
  for (const t of nodeAll.tools) {
    if (!inScope(t.name)) continue;
    const r = row(t.name);
    r.toolset = meta.get(t.name)?.toolset;
    r.listed = rustNames.has(t.name);
  }

  const selected = (name, file = "", label = "") =>
    !only || name.includes(only) || file.includes(only) || label.includes(only);

  const ported = nodeAll.tools.filter(
    (t) => inScope(t.name) && rustNames.has(t.name) && selected(t.name),
  );
  const defaultNames = new Set(pairs.default.node.tools.map((t) => t.name));

  await inBatches(ported, 1, async (t) => {
    const r = row(t.name);
    let ok = 0;
    let total = 0;
    for (const bad of badArguments(t.inputSchema)) {
      total++;
      const [a, b] = await Promise.all([
        call(nodeAll, t.name, bad.value),
        call(rustAll, t.name, bad.value),
      ]);
      const problems = compareCalls(a, b, false);
      if (problems.length === 0) ok++;
      else fail(`${t.name} validation [${bad.label}]`, problems.join("; "));
    }
    r.validation = `${ok}/${total}`;
    for (const [pairName, applies, expectation] of [
      ["default", !defaultNames.has(t.name), "default toolsets"],
      ["readOnly", meta.get(t.name)?.write, "read-only mode"],
    ]) {
      if (!applies) continue;
      const pair = pairs[pairName];
      const [a, b] = await Promise.all([call(pair.node, t.name, {}), call(pair.rust, t.name, {})]);
      const problems = compareCalls(a, b, false);
      if (problems.length) fail(`${t.name} call gated off in ${expectation}`, problems.join("; "));
    }
  });

  const cases = [];
  for (const name of scope) {
    const file = join(root, "scripts/parity/cases", `${name}.mjs`);
    if (!existsSync(file)) continue;
    const loaded = (await import(pathToFileURL(file))).default;
    for (const item of loaded) cases.push({ ...item, file: `${name}.mjs` });
  }

  await inBatches(cases, 1, async (item) => {
    if (!selected(item.tool, item.file, item.label ?? "")) return;
    if (item.slow && flag("--skip-slow")) return;
    const r = row(item.tool);
    r.calls ??= { ok: 0, total: 0, skipped: 0 };
    const label = `${item.tool}${item.label ? ` (${item.label})` : ""}`;
    if (!rustNames.has(item.tool)) {
      r.calls.skipped++;
      return;
    }
    if (!nodeAll.tools.some((t) => t.name === item.tool)) {
      fail(`${label} call`, "tool is not listed by the original");
      return;
    }
    r.calls.total++;
    if (flag("--trace")) console.error(`${new Date().toISOString().slice(17, 23)} case ${label}`);
    const pair = item.side === "refused" ? refused : pairs.all;
    const [a, b] = await Promise.all([
      call(pair.node, item.tool, item.args, item.routes),
      call(pair.rust, item.tool, item.args, item.routes),
    ]);
    const problems = compareCalls(a, b, item.unordered, item.normalize);
    if (item.expectWs && !a.log.some((e) => e.event === "recv" && e.msg?.type === item.expectWs))
      problems.push(`the case never sends ${item.expectWs}`);
    if (problems.length === 0) r.calls.ok++;
    else if (item.known) {
      r.calls.known = (r.calls.known ?? 0) + 1;
      known.push({ where: `${label} call`, detail: item.known, problems });
    } else fail(`${label} call`, problems.join("; "));
  });

  let protocol = [];
  if (fullRun) protocol = await runProtocolChecks(pairs.all);
  const startup = { node: nodeAll.rpc.startupMs, rust: rustAll.rpc.startupMs };

  for (const pair of Object.values(pairs)) await stopPair(pair);
  for (const side of [refused.node, refused.rust]) await stopSide(side);

  const startupChecks = fullRun ? await runStartupChecks() : [];
  report({ rows, modeSummary, protocol, startup, startupChecks, results });
}

async function runProtocolChecks(pair) {
  const checks = [
    ["ping", "ping", undefined],
    ["unknown method", "foo/bar", undefined, "rmcp puts the method name in the error message"],
    [
      "resources/list",
      "resources/list",
      undefined,
      "rmcp puts the method name in the error message",
    ],
    ["prompts/list", "prompts/list", undefined, "rmcp puts the method name in the error message"],
    [
      "tools/call without params",
      "tools/call",
      undefined,
      "rmcp rejects the request with -32601 instead of a validation dump",
    ],
    [
      "tools/call arguments not an object",
      "tools/call",
      { name: "list_entities", arguments: "x" },
      "rmcp rejects the request with -32601 instead of a validation dump",
    ],
    [
      "tools/call arguments null",
      "tools/call",
      { name: "get_config", arguments: null },
      "rmcp accepts null arguments, the original rejects them",
    ],
    ["tools/call without arguments", "tools/call", { name: "get_entity" }],
    ["tools/call unknown tool", "tools/call", { name: "no_such_tool", arguments: {} }],
    [
      "tools/call tool without parameters given arguments",
      "tools/call",
      { name: "get_config", arguments: { x: 1 } },
    ],
  ];
  const out = [];
  for (const [label, method, params, knownReason] of checks) {
    pair.node.mock.setCase([]);
    pair.rust.mock.setCase([]);
    const [a, b] = await Promise.all([
      rawCall(pair.node, method, params),
      rawCall(pair.rust, method, params),
    ]);
    const pa = payloadOf(a);
    const pb = payloadOf(b);
    const ok = same(pa, pb);
    const detail = `node=${JSON.stringify(pa)} rust=${JSON.stringify(pb)}`;
    if (!ok && knownReason)
      known.push({ where: `protocol: ${label}`, detail: knownReason, problems: [detail] });
    else if (!ok) fail(`protocol: ${label}`, detail);
    out.push({ label, ok, known: !ok && Boolean(knownReason) });
  }
  return out;
}

async function runStartupChecks() {
  const results = [];
  const run = async (label, envExtra) => {
    const outcome = {};
    for (const kind of ["node", "rust"]) {
      const mock = await startMock(nodeEntry);
      const env = { PATH: process.env.PATH, HOME: process.env.HOME, ...envExtra(mock) };
      const rpc = spawnRpc(kind, env);
      const initialized = await Promise.race([
        rpc.initialize().then(() => true),
        rpc.exit.then(() => false),
      ]);
      if (initialized) rpc.proc.stdin.end();
      const exit = await rpc.exit;
      outcome[kind] = { stderr: rpc.stderr, code: exit.code, initialized };
      await mock.close();
    }
    const ok = same(outcome.node, outcome.rust);
    results.push({ label, ok });
    if (!ok)
      fail(
        `startup: ${label}`,
        `node=${JSON.stringify(outcome.node)} rust=${JSON.stringify(outcome.rust)}`,
      );
  };
  await run("no configuration (stderr + exit code)", () => ({}));
  await run("token without url", () => ({ HASS_TOKEN: "t" }));
  await run("url without token", (m) => ({ HASS_URL: m.origin }));
  await run("blank url does not fall back to HASS_SERVER", (m) => ({
    HASS_URL: "  ",
    HASS_SERVER: m.origin,
    HASS_TOKEN: "t",
  }));
  await run("HASS_SERVER alias", (m) => ({
    HASS_SERVER: m.origin.replace("http://", ""),
    HASS_TOKEN: "t",
  }));
  await run("unknown toolset warnings", (m) => ({
    HASS_URL: m.origin,
    HASS_TOKEN: "t",
    HASS_TOOLSETS: "nope,-nada",
  }));
  return results;
}

const pad = (s, n) => String(s).padEnd(n);

function report({ rows, modeSummary, protocol, startup, startupChecks, results }) {
  const list = [...rows.values()];
  console.log("\ntools (original, all toolsets):");
  console.log(
    [pad("tool", 38), pad("toolset", 14), pad("rust", 8), pad("valid", 8), "calls"].join(" "),
  );
  for (const r of list) {
    const calls = r.calls
      ? `${r.calls.ok}/${r.calls.total}${r.calls.known ? ` (${r.calls.known} known difference)` : ""}${r.calls.skipped ? ` (${r.calls.skipped} skipped)` : ""}`
      : "no cases";
    console.log(
      [
        pad(r.name, 38),
        pad(r.toolset ?? "", 14),
        pad(r.listed ? "listed" : "MISSING", 8),
        pad(r.validation ?? "-", 8),
        r.listed ? calls : "missing in Rust",
      ].join(" "),
    );
  }
  console.log("\ngating modes (tools/list of original vs Rust):");
  for (const m of modeSummary)
    console.log(
      `  ${pad(m.label, 34)} original ${pad(m.node, 4)} rust ${pad(m.rust, 4)} missing in Rust ${m.missing.length}`,
    );
  if (protocol.length) {
    console.log("\nprotocol:");
    for (const p of protocol)
      console.log(`  ${pad(p.label, 52)} ${p.ok ? "ok" : p.known ? "known" : "DIFF"}`);
  }
  if (startupChecks.length) {
    console.log("\nstartup:");
    for (const s of startupChecks) console.log(`  ${pad(s.label, 52)} ${s.ok ? "ok" : "DIFF"}`);
  }
  console.log(
    `\ntime to initialize response: node ${startup.node.toFixed(0)} ms, rust ${startup.rust.toFixed(0)} ms`,
  );
  console.log(
    "note: tool field `execution` (taskSupport forbidden, emitted by the TS SDK) is not compared: rmcp has no such field",
  );
  const missing = list.filter((r) => !r.listed).length;
  console.log(
    `\nsummary: ${list.length} tools in scope, ${list.length - missing} listed in Rust, ${missing} missing in Rust`,
  );
  if (known.length) {
    console.log(`\n${known.length} known difference(s), not counted:`);
    for (const k of known)
      console.log(
        `  - ${k.where}: ${k.detail}${verbose ? ` [${k.problems.join("; ").slice(0, 300)}]` : ""}`,
      );
  }
  if (failures.length) {
    console.log(`\n${failures.length} difference(s):`);
    const limit = verbose ? failures.length : 40;
    for (const f of failures.slice(0, limit))
      console.log(`  - ${f.where}: ${verbose ? f.detail : String(f.detail).slice(0, 500)}`);
    if (failures.length > limit)
      console.log(`  ... ${failures.length - limit} more (use --verbose)`);
  } else console.log("\nno differences");
  process.exit(failures.length || (flag("--strict") && missing > 0) ? 1 : 0);
}

main().catch((e) => {
  console.error(e);
  process.exit(2);
});
