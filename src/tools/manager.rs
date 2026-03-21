use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result};
use tokio::sync::RwLock;
use tracing::info;

use super::schema::{McpConfig, McpServerConfig, ToolSchema, ToolSettings, ToolSource};

/// Tool with its runtime state
pub struct RegisteredTool {
    /// Tool schema for function calling
    pub schema: ToolSchema,
    /// Tool source for group membership
    pub source: ToolSource,
    /// Whether the tool is currently active
    pub active: bool,
    /// Whether the tool requires admin permission
    pub admin_only: bool,
}

/// Tool manager that handles registration, settings, and MCP connections
pub struct ToolManager {
    /// Registered tools in memory
    tools: Arc<RwLock<HashMap<String, RegisteredTool>>>,
    /// Path to mcp.json
    mcp_config_path: PathBuf,
    /// Path to settings.toml
    settings_path: PathBuf,
    /// Current MCP configuration
    mcp_config: Arc<RwLock<McpConfig>>,
    /// Current tool settings
    settings: Arc<RwLock<ToolSettings>>,
}

impl ToolManager {
    /// Create a new tool manager
    pub fn new(config_dir: &Path) -> Self {
        let tools_dir = config_dir.join("tools");

        Self {
            tools: Arc::new(RwLock::new(HashMap::new())),
            mcp_config_path: tools_dir.join("mcp.json"),
            settings_path: tools_dir.join("settings.toml"),
            mcp_config: Arc::new(RwLock::new(McpConfig::default())),
            settings: Arc::new(RwLock::new(ToolSettings::default())),
        }
    }

    /// Initialize the tool manager by loading configuration
    pub async fn init(&self) -> Result<()> {
        // Ensure tools config directory exists
        if let Some(parent) = self.mcp_config_path.parent() {
            if !parent.exists() {
                std::fs::create_dir_all(parent)
                    .context("Failed to create tools config directory")?;
                info!("Created tools config directory: {:?}", parent);
            }
        }

        // Load or create MCP config
        if self.mcp_config_path.exists() {
            self.load_mcp_config().await?;
        } else {
            self.save_mcp_config().await?;
            info!("Created default MCP config: {:?}", self.mcp_config_path);
        }

        // Load or create settings
        if self.settings_path.exists() {
            self.load_settings().await?;
        } else {
            self.save_settings().await?;
            info!("Created default settings: {:?}", self.settings_path);
        }

        Ok(())
    }

    // =========================================================
    // MCP Configuration (mcp.json)
    // =========================================================

    /// Load MCP configuration from file
    async fn load_mcp_config(&self) -> Result<()> {
        let content = std::fs::read_to_string(&self.mcp_config_path)
            .context("Failed to read MCP config file")?;

        let config: McpConfig =
            serde_json::from_str(&content).context("Failed to parse MCP config")?;

        let mut cfg = self.mcp_config.write().await;
        *cfg = config;

        info!("Loaded MCP config from: {:?}", self.mcp_config_path);
        Ok(())
    }

    /// Save MCP configuration to file
    async fn save_mcp_config(&self) -> Result<()> {
        let config = self.mcp_config.read().await;
        let content =
            serde_json::to_string_pretty(&*config).context("Failed to serialize MCP config")?;

        std::fs::write(&self.mcp_config_path, content)
            .context("Failed to write MCP config file")?;

        Ok(())
    }

    /// Get MCP configuration
    pub async fn get_mcp_config(&self) -> McpConfig {
        let config = self.mcp_config.read().await;
        config.clone()
    }

    /// Update MCP server configuration
    pub async fn set_mcp_server(&self, name: &str, server_config: McpServerConfig) -> Result<()> {
        let mut config = self.mcp_config.write().await;
        config.mcp_servers.insert(name.to_string(), server_config);
        drop(config);

        self.save_mcp_config().await?;
        info!("Updated MCP server config: {}", name);
        Ok(())
    }

    /// Remove MCP server configuration
    pub async fn remove_mcp_server(&self, name: &str) -> Result<bool> {
        let mut config = self.mcp_config.write().await;
        let removed = config.mcp_servers.remove(name).is_some();
        drop(config);

        if removed {
            self.save_mcp_config().await?;
            info!("Removed MCP server config: {}", name);
        }

        Ok(removed)
    }

    // =========================================================
    // Tool Settings (settings.toml)
    // =========================================================

    /// Load settings from file
    async fn load_settings(&self) -> Result<()> {
        let content = std::fs::read_to_string(&self.settings_path)
            .context("Failed to read settings file")?;

        let settings: ToolSettings =
            toml::from_str(&content).context("Failed to parse settings")?;

        let mut cfg = self.settings.write().await;
        *cfg = settings;

        info!("Loaded tool settings from: {:?}", self.settings_path);
        Ok(())
    }

    /// Save settings to file, preserving comments from existing file
    async fn save_settings(&self) -> Result<()> {
        let settings = self.settings.read().await;
        let new_content =
            toml::to_string_pretty(&*settings).context("Failed to serialize settings")?;

        // If existing file has comments, merge while preserving them
        if let Ok(existing) = std::fs::read_to_string(&self.settings_path) {
            if existing.contains('#') || existing.contains('[') {
                let mut new_doc: toml_edit::DocumentMut = new_content
                    .parse()
                    .context("Failed to parse new settings")?;
                let old_doc: toml_edit::DocumentMut = existing
                    .parse()
                    .context("Failed to parse existing settings")?;

                // Restore decorated sections ([mcp.*], [tools.*]) from original
                // to preserve their comments and formatting
                for (key, old_val) in old_doc.iter() {
                    if key.starts_with("mcp.") || key.starts_with("tools.") {
                        new_doc[key] = old_val.clone();
                    }
                }

                std::fs::write(&self.settings_path, new_doc.to_string())
                    .context("Failed to write settings file")?;
                return Ok(());
            }
        }

        std::fs::write(&self.settings_path, new_content)
            .context("Failed to write settings file")?;
        Ok(())
    }

    /// Reload all configuration from files
    pub async fn reload(&self) -> Result<()> {
        self.load_mcp_config().await?;
        self.load_settings().await?;

        // Update tool states from settings
        let settings = self.settings.read().await;
        let mut tools = self.tools.write().await;

        for (name, tool) in tools.iter_mut() {
            let (active, admin_only) =
                settings.get_effective_settings(name, &tool.source);
            tool.active = active;
            tool.admin_only = admin_only;
        }

        info!("Reloaded all tools configuration");
        Ok(())
    }

    // =========================================================
    // Tool Registration and Management
    // =========================================================

    /// Register a tool
    pub async fn register_tool(&self, schema: ToolSchema, source: ToolSource) -> Result<()> {
        let name = schema.name.clone();

        // Get effective settings
        let (active, admin_only) = {
            let settings = self.settings.read().await;
            settings.get_effective_settings(&name, &source)
        };

        let tool = RegisteredTool {
            schema,
            source: source.clone(),
            active,
            admin_only,
        };

        let mut tools = self.tools.write().await;
        tools.insert(name.clone(), tool);

        info!("Registered tool: {} (source: {})", name, source);
        Ok(())
    }

    /// Unregister a tool
    pub async fn unregister_tool(&self, name: &str) -> Result<bool> {
        let mut tools = self.tools.write().await;
        if tools.remove(name).is_some() {
            info!("Unregistered tool: {}", name);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Get a tool by name (only if active)
    pub async fn get_tool(&self, name: &str) -> Option<ToolSchema> {
        let tools = self.tools.read().await;
        tools
            .get(name)
            .filter(|t| t.active)
            .map(|t| t.schema.clone())
    }

    /// Get all active tools for a user (respecting admin_only settings)
    pub async fn get_active_tools(&self, is_admin: bool) -> Vec<ToolSchema> {
        let tools = self.tools.read().await;
        tools
            .values()
            .filter(|t| t.active && (is_admin || !t.admin_only))
            .map(|t| t.schema.clone())
            .collect()
    }

    /// Get tools in OpenAI format for function calling
    pub async fn get_openai_tools(&self, is_admin: bool) -> Vec<serde_json::Value> {
        self.get_active_tools(is_admin)
            .await
            .iter()
            .map(|t| t.to_openai_format())
            .collect()
    }

    /// Enable a tool
    pub async fn enable_tool(&self, name: &str) -> Result<bool> {
        let mut tools = self.tools.write().await;
        if let Some(tool) = tools.get_mut(name) {
            tool.active = true;

            // Update settings
            let mut settings = self.settings.write().await;
            let setting = settings
                .tool_settings
                .entry(name.to_string())
                .or_default();
            setting.enabled = Some(true);
            drop(settings);

            self.save_settings().await?;
            info!("Enabled tool: {}", name);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Disable a tool
    pub async fn disable_tool(&self, name: &str) -> Result<bool> {
        let mut tools = self.tools.write().await;
        if let Some(tool) = tools.get_mut(name) {
            tool.active = false;

            // Update settings
            let mut settings = self.settings.write().await;
            let setting = settings
                .tool_settings
                .entry(name.to_string())
                .or_default();
            setting.enabled = Some(false);
            drop(settings);

            self.save_settings().await?;
            info!("Disabled tool: {}", name);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Set tool as admin-only
    pub async fn set_admin_only(&self, name: &str, admin_only: bool) -> Result<bool> {
        let mut tools = self.tools.write().await;
        if let Some(tool) = tools.get_mut(name) {
            tool.admin_only = admin_only;

            // Update settings
            let mut settings = self.settings.write().await;
            let setting = settings
                .tool_settings
                .entry(name.to_string())
                .or_default();
            setting.admin_only = Some(admin_only);
            drop(settings);

            self.save_settings().await?;
            info!("Set tool {} admin_only: {}", name, admin_only);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// List all tools with their status
    pub async fn list_tools(&self) -> Vec<ToolInfo> {
        let tools = self.tools.read().await;
        tools
            .iter()
            .map(|(name, tool)| ToolInfo {
                name: name.clone(),
                source: tool.source.to_string(),
                active: tool.active,
                admin_only: tool.admin_only,
            })
            .collect()
    }

    /// List tools grouped by source
    pub async fn list_tools_grouped(&self) -> HashMap<String, Vec<ToolInfo>> {
        let tools = self.tools.read().await;
        let mut grouped: HashMap<String, Vec<ToolInfo>> = HashMap::new();

        for (name, tool) in tools.iter() {
            let group = tool.source.to_string();
            grouped
                .entry(group)
                .or_default()
                .push(ToolInfo {
                    name: name.clone(),
                    source: tool.source.to_string(),
                    active: tool.active,
                    admin_only: tool.admin_only,
                });
        }

        grouped
    }

    /// Check if a user is admin
    pub fn is_admin(user_id: &str, admin_ids: &[String]) -> bool {
        admin_ids.iter().any(|id| id == user_id)
    }

    /// Enable/disable a group of tools
    pub async fn set_group_enabled(&self, group: &str, enabled: bool) -> Result<usize> {
        let source = ToolSource::from_str(group);
        let mut tools = self.tools.write().await;
        let mut count = 0;

        for tool in tools.values_mut() {
            if std::mem::discriminant(&tool.source) == std::mem::discriminant(&source) {
                // Check if sources match
                let matches = match (&tool.source, &source) {
                    (ToolSource::Mcp(a), ToolSource::Mcp(b)) => a == b,
                    (ToolSource::Builtin, ToolSource::Builtin) => true,
                    (ToolSource::Plugin(a), ToolSource::Plugin(b)) => a == b,
                    _ => false,
                };
                if matches {
                    tool.active = enabled;
                    count += 1;
                }
            }
        }

        drop(tools);

        // Update settings
        let mut settings = self.settings.write().await;
        match &source {
            ToolSource::Mcp(name) => {
                let group_settings = settings.mcp_groups.entry(name.clone()).or_default();
                group_settings.enabled = Some(enabled);
            }
            ToolSource::Builtin => {
                settings.builtin.enabled = Some(enabled);
            }
            ToolSource::Plugin(_) => {}
        }
        drop(settings);

        self.save_settings().await?;
        info!("Set group {} enabled: {} ({} tools)", group, enabled, count);
        Ok(count)
    }

    /// Set group admin-only
    pub async fn set_group_admin_only(&self, group: &str, admin_only: bool) -> Result<usize> {
        let source = ToolSource::from_str(group);
        let mut tools = self.tools.write().await;
        let mut count = 0;

        for tool in tools.values_mut() {
            let matches = match (&tool.source, &source) {
                (ToolSource::Mcp(a), ToolSource::Mcp(b)) => a == b,
                (ToolSource::Builtin, ToolSource::Builtin) => true,
                (ToolSource::Plugin(a), ToolSource::Plugin(b)) => a == b,
                _ => false,
            };
            if matches {
                tool.admin_only = admin_only;
                count += 1;
            }
        }

        drop(tools);

        // Update settings
        let mut settings = self.settings.write().await;
        match &source {
            ToolSource::Mcp(name) => {
                let group_settings = settings.mcp_groups.entry(name.clone()).or_default();
                group_settings.admin_only = Some(admin_only);
            }
            ToolSource::Builtin => {
                settings.builtin.admin_only = Some(admin_only);
            }
            ToolSource::Plugin(_) => {}
        }
        drop(settings);

        self.save_settings().await?;
        info!(
            "Set group {} admin_only: {} ({} tools)",
            group, admin_only, count
        );
        Ok(count)
    }
}

/// Tool information for listing
#[derive(Debug, Clone)]
pub struct ToolInfo {
    pub name: String,
    pub source: String,
    pub active: bool,
    pub admin_only: bool,
}
