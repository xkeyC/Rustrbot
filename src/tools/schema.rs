use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Tool parameter type following JSON Schema
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolParameter {
    #[serde(rename = "type")]
    pub param_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub r#enum: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<HashMap<String, ToolParameter>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub items: Option<Box<ToolParameter>>,
}

/// Tool parameters schema (JSON Schema format)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolParameters {
    #[serde(rename = "type")]
    pub schema_type: String,
    pub properties: HashMap<String, ToolParameter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<Vec<String>>,
}

/// Schema definition for a tool (used for function calling)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub parameters: ToolParameters,
}

impl ToolSchema {
    /// Create a new tool schema
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            parameters: ToolParameters {
                schema_type: "object".to_string(),
                properties: HashMap::new(),
                required: None,
            },
        }
    }

    /// Add a required string parameter
    pub fn with_string_param(
        mut self,
        name: impl Into<String>,
        description: impl Into<String>,
        required: bool,
    ) -> Self {
        let param_name = name.into();
        self.parameters.properties.insert(
            param_name.clone(),
            ToolParameter {
                param_type: "string".to_string(),
                description: Some(description.into()),
                r#enum: None,
                properties: None,
                required: None,
                items: None,
            },
        );
        if required {
            self.parameters
                .required
                .get_or_insert_with(Vec::new)
                .push(param_name);
        }
        self
    }

    /// Add an optional string parameter
    pub fn with_optional_string_param(
        self,
        name: impl Into<String>,
        description: impl Into<String>,
    ) -> Self {
        self.with_string_param(name, description, false)
    }

    /// Convert to OpenAI function calling format
    pub fn to_openai_format(&self) -> serde_json::Value {
        let mut func_def = serde_json::json!({
            "type": "function",
            "function": {
                "name": self.name,
                "description": self.description,
            }
        });

        if !self.parameters.properties.is_empty() {
            func_def["function"]["parameters"] = serde_json::to_value(&self.parameters).unwrap();
        }

        func_def
    }
}

// ============================================================
// MCP Configuration (JSON format)
// ============================================================

/// Single MCP server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerConfig {
    /// Transport type: "stdio", "sse", "streamable_http"
    /// If not specified, inferred from config (stdio if command exists, else sse)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transport: Option<String>,
    /// Command to execute (for stdio transport)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    /// Arguments for the command (for stdio transport)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    /// URL for SSE/HTTP transport
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Headers for HTTP requests
    #[serde(skip_serializing_if = "Option::is_none")]
    pub headers: Option<HashMap<String, String>>,
    /// Timeout in seconds
    #[serde(default = "default_timeout")]
    pub timeout: u64,
    /// Whether the server is active
    #[serde(default = "default_true")]
    pub active: bool,
    /// Environment variables
    #[serde(skip_serializing_if = "Option::is_none")]
    pub env: Option<HashMap<String, String>>,
}

fn default_timeout() -> u64 {
    30
}

fn default_true() -> bool {
    true
}

impl McpServerConfig {
    /// Get the transport type, inferring if not specified
    pub fn get_transport(&self) -> String {
        if let Some(t) = &self.transport {
            return t.clone();
        }
        // Infer transport type
        if self.command.is_some() {
            "stdio".to_string()
        } else {
            "sse".to_string()
        }
    }
}

/// MCP configuration file structure (mcp.json)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpConfig {
    #[serde(default, alias = "mcpServers")]
    pub mcp_servers: HashMap<String, McpServerConfig>,
}

// ============================================================
// Tool Settings Configuration (TOML format)
// ============================================================

/// Default settings for new tools
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DefaultSettings {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub admin_only: bool,
}

impl Default for DefaultSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            admin_only: false,
        }
    }
}

/// Group settings (for MCP server tools or builtin tools)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct GroupSettings {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub admin_only: Option<bool>,
}

/// Per-tool settings
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolSetting {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub admin_only: Option<bool>,
}

/// Complete tool settings (settings.toml)
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ToolSettings {
    #[serde(default)]
    pub defaults: DefaultSettings,
    /// MCP group settings: [mcp.<server_name>]
    #[serde(default, alias = "mcp")]
    pub mcp_groups: HashMap<String, GroupSettings>,
    /// Builtin group settings: [builtin]
    #[serde(default)]
    pub builtin: GroupSettings,
    /// Per-tool settings: [tools.<tool_name>]
    #[serde(default, alias = "tools")]
    pub tool_settings: HashMap<String, ToolSetting>,
}

impl ToolSettings {
    /// Get effective settings for a tool
    /// Priority: tool setting > group setting > default setting
    pub fn get_effective_settings(&self, tool_name: &str, source: &ToolSource) -> (bool, bool) {
        // Check per-tool setting first
        if let Some(setting) = self.tool_settings.get(tool_name) {
            let enabled = setting.enabled.unwrap_or(self.defaults.enabled);
            let admin_only = setting.admin_only.unwrap_or(self.defaults.admin_only);
            return (enabled, admin_only);
        }

        // Check group setting
        let group_setting = match source {
            ToolSource::Mcp(server_name) => self.mcp_groups.get(server_name),
            ToolSource::Builtin => Some(&self.builtin),
            ToolSource::Plugin(_) => None,
        };

        if let Some(group) = group_setting {
            let enabled = group.enabled.unwrap_or(self.defaults.enabled);
            let admin_only = group.admin_only.unwrap_or(self.defaults.admin_only);
            return (enabled, admin_only);
        }

        // Use defaults
        (self.defaults.enabled, self.defaults.admin_only)
    }
}

/// Tool source for determining group membership
#[derive(Debug, Clone)]
pub enum ToolSource {
    /// MCP server tools: mcp:<server_name>
    Mcp(String),
    /// Built-in tools
    Builtin,
    /// Plugin tools: plugin:<plugin_name>
    Plugin(String),
}

impl std::fmt::Display for ToolSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ToolSource::Mcp(name) => write!(f, "mcp:{}", name),
            ToolSource::Builtin => write!(f, "builtin"),
            ToolSource::Plugin(name) => write!(f, "plugin:{}", name),
        }
    }
}

impl ToolSource {
    /// Parse source string to ToolSource
    pub fn from_str(s: &str) -> Self {
        if let Some(server_name) = s.strip_prefix("mcp:") {
            ToolSource::Mcp(server_name.to_string())
        } else if let Some(plugin_name) = s.strip_prefix("plugin:") {
            ToolSource::Plugin(plugin_name.to_string())
        } else {
            ToolSource::Builtin
        }
    }

    /// Get group name for settings lookup
    pub fn group_name(&self) -> Option<&str> {
        match self {
            ToolSource::Mcp(name) => Some(name),
            ToolSource::Builtin => Some("builtin"),
            ToolSource::Plugin(_) => None,
        }
    }
}
