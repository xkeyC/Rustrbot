use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct BaseConfig {
    pub bot: BotConfig,
    pub conversation: ConversationConfig,
    pub context: ContextConfig,
    #[serde(default)]
    pub messages_cache: MessagesCacheConfig,
    pub server: ServerConfig,
    pub log: LogConfig,
    #[serde(default)]
    pub admin: AdminConfig,
    #[serde(default)]
    pub python_plugin: PythonPluginConfig,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct PythonPluginConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub python_path: Option<String>,
    #[serde(default)]
    pub use_uv: Option<bool>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct BotConfig {
    pub name: String,
    pub wake_prefix: Vec<String>,
    pub default_persona: String,
    pub llm_providers: Vec<String>,
    pub fallback_duration: u64,
    pub request_timeout: u64,
    pub max_retries: u32,
    pub retry_delay: u64,
    #[serde(default = "default_max_chat_iterations")]
    pub max_chat_iterations: usize,
    #[serde(default = "default_max_tool_result_length")]
    pub max_tool_result_length: usize,
}

fn default_max_chat_iterations() -> usize {
    5
}

fn default_max_tool_result_length() -> usize {
    16384
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct AdminConfig {
    #[serde(default)]
    pub admin_ids: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ConversationConfig {
    pub max_messages: u64,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ContextConfig {
    #[serde(default = "default_max_history")]
    pub max_history: usize,

    #[serde(default = "default_compression_threshold")]
    pub compression_threshold: f64,

    #[serde(default)]
    pub compression_mode: CompressionMode,

    #[serde(default = "default_true")]
    pub truncate_oversized: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub enum CompressionMode {
    #[default]
    Drop,
    Summary,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LogConfig {
    pub level: String,
    pub runbot_log: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct MessagesCacheConfig {
    #[serde(default)]
    pub enabled: bool,

    #[serde(default = "default_cache_max_messages")]
    pub max_messages_per_session: usize,

    #[serde(default = "default_cache_context_count")]
    pub context_count: usize,

    #[serde(default = "default_true")]
    pub include_sender_info: bool,
}

fn default_max_history() -> usize {
    20
}

fn default_compression_threshold() -> f64 {
    0.82
}

fn default_true() -> bool {
    true
}

fn default_cache_max_messages() -> usize {
    1000
}

fn default_cache_context_count() -> usize {
    50
}

impl Default for ContextConfig {
    fn default() -> Self {
        Self {
            max_history: 20,
            compression_threshold: 0.82,
            compression_mode: CompressionMode::Drop,
            truncate_oversized: true,
        }
    }
}

impl Default for BaseConfig {
    fn default() -> Self {
        Self {
            bot: BotConfig {
                name: "Rustrbot".to_string(),
                wake_prefix: vec!["/".to_string()],
                default_persona: "default".to_string(),
                llm_providers: vec!["openai/gpt-4o".to_string()],
                fallback_duration: 300,
                request_timeout: 60,
                max_retries: 2,
                retry_delay: 1,
                max_chat_iterations: 5,
                max_tool_result_length: 16384,
            },
            conversation: ConversationConfig {
                max_messages: 10000,
            },
            context: ContextConfig::default(),
            messages_cache: MessagesCacheConfig::default(),
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 39393,
            },
            log: LogConfig {
                level: "info".to_string(),
                runbot_log: false,
            },
            admin: AdminConfig::default(),
            python_plugin: PythonPluginConfig::default(),
        }
    }
}
