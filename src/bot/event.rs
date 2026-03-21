use runbot::prelude::*;
use std::sync::Arc;
use tracing::error;

use super::message_parser;

pub struct EventContext {
    bot_ctx: Arc<BotContext>,
    msg: Message,
}

impl EventContext {
    pub fn new(bot_ctx: Arc<BotContext>, msg: Message) -> Self {
        Self { bot_ctx, msg }
    }

    pub fn msg(&self) -> &Message {
        &self.msg
    }

    pub fn bot_ctx(&self) -> &Arc<BotContext> {
        &self.bot_ctx
    }

    pub fn user_id(&self) -> i64 {
        self.msg.user_id
    }

    pub fn group_id(&self) -> i64 {
        self.msg.group_id
    }

    pub fn message_id(&self) -> i64 {
        self.msg.message_id
    }

    pub fn is_group(&self) -> bool {
        self.msg.group_id != 0
    }

    pub fn is_private(&self) -> bool {
        self.msg.group_id == 0
    }

    pub fn target_id(&self) -> i64 {
        if self.is_group() {
            self.msg.group_id
        } else {
            self.msg.user_id
        }
    }

    pub fn message_type(&self) -> &MessageType {
        &self.msg.message_type
    }

    pub async fn reply_message(&self, text: &str) {
        self.send_text(text, true).await;
    }

    pub async fn send_message(&self, text: &str) {
        self.send_text(text, false).await;
    }

    pub async fn send_text(&self, text: &str, quote: bool) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            tracing::info!("消息内容为空，跳过发送");
            return;
        }

        let segments = message_parser::split_response(trimmed);
        let target_id = self.target_id();

        for (i, segment) in segments.iter().enumerate() {
            if i > 0 {
                tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
            }

            let chain: MessageChain = if quote {
                vec![
                    MessageData::Reply(MessageReply {
                        id: self.msg.message_id,
                    }),
                    MessageData::Text(MessageText {
                        text: segment.clone(),
                    }),
                ]
            } else {
                vec![MessageData::Text(MessageText {
                    text: segment.clone(),
                })]
            };

            let result = match self.msg.message_type {
                MessageType::Group => self.bot_ctx.send_group_message(target_id, chain).await,
                MessageType::Private => self.bot_ctx.send_private_message(target_id, chain).await,
                _ => continue,
            };

            if let Err(e) = result {
                error!("发送消息失败: {}", e);
            }
        }
    }
}
