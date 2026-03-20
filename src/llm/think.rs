use crate::config::ProviderModel;

pub enum ThinkMode {
    Enabled,
    Disabled,
    Default,
}

impl ThinkMode {
    pub fn from_config(think: &str) -> Self {
        match think.to_uppercase().as_str() {
            "Y" => Self::Enabled,
            "N" => Self::Disabled,
            _ => Self::Default,
        }
    }

    pub fn should_include(&self) -> bool {
        !matches!(self, Self::Default)
    }

    pub fn is_enabled(&self) -> bool {
        matches!(self, Self::Enabled)
    }
}

pub fn get_think_mode(model: &ProviderModel) -> ThinkMode {
    ThinkMode::from_config(&model.think)
}
