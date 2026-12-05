use crate::prelude::*;

use super::integrations::object_of;

const NOT_GROUPABLE: &str = "A ZHA group member must be a ZHA entity on an endpoint that supports the Zigbee Groups cluster (see list_zha_groupable). Non-ZHA entities (Wi-Fi/Shelly/Hue-bridge/etc.) cannot join a ZHA group.";

fn spread_or_empty(value: Option<&Value>, expr: &str) -> Result<Vec<Value>> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => Ok(items.clone()),
        Some(Value::String(s)) => Ok(s.chars().map(|c| json!(c.to_string())).collect()),
        Some(_) => Err(type_error(format!("{expr} is not iterable"))),
    }
}

fn some_entity(list: Option<&Value>, path: &str, entity_id: &str) -> Result<bool> {
    match list {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Array(items)) => Ok(items.iter().any(
            |e| matches!(peek(Some(e), "entity_id"), Some(Value::String(s)) if s == entity_id),
        )),
        Some(_) => Err(type_error(format!("{path} is not a function"))),
    }
}

fn endpoint_has_entity(ep: &Value, entity_id: &str) -> Result<bool> {
    let on_endpoint = some_entity(read(ep, "entities")?, "ep.entities?.some", entity_id)?;
    let device = read(ep, "device")?;
    let on_device = some_entity(
        peek(device, "entities"),
        "ep.device?.entities?.some",
        entity_id,
    )?;
    Ok(on_endpoint || on_device)
}

fn endpoint_entity_ids(ep: &Value) -> Result<Vec<Value>> {
    let mut refs = spread_or_empty(read(ep, "entities")?, "(ep.entities ?? [])")?;
    refs.extend(spread_or_empty(
        peek(read(ep, "device")?, "entities"),
        "((intermediate value) ?? [])",
    )?);
    let mut ids: Vec<Value> = Vec::new();
    for e in &refs {
        let id = peek(Some(e), "entity_id");
        if truthy(id) {
            let id = id.cloned().unwrap_or(Value::Null);
            let identity = matches!(id, Value::Object(_) | Value::Array(_));
            if identity || !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    Ok(ids)
}

async fn resolve_members(ctx: &Ctx, members: &[Value]) -> Result<Vec<Value>> {
    let groupable = if members.iter().any(Value::is_string) {
        ctx.ws
            .command_opt("zha/devices/groupable", Value::Null)
            .await?
    } else {
        Some(json!([]))
    };
    let mut resolved = Vec::new();
    for m in members {
        let Some(entity_id) = m.as_str() else {
            resolved.push(object_of(vec![
                ("ieee", m.get("ieee").cloned()),
                ("endpoint_id", m.get("endpoint_id").cloned()),
            ]));
            continue;
        };
        let mut hit = None;
        for ep in array_in(groupable.as_ref(), "groupable", "find")? {
            if endpoint_has_entity(ep, entity_id)? {
                hit = Some(ep);
                break;
            }
        }
        let Some(hit) = hit else {
            return Err(Error::new(format!(
                "'{entity_id}' is not a groupable ZHA entity. {NOT_GROUPABLE}"
            )));
        };
        let ieee = read_in(read(hit, "device")?, "ieee")?;
        resolved.push(object_of(vec![
            ("ieee", ieee.cloned()),
            ("endpoint_id", peek(Some(hit), "endpoint_id").cloned()),
        ]));
    }
    Ok(resolved)
}

fn members_of(args: &Args) -> Vec<Value> {
    match args.get("members") {
        Some(Value::Array(items)) => items.clone(),
        _ => Vec::new(),
    }
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_zha_groups",
        "List existing ZHA (Zigbee) groups via the WebSocket API (zha/groups). Each group has a group_id, name and its members. A ZHA group lives on the Zigbee coordinator and is exposed to HA as a single group entity (e.g. one light.* that drives all members together via Zigbee multicast).",
        shape(vec![]),
        |ctx, _args| async move { ctx.ws.command_defined("zha/groups", Value::Null).await },
    );

    r.tool(
        "list_zha_groupable",
        "List ZHA device endpoints that can be added to a ZHA group (zha/devices/groupable) — endpoints whose device supports the Zigbee Groups cluster. Returns, per endpoint, its ieee + endpoint_id and the entities on it, so you can choose group members by entity_id. Use this to see what create_zha_group / add_zha_group_members accept.",
        shape(vec![]),
        |ctx, _args| async move {
            let eps = ctx.ws.command_opt("zha/devices/groupable", Value::Null).await?;
            let mut endpoints = Vec::new();
            for ep in array_in(eps.as_ref(), "eps", "map")? {
                let device = read(ep, "device")?;
                let ieee = or_null(peek(device, "ieee"));
                let name = match peek(device, "user_given_name") {
                    None | Some(Value::Null) => or_null(peek(device, "name")),
                    Some(v) => v.clone(),
                };
                endpoints.push(object_of(vec![
                    ("ieee", Some(ieee)),
                    ("endpoint_id", peek(Some(ep), "endpoint_id").cloned()),
                    ("device_name", Some(name)),
                    ("entities", Some(Value::Array(endpoint_entity_ids(ep)?))),
                ]));
            }
            Ok(json!({"count": endpoints.len(), "endpoints": endpoints}))
        },
    );

    r.tool(
        "create_zha_group",
        "Create a ZHA (Zigbee) group on the coordinator (zha/group/add) and return the new group (group_id, name, members). This is configuration authoring — it does not switch anything; it tells the Zigbee network to treat the members as one group, and HA then exposes a single group entity (e.g. light.<name>) that controls them together via Zigbee multicast. 'members' is optional and accepts entity_ids (resolved to ieee+endpoint via list_zha_groupable) and/or explicit {ieee, endpoint_id} objects; only groupable ZHA entities are valid. The HA group entity is created asynchronously and may not be in this response — read its entity_id from the entity registry afterwards.",
        shape(vec![
            ("name", string().describe("Friendly name for the new group, e.g. 'Iris TV'")),
            (
                "members",
                array(union(vec![
                    string(),
                    object(vec![
                        ("ieee", string()),
                        ("endpoint_id", number().int().min(0)),
                    ]),
                ]))
                .optional()
                .describe("Initial members: entity_ids (e.g. 'light.philips_iris_tv_left') and/or {ieee, endpoint_id} objects. Omit to create an empty group and add members later."),
            ),
        ]),
        |ctx, args| async move {
            let mut payload = Map::new();
            payload.insert("group_name".into(), json!(args.req("name")));
            let members = members_of(&args);
            if !members.is_empty() {
                payload.insert(
                    "members".into(),
                    Value::Array(resolve_members(&ctx, &members).await?),
                );
            }
            ctx.ws
                .command_defined("zha/group/add", Value::Object(payload))
                .await
        },
    );

    r.tool(
        "add_zha_group_members",
        "Add members to an existing ZHA group (zha/group/members/add). 'members' accepts entity_ids (resolved via list_zha_groupable) and/or {ieee, endpoint_id} objects. Returns the updated group.",
        shape(vec![
            ("group_id", number().int().describe("Target group_id (from list_zha_groups)")),
            (
                "members",
                array(union(vec![
                    string(),
                    object(vec![
                        ("ieee", string()),
                        ("endpoint_id", number().int().min(0)),
                    ]),
                ]))
                .min(1)
                .describe("Members to add: entity_ids and/or {ieee, endpoint_id} objects"),
            ),
        ]),
        |ctx, args| async move {
            let resolved = resolve_members(&ctx, &members_of(&args)).await?;
            ctx.ws
                .command_defined(
                    "zha/group/members/add",
                    json!({"group_id": args.get("group_id"), "members": resolved}),
                )
                .await
        },
    );

    r.tool(
        "remove_zha_group_members",
        "Remove members from an existing ZHA group (zha/group/members/remove). 'members' accepts entity_ids (resolved via list_zha_groupable) and/or {ieee, endpoint_id} objects. Returns the updated group.",
        shape(vec![
            ("group_id", number().int().describe("Target group_id (from list_zha_groups)")),
            (
                "members",
                array(union(vec![
                    string(),
                    object(vec![
                        ("ieee", string()),
                        ("endpoint_id", number().int().min(0)),
                    ]),
                ]))
                .min(1)
                .describe("Members to remove: entity_ids and/or {ieee, endpoint_id} objects"),
            ),
        ]),
        |ctx, args| async move {
            let resolved = resolve_members(&ctx, &members_of(&args)).await?;
            ctx.ws
                .command_defined(
                    "zha/group/members/remove",
                    json!({"group_id": args.get("group_id"), "members": resolved}),
                )
                .await
        },
    );

    r.tool(
        "remove_zha_group",
        "Delete one or more ZHA groups by id (zha/group/remove). This removes the group from the Zigbee coordinator and its HA group entity; the member devices themselves are untouched. Returns the remaining groups.",
        shape(vec![(
            "group_ids",
            array(number().int()).min(1).describe("group_id(s) to delete"),
        )]),
        |ctx, args| async move {
            ctx.ws
                .command_defined(
                    "zha/group/remove",
                    json!({"group_ids": args.get("group_ids")}),
                )
                .await
        },
    );
}
