import { describe, it, expect } from "vitest";
import { TOOLSETS, parseToolOptions, registerToolsets } from "../toolsets.js";

function registered(env: Record<string, string | undefined>) {
  const names: string[] = [];
  const server = { tool: (name: string) => names.push(name) };
  registerToolsets(server as any, {} as any, {} as any, parseToolOptions(env));
  return names;
}

const defaults = TOOLSETS.filter((t) => t.enabledByDefault).map((t) => t.name);

describe("parseToolOptions", () => {
  it("enables the default toolsets when HASS_TOOLSETS is unset", () => {
    const options = parseToolOptions({});
    expect([...options.toolsets].sort()).toEqual([...defaults].sort());
    expect(options.readOnly).toBe(false);
    expect(options.disabledTools.size).toBe(0);
    expect(options.warnings).toEqual([]);
  });

  it("keeps device control and raw passthrough off by default", () => {
    expect(defaults).not.toContain("control");
    expect(defaults).not.toContain("raw");
  });

  it("uses only the listed toolsets", () => {
    const options = parseToolOptions({ HASS_TOOLSETS: " Entities, templates " });
    expect([...options.toolsets]).toEqual(["entities", "templates"]);
  });

  it("supports default, all and -name tokens", () => {
    const plus = parseToolOptions({ HASS_TOOLSETS: "default,control" });
    expect(plus.toolsets.has("control")).toBe(true);
    expect(plus.toolsets.has("entities")).toBe(true);
    const all = parseToolOptions({ HASS_TOOLSETS: "all,-raw" });
    expect(all.toolsets.size).toBe(TOOLSETS.length - 1);
    expect(all.toolsets.has("raw")).toBe(false);
    const minus = parseToolOptions({ HASS_TOOLSETS: "-zha,-hacs" });
    expect([...minus.toolsets].sort()).toEqual(
      defaults.filter((n) => n !== "zha" && n !== "hacs").sort(),
    );
  });

  it("warns about unknown toolsets and ignores them", () => {
    const options = parseToolOptions({ HASS_TOOLSETS: "entities,nope,-alsonope" });
    expect([...options.toolsets]).toEqual(["entities"]);
    expect(options.warnings).toHaveLength(2);
    expect(options.warnings[0]).toContain("nope");
  });

  it("parses HASS_READ_ONLY and HASS_DISABLED_TOOLS", () => {
    expect(parseToolOptions({ HASS_READ_ONLY: "true" }).readOnly).toBe(true);
    expect(parseToolOptions({ HASS_READ_ONLY: "1" }).readOnly).toBe(true);
    expect(parseToolOptions({ HASS_READ_ONLY: "false" }).readOnly).toBe(false);
    const options = parseToolOptions({ HASS_DISABLED_TOOLS: "reload, remove_entity" });
    expect([...options.disabledTools]).toEqual(["reload", "remove_entity"]);
  });
});

describe("registerToolsets", () => {
  const all = registered({ HASS_TOOLSETS: "all" });

  it("registers no tool name twice across all toolsets", () => {
    const dupes = all.filter((n, i) => all.indexOf(n) !== i);
    expect(dupes).toEqual([]);
  });

  it("every declared write tool exists in its toolset", () => {
    for (const toolset of TOOLSETS) {
      const names = registered({ HASS_TOOLSETS: toolset.name });
      expect(names.length).toBeGreaterThan(0);
      for (const name of toolset.write) expect(names, toolset.name).toContain(name);
    }
  });

  it("registers only default toolsets without configuration", () => {
    const names = registered({});
    expect(names).toContain("list_entities");
    expect(names).toContain("rename_device");
    expect(names).not.toContain("call_service");
    expect(names).not.toContain("ws_command");
  });

  it("drops every write tool in read-only mode", () => {
    const names = registered({ HASS_TOOLSETS: "all", HASS_READ_ONLY: "true" });
    const writes = TOOLSETS.flatMap((t) => t.write);
    expect(names.filter((n) => writes.includes(n))).toEqual([]);
    expect(names).toContain("list_entities");
    expect(names.length).toBe(all.length - writes.length);
  });

  it("drops individually disabled tools", () => {
    const names = registered({ HASS_DISABLED_TOOLS: "reload,list_zha_groups" });
    expect(names).not.toContain("reload");
    expect(names).not.toContain("list_zha_groups");
    expect(names).toContain("list_entities");
  });
});
