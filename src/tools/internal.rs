use serde_json::json;

pub const CHAT_CONTINUE_NAME: &str = "chat_continue";
pub const CHAT_COMPLETE_NAME: &str = "chat_complete";

pub fn get_internal_tools() -> Vec<serde_json::Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": CHAT_CONTINUE_NAME,
                "description": "Send a message to the user and continue to the next iteration. ONLY call this when you have meaningful content to deliver AND need to call more tools afterward. Do NOT call with empty content. If you have finished all work, use chat_complete instead.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "content": {
                            "type": "string",
                            "description": "The message content to send to the user. Must be non-empty."
                        }
                    },
                    "required": ["content"]
                }
            }
        }),
        json!({
            "type": "function",
            "function": {
                "name": CHAT_COMPLETE_NAME,
                "description": "End the conversation. Call this ONCE when you have fully responded to the user's request. Include any final message in the content parameter. Do NOT call this multiple times or in separate rounds.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "content": {
                            "type": "string",
                            "description": "Final message to send. Include all content here; leave empty only if you already sent everything via chat_continue."
                        }
                    },
                    "required": []
                }
            }
        }),
    ]
}

pub fn is_internal_tool(name: &str) -> bool {
    name == CHAT_CONTINUE_NAME || name == CHAT_COMPLETE_NAME
}
