use crate::config::{BaseConfig, LlmProviderConfig, PersonaConfig};
use crate::error::{Result, RustrbotError};
use std::collections::HashMap;
use std::path::PathBuf;
use tracing::info;

pub struct ConfigLoader {
    config_dir: PathBuf,
}

impl ConfigLoader {
    pub fn new(config_dir: impl Into<PathBuf>) -> Self {
        Self {
            config_dir: config_dir.into(),
        }
    }

    pub fn load_all(
        &self,
    ) -> Result<(
        BaseConfig,
        LlmProviderConfig,
        HashMap<String, PersonaConfig>,
    )> {
        self.ensure_config_exists()?;

        let base_config = self.load_base_config()?;
        let llm_config = self.load_llm_provider_config()?;
        let personas = self.load_all_personas()?;

        Ok((base_config, llm_config, personas))
    }

    fn ensure_config_exists(&self) -> Result<()> {
        let config_dir = &self.config_dir;
        let persona_dir = config_dir.join("persona");

        if !config_dir.exists() {
            std::fs::create_dir_all(config_dir)?;
            info!("创建配置目录: {:?}", config_dir);
        }

        if !persona_dir.exists() {
            std::fs::create_dir_all(&persona_dir)?;
            info!("创建 Persona 目录: {:?}", persona_dir);
        }

        let config_file = config_dir.join("config.toml");
        if !config_file.exists() {
            let default_config = BaseConfig::default();
            let toml_str = toml::to_string_pretty(&default_config)?;
            std::fs::write(&config_file, toml_str)?;
            info!("创建默认配置文件: {:?}", config_file);
        }

        let llm_provider_file = config_dir.join("llm_provider.toml");
        if !llm_provider_file.exists() {
            let default_llm = self.default_llm_provider_config();
            let toml_str = toml::to_string_pretty(&default_llm)?;
            std::fs::write(&llm_provider_file, toml_str)?;
            info!("创建默认 LLM Provider 配置: {:?}", llm_provider_file);
        }

        let default_persona_file = persona_dir.join("default.toml");
        if !default_persona_file.exists() {
            let default_persona = self.default_persona_config();
            let toml_str = toml::to_string_pretty(&default_persona)?;
            std::fs::write(&default_persona_file, toml_str)?;
            info!("创建默认 Persona 配置: {:?}", default_persona_file);
        }

        Ok(())
    }

    fn load_base_config(&self) -> Result<BaseConfig> {
        let config_file = self.config_dir.join("config.toml");
        let content = std::fs::read_to_string(&config_file)?;
        let config: BaseConfig = toml::from_str(&content).map_err(|e| {
            RustrbotError::Config(format!("解析 {} 失败: {}", config_file.display(), e,))
        })?;
        Ok(config)
    }

    fn load_llm_provider_config(&self) -> Result<LlmProviderConfig> {
        let config_file = self.config_dir.join("llm_provider.toml");
        let content = std::fs::read_to_string(&config_file)?;
        let config: LlmProviderConfig = toml::from_str(&content).map_err(|e| {
            RustrbotError::Config(format!("解析 {} 失败: {}", config_file.display(), e,))
        })?;
        Ok(config)
    }

    fn load_all_personas(&self) -> Result<HashMap<String, PersonaConfig>> {
        let persona_dir = self.config_dir.join("persona");
        let mut personas = HashMap::new();

        for entry in std::fs::read_dir(&persona_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("toml")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                    let content = std::fs::read_to_string(&path)?;
                    let persona: PersonaConfig = toml::from_str(&content).map_err(|e| {
                        RustrbotError::Config(format!("解析 {} 失败: {}", path.display(), e,))
                    })?;
                    personas.insert(stem.to_string(), persona);
                }
        }

        Ok(personas)
    }

    pub fn load_persona(&self, persona_id: &str) -> Result<PersonaConfig> {
        let persona_file = self
            .config_dir
            .join("persona")
            .join(format!("{}.toml", persona_id));
        if !persona_file.exists() {
            return Err(RustrbotError::PersonaNotFound(persona_id.to_string()));
        }
        let content = std::fs::read_to_string(&persona_file)?;
        let persona: PersonaConfig = toml::from_str(&content).map_err(|e| {
            RustrbotError::Config(format!("解析 {} 失败: {}", persona_file.display(), e,))
        })?;
        Ok(persona)
    }

    fn default_llm_provider_config(&self) -> LlmProviderConfig {
        LlmProviderConfig {
            providers: vec![crate::config::llm_provider::Provider {
                id: "openai".to_string(),
                provider_type: "openai_compatible".to_string(),
                api_base: "https://api.openai.com/v1".to_string(),
                api_key: "sk-xxx".to_string(),
                models: vec![crate::config::llm_provider::ProviderModel {
                    id: "gpt-4o".to_string(),
                    think: "D".to_string(),
                    context_size: 128000,
                    max_output: 4096,
                    capabilities: vec![
                        "text".to_string(),
                        "image".to_string(),
                        "tools".to_string(),
                    ],
                }],
            }],
        }
    }

    fn default_persona_config(&self) -> PersonaConfig {
        PersonaConfig {
            name: "默认助手".to_string(),
            system_prompt: "You are a helpful assistant.\n\nYou should:\n- Be friendly and helpful\n- Answer questions concisely".to_string(),
            llm_providers: vec![],
            history: None,
        }
    }
}
