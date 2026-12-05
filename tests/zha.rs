mod common;

use common::{env_routed, failure, result, Env};
use homeassistant_mcp::tools::zha::register;
use serde_json::{json, Value};

async fn env(replies: Vec<(&'static str, Result<Value, &'static str>)>) -> Env {
    env_routed(
        register,
        replies
            .into_iter()
            .map(|(ty, reply)| match reply {
                Ok(v) => (ty, result(v)),
                Err(message) => (ty, failure(None, message)),
            })
            .collect(),
    )
    .await
}

fn groupable() -> Value {
    json!([
        {
            "endpoint_id": 11,
            "entities": [null, null],
            "device": {
                "ieee": "00:11:22:33:44:55:66:01",
                "name": "Iris Left",
                "entities": [
                    {"entity_id": "button.iris_left_identify", "name": "Iris Left"},
                    {"entity_id": "light.philips_iris_tv_left", "name": "Iris Left"}
                ]
            }
        },
        {
            "endpoint_id": 11,
            "entities": [null, null],
            "device": {
                "ieee": "00:11:22:33:44:55:66:02",
                "name": "Iris Right",
                "entities": [{"entity_id": "light.philips_iris_tv_right", "name": "Iris Right"}]
            }
        }
    ])
}

#[tokio::test]
async fn list_zha_groups_passes_the_result_through() {
    let e = env(vec![(
        "zha/groups",
        Ok(json!([{"group_id": 1, "name": "Iris TV", "members": []}])),
    )])
    .await;
    let out = e.call("list_zha_groups", json!({})).await;
    assert_eq!(
        e.command("zha/groups"),
        Some(json!({"id": 1, "type": "zha/groups"}))
    );
    assert_eq!(common::parsed(&out)[0]["name"], "Iris TV");
}

#[tokio::test]
async fn list_zha_groupable_summarizes_endpoints_to_ieee_endpoint_and_entities() {
    let e = env(vec![("zha/devices/groupable", Ok(groupable()))]).await;
    let out = e.call("list_zha_groupable", json!({})).await;
    let payload = common::parsed(&out);
    assert_eq!(payload["count"], 2);
    assert_eq!(payload["endpoints"][0]["ieee"], "00:11:22:33:44:55:66:01");
    assert_eq!(payload["endpoints"][0]["endpoint_id"], 11);
    assert!(payload["endpoints"][0]["entities"]
        .as_array()
        .unwrap()
        .contains(&json!("light.philips_iris_tv_left")));
}

#[tokio::test]
async fn list_zha_groupable_names_devices_and_dedupes_entities() {
    let e = env(vec![(
        "zha/devices/groupable",
        Ok(json!([{
            "endpoint_id": 1,
            "entities": [{"entity_id": "light.a"}, null],
            "device": {
                "ieee": "aa",
                "user_given_name": "Given",
                "name": "Name",
                "entities": [{"entity_id": "light.a"}, {"entity_id": "light.b"}, {}]
            }
        }, {
            "endpoint_id": 2,
            "device": {"name": "Only name"}
        }, {"endpoint_id": 3}])),
    )])
    .await;
    let out = e.call("list_zha_groupable", json!({})).await;
    assert_eq!(
        common::parsed(&out)["endpoints"],
        json!([
            {"ieee": "aa", "endpoint_id": 1, "device_name": "Given", "entities": ["light.a", "light.b"]},
            {"ieee": null, "endpoint_id": 2, "device_name": "Only name", "entities": []},
            {"ieee": null, "endpoint_id": 3, "device_name": null, "entities": []}
        ])
    );
}

#[tokio::test]
async fn create_zha_group_resolves_entity_ids_to_ieee_and_endpoint_then_adds_the_group() {
    let e = env(vec![
        ("zha/devices/groupable", Ok(groupable())),
        (
            "zha/group/add",
            Ok(json!({"group_id": 7, "name": "Iris TV", "members": []})),
        ),
    ])
    .await;
    let out = e
        .call(
            "create_zha_group",
            json!({"name": "Iris TV", "members": ["light.philips_iris_tv_left", "light.philips_iris_tv_right"]}),
        )
        .await;
    assert_eq!(e.types(), vec!["zha/devices/groupable", "zha/group/add"]);
    assert_eq!(
        e.command("zha/group/add").unwrap(),
        json!({
            "id": 1,
            "type": "zha/group/add",
            "group_name": "Iris TV",
            "members": [
                {"ieee": "00:11:22:33:44:55:66:01", "endpoint_id": 11},
                {"ieee": "00:11:22:33:44:55:66:02", "endpoint_id": 11}
            ]
        })
    );
    assert_eq!(common::parsed(&out)["group_id"], 7);
}

#[tokio::test]
async fn create_zha_group_accepts_explicit_ieee_and_endpoint_without_a_groupable_lookup() {
    let e = env(vec![(
        "zha/group/add",
        Ok(json!({"group_id": 8, "name": "Manual", "members": []})),
    )])
    .await;
    e.call(
        "create_zha_group",
        json!({"name": "Manual", "members": [{"ieee": "aa:bb", "endpoint_id": 1}]}),
    )
    .await;
    assert_eq!(e.types(), vec!["zha/group/add"]);
    assert_eq!(
        e.command("zha/group/add").unwrap(),
        json!({"id": 1, "type": "zha/group/add", "group_name": "Manual", "members": [{"ieee": "aa:bb", "endpoint_id": 1}]})
    );
}

#[tokio::test]
async fn create_zha_group_omits_members_for_an_empty_group() {
    let e = env(vec![(
        "zha/group/add",
        Ok(json!({"group_id": 9, "name": "Empty", "members": []})),
    )])
    .await;
    e.call("create_zha_group", json!({"name": "Empty"})).await;
    assert_eq!(
        e.command("zha/group/add").unwrap(),
        json!({"id": 1, "type": "zha/group/add", "group_name": "Empty"})
    );
    e.call("create_zha_group", json!({"name": "Empty", "members": []}))
        .await;
    assert_eq!(e.types(), vec!["zha/group/add", "zha/group/add"]);
}

#[tokio::test]
async fn create_zha_group_errors_when_an_entity_id_is_not_groupable() {
    let e = env(vec![("zha/devices/groupable", Ok(groupable()))]).await;
    let out = e
        .call(
            "create_zha_group",
            json!({"name": "Bad", "members": ["switch.licht_keller"]}),
        )
        .await;
    assert!(out.is_error);
    assert!(out.text.contains("not a groupable ZHA entity"));
    assert!(out.text.starts_with("Error: 'switch.licht_keller' is not"));
    assert_eq!(e.types(), vec!["zha/devices/groupable"]);
}

#[tokio::test]
async fn add_zha_group_members_resolves_and_forwards_group_id_and_members() {
    let e = env(vec![
        ("zha/devices/groupable", Ok(groupable())),
        ("zha/group/members/add", Ok(json!({"group_id": 7}))),
    ])
    .await;
    e.call(
        "add_zha_group_members",
        json!({"group_id": 7, "members": ["light.philips_iris_tv_right"]}),
    )
    .await;
    assert_eq!(
        e.command("zha/group/members/add").unwrap(),
        json!({
            "id": 1,
            "type": "zha/group/members/add",
            "group_id": 7,
            "members": [{"ieee": "00:11:22:33:44:55:66:02", "endpoint_id": 11}]
        })
    );
}

#[tokio::test]
async fn remove_zha_group_members_resolves_and_forwards_group_id_and_members() {
    let e = env(vec![
        ("zha/devices/groupable", Ok(groupable())),
        ("zha/group/members/remove", Ok(json!({"group_id": 7}))),
    ])
    .await;
    e.call(
        "remove_zha_group_members",
        json!({"group_id": 7, "members": ["light.philips_iris_tv_left", {"ieee": "aa", "endpoint_id": 2}]}),
    )
    .await;
    assert_eq!(
        e.command("zha/group/members/remove").unwrap(),
        json!({
            "id": 1,
            "type": "zha/group/members/remove",
            "group_id": 7,
            "members": [
                {"ieee": "00:11:22:33:44:55:66:01", "endpoint_id": 11},
                {"ieee": "aa", "endpoint_id": 2}
            ]
        })
    );
}

#[tokio::test]
async fn remove_zha_group_forwards_group_ids() {
    let e = env(vec![("zha/group/remove", Ok(json!([])))]).await;
    e.call("remove_zha_group", json!({"group_ids": [7]})).await;
    assert_eq!(
        e.command("zha/group/remove").unwrap(),
        json!({"id": 1, "type": "zha/group/remove", "group_ids": [7]})
    );
}

#[tokio::test]
async fn returns_an_error_when_the_websocket_command_rejects() {
    let e = env(vec![("zha/groups", Err("zha not loaded"))]).await;
    let out = e.call("list_zha_groups", json!({})).await;
    assert!(out.is_error);
    assert!(out.text.contains("zha not loaded"));
}

#[tokio::test]
async fn groupable_lookups_report_odd_payloads_like_the_original() {
    let e = env(vec![("zha/devices/groupable", Ok(json!({"a": 1})))]).await;
    let out = e
        .call(
            "create_zha_group",
            json!({"name": "x", "members": ["light.a"]}),
        )
        .await;
    assert_eq!(out.text, "TypeError: groupable.find is not a function");

    let e = env(vec![(
        "zha/devices/groupable",
        Ok(json!([{"entities": 5}])),
    )])
    .await;
    let out = e
        .call(
            "create_zha_group",
            json!({"name": "x", "members": ["light.a"]}),
        )
        .await;
    assert_eq!(out.text, "TypeError: ep.entities?.some is not a function");

    let e = env(vec![("zha/devices/groupable", Ok(json!([null])))]).await;
    let out = e.call("list_zha_groupable", json!({})).await;
    assert_eq!(
        out.text,
        "TypeError: Cannot read properties of null (reading 'device')"
    );
}
