use super::message_parser::ExtractedMessage;
use crate::config::MessagesCacheConfig;
use crate::db::DbConnection;
use runbot::prelude::*;

pub fn cache_message(
    db: &DbConnection,
    cache_cfg: &MessagesCacheConfig,
    msg: &Message,
    extracted: &ExtractedMessage,
) {
    if !cache_cfg.enabled {
        return;
    }

    if msg.group_id == 0 {
        return;
    }

    let session_id = format!("group:{}", msg.group_id);
    let content = extracted.text.trim();
    if content.is_empty() {
        return;
    }

    let nickname = &msg.sender.nickname;
    let card = &msg.sender.card;

    if let Err(e) = db.save_cached_message(
        &session_id,
        msg.user_id,
        nickname,
        card,
        content,
        cache_cfg.max_messages_per_session,
    ) {
        tracing::warn!("缓存群消息失败: {}", e);
    }
}

pub fn build_group_chat_context(
    db: &DbConnection,
    cache_cfg: &MessagesCacheConfig,
    msg: &Message,
) -> Option<String> {
    if !cache_cfg.enabled || msg.group_id == 0 {
        return None;
    }

    let session_id = format!("group:{}", msg.group_id);

    let cached = match db.get_cached_messages(&session_id, cache_cfg.context_count) {
        Ok(msgs) => msgs,
        Err(e) => {
            tracing::warn!("读取群聊缓存失败: {}", e);
            return None;
        }
    };

    if cached.is_empty() {
        return None;
    }

    let mut lines = Vec::new();
    for m in &cached {
        let datetime = chrono::DateTime::from_timestamp(m.created_at, 0)
            .map(|dt| dt.format("%H:%M:%S").to_string())
            .unwrap_or_default();

        if cache_cfg.include_sender_info {
            lines.push(format!(
                "[{}/{}]: {}",
                m.display_name(),
                datetime,
                m.content
            ));
        } else {
            lines.push(format!("[{}]: {}", datetime, m.content));
        }
    }

    Some(lines.join("\n"))
}
