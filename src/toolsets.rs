use crate::registry::{Ctx, Gate, Registry};
use crate::tools;
use serde_json::{json, Value};
use std::collections::HashSet;

pub struct Toolset {
    pub name: &'static str,
    pub summary: &'static str,
    pub enabled_by_default: bool,
    pub write: &'static [&'static str],
    pub register: fn(&mut Registry),
}

pub const TOOLSETS: &[Toolset] = &[
    Toolset {
        name: "entities",
        summary: "Entity states and domains",
        enabled_by_default: true,
        write: &[],
        register: tools::entities::register,
    },
    Toolset {
        name: "services",
        summary: "Service and event catalog",
        enabled_by_default: true,
        write: &[],
        register: tools::services::register,
    },
    Toolset {
        name: "system",
        summary: "Core config, config check, error log",
        enabled_by_default: true,
        write: &[],
        register: tools::system::register,
    },
    Toolset {
        name: "templates",
        summary: "Jinja2 template rendering",
        enabled_by_default: true,
        write: &[],
        register: tools::templates::register,
    },
    Toolset {
        name: "history",
        summary: "State history and logbook",
        enabled_by_default: true,
        write: &[],
        register: tools::history::register,
    },
    Toolset {
        name: "reload",
        summary: "Reload YAML config domains",
        enabled_by_default: true,
        write: &["reload"],
        register: tools::reload::register,
    },
    Toolset {
        name: "automations",
        summary: "Automation config authoring",
        enabled_by_default: true,
        write: &["upsert_automation", "delete_automation"],
        register: tools::automations::register,
    },
    Toolset {
        name: "registry",
        summary: "Entity, device, area and label registries",
        enabled_by_default: true,
        write: &[
            "rename_entity",
            "set_entity_enabled",
            "remove_entity",
            "rename_device",
        ],
        register: tools::registry::register,
    },
    Toolset {
        name: "energy",
        summary: "Energy dashboard preferences",
        enabled_by_default: true,
        write: &[
            "save_energy_prefs",
            "add_energy_devices",
            "remove_energy_devices",
            "set_energy_grid_source",
            "set_energy_solar_source",
        ],
        register: tools::energy::register,
    },
    Toolset {
        name: "trace",
        summary: "Automation and script traces",
        enabled_by_default: true,
        write: &[],
        register: tools::trace::register,
    },
    Toolset {
        name: "zha",
        summary: "ZHA Zigbee groups",
        enabled_by_default: true,
        write: &[
            "create_zha_group",
            "add_zha_group_members",
            "remove_zha_group_members",
            "remove_zha_group",
        ],
        register: tools::zha::register,
    },
    Toolset {
        name: "hacs",
        summary: "HACS repositories",
        enabled_by_default: true,
        write: &["remove_hacs_repository"],
        register: tools::hacs::register,
    },
    Toolset {
        name: "resources",
        summary: "Lovelace resources",
        enabled_by_default: true,
        write: &[
            "create_lovelace_resource",
            "update_lovelace_resource",
            "delete_lovelace_resource",
        ],
        register: tools::resources::register,
    },
    Toolset {
        name: "integrations",
        summary: "Config entries, config/options flows, manifests, credentials, diagnostics",
        enabled_by_default: true,
        write: &[
            "update_config_entry",
            "set_config_entry_enabled",
            "reload_config_entry",
            "delete_config_entry",
            "ignore_config_flow",
            "rename_config_subentry",
            "delete_config_subentry",
            "start_config_flow",
            "start_options_flow",
            "start_subentry_flow",
            "get_config_flow_state",
            "submit_config_flow_step",
            "abort_config_flow",
            "create_application_credential",
            "delete_application_credential",
        ],
        register: tools::integrations::register,
    },
    Toolset {
        name: "organization",
        summary: "Areas, floors, labels, categories, full registry entries, voice exposure",
        enabled_by_default: true,
        write: &[
            "create_area",
            "update_area",
            "delete_area",
            "reorder_areas",
            "create_floor",
            "update_floor",
            "delete_floor",
            "reorder_floors",
            "create_label",
            "update_label",
            "delete_label",
            "create_category",
            "update_category",
            "delete_category",
            "update_registry_entity",
            "update_entity_registry_settings",
            "update_device",
            "remove_device",
            "set_entity_exposure",
            "set_expose_new_entities",
        ],
        register: tools::organization::register,
    },
    Toolset {
        name: "dashboards",
        summary: "Lovelace dashboards and configs, frontend panels, themes, notifications",
        enabled_by_default: true,
        write: &[
            "create_dashboard",
            "update_dashboard",
            "delete_dashboard",
            "save_dashboard_config",
            "delete_dashboard_config",
        ],
        register: tools::dashboards::register,
    },
    Toolset {
        name: "diagnostics",
        summary: "System log, repairs, log levels, config validation, targets, device automations",
        enabled_by_default: true,
        write: &[
            "ignore_repair",
            "set_integration_log_level",
            "set_module_log_level",
        ],
        register: tools::diagnostics::register,
    },
    Toolset {
        name: "statistics",
        summary: "Recorder long-term statistics: query, validate, repair",
        enabled_by_default: true,
        write: &[
            "refresh_statistics_issues",
            "clear_statistics",
            "update_statistics_metadata",
            "change_statistics_unit",
            "import_statistics",
            "adjust_sum_statistics",
        ],
        register: tools::statistics::register,
    },
    Toolset {
        name: "backup",
        summary: "Backups: list, create, configure, delete, restore",
        enabled_by_default: false,
        write: &[
            "update_backup_config",
            "create_backup",
            "create_backup_with_automatic_settings",
            "delete_backup",
            "restore_backup",
            "set_supervisor_update_options",
        ],
        register: tools::backup::register,
    },
    Toolset {
        name: "auth",
        summary: "Users and refresh tokens",
        enabled_by_default: false,
        write: &[
            "create_user",
            "update_user",
            "delete_user",
            "delete_refresh_token",
            "delete_all_refresh_tokens",
            "set_refresh_token_expiry",
            "update_own_profile",
        ],
        register: tools::auth::register,
    },
    Toolset {
        name: "lists",
        summary: "Household data: calendars, to-do lists, shopping list",
        enabled_by_default: false,
        write: &[
            "create_calendar_event",
            "update_calendar_event",
            "delete_calendar_event",
            "move_todo_item",
            "add_shopping_list_item",
            "update_shopping_list_item",
            "remove_shopping_list_item",
            "clear_completed_shopping_items",
            "reorder_shopping_list",
        ],
        register: tools::lists::register,
    },
    Toolset {
        name: "helpers",
        summary: "UI-managed helpers: input_*, counter, timer, schedule, zone, person, tag",
        enabled_by_default: true,
        write: &["create_helper", "update_helper", "delete_helper"],
        register: tools::helpers::register,
    },
    Toolset {
        name: "scripts",
        summary: "Script and scene config authoring, blueprints",
        enabled_by_default: true,
        write: &[
            "upsert_script",
            "delete_script",
            "upsert_scene",
            "delete_scene",
            "save_blueprint",
            "delete_blueprint",
        ],
        register: tools::scripts::register,
    },
    Toolset {
        name: "control",
        summary: "Device control: call services, set states, fire events",
        enabled_by_default: false,
        write: &[
            "call_service",
            "set_state",
            "delete_state",
            "fire_event",
            "handle_intent",
            "execute_script",
            "process_conversation",
        ],
        register: tools::control::register,
    },
    Toolset {
        name: "raw",
        summary: "Unrestricted REST and WebSocket passthrough",
        enabled_by_default: false,
        write: &["ws_command", "rest_request"],
        register: tools::raw::register,
    },
];

#[derive(Clone, Debug)]
pub struct ToolOptions {
    pub toolsets: HashSet<String>,
    pub read_only: bool,
    pub disabled_tools: HashSet<String>,
    pub warnings: Vec<String>,
}

fn split_list(value: Option<String>) -> Vec<String> {
    value
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

fn truthy(value: Option<String>) -> bool {
    matches!(
        value.unwrap_or_default().trim().to_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

impl ToolOptions {
    pub fn from_env() -> Self {
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Self {
        let known: HashSet<&str> = TOOLSETS.iter().map(|t| t.name).collect();
        let defaults: Vec<&str> = TOOLSETS
            .iter()
            .filter(|t| t.enabled_by_default)
            .map(|t| t.name)
            .collect();
        let mut warnings = Vec::new();
        let tokens = split_list(get("HASS_TOOLSETS"));
        let added: Vec<&String> = tokens.iter().filter(|t| !t.starts_with('-')).collect();
        let removed: Vec<&str> = tokens
            .iter()
            .filter(|t| t.starts_with('-'))
            .map(|t| &t[1..])
            .collect();
        let mut toolsets: HashSet<String> = HashSet::new();
        if added.is_empty() {
            toolsets.extend(defaults.iter().map(|n| n.to_string()));
        }
        for token in added {
            if token == "default" {
                toolsets.extend(defaults.iter().map(|n| n.to_string()));
            } else if token == "all" {
                toolsets.extend(known.iter().map(|n| n.to_string()));
            } else if known.contains(token.as_str()) {
                toolsets.insert(token.clone());
            } else {
                warnings.push(format!("HASS_TOOLSETS: unknown toolset '{token}' ignored"));
            }
        }
        for token in removed {
            if !known.contains(token) {
                warnings.push(format!("HASS_TOOLSETS: unknown toolset '{token}' ignored"));
            }
            toolsets.remove(token);
        }
        Self {
            toolsets,
            read_only: truthy(get("HASS_READ_ONLY")),
            disabled_tools: split_list(get("HASS_DISABLED_TOOLS")).into_iter().collect(),
            warnings,
        }
    }

    pub fn all() -> Self {
        Self {
            toolsets: TOOLSETS.iter().map(|t| t.name.to_string()).collect(),
            read_only: false,
            disabled_tools: HashSet::new(),
            warnings: Vec::new(),
        }
    }
}

pub fn register_toolsets(registry: &mut Registry, options: &ToolOptions) {
    for toolset in TOOLSETS {
        if !options.toolsets.contains(toolset.name) {
            continue;
        }
        registry.set_write(toolset.write);
        (toolset.register)(registry);
    }
    registry.set_write(&[]);
}

pub fn gate_of(options: &ToolOptions) -> Gate {
    Gate {
        read_only: options.read_only,
        disabled: options.disabled_tools.clone(),
    }
}

pub fn tool_table(ctx: Ctx) -> Value {
    let toolsets: Vec<Value> = TOOLSETS
        .iter()
        .map(|toolset| {
            let mut registry = Registry::new(ctx.clone());
            registry.set_write(toolset.write);
            (toolset.register)(&mut registry);
            let tools: Vec<Value> = registry
                .entries()
                .iter()
                .map(|e| {
                    let params: Vec<String> = match e.schema.input_schema().get("properties") {
                        Some(Value::Object(m)) => m.keys().cloned().collect(),
                        _ => Vec::new(),
                    };
                    json!({
                        "name": e.name,
                        "write": toolset.write.contains(&e.name),
                        "description": e.description,
                        "params": params,
                    })
                })
                .collect();
            json!({
                "name": toolset.name,
                "summary": toolset.summary,
                "default": toolset.enabled_by_default,
                "tools": tools,
            })
        })
        .collect();
    Value::Array(toolsets)
}
