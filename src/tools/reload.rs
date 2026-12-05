use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "reload",
        "Reload a reloadable Home Assistant domain so YAML edits take effect without a full restart. Restricted to a fixed allowlist of safe reload services — it cannot control devices. Use 'all' (homeassistant.reload_all) to reload everything reloadable, or 'core' (homeassistant.reload_core_config) for core config like customize. Run check_config first.",
        shape(vec![("target", string_enum(&["all", "core", "automation", "script", "scene", "template", "group", "zone", "person", "timer", "schedule", "counter", "input_boolean", "input_number", "input_select", "input_text", "input_datetime", "input_button", "rest_command", "command_line", "mqtt"]).describe("What to reload. One of: all, core, automation, script, scene, template, group, zone, person, timer, schedule, counter, input_boolean, input_number, input_select, input_text, input_datetime, input_button, rest_command, command_line, mqtt"))]),
        |ctx, args| async move {
    let target = args.req("target");
    let (domain, service) = TARGETS
        .iter()
        .find(|(name, _, _)| *name == target)
        .map(|(_, domain, service)| (*domain, *service))
        .unwrap_or(("", ""));
    let result = ctx
        .client
        .post(&format!("/api/services/{domain}/{service}"), None)
        .await?;
    Ok(json!({"reloaded": target, "service": format!("{domain}.{service}"), "result": result}))
        },
    );
}

const TARGETS: &[(&str, &str, &str)] = &[
    ("all", "homeassistant", "reload_all"),
    ("core", "homeassistant", "reload_core_config"),
    ("automation", "automation", "reload"),
    ("script", "script", "reload"),
    ("scene", "scene", "reload"),
    ("template", "template", "reload"),
    ("group", "group", "reload"),
    ("zone", "zone", "reload"),
    ("person", "person", "reload"),
    ("timer", "timer", "reload"),
    ("schedule", "schedule", "reload"),
    ("counter", "counter", "reload"),
    ("input_boolean", "input_boolean", "reload"),
    ("input_number", "input_number", "reload"),
    ("input_select", "input_select", "reload"),
    ("input_text", "input_text", "reload"),
    ("input_datetime", "input_datetime", "reload"),
    ("input_button", "input_button", "reload"),
    ("rest_command", "rest_command", "reload"),
    ("command_line", "command_line", "reload"),
    ("mqtt", "mqtt", "reload"),
];
