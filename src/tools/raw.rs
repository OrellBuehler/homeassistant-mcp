use crate::prelude::*;

pub const INVALID_RESULT: &str = "MCP error -32602: Invalid tools/call result: [\n  {\n    \"code\": \"invalid_union\",\n    \"errors\": [\n      [\n        {\n          \"expected\": \"string\",\n          \"code\": \"invalid_type\",\n          \"path\": [\n            \"text\"\n          ],\n          \"message\": \"Invalid input: expected string, received undefined\"\n        }\n      ],\n      [\n        {\n          \"code\": \"invalid_value\",\n          \"values\": [\n            \"image\"\n          ],\n          \"path\": [\n            \"type\"\n          ],\n          \"message\": \"Invalid input: expected \\\"image\\\"\"\n        },\n        {\n          \"expected\": \"string\",\n          \"code\": \"invalid_type\",\n          \"path\": [\n            \"data\"\n          ],\n          \"message\": \"Invalid input: expected string, received undefined\"\n        },\n        {\n          \"expected\": \"string\",\n          \"code\": \"invalid_type\",\n          \"path\": [\n            \"mimeType\"\n          ],\n          \"message\": \"Invalid input: expected string, received undefined\"\n        }\n      ],\n      [\n        {\n          \"code\": \"invalid_value\",\n          \"values\": [\n            \"audio\"\n          ],\n          \"path\": [\n            \"type\"\n          ],\n          \"message\": \"Invalid input: expected \\\"audio\\\"\"\n        },\n        {\n          \"expected\": \"string\",\n          \"code\": \"invalid_type\",\n          \"path\": [\n            \"data\"\n          ],\n          \"message\": \"Invalid input: expected string, received undefined\"\n        },\n        {\n          \"expected\": \"string\",\n          \"code\": \"invalid_type\",\n          \"path\": [\n            \"mimeType\"\n          ],\n          \"message\": \"Invalid input: expected string, received undefined\"\n        }\n      ],\n      [\n        {\n          \"expected\": \"string\",\n          \"code\": \"invalid_type\",\n          \"path\": [\n            \"name\"\n          ],\n          \"message\": \"Invalid input: expected string, received undefined\"\n        },\n        {\n          \"expected\": \"string\",\n          \"code\": \"invalid_type\",\n          \"path\": [\n            \"uri\"\n          ],\n          \"message\": \"Invalid input: expected string, received undefined\"\n        },\n        {\n          \"code\": \"invalid_value\",\n          \"values\": [\n            \"resource_link\"\n          ],\n          \"path\": [\n            \"type\"\n          ],\n          \"message\": \"Invalid input: expected \\\"resource_link\\\"\"\n        }\n      ],\n      [\n        {\n          \"code\": \"invalid_value\",\n          \"values\": [\n            \"resource\"\n          ],\n          \"path\": [\n            \"type\"\n          ],\n          \"message\": \"Invalid input: expected \\\"resource\\\"\"\n        },\n        {\n          \"code\": \"invalid_union\",\n          \"errors\": [\n            [\n              {\n                \"expected\": \"object\",\n                \"code\": \"invalid_type\",\n                \"path\": [],\n                \"message\": \"Invalid input: expected object, received undefined\"\n              }\n            ],\n            [\n              {\n                \"expected\": \"object\",\n                \"code\": \"invalid_type\",\n                \"path\": [],\n                \"message\": \"Invalid input: expected object, received undefined\"\n              }\n            ]\n          ],\n          \"path\": [\n            \"resource\"\n          ],\n          \"message\": \"Invalid input\"\n        }\n      ]\n    ],\n    \"path\": [\n      \"content\",\n      0\n    ],\n    \"message\": \"Invalid input\"\n  }\n]";

pub fn register(r: &mut Registry) {
    r.tool(
        "ws_command",
        "Send any single WebSocket API command to Home Assistant and return its result — an escape hatch for commands without a dedicated tool, including those of custom integrations (e.g. 'zwave_js/network_status', 'matter/commission'). Unrestricted: it can change or delete anything the token is allowed to, so prefer a dedicated tool when one exists. Only request/response commands work; subscription commands that deliver data through later events return just their acknowledgement.",
        shape(vec![
            (
                "type",
                string().describe("Command type, e.g. 'config/floor_registry/list'"),
            ),
            (
                "payload",
                record()
                    .optional()
                    .describe("Command parameters, without 'id' and 'type'"),
            ),
        ]),
        |ctx, args| async move {
            let payload = args.get("payload").cloned().unwrap_or_else(|| json!({}));
            match ctx.ws.command_opt(args.req("type"), payload).await? {
                Some(v) => Ok(v),
                None => Err(Error::named("InvalidToolResult", INVALID_RESULT)),
            }
        },
    );

    r.tool(
        "rest_request",
        "Send any request to the Home Assistant REST API and return the response (JSON, or text for non-JSON responses) — an escape hatch for routes without a dedicated tool. The path must start with '/api/'. Unrestricted: POST and DELETE can change anything the token is allowed to, so prefer a dedicated tool when one exists.",
        shape(vec![
            (
                "method",
                string_enum(&["GET", "POST", "PUT", "DELETE"])
                    .optional()
                    .describe("HTTP method (default GET)"),
            ),
            (
                "path",
                string().describe(
                    "Path including any query string, e.g. '/api/calendars' or '/api/states/sun.sun'",
                ),
            ),
            (
                "body",
                unknown().optional().describe("JSON body for POST/PUT"),
            ),
        ]),
        |ctx, args| async move {
            let path = args.req("path");
            if !path.starts_with("/api/") || path.split(['/', '?', '#']).any(|s| s == "..") {
                return Err(Error::new(format!(
                    "path must start with '/api/' and must not contain '..' (got '{path}')"
                )));
            }
            let method = args.str("method").unwrap_or("GET");
            let body = args.get("body");
            if body.is_some() && method == "GET" {
                return Err(Error::named(
                    "TypeError",
                    "Request with GET/HEAD method cannot have body.",
                ));
            }
            let method = Method::from_bytes(method.as_bytes()).unwrap_or(Method::GET);
            ctx.client.request(method, path, body).await
        },
    );
}
