import { describe, it, expect, vi } from "vitest";
import { registerDashboardTools } from "../tools/dashboards.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerDashboardTools(server as any, { command } as any);
  return tools;
}

describe("dashboard tools", () => {
  it("registers every dashboard and frontend tool", () => {
    const tools = collectTools(vi.fn());
    expect([...tools.keys()].sort()).toEqual([
      "create_dashboard",
      "delete_dashboard",
      "delete_dashboard_config",
      "get_dashboard_config",
      "get_frontend_themes",
      "get_frontend_translations",
      "get_lovelace_info",
      "list_dashboards",
      "list_frontend_panels",
      "list_persistent_notifications",
      "save_dashboard_config",
      "update_dashboard",
    ]);
  });

  it("list_dashboards passes the result through", async () => {
    const command = vi.fn().mockResolvedValue([
      { id: "map", url_path: "map", title: "Map", mode: "storage" },
      { url_path: "yaml-dash", title: "Yaml", mode: "yaml", filename: "dash.yaml" },
    ]);
    const tools = collectTools(command);
    const res = await tools.get("list_dashboards")!({});
    expect(command).toHaveBeenCalledWith("lovelace/dashboards/list");
    const payload = JSON.parse(res.content[0].text);
    expect(payload).toHaveLength(2);
    expect(payload[1].mode).toBe("yaml");
  });

  it("create_dashboard sends only the provided fields", async () => {
    const command = vi
      .fn()
      .mockResolvedValue({ id: "energy_overview", url_path: "energy-overview" });
    const tools = collectTools(command);
    const res = await tools.get("create_dashboard")!({
      url_path: "energy-overview",
      title: "Energy",
    });
    expect(command).toHaveBeenCalledWith("lovelace/dashboards/create", {
      url_path: "energy-overview",
      title: "Energy",
    });
    expect(JSON.parse(res.content[0].text).id).toBe("energy_overview");
  });

  it("create_dashboard forwards the optional fields including allow_single_word", async () => {
    const command = vi.fn().mockResolvedValue({});
    const tools = collectTools(command);
    await tools.get("create_dashboard")!({
      url_path: "map",
      title: "Map",
      icon: "mdi:map",
      require_admin: true,
      show_in_sidebar: false,
      allow_single_word: true,
    });
    expect(command).toHaveBeenCalledWith("lovelace/dashboards/create", {
      url_path: "map",
      title: "Map",
      icon: "mdi:map",
      require_admin: true,
      show_in_sidebar: false,
      allow_single_word: true,
    });
  });

  it("update_dashboard sends only the provided fields", async () => {
    const command = vi.fn().mockResolvedValue({ id: "energy_overview", title: "Power" });
    const tools = collectTools(command);
    const res = await tools.get("update_dashboard")!({
      dashboard_id: "energy_overview",
      title: "Power",
      show_in_sidebar: false,
    });
    expect(command).toHaveBeenCalledWith("lovelace/dashboards/update", {
      dashboard_id: "energy_overview",
      title: "Power",
      show_in_sidebar: false,
    });
    expect(JSON.parse(res.content[0].text).title).toBe("Power");
  });

  it("update_dashboard forwards a null icon to remove the icon", async () => {
    const command = vi.fn().mockResolvedValue({});
    const tools = collectTools(command);
    await tools.get("update_dashboard")!({ dashboard_id: "energy_overview", icon: null });
    expect(command).toHaveBeenCalledWith("lovelace/dashboards/update", {
      dashboard_id: "energy_overview",
      icon: null,
    });
  });

  it("update_dashboard forwards require_admin false", async () => {
    const command = vi.fn().mockResolvedValue({});
    const tools = collectTools(command);
    await tools.get("update_dashboard")!({ dashboard_id: "energy_overview", require_admin: false });
    expect(command).toHaveBeenCalledWith("lovelace/dashboards/update", {
      dashboard_id: "energy_overview",
      require_admin: false,
    });
  });

  it("update_dashboard requires at least one field to change", async () => {
    const command = vi.fn();
    const tools = collectTools(command);
    const res = await tools.get("update_dashboard")!({ dashboard_id: "energy_overview" });
    expect(command).not.toHaveBeenCalled();
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("at least one");
  });

  it("delete_dashboard sends the dashboard_id", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("delete_dashboard")!({ dashboard_id: "energy_overview" });
    expect(command).toHaveBeenCalledWith("lovelace/dashboards/delete", {
      dashboard_id: "energy_overview",
    });
    expect(JSON.parse(res.content[0].text)).toEqual({
      dashboard_id: "energy_overview",
      deleted: true,
    });
  });

  it("get_dashboard_config reads the default dashboard with an empty payload", async () => {
    const command = vi.fn().mockResolvedValue({ title: "Home", views: [] });
    const tools = collectTools(command);
    const res = await tools.get("get_dashboard_config")!({});
    expect(command).toHaveBeenCalledWith("lovelace/config", {});
    expect(JSON.parse(res.content[0].text)).toEqual({ title: "Home", views: [] });
  });

  it("get_dashboard_config sends url_path and force", async () => {
    const command = vi.fn().mockResolvedValue({ views: [] });
    const tools = collectTools(command);
    await tools.get("get_dashboard_config")!({ url_path: "energy-overview", force: true });
    expect(command).toHaveBeenCalledWith("lovelace/config", {
      url_path: "energy-overview",
      force: true,
    });
  });

  it("save_dashboard_config saves to the default dashboard when url_path is omitted", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const config = { title: "Home", views: [{ title: "Main", cards: [] }] };
    const res = await tools.get("save_dashboard_config")!({ config });
    expect(command).toHaveBeenCalledWith("lovelace/config/save", { config });
    expect(JSON.parse(res.content[0].text)).toEqual({ url_path: null, saved: true });
  });

  it("save_dashboard_config targets the given url_path", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const config = { strategy: { type: "map" } };
    const res = await tools.get("save_dashboard_config")!({ config, url_path: "map" });
    expect(command).toHaveBeenCalledWith("lovelace/config/save", { config, url_path: "map" });
    expect(JSON.parse(res.content[0].text)).toEqual({ url_path: "map", saved: true });
  });

  it("delete_dashboard_config deletes the default dashboard's config when url_path is omitted", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("delete_dashboard_config")!({});
    expect(command).toHaveBeenCalledWith("lovelace/config/delete", {});
    expect(JSON.parse(res.content[0].text)).toEqual({ url_path: null, deleted: true });
  });

  it("delete_dashboard_config targets the given url_path", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("delete_dashboard_config")!({ url_path: "energy-overview" });
    expect(command).toHaveBeenCalledWith("lovelace/config/delete", { url_path: "energy-overview" });
    expect(JSON.parse(res.content[0].text)).toEqual({
      url_path: "energy-overview",
      deleted: true,
    });
  });

  it("get_lovelace_info passes the resource mode through", async () => {
    const command = vi.fn().mockResolvedValue({ resource_mode: "storage" });
    const tools = collectTools(command);
    const res = await tools.get("get_lovelace_info")!({});
    expect(command).toHaveBeenCalledWith("lovelace/info");
    expect(JSON.parse(res.content[0].text)).toEqual({ resource_mode: "storage" });
  });

  it("list_frontend_panels uses the unprefixed get_panels command", async () => {
    const command = vi.fn().mockResolvedValue({
      map: { component_name: "map", title: "map", url_path: "map", require_admin: false },
    });
    const tools = collectTools(command);
    const res = await tools.get("list_frontend_panels")!({});
    expect(command).toHaveBeenCalledWith("get_panels");
    expect(JSON.parse(res.content[0].text).map.component_name).toBe("map");
  });

  it("get_frontend_themes passes the result through", async () => {
    const command = vi.fn().mockResolvedValue({
      themes: { dark_blue: { "primary-color": "#123456" } },
      default_theme: "default",
      default_dark_theme: null,
    });
    const tools = collectTools(command);
    const res = await tools.get("get_frontend_themes")!({});
    expect(command).toHaveBeenCalledWith("frontend/get_themes");
    const payload = JSON.parse(res.content[0].text);
    expect(payload.default_theme).toBe("default");
    expect(payload.themes.dark_blue["primary-color"]).toBe("#123456");
  });

  it("get_frontend_translations sends language and category only when nothing else is given", async () => {
    const command = vi.fn().mockResolvedValue({ resources: {} });
    const tools = collectTools(command);
    await tools.get("get_frontend_translations")!({ language: "de", category: "entity" });
    expect(command).toHaveBeenCalledWith("frontend/get_translations", {
      language: "de",
      category: "entity",
    });
  });

  it("get_frontend_translations forwards integration and config_flow", async () => {
    const command = vi
      .fn()
      .mockResolvedValue({ resources: { "component.hue.title": "Philips Hue" } });
    const tools = collectTools(command);
    const res = await tools.get("get_frontend_translations")!({
      language: "en",
      category: "title",
      integration: ["hue", "light"],
      config_flow: false,
    });
    expect(command).toHaveBeenCalledWith("frontend/get_translations", {
      language: "en",
      category: "title",
      integration: ["hue", "light"],
      config_flow: false,
    });
    expect(JSON.parse(res.content[0].text).resources["component.hue.title"]).toBe("Philips Hue");
  });

  it("list_persistent_notifications passes the notifications through", async () => {
    const command = vi.fn().mockResolvedValue([
      {
        notification_id: "config_entry_discovery",
        title: null,
        message: "New devices discovered",
        created_at: "2026-11-28T08:00:00+00:00",
      },
    ]);
    const tools = collectTools(command);
    const res = await tools.get("list_persistent_notifications")!({});
    expect(command).toHaveBeenCalledWith("persistent_notification/get");
    expect(JSON.parse(res.content[0].text)[0].notification_id).toBe("config_entry_discovery");
  });

  it("returns an MCP error when the websocket command rejects", async () => {
    const command = vi
      .fn()
      .mockRejectedValue(new Error("Home Assistant WebSocket error: No config found."));
    const tools = collectTools(command);
    const res = await tools.get("get_dashboard_config")!({ url_path: "new-dash" });
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("No config found");
  });

  it("returns an MCP error from a write tool when the websocket command rejects", async () => {
    const command = vi.fn().mockRejectedValue(new Error("Unauthorized"));
    const tools = collectTools(command);
    const res = await tools.get("save_dashboard_config")!({ config: { views: [] } });
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("Unauthorized");
  });
});
