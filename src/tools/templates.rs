use crate::prelude::*;

pub fn register(r: &mut Registry) {
    r.tool(
        "render_template",
        "Render a Home Assistant Jinja2 template against live state and return the result as text (POST /api/template). Use this to develop and debug template sensors, template conditions, and automation templates, e.g. \"{{ states('sensor.temperature') | float > 20 }}\". Read-only: HA renders without side effects.",
        shape(vec![
            (
                "template",
                string().describe("Jinja2 template string, e.g. \"{{ states('sensor.temperature') }}\""),
            ),
            (
                "variables",
                record()
                    .optional()
                    .describe("Optional variables made available to the template"),
            ),
        ]),
        |ctx, args| async move {
            let mut body = Map::new();
            body.insert("template".into(), json!(args.req("template")));
            if let Some(variables) = args.get("variables") {
                body.insert("variables".into(), variables.clone());
            }
            let text = ctx
                .client
                .request_text(Method::POST, "/api/template", Some(&Value::Object(body)))
                .await?;
            Ok(Value::String(text))
        },
    );
}
