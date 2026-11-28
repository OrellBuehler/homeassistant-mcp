import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { z } from "zod";
import { ok, err, type HassState } from "../hass/format.js";
import type { HassClient } from "../hass/rest.js";
import type { HassWsClient } from "../hass/ws.js";

const SCRIPT_PREFIX = "script.";

async function resolveScriptKey(script: string, ws: HassWsClient): Promise<string> {
  if (!script.startsWith(SCRIPT_PREFIX)) return script;
  try {
    const entry = (await ws.command("config/entity_registry/get", {
      entity_id: script,
    })) as { unique_id?: string } | null;
    if (entry?.unique_id) return String(entry.unique_id);
  } catch (e) {
    if ((e as { code?: string }).code !== "not_found") throw e;
  }
  return script.slice(SCRIPT_PREFIX.length);
}

async function resolveSceneId(scene: string, client: HassClient): Promise<string> {
  if (!scene.startsWith("scene.")) return scene;
  const state = (await client.fetch(`/api/states/${encodeURIComponent(scene)}`)) as HassState;
  const id = state.attributes?.id;
  if (id === undefined || id === null || id === "") {
    throw new Error(
      `Scene ${scene} has no 'id' attribute, so it is not stored in scenes.yaml and cannot be read or edited via the config API (it is defined elsewhere in YAML without an id, comes from an integration, or was made with scene.create)`,
    );
  }
  return String(id);
}

const scriptPath = (key: string) => `/api/config/script/config/${encodeURIComponent(key)}`;
const scenePath = (id: string) => `/api/config/scene/config/${encodeURIComponent(id)}`;

const blueprintDomain = z
  .enum(["automation", "script", "template"])
  .describe("Blueprint domain: 'automation', 'script' or 'template'");

const blueprintFile = z
  .string()
  .describe(
    "Blueprint path relative to config/blueprints/<domain>/, including .yaml, e.g. 'homeassistant/motion_light.yaml'",
  );

export function registerScriptTools(server: McpServer, client: HassClient, ws: HassWsClient) {
  server.tool(
    "get_script_config",
    "Get the stored configuration of a script (alias, description, icon, mode, fields, variables, sequence) from scripts.yaml via GET /api/config/script/config/{key} (requires an admin token). Accepts the script.* entity id (its key is resolved through the entity registry) or the script's key itself (the object id, e.g. 'goodnight' for script.goodnight). Only scripts stored in scripts.yaml (UI-created) are accessible; others return 404.",
    {
      script: z
        .string()
        .describe("script.* entity id, or the script's key (the object id after 'script.')"),
    },
    async ({ script }) => {
      try {
        const key = await resolveScriptKey(script, ws);
        return ok(await client.fetch(scriptPath(key)));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "upsert_script",
    "Create a new script or replace an existing one via POST /api/config/script/config/{key} (requires an admin token). Home Assistant validates the config including the sequence's actions, writes it to scripts.yaml and reloads scripts automatically — no separate reload needed. The config REPLACES the stored one entirely, so to edit call get_script_config first and send back the modified object. The key is the script's object id: pass a new key (lowercase letters, digits and underscores, e.g. 'goodnight'; not reload, turn_on, turn_off or toggle) to create script.<key> — it cannot be renamed later — or an existing script.* entity id or key to replace that script. Writing a script does not run it; its sequence runs when an automation, scene or service call invokes it.",
    {
      script: z
        .string()
        .describe(
          "New script key (e.g. 'goodnight') to create script.<key>, or the script.* entity id / key of an existing script to replace",
        ),
      config: z
        .record(z.unknown())
        .describe(
          "Full script config as stored in scripts.yaml: alias, sequence (list of actions), description?, icon?, mode? (single|restart|queued|parallel), max?, max_exceeded?, fields?, variables? — or a blueprint instance {use_blueprint: {path, input}, alias?, description?}",
        ),
    },
    async ({ script, config }) => {
      try {
        const key = await resolveScriptKey(script, ws);
        const result = await client.fetch(scriptPath(key), {
          method: "POST",
          body: JSON.stringify(config),
        });
        return ok({ key, result });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_script",
    "Delete a script from scripts.yaml via DELETE /api/config/script/config/{key} (requires an admin token). Accepts the script.* entity id or the key. Only scripts stored in scripts.yaml can be deleted; Home Assistant then removes the script's entity registry entry. Automations and scenes that call the script are not updated.",
    {
      script: z
        .string()
        .describe("script.* entity id, or the script's key (the object id after 'script.')"),
    },
    async ({ script }) => {
      try {
        const key = await resolveScriptKey(script, ws);
        return ok(await client.fetch(scriptPath(key), { method: "DELETE" }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "get_scene_config",
    "Get the stored configuration of a scene (id, name, icon, entities, metadata) from scenes.yaml via GET /api/config/scene/config/{id} (requires an admin token). Accepts the scene.* entity id (the internal id is resolved automatically) or the internal id itself. Only scenes with an 'id' (UI-created, stored in scenes.yaml) are accessible.",
    {
      scene: z
        .string()
        .describe("scene.* entity id, or the scene's internal id (the 'id' attribute)"),
    },
    async ({ scene }) => {
      try {
        const id = await resolveSceneId(scene, client);
        return ok(await client.fetch(scenePath(id)));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "upsert_scene",
    "Create a new scene or replace an existing one via POST /api/config/scene/config/{id} (requires an admin token). Home Assistant validates the config, writes it to scenes.yaml and reloads scenes automatically — no separate reload needed. The config REPLACES the stored one entirely, so to edit call get_scene_config first and send back the modified object. Omit 'scene' to create a new one (an id is generated and returned); its entity id becomes scene.<slugified name>. Writing a scene does not activate it.",
    {
      config: z
        .record(z.unknown())
        .describe(
          "Full scene config as stored in scenes.yaml: name, entities (map of entity_id to a state string such as 'on', or an object {state, ...attributes} such as {state: 'on', brightness: 120}), icon?, metadata? (free-form object). An 'id' key, if present, must equal the scene's id",
        ),
      scene: z
        .string()
        .optional()
        .describe(
          "Existing scene.* entity id or internal id to replace; omit to create a new scene",
        ),
    },
    async ({ config, scene }) => {
      try {
        const id = scene ? await resolveSceneId(scene, client) : String(Date.now());
        const result = await client.fetch(scenePath(id), {
          method: "POST",
          body: JSON.stringify(config),
        });
        return ok({ id, created: !scene, result });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_scene",
    "Delete a scene from scenes.yaml via DELETE /api/config/scene/config/{id} (requires an admin token). Accepts the scene.* entity id or the internal id. Only UI-managed scenes (those stored in scenes.yaml) can be deleted; Home Assistant then removes the scene's entity registry entry. Automations and scripts that activate the scene are not updated.",
    {
      scene: z
        .string()
        .describe("scene.* entity id, or the scene's internal id (the 'id' attribute)"),
    },
    async ({ scene }) => {
      try {
        const id = await resolveSceneId(scene, client);
        return ok(await client.fetch(scenePath(id), { method: "DELETE" }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "list_blueprints",
    "List the installed blueprints of one domain via the WebSocket API (blueprint/list, requires an admin token). Returns an object keyed by blueprint path relative to config/blueprints/<domain>/, e.g. 'homeassistant/motion_light.yaml' — use that exact path, including .yaml, as use_blueprint.path in an automation or script and in delete_blueprint / substitute_blueprint. Each value is {metadata: {name, description, domain, input, source_url, ...}} or {error: '...'} for a file that failed to load.",
    { domain: blueprintDomain },
    async ({ domain }) => {
      try {
        return ok(await ws.command("blueprint/list", { domain }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "import_blueprint",
    "Fetch a blueprint from a URL via the WebSocket API (blueprint/import, requires an admin token) WITHOUT saving it. Home Assistant itself downloads and validates the YAML (community forum topics, GitHub file and gist URLs, home-assistant.io blueprint URLs, or any URL that returns blueprint YAML; 10 second timeout). Returns suggested_filename (e.g. 'homeassistant/motion_light', without .yaml), raw_data (the YAML text), blueprint.metadata (name, domain, inputs), validation_errors (null when this Home Assistant supports the blueprint, otherwise a list of reasons) and exists (true when that filename is already installed). To install it, review raw_data and call save_blueprint with domain = blueprint.metadata.domain, path = suggested_filename, yaml = raw_data and source_url = this url.",
    {
      url: z
        .string()
        .describe(
          "URL of the blueprint, e.g. a GitHub file URL or a Home Assistant community topic",
        ),
    },
    async ({ url }) => {
      try {
        return ok(await ws.command("blueprint/import", { url }));
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "save_blueprint",
    "Save a blueprint file to config/blueprints/<domain>/<path> via the WebSocket API (blueprint/save, requires an admin token). Home Assistant parses and validates the YAML as a blueprint of that domain (a different blueprint.domain is rejected), rewrites it in its own normalized YAML (comments are dropped) and records source_url in the metadata when given. Fails with 'already_exists' unless allow_override is true; overriding an existing blueprint reloads the automations/scripts that use it. '.yaml' is appended to the path when missing. Saving only makes the blueprint available — it creates no automation or script. Returns {domain, path, overrides_existing}.",
    {
      domain: blueprintDomain,
      path: z
        .string()
        .describe(
          "Path relative to config/blueprints/<domain>/, e.g. 'homeassistant/motion_light' (the suggested_filename from import_blueprint); '.yaml' is appended when missing",
        ),
      yaml: z.string().describe("The blueprint YAML text (raw_data from import_blueprint)"),
      source_url: z
        .string()
        .optional()
        .describe(
          "URL the blueprint came from; stored in its metadata so the UI can offer re-import",
        ),
      allow_override: z
        .boolean()
        .optional()
        .describe(
          "Overwrite an existing blueprint at this path (default false: fail if it exists)",
        ),
    },
    async ({ domain, path, yaml, source_url, allow_override }) => {
      try {
        const payload: Record<string, unknown> = { domain, path, yaml };
        if (source_url !== undefined) payload.source_url = source_url;
        if (allow_override !== undefined) payload.allow_override = allow_override;
        const result = (await ws.command("blueprint/save", payload)) as Record<string, unknown>;
        return ok({ domain, path: path.endsWith(".yaml") ? path : `${path}.yaml`, ...result });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "delete_blueprint",
    "Delete a blueprint file via the WebSocket API (blueprint/delete, requires an admin token). Home Assistant refuses with 'Blueprint in use' while an automation, script or template still uses it. Use the exact path from list_blueprints, including .yaml.",
    {
      domain: blueprintDomain,
      path: blueprintFile,
    },
    async ({ domain, path }) => {
      try {
        await ws.command("blueprint/delete", { domain, path });
        return ok({ domain, path, deleted: true });
      } catch (e) {
        return err(e);
      }
    },
  );

  server.tool(
    "substitute_blueprint",
    "Preview the configuration a blueprint instance generates via the WebSocket API (blueprint/substitute, requires an admin token) without saving or changing anything. Returns {substituted_config}: the automation/script/template config with the blueprint's !input placeholders filled in from 'input' (defaults fill the rest; a missing required input fails). Use it to inspect or hand-edit a blueprint-based automation: take use_blueprint.path and use_blueprint.input from get_automation_config and pass them here.",
    {
      domain: blueprintDomain,
      path: blueprintFile,
      input: z
        .record(z.unknown())
        .describe("Blueprint input values by input name, as in use_blueprint.input"),
    },
    async ({ domain, path, input }) => {
      try {
        return ok(await ws.command("blueprint/substitute", { domain, path, input }));
      } catch (e) {
        return err(e);
      }
    },
  );
}
