import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";

interface RefreshToken {
  id: string;
  type?: string;
  is_current?: boolean;
}

interface CurrentUser {
  id: string;
}

const SECRET_KEYS = new Set([
  "token",
  "access_token",
  "refresh_token",
  "jwt_key",
  "password",
  "client_secret",
]);

const groupIds = z
  .array(z.enum(["system-admin", "system-users", "system-read-only"]))
  .describe(
    "Permission groups: 'system-admin' (administrator), 'system-users' (regular user), 'system-read-only' (read-only)",
  );

function stripSecrets(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(stripSecrets);
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(
      Object.entries(value)
        .filter(([key]) => !SECRET_KEYS.has(key))
        .map(([key, inner]) => [key, stripSecrets(inner)]),
    );
  }
  return value;
}

export function registerAuthTools(server: McpServer, ws: HassWsClient) {
  server.tool(
    "get_current_user",
    "Get the Home Assistant user this server authenticates as via the WebSocket API (auth/current_user): id, name, is_owner, is_admin, the login credentials it has (auth_provider_type/id) and its multi-factor modules. Use it to confirm the token's identity and whether it is an administrator before attempting config writes.",
    {},
    async () => {
      try {
        return ok(stripSecrets(await ws.command("auth/current_user")));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_users",
    "List all Home Assistant users via the WebSocket API (config/auth/list): id, username (null if the user has no username/password login), name, is_owner, is_active, local_only (may only log in from the local network), system_generated (Supervisor, add-on and other internal users), group_ids and credentials types. Passwords and tokens are never part of it. Requires an admin token.",
    {},
    async () => {
      try {
        const list = (stripSecrets(await ws.command("config/auth/list")) ?? []) as unknown[];
        return ok({ count: list.length, users: list });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_user",
    "Create a Home Assistant user via the WebSocket API (config/auth/create) with a name, optional permission groups and an optional local-only restriction. The new user has NO login credentials yet, so it cannot sign in until a username/password (or another login method) is added in the Home Assistant UI — this server cannot set passwords. Granting 'system-admin' makes the user an administrator. Returns { user }. Requires an admin token.",
    {
      name: z.string().describe("Display name of the new user"),
      group_ids: groupIds
        .optional()
        .describe("Permission groups; normally set one (default: none)"),
      local_only: z
        .boolean()
        .optional()
        .describe("Only allow this user to log in from the local network"),
    },
    async ({ name, group_ids, local_only }) => {
      try {
        const payload: Record<string, unknown> = { name };
        if (group_ids !== undefined) payload.group_ids = group_ids;
        if (local_only !== undefined) payload.local_only = local_only;
        return ok(stripSecrets(await ws.command("config/auth/create", payload)));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_user",
    "Update a Home Assistant user via the WebSocket API (config/auth/update): rename, activate/deactivate (is_active), change permission groups or the local-only restriction. Only the given fields change. Refuses system-generated users, deactivating the owner, and — to avoid locking this server out — changing is_active, group_ids or local_only of the account this server authenticates as (see get_current_user); renaming that account is fine. Returns { user }. Requires an admin token.",
    {
      user_id: z.string().describe("User id from list_users"),
      name: z.string().optional().describe("New display name"),
      is_active: z
        .boolean()
        .optional()
        .describe("false deactivates (blocks login), true reactivates"),
      group_ids: groupIds.optional().describe("Replaces the user's permission groups"),
      local_only: z.boolean().optional().describe("Only allow login from the local network"),
    },
    async ({ user_id, name, is_active, group_ids, local_only }) => {
      try {
        if (
          name === undefined &&
          is_active === undefined &&
          group_ids === undefined &&
          local_only === undefined
        ) {
          throw new Error(
            "Provide at least one of 'name', 'is_active', 'group_ids' or 'local_only' to update",
          );
        }
        if (is_active !== undefined || group_ids !== undefined || local_only !== undefined) {
          const me = (await ws.command("auth/current_user")) as CurrentUser;
          if (me?.id === user_id) {
            throw new Error(
              "Refusing to change is_active, group_ids or local_only of the account this server authenticates as — that could lock it out. Change it in the Home Assistant UI instead.",
            );
          }
        }
        const payload: Record<string, unknown> = { user_id };
        if (name !== undefined) payload.name = name;
        if (is_active !== undefined) payload.is_active = is_active;
        if (group_ids !== undefined) payload.group_ids = group_ids;
        if (local_only !== undefined) payload.local_only = local_only;
        return ok(stripSecrets(await ws.command("config/auth/update", payload)));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_user",
    "DELETE a Home Assistant user via the WebSocket API (config/auth/delete) together with its credentials and all of its refresh/long-lived tokens, so everything signed in as that user is logged out. Cannot be undone. Home Assistant refuses to delete your own account, the owner and system-generated users. A linked person entry is kept but unlinked from the user. Requires an admin token.",
    { user_id: z.string().describe("User id from list_users") },
    async ({ user_id }) => {
      try {
        await ws.command("config/auth/delete", { user_id });
        return ok({ deleted: user_id });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_refresh_tokens",
    "List the refresh and long-lived access tokens of the user this server authenticates as via the WebSocket API (auth/refresh_tokens) — metadata only: id, type (normal/long_lived_access_token/system), client_name, client_id, client_icon, created_at, last_used_at, last_used_ip, expire_at, auth_provider_type and is_current (true for the token this server itself uses). The token secrets are never returned. Only the calling user's own tokens are listed, not other users'.",
    {},
    async () => {
      try {
        const list = (stripSecrets(await ws.command("auth/refresh_tokens")) ?? []) as unknown[];
        return ok({ count: list.length, tokens: list });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_refresh_token",
    "Revoke one refresh or long-lived access token of the user this server authenticates as via the WebSocket API (auth/delete_refresh_token): whatever uses it (a browser session, the companion app, an integration) is logged out and must sign in again; it cannot be undone. Refuses the token this server itself uses (is_current in list_refresh_tokens) because that would lock it out. Get the id from list_refresh_tokens.",
    {
      refresh_token_id: z.string().describe("The token's 'id' from list_refresh_tokens"),
    },
    async ({ refresh_token_id }) => {
      try {
        const tokens = ((await ws.command("auth/refresh_tokens")) ?? []) as RefreshToken[];
        if (tokens.find((t) => t.id === refresh_token_id)?.is_current) {
          throw new Error(
            "Refusing to revoke the token this server authenticates with — that would lock it out. Revoke it from the Home Assistant profile page instead.",
          );
        }
        await ws.command("auth/delete_refresh_token", { refresh_token_id });
        return ok({ deleted: refresh_token_id });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_all_refresh_tokens",
    "Revoke ALL refresh and long-lived access tokens of the user this server authenticates as, EXCEPT the one this server itself uses, via the WebSocket API (auth/delete_all_refresh_tokens with delete_current_token=false). Every other session, the companion apps and integrations using that user's tokens are logged out and must sign in again. Optionally limit it to one token_type. Cannot be undone. Returns { deleted_count, token_type }.",
    {
      token_type: z
        .enum(["normal", "long_lived_access_token"])
        .optional()
        .describe(
          "Only this type: 'normal' (login sessions and app tokens) or 'long_lived_access_token'",
        ),
    },
    async ({ token_type }) => {
      try {
        const tokens = ((await ws.command("auth/refresh_tokens")) ?? []) as RefreshToken[];
        const deleted_count = tokens.filter(
          (t) => !t.is_current && (token_type === undefined || t.type === token_type),
        ).length;
        const payload: Record<string, unknown> = { delete_current_token: false };
        if (token_type !== undefined) payload.token_type = token_type;
        await ws.command("auth/delete_all_refresh_tokens", payload);
        return ok({ deleted_count, token_type: token_type ?? "all" });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_refresh_token_expiry",
    "Enable or disable automatic expiry of a refresh/long-lived token of the user this server authenticates as via the WebSocket API (auth/refresh_token_set_expiry). Enabling makes the token expire 90 days after it was last used (an existing expiry is kept); disabling removes the expiry so it never expires. Get the id from list_refresh_tokens (expire_at shows the current state).",
    {
      refresh_token_id: z.string().describe("The token's 'id' from list_refresh_tokens"),
      enable_expiry: z
        .boolean()
        .describe("true to let it expire after 90 days unused, false to never expire"),
    },
    async ({ refresh_token_id, enable_expiry }) => {
      try {
        await ws.command("auth/refresh_token_set_expiry", { refresh_token_id, enable_expiry });
        return ok({ refresh_token_id, expiry_enabled: enable_expiry });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_own_profile",
    "Update the display name and/or picture of the user this server authenticates as, and of the person entry linked to it, via the WebSocket API (person/update_own_profile). name is trimmed and must not be empty; picture must be an image already uploaded to Home Assistant ('/api/image/serve/<32-hex id>/512x512' style path) or null to remove it, and needs a storage-managed person linked to the user. Returns { user_name, person }. Not allowed for system-generated users.",
    {
      name: z.string().optional().describe("New display name"),
      picture: z
        .string()
        .nullable()
        .optional()
        .describe("Uploaded image path such as '/api/image/serve/<id>/512x512', or null to remove"),
    },
    async ({ name, picture }) => {
      try {
        if (name === undefined && picture === undefined) {
          throw new Error("Provide at least one of 'name' or 'picture' to update");
        }
        const payload: Record<string, unknown> = {};
        if (name !== undefined) payload.name = name;
        if (picture !== undefined) payload.picture = picture;
        return ok(await ws.command("person/update_own_profile", payload));
      } catch (e) {
        return err(e);
      }
    },
  );
}
