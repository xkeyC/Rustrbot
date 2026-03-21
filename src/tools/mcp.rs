use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use rmcp::{
    ClientHandler, ServiceExt,
    model::{
        CallToolRequestParams, ClientCapabilities, ClientInfo, CreateMessageRequestParams,
        CreateMessageResult, ErrorData, Implementation, ProgressNotificationParam, Role,
        SamplingMessage,
    },
    service::{NotificationContext, RequestContext, RoleClient, RunningService},
    transport::{
        StreamableHttpClientTransport, TokioChildProcess,
        streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use serde_json::json;
use tokio::process::Command;
use tokio::sync::RwLock;
use tracing::{error, info, warn};

use super::manager::ToolManager;
use super::schema::{McpServerConfig, ToolSchema, ToolSource};

/// MCP tool wrapper
#[derive(Debug, Clone)]
pub struct McpToolInfo {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
    pub server_name: String,
}

impl McpToolInfo {
    /// Convert to ToolSchema
    pub fn to_schema(&self) -> ToolSchema {
        let params = if let Some(props) = self.parameters.get("properties") {
            let properties: HashMap<String, super::schema::ToolParameter> =
                serde_json::from_value(props.clone()).unwrap_or_default();
            let required = self
                .parameters
                .get("required")
                .and_then(|r| serde_json::from_value(r.clone()).ok());
            super::schema::ToolParameters {
                schema_type: "object".to_string(),
                properties,
                required,
            }
        } else {
            super::schema::ToolParameters {
                schema_type: "object".to_string(),
                properties: HashMap::new(),
                required: None,
            }
        };

        ToolSchema {
            name: self.name.clone(),
            description: self.description.clone(),
            parameters: params,
        }
    }
}

/// Type alias for the running MCP client service (simple mode, no custom handler)
type McpClientService = RunningService<RoleClient, ()>;

/// Custom client handler that tracks progress notifications from servers
#[derive(Clone, Default)]
pub struct RustrbotClientHandler {
    progress_callbacks: Arc<RwLock<HashMap<String, Arc<dyn Fn(f64, f64, Option<String>) + Send + Sync>>>>,
}

impl std::fmt::Debug for RustrbotClientHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RustrbotClientHandler").finish()
    }
}

impl RustrbotClientHandler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a callback for progress updates on a specific token
    pub async fn on_progress_update(
        &self,
        token: String,
        callback: Arc<dyn Fn(f64, f64, Option<String>) + Send + Sync>,
    ) {
        let mut callbacks = self.progress_callbacks.write().await;
        callbacks.insert(token, callback);
    }
}

impl ClientHandler for RustrbotClientHandler {
    async fn create_message(
        &self,
        params: CreateMessageRequestParams,
        _context: RequestContext<RoleClient>,
    ) -> Result<CreateMessageResult, ErrorData> {
        tracing::info!("Received sampling request: {:?}", params);
        // Return a mock response - override this for real LLM integration
        Ok(CreateMessageResult {
            model: "rustrbot".to_string(),
            stop_reason: Some(CreateMessageResult::STOP_REASON_END_TURN.to_string()),
            message: SamplingMessage {
                role: Role::Assistant,
                content: rmcp::model::SamplingContent::Single(
                    rmcp::model::SamplingMessageContent::text("Sampling not configured"),
                ),
                meta: None,
            },
        })
    }

    async fn on_progress(
        &self,
        params: ProgressNotificationParam,
        _context: NotificationContext<RoleClient>,
    ) {
        let token_str = params.progress_token.0.to_string();
        let progress = params.progress;
        let total = params.total.unwrap_or(0.0);
        let message = params.message.clone();

        tracing::info!(
            "Progress [{}]: {}/{} - {}",
            token_str,
            progress,
            total,
            message.as_deref().unwrap_or("")
        );

        let callbacks = self.progress_callbacks.read().await;
        if let Some(callback) = callbacks.get(&token_str) {
            callback(progress, total, message);
        }
    }

    fn get_info(&self) -> ClientInfo {
        ClientInfo {
            meta: None,
            protocol_version: rmcp::model::ProtocolVersion::default(),
            capabilities: ClientCapabilities::default(),
            client_info: Implementation {
                name: "rustrbot".to_string(),
                title: None,
                version: env!("CARGO_PKG_VERSION").to_string(),
                description: None,
                icons: None,
                website_url: None,
            },
        }
    }
}

/// MCP client using rmcp
pub struct McpClient {
    client: Arc<RwLock<Option<McpClientService>>>,
    server_name: String,
    tools: Vec<McpToolInfo>,
}

/// On Windows, shell commands like npx/npm/uvx need to be invoked via cmd /C
/// because they are .cmd/.bat files that Command::new() can't resolve directly.
fn build_command(command: &str, args: &[String]) -> Command {
    #[cfg(windows)]
    {
        // Commands that are typically .cmd/.bat wrappers on Windows
        const SHELL_COMMANDS: &[&str] = &[
            "npx", "npm", "node", "uvx", "uv", "pip", "pip3",
            "python", "python3", "cargo", "pnpm", "yarn",
        ];

        let base = command
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(command)
            .to_lowercase();
        let stem = base.trim_end_matches(".cmd").trim_end_matches(".exe").trim_end_matches(".bat");

        if SHELL_COMMANDS.contains(&stem) {
            let mut cmd = Command::new("cmd");
            cmd.arg("/C").arg(command);
            for arg in args {
                cmd.arg(arg);
            }
            return cmd;
        }
    }

    let mut cmd = Command::new(command);
    for arg in args {
        cmd.arg(arg);
    }
    cmd
}

impl McpClient {
    pub fn new(server_name: &str) -> Self {
        Self {
            client: Arc::new(RwLock::new(None)),
            server_name: server_name.to_string(),
            tools: Vec::new(),
        }
    }

    /// Connect to MCP server via stdio
    pub async fn connect_stdio(
        &mut self,
        command: &str,
        args: &[String],
        env: Option<&HashMap<String, String>>,
    ) -> Result<()> {
        let mut cmd = build_command(command, args);

        if let Some(env_vars) = env {
            for (key, value) in env_vars {
                cmd.env(key, value);
            }
        }

        let transport = TokioChildProcess::new(cmd)
            .map_err(|e| anyhow::anyhow!("Failed to create stdio transport: {:?}", e))?;

        let client = ()
            .serve(transport)
            .await
            .inspect_err(|e| {
                error!("Failed to connect to MCP server {}: {:?}", self.server_name, e);
            })?;

        info!("Connected to MCP server (stdio): {}", self.server_name);

        self.fetch_tools(&client).await?;

        let mut client_guard = self.client.write().await;
        *client_guard = Some(client);

        Ok(())
    }

    /// Connect to MCP server via HTTP (Streamable HTTP / SSE)
    pub async fn connect_http(&mut self, url: &str, headers: Option<&HashMap<String, String>>) -> Result<()> {
        let mut config = StreamableHttpClientTransportConfig::with_uri(url);

        if let Some(headers) = headers {
            for (key, value) in headers {
                let key_lower = key.to_lowercase();
                if key_lower == "authorization" {
                    // Strip "Bearer " prefix if present, auth_header adds it automatically
                    let token = value
                        .strip_prefix("Bearer ")
                        .or_else(|| value.strip_prefix("bearer "))
                        .unwrap_or(value);
                    config = config.auth_header(token);
                    tracing::info!("{}: auth header configured", self.server_name);
                } else {
                    tracing::warn!(
                        "{}: unsupported header '{}' - only Authorization is supported",
                        self.server_name, key
                    );
                }
            }
        }

        let transport = StreamableHttpClientTransport::from_config(config);

        let client = ()
            .serve(transport)
            .await
            .inspect_err(|e| {
                error!("Failed to connect to MCP server {} via HTTP: {:?}", self.server_name, e);
            })?;

        let server_info = client.peer_info();
        info!(
            "Connected to MCP server (http): {} - peer: {:?}",
            self.server_name,
            server_info.map(|i| &i.server_info.name)
        );

        self.fetch_tools(&client).await?;

        let mut client_guard = self.client.write().await;
        *client_guard = Some(client);

        Ok(())
    }

    /// Fetch available tools from the server
    async fn fetch_tools(&mut self, client: &McpClientService) -> Result<()> {
        let tools = client
            .list_all_tools()
            .await
            .context("Failed to list tools")?;

        self.tools = tools
            .into_iter()
            .map(|tool| {
                let input_schema = serde_json::to_value(&tool.input_schema)
                    .unwrap_or(json!({"type": "object", "properties": {}}));
                McpToolInfo {
                    name: tool.name.to_string(),
                    description: tool.description.unwrap_or_default().to_string(),
                    parameters: input_schema,
                    server_name: self.server_name.clone(),
                }
            })
            .collect();

        info!(
            "Fetched {} tools from {}",
            self.tools.len(),
            self.server_name
        );

        Ok(())
    }

    /// Call a tool on the MCP server
    pub async fn call_tool(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<String> {
        let client_guard = self.client.read().await;
        let client = client_guard
            .as_ref()
            .context("MCP client not connected")?;

        let args_map = arguments
            .as_object()
            .cloned()
            .unwrap_or_default();

        let call_request = CallToolRequestParams {
            meta: None,
            name: tool_name.to_string().into(),
            arguments: Some(args_map),
            task: None,
        };

        let result = client
            .call_tool(call_request)
            .await
            .inspect_err(|e| {
                warn!(
                    "Tool call failed on {}: {} - {:?}",
                    self.server_name, tool_name, e
                );
            })?;

        let mut response_text = String::new();
        for content in result.content {
            if let Some(text_content) = content.as_text() {
                if !response_text.is_empty() {
                    response_text.push('\n');
                }
                response_text.push_str(&text_content.text);
            } else if let Some(image_content) = content.as_image() {
                if !response_text.is_empty() {
                    response_text.push('\n');
                }
                response_text.push_str(&format!(
                    "[image: {} bytes, {}]",
                    image_content.data.len(),
                    image_content.mime_type
                ));
            } else {
                let content_json = serde_json::to_string(&content)
                    .unwrap_or_else(|_| format!("{:?}", content));
                if !response_text.is_empty() {
                    response_text.push('\n');
                }
                response_text.push_str(&format!("[non-text content]: {}", content_json));
            }
        }

        if response_text.is_empty() {
            response_text = "Tool executed successfully, no output".to_string();
        }

        Ok(response_text)
    }

    /// Get the server's peer info
    pub async fn get_peer_info(&self) -> Option<rmcp::model::ServerInfo> {
        let client_guard = self.client.read().await;
        client_guard.as_ref().and_then(|c| c.peer_info().cloned())
    }

    pub fn get_tools(&self) -> &[McpToolInfo] {
        &self.tools
    }

    pub async fn is_connected(&self) -> bool {
        let client_guard = self.client.read().await;
        client_guard.is_some()
    }

    pub async fn disconnect(&self) -> Result<()> {
        let mut client_guard = self.client.write().await;
        if let Some(client) = client_guard.take() {
            client.cancel().await?;
            info!("Disconnected from MCP server: {}", self.server_name);
        }
        Ok(())
    }
}

/// MCP client manager
pub struct McpClientManager {
    clients: Arc<RwLock<HashMap<String, McpClient>>>,
}

impl McpClientManager {
    pub fn new() -> Self {
        Self {
            clients: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Initialize all MCP connections from config
    pub async fn init_all(
        &self,
        tool_manager: &ToolManager,
        servers: &HashMap<String, McpServerConfig>,
    ) -> Result<()> {
        for (name, config) in servers {
            if !config.active {
                info!("Skipping inactive MCP server: {}", name);
                continue;
            }

            match self.connect(name, config).await {
                Ok(_) => {
                    info!("Connected to MCP server: {}", name);

                    let clients = self.clients.read().await;
                    if let Some(client) = clients.get(name) {
                        let source = ToolSource::Mcp(name.clone());
                        for tool in client.get_tools() {
                            let schema = tool.to_schema();
                            if let Err(e) = tool_manager.register_tool(schema, source.clone()).await {
                                warn!(
                                    "Failed to register MCP tool {} from {}: {}",
                                    tool.name, name, e
                                );
                            }
                        }
                    }
                }
                Err(e) => {
                    error!("Failed to connect to MCP server {}: {}", name, e);
                }
            }
        }

        Ok(())
    }

    /// Connect to a specific MCP server
    pub async fn connect(&self, name: &str, config: &McpServerConfig) -> Result<()> {
        let mut client = McpClient::new(name);
        let transport = config.get_transport();

        match transport.as_str() {
            "stdio" => {
                let command = config
                    .command
                    .as_ref()
                    .context("stdio transport requires 'command' field")?;
                let args = config.args.clone().unwrap_or_default();
                client
                    .connect_stdio(command, &args, config.env.as_ref())
                    .await?;
            }
            "sse" | "http" | "streamable_http" => {
                let url = config
                    .url
                    .as_ref()
                    .context(format!("{} transport requires 'url' field", transport))?;
                client.connect_http(url, config.headers.as_ref()).await?;
            }
            _ => {
                anyhow::bail!(
                    "Unsupported transport type: {}. Supported: stdio, sse, http, streamable_http",
                    transport
                );
            }
        }

        let mut clients = self.clients.write().await;
        clients.insert(name.to_string(), client);

        Ok(())
    }

    /// Call a tool on a specific MCP server
    pub async fn call_tool(
        &self,
        server_name: &str,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<String> {
        let clients = self.clients.read().await;
        let client = clients
            .get(server_name)
            .context(format!("MCP server not found: {}", server_name))?;

        client.call_tool(tool_name, arguments).await
    }

    /// Get peer info from a specific server
    pub async fn get_peer_info(&self, server_name: &str) -> Option<rmcp::model::ServerInfo> {
        let clients = self.clients.read().await;
        if let Some(client) = clients.get(server_name) {
            client.get_peer_info().await
        } else {
            None
        }
    }

    pub async fn disconnect(&self, name: &str) -> Result<bool> {
        let mut clients = self.clients.write().await;
        if let Some(client) = clients.remove(name) {
            client.disconnect().await?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub async fn disconnect_all(&self) {
        let mut clients = self.clients.write().await;
        for (name, client) in clients.drain() {
            if let Err(e) = client.disconnect().await {
                warn!("Error disconnecting from MCP server {}: {}", name, e);
            }
        }
    }

    pub async fn list_connections(&self) -> Vec<(String, bool, usize)> {
        let clients = self.clients.read().await;
        let mut result = Vec::new();
        for (name, client) in clients.iter() {
            result.push((
                name.clone(),
                client.is_connected().await,
                client.get_tools().len(),
            ));
        }
        result
    }

    pub async fn is_connected(&self, name: &str) -> bool {
        let clients = self.clients.read().await;
        if let Some(client) = clients.get(name) {
            client.is_connected().await
        } else {
            false
        }
    }
}

impl Default for McpClientManager {
    fn default() -> Self {
        Self::new()
    }
}
