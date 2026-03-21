use crate::config::{Provider, ProviderModel};
use crate::error::{Result, RustrbotError};
use crate::llm::provider::LlmProvider;
use crate::llm::think::get_think_mode;
use crate::llm::{ChatMessage, OpenAIMessage};
use async_trait::async_trait;
use reqwest::Client;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<OpenAIMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    thinking: Option<ThinkingConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
struct ThinkingConfig {
    #[serde(rename = "type")]
    thinking_type: String,
}

#[derive(Debug, Deserialize)]
pub struct ChatCompletionResponse {
    pub choices: Vec<Choice>,
}

#[derive(Debug, Deserialize)]
pub struct Choice {
    pub message: ResponseMessage,
}

#[derive(Debug, Deserialize)]
pub struct ResponseMessage {
    pub content: Option<String>,
    #[serde(default)]
    pub reasoning_content: Option<String>,
    #[serde(default)]
    pub tool_calls: Option<Vec<ToolCall>>,
}

/// Tool call from the LLM
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub call_type: String,
    pub function: FunctionCall,
}

/// Function call details
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FunctionCall {
    pub name: String,
    pub arguments: String,
}

/// Result of a tool call execution
#[derive(Debug, Clone)]
pub struct ToolCallResult {
    pub tool_call_id: String,
    pub name: String,
    pub content: String,
    pub is_error: bool,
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

    /// Send a chat request with tool support
    pub async fn chat_with_tools(
        &self,
        messages: &[ChatMessage],
        tools: &[serde_json::Value],
        max_tokens: u64,
    ) -> Result<ChatCompletionResponse> {
        self.chat_with_tools_inner(messages, tools, max_tokens, "auto")
            .await
    }

    /// Send a chat request with forced tool choice (model must call a tool)
    pub async fn chat_with_tools_forced(
        &self,
        messages: &[ChatMessage],
        tools: &[serde_json::Value],
        max_tokens: u64,
    ) -> Result<ChatCompletionResponse> {
        self.chat_with_tools_inner(messages, tools, max_tokens, "required")
            .await
    }

    async fn chat_with_tools_inner(
        &self,
        messages: &[ChatMessage],
        tools: &[serde_json::Value],
        max_tokens: u64,
        tool_choice: &str,
    ) -> Result<ChatCompletionResponse> {
        let think_mode = get_think_mode(&self.model);
        let openai_messages: Vec<OpenAIMessage> = messages.iter().map(|m| m.into()).collect();

        let request = ChatCompletionRequest {
            model: self.model.id.clone(),
            messages: openai_messages,
            max_tokens: if max_tokens > 0 {
                Some(max_tokens)
            } else {
                Some(self.model.max_output)
            },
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
            tools: if tools.is_empty() {
                None
            } else {
                Some(tools.to_vec())
            },
            tool_choice: if tools.is_empty() {
                None
            } else {
                Some(serde_json::json!(tool_choice))
            },
        };

        let url = format!("{}/chat/completions", self.api_base.trim_end_matches('/'));

        // // Log the full request body for debugging
        // if let Ok(body) = serde_json::to_string(&request) {
        //     tracing::info!("API 请求体: {}", body);
        // }

        let response = self
            .client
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

        let response_body = response
            .text()
            .await
            .map_err(|e| RustrbotError::LlmRequest(format!("读取响应失败: {}", e)))?;

        tracing::info!("API 响应体: {}", response_body);

        let completion: ChatCompletionResponse = serde_json::from_str(&response_body)
            .map_err(|e| RustrbotError::LlmRequest(format!("解析响应失败: {}", e)))?;

        Ok(completion)
    }

    /// Get model ID
    pub fn get_model_id(&self) -> &str {
        &self.model.id
    }
}

#[async_trait]
impl LlmProvider for OpenAiProvider {
    async fn chat(&self, messages: &[ChatMessage], max_tokens: u64) -> Result<String> {
        let response = self.chat_with_tools(messages, &[], max_tokens).await?;

        let choice = response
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
