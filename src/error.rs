use thiserror::Error;

#[derive(Error, Debug)]
pub enum RustrbotError {
    #[error("配置错误: {0}")]
    Config(String),

    #[error("数据库错误: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("LLM 请求错误: {0}")]
    LlmRequest(String),

    #[error("所有 LLM Provider 均失败")]
    AllProvidersFailed,

    #[error("Provider 未找到: {0}")]
    ProviderNotFound(String),

    #[error("Persona 未找到: {0}")]
    PersonaNotFound(String),

    #[error("HTTP 请求错误: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON 解析错误: {0}")]
    Json(#[from] serde_json::Error),

    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),

    #[error("TOML 解析错误: {0}")]
    TomlDe(#[from] toml::de::Error),

    #[error("TOML 序列化错误: {0}")]
    TomlSer(#[from] toml::ser::Error),

    #[error("工具错误: {0}")]
    ToolError(String),
}

impl From<anyhow::Error> for RustrbotError {
    fn from(err: anyhow::Error) -> Self {
        RustrbotError::ToolError(err.to_string())
    }
}

pub type Result<T> = std::result::Result<T, RustrbotError>;
