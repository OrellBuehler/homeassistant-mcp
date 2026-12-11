#!/usr/bin/env node
import { appendFileSync, existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const GAPS = "spec gaps";
const UNCHECKED = "unchecked tools";
const UNKNOWN_PARAMS = new Set(["", "collection"]);

const args = {};
for (let i = 2; i < process.argv.length; i += 2) args[process.argv[i].replace(/^--/, "")] = process.argv[i + 1];
const logPath = args.log ?? join(ROOT, "target", "api", "requests.log");
const snapshot = JSON.parse(readFileSync(args.snapshot ?? join(ROOT, "ha-api", "snapshot.json"), "utf8"));
const allow = JSON.parse(readFileSync(join(ROOT, "ha-api", "allow.json"), "utf8"));
const scopePath = args.scope ?? join(ROOT, "api-scope.txt");

const wildcard = (pattern) =>
  new RegExp(`^${pattern.split("*").map((p) => p.replace(/[.+?^${}()|[\]\\]/g, "\\$&")).join(".*")}$`);

function readScope() {
  const rules = [];
  let section = "";
  for (const raw of readFileSync(scopePath, "utf8").split("\n")) {
    const line = raw.split("#")[0].trim();
    if (!line) continue;
    if (line.startsWith("[")) section = line.replace(/[[\]]/g, "");
    else rules.push({ section, line });
  }
  return rules;
}

const routes = snapshot.rest.map((r) => ({ ...r, parts: r.path.split("/") }));

function matchRoute(path) {
  const parts = path.split("/");
  let best;
  for (const route of routes) {
    if (route.parts.length !== parts.length) continue;
    if (!route.parts.every((t, i) => t === parts[i] || (t.startsWith("{") && parts[i]))) continue;
    const literal = route.parts.filter((t, i) => t === parts[i]).length;
    if (!best || literal > best.literal) best = { literal, route };
  }
  return best?.route;
}

const wsByType = new Map(snapshot.ws.map((c) => [c.type, c]));
const usedWs = new Set();
const usedRest = new Set();
const tools = new Map();
const problems = new Set();
const rules = readScope();
const unchecked = new Set(rules.filter((r) => r.section === UNCHECKED).map((r) => r.line));

if (!existsSync(logPath)) {
  console.error(`${logPath} does not exist: run the tests with HASS_ENDPOINT_LOG set (scripts/check-api.sh)`);
  process.exit(2);
}

for (const line of readFileSync(logPath, "utf8").split("\n")) {
  if (!line) continue;
  const [tool, kind, method, name, params] = line.split("\t");
  if (!tools.has(tool)) tools.set(tool, 0);
  if (!kind) continue;
  tools.set(tool, tools.get(tool) + 1);
  if (kind === "ws") {
    const command = wsByType.get(name);
    if (command) usedWs.add(name);
    if (unchecked.has(tool)) continue;
    if (!command) {
      if (!allow.ws.some((p) => wildcard(p).test(name)))
        problems.add(`${tool}: ws ${name} is not in the snapshot`);
      continue;
    }
    if (UNKNOWN_PARAMS.has(command.hash)) continue;
    const known = new Set(command.params.map((p) => p.replace(/\?$/, "")));
    for (const key of params ? params.split(",") : [])
      if (!known.has(key)) problems.add(`${tool}: ws ${name} has no parameter ${key}`);
  } else {
    const route = matchRoute(name);
    if (route) usedRest.add(route.path);
    if (unchecked.has(tool)) continue;
    if (!route) {
      if (!allow.rest.some((p) => wildcard(p).test(name)))
        problems.add(`${tool}: ${method} ${name} is not in the snapshot`);
      continue;
    }
    if (!route.methods.includes(method.toLowerCase()))
      problems.add(`${tool}: ${method} ${route.path} is not offered (${route.methods.join(", ")})`);
  }
}

for (const [tool, calls] of tools) {
  if (calls === 0) problems.add(`${tool}: no test calls it, so its commands are unknown`);
}

const candidates = [
  ...snapshot.ws.filter((c) => !usedWs.has(c.type)).map((c) => `ws ${c.type}`),
  ...snapshot.rest.filter((r) => !usedRest.has(r.path)).map((r) => `rest ${r.path}`),
];
const excluded = new Map();
const hits = new Map(rules.filter((r) => ![GAPS, UNCHECKED].includes(r.section)).map((r) => [r, 0]));
const matchers = new Map([...hits.keys()].map((r) => [r, wildcard(r.line)]));
let unaccounted = 0;
for (const key of candidates) {
  const rule = [...hits.keys()].find((r) => matchers.get(r).test(key));
  if (rule) {
    hits.set(rule, hits.get(rule) + 1);
    excluded.set(rule.section, (excluded.get(rule.section) ?? 0) + 1);
  } else {
    unaccounted++;
    problems.add(`${key} has no tool and is not listed in api-scope.txt`);
  }
}
for (const [rule, count] of hits) {
  if (count === 0) problems.add(`api-scope.txt: [${rule.section}] ${rule.line} matches nothing without a tool`);
}
for (const rule of rules.filter((r) => r.section === UNCHECKED)) {
  if (!tools.has(rule.line)) problems.add(`api-scope.txt: [${UNCHECKED}] ${rule.line} is not a tool`);
}

const known = new Set(rules.filter((r) => r.section === GAPS).map((r) => r.line));
const reported = [...problems].sort();
const stale = [...known].filter((p) => !problems.has(p)).sort();
const failures = [
  ...reported.filter((p) => !known.has(p)),
  ...stale.map((p) => `api-scope.txt: known problem no longer occurs: ${p}`),
];

const total = snapshot.ws.length + snapshot.rest.length;
const text = [
  `## Home Assistant API coverage (snapshot ${snapshot.version})`,
  "",
  [
    `${total} operations (${snapshot.ws.length} WebSocket commands, ${snapshot.rest.length} REST routes): ${usedWs.size + usedRest.size} used by ${tools.size} tools`,
    ...[...excluded].sort().map(([section, n]) => `${n} ${section}`),
    `${unaccounted} unaccounted for.`,
  ].join(", "),
  "",
  ...(failures.length ? [`**${failures.length} problems**`, "", ...failures.map((p) => `- ${p}`), ""] : []),
].join("\n");
console.log(text);
if (args.summary) appendFileSync(args.summary, `${text}\n`);
process.exit(failures.length ? 1 : 0);
