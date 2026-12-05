use homeassistant_mcp::config::Config;
use homeassistant_mcp::hass::rest::HassClient;
use homeassistant_mcp::hass::ws::HassWsClient;
use homeassistant_mcp::registry::Ctx;
use homeassistant_mcp::server::{build_registry, HassServer};
use homeassistant_mcp::toolsets::ToolOptions;
use rmcp::ServiceExt;

#[tokio::main]
async fn main() {
    if std::env::args().nth(1).as_deref() == Some("--tool-table") {
        let ctx = Ctx::new(
            HassClient::new("http://localhost", "unused"),
            HassWsClient::new("ws://localhost", "unused"),
        );
        println!("{}", homeassistant_mcp::toolsets::tool_table(ctx));
        return;
    }
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };
    let options = ToolOptions::from_env();
    for warning in &options.warnings {
        eprintln!("{warning}");
    }

    let ctx = Ctx::new(
        HassClient::new(&config.base_url, &config.token),
        HassWsClient::new(&config.ws_url, &config.token),
    );
    let server = HassServer::new(build_registry(ctx, &options));
    let result = async {
        let running = server.serve(rmcp::transport::stdio()).await?;
        running.waiting().await?;
        Ok::<_, Box<dyn std::error::Error>>(())
    }
    .await;
    if let Err(e) = result {
        eprintln!("Failed to start homeassistant-mcp: {e}");
        std::process::exit(1);
    }
}
