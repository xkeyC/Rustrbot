use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LlmProviderConfig {
    pub providers: Vec<Provider>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Provider {
    pub id: String,
    #[serde(rename = "type")]
    pub provider_type: String,
    pub api_base: String,
    pub api_key: String,
    pub models: Vec<ProviderModel>,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct ProviderModel {
    pub id: String,
    pub think: String, // Y=开启, N=关闭, D=默认(不传递)
    pub context_size: u64,
    pub max_output: u64,

    #[serde(default = "default_capabilities")]
    pub capabilities: Vec<String>,
}

fn default_capabilities() -> Vec<String> {
    vec!["text".to_string()]
}

impl LlmProviderConfig {
    pub fn get_provider_model(
        &self,
        provider_id: &str,
        model_id: &str,
    ) -> Option<(&Provider, &ProviderModel)> {
        for provider in &self.providers {
            if provider.id == provider_id {
                for model in &provider.models {
                    if model.id == model_id {
                        return Some((provider, model));
                    }
                }
            }
        }
        None
    }
}
