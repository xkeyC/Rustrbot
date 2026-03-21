use super::event::EventContext;
use super::tools_command::ToolsCommand;
use super::{cache, command, llm, message_parser};
use crate::bot::command::CommandRegistry;
use crate::config::{AdminConfig, BaseConfig, LlmProviderConfig, PersonaConfig};
use crate::db::DbConnection;
use crate::error::Result;
use crate::llm::{LlmProviderFactory, MemoryManager};
use crate::tools::{McpClientManager, ToolManager, ToolSource};
use runbot::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{info, warn};

pub struct MessageHandler {
    base_config: BaseConfig,
    llm_config: LlmProviderConfig,
    personas: HashMap<String, PersonaConfig>,
    db: DbConnection,
    llm_factory: LlmProviderFactory,
    command_registry: Arc<CommandRegistry>,
    memory_manager: MemoryManager,
    tool_manager: Arc<ToolManager>,
    mcp_manager: McpClientManager,
}

impl MessageHandler {
    pub async fn new(
        base_config: BaseConfig,
        llm_config: LlmProviderConfig,
        personas: HashMap<String, PersonaConfig>,
        db: DbConnection,
        mut command_registry: CommandRegistry,
        config_dir: &std::path::Path,
    ) -> Result<Self> {
        let llm_factory = LlmProviderFactory::new(
            llm_config.clone(),
            base_config.bot.fallback_duration,
            base_config.bot.request_timeout,
        );

        // Initialize tool manager
        let tool_manager = Arc::new(ToolManager::new(config_dir));
        tool_manager.init().await?;

        // Register built-in tools
        Self::register_builtin_tools(&tool_manager).await;

        // Initialize MCP client manager
        let mcp_manager = McpClientManager::new();

        // Initialize MCP clients and register tools
        let mcp_config = tool_manager.get_mcp_config().await;
        if !mcp_config.mcp_servers.is_empty() {
            info!(
                "Initializing {} MCP server connections...",
                mcp_config.mcp_servers.len()
            );

            // Connect to active MCP servers
            match mcp_manager
                .init_all(&tool_manager, &mcp_config.mcp_servers)
                .await
            {
                Ok(_) => {
                    info!("MCP servers initialized successfully");
                }
                Err(e) => {
                    warn!("Failed to initialize some MCP servers: {}", e);
                }
            }
        }

        // Register tools command
        let tools_cmd = ToolsCommand::new(tool_manager.clone(), base_config.admin.clone());
        command_registry.register(Arc::new(tools_cmd));

        // Register help command (needs to be after all commands are registered)
        let help_cmd = super::command::HelpCommand::new(&command_registry);
        command_registry.register(Arc::new(help_cmd));

        Ok(Self {
            base_config,
            llm_config,
            personas,
            db,
            llm_factory,
            command_registry: Arc::new(command_registry),
            memory_manager: MemoryManager::new(4096),
            tool_manager,
            mcp_manager,
        })
    }

    /// Register built-in tools
    async fn register_builtin_tools(tool_manager: &ToolManager) {
        use crate::tools::ToolSchema;

        // Example: get_current_time tool
        let time_tool = ToolSchema::new("get_current_time", "获取当前时间")
            .with_optional_string_param("timezone", "时区，如 Asia/Shanghai");

        if let Err(e) = tool_manager
            .register_tool(time_tool, ToolSource::Builtin)
            .await
        {
            warn!("Failed to register get_current_time tool: {}", e);
        }

        // Example: echo tool for testing
        let echo_tool = ToolSchema::new("echo", "回显消息，用于测试").with_string_param(
            "message",
            "要回显的消息",
            true,
        );

        if let Err(e) = tool_manager
            .register_tool(echo_tool, ToolSource::Builtin)
            .await
        {
            warn!("Failed to register echo tool: {}", e);
        }

        info!("Registered built-in tools");
    }

    pub async fn on_message(&self, bot_ctx: Arc<BotContext>, msg: &Message) -> Result<bool> {
        let event_ctx = EventContext::new(bot_ctx, msg.clone());
        let extracted = message_parser::extract_message_content(msg.self_id, msg);

        cache::cache_message(&self.db, &self.base_config.messages_cache, msg, &extracted);

        let trigger = message_parser::check_trigger(&self.base_config, msg.self_id, msg);

        tracing::info!(
            "check_trigger: triggered={}, self_id={}, group_id={}, raw={:?}",
            trigger.triggered,
            msg.self_id,
            msg.group_id,
            msg.raw_message
        );

        if !trigger.triggered {
            return Ok(false);
        }

        let content = trigger.content.trim();
        tracing::info!("triggered! content={:?}", content);

        if content.is_empty() {
            return Ok(false);
        }

        if command::handle(&self.command_registry, content, &event_ctx).await? {
            return Ok(true);
        }

        let group_chat_context =
            cache::build_group_chat_context(&self.db, &self.base_config.messages_cache, msg);

        // Check if user is admin for tool permissions
        let is_admin =
            AdminConfig::is_admin(&msg.user_id.to_string(), &self.base_config.admin.admin_ids);

        // Get available tools for this user
        let tools = self.tool_manager.get_openai_tools(is_admin).await;

        llm::handle(
            &self.base_config,
            &self.llm_config,
            &self.personas,
            &self.db,
            &self.llm_factory,
            &self.memory_manager,
            &self.tool_manager,
            &self.mcp_manager,
            &event_ctx,
            content,
            extracted.reply_message_id,
            trigger.images,
            group_chat_context,
            tools,
        )
        .await
    }
}

impl AdminConfig {
    pub fn is_admin(user_id: &str, admin_ids: &[String]) -> bool {
        admin_ids.iter().any(|id| id == user_id)
    }
}
