use crate::config::{CompressionMode, ContextConfig};
use crate::llm::ChatMessage;
use tracing::info;

pub struct ContextManager {
    config: ContextConfig,
    capabilities: Vec<String>,
}

pub struct UserInfo {
    pub user_id: i64,
    pub nickname: String,
    pub card: String,
}

pub struct GroupInfo {
    pub group_id: i64,
}

pub struct ContextBuilder {
    system_prompt: String,
    memory: Option<String>,
    persona_history: Vec<ChatMessage>,
    db_messages: Vec<ChatMessage>,
    user_message: ChatMessage,
    reference_context: Option<String>,
    user_info: Option<UserInfo>,
    group_info: Option<GroupInfo>,
    group_chat_context: Option<String>,
    enable_time_awareness: bool,
}

impl Default for ContextBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl ContextBuilder {
    pub fn new() -> Self {
        Self {
            system_prompt: String::new(),
            memory: None,
            persona_history: Vec::new(),
            db_messages: Vec::new(),
            user_message: ChatMessage::user(""),
            reference_context: None,
            user_info: None,
            group_info: None,
            group_chat_context: None,
            enable_time_awareness: true,
        }
    }

    pub fn system_prompt(mut self, prompt: impl Into<String>) -> Self {
        self.system_prompt = prompt.into();
        self
    }

    pub fn memory(mut self, memory: Option<String>) -> Self {
        self.memory = memory;
        self
    }

    pub fn persona_history(mut self, history: Vec<ChatMessage>) -> Self {
        self.persona_history = history;
        self
    }

    pub fn db_messages(mut self, messages: Vec<ChatMessage>) -> Self {
        self.db_messages = messages;
        self
    }

    pub fn user_message(mut self, message: ChatMessage) -> Self {
        self.user_message = message;
        self
    }

    pub fn reference_context(mut self, context: Option<String>) -> Self {
        self.reference_context = context;
        self
    }

    pub fn user_info(mut self, user_info: UserInfo) -> Self {
        self.user_info = Some(user_info);
        self
    }

    pub fn group_info(mut self, group_info: GroupInfo) -> Self {
        self.group_info = Some(group_info);
        self
    }

    pub fn group_chat_context(mut self, context: Option<String>) -> Self {
        self.group_chat_context = context;
        self
    }

    pub fn time_awareness(mut self, enabled: bool) -> Self {
        self.enable_time_awareness = enabled;
        self
    }

    pub fn build(self, manager: &ContextManager) -> Vec<ChatMessage> {
        let mut messages = Vec::new();

        let mut full_system = self.system_prompt;

        // System reminders wrapped in XML tags (AstrBot pattern)
        let mut reminders = Vec::new();

        if self.enable_time_awareness {
            let now = chrono::Local::now();
            let time_str = now.format("%Y-%m-%d %H:%M:%S %A").to_string();
            reminders.push(format!("Current datetime: {}", time_str));
        }

        if let Some(ref user) = self.user_info {
            let display_name = if user.card.is_empty() {
                &user.nickname
            } else {
                &user.card
            };
            reminders.push(format!(
                "User ID: {}, Nickname: {}",
                user.user_id, display_name
            ));
        }

        if let Some(ref group) = self.group_info {
            reminders.push(format!("Group ID: {}", group.group_id));
        }

        if !reminders.is_empty() {
            full_system.push_str(&format!(
                "\n<system_reminder>\n{}\n</system_reminder>",
                reminders.join("\n")
            ));
        }

        if let Some(ref ctx) = self.group_chat_context {
            full_system.push_str(&format!("\n[群聊上下文]:\n{}", ctx));
        }

        if let Some(ref_ctx) = self.reference_context {
            full_system.push_str(&format!("\n[引用消息上下文]:\n{}", ref_ctx));
        }

        if let Some(mem) = self.memory {
            full_system.push_str(&format!("\n[会话记忆]:\n{}", mem));
        }

        messages.push(ChatMessage::system(&full_system));

        for msg in self.persona_history {
            messages.push(msg);
        }

        let max_history = manager.config.max_history;
        let processed_history = manager.process_history(self.db_messages, max_history);

        for msg in processed_history {
            messages.push(msg);
        }

        if let Some(ref user) = self.user_info {
            let display_name = if user.card.is_empty() {
                &user.nickname
            } else {
                &user.card
            };
            let user_header = format!("[用户: {}(qq:{})]", display_name, user.user_id);
            let mut user_msg = self.user_message;
            if let Some(crate::llm::MessageContent::Text(text)) = user_msg.content.first_mut() {
                *text = format!("{}\n{}", user_header, text);
            }
            messages.push(user_msg);
        } else {
            messages.push(self.user_message);
        }

        messages
    }
}

impl ContextManager {
    pub fn new(config: ContextConfig, capabilities: Vec<String>) -> Self {
        Self {
            config,
            capabilities,
        }
    }

    pub fn process_history(
        &self,
        mut messages: Vec<ChatMessage>,
        max_count: usize,
    ) -> Vec<ChatMessage> {
        if messages.len() <= max_count {
            return messages;
        }

        match self.config.compression_mode {
            CompressionMode::Drop => {
                let drop_count = messages.len() - max_count;
                messages.drain(..drop_count);
                info!("丢弃 {} 条历史消息", drop_count);
                messages
            }
            CompressionMode::Summary => messages,
        }
    }

    pub fn should_compress(&self, messages: &[ChatMessage]) -> bool {
        if self.config.compression_threshold >= 1.0 {
            return false;
        }

        let estimated_tokens = self.estimate_tokens(messages);
        let max_tokens = (self.config.compression_threshold * 128000.0) as u64;

        estimated_tokens > max_tokens
    }

    pub fn estimate_tokens(&self, messages: &[ChatMessage]) -> u64 {
        let mut total = 0u64;

        for msg in messages {
            for content in &msg.content {
                match content {
                    crate::llm::MessageContent::Text(text) => {
                        total += (text.len() as f64 / 4.0).ceil() as u64;
                    }
                    crate::llm::MessageContent::Image { .. } => {
                        if self.supports_image() {
                            total += 765;
                        }
                    }
                }
            }
        }

        total
    }

    pub fn filter_multimodal(
        &self,
        messages: Vec<ChatMessage>,
        include_images: bool,
    ) -> Vec<ChatMessage> {
        if self.supports_image() && include_images {
            return messages;
        }

        messages
            .into_iter()
            .map(|mut msg| {
                msg.content
                    .retain(|c| matches!(c, crate::llm::MessageContent::Text(_)));
                msg
            })
            .collect()
    }

    pub fn supports_image(&self) -> bool {
        self.capabilities.iter().any(|c| c == "image")
    }

    pub fn supports_audio(&self) -> bool {
        self.capabilities.iter().any(|c| c == "audio")
    }

    pub fn supports_tools(&self) -> bool {
        self.capabilities.iter().any(|c| c == "tools")
    }

    pub fn max_history(&self) -> usize {
        self.config.max_history
    }
}
