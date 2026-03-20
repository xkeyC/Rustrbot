use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use crate::config::{Provider, ProviderModel};
use crate::error::{RustrbotError, Result};
use crate::llm::{ChatMessage, OpenAIMessage};
use crate::llm::provider::LlmProvider;
use crate::llm::think::get_think_mode;

#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<OpenAIMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<ThinkingConfig>,
}

#[derive(Debug, Serialize)]
struct ThinkingConfig {
    #[serde(rename = "type")]
    thinking_type: String,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
struct ResponseMessage {
    content: Option<String>,
    #[serde(default)]
    reasoning_content: Option<String>,
}

pub struct OpenAiProvider {
    client: Client,
    api_base: String,
    api_key: String,
    provider_id: String,
    model: ProviderModel,
}

impl OpenAiProvider {
    pub fn new(provider: &Provider, model: &ProviderModel, timeout: u64) -> Self {
        let client = Client::builder()
            .timeout(std::time::Duration::from_secs(timeout))
            .build()
            .expect("Failed to create HTTP client");

        Self {
            client,
            api_base: provider.api_base.clone(),
            api_key: provider.api_key.clone(),
            provider_id: provider.id.clone(),
            model: model.clone(),
        }
    }
}

#[async_trait]
impl LlmProvider for OpenAiProvider {
    async fn chat(&self, messages: &[ChatMessage], max_tokens: u64) -> Result<String> {
        let think_mode = get_think_mode(&self.model);

        let openai_messages: Vec<OpenAIMessage> = messages.iter().map(|m| m.into()).collect();

        let request = ChatCompletionRequest {
            model: self.model.id.clone(),
            messages: openai_messages,
            max_tokens: if max_tokens > 0 { Some(max_tokens) } else { Some(self.model.max_output) },
            thinking: if think_mode.should_include() {
                Some(ThinkingConfig {
                    thinking_type: if think_mode.is_enabled() {
                        "enabled".to_string()
                    } else {
                        "disabled".to_string()
                    },
                })
            } else {
                None
            },
        };

        let url = format!("{}/chat/completions", self.api_base.trim_end_matches('/'));

        let response = self.client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&request)
            .send()
            .await
            .map_err(|e| RustrbotError::LlmRequest(format!("请求失败: {}", e)))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(RustrbotError::LlmRequest(format!(
                "API 返回错误 {}: {}",
                status, body
            )));
        }

        let completion: ChatCompletionResponse = response
            .json()
            .await
            .map_err(|e| RustrbotError::LlmRequest(format!("解析响应失败: {}", e)))?;

        let choice = completion
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| RustrbotError::LlmRequest("无可用响应".to_string()))?;

        let content = choice.message.content.unwrap_or_default();

        Ok(content)
    }

    fn name(&self) -> &str {
        &self.provider_id
    }

    fn model_id(&self) -> &str {
        &self.model.id
    }
}
