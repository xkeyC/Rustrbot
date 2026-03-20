use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "content")]
pub enum MessageContent {
    Text(String),
    Image { url: String, base64: Option<String> },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: Vec<MessageContent>,
}

impl ChatMessage {
    pub fn system(text: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: vec![MessageContent::Text(text.into())],
        }
    }

    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: vec![MessageContent::Text(text.into())],
        }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: vec![MessageContent::Text(text.into())],
        }
    }

    pub fn user_with_images(
        text: impl Into<String>,
        images: Vec<(String, Option<String>)>,
    ) -> Self {
        let mut content = vec![MessageContent::Text(text.into())];
        for (url, base64) in images {
            content.push(MessageContent::Image { url, base64 });
        }
        Self {
            role: "user".to_string(),
            content,
        }
    }

    pub fn plain_text(&self) -> String {
        self.content
            .iter()
            .filter_map(|c| match c {
                MessageContent::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("")
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAIMessage {
    pub role: String,
    pub content: serde_json::Value,
}

impl From<&ChatMessage> for OpenAIMessage {
    fn from(msg: &ChatMessage) -> Self {
        if msg.content.len() == 1 {
            if let MessageContent::Text(text) = &msg.content[0] {
                return Self {
                    role: msg.role.clone(),
                    content: serde_json::Value::String(text.clone()),
                };
            }
        }

        let parts: Vec<serde_json::Value> = msg
            .content
            .iter()
            .map(|c| match c {
                MessageContent::Text(text) => serde_json::json!({
                    "type": "text",
                    "text": text,
                }),
                MessageContent::Image { url, base64 } => {
                    let image_url = if let Some(b64) = base64 {
                        format!("data:image/jpeg;base64,{}", b64)
                    } else {
                        url.clone()
                    };
                    serde_json::json!({
                        "type": "image_url",
                        "image_url": { "url": image_url },
                    })
                }
            })
            .collect();

        Self {
            role: msg.role.clone(),
            content: serde_json::Value::Array(parts),
        }
    }
}
