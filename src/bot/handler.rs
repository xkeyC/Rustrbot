use std::collections::HashMap;
use std::sync::Arc;
use runbot::prelude::*;
use tracing::error;
use crate::config::{BaseConfig, LlmProviderConfig, PersonaConfig};
use crate::db::DbConnection;
use crate::llm::{ChatMessage, LlmProviderFactory, ContextManager, MemoryManager, context::manager::{ContextBuilder, UserInfo, GroupInfo}};
use crate::error::{Result, RustrbotError};
use crate::bot::command::CommandRegistry;

pub struct MessageHandler {
    base_config: BaseConfig,
    llm_config: LlmProviderConfig,
    personas: HashMap<String, PersonaConfig>,
    db: DbConnection,
    llm_factory: LlmProviderFactory,
    command_registry: Arc<CommandRegistry>,
    memory_manager: MemoryManager,
}

struct TriggerResult {
    triggered: bool,
    content: String,
    is_at: bool,
    reply_message_id: Option<i64>,
    images: Vec<String>,
}

struct ExtractedMessage {
    text: String,
    images: Vec<String>,
    reply_message_id: Option<i64>,
}

impl MessageHandler {
    pub fn new(
        base_config: BaseConfig,
        llm_config: LlmProviderConfig,
        personas: HashMap<String, PersonaConfig>,
        db: DbConnection,
        command_registry: Arc<CommandRegistry>,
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
            command_registry,
            memory_manager: MemoryManager::new(4096),
        }
    }

    pub async fn handle_message(&self, bot_ctx: Arc<BotContext>, msg: &Message) -> Result<bool> {
        let trigger = self.check_trigger(msg);

        tracing::info!(
            "check_trigger: triggered={}, self_id={}, group_id={}, raw={:?}",
            trigger.triggered,
            msg.self_id,
            msg.group_id,
            msg.raw_message
        );

        if !trigger.triggered {
            return Ok(false);
        }

        let content = trigger.content.trim();
        tracing::info!("triggered! content={:?}", content);

        if content.is_empty() {
            return Ok(false);
        }

        if self.try_execute_command(content, msg, bot_ctx.clone()).await? {
            return Ok(true);
        }

        self.handle_llm(content, msg, bot_ctx, trigger.reply_message_id, trigger.images).await
    }

    fn check_trigger(&self, msg: &Message) -> TriggerResult {
        let text = &msg.raw_message;
        let is_private = msg.group_id == 0;

        for prefix in &self.base_config.bot.wake_prefix {
            if text.starts_with(prefix) {
                let extracted = self.extract_message_content(msg);
                return TriggerResult {
                    triggered: true,
                    content: text[prefix.len()..].to_string(),
                    is_at: false,
                    reply_message_id: extracted.reply_message_id,
                    images: extracted.images,
                };
            }
        }

        let extracted = self.extract_message_content(msg);
        if self.is_at_bot(msg) {
            return TriggerResult {
                triggered: true,
                content: extracted.text,
                is_at: true,
                reply_message_id: extracted.reply_message_id,
                images: extracted.images,
            };
        }

        if is_private && !extracted.text.is_empty() {
            return TriggerResult {
                triggered: true,
                content: extracted.text,
                is_at: false,
                reply_message_id: extracted.reply_message_id,
                images: extracted.images,
            };
        }

        TriggerResult {
            triggered: false,
            content: String::new(),
            is_at: false,
            reply_message_id: None,
            images: Vec::new(),
        }
    }

    fn is_at_bot(&self, msg: &Message) -> bool {
        let self_id = msg.self_id.to_string();
        
        for segment in &msg.message {
            if let MessageData::At(at) = segment {
                if at.qq == self_id {
                    return true;
                }
            }
        }
        
        let cq_at = format!("[CQ:at,qq={}]", self_id);
        if msg.raw_message.contains(&cq_at) {
            return true;
        }
        
        false
    }

    fn extract_message_content(&self, msg: &Message) -> ExtractedMessage {
        let self_id = msg.self_id.to_string();
        let mut images = Vec::new();
        let mut reply_message_id = None;

        let mut text = msg.raw_message.clone();
        
        let cq_at_self = format!("[CQ:at,qq={}]", self_id);
        text = text.replace(&cq_at_self, "");
        
        let re_at = regex::Regex::new(r"\[CQ:at,qq=\d+\]").unwrap();
        let all_at_cq: Vec<_> = re_at.find_iter(&text).map(|m| m.as_str().to_string()).collect();
        for cq in all_at_cq {
            text = text.replace(&cq, " ");
        }
        
        let re_reply = regex::Regex::new(r"\[CQ:reply,id=(-?\d+)\]").unwrap();
        if let Some(captures) = re_reply.captures(&text) {
            if let Some(id_match) = captures.get(1) {
                if let Ok(id) = id_match.as_str().parse::<i64>() {
                    reply_message_id = Some(id);
                }
            }
            text = re_reply.replace_all(&text, "").to_string();
        }
        
        let re_image = regex::Regex::new(r"url=([^,\]]+)").unwrap();
        for cap in re_image.captures_iter(&msg.raw_message) {
            if let Some(url_match) = cap.get(1) {
                let url = url_match.as_str()
                    .replace("&#91;", "[")
                    .replace("&#93;", "]")
                    .replace("&amp;", "&");
                if !url.is_empty() && !images.contains(&url) && url.starts_with("http") {
                    tracing::info!("提取到图片URL: {}", &url[..50.min(url.len())]);
                    images.push(url);
                }
            }
        }
        
        let re_image_any = regex::Regex::new(r"\[CQ:image,[^\]]*\]").unwrap();
        text = re_image_any.replace_all(&text, "").to_string();

        text = text.trim().to_string();
        
        for segment in &msg.message {
            match segment {
                MessageData::Image(img) => {
                    if !img.url.is_empty() && !images.contains(&img.url) {
                        images.push(img.url.clone());
                    }
                }
                MessageData::Reply(reply) => {
                    if reply_message_id.is_none() {
                        reply_message_id = Some(reply.id);
                    }
                }
                _ => {}
            }
        }

        ExtractedMessage {
            text,
            images,
            reply_message_id,
        }
    }

    async fn try_execute_command(&self, content: &str, msg: &Message, bot_ctx: Arc<BotContext>) -> Result<bool> {
        let parts: Vec<&str> = content.splitn(2, ' ').collect();
        let cmd_name = parts[0].to_lowercase();
        let args = if parts.len() > 1 { parts[1] } else { "" };

        if let Some(cmd) = self.command_registry.get(&cmd_name) {
            let args_vec: Vec<&str> = if args.is_empty() {
                vec![]
            } else {
                args.split_whitespace().collect()
            };

            match cmd.execute(&args_vec, msg, bot_ctx).await {
                Ok(handled) => return Ok(handled),
                Err(e) => {
                    error!("指令 {} 执行失败: {}", cmd_name, e);
                    return Ok(false);
                }
            }
        }

        Ok(false)
    }

    async fn handle_llm(
        &self,
        content: &str,
        msg: &Message,
        bot_ctx: Arc<BotContext>,
        reply_message_id: Option<i64>,
        images: Vec<String>,
    ) -> Result<bool> {
        let conversation_id = self.get_conversation_id(msg);
        tracing::info!("conversation_id={}", conversation_id);
        
        let persona_id = &self.base_config.bot.default_persona;
        tracing::info!("persona_id={}", persona_id);
        
        let persona = match self.personas.get(persona_id) {
            Some(p) => p,
            None => {
                error!("Persona 未找到: {}", persona_id);
                return Err(RustrbotError::PersonaNotFound(persona_id.clone()));
            }
        };
        tracing::info!("找到 persona: {}", persona.name);

        let conversation = self.db.get_or_create_conversation(&conversation_id, persona_id)?;
        let persona_id = conversation.persona_id.as_deref().unwrap_or(persona_id);
        let persona = self.personas.get(persona_id)
            .ok_or_else(|| RustrbotError::PersonaNotFound(persona_id.to_string()))?;

        let (provider_id, model_id) = self.get_active_provider(persona)?;
        tracing::info!("provider={}/{}", provider_id, model_id);
        
        let (_, model) = self.llm_config.get_provider_model(&provider_id, &model_id)
            .ok_or_else(|| RustrbotError::ProviderNotFound(format!("{}/{}", provider_id, model_id)))?;
        tracing::info!("找到 model: {}", model.id);

        let context_manager = ContextManager::new(
            self.base_config.context.clone(),
            model.capabilities.clone(),
        );

        let memory = self.memory_manager.get_memory(&self.db, &conversation_id)?;
        let mut reference_context = None;

        if let Some(reply_id) = reply_message_id {
            if let Ok(Some(reply_content)) = self.get_reply_message_content(reply_id) {
                reference_context = Some(reply_content);
            }
        }

        let persona_history = self.build_persona_history(persona);
        let db_messages = self.get_db_messages_as_chat(&conversation_id, &context_manager)?;

        let user_message = if !images.is_empty() && model.capabilities.iter().any(|c| c == "image") {
            tracing::info!("处理 {} 张图片", images.len());
            let mut image_data = Vec::new();
            for url in &images {
                match self.download_and_encode_image(url).await {
                    Ok(base64) => {
                        tracing::info!("图片下载成功: {} 字符", base64.len());
                        image_data.push((url.clone(), Some(base64)));
                    }
                    Err(e) => {
                        tracing::warn!("图片下载失败 {}: {}", url, e);
                        image_data.push((url.clone(), None));
                    }
                }
            }
            ChatMessage::user_with_images(content, image_data)
        } else {
            ChatMessage::user(content)
        };

        let mut builder = ContextBuilder::new()
            .system_prompt(&persona.system_prompt)
            .memory(memory)
            .persona_history(persona_history)
            .db_messages(db_messages)
            .user_message(user_message)
            .reference_context(reference_context)
            .time_awareness(true);

        let user_info = UserInfo {
            user_id: msg.user_id,
            nickname: msg.sender.nickname.clone(),
            card: msg.sender.card.clone(),
        };
        builder = builder.user_info(user_info);

        if msg.group_id != 0 {
            builder = builder.group_info(GroupInfo {
                group_id: msg.group_id,
            });
        }

        let messages = builder.build(&context_manager);

        tracing::info!("构建了 {} 条消息", messages.len());

        let provider_list = self.llm_factory.get_provider_list(persona, &self.base_config.bot.llm_providers);
        tracing::info!("provider_list: {:?}", provider_list);

        let user_id = msg.user_id;
        let message_id = msg.message_id;
        tracing::info!("准备保存消息, user_id={}, message_id={}", user_id, message_id);

        let raw = match serde_json::to_string(msg) {
            Ok(r) => {
                tracing::info!("序列化成功, len={}", r.len());
                r
            }
            Err(e) => {
                error!("序列化失败: {}", e);
                return Ok(false);
            }
        };

        tracing::info!("调用 save_message...");
        match self.db.save_message(&conversation_id, "user", Some(content), &raw, Some(message_id as i64), Some(user_id as i64)) {
            Ok(id) => tracing::info!("save_message 成功, id={}", id),
            Err(e) => {
                error!("save_message 失败: {}", e);
                return Ok(false);
            }
        }

        tracing::info!("开始调用 LLM...");
        let response = match self.llm_factory.chat_with_fallback(
            &self.db,
            &conversation_id,
            &messages,
            &provider_list,
            self.base_config.bot.fallback_duration,
        ).await {
            Ok(response) => {
                tracing::info!("LLM 返回成功，长度={}", response.len());
                response
            }
            Err(e) => {
                error!("LLM 调用失败: {}", e);
                let error_msg = format!("抱歉，处理您的请求时出现错误: {}", e);
                self.send_response(&bot_ctx, msg, &error_msg, None).await;
                return Ok(true);
            }
        };

        let raw_response = serde_json::to_string(&response)?;
        self.db.save_message(&conversation_id, "assistant", Some(&response), &raw_response, None, None)?;

        self.maybe_update_memory(&conversation_id, content, &response).await;

        tracing::info!("开始发送响应...");
        self.send_response(&bot_ctx, msg, &response, Some(message_id)).await;

        Ok(true)
    }

    fn get_active_provider(&self, persona: &PersonaConfig) -> Result<(String, String)> {
        let providers = if !persona.llm_providers.is_empty() {
            &persona.llm_providers
        } else {
            &self.base_config.bot.llm_providers
        };

        let first = providers.first()
            .ok_or_else(|| RustrbotError::ProviderNotFound("未配置 LLM Provider".to_string()))?;

        let parts: Vec<&str> = first.splitn(2, '/').collect();
        if parts.len() == 2 {
            Ok((parts[0].to_string(), parts[1].to_string()))
        } else {
            Err(RustrbotError::ProviderNotFound(format!("无效的 provider 格式: {}", first)))
        }
    }

    fn build_persona_history(&self, persona: &PersonaConfig) -> Vec<ChatMessage> {
        let mut history = Vec::new();
        
        if let Some(ref preset) = persona.history {
            for h in preset {
                match h.role.as_str() {
                    "user" => history.push(ChatMessage::user(&h.content)),
                    "assistant" => history.push(ChatMessage::assistant(&h.content)),
                    "system" => history.push(ChatMessage::system(&h.content)),
                    _ => {}
                }
            }
        }
        
        history
    }

    fn get_db_messages_as_chat(&self, conversation_id: &str, context_manager: &ContextManager) -> Result<Vec<ChatMessage>> {
        let db_messages = self.db.get_recent_messages(conversation_id, context_manager.max_history())?;
        
        let mut messages = Vec::new();
        for msg in db_messages {
            if let Some(content) = msg.content {
                match msg.role.as_str() {
                    "user" => messages.push(ChatMessage::user(content)),
                    "assistant" => messages.push(ChatMessage::assistant(content)),
                    _ => {}
                }
            }
        }
        
        Ok(messages)
    }

    async fn maybe_update_memory(&self, conversation_id: &str, user_msg: &str, assistant_msg: &str) {
        use crate::config::CompressionMode;
        
        if let CompressionMode::Summary = self.base_config.context.compression_mode {
            if let Ok(Some(current_memory)) = self.memory_manager.get_memory(&self.db, conversation_id) {
                let new_length = current_memory.len() + user_msg.len() + assistant_msg.len();
                if new_length > 4096 {
                    let summary_prompt = self.memory_manager.build_summary_prompt(
                        &format!("用户: {}\n助手: {}", user_msg, assistant_msg)
                    );
                    info!("需要更新会话记忆，当前长度: {}", current_memory.len());
                }
            }
        }
    }

    async fn send_response(&self, bot_ctx: &Arc<BotContext>, msg: &Message, response: &str, quote_message_id: Option<i64>) {
        let target_id = if msg.group_id != 0 { msg.group_id } else { msg.user_id };
        
        let segments = self.split_response(response);
        
        for (i, segment) in segments.iter().enumerate() {
            if i > 0 {
                tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
            }

            let result = match msg.message_type {
                MessageType::Group => bot_ctx.send_group_message(target_id, segment.clone()).await,
                MessageType::Private => bot_ctx.send_private_message(target_id, segment.clone()).await,
                _ => continue,
            };

            if let Err(e) = result {
                error!("发送消息失败: {}", e);
            }
        }
    }

    fn split_response(&self, text: &str) -> Vec<String> {
        if text.len() <= 2000 {
            return vec![text.to_string()];
        }

        let mut segments = Vec::new();
        let mut current = String::new();

        for line in text.lines() {
            if current.len() + line.len() + 1 > 2000 && !current.is_empty() {
                segments.push(current.trim().to_string());
                current.clear();
            }

            if !current.is_empty() {
                current.push('\n');
            }
            current.push_str(line);
        }

        if !current.is_empty() {
            segments.push(current.trim().to_string());
        }

        if segments.is_empty() {
            segments.push(text.to_string());
        }

        segments
    }

    fn get_conversation_id(&self, msg: &Message) -> String {
        if msg.group_id != 0 {
            format!("group:{}", msg.group_id)
        } else {
            format!("private:{}", msg.user_id)
        }
    }

    fn get_reply_message_content(&self, message_id: i64) -> Result<Option<String>> {
        let conn = self.db.get_connection();
        
        let result: std::result::Result<String, _> = conn.query_row(
            "SELECT content FROM messages WHERE message_id = ?1 ORDER BY created_at DESC LIMIT 1",
            [message_id],
            |row| row.get(0),
        );

        match result {
            Ok(content) => Ok(Some(content)),
            Err(_) => Ok(None),
        }
    }

    async fn download_and_encode_image(&self, url: &str) -> Result<String> {
        use base64::Engine;
        
        let client = reqwest::Client::new();
        let response = client
            .get(url)
            .timeout(std::time::Duration::from_secs(30))
            .send()
            .await
            .map_err(|e| RustrbotError::LlmRequest(format!("下载图片失败: {}", e)))?;

        if !response.status().is_success() {
            return Err(RustrbotError::LlmRequest(format!(
                "下载图片失败，状态码: {}",
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|e| RustrbotError::LlmRequest(format!("读取图片数据失败: {}", e)))?;

        let base64_str = base64::engine::general_purpose::STANDARD.encode(&bytes);
        
        Ok(base64_str)
    }
}

use tracing::info;
