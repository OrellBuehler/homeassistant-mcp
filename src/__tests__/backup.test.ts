import { describe, it, expect, vi } from "vitest";
import { registerBackupTools } from "../tools/backup.js";

type ToolHandler = (args: any) => Promise<{ content: { text: string }[]; isError?: boolean }>;

function collectTools(command: any) {
  const tools = new Map<string, ToolHandler>();
  const server = {
    tool: (name: string, _desc: string, _schema: unknown, handler: ToolHandler) => {
      tools.set(name, handler);
    },
  };
  registerBackupTools(server as any, { command } as any);
  return tools;
}

function payload(res: { content: { text: string }[] }) {
  return JSON.parse(res.content[0].text);
}

function wsError(message: string, code?: string) {
  const error = new Error(`Home Assistant WebSocket error: ${message}`) as Error & {
    code?: string;
  };
  if (code) error.code = code;
  return error;
}

const older = {
  backup_id: "b1",
  name: "Automatic backup 2026.11.2",
  date: "2026-11-20T04:45:00+00:00",
  homeassistant_version: "2026.11.2",
  homeassistant_included: true,
  database_included: true,
  folders: [],
  addons: [],
  extra_metadata: { instance_id: "abc", with_automatic_settings: true },
  agents: { "backup.local": { protected: false, size: 1000 } },
  failed_addons: [],
  failed_agent_ids: [],
  failed_folders: [],
  with_automatic_settings: true,
};

const newer = {
  backup_id: "b2",
  name: "Before upgrade",
  date: "2026-11-27T10:00:00+00:00",
  homeassistant_version: "2026.11.3",
  homeassistant_included: true,
  database_included: false,
  folders: ["ssl"],
  addons: [
    { name: "Mosquitto", slug: "core_mosquitto", version: "6.5.0" },
    { name: "File editor", slug: "core_configurator", version: "5.8.0" },
  ],
  extra_metadata: {},
  agents: {
    "backup.local": { protected: true, size: 2000 },
    "cloud.cloud": { protected: true, size: 2000 },
  },
  failed_addons: [],
  failed_agent_ids: ["nas.nas"],
  failed_folders: [],
  with_automatic_settings: false,
};

describe("backup tools", () => {
  it("registers every tool", () => {
    const tools = collectTools(vi.fn());
    expect([...tools.keys()].sort()).toEqual(
      [
        "check_backup_password",
        "create_backup",
        "create_backup_with_automatic_settings",
        "delete_backup",
        "get_backup",
        "get_backup_config",
        "get_supervisor_update_options",
        "list_backup_agents",
        "list_backups",
        "restore_backup",
        "set_supervisor_update_options",
        "update_backup_config",
      ].sort(),
    );
  });

  describe("list_backups", () => {
    it("sorts newest first and trims each backup", async () => {
      const command = vi.fn().mockResolvedValue({
        agent_errors: { "nas.nas": "unreachable" },
        agent_error_translations: {},
        backups: [older, newer],
        last_attempted_automatic_backup: "2026-11-20T04:45:00+00:00",
        last_completed_automatic_backup: "2026-11-20T04:50:00+00:00",
        last_action_event: { manager_state: "idle" },
        next_automatic_backup: "2026-11-28T04:45:00+00:00",
        next_automatic_backup_additional: false,
        state: "idle",
      });
      const tools = collectTools(command);
      const p = payload(await tools.get("list_backups")!({}));
      expect(command).toHaveBeenCalledWith("backup/info");
      expect(p.count).toBe(2);
      expect(p.state).toBe("idle");
      expect(p.agent_errors).toEqual({ "nas.nas": "unreachable" });
      expect(p.next_automatic_backup).toBe("2026-11-28T04:45:00+00:00");
      expect(p.backups.map((b: any) => b.backup_id)).toEqual(["b2", "b1"]);
      expect(p.backups[0]).toEqual({
        backup_id: "b2",
        name: "Before upgrade",
        date: "2026-11-27T10:00:00+00:00",
        homeassistant_version: "2026.11.3",
        homeassistant_included: true,
        database_included: false,
        folders: ["ssl"],
        addons: ["core_mosquitto", "core_configurator"],
        agents: newer.agents,
        with_automatic_settings: false,
        failed_agent_ids: ["nas.nas"],
      });
      expect(p.backups[1].failed_agent_ids).toBeUndefined();
      expect(p.backups[1].extra_metadata).toBeUndefined();
    });

    it("omits agent_errors when there are none", async () => {
      const command = vi.fn().mockResolvedValue({ agent_errors: {}, backups: [], state: "idle" });
      const tools = collectTools(command);
      const p = payload(await tools.get("list_backups")!({}));
      expect(p.agent_errors).toBeUndefined();
      expect(p.count).toBe(0);
      expect(p.last_action_event).toBeNull();
    });
  });

  describe("get_backup", () => {
    it("returns the backup from backup/details", async () => {
      const command = vi.fn().mockResolvedValue({ agent_errors: {}, backup: newer });
      const tools = collectTools(command);
      const p = payload(await tools.get("get_backup")!({ backup_id: "b2" }));
      expect(command).toHaveBeenCalledWith("backup/details", { backup_id: "b2" });
      expect(p).toEqual({ backup: newer });
    });

    it("includes agent errors when present", async () => {
      const command = vi
        .fn()
        .mockResolvedValue({ agent_errors: { "nas.nas": "timeout" }, backup: older });
      const tools = collectTools(command);
      const p = payload(await tools.get("get_backup")!({ backup_id: "b1" }));
      expect(p.agent_errors).toEqual({ "nas.nas": "timeout" });
    });

    it("errors when no location has the backup", async () => {
      const command = vi
        .fn()
        .mockResolvedValue({ agent_errors: { "nas.nas": "timeout" }, backup: null });
      const tools = collectTools(command);
      const res = await tools.get("get_backup")!({ backup_id: "nope" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("nope");
      expect(res.content[0].text).toContain("nas.nas: timeout");
    });
  });

  it("list_backup_agents wraps the agents", async () => {
    const agents = [{ agent_id: "backup.local", name: "local" }];
    const command = vi.fn().mockResolvedValue({ agents });
    const tools = collectTools(command);
    const p = payload(await tools.get("list_backup_agents")!({}));
    expect(command).toHaveBeenCalledWith("backup/agents/info");
    expect(p).toEqual({ count: 1, agents });
  });

  describe("get_backup_config", () => {
    it("never returns the stored password", async () => {
      const command = vi.fn().mockResolvedValue({
        config: {
          agents: {},
          create_backup: {
            agent_ids: ["backup.local"],
            include_database: true,
            name: null,
            password: "hunter2",
          },
          retention: { copies: 3, days: null },
          schedule: { days: [], recurrence: "daily", time: "04:45:00" },
          next_automatic_backup: "2026-11-28T04:45:00+00:00",
        },
      });
      const tools = collectTools(command);
      const res = await tools.get("get_backup_config")!({});
      expect(command).toHaveBeenCalledWith("backup/config/info");
      expect(res.content[0].text).not.toContain("hunter2");
      const p = payload(res);
      expect(p.config.create_backup).toEqual({
        agent_ids: ["backup.local"],
        include_database: true,
        name: null,
        password_set: true,
      });
      expect(p.config.schedule.recurrence).toBe("daily");
      expect(p.config.retention).toEqual({ copies: 3, days: null });
    });

    it("reports password_set false when no password is stored", async () => {
      const command = vi.fn().mockResolvedValue({
        config: { create_backup: { agent_ids: [], password: null } },
      });
      const tools = collectTools(command);
      const p = payload(await tools.get("get_backup_config")!({}));
      expect(p.config.create_backup.password_set).toBe(false);
      expect(p.config.create_backup.password).toBeUndefined();
    });
  });

  describe("update_backup_config", () => {
    it("sends only the provided blocks", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const schedule = { recurrence: "custom_days", days: ["mon", "thu"], time: "03:30" };
      const retention = { copies: 5, days: null };
      const res = await tools.get("update_backup_config")!({ schedule, retention });
      expect(command).toHaveBeenCalledWith("backup/config/update", { schedule, retention });
      expect(payload(res)).toEqual({ updated: ["schedule", "retention"] });
    });

    it("forwards create_backup, agents and automatic_backups_configured", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const body = {
        create_backup: { agent_ids: ["backup.local"], password: "secret" },
        agents: { "backup.local": { protected: true, retention: null } },
        automatic_backups_configured: true,
      };
      const res = await tools.get("update_backup_config")!(body);
      expect(command).toHaveBeenCalledWith("backup/config/update", body);
      expect(res.content[0].text).not.toContain("secret");
      expect(payload(res).updated).toEqual([
        "create_backup",
        "agents",
        "automatic_backups_configured",
      ]);
    });

    it("requires at least one setting", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("update_backup_config")!({});
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("at least one");
    });
  });

  describe("create_backup", () => {
    it("sends only agent_ids by default and returns the job id", async () => {
      const command = vi.fn().mockResolvedValue({ backup_job_id: "job1" });
      const tools = collectTools(command);
      const res = await tools.get("create_backup")!({ agent_ids: ["backup.local"] });
      expect(command).toHaveBeenCalledWith("backup/generate", { agent_ids: ["backup.local"] });
      const p = payload(res);
      expect(p.backup_job_id).toBe("job1");
      expect(p.note).toContain("list_backups");
    });

    it("forwards every option", async () => {
      const command = vi.fn().mockResolvedValue({ backup_job_id: "job2" });
      const tools = collectTools(command);
      await tools.get("create_backup")!({
        agent_ids: ["backup.local", "cloud.cloud"],
        name: "Before upgrade",
        password: "pw",
        include_homeassistant: true,
        include_database: false,
        include_folders: ["ssl", "media"],
        include_addons: ["core_mosquitto"],
      });
      expect(command).toHaveBeenCalledWith("backup/generate", {
        agent_ids: ["backup.local", "cloud.cloud"],
        name: "Before upgrade",
        password: "pw",
        include_homeassistant: true,
        include_database: false,
        include_folders: ["ssl", "media"],
        include_addons: ["core_mosquitto"],
      });
    });

    it("rejects include_all_addons together with include_addons", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("create_backup")!({
        agent_ids: ["backup.local"],
        include_all_addons: true,
        include_addons: ["core_mosquitto"],
      });
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("include_all_addons");
    });
  });

  it("create_backup_with_automatic_settings sends no payload", async () => {
    const command = vi.fn().mockResolvedValue({ backup_job_id: "job3" });
    const tools = collectTools(command);
    const res = await tools.get("create_backup_with_automatic_settings")!({});
    expect(command).toHaveBeenCalledWith("backup/generate_with_automatic_settings");
    expect(payload(res).backup_job_id).toBe("job3");
  });

  describe("delete_backup", () => {
    it("reports success when no location failed", async () => {
      const command = vi.fn().mockResolvedValue({ agent_errors: {}, agent_error_translations: {} });
      const tools = collectTools(command);
      const res = await tools.get("delete_backup")!({ backup_id: "b1" });
      expect(command).toHaveBeenCalledWith("backup/delete", { backup_id: "b1" });
      expect(payload(res)).toEqual({ backup_id: "b1", deleted: true, agent_errors: {} });
    });

    it("reports failing locations", async () => {
      const command = vi.fn().mockResolvedValue({ agent_errors: { "nas.nas": "denied" } });
      const tools = collectTools(command);
      const p = payload(await tools.get("delete_backup")!({ backup_id: "b1" }));
      expect(p).toEqual({ backup_id: "b1", deleted: false, agent_errors: { "nas.nas": "denied" } });
    });
  });

  describe("restore_backup", () => {
    it("sends the required fields and warns about the restart", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("restore_backup")!({ backup_id: "b1", agent_id: "backup.local" });
      expect(command).toHaveBeenCalledWith("backup/restore", {
        backup_id: "b1",
        agent_id: "backup.local",
      });
      const p = payload(res);
      expect(p).toMatchObject({ backup_id: "b1", agent_id: "backup.local", restore: "started" });
      expect(p.note).toContain("restarting");
    });

    it("forwards the optional restore selection", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      await tools.get("restore_backup")!({
        backup_id: "b2",
        agent_id: "cloud.cloud",
        password: "pw",
        restore_homeassistant: true,
        restore_database: false,
        restore_folders: ["ssl"],
        restore_addons: ["core_mosquitto"],
      });
      expect(command).toHaveBeenCalledWith("backup/restore", {
        backup_id: "b2",
        agent_id: "cloud.cloud",
        password: "pw",
        restore_homeassistant: true,
        restore_database: false,
        restore_folders: ["ssl"],
        restore_addons: ["core_mosquitto"],
      });
    });

    it("surfaces a wrong password as an error", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(wsError("Incorrect password", "password_incorrect"));
      const tools = collectTools(command);
      const res = await tools.get("restore_backup")!({ backup_id: "b1", agent_id: "backup.local" });
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("Incorrect password");
    });
  });

  describe("check_backup_password", () => {
    const args = { backup_id: "b1", agent_id: "backup.local", password: "pw" };

    it("returns can_decrypt true on success", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("check_backup_password")!(args);
      expect(command).toHaveBeenCalledWith("backup/can_decrypt_on_download", args);
      expect(payload(res)).toEqual({
        backup_id: "b1",
        agent_id: "backup.local",
        can_decrypt: true,
      });
      expect(res.content[0].text).not.toContain("pw");
    });

    it("returns can_decrypt false for a wrong password instead of an error", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(wsError("Incorrect password", "password_incorrect"));
      const tools = collectTools(command);
      const res = await tools.get("check_backup_password")!(args);
      expect(res.isError).toBeUndefined();
      expect(payload(res).can_decrypt).toBe(false);
    });

    it("propagates other errors", async () => {
      const command = vi
        .fn()
        .mockRejectedValue(wsError("Decrypt on download not supported", "decrypt_not_supported"));
      const tools = collectTools(command);
      const res = await tools.get("check_backup_password")!(args);
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("not supported");
    });
  });

  describe("supervisor update options", () => {
    it("get_supervisor_update_options returns the options", async () => {
      const options = {
        add_on_backup_before_update: false,
        add_on_backup_retain_copies: 1,
        core_backup_before_update: false,
      };
      const command = vi.fn().mockResolvedValue(options);
      const tools = collectTools(command);
      const res = await tools.get("get_supervisor_update_options")!({});
      expect(command).toHaveBeenCalledWith("hassio/update/config/info");
      expect(payload(res)).toEqual(options);
    });

    it("set_supervisor_update_options sends only the given fields", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      const res = await tools.get("set_supervisor_update_options")!({
        core_backup_before_update: true,
        add_on_backup_retain_copies: 3,
      });
      expect(command).toHaveBeenCalledWith("hassio/update/config/update", {
        add_on_backup_retain_copies: 3,
        core_backup_before_update: true,
      });
      expect(payload(res)).toEqual({
        updated: { add_on_backup_retain_copies: 3, core_backup_before_update: true },
      });
    });

    it("set_supervisor_update_options keeps an explicit false", async () => {
      const command = vi.fn().mockResolvedValue(null);
      const tools = collectTools(command);
      await tools.get("set_supervisor_update_options")!({ add_on_backup_before_update: false });
      expect(command).toHaveBeenCalledWith("hassio/update/config/update", {
        add_on_backup_before_update: false,
      });
    });

    it("set_supervisor_update_options requires at least one option", async () => {
      const command = vi.fn();
      const tools = collectTools(command);
      const res = await tools.get("set_supervisor_update_options")!({});
      expect(command).not.toHaveBeenCalled();
      expect(res.isError).toBe(true);
      expect(res.content[0].text).toContain("at least one");
    });
  });

  it("propagates WebSocket errors as isError results", async () => {
    const command = vi.fn().mockRejectedValue(wsError("Backup manager busy: create_backup"));
    const tools = collectTools(command);
    const res = await tools.get("create_backup")!({ agent_ids: ["backup.local"] });
    expect(res.isError).toBe(true);
    expect(res.content[0].text).toContain("busy");
    const res2 = await tools.get("list_backups")!({});
    expect(res2.isError).toBe(true);
  });
});
