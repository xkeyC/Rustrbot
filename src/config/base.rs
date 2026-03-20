use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct BaseConfig {
    pub bot: BotConfig,
    pub conversation: ConversationConfig,
    pub context: ContextConfig,
    pub server: ServerConfig,
    pub log: LogConfig,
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

fn default_max_history() -> usize {
    20
}

fn default_compression_threshold() -> f64 {
    0.82
}

fn default_true() -> bool {
    true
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
            },
            conversation: ConversationConfig {
                max_messages: 10000,
            },
            context: ContextConfig::default(),
            server: ServerConfig {
                host: "0.0.0.0".to_string(),
                port: 39393,
            },
            log: LogConfig {
                level: "info".to_string(),
                runbot_log: false,
            },
        }
    }
}
