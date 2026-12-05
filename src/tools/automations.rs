use crate::prelude::*;
use std::time::{SystemTime, UNIX_EPOCH};

async fn resolve_id(ctx: &Ctx, automation: &str) -> Result<String> {
    if !automation.starts_with("automation.") {
        return Ok(automation.to_string());
    }
    let state = ctx
        .client
        .get(&format!("/api/states/{}", enc(automation)))
        .await?;
    let attributes = match &state {
        Value::Null => {
            return Err(Error::named(
                "TypeError",
                "Cannot read properties of null (reading 'attributes')",
            ))
        }
        Value::Object(map) => map.get("attributes"),
        _ => None,
    };
    let id = match attributes {
        Some(Value::Object(map)) => map.get("id"),
        _ => None,
    };
    match id {
        None | Some(Value::Null) => {}
        Some(Value::String(s)) if s.is_empty() => {}
        Some(v) => return Ok(to_js_string(v)),
    }
    Err(Error::new(format!(
        "Automation {automation} has no 'id' attribute, so it is not stored in automations.yaml and cannot be read or edited via the config API (it is defined elsewhere in YAML without an id)"
    )))
}

fn config_path(id: &str) -> String {
    format!("/api/config/automation/config/{}", enc(id))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "get_automation_config",
        "Get the stored configuration of an automation (alias, description, triggers, conditions, actions, mode) from automations.yaml via GET /api/config/automation/config/{id}. Accepts the automation.* entity id (the internal id is resolved automatically) or the internal id itself. Only automations with an 'id' (UI-created, stored in automations.yaml) are accessible.",
        shape(vec![(
            "automation",
            string().describe("automation.* entity id, or the automation's internal id (the 'id' attribute)"),
        )]),
        |ctx, args| async move {
            let id = resolve_id(&ctx, args.req("automation")).await?;
            ctx.client.get(&config_path(&id)).await
        },
    );

    r.tool(
        "upsert_automation",
        "Create a new automation or replace an existing one via POST /api/config/automation/config/{id} (requires an admin token). Home Assistant validates the config, writes it to automations.yaml and reloads automations automatically — no separate reload needed. The config REPLACES the stored one entirely, so to edit call get_automation_config first and send back the modified object. Omit 'automation' to create a new one (an id is generated and returned); its entity id becomes automation.<slugified alias>. Note that once its triggers fire, an automation runs its actions — review the config before writing.",
        shape(vec![
            (
                "config",
                record().describe(
                    "Full automation config as stored in automations.yaml: alias, description?, triggers, conditions?, actions, mode? (the legacy singular trigger/condition/action keys are also accepted)",
                ),
            ),
            (
                "automation",
                string().optional().describe(
                    "Existing automation.* entity id or internal id to replace; omit to create a new automation",
                ),
            ),
        ]),
        |ctx, args| async move {
            let automation = args.str("automation").filter(|s| !s.is_empty());
            let id = match automation {
                Some(automation) => resolve_id(&ctx, automation).await?,
                None => SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0)
                    .to_string(),
            };
            let config = args.get("config").cloned().unwrap_or(Value::Null);
            let result = ctx.client.post(&config_path(&id), Some(&config)).await?;
            Ok(json!({"id": id, "created": automation.is_none(), "result": result}))
        },
    );

    r.tool(
        "delete_automation",
        "Delete an automation from automations.yaml via DELETE /api/config/automation/config/{id} (requires an admin token). Accepts the automation.* entity id or the internal id. Only UI-managed automations (those stored in automations.yaml) can be deleted; Home Assistant reloads automations automatically afterwards.",
        shape(vec![(
            "automation",
            string().describe("automation.* entity id, or the automation's internal id (the 'id' attribute)"),
        )]),
        |ctx, args| async move {
            let id = resolve_id(&ctx, args.req("automation")).await?;
            ctx.client.delete(&config_path(&id)).await
        },
    );
}
