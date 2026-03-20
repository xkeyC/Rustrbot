use crate::config::{BaseConfig, LlmProviderConfig, PersonaConfig};
use crate::db::DbConnection;
use crate::llm::LlmProviderFactory;
use runbot::prelude::*;
use std::sync::Arc;

pub struct BotContext {
    pub base_config: BaseConfig,
    pub llm_config: LlmProviderConfig,
    pub personas: std::collections::HashMap<String, PersonaConfig>,
    pub db: DbConnection,
    pub llm_factory: LlmProviderFactory,
}

impl BotContext {
    pub fn new(
        base_config: BaseConfig,
        llm_config: LlmProviderConfig,
        personas: std::collections::HashMap<String, PersonaConfig>,
        db: DbConnection,
    ) -> Self {
        let llm_factory = LlmProviderFactory::new(
            llm_config.clone(),
            base_config.bot.fallback_duration,
            base_config.bot.request_timeout,
        );

        Self {
            base_config,
            llm_config,
            personas,
            db,
            llm_factory,
        }
    }
}
