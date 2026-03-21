use crate::config::BaseConfig;
use regex::Regex;
use runbot::prelude::*;
use std::sync::LazyLock;

static RE_AT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[CQ:at,qq=\d+\]").unwrap());

static RE_REPLY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[CQ:reply,id=(-?\d+)\]").unwrap());

static RE_IMAGE_URL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[CQ:image,[^\]]*?url=([^,\]]+)\]").unwrap());

static RE_IMAGE_ANY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[CQ:image,[^\]]*\]").unwrap());

pub struct ExtractedMessage {
    pub text: String,
    pub images: Vec<String>,
    pub reply_message_id: Option<i64>,
}

pub struct TriggerResult {
    pub triggered: bool,
    pub content: String,
    pub is_at: bool,
    pub images: Vec<String>,
}

pub fn is_at_bot(self_id: i64, msg: &Message) -> bool {
    let self_id_str = self_id.to_string();

    for segment in &msg.message {
        if let MessageData::At(at) = segment
            && at.qq == self_id_str
        {
            return true;
        }
    }

    let cq_at = format!("[CQ:at,qq={}]", self_id_str);
    msg.raw_message.contains(&cq_at)
}

pub fn extract_message_content(self_id: i64, msg: &Message) -> ExtractedMessage {
    let self_id_str = self_id.to_string();
    let mut images = Vec::new();
    let mut reply_message_id = None;

    let mut text = msg.raw_message.clone();

    let cq_at_self = format!("[CQ:at,qq={}]", self_id_str);
    text = text.replace(&cq_at_self, "");

    let all_at_cq: Vec<_> = RE_AT
        .find_iter(&text)
        .map(|m| m.as_str().to_string())
        .collect();
    for cq in all_at_cq {
        text = text.replace(&cq, " ");
    }

    if let Some(captures) = RE_REPLY.captures(&text) {
        if let Some(id_match) = captures.get(1)
            && let Ok(id) = id_match.as_str().parse::<i64>()
        {
            reply_message_id = Some(id);
        }
        text = RE_REPLY.replace_all(&text, "").to_string();
    }

    for cap in RE_IMAGE_URL.captures_iter(&msg.raw_message) {
        if let Some(url_match) = cap.get(1) {
            let url = url_match
                .as_str()
                .replace("&#91;", "[")
                .replace("&#93;", "]")
                .replace("&amp;", "&");
            if !url.is_empty() && url.starts_with("http") && !images.contains(&url) {
                images.push(url);
            }
        }
    }

    for segment in &msg.message {
        match segment {
            MessageData::Image(img) => {
                if !img.url.is_empty() && !images.iter().any(|u| u == &img.url) {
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

    for url in &images {
        tracing::info!("提取到图片URL: {}", url);
    }

    text = RE_IMAGE_ANY.replace_all(&text, "").to_string();
    text = text.trim().to_string();

    ExtractedMessage {
        text,
        images,
        reply_message_id,
    }
}

pub fn check_trigger(base_config: &BaseConfig, self_id: i64, msg: &Message) -> TriggerResult {
    let text = &msg.raw_message;
    let is_private = msg.group_id == 0;
    let extracted = extract_message_content(self_id, msg);

    for prefix in &base_config.bot.wake_prefix {
        if text.starts_with(prefix) {
            return TriggerResult {
                triggered: true,
                content: text[prefix.len()..].to_string(),
                is_at: false,
                images: extracted.images,
            };
        }
    }

    if is_at_bot(self_id, msg) {
        return TriggerResult {
            triggered: true,
            content: extracted.text,
            is_at: true,
            images: extracted.images,
        };
    }

    if is_private && !extracted.text.is_empty() {
        return TriggerResult {
            triggered: true,
            content: extracted.text,
            is_at: false,
            images: extracted.images,
        };
    }

    TriggerResult {
        triggered: false,
        content: String::new(),
        is_at: false,
        images: Vec::new(),
    }
}

pub fn split_response(text: &str) -> Vec<String> {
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
