import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err } from "../hass/format.js";
import type { HassWsClient } from "../hass/ws.js";

interface ManagerBackup {
  backup_id: string;
  name?: string;
  date?: string;
  homeassistant_version?: string | null;
  homeassistant_included?: boolean;
  database_included?: boolean;
  folders?: string[];
  addons?: { slug: string }[];
  agents?: Record<string, { protected?: boolean; size?: number }>;
  with_automatic_settings?: boolean | null;
  failed_addons?: unknown[];
  failed_agent_ids?: string[];
  failed_folders?: string[];
}

interface BackupInfo {
  agent_errors?: Record<string, string>;
  backups?: ManagerBackup[];
  last_attempted_automatic_backup?: string | null;
  last_completed_automatic_backup?: string | null;
  last_action_event?: unknown;
  next_automatic_backup?: string | null;
  next_automatic_backup_additional?: boolean;
  state?: string;
}

interface BackupDetails {
  agent_errors?: Record<string, string>;
  backup?: ManagerBackup | null;
}

interface BackupConfigResult {
  config?: Record<string, unknown> & { create_backup?: Record<string, unknown> };
}

const folderSchema = z
  .enum(["share", "addons/local", "ssl", "media"])
  .describe("Supervisor folder: share, addons/local, ssl or media");

const retentionSchema = () =>
  z
    .object({
      copies: z.number().int().min(1).nullable().optional().describe("Keep this many backups"),
      days: z.number().int().min(1).nullable().optional().describe("Keep backups this many days"),
    })
    .describe("null (or omitted) means no limit for that field");

const notes = {
  job: "The backup runs in the background; poll list_backups until state is idle and check last_action_event for the outcome.",
  restore:
    "Home Assistant is restarting to restore this backup. The connection normally drops now; wait for it to come back and verify with get_config.",
};

function summarize(b: ManagerBackup) {
  const row: Record<string, unknown> = {
    backup_id: b.backup_id,
    name: b.name,
    date: b.date,
    homeassistant_version: b.homeassistant_version ?? null,
    homeassistant_included: b.homeassistant_included,
    database_included: b.database_included,
    folders: b.folders ?? [],
    addons: (b.addons ?? []).map((a) => a.slug),
    agents: b.agents ?? {},
    with_automatic_settings: b.with_automatic_settings ?? null,
  };
  if (b.failed_addons?.length) row.failed_addons = b.failed_addons;
  if (b.failed_agent_ids?.length) row.failed_agent_ids = b.failed_agent_ids;
  if (b.failed_folders?.length) row.failed_folders = b.failed_folders;
  return row;
}

export function registerBackupTools(server: McpServer, ws: HassWsClient) {
  server.tool(
    "list_backups",
    "List stored backups and the backup manager's status via the WebSocket API (backup/info). Returns { count, state, last_action_event, last/next automatic backup times, agent_errors?, backups } with backups newest first: backup_id, name, date, homeassistant_version, what it includes (homeassistant_included, database_included, folders, addons as slugs), agents (per backup location: protected = encrypted, size in bytes) and with_automatic_settings. state is 'idle' when nothing is running ('create_backup', 'restore_backup', ... otherwise) — poll it after create_backup. agent_errors names locations that could not be read. Requires an admin token.",
    {},
    async () => {
      try {
        const info = ((await ws.command("backup/info")) ?? {}) as BackupInfo;
        const backups = [...(info.backups ?? [])]
          .sort((a, b) => (b.date ?? "").localeCompare(a.date ?? ""))
          .map(summarize);
        const out: Record<string, unknown> = {
          count: backups.length,
          state: info.state,
          last_action_event: info.last_action_event ?? null,
          last_attempted_automatic_backup: info.last_attempted_automatic_backup ?? null,
          last_completed_automatic_backup: info.last_completed_automatic_backup ?? null,
          next_automatic_backup: info.next_automatic_backup ?? null,
          next_automatic_backup_additional: info.next_automatic_backup_additional ?? false,
        };
        if (info.agent_errors && Object.keys(info.agent_errors).length > 0) {
          out.agent_errors = info.agent_errors;
        }
        out.backups = backups;
        return ok(out);
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_backup",
    "Get the full details of one backup via the WebSocket API (backup/details): everything list_backups shows plus the add-ons with name and version, extra_metadata, failed_addons/failed_folders and per-location agents. Returns { backup, agent_errors? }; errors if no backup location has that backup_id. Requires an admin token.",
    { backup_id: z.string().describe("Backup id from list_backups") },
    async ({ backup_id }) => {
      try {
        const res = ((await ws.command("backup/details", { backup_id })) ?? {}) as BackupDetails;
        if (!res.backup) {
          const reasons = Object.entries(res.agent_errors ?? {}).map(([a, m]) => `${a}: ${m}`);
          throw new Error(
            `Backup ${backup_id} was not found in any backup location${reasons.length ? ` (${reasons.join("; ")})` : ""}`,
          );
        }
        const out: Record<string, unknown> = { backup: res.backup };
        if (res.agent_errors && Object.keys(res.agent_errors).length > 0) {
          out.agent_errors = res.agent_errors;
        }
        return ok(out);
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_backup_agents",
    "List the backup locations (agents) Home Assistant can store backups in via the WebSocket API (backup/agents/info), e.g. backup.local, hassio.local or a cloud/NAS integration. Returns { count, agents: [{ agent_id, name }] }. The agent_id is what create_backup and restore_backup take. Requires an admin token.",
    {},
    async () => {
      try {
        const res = (await ws.command("backup/agents/info")) as {
          agents?: { agent_id: string; name: string }[];
        };
        const agents = res?.agents ?? [];
        return ok({ count: agents.length, agents });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_backup_config",
    "Get the automatic backup settings via the WebSocket API (backup/config/info): create_backup (agent_ids, include_addons, include_all_addons, include_database, include_folders, name), schedule (recurrence never/daily/custom_days, days, time), global retention (copies, days), per-agent settings (protected, retention), automatic_backups_configured, last_attempted/last_completed automatic backup and next_automatic_backup. The stored encryption password is NEVER returned — create_backup.password_set only says whether one is configured. Requires an admin token.",
    {},
    async () => {
      try {
        const res = ((await ws.command("backup/config/info")) ?? {}) as BackupConfigResult;
        const config = { ...(res.config ?? {}) };
        if (config.create_backup) {
          const { password, ...rest } = config.create_backup;
          config.create_backup = { ...rest, password_set: Boolean(password) };
        }
        return ok({ config });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "update_backup_config",
    "Change the automatic backup settings via the WebSocket API (backup/config/update); changes take effect immediately and reschedule the next backup. Provide any of: create_backup (what automatic backups contain and where they go; merged field by field), schedule, retention, agents (per-location settings, merged per agent) and automatic_backups_configured. CAUTION: schedule and retention REPLACE the whole block — omitted fields reset (schedule recurrence to 'never', retention copies/days to no limit), so always send the complete schedule (recurrence, plus days for custom_days, plus time). Current values come from get_backup_config. Requires an admin token.",
    {
      create_backup: z
        .object({
          agent_ids: z
            .array(z.string())
            .optional()
            .describe("Backup locations, from list_backup_agents"),
          include_addons: z
            .array(z.string())
            .nullable()
            .optional()
            .describe("Add-on slugs to include"),
          include_all_addons: z.boolean().optional(),
          include_database: z.boolean().optional(),
          include_folders: z.array(folderSchema).nullable().optional(),
          name: z.string().nullable().optional().describe("Backup name; null for the default"),
          password: z
            .string()
            .nullable()
            .optional()
            .describe("Encryption password for automatic backups; null disables encryption"),
        })
        .optional()
        .describe("What automatic backups contain; only the given fields change"),
      schedule: z
        .object({
          recurrence: z.enum(["never", "daily", "custom_days"]),
          days: z
            .array(z.enum(["mon", "tue", "wed", "thu", "fri", "sat", "sun"]))
            .optional()
            .describe("Weekdays for custom_days"),
          time: z
            .string()
            .nullable()
            .optional()
            .describe("Local time 'HH:MM' or 'HH:MM:SS'; null for the default (about 04:45)"),
        })
        .optional()
        .describe("When automatic backups run; replaces the whole schedule"),
      retention: retentionSchema().optional(),
      agents: z
        .record(
          z.object({
            protected: z.boolean().optional().describe("Encrypt backups stored at this location"),
            retention: retentionSchema()
              .nullable()
              .optional()
              .describe("Per-location retention; null removes it"),
          }),
        )
        .optional()
        .describe("Per-location settings keyed by agent_id"),
      automatic_backups_configured: z
        .boolean()
        .optional()
        .describe("Whether automatic backups were set up (used by the UI)"),
    },
    async ({ create_backup, schedule, retention, agents, automatic_backups_configured }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (create_backup !== undefined) payload.create_backup = create_backup;
        if (schedule !== undefined) payload.schedule = schedule;
        if (retention !== undefined) payload.retention = retention;
        if (agents !== undefined) payload.agents = agents;
        if (automatic_backups_configured !== undefined) {
          payload.automatic_backups_configured = automatic_backups_configured;
        }
        if (Object.keys(payload).length === 0) {
          throw new Error(
            "Provide at least one of 'create_backup', 'schedule', 'retention', 'agents' or 'automatic_backups_configured'",
          );
        }
        await ws.command("backup/config/update", payload);
        return ok({ updated: Object.keys(payload) });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_backup",
    "Create a backup NOW via the WebSocket API (backup/generate). It copies the Home Assistant configuration (and optionally the database, folders and add-ons) to the chosen backup locations, then returns immediately with { backup_job_id } while the backup runs in the background — poll list_backups (state back to 'idle', last_action_event) for the outcome. Only one backup or restore can run at a time. Add-ons and folders are only available on Supervisor installs. Take one before risky changes such as bulk registry edits, restores or updates. Requires an admin token.",
    {
      agent_ids: z
        .array(z.string())
        .min(1)
        .describe(
          "Backup locations to store it in, from list_backup_agents, e.g. ['backup.local']",
        ),
      name: z
        .string()
        .nullable()
        .optional()
        .describe("Backup name (default 'Custom backup <version>')"),
      password: z
        .string()
        .nullable()
        .optional()
        .describe("Encrypt the backup with this password; keep it, restoring needs it"),
      include_homeassistant: z
        .boolean()
        .optional()
        .describe("Include the Home Assistant configuration (default true)"),
      include_database: z
        .boolean()
        .optional()
        .describe("Include the recorder database (default true)"),
      include_folders: z.array(folderSchema).optional().describe("Extra folders (Supervisor only)"),
      include_addons: z
        .array(z.string())
        .optional()
        .describe("Add-on slugs to include (Supervisor only); exclusive with include_all_addons"),
      include_all_addons: z
        .boolean()
        .optional()
        .describe("Include every add-on (Supervisor only; default false)"),
    },
    async ({
      agent_ids,
      name,
      password,
      include_homeassistant,
      include_database,
      include_folders,
      include_addons,
      include_all_addons,
    }) => {
      try {
        if (include_all_addons && include_addons?.length) {
          throw new Error("Use either include_all_addons or include_addons, not both");
        }
        const payload: Record<string, unknown> = { agent_ids };
        if (name !== undefined) payload.name = name;
        if (password !== undefined) payload.password = password;
        if (include_homeassistant !== undefined)
          payload.include_homeassistant = include_homeassistant;
        if (include_database !== undefined) payload.include_database = include_database;
        if (include_folders !== undefined) payload.include_folders = include_folders;
        if (include_addons !== undefined) payload.include_addons = include_addons;
        if (include_all_addons !== undefined) payload.include_all_addons = include_all_addons;
        const res = (await ws.command("backup/generate", payload)) as { backup_job_id?: string };
        return ok({ backup_job_id: res?.backup_job_id ?? null, note: notes.job });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "create_backup_with_automatic_settings",
    "Create a backup NOW using the stored automatic backup settings via the WebSocket API (backup/generate_with_automatic_settings) — same contents, locations, name and encryption as the scheduled backup (see get_backup_config; Home Assistant itself is always included), and it counts as an automatic backup for retention. Returns { backup_job_id } immediately while the backup runs in the background — poll list_backups. Fails if no backup location is configured. Requires an admin token.",
    {},
    async () => {
      try {
        const res = (await ws.command("backup/generate_with_automatic_settings")) as {
          backup_job_id?: string;
        };
        return ok({ backup_job_id: res?.backup_job_id ?? null, note: notes.job });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_backup",
    "DELETE a backup via the WebSocket API (backup/delete). It is removed from EVERY backup location that holds it (local, cloud, NAS...) and cannot be recovered. Returns { backup_id, deleted, agent_errors } — deleted is false and agent_errors names the locations where removal failed (the backup may then still exist there, or be gone from the others). Requires an admin token.",
    { backup_id: z.string().describe("Backup id from list_backups") },
    async ({ backup_id }) => {
      try {
        const res = ((await ws.command("backup/delete", { backup_id })) ?? {}) as {
          agent_errors?: Record<string, string>;
        };
        const agent_errors = res.agent_errors ?? {};
        return ok({
          backup_id,
          deleted: Object.keys(agent_errors).length === 0,
          agent_errors,
        });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "restore_backup",
    "RESTORE a backup via the WebSocket API (backup/restore). DESTRUCTIVE: this RESTARTS Home Assistant and OVERWRITES its current configuration (and, unless restore_database is false, its database) with the contents of the backup; anything changed since the backup was made is lost, and Home Assistant is unavailable for the restart. The WebSocket connection normally drops while it restarts, so an error such as 'closed before a result was received' can mean the restore started — wait, then check get_config. Take a fresh create_backup first unless the current state is already lost. On Core installs only the configuration and database can be restored; add-ons and folders need Supervisor. Errors if the backup is not found, the password is wrong or another backup/restore is running. Requires an admin token.",
    {
      backup_id: z.string().describe("Backup id from list_backups"),
      agent_id: z
        .string()
        .describe("The backup location to restore from, one of the agents of that backup"),
      password: z
        .string()
        .optional()
        .describe("Encryption password, required for protected backups"),
      restore_homeassistant: z
        .boolean()
        .optional()
        .describe("Restore the Home Assistant configuration (default true)"),
      restore_database: z
        .boolean()
        .optional()
        .describe("Restore the recorder database (default true)"),
      restore_folders: z
        .array(folderSchema)
        .optional()
        .describe("Folders to restore (Supervisor only)"),
      restore_addons: z
        .array(z.string())
        .optional()
        .describe("Add-on slugs to restore (Supervisor only)"),
    },
    async ({
      backup_id,
      agent_id,
      password,
      restore_homeassistant,
      restore_database,
      restore_folders,
      restore_addons,
    }) => {
      try {
        const payload: Record<string, unknown> = { backup_id, agent_id };
        if (password !== undefined) payload.password = password;
        if (restore_homeassistant !== undefined)
          payload.restore_homeassistant = restore_homeassistant;
        if (restore_database !== undefined) payload.restore_database = restore_database;
        if (restore_folders !== undefined) payload.restore_folders = restore_folders;
        if (restore_addons !== undefined) payload.restore_addons = restore_addons;
        await ws.command("backup/restore", payload);
        return ok({ backup_id, agent_id, restore: "started", note: notes.restore });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "check_backup_password",
    "Check whether a password decrypts a protected backup via the WebSocket API (backup/can_decrypt_on_download). Returns { can_decrypt: true } or { can_decrypt: false } for a wrong password; errors if the backup is not found or on-the-fly decryption is not supported for it. Changes nothing — use it before restore_backup to avoid a failed restore. Requires an admin token.",
    {
      backup_id: z.string().describe("Backup id from list_backups"),
      agent_id: z.string().describe("The backup location holding the backup"),
      password: z.string().describe("The password to test"),
    },
    async ({ backup_id, agent_id, password }) => {
      try {
        try {
          await ws.command("backup/can_decrypt_on_download", { backup_id, agent_id, password });
        } catch (e) {
          if ((e as { code?: string }).code === "password_incorrect") {
            return ok({ backup_id, agent_id, can_decrypt: false });
          }
          throw e;
        }
        return ok({ backup_id, agent_id, can_decrypt: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_supervisor_update_options",
    "Get the 'back up before updating' options of Home Assistant OS / Supervised installs via the WebSocket API (hassio/update/config/info): { add_on_backup_before_update, add_on_backup_retain_copies, core_backup_before_update }. Only available when the Supervisor integration is loaded; on Core/Container installs Home Assistant reports an unknown command. Requires an admin token.",
    {},
    async () => {
      try {
        return ok(await ws.command("hassio/update/config/info"));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "set_supervisor_update_options",
    "Change the 'back up before updating' options of Home Assistant OS / Supervised installs via the WebSocket API (hassio/update/config/update): whether a backup is taken automatically before updating an add-on or Home Assistant Core, and how many add-on backups are kept. Only the given fields change; at least one is required. Config only — it does not install any update. Not available on Core/Container installs. Requires an admin token.",
    {
      add_on_backup_before_update: z
        .boolean()
        .optional()
        .describe("Back up an add-on before updating it"),
      add_on_backup_retain_copies: z
        .number()
        .int()
        .min(1)
        .optional()
        .describe("How many pre-update backups to keep per add-on"),
      core_backup_before_update: z
        .boolean()
        .optional()
        .describe("Back up Home Assistant Core before updating it"),
    },
    async ({
      add_on_backup_before_update,
      add_on_backup_retain_copies,
      core_backup_before_update,
    }) => {
      try {
        const payload: Record<string, unknown> = {};
        if (add_on_backup_before_update !== undefined) {
          payload.add_on_backup_before_update = add_on_backup_before_update;
        }
        if (add_on_backup_retain_copies !== undefined) {
          payload.add_on_backup_retain_copies = add_on_backup_retain_copies;
        }
        if (core_backup_before_update !== undefined) {
          payload.core_backup_before_update = core_backup_before_update;
        }
        if (Object.keys(payload).length === 0) {
          throw new Error(
            "Provide at least one of 'add_on_backup_before_update', 'add_on_backup_retain_copies' or 'core_backup_before_update'",
          );
        }
        await ws.command("hassio/update/config/update", payload);
        return ok({ updated: payload });
      } catch (e) {
        return err(e);
      }
    },
  );
}
