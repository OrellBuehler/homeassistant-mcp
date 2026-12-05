use crate::prelude::*;

use super::integrations::{array_of, object_of, peek, read, truthy};

fn summarize(r: &Value) -> Result<Value> {
    read(r, "id")?;
    Ok(object_of(
        [
            "id",
            "name",
            "full_name",
            "category",
            "installed_version",
            "available_version",
            "pending_upgrade",
            "local_path",
            "file_name",
            "domain",
        ]
        .into_iter()
        .map(|k| (k, peek(Some(r), k).cloned()))
        .collect(),
    ))
}

pub fn register(r: &mut Registry) {
    r.tool(
        "list_hacs_repositories",
        "List HACS repositories (hacs/repositories/list) — the frontend plugins, integrations and themes HACS manages. Defaults to installed-only, trimmed to the useful fields (id, name, full_name, category, versions, local_path, file_name, domain). Use the returned id with remove_hacs_repository. For a frontend plugin, local_path/file_name tell you which /hacsfiles/… Lovelace resource points at it (see list_lovelace_resources), so you can delete the dangling resource after removing the plugin.",
        shape(vec![
            (
                "installed_only",
                boolean().optional().describe(
                    "Only repositories that are installed. Default true; set false to include the whole known store (large).",
                ),
            ),
            (
                "category",
                string().optional().describe(
                    "Filter by HACS category, e.g. 'integration', 'plugin', 'theme'. Omit for all categories.",
                ),
            ),
        ]),
        |ctx, args| async move {
            let payload = match args.str("category").filter(|c| !c.is_empty()) {
                Some(category) => json!({"categories": [category]}),
                None => json!({}),
            };
            let repos = ctx.ws.command("hacs/repositories/list", payload).await?;
            let filtered: Vec<&Value> = if args.bool("installed_only") == Some(false) {
                array_of(&repos, "filtered", "map")?.iter().collect()
            } else {
                let mut kept = Vec::new();
                for r in array_of(&repos, "repos", "filter")? {
                    if truthy(read(r, "installed")?) {
                        kept.push(r);
                    }
                }
                kept
            };
            let repositories = filtered
                .into_iter()
                .map(summarize)
                .collect::<Result<Vec<_>>>()?;
            Ok(json!({"count": repositories.len(), "repositories": repositories}))
        },
    );

    r.tool(
        "remove_hacs_repository",
        "Uninstall a HACS repository by id (hacs/repository/remove) — deletes its downloaded files from the config (for a plugin, the JS under www/community/…) and unregisters it from HACS. Requires an admin token. When HACS manages resources (storage mode) it also removes the plugin's /hacsfiles/… Lovelace resource for you; verify with list_lovelace_resources and use delete_lovelace_resource only if one is left behind. Get the id from list_hacs_repositories. Removing an installed integration you still reference in YAML will break that config, so confirm nothing uses it first.",
        shape(vec![("repository_id", string().describe("The repository id from list_hacs_repositories (a numeric string, e.g. '172733314')."))]),
        |ctx, args| async move {
            let id = args.req("repository_id");
            ctx.ws
                .command("hacs/repository/remove", json!({"repository": id}))
                .await?;
            Ok(json!({"repository_id": id, "removed": true}))
        },
    );
}
