use serde_json::json;

pub const CHAT_CONTINUE_NAME: &str = "chat_continue";
pub const CHAT_COMPLETE_NAME: &str = "chat_complete";

pub fn get_internal_tools() -> Vec<serde_json::Value> {
    vec![
        json!({
            "type": "function",
            "function": {
                "name": CHAT_CONTINUE_NAME,
                "description": "Send a message to the user and continue to the next iteration. Use this when you need to deliver partial content before continuing to think or call other tools.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "content": {
                            "type": "string",
                            "description": "The message content to send to the user"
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
                "description": "End the conversation. You MUST call this when you have finished responding to the user's request. Optionally provide a final message.",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "content": {
                            "type": "string",
                            "description": "Optional final message to send before completing. Leave empty if you have already sent all necessary content via chat_continue."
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
