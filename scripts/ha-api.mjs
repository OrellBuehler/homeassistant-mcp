#!/usr/bin/env node
import { createHash } from "node:crypto";
import { readFileSync, readdirSync, writeFileSync, existsSync } from "node:fs";
import { basename, join, relative, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = join(dirname(fileURLToPath(import.meta.url)), "..");
const SNAPSHOT = join(ROOT, "ha-api", "snapshot.json");
const ALLOW = join(ROOT, "ha-api", "allow.json");
const TOOLS_DIR = join(ROOT, "src", "tools");
const HTTP_METHODS = ["get", "post", "put", "delete", "patch"];

function walk(dir, ext) {
  const out = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) out.push(...walk(path, ext));
    else if (entry.name.endsWith(ext)) out.push(path);
  }
  return out.sort();
}

function constantsOf(source) {
  const constants = new Map();
  for (const m of source.matchAll(
    /^([A-Z][A-Z0-9_]*)(?:\s*:\s*[^=\n]+)?\s*=\s*"([^"\n]*)"\s*$/gm,
  )) {
    constants.set(m[1], m[2]);
  }
  return constants;
}

function enclosingDict(source, index) {
  let depth = 0;
  let start = -1;
  for (let i = index; i >= 0; i--) {
    const ch = source[i];
    if (ch === "}") depth++;
    else if (ch === "{") {
      if (depth === 0) {
        start = i;
        break;
      }
      depth--;
    }
  }
  if (start < 0) return null;
  depth = 0;
  for (let i = start; i < source.length; i++) {
    const ch = source[i];
    if (ch === "{") depth++;
    else if (ch === "}") {
      depth--;
      if (depth === 0) return source.slice(start, i + 1);
    }
  }
  return null;
}

function topLevelParams(dict) {
  const params = [];
  const key = /(?:\w+\.)?(Required|Optional|Exclusive|Inclusive)\(\s*"([^"]+)"/y;
  const bare = /"([^"]+)"\s*:/y;
  let depth = 0;
  for (let i = 0; i < dict.length; i++) {
    const ch = dict[i];
    if (depth === 1 && /[A-Za-z]/.test(ch) && !/[\w.]/.test(dict[i - 1])) {
      key.lastIndex = i;
      const m = key.exec(dict);
      if (m && m[2] !== "type") params.push(m[1] === "Required" ? m[2] : `${m[2]}?`);
    }
    if (depth === 1 && ch === '"' && /[{,]\s*$/.test(dict.slice(0, i))) {
      bare.lastIndex = i;
      const m = bare.exec(dict);
      if (m && m[1] !== "type") params.push(m[1]);
    }
    if (ch === "{" || ch === "[" || ch === "(") depth++;
    else if (ch === "}" || ch === "]" || ch === ")") depth--;
  }
  return [...new Set(params)].sort();
}

function hashOf(text) {
  return createHash("sha1").update(text.replace(/\s+/g, "")).digest("hex").slice(0, 10);
}

function extract(haDir) {
  const base = existsSync(join(haDir, "homeassistant")) ? join(haDir, "homeassistant") : haDir;
  const globalConstants = constantsOf(readFileSync(join(base, "const.py"), "utf8"));
  const componentsDir = join(base, "components");
  const ws = new Map();
  const rest = new Map();
  const dirConstants = new Map();

  const constantsFor = (file, source) => {
    const dir = dirname(file);
    if (!dirConstants.has(dir)) {
      const merged = new Map(globalConstants);
      const constFile = join(dir, "const.py");
      if (existsSync(constFile)) {
        for (const [k, v] of constantsOf(readFileSync(constFile, "utf8"))) merged.set(k, v);
      }
      dirConstants.set(dir, merged);
    }
    const merged = new Map(dirConstants.get(dir));
    for (const [k, v] of constantsOf(source)) merged.set(k, v);
    return merged;
  };

  const resolve = (expr, constants) => {
    const text = expr.trim().replace(/,$/, "").trim();
    const literal = text.match(/^"([^"]*)"$/);
    if (literal) return literal[1];
    const fstring = text.match(/^f"([^"]*)"$/);
    if (fstring) {
      let ok = true;
      const value = fstring[1].replace(/\{([A-Za-z_][A-Za-z0-9_]*)\}/g, (_, name) => {
        if (constants.has(name)) return constants.get(name);
        if (name !== name.toUpperCase()) return `{${name}}`;
        ok = false;
        return "";
      });
      return ok ? value : null;
    }
    if (/^[A-Z][A-Z0-9_]*$/.test(text)) return constants.get(text) ?? null;
    return null;
  };

  for (const file of walk(componentsDir, ".py")) {
    const source = readFileSync(file, "utf8");
    const component = relative(componentsDir, file).split("/")[0];
    const constants = constantsFor(file, source);

    const typeKey =
      /(?:(?:\w+\.)?Required\(\s*(?:"type"|TYPE|WS_TYPE)\s*\)|(?:^|[{,])\s*"type")\s*:\s*(f?"[^"\n]*"|[A-Z][A-Z0-9_]*)/gm;
    for (const m of source.matchAll(typeKey)) {
      const type = resolve(m[1], constants);
      if (!type || type.includes("{")) continue;
      const dict = enclosingDict(source, m.index);
      if (!m[0].includes("Required")) {
        const before = dict ? source.slice(0, source.indexOf(dict, m.index - dict.length)) : "";
        if (!/websocket_command\(\s*$/.test(before)) continue;
      }
      ws.set(type, {
        type,
        component,
        params: dict ? topLevelParams(dict) : [],
        hash: dict ? hashOf(dict) : "",
      });
    }

    const legacy = /for command in \(([^)]*)\):\s*\n\s*websocket_api\.async_register_command\(/g;
    for (const m of source.matchAll(legacy)) {
      for (const s of m[1].matchAll(/"([^"]+)"/g)) {
        if (!ws.has(s[1])) ws.set(s[1], { type: s[1], component, params: [], hash: "" });
      }
    }

    const editView = /\bEdit\w+ConfigView\(\s*([\w"]+)\s*,\s*("[^"]+"|\w+)\s*,/g;
    for (const m of source.matchAll(editView)) {
      const domain = resolve(m[1], constants) ?? basename(file, ".py");
      const kind = resolve(m[2], constants);
      if (!kind) continue;
      const path = `/api/config/${domain}/${kind}/{config_key}`;
      rest.set(path, { path, component, methods: ["delete", "get", "post"] });
    }

    const collection =
      /\b\w*Collection\w*Web[sS]ocket\(\s*[\w.]+\s*,\s*(f?"[^"\n]*"|[A-Z][A-Z0-9_]*)\s*,/g;
    for (const m of source.matchAll(collection)) {
      const prefix = resolve(m[1], constants);
      if (!prefix || prefix.includes("{")) continue;
      for (const op of ["list", "create", "update", "delete"]) {
        const type = `${prefix}/${op}`;
        if (!ws.has(type)) ws.set(type, { type, component, params: [], hash: "collection" });
      }
    }

    for (const block of source.split(/^(?=class\s)/m)) {
      if (!block.startsWith("class ")) continue;
      const urls = [];
      const url = block.match(/^\s+url\s*(?::[^=\n]+)?=\s*(.+)$/m);
      if (url) urls.push(url[1]);
      const extra = block.match(/^\s+extra_urls\s*(?::[^=\n]+)?=\s*\[([\s\S]*?)\]/m);
      if (extra) urls.push(...extra[1].split(",").filter((s) => s.trim()));
      const methods = HTTP_METHODS.filter((name) =>
        new RegExp(`^\\s+(?:async\\s+)?def\\s+${name}\\(`, "m").test(block),
      );
      for (const raw of urls) {
        const path = resolve(raw, constants);
        if (!path || !path.startsWith("/")) continue;
        const key = path.replace(/\/$/, "") || "/";
        const existing = rest.get(key);
        const merged = [...new Set([...(existing?.methods ?? []), ...methods])].sort();
        rest.set(key, { path: key, component, methods: merged });
      }
    }
  }

  const byKey = (key) => (a, b) => (a[key] < b[key] ? -1 : a[key] > b[key] ? 1 : 0);
  return {
    ws: [...ws.values()].sort(byKey("type")),
    rest: [...rest.values()].sort(byKey("path")),
  };
}

function normalizePath(path) {
  return path
    .split(/[?#]/)[0]
    .replace(/\{[^}]*\}/g, "{}")
    .replace(/\/$/, "");
}

function usage() {
  const ws = new Map();
  const rest = new Map();
  const add = (map, key, file) => map.set(key, [...new Set([...(map.get(key) ?? []), file])]);
  for (const file of walk(TOOLS_DIR, ".rs")) {
    const source = readFileSync(file, "utf8");
    const name = relative(ROOT, file);
    for (const m of source.matchAll(/\.command(?:_bare|_defined|_opt)?\(\s*"([^"{\\]+)"/g))
      add(ws, m[1], name);
    for (const m of source.matchAll(/"(\/api\/[^"\s]*)"/g)) {
      const path = normalizePath(m[1].replace(/([^/])\{[^}]*\}$/, "$1"));
      if (path !== "/api") add(rest, path, name);
    }
  }
  const declared = loadJson(ALLOW, {}).used ?? {};
  for (const type of declared.ws ?? []) add(ws, type, "ha-api/allow.json");
  for (const path of declared.rest ?? []) add(rest, normalizePath(path), "ha-api/allow.json");
  return { ws, rest };
}

function loadJson(path, fallback) {
  return existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : fallback;
}

function allowed(list, value) {
  return list.some((p) => (p.endsWith("*") ? value.startsWith(p.slice(0, -1)) : p === value));
}

function matchesRoute(routes, path) {
  if (routes.has(path)) return true;
  const segments = path.split("/");
  for (const route of routes) {
    const parts = route.split("/");
    if (
      parts.length === segments.length &&
      parts.every((p, i) => p === "{}" || segments[i] === "{}" || p === segments[i])
    ) {
      return true;
    }
  }
  return false;
}

function check(snapshot) {
  const allow = loadJson(ALLOW, { ws: [], rest: [] });
  const used = usage();
  const wsTypes = new Set(snapshot.ws.map((c) => c.type));
  const restPaths = new Set(snapshot.rest.map((r) => normalizePath(r.path)));
  const missing = [];
  for (const [type, files] of used.ws) {
    if (!wsTypes.has(type) && !allowed(allow.ws, type))
      missing.push({ kind: "ws", name: type, files });
  }
  for (const [path, files] of used.rest) {
    if (!matchesRoute(restPaths, path) && !allowed(allow.rest, path)) {
      missing.push({ kind: "rest", name: path, files });
    }
  }
  return { missing, used, coverage: { ws: used.ws.size, rest: used.rest.size } };
}

function diff(oldSnap, newSnap) {
  const used = usage();
  const lines = [];
  const breaking = [];
  const section = (title, key, id, usedMap, norm) => {
    const before = new Map(oldSnap[key].map((e) => [e[id], e]));
    const after = new Map(newSnap[key].map((e) => [e[id], e]));
    const added = [...after.keys()].filter((k) => !before.has(k));
    const removed = [...before.keys()].filter((k) => !after.has(k));
    const changed = [...after.keys()].filter((k) => {
      const a = before.get(k);
      const b = after.get(k);
      return a && JSON.stringify(a) !== JSON.stringify(b);
    });
    const tools = (k) => {
      const exact = usedMap.get(norm(k));
      if (exact || key !== "rest") return exact;
      const hit = [...usedMap.keys()].find((u) => matchesRoute(new Set([norm(k)]), u));
      return hit && usedMap.get(hit);
    };
    const describe = (k) => {
      const a = before.get(k);
      const b = after.get(k);
      if (key === "rest") return `methods ${a.methods.join(",")} → ${b.methods.join(",")}`;
      const gone = a.params.filter((p) => !b.params.includes(p));
      const fresh = b.params.filter((p) => !a.params.includes(p));
      const parts = [];
      if (fresh.length) parts.push(`added ${fresh.map((p) => `\`${p}\``).join(", ")}`);
      if (gone.length) parts.push(`removed ${gone.map((p) => `\`${p}\``).join(", ")}`);
      return parts.length ? parts.join("; ") : "schema body changed";
    };
    for (const k of removed)
      if (tools(k)) breaking.push(`\`${k}\` was removed — used by ${tools(k).join(", ")}`);
    for (const k of changed) {
      if (tools(k))
        breaking.push(`\`${k}\` changed (${describe(k)}) — used by ${tools(k).join(", ")}`);
    }
    lines.push(`### ${title}`, "");
    if (!added.length && !removed.length && !changed.length) lines.push("No changes.", "");
    if (added.length)
      lines.push(`**Added (${added.length})**`, "", ...added.map((k) => `- \`${k}\``), "");
    if (removed.length) {
      lines.push(`**Removed (${removed.length})**`, "", ...removed.map((k) => `- \`${k}\``), "");
    }
    if (changed.length) {
      lines.push(
        `**Changed (${changed.length})**`,
        "",
        ...changed.map((k) => `- \`${k}\`: ${describe(k)}${tools(k) ? " ⚠ used" : ""}`),
        "",
      );
    }
    return added.length + removed.length + changed.length;
  };
  const total =
    section("WebSocket commands", "ws", "type", used.ws, (k) => k) +
    section("REST routes", "rest", "path", used.rest, normalizePath);
  const head = [`## Home Assistant API changes: ${oldSnap.version} → ${newSnap.version}`, ""];
  if (breaking.length) {
    head.push("### ⚠ Affects tools in this repository", "", ...breaking.map((b) => `- ${b}`), "");
  } else {
    head.push("No command or route used by this server was removed or changed.", "");
  }
  const { missing } = check(newSnap);
  if (missing.length) {
    head.push(
      "### Used but not found in the new snapshot",
      "",
      ...missing.map((m) => `- \`${m.name}\` (${m.kind}) — ${m.files.join(", ")}`),
      "",
    );
  }
  return {
    report: [...head, ...lines].join("\n"),
    total,
    breaking: breaking.length + missing.length,
  };
}

const [mode, ...args] = process.argv.slice(2);

if (mode === "snapshot") {
  const [haDir, version, out = SNAPSHOT] = args;
  if (!haDir || !version)
    throw new Error("usage: ha-api.mjs snapshot <ha-core-dir> <version> [out.json]");
  const snapshot = { version, ...extract(haDir) };
  writeFileSync(out, `${JSON.stringify(snapshot, null, 1)}\n`);
  console.log(
    `${version}: ${snapshot.ws.length} WebSocket commands, ${snapshot.rest.length} REST routes`,
  );
} else if (mode === "check") {
  const snapshot = loadJson(SNAPSHOT);
  const { missing, coverage, used } = check(snapshot);
  const scanned = (map) =>
    [...map.values()].filter((files) => files.some((f) => f !== "ha-api/allow.json")).length;
  if (scanned(used.ws) === 0 || scanned(used.rest) === 0) {
    console.error("The scan of src/tools/**/*.rs found no WebSocket commands or REST routes.");
    process.exit(1);
  }
  console.log(
    `Home Assistant ${snapshot.version}: this server uses ${coverage.ws} of ${snapshot.ws.length} WebSocket commands and ${coverage.rest} of ${snapshot.rest.length} REST routes`,
  );
  if (missing.length) {
    console.error(
      "\nUsed by src/tools but not in ha-api/snapshot.json (fix the tool or add to ha-api/allow.json):",
    );
    for (const m of missing)
      console.error(`  ${m.kind.padEnd(4)} ${m.name}  (${m.files.join(", ")})`);
    process.exit(1);
  }
} else if (mode === "used") {
  const used = usage();
  const plain = (map) =>
    Object.fromEntries([...map].sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
  console.log(JSON.stringify({ ws: plain(used.ws), rest: plain(used.rest) }, null, 1));
} else if (mode === "uncovered") {
  const snapshot = loadJson(SNAPSHOT);
  const used = usage();
  const restUsed = new Set(used.rest.keys());
  for (const c of snapshot.ws) if (!used.ws.has(c.type)) console.log(`ws   ${c.type}`);
  for (const r of snapshot.rest) {
    if (!matchesRoute(restUsed, normalizePath(r.path)))
      console.log(`rest ${r.methods.join(",").padEnd(16)} ${r.path}`);
  }
} else if (mode === "diff") {
  const [oldPath, newPath = SNAPSHOT] = args;
  if (!oldPath) throw new Error("usage: ha-api.mjs diff <old-snapshot.json> [new-snapshot.json]");
  const result = diff(loadJson(oldPath), loadJson(newPath));
  console.log(result.report);
  if (process.env.GITHUB_OUTPUT) {
    writeFileSync(
      process.env.GITHUB_OUTPUT,
      `changes=${result.total}\nbreaking=${result.breaking}\n`,
      {
        flag: "a",
      },
    );
  }
} else {
  console.error(
    "usage: ha-api.mjs <snapshot <ha-core-dir> <version> [out] | check | uncovered | diff <old> [new]>",
  );
  process.exit(2);
}
