mod common;

use common::{env, text};
use homeassistant_mcp::tools::templates::register;
use serde_json::json;

#[tokio::test]
async fn render_template_posts_the_template_and_returns_text() {
    let e = env(register).await;
    e.script(vec![text("21.5")]).await;
    let out = e
        .call(
            "render_template",
            json!({"template": "{{ states('sensor.temp') }}"}),
        )
        .await;
    assert_eq!(e.calls().await, vec!["POST /api/template"]);
    assert_eq!(
        e.requests().await[0].body,
        br#"{"template":"{{ states('sensor.temp') }}"}"#
    );
    assert_eq!(out.text, "21.5");
}

#[tokio::test]
async fn render_template_includes_variables_when_provided() {
    let e = env(register).await;
    e.script(vec![text("ok")]).await;
    e.call(
        "render_template",
        json!({"template": "{{ x }}", "variables": {"x": 1}}),
    )
    .await;
    assert_eq!(
        e.requests().await[0].body,
        br#"{"template":"{{ x }}","variables":{"x":1}}"#
    );
}
