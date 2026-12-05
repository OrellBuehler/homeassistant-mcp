use crate::js::ordered_keys;
use crate::prelude::*;

fn prop<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object().and_then(|m| m.get(key))
}

fn truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Some(Value::String(s)) => !s.is_empty(),
        Some(_) => true,
    }
}

fn spread(v: &Value) -> Map<String, Value> {
    let mut out = Map::new();
    match v {
        Value::Object(m) => {
            for k in ordered_keys(m) {
                out.insert(k.clone(), m[k].clone());
            }
        }
        Value::Array(a) => {
            for (i, x) in a.iter().enumerate() {
                out.insert(i.to_string(), x.clone());
            }
        }
        Value::String(s) => {
            for (i, c) in s.chars().enumerate() {
                out.insert(i.to_string(), Value::String(c.to_string()));
            }
        }
        _ => {}
    }
    out
}

async fn resolve_script_key(script: &str, ctx: &Ctx) -> Result<String> {
    let Some(rest) = script.strip_prefix("script.") else {
        return Ok(script.to_string());
    };
    match ctx
        .ws
        .command("config/entity_registry/get", json!({"entity_id": script}))
        .await
    {
        Ok(entry) => {
            if let Some(id) = prop(&entry, "unique_id").filter(|v| truthy(Some(v))) {
                return Ok(to_js_string(id));
            }
        }
        Err(e) if e.has_code("not_found") => {}
        Err(e) => return Err(e),
    }
    Ok(rest.to_string())
}

async fn resolve_scene_id(scene: &str, ctx: &Ctx) -> Result<String> {
    if !scene.starts_with("scene.") {
        return Ok(scene.to_string());
    }
    let state = ctx
        .client
        .get(&format!("/api/states/{}", enc(scene)))
        .await?;
    if state.is_null() {
        return Err(Error::named(
            "TypeError",
            "Cannot read properties of null (reading 'attributes')",
        ));
    }
    let id = prop(&state, "attributes")
        .and_then(|a| prop(a, "id"))
        .filter(|v| !v.is_null() && v.as_str() != Some(""));
    match id {
        Some(id) => Ok(to_js_string(id)),
        None => Err(Error::new(format!(
            "Scene {scene} has no 'id' attribute, so it is not stored in scenes.yaml and cannot be read or edited via the config API (it is defined elsewhere in YAML without an id, comes from an integration, or was made with scene.create)"
        ))),
    }
}

fn script_path(key: &str) -> String {
    format!("/api/config/script/config/{}", enc(key))
}

fn scene_path(id: &str) -> String {
    format!("/api/config/scene/config/{}", enc(id))
}

fn blueprint_domain() -> S {
    string_enum(&["automation", "script", "template"])
        .describe("Blueprint domain: 'automation', 'script' or 'template'")
}

fn blueprint_file() -> S {
    string().describe(
        "Blueprint path relative to config/blueprints/<domain>/, including .yaml, e.g. 'homeassistant/motion_light.yaml'",
    )
}

fn now_millis() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
        .to_string()
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_script_config",
        "Get the stored configuration of a script (alias, description, icon, mode, fields, variables, sequence) from scripts.yaml via GET /api/config/script/config/{key} (requires an admin token). Accepts the script.* entity id (its key is resolved through the entity registry) or the script's key itself (the object id, e.g. 'goodnight' for script.goodnight). Only scripts stored in scripts.yaml (UI-created) are accessible; others return 404.",
        shape(vec![(
            "script",
            string().describe("script.* entity id, or the script's key (the object id after 'script.')"),
        )]),
        |ctx, args| async move {
            let key = resolve_script_key(args.req("script"), &ctx).await?;
            ctx.client.get(&script_path(&key)).await
        },
    );

    r.tool(
        "upsert_script",
        "Create a new script or replace an existing one via POST /api/config/script/config/{key} (requires an admin token). Home Assistant validates the config including the sequence's actions, writes it to scripts.yaml and reloads scripts automatically — no separate reload needed. The config REPLACES the stored one entirely, so to edit call get_script_config first and send back the modified object. The key is the script's object id: pass a new key (lowercase letters, digits and underscores, e.g. 'goodnight'; not reload, turn_on, turn_off or toggle) to create script.<key> — it cannot be renamed later — or an existing script.* entity id or key to replace that script. Writing a script does not run it; its sequence runs when an automation, scene or service call invokes it.",
        shape(vec![
            (
                "script",
                string().describe(
                    "New script key (e.g. 'goodnight') to create script.<key>, or the script.* entity id / key of an existing script to replace",
                ),
            ),
            (
                "config",
                record().describe(
                    "Full script config as stored in scripts.yaml: alias, sequence (list of actions), description?, icon?, mode? (single|restart|queued|parallel), max?, max_exceeded?, fields?, variables? — or a blueprint instance {use_blueprint: {path, input}, alias?, description?}",
                ),
            ),
        ]),
        |ctx, args| async move {
            let key = resolve_script_key(args.req("script"), &ctx).await?;
            let result = ctx
                .client
                .post(&script_path(&key), args.get("config"))
                .await?;
            Ok(json!({"key": key, "result": result}))
        },
    );

    r.tool(
        "delete_script",
        "Delete a script from scripts.yaml via DELETE /api/config/script/config/{key} (requires an admin token). Accepts the script.* entity id or the key. Only scripts stored in scripts.yaml can be deleted; Home Assistant then removes the script's entity registry entry. Automations and scenes that call the script are not updated.",
        shape(vec![(
            "script",
            string().describe("script.* entity id, or the script's key (the object id after 'script.')"),
        )]),
        |ctx, args| async move {
            let key = resolve_script_key(args.req("script"), &ctx).await?;
            ctx.client.delete(&script_path(&key)).await
        },
    );

    r.tool(
        "get_scene_config",
        "Get the stored configuration of a scene (id, name, icon, entities, metadata) from scenes.yaml via GET /api/config/scene/config/{id} (requires an admin token). Accepts the scene.* entity id (the internal id is resolved automatically) or the internal id itself. Only scenes with an 'id' (UI-created, stored in scenes.yaml) are accessible.",
        shape(vec![(
            "scene",
            string().describe("scene.* entity id, or the scene's internal id (the 'id' attribute)"),
        )]),
        |ctx, args| async move {
            let id = resolve_scene_id(args.req("scene"), &ctx).await?;
            ctx.client.get(&scene_path(&id)).await
        },
    );

    r.tool(
        "upsert_scene",
        "Create a new scene or replace an existing one via POST /api/config/scene/config/{id} (requires an admin token). Home Assistant validates the config, writes it to scenes.yaml and reloads scenes automatically — no separate reload needed. The config REPLACES the stored one entirely, so to edit call get_scene_config first and send back the modified object. Omit 'scene' to create a new one (an id is generated and returned); its entity id becomes scene.<slugified name>. Writing a scene does not activate it.",
        shape(vec![
            (
                "config",
                record().describe(
                    "Full scene config as stored in scenes.yaml: name, entities (map of entity_id to a state string such as 'on', or an object {state, ...attributes} such as {state: 'on', brightness: 120}), icon?, metadata? (free-form object). An 'id' key, if present, must equal the scene's id",
                ),
            ),
            (
                "scene",
                string().optional().describe(
                    "Existing scene.* entity id or internal id to replace; omit to create a new scene",
                ),
            ),
        ]),
        |ctx, args| async move {
            let scene = args.str("scene").filter(|s| !s.is_empty());
            let id = match scene {
                Some(s) => resolve_scene_id(s, &ctx).await?,
                None => now_millis(),
            };
            let result = ctx
                .client
                .post(&scene_path(&id), args.get("config"))
                .await?;
            Ok(json!({"id": id, "created": scene.is_none(), "result": result}))
        },
    );

    r.tool(
        "delete_scene",
        "Delete a scene from scenes.yaml via DELETE /api/config/scene/config/{id} (requires an admin token). Accepts the scene.* entity id or the internal id. Only UI-managed scenes (those stored in scenes.yaml) can be deleted; Home Assistant then removes the scene's entity registry entry. Automations and scripts that activate the scene are not updated.",
        shape(vec![(
            "scene",
            string().describe("scene.* entity id, or the scene's internal id (the 'id' attribute)"),
        )]),
        |ctx, args| async move {
            let id = resolve_scene_id(args.req("scene"), &ctx).await?;
            ctx.client.delete(&scene_path(&id)).await
        },
    );

    r.tool(
        "list_blueprints",
        "List the installed blueprints of one domain via the WebSocket API (blueprint/list, requires an admin token). Returns an object keyed by blueprint path relative to config/blueprints/<domain>/, e.g. 'homeassistant/motion_light.yaml' — use that exact path, including .yaml, as use_blueprint.path in an automation or script and in delete_blueprint / substitute_blueprint. Each value is {metadata: {name, description, domain, input, source_url, ...}} or {error: '...'} for a file that failed to load.",
        shape(vec![("domain", blueprint_domain())]),
        |ctx, args| async move {
            ctx.ws
                .command_defined("blueprint/list", json!({"domain": args.req("domain")}))
                .await
        },
    );

    r.tool(
        "import_blueprint",
        "Fetch a blueprint from a URL via the WebSocket API (blueprint/import, requires an admin token) WITHOUT saving it. Home Assistant itself downloads and validates the YAML (community forum topics, GitHub file and gist URLs, home-assistant.io blueprint URLs, or any URL that returns blueprint YAML; 10 second timeout). Returns suggested_filename (e.g. 'homeassistant/motion_light', without .yaml), raw_data (the YAML text), blueprint.metadata (name, domain, inputs), validation_errors (null when this Home Assistant supports the blueprint, otherwise a list of reasons) and exists (true when that filename is already installed). To install it, review raw_data and call save_blueprint with domain = blueprint.metadata.domain, path = suggested_filename, yaml = raw_data and source_url = this url.",
        shape(vec![(
            "url",
            string().describe(
                "URL of the blueprint, e.g. a GitHub file URL or a Home Assistant community topic",
            ),
        )]),
        |ctx, args| async move {
            ctx.ws
                .command_defined("blueprint/import", json!({"url": args.req("url")}))
                .await
        },
    );

    r.tool(
        "save_blueprint",
        "Save a blueprint file to config/blueprints/<domain>/<path> via the WebSocket API (blueprint/save, requires an admin token). Home Assistant parses and validates the YAML as a blueprint of that domain (a different blueprint.domain is rejected), rewrites it in its own normalized YAML (comments are dropped) and records source_url in the metadata when given. Fails with 'already_exists' unless allow_override is true; overriding an existing blueprint reloads the automations/scripts that use it. '.yaml' is appended to the path when missing. Saving only makes the blueprint available — it creates no automation or script. Returns {domain, path, overrides_existing}.",
        shape(vec![
            ("domain", blueprint_domain()),
            (
                "path",
                string().describe(
                    "Path relative to config/blueprints/<domain>/, e.g. 'homeassistant/motion_light' (the suggested_filename from import_blueprint); '.yaml' is appended when missing",
                ),
            ),
            (
                "yaml",
                string().describe("The blueprint YAML text (raw_data from import_blueprint)"),
            ),
            (
                "source_url",
                string().optional().describe(
                    "URL the blueprint came from; stored in its metadata so the UI can offer re-import",
                ),
            ),
            (
                "allow_override",
                boolean().optional().describe(
                    "Overwrite an existing blueprint at this path (default false: fail if it exists)",
                ),
            ),
        ]),
        |ctx, args| async move {
            let domain = args.req("domain");
            let path = args.req("path");
            let mut payload = Map::new();
            for key in ["domain", "path", "yaml", "source_url", "allow_override"] {
                if let Some(v) = args.get(key) {
                    payload.insert(key.into(), v.clone());
                }
            }
            let result = ctx
                .ws
                .command("blueprint/save", Value::Object(payload))
                .await?;
            let mut out = Map::new();
            out.insert("domain".into(), json!(domain));
            let full = if path.ends_with(".yaml") {
                path.to_string()
            } else {
                format!("{path}.yaml")
            };
            out.insert("path".into(), json!(full));
            for (k, v) in spread(&result) {
                out.insert(k, v);
            }
            Ok(Value::Object(out))
        },
    );

    r.tool(
        "delete_blueprint",
        "Delete a blueprint file via the WebSocket API (blueprint/delete, requires an admin token). Home Assistant refuses with 'Blueprint in use' while an automation, script or template still uses it. Use the exact path from list_blueprints, including .yaml.",
        shape(vec![
            ("domain", blueprint_domain()),
            ("path", blueprint_file()),
        ]),
        |ctx, args| async move {
            let domain = args.req("domain");
            let path = args.req("path");
            ctx.ws
                .command("blueprint/delete", json!({"domain": domain, "path": path}))
                .await?;
            Ok(json!({"domain": domain, "path": path, "deleted": true}))
        },
    );

    r.tool(
        "substitute_blueprint",
        "Preview the configuration a blueprint instance generates via the WebSocket API (blueprint/substitute, requires an admin token) without saving or changing anything. Returns {substituted_config}: the automation/script/template config with the blueprint's !input placeholders filled in from 'input' (defaults fill the rest; a missing required input fails). Use it to inspect or hand-edit a blueprint-based automation: take use_blueprint.path and use_blueprint.input from get_automation_config and pass them here.",
        shape(vec![
            ("domain", blueprint_domain()),
            ("path", blueprint_file()),
            (
                "input",
                record().describe("Blueprint input values by input name, as in use_blueprint.input"),
            ),
        ]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(
                    "blueprint/substitute",
                    json!({
                        "domain": args.req("domain"),
                        "path": args.req("path"),
                        "input": args.get("input").cloned().unwrap_or_else(|| json!({})),
                    }),
                )
                .await
        },
    );
}
