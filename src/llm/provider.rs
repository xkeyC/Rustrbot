use crate::config::{LlmProviderConfig, PersonaConfig};
use crate::db::DbConnection;
use crate::error::{Result, RustrbotError};
use crate::llm::ChatMessage;
use crate::llm::OpenAiProvider;
use async_trait::async_trait;
use tracing::{info, warn};

#[async_trait]
pub trait LlmProvider: Send + Sync {
    async fn chat(&self, messages: &[ChatMessage], max_tokens: u64) -> Result<String>;
    fn name(&self) -> &str;
    fn model_id(&self) -> &str;
}

pub struct LlmProviderFactory {
    llm_config: LlmProviderConfig,
    fallback_duration: u64,
    request_timeout: u64,
}

impl LlmProviderFactory {
    pub fn new(
        llm_config: LlmProviderConfig,
        fallback_duration: u64,
        request_timeout: u64,
    ) -> Self {
        Self {
            llm_config,
            fallback_duration,
            request_timeout,
        }
    }

    pub fn create_provider(
        &self,
        provider_id: &str,
        model_id: &str,
    ) -> Result<Box<dyn LlmProvider>> {
        let (provider, model) = self
            .llm_config
            .get_provider_model(provider_id, model_id)
            .ok_or_else(|| {
                RustrbotError::ProviderNotFound(format!("{}/{}", provider_id, model_id))
            })?;

        match provider.provider_type.as_str() {
            "openai_compatible" => Ok(Box::new(OpenAiProvider::new(
                provider,
                model,
                self.request_timeout,
            ))),
            _ => Err(RustrbotError::ProviderNotFound(format!(
                "未知的 provider 类型: {}",
                provider.provider_type
            ))),
        }
    }

    /// Create an OpenAI-compatible provider (for tool calling support)
    pub fn create_openai_provider(
        &self,
        provider_id: &str,
        model_id: &str,
    ) -> Result<OpenAiProvider> {
        let (provider, model) = self
            .llm_config
            .get_provider_model(provider_id, model_id)
            .ok_or_else(|| {
                RustrbotError::ProviderNotFound(format!("{}/{}", provider_id, model_id))
            })?;

        Ok(OpenAiProvider::new(provider, model, self.request_timeout))
    }

    pub fn get_provider_list(
        &self,
        persona: &PersonaConfig,
        base_providers: &[String],
    ) -> Vec<(String, String)> {
        let providers = if !persona.llm_providers.is_empty() {
            &persona.llm_providers
        } else {
            base_providers
        };

        providers
            .iter()
            .filter_map(|p| {
                let parts: Vec<&str> = p.splitn(2, '/').collect();
                if parts.len() == 2 {
                    Some((parts[0].to_string(), parts[1].to_string()))
                } else {
                    None
                }
            })
            .collect()
    }

    pub async fn chat_with_fallback(
        &self,
        db: &DbConnection,
        conversation_id: &str,
        messages: &[ChatMessage],
        provider_list: &[(String, String)],
        fallback_duration: u64,
    ) -> Result<String> {
        // 检查是否有备用状态
        if let Some(fallback_provider) = db.get_conversation_fallback_provider(conversation_id)?
            && let Some((provider_id, model_id)) = fallback_provider.split_once('/')
                && let Ok(provider) = self.create_provider(provider_id, model_id) {
                    info!("使用备用 provider: {}/{}", provider_id, model_id);
                    match provider.chat(messages, 0).await {
                        Ok(response) => return Ok(response),
                        Err(e) => {
                            warn!("备用 provider {}/{} 失败: {}", provider_id, model_id, e);
                            db.clear_conversation_fallback(conversation_id)?;
                        }
                    }
                }

        // 按顺序尝试每个 provider
        for (i, (provider_id, model_id)) in provider_list.iter().enumerate() {
            let provider = self.create_provider(provider_id, model_id)?;
            info!("尝试 provider {}/{}", provider_id, model_id);

            match provider.chat(messages, 0).await {
                Ok(response) => {
                    // 如果不是第一个 provider，记录备用状态
                    if i > 0 {
                        let fallback_id = format!("{}/{}", provider_id, model_id);
                        db.update_conversation_provider(
                            conversation_id,
                            &fallback_id,
                            fallback_duration,
                        )?;
                        info!("设置备用 provider: {}", fallback_id);
                    } else {
                        db.clear_conversation_fallback(conversation_id)?;
                    }
                    return Ok(response);
                }
                Err(e) => {
                    warn!("Provider {}/{} 失败: {}", provider_id, model_id, e);
                    continue;
                }
            }
        }

        Err(RustrbotError::AllProvidersFailed)
    }
}
