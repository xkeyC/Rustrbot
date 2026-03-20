use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct PersonaConfig {
    pub name: String,
    pub system_prompt: String,
    pub llm_providers: Vec<String>,
    pub history: Option<Vec<HistoryMessage>>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct HistoryMessage {
    pub role: String,
    pub content: String,
}
