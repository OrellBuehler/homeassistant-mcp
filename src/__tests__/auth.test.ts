import { describe, it, expect, vi } from "vitest";
import { registerAuthTools } from "../tools/auth.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerAuthTools(server as any, { command } as any);
  return tools;
}

function payload(res: { content: { text: string }[] }) {
  return JSON.parse(res.content[0].text);
}

function router(results: Record<string, unknown>) {
  return vi.fn(async (type: string) => {
    if (!(type in results)) throw new Error(`unexpected command ${type}`);
    return results[type];
  });
}

const tokens = [
  {
    id: "t-current",
    type: "long_lived_access_token",
    client_name: "homeassistant-mcp",
    is_current: true,
    token: "SECRET-1",
    jwt_key: "SECRET-2",
  },
  { id: "t-app", type: "normal", client_name: "Companion", is_current: false },
  { id: "t-ci", type: "long_lived_access_token", client_name: "CI", is_current: false },
  { id: "t-browser", type: "normal", client_name: "Firefox", is_current: false },
];

const user = {
  id: "u1",
  username: "anna",
  name: "Anna",
  is_owner: false,
  is_active: true,
  local_only: false,
  system_generated: false,
  group_ids: ["system-users"],
  credentials: [{ type: "homeassistant" }],
};

describe("auth tools", () => {
  it("registers every tool", () => {
    const tools = collectTools(vi.fn());
    expect([...tools.keys()].sort()).toEqual(
      [
        "create_user",
        "delete_all_refresh_tokens",
        "delete_refresh_token",
        "delete_user",
        "get_current_user",
        "list_refresh_tokens",
        "list_users",
        "set_refresh_token_expiry",
        "update_own_profile",
        "update_user",
      ].sort(),
    );
  });

  it("get_current_user returns the identity", async () => {
    const me = {
      id: "u-me",
      name: "MCP",
      is_owner: false,
      is_admin: true,
      credentials: [{ auth_provider_type: "homeassistant", auth_provider_id: null }],
      mfa_modules: [{ id: "totp", name: "TOTP", enabled: false }],
    };
    const command = vi.fn().mockResolvedValue(me);
    const tools = collectTools(command);
    const res = await tools.get("get_current_user")!({});
    expect(command).toHaveBeenCalledWith("auth/current_user");
    expect(payload(res)).toEqual(me);
  });

  it("list_users wraps the users", async () => {
    const command = vi.fn().mockResolvedValue([user]);
    const tools = collectTools(command);
    const res = await tools.get("list_users")!({});
    expect(command).toHaveBeenCalledWith("config/auth/list");
    expect(payload(res)).toEqual({ count: 1, users: [user] });
  });

  describe("create_user", () => {
    it("sends only the name by default", async () => {
      const command = vi.fn().mockResolvedValue({ user });
      const tools = collectTools(command);
      const res = await tools.get("create_user")!({ name: "Anna" });
      expect(command).toHaveBeenCalledWith("config/auth/create", { name: "Anna" });
      expect(payload(res)).toEqual({ user });
    });

    it("forwards group_ids and local_only", async () => {
      const command = vi.fn().mockResolvedValue({ user });
      const tools = collectTools(command);
      await tools.get("create_user")!({
        name: "Anna",
        group_ids: ["system-read-only"],
        local_only: false,
      });
      expect(command).toHaveBeenCalledWith("config/auth/create", {
        name: "Anna",
        group_ids: ["system-read-only"],
        local_only: false,
      });
    });
  });

  describe("update_user", () => {
    it("renames without looking up the current user", async () => {
      const command = vi.fn().mockResolvedValue({ user });
      const tools = collectTools(command);
      const res = await tools.get("update_user")!({ user_id: "u1", name: "Anna B" });
      expect(command).toHaveBeenCalledTimes(1);
      expect(command).toHaveBeenCalledWith("config/auth/update", { user_id: "u1", name: "Anna B" });
      expect(payload(res)).toEqual({ user });
    });

    it("updates groups, activation and local_only for another user", async () => {
      const command = router({
        "auth/current_user": { id: "u-me" },
        "config/auth/update": { user },
      });
      const tools = collectTools(command);
      await tools.get("update_user")!({
        user_id: "u1",
        is_active: false,
        group_ids: ["system-users"],
        local_only: true,
      });
      expect(command).toHaveBeenCalledWith("auth/current_user");
      expect(command).toHaveBeenLastCalledWith("config/auth/update", {
        user_id: "u1",
        is_active: false,
        group_ids: ["system-users"],
        local_only: true,
      });
    });

    it.each([{ is_active: false }, { group_ids: ["system-users"] }, { local_only: true }])(
      "refuses to change the account this server uses (%j)",
      async (change) => {
        const command = router({ "auth/current_user": { id: "u-me" } });
        const tools = collectTools(command);
        const res = await tools.get("update_user")!({ user_id: "u-me", ...change });
        expect(res.isError).toBe(true);
        expect(res.content[0].text).toContain("lock it out");
        expect(command).not.toHaveBeenCalledWith("config/auth/update", expect.anything());
      },
    );

    it("requires at least one field", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("update_user")!({ user_id: "u1" });
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("at least one");
    });
  });

  it("delete_user sends the user id", async () => {
    const command = vi.fn().mockResolvedValue(null);
    const tools = collectTools(command);
    const res = await tools.get("delete_user")!({ user_id: "u1" });
    expect(command).toHaveBeenCalledWith("config/auth/delete", { user_id: "u1" });
    expect(payload(res)).toEqual({ deleted: "u1" });
  });

  describe("list_refresh_tokens", () => {
    it("wraps the tokens and strips any secret fields", async () => {
      const command = vi.fn().mockResolvedValue(tokens);
      const tools = collectTools(command);
      const res = await tools.get("list_refresh_tokens")!({});
      expect(command).toHaveBeenCalledWith("auth/refresh_tokens");
      expect(res.content[0].text).not.toContain("SECRET");
      const p = payload(res);
      expect(p.count).toBe(4);
      expect(p.tokens[0]).toEqual({
        id: "t-current",
        type: "long_lived_access_token",
        client_name: "homeassistant-mcp",
        is_current: true,
      });
    });

    it("strips nested secrets too", async () => {
      const command = vi
        .fn()
        .mockResolvedValue([{ id: "a", extra: { access_token: "SECRET", keep: 1 } }]);
      const tools = collectTools(command);
      const res = await tools.get("list_refresh_tokens")!({});
      expect(res.content[0].text).not.toContain("SECRET");
      expect(payload(res).tokens[0].extra).toEqual({ keep: 1 });
    });
  });

  describe("delete_refresh_token", () => {
    it("deletes another token", async () => {
      const command = router({ "auth/refresh_tokens": tokens, "auth/delete_refresh_token": {} });
      const tools = collectTools(command);
      const res = await tools.get("delete_refresh_token")!({ refresh_token_id: "t-app" });
      expect(command).toHaveBeenLastCalledWith("auth/delete_refresh_token", {
        refresh_token_id: "t-app",
      });
      expect(payload(res)).toEqual({ deleted: "t-app" });
    });

    it("refuses the token this server uses", async () => {
      const command = router({ "auth/refresh_tokens": tokens });
      const tools = collectTools(command);
      const res = await tools.get("delete_refresh_token")!({ refresh_token_id: "t-current" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("lock it out");
      expect(command).not.toHaveBeenCalledWith("auth/delete_refresh_token", expect.anything());
    });

    it("lets Home Assistant reject an unknown token id", async () => {
      const command = vi.fn(async (type: string) => {
        if (type === "auth/refresh_tokens") return tokens;
        throw new Error("Home Assistant WebSocket error: Received invalid token");
      });
      const tools = collectTools(command);
      const res = await tools.get("delete_refresh_token")!({ refresh_token_id: "nope" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("invalid token");
    });
  });

  describe("delete_all_refresh_tokens", () => {
    it("never deletes the current token and counts what goes", async () => {
      const command = router({
        "auth/refresh_tokens": tokens,
        "auth/delete_all_refresh_tokens": {},
      });
      const tools = collectTools(command);
      const res = await tools.get("delete_all_refresh_tokens")!({});
      expect(command).toHaveBeenLastCalledWith("auth/delete_all_refresh_tokens", {
        delete_current_token: false,
      });
      expect(payload(res)).toEqual({ deleted_count: 3, token_type: "all" });
    });

    it("limits to a token type", async () => {
      const command = router({
        "auth/refresh_tokens": tokens,
        "auth/delete_all_refresh_tokens": {},
      });
      const tools = collectTools(command);
      const res = await tools.get("delete_all_refresh_tokens")!({
        token_type: "long_lived_access_token",
      });
      expect(command).toHaveBeenLastCalledWith("auth/delete_all_refresh_tokens", {
        delete_current_token: false,
        token_type: "long_lived_access_token",
      });
      expect(payload(res)).toEqual({ deleted_count: 1, token_type: "long_lived_access_token" });
    });
  });

  it("set_refresh_token_expiry sends the flag", async () => {
    const command = vi.fn().mockResolvedValue({});
    const tools = collectTools(command);
    const res = await tools.get("set_refresh_token_expiry")!({
      refresh_token_id: "t-ci",
      enable_expiry: false,
    });
    expect(command).toHaveBeenCalledWith("auth/refresh_token_set_expiry", {
      refresh_token_id: "t-ci",
      enable_expiry: false,
    });
    expect(payload(res)).toEqual({ refresh_token_id: "t-ci", expiry_enabled: false });
  });

  describe("update_own_profile", () => {
    it("sends the name", async () => {
      const result = { user_name: "New Name", person: null };
      const command = vi.fn().mockResolvedValue(result);
      const tools = collectTools(command);
      const res = await tools.get("update_own_profile")!({ name: "New Name" });
      expect(command).toHaveBeenCalledWith("person/update_own_profile", { name: "New Name" });
      expect(payload(res)).toEqual(result);
    });

    it("forwards a null picture to remove it", async () => {
      const command = vi.fn().mockResolvedValue({ user_name: "A", person: {} });
      const tools = collectTools(command);
      await tools.get("update_own_profile")!({ picture: null });
      expect(command).toHaveBeenCalledWith("person/update_own_profile", { picture: null });
    });

    it("requires name or picture", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("update_own_profile")!({});
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("at least one");
    });
  });

  it("propagates WebSocket errors as isError results", async () => {
    const command = vi
      .fn()
      .mockRejectedValue(new Error("Home Assistant WebSocket error: Unauthorized"));
    const tools = collectTools(command);
    for (const [name, args] of [
      ["list_users", {}],
      ["delete_user", { user_id: "u1" }],
      ["create_user", { name: "x" }],
      ["get_current_user", {}],
    ] as [string, any][]) {
      const res = await tools.get(name)!(args);
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Unauthorized");
    }
  });
});
