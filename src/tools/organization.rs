use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "create_area",
        "Create an area (room or location) in the area registry via the WebSocket API (config/area_registry/create) and return the new entry; the area_id is generated from the name. The name must not already be in use. Optionally place it on a floor (floor_id from list_floors), add voice aliases, an icon, labels (label_ids from list_labels — unknown ids are silently dropped, so check the returned 'labels'), a picture, and humidity/temperature sensor entity_ids (each must be an existing sensor entity with the humidity / temperature device class, otherwise HA rejects the call). This edits registry config only — it does not control any device.",
        shape(vec![("name", string().describe("Area name, e.g. 'Kitchen'")), ("floor_id", string().optional().describe("Floor to put the area on, as returned by list_floors")), ("aliases", array(string()).optional().describe("Alternative names for the area (used by voice assistants)")), ("icon", string().optional().describe("Icon, e.g. 'mdi:silverware-fork-knife'")), ("labels", array(string()).optional().describe("label_id(s) to attach, from list_labels")), ("picture", string().optional().describe("Picture path or URL for the area")), ("humidity_entity_id", string().optional().describe("Humidity sensor shown for the area, e.g. 'sensor.kitchen_humidity'")), ("temperature_entity_id", string().optional().describe("Temperature sensor shown for the area, e.g. 'sensor.kitchen_temperature'"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/area_registry/create", Value::Object(defined(&args, &["name", "floor_id", "aliases", "icon", "labels", "picture", "humidity_entity_id", "temperature_entity_id"]))).await
        },
    );

    r.tool(
        "update_area",
        "Update an area in the area registry via the WebSocket API (config/area_registry/update). Only the fields you pass are changed; pass null to clear floor_id, icon, picture, humidity_entity_id or temperature_entity_id. 'aliases' and 'labels' replace the whole list (unknown label_ids are silently dropped). At least one field besides area_id is required. This is how to rename an area or move it to another floor. This edits registry config only — it does not control any device. Returns the updated area entry.",
        shape(vec![("area_id", string().describe("Area to update, as returned by list_areas")), ("name", string().optional().describe("New area name")), ("floor_id", string().nullable().optional().describe("Floor to move the area to, from list_floors; null removes it from its floor")), ("aliases", array(string()).optional().describe("Replacement list of alternative names")), ("icon", string().nullable().optional().describe("Icon, e.g. 'mdi:sofa'; null clears it")), ("labels", array(string()).optional().describe("Replacement list of label_id(s), from list_labels")), ("picture", string().nullable().optional().describe("Picture path or URL; null clears it")), ("humidity_entity_id", string().nullable().optional().describe("Humidity sensor entity_id; null clears it")), ("temperature_entity_id", string().nullable().optional().describe("Temperature sensor entity_id; null clears it"))]),
        |ctx, args| async move {
    let payload = build_update(&args, &["area_id"], &["name", "floor_id", "aliases", "icon", "labels", "picture", "humidity_entity_id", "temperature_entity_id"])?;
    ctx.ws.command_defined("config/area_registry/update", payload).await
        },
    );

    r.tool(
        "delete_area",
        "Delete an area from the area registry via the WebSocket API (config/area_registry/delete). Devices and entities assigned to the area lose their area assignment (area_id becomes null); they are not deleted. Cannot be undone. Use search_related with item_type 'area' first to see which devices, entities, automations and scripts reference it. This edits registry config only — it does not control any device.",
        shape(vec![("area_id", string().describe("Area to delete, as returned by list_areas"))]),
        |ctx, args| async move {
    ctx.ws.command("config/area_registry/delete", Value::Object(defined(&args, &["area_id"]))).await?;
    Ok(json!({"deleted": args.req("area_id")}))
        },
    );

    r.tool(
        "reorder_areas",
        "Set the display order of areas in the area registry via the WebSocket API (config/area_registry/reorder). 'area_ids' must contain EVERY existing area_id exactly once, in the desired order — Home Assistant rejects partial lists, duplicates and unknown ids. Read the current ids with list_areas first. This edits registry config only.",
        shape(vec![("area_ids", array(string()).describe("All area_ids, in the new order"))]),
        |ctx, args| async move {
    ctx.ws.command("config/area_registry/reorder", Value::Object(defined(&args, &["area_ids"]))).await?;
    Ok(json!({"reordered": true, "area_ids": args.get("area_ids")}))
        },
    );

    r.tool(
        "list_floors",
        "List floors from the floor registry via the WebSocket API (config/floor_registry/list): floor_id, name, level, icon, aliases, created_at, modified_at. Areas are assigned to a floor through their floor_id (see list_areas, create_area, update_area).",
        shape(vec![]),
        |ctx, _args| async move {
    ctx.ws.command_defined("config/floor_registry/list", Value::Null).await
        },
    );

    r.tool(
        "create_floor",
        "Create a floor in the floor registry via the WebSocket API (config/floor_registry/create) and return the new entry; the floor_id is generated from the name and the name must not already be in use. 'level' is an integer used to order floors (e.g. 0 for the ground floor, -1 for a basement). Assign areas to it afterwards with update_area. This edits registry config only.",
        shape(vec![("name", string().describe("Floor name, e.g. 'Ground floor'")), ("level", number().int().optional().describe("Floor level number, e.g. 0 or -1")), ("icon", string().optional().describe("Icon, e.g. 'mdi:home-floor-0'")), ("aliases", array(string()).optional().describe("Alternative names for the floor (used by voice assistants)"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/floor_registry/create", Value::Object(defined(&args, &["name", "level", "icon", "aliases"]))).await
        },
    );

    r.tool(
        "update_floor",
        "Update a floor in the floor registry via the WebSocket API (config/floor_registry/update). Only the fields you pass are changed; pass null to clear level or icon. 'aliases' replaces the whole list. At least one field besides floor_id is required. This edits registry config only. Returns the updated floor entry.",
        shape(vec![("floor_id", string().describe("Floor to update, as returned by list_floors")), ("name", string().optional().describe("New floor name")), ("level", number().int().nullable().optional().describe("Floor level number; null clears it")), ("icon", string().nullable().optional().describe("Icon; null clears it")), ("aliases", array(string()).optional().describe("Replacement list of alternative names"))]),
        |ctx, args| async move {
    let payload = build_update(&args, &["floor_id"], &["name", "level", "icon", "aliases"])?;
    ctx.ws.command_defined("config/floor_registry/update", payload).await
        },
    );

    r.tool(
        "delete_floor",
        "Delete a floor from the floor registry via the WebSocket API (config/floor_registry/delete). Areas on the floor are kept but lose their floor_id (set to null). Cannot be undone. Use search_related with item_type 'floor' first to see what references it. This edits registry config only.",
        shape(vec![("floor_id", string().describe("Floor to delete, as returned by list_floors"))]),
        |ctx, args| async move {
    ctx.ws.command("config/floor_registry/delete", Value::Object(defined(&args, &["floor_id"]))).await?;
    Ok(json!({"deleted": args.req("floor_id")}))
        },
    );

    r.tool(
        "reorder_floors",
        "Set the display order of floors in the floor registry via the WebSocket API (config/floor_registry/reorder). 'floor_ids' must contain EVERY existing floor_id exactly once, in the desired order — Home Assistant rejects partial lists, duplicates and unknown ids. Read the current ids with list_floors first. This edits registry config only.",
        shape(vec![("floor_ids", array(string()).describe("All floor_ids, in the new order"))]),
        |ctx, args| async move {
    ctx.ws.command("config/floor_registry/reorder", Value::Object(defined(&args, &["floor_ids"]))).await?;
    Ok(json!({"reordered": true, "floor_ids": args.get("floor_ids")}))
        },
    );

    r.tool(
        "create_label",
        "Create a label in the label registry via the WebSocket API (config/label_registry/create) and return the new entry; the label_id is generated from the name and the name must not already be in use. 'color' is either a '#RRGGBB' hex string or a theme color name (primary, accent, disabled, red, pink, purple, deep-purple, indigo, blue, light-blue, cyan, teal, green, light-green, lime, yellow, amber, orange, deep-orange, brown, light-grey, grey, dark-grey, blue-grey, black, white). 'icon' must be in 'prefix:name' form. Attach labels to things with update_registry_entity, update_device or update_area (labels). This edits registry config only.",
        shape(vec![("name", string().describe("Label name, e.g. 'Battery powered'")), ("color", string().optional().describe("'#RRGGBB' hex color or a theme color name such as 'red' or 'light-blue'")), ("icon", string().optional().describe("Icon in 'prefix:name' form, e.g. 'mdi:battery'")), ("description", string().optional().describe("Free-text description"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/label_registry/create", Value::Object(defined(&args, &["name", "color", "icon", "description"]))).await
        },
    );

    r.tool(
        "update_label",
        "Update a label in the label registry via the WebSocket API (config/label_registry/update). Only the fields you pass are changed; pass null to clear color, icon or description. 'color' is a '#RRGGBB' hex string or a theme color name (see create_label); 'icon' must be in 'prefix:name' form. At least one field besides label_id is required. This edits registry config only. Returns the updated label entry.",
        shape(vec![("label_id", string().describe("Label to update, as returned by list_labels")), ("name", string().optional().describe("New label name")), ("color", string().nullable().optional().describe("'#RRGGBB' hex color or theme color name; null clears it")), ("icon", string().nullable().optional().describe("Icon in 'prefix:name' form; null clears it")), ("description", string().nullable().optional().describe("Description; null clears it"))]),
        |ctx, args| async move {
    let payload = build_update(&args, &["label_id"], &["name", "color", "icon", "description"])?;
    ctx.ws.command_defined("config/label_registry/update", payload).await
        },
    );

    r.tool(
        "delete_label",
        "Delete a label from the label registry via the WebSocket API (config/label_registry/delete). The label is also removed from every area, device and entity that carries it. Cannot be undone. Use search_related with item_type 'label' first to see what uses it. This edits registry config only.",
        shape(vec![("label_id", string().describe("Label to delete, as returned by list_labels"))]),
        |ctx, args| async move {
    ctx.ws.command("config/label_registry/delete", Value::Object(defined(&args, &["label_id"]))).await?;
    Ok(json!({"deleted": args.req("label_id")}))
        },
    );

    r.tool(
        "list_categories",
        "List categories for one scope from the category registry via the WebSocket API (config/category_registry/list): category_id, name, icon, created_at, modified_at. Categories group items such as automations or scripts; each category belongs to a 'scope' (a free-form namespace, e.g. 'automation') and an entity joins a category through the 'categories' map on its registry entry (scope -> category_id, see update_registry_entity). An unknown scope returns an empty list.",
        shape(vec![("scope", string().describe("Category scope, e.g. 'automation'"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/category_registry/list", Value::Object(defined(&args, &["scope"]))).await
        },
    );

    r.tool(
        "create_category",
        "Create a category in the category registry via the WebSocket API (config/category_registry/create) and return the new entry; the category_id is generated. The name must be unique within the scope. Put an entity into it with update_registry_entity (categories: { <scope>: <category_id> }). This edits registry config only.",
        shape(vec![("scope", string().describe("Category scope, e.g. 'automation'")), ("name", string().describe("Category name, e.g. 'Lighting'")), ("icon", string().optional().describe("Icon in 'prefix:name' form, e.g. 'mdi:lightbulb'"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/category_registry/create", Value::Object(defined(&args, &["scope", "name", "icon"]))).await
        },
    );

    r.tool(
        "update_category",
        "Update a category in the category registry via the WebSocket API (config/category_registry/update). Only the fields you pass are changed; pass null for icon to clear it. A new name must be unique within the scope. At least one of name or icon is required. This edits registry config only. Returns the updated category entry.",
        shape(vec![("scope", string().describe("Category scope the category belongs to")), ("category_id", string().describe("Category to update, as returned by list_categories")), ("name", string().optional().describe("New category name")), ("icon", string().nullable().optional().describe("Icon in 'prefix:name' form; null clears it"))]),
        |ctx, args| async move {
    let payload = build_update(&args, &["scope", "category_id"], &["name", "icon"])?;
    ctx.ws.command_defined("config/category_registry/update", payload).await
        },
    );

    r.tool(
        "delete_category",
        "Delete a category from the category registry via the WebSocket API (config/category_registry/delete). Entities that were in this category in that scope are removed from it. Cannot be undone. This edits registry config only.",
        shape(vec![("scope", string().describe("Category scope the category belongs to")), ("category_id", string().describe("Category to delete, as returned by list_categories"))]),
        |ctx, args| async move {
    ctx.ws.command("config/category_registry/delete", Value::Object(defined(&args, &["scope", "category_id"]))).await?;
    Ok(json!({"deleted": args.req("category_id"), "scope": args.req("scope")}))
        },
    );

    r.tool(
        "get_registry_entity",
        "Get the full entity registry entry for one entity via the WebSocket API (config/entity_registry/get). Unlike list_registry_entities (a summary), this returns every field: area_id, categories, config_entry_id, device_id, disabled_by, hidden_by, entity_category, icon, labels, name, original_name, platform, unique_id, aliases, capabilities, device_class, original_device_class, original_icon, options (per-domain settings, including voice-assistant exposure) and timestamps. Works for disabled entities. Fails with 'Entity not found' for entities that are not in the registry (e.g. YAML entities without a unique_id).",
        shape(vec![("entity_id", string().describe("entity_id to look up, e.g. 'light.kitchen'"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/entity_registry/get", Value::Object(defined(&args, &["entity_id"]))).await
        },
    );

    r.tool(
        "get_registry_entities",
        "Get the full entity registry entries for several entities in one call via the WebSocket API (config/entity_registry/get_entries). Returns an object keyed by entity_id; the value is the full entry (same fields as get_registry_entity) or null for an entity that is not in the registry.",
        shape(vec![("entity_ids", array(string()).min(1).describe("entity_id(s) to look up, e.g. ['light.kitchen', 'sensor.temp']"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/entity_registry/get_entries", Value::Object(defined(&args, &["entity_ids"]))).await
        },
    );

    r.tool(
        "update_registry_entity",
        "Update entity registry settings other than name, entity_id and enabled state via the WebSocket API (config/entity_registry/update); use rename_entity for name/new_entity_id and set_entity_enabled for disabled_by. Only the fields you pass are changed; pass null to clear area_id, device_class or icon, or to un-hide with hidden_by. 'area_id' overrides the device's area for this entity. 'labels' and 'aliases' replace the whole list (unknown label_ids are silently dropped; a null alias stands for the entity's own full name). 'categories' maps a scope to a category_id (null removes the entity from that scope's category); scopes you do not list are left untouched. 'hidden_by' only accepts 'user' (hide) or null (unhide). 'options_domain' + 'options' replace one domain's registry options (e.g. 'sensor' with { display_precision: 1 }); options null removes that domain's options, and both must be given together. At least one field besides entity_id is required. This edits registry config only — it does not control any device. Returns { entity_entry }.",
        shape(vec![("entity_id", string().describe("entity_id to update, e.g. 'sensor.kitchen_temperature'")), ("area_id", string().nullable().optional().describe("Area override from list_areas; null falls back to the device's area")), ("labels", array(string()).optional().describe("Replacement list of label_id(s), from list_labels")), ("icon", string().nullable().optional().describe("Icon override, e.g. 'mdi:flash'; null clears it")), ("hidden_by", string_enum(&["user"]).nullable().optional().describe("'user' hides the entity from default views; null unhides it")), ("device_class", string().nullable().optional().describe("Device class override, e.g. 'humidity'; null reverts to the original")), ("aliases", array(string().nullable()).optional().describe("Replacement list of aliases for voice assistants; null entries mean the entity's full name")), ("categories", record_of(string().nullable()).optional().describe("Scope -> category_id, e.g. { automation: 'lighting' }; null removes the category for that scope")), ("options_domain", string().optional().describe("Options domain to replace, e.g. 'sensor'; requires 'options'")), ("options", record().nullable().optional().describe("Options object for options_domain; null removes that domain's options"))]),
        |ctx, args| async move {
    if args.has("options_domain") != args.has("options") {
        return Err(Error::new(
            "'options_domain' and 'options' must be provided together (options null removes that domain's options)",
        ));
    }
    let payload = build_update(&args, &["entity_id"], &["area_id", "labels", "icon", "hidden_by", "device_class", "aliases", "categories", "options_domain", "options"])?;
    ctx.ws.command_defined("config/entity_registry/update", payload).await
        },
    );

    r.tool(
        "get_automatic_entity_ids",
        "Show the entity_id Home Assistant would generate for each given entity from its current device, area and entity names (config/entity_registry/get_automatic_entity_ids). Returns an object entity_id -> proposed entity_id (equal to the current one if it is already automatic), or null for an entity that is not in the registry. Use it to find entity_ids that were customized and reset them with rename_entity (new_entity_id). Optional overrides (Home Assistant 2026.12+) evaluate unsaved changes: { entity_id: { area_id?, name? } } uses that area or name instead of the stored one. Read-only: nothing is renamed.",
        shape(vec![
            ("entity_ids", array(string()).min(1).describe("entity_id(s) to check, e.g. ['light.kitchen_light_2']")),
            ("overrides", record().optional().describe("Unsaved changes per entity_id, e.g. { 'light.kitchen': { area_id: 'kitchen', name: 'Ceiling' } } (Home Assistant 2026.12+)")),
        ]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/entity_registry/get_automatic_entity_ids", Value::Object(defined(&args, &["entity_ids", "overrides"]))).await
        },
    );

    r.tool(
        "get_entity_registry_settings",
        "Get the global entity registry settings via the WebSocket API (config/entity_registry/settings/get). Returns { entity_id_parts }: the name parts (area, floor, parent_device, device, entity) Home Assistant uses when it generates entity_ids, or null for the default (area, parent_device, device, entity).",
        shape(vec![]),
        |ctx, _args| async move {
    ctx.ws.command_defined("config/entity_registry/settings/get", Value::Null).await
        },
    );

    r.tool(
        "update_entity_registry_settings",
        "Change the global entity registry settings via the WebSocket API (config/entity_registry/settings/update). 'entity_id_parts' selects which name parts Home Assistant uses when it generates entity_ids: a list of unique values from area, floor, parent_device, device, entity that must include both 'entity' and 'device'; null resets to the default (area, parent_device, device, entity). This only affects ids generated afterwards (new entities, get_automatic_entity_ids); existing entities are not renamed. This edits registry config only. Returns the resulting { entity_id_parts }.",
        shape(vec![("entity_id_parts", array(string_enum(&["area", "device", "entity", "floor", "parent_device"])).nullable().optional().describe("Name parts for generated entity_ids; null resets to the default"))]),
        |ctx, args| async move {
    let payload = build_update(&args, &[], &["entity_id_parts"])?;
    ctx.ws.command_defined("config/entity_registry/settings/update", payload).await
        },
    );

    r.tool(
        "update_device",
        "Update device registry settings other than name and area via the WebSocket API (config/device_registry/update); use rename_device for name_by_user and area_id. Only the fields you pass are changed. 'labels' replaces the whole list (unknown label_ids are silently dropped). 'disabled_by' only accepts 'user' (disable) or null (re-enable): disabling a device also disables its entities, and re-enabling is silently ignored while the owning config entry is disabled, so check 'disabled_by' in the result. At least one of labels or disabled_by is required. Composite device ids (see list_composite_splits) cannot be updated. This edits registry config only — it does not control any device. Returns the updated device entry.",
        shape(vec![("device_id", string().describe("Device registry id, as returned by list_devices")), ("labels", array(string()).optional().describe("Replacement list of label_id(s), from list_labels")), ("disabled_by", string_enum(&["user"]).nullable().optional().describe("'user' disables the device; null re-enables it"))]),
        |ctx, args| async move {
    let payload = build_update(&args, &["device_id"], &["labels", "disabled_by"])?;
    ctx.ws.command_defined("config/device_registry/update", payload).await
        },
    );

    r.tool(
        "remove_device",
        "Remove a device from the device registry via the WebSocket API (config/device_registry/remove). Home Assistant asks the owning integration to approve the removal and fails if the integration does not support it or rejects it. On success the device and its entities are deleted from the registries. Some integrations also unpair the physical device when asked to remove it (the Matter integration removes the node from its Matter network), and an integration may rediscover and re-add the device later. Cannot be undone. Composite device ids cannot be removed. Prefer update_device (disabled_by 'user') when you only want a device to stop appearing.",
        shape(vec![("device_id", string().describe("Device registry id, as returned by list_devices"))]),
        |ctx, args| async move {
    ctx.ws.command("config/device_registry/remove", Value::Object(defined(&args, &["device_id"]))).await?;
    Ok(json!({"removed": args.req("device_id")}))
        },
    );

    r.tool(
        "list_composite_splits",
        "List pre-migration composite devices that Home Assistant split into one device per config entry (config/device_registry/list_composite_splits). Returns an object keyed by the old composite device id with { split_ids, primary_id }: the ids of the devices that replaced it and which of them belongs to the composite's former primary config entry (null if none). Automations and scripts that still reference an old composite id resolve to these devices. An empty object means no splits.",
        shape(vec![]),
        |ctx, _args| async move {
    ctx.ws.command_defined("config/device_registry/list_composite_splits", Value::Null).await
        },
    );

    r.tool(
        "list_linked_devices",
        "List devices linked to a given device via the WebSocket API (config/device_registry/list_linked_devices). Linked devices share at least one connection or identifier with it but belong to other config entries (e.g. one physical device registered by two integrations). Returns { linked_devices: [device_id, ...] }; a child device always has none. Fails if the device does not exist.",
        shape(vec![("device_id", string().describe("Device registry id, as returned by list_devices"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("config/device_registry/list_linked_devices", Value::Object(defined(&args, &["device_id"]))).await
        },
    );

    r.tool(
        "search_related",
        "Find everything related to an item via the WebSocket API (search/related): the entities, devices, areas, floors, labels, config entries, integrations, automations, scripts, scenes, groups, persons and blueprints connected to it. Use it to see what depends on an entity, device, area, floor or label before renaming, moving or deleting it, or what an automation or script touches. Returns an object keyed by item type with a list of ids per type (types with no results are omitted, and the requested item itself is left out). 'item_id' depends on item_type: area_id, floor_id, label_id, device_id, config entry id, integration domain (e.g. 'hue'), entity_id for entity/automation/script/scene/group/person (e.g. 'automation.morning_lights'), or the blueprint path for automation_blueprint/script_blueprint (e.g. 'homeassistant/motion_light.yaml'). Related automations and scripts are returned as entity_ids.",
        shape(vec![("item_type", string_enum(&["area", "automation", "automation_blueprint", "config_entry", "device", "entity", "floor", "group", "integration", "label", "person", "scene", "script", "script_blueprint"]).describe("Kind of item to search from")), ("item_id", string().describe("Identifier of the item, in the form item_type requires")), ("include_disabled_entities", boolean().optional().describe("Also include disabled entities of related devices and areas (default false)"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("search/related", Value::Object(defined(&args, &["item_type", "item_id", "include_disabled_entities"]))).await
        },
    );

    r.tool(
        "list_exposed_entities",
        "List entities exposed to voice assistants via the WebSocket API (homeassistant/expose_entity/list; needs an admin token). Returns { exposed_entities: { entity_id: { <assistant>: true } } } where the assistants are 'conversation' (Assist), 'cloud.alexa' and 'cloud.google_assistant'. Only entities with a stored 'exposed' setting are listed; an entity that was never evaluated follows the expose-new-entities default (see get_expose_new_entities) and may not appear yet.",
        shape(vec![]),
        |ctx, _args| async move {
    ctx.ws.command_defined("homeassistant/expose_entity/list", Value::Null).await
        },
    );

    r.tool(
        "set_entity_exposure",
        "Expose entities to, or hide them from, voice assistants via the WebSocket API (homeassistant/expose_entity; needs an admin token). 'assistants' picks the targets: 'conversation' (Assist), 'cloud.alexa', 'cloud.google_assistant'. should_expose true exposes every listed entity to every listed assistant, false stops exposing them. This changes which entities those assistants can see and control by voice; it does not control any device itself. Returns { changed_entity_ids }: the entities whose exposure actually changed.",
        shape(vec![("assistants", array(string_enum(&["conversation", "cloud.alexa", "cloud.google_assistant"])).min(1).describe("Assistant(s) to change: 'conversation', 'cloud.alexa', 'cloud.google_assistant'")), ("entity_ids", array(string()).min(1).describe("entity_id(s) to expose or hide, e.g. ['light.kitchen']")), ("should_expose", boolean().describe("true to expose, false to stop exposing"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("homeassistant/expose_entity", Value::Object(defined(&args, &["assistants", "entity_ids", "should_expose"]))).await
        },
    );

    r.tool(
        "get_expose_new_entities",
        "Check whether newly added entities are automatically exposed to a voice assistant via the WebSocket API (homeassistant/expose_new_entities/get; needs an admin token). Returns { expose_new }. The default is true for 'conversation' (Assist) and false for 'cloud.alexa' and 'cloud.google_assistant'; even when true, only entities in Home Assistant's default-exposed domains and device classes qualify.",
        shape(vec![("assistant", string_enum(&["conversation", "cloud.alexa", "cloud.google_assistant"]).describe("'conversation', 'cloud.alexa' or 'cloud.google_assistant'"))]),
        |ctx, args| async move {
    ctx.ws.command_defined("homeassistant/expose_new_entities/get", Value::Object(defined(&args, &["assistant"]))).await
        },
    );

    r.tool(
        "set_expose_new_entities",
        "Set whether newly added entities are automatically exposed to a voice assistant via the WebSocket API (homeassistant/expose_new_entities/set; needs an admin token). Affects only entities added or first evaluated afterwards; existing exposure settings are unchanged (use set_entity_exposure for those).",
        shape(vec![("assistant", string_enum(&["conversation", "cloud.alexa", "cloud.google_assistant"]).describe("'conversation', 'cloud.alexa' or 'cloud.google_assistant'")), ("expose_new", boolean().describe("true to expose new entities automatically"))]),
        |ctx, args| async move {
    ctx.ws.command("homeassistant/expose_new_entities/set", Value::Object(defined(&args, &["assistant", "expose_new"]))).await?;
    Ok(json!({"assistant": args.req("assistant"), "expose_new": args.get("expose_new")}))
        },
    );
}

fn build_update(args: &Args, ids: &[&str], fields: &[&str]) -> Result<Value> {
    let changes = defined(args, fields);
    if changes.is_empty() {
        let names = fields
            .iter()
            .map(|k| format!("'{k}'"))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::new(format!(
            "Provide at least one of {names} to update"
        )));
    }
    let mut payload = defined(args, ids);
    payload.extend(changes);
    Ok(Value::Object(payload))
}
