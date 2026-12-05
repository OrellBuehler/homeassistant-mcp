use crate::registry::{Ctx, Registry};
use crate::toolsets::{gate_of, register_toolsets, ToolOptions};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, ServerHandler};
use std::sync::Arc;

pub fn build_registry(ctx: Ctx, options: &ToolOptions) -> Registry {
    let mut r = Registry::gated(ctx, gate_of(options));
    register_toolsets(&mut r, options);
    r
}

#[derive(Clone)]
pub struct HassServer {
    registry: Arc<Registry>,
    tools: Arc<Vec<Tool>>,
}

impl HassServer {
    pub fn new(registry: Registry) -> Self {
        let tools = registry
            .entries()
            .iter()
            .map(|e| Tool::new(e.name, e.description.clone(), e.schema.input_schema()))
            .collect();
        Self {
            registry: Arc::new(registry),
            tools: Arc::new(tools),
        }
    }
}

impl ServerHandler for HassServer {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_tool_list_changed()
                .build(),
        )
        .with_server_info(Implementation::new(
            "homeassistant-mcp",
            env!("CARGO_PKG_VERSION"),
        ))
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.tools.as_ref().clone()))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.tools.iter().find(|t| t.name == name).cloned()
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let outcome = self.registry.call(&request.name, request.arguments).await;
        if outcome.protocol {
            return Err(ErrorData::invalid_params(outcome.text, None));
        }
        let mut result = CallToolResult::default();
        result.content = vec![ContentBlock::text(outcome.text)];
        if outcome.is_error {
            result.is_error = Some(true);
        }
        Ok(result.into())
    }
}
