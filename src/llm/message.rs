use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "content")]
pub enum MessageContent {
    Text(String),
    Image { url: String, base64: Option<String> },
}

/// Tool call request from assistant
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallRequest {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: Vec<MessageContent>,
    /// Name for user messages (format: nickname_id)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Tool calls made by the assistant (only for assistant messages)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCallRequest>>,
    /// Tool call ID (only for tool messages)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    pub fn system(text: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: vec![MessageContent::Text(text.into())],
            name: None,
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: vec![MessageContent::Text(text.into())],
            name: None,
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn user_with_name(text: impl Into<String>, nickname: &str, user_id: i64) -> Self {
        Self {
            role: "user".to_string(),
            content: vec![MessageContent::Text(text.into())],
            name: Some(format!("{}_{}", nickname, user_id)),
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn assistant(text: impl Into<String>) -> Self {
        Self {
            role: "assistant".to_string(),
            content: vec![MessageContent::Text(text.into())],
            name: None,
            tool_calls: None,
            tool_call_id: None,
        }
    }

    /// Create an assistant message with tool calls
    pub fn assistant_with_tool_calls(
        text: Option<impl Into<String>>,
        tool_calls: Vec<ToolCallRequest>,
    ) -> Self {
        let content = if let Some(t) = text {
            vec![MessageContent::Text(t.into())]
        } else {
            vec![]
        };

        Self {
            role: "assistant".to_string(),
            content,
            name: None,
            tool_calls: Some(tool_calls),
            tool_call_id: None,
        }
    }

    /// Create a tool response message
    pub fn tool_response(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: "tool".to_string(),
            content: vec![MessageContent::Text(content.into())],
            name: None,
            tool_calls: None,
            tool_call_id: Some(tool_call_id.into()),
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
            name: None,
            tool_calls: None,
            tool_call_id: None,
        }
    }

    pub fn user_with_images_and_name(
        text: impl Into<String>,
        images: Vec<(String, Option<String>)>,
        nickname: &str,
        user_id: i64,
    ) -> Self {
        let mut content = vec![MessageContent::Text(text.into())];
        for (url, base64) in images {
            content.push(MessageContent::Image { url, base64 });
        }
        Self {
            role: "user".to_string(),
            content,
            name: Some(format!("{}_{}", nickname, user_id)),
            tool_calls: None,
            tool_call_id: None,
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

    /// Append text to the first text content, or add a new text content
    pub fn append_content(&mut self, text: &str) {
        for c in &mut self.content {
            if let MessageContent::Text(existing) = c {
                existing.push_str(text);
                return;
            }
        }
        self.content.push(MessageContent::Text(text.to_string()));
    }

    /// Prepend text before the first text content
    pub fn prepend_content(&mut self, text: &str) {
        for c in &mut self.content {
            if let MessageContent::Text(existing) = c {
                let mut new = text.to_string();
                new.push_str(existing);
                *existing = new;
                return;
            }
        }
        self.content.push(MessageContent::Text(text.to_string()));
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpenAIMessage {
    pub role: String,
    pub content: serde_json::Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl From<&ChatMessage> for OpenAIMessage {
    fn from(msg: &ChatMessage) -> Self {
        let content = if msg.content.len() == 1
            && let MessageContent::Text(text) = &msg.content[0] {
                serde_json::Value::String(text.clone())
            } else if msg.content.is_empty() {
                serde_json::Value::String(String::new())
            } else {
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
                serde_json::Value::Array(parts)
            };

        // Convert tool calls if present
        let tool_calls = msg.tool_calls.as_ref().map(|calls| {
            calls
                .iter()
                .map(|tc| {
                    serde_json::json!({
                        "id": tc.id,
                        "type": "function",
                        "function": {
                            "name": tc.name,
                            "arguments": tc.arguments,
                        }
                    })
                })
                .collect::<Vec<_>>()
        });

        Self {
            role: msg.role.clone(),
            content,
            name: msg.name.clone(),
            tool_calls,
            tool_call_id: msg.tool_call_id.clone(),
        }
    }
}
