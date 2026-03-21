use super::event::EventContext;
use crate::config::{BaseConfig, LlmProviderConfig, PersonaConfig};
use crate::db::DbConnection;
use crate::error::{Result, RustrbotError};
use crate::llm::{
    ChatMessage, ContextManager, LlmProviderFactory, MemoryManager, ToolCallRequest,
    context::manager::{ContextBuilder, GroupInfo, UserInfo},
};
use crate::tools::{
    CHAT_COMPLETE_NAME, CHAT_CONTINUE_NAME, McpClientManager, ToolManager, get_internal_tools,
    is_internal_tool,
};
use runbot::prelude::*;
use std::collections::HashMap;
use tracing::{error, info};

pub async fn handle(
    base_config: &BaseConfig,
    llm_config: &LlmProviderConfig,
    personas: &HashMap<String, PersonaConfig>,
    db: &DbConnection,
    llm_factory: &LlmProviderFactory,
    memory_manager: &MemoryManager,
    tool_manager: &ToolManager,
    mcp_manager: &McpClientManager,
    event_ctx: &EventContext,
    content: &str,
    reply_message_id: Option<i64>,
    images: Vec<String>,
    group_chat_context: Option<String>,
    tools: Vec<serde_json::Value>,
) -> Result<bool> {
    let msg = event_ctx.msg();
    let conversation_id = get_conversation_id(msg);
    info!("conversation_id={}", conversation_id);

    let persona_id = &base_config.bot.default_persona;
    info!("persona_id={}", persona_id);

    let persona = match personas.get(persona_id) {
        Some(p) => p,
        None => {
            error!("Persona 未找到: {}", persona_id);
            return Err(RustrbotError::PersonaNotFound(persona_id.clone()));
        }
    };
    info!("找到 persona: {}", persona.name);

    let conversation = db.get_or_create_conversation(&conversation_id, persona_id)?;
    let persona_id = conversation.persona_id.as_deref().unwrap_or(persona_id);
    let persona = personas
        .get(persona_id)
        .ok_or_else(|| RustrbotError::PersonaNotFound(persona_id.to_string()))?;

    let (provider_id, model_id) = get_active_provider(base_config, persona)?;
    info!("provider={}/{}", provider_id, model_id);

    let (_, model) = llm_config
        .get_provider_model(&provider_id, &model_id)
        .ok_or_else(|| RustrbotError::ProviderNotFound(format!("{}/{}", provider_id, model_id)))?;
    info!("找到 model: {}", model.id);

    let context_manager =
        ContextManager::new(base_config.context.clone(), model.capabilities.clone());

    let memory = memory_manager.get_memory(db, &conversation_id)?;
    let mut reference_context = None;

    if let Some(reply_id) = reply_message_id
        && let Ok(Some(reply_content)) = get_reply_message_content(db, reply_id)
    {
        reference_context = Some(reply_content);
    }

    let persona_history = build_persona_history(persona);
    let db_messages = get_db_messages_as_chat(db, &conversation_id, &context_manager)?;

    let display_name = if !msg.sender.card.is_empty() {
        &msg.sender.card
    } else {
        &msg.sender.nickname
    };

    let user_message = if !images.is_empty() && model.capabilities.iter().any(|c| c == "image") {
        info!("处理 {} 张图片", images.len());
        let mut image_data = Vec::new();
        for url in &images {
            match download_and_encode_image(url).await {
                Ok(base64) => {
                    info!("图片下载成功: {} 字符", base64.len());
                    image_data.push((url.clone(), Some(base64)));
                }
                Err(e) => {
                    tracing::warn!("图片下载失败 {}: {}", url, e);
                    image_data.push((url.clone(), None));
                }
            }
        }
        ChatMessage::user_with_images_and_name(content, image_data, display_name, msg.user_id)
    } else {
        ChatMessage::user_with_name(content, display_name, msg.user_id)
    };

    let mut builder = ContextBuilder::new()
        .system_prompt(&persona.system_prompt)
        .memory(memory)
        .persona_history(persona_history)
        .db_messages(db_messages)
        .user_message(user_message)
        .reference_context(reference_context)
        .group_chat_context(group_chat_context)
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

    let mut messages = builder.build(&context_manager);
    tracing::info!("构建了 {} 条消息", messages.len());

    let provider_list = llm_factory.get_provider_list(persona, &base_config.bot.llm_providers);
    tracing::info!("provider_list: {:?}", provider_list);

    let user_id = msg.user_id;
    let message_id = msg.message_id;
    tracing::info!(
        "准备保存消息, user_id={}, message_id={}",
        user_id,
        message_id
    );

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
    match db.save_message(
        &conversation_id,
        "user",
        Some(content),
        &raw,
        Some(message_id),
        Some(user_id),
    ) {
        Ok(id) => tracing::info!("save_message 成功, id={}", id),
        Err(e) => {
            error!("save_message 失败: {}", e);
            return Ok(false);
        }
    }

    // Check if model supports tools
    let supports_tools = model.capabilities.iter().any(|c| c == "tools");
    let has_tools = !tools.is_empty();

    let response = if supports_tools && has_tools {
        tracing::info!("模型支持 tools，开始工具调用循环...");

        // Inject tool usage instructions into the system prompt (AstrBot pattern)
        // Placed BEFORE persona text so the model prioritizes tool rules
        if let Some(sys_msg) = messages.iter_mut().find(|m| m.role == "system") {
            let tool_instruction = concat!(
                "\n# Tool Rules\n",
                "You have access to tools/functions. Follow these strictly:\n",
                "1. When the user's request matches a tool, you MUST return BOTH: a short text reply (in content) AND a tool_calls (in tool_calls field).\n",
                "2. Example: content = '正在查询...' and tool_calls = [{name: 'list_issues', arguments: {...}}].\n",
                "3. After the tool result comes back, read the data and quote/summarize key content. Do NOT just say 'done'.\n",
                "4. Never pretend to have data without calling the tool. Never make up fake results.\n",
                "5. Do not return empty responses.\n",
                "6. You MUST call either 'chat_continue' to send a message and continue, or 'chat_complete' to finish.\n",
            );
            // Prepend tool rules so they appear before persona instructions
            sys_msg.prepend_content(tool_instruction);
        }

        handle_with_tools(
            llm_factory,
            db,
            &conversation_id,
            &provider_list,
            base_config.bot.fallback_duration,
            &mut messages,
            &tools,
            tool_manager,
            mcp_manager,
            base_config.bot.max_chat_iterations,
            base_config.bot.max_tool_result_length,
            event_ctx,
        )
        .await?
    } else {
        tracing::info!("开始调用 LLM (无工具)...");
        match llm_factory
            .chat_with_fallback(
                db,
                &conversation_id,
                &messages,
                &provider_list,
                base_config.bot.fallback_duration,
            )
            .await
        {
            Ok(response) => {
                tracing::info!("LLM 返回成功，长度={}", response.len());
                response
            }
            Err(e) => {
                error!("LLM 调用失败: {}", e);
                let error_msg = format!("抱歉，处理您的请求时出现错误: {}", e);
                event_ctx.send_message(&error_msg).await;
                return Ok(true);
            }
        }
    };

    let raw_response = serde_json::to_string(&response)?;
    db.save_message(
        &conversation_id,
        "assistant",
        Some(&response),
        &raw_response,
        None,
        None,
    )?;

    maybe_update_memory(
        base_config,
        memory_manager,
        db,
        &conversation_id,
        content,
        &response,
    )
    .await;

    tracing::info!("开始发送响应...");
    event_ctx.reply_message(&response).await;

    Ok(true)
}

/// Handle LLM request with tool calling support
async fn handle_with_tools(
    llm_factory: &LlmProviderFactory,
    _db: &DbConnection,
    _conversation_id: &str,
    provider_list: &[(String, String)],
    _fallback_duration: u64,
    messages: &mut Vec<ChatMessage>,
    tools: &[serde_json::Value],
    tool_manager: &ToolManager,
    mcp_manager: &McpClientManager,
    max_iterations: usize,
    max_tool_result_length: usize,
    event_ctx: &EventContext,
) -> Result<String> {
    let provider = llm_factory.create_openai_provider(&provider_list[0].0, &provider_list[0].1)?;

    // Prepend internal tools at the front
    let mut all_tools = get_internal_tools();
    all_tools.extend(tools.to_vec());

    tracing::info!(
        "工具调用模式: provider={}/{}, internal_tools=2, external_tools={}, total={}",
        provider_list[0].0,
        provider_list[0].1,
        tools.len(),
        all_tools.len()
    );

    let mut final_response = String::new();
    let mut iteration = 0;

    while iteration < max_iterations {
        iteration += 1;
        tracing::info!("工具调用迭代 {}/{}", iteration, max_iterations);

        let response = if iteration == 1 {
            tracing::info!("第一轮: 强制工具调用 (required)");
            provider
                .chat_with_tools_forced(messages, &all_tools, 0)
                .await
        } else {
            tracing::info!("后续轮: 自动选择工具 (auto)");
            provider
                .chat_with_tools(messages, &all_tools, 0)
                .await
        }
        .map_err(|e| RustrbotError::LlmRequest(format!("LLM 请求失败: {}", e)))?;

        let choice = response
            .choices
            .into_iter()
            .next()
            .ok_or_else(|| RustrbotError::LlmRequest("无可用响应".to_string()))?;

        let has_tool_calls = choice
            .message
            .tool_calls
            .as_ref()
            .is_some_and(|tc| !tc.is_empty());
        tracing::info!(
            "API 响应: has_tool_calls={}, content_len={}",
            has_tool_calls,
            choice
                .message
                .content
                .as_ref()
                .map(|c| c.len())
                .unwrap_or(0),
        );
        if let Some(ref tc) = choice.message.tool_calls {
            for t in tc {
                tracing::info!(
                    "  tool_call: id={}, name={}, args={}",
                    t.id,
                    t.function.name,
                    t.function.arguments
                );
            }
        }

        if let Some(tool_calls) = choice.message.tool_calls
            && !tool_calls.is_empty()
        {
            tracing::info!("收到 {} 个工具调用", tool_calls.len());

            let mut internal_handled = false;
            let mut external_tool_calls = Vec::new();

            for tool_call in &tool_calls {
                let tool_name = &tool_call.function.name;

                if is_internal_tool(tool_name) {
                    internal_handled = true;

                    // Add assistant message first
                    let tool_call_requests: Vec<ToolCallRequest> = tool_calls
                        .iter()
                        .map(|tc| ToolCallRequest {
                            id: tc.id.clone(),
                            name: tc.function.name.clone(),
                            arguments: tc.function.arguments.clone(),
                        })
                        .collect();

                    let assistant_msg = ChatMessage::assistant_with_tool_calls(
                        choice.message.content.clone(),
                        tool_call_requests,
                    );
                    messages.push(assistant_msg);

                    match tool_name.as_str() {
                        CHAT_CONTINUE_NAME => {
                            let args: serde_json::Value =
                                serde_json::from_str(&tool_call.function.arguments)
                                    .unwrap_or_default();
                            let content =
                                args.get("content").and_then(|v| v.as_str()).unwrap_or("");

                            event_ctx.reply_message(content).await;

                            let tool_msg = ChatMessage::tool_response(
                                &tool_call.id,
                                "Message sent. Please continue.",
                            );
                            messages.push(tool_msg);
                            tracing::info!("chat_continue: 已发送消息，继续下一轮");
                        }
                        CHAT_COMPLETE_NAME => {
                            let args: serde_json::Value =
                                serde_json::from_str(&tool_call.function.arguments)
                                    .unwrap_or_default();
                            let content =
                                args.get("content").and_then(|v| v.as_str()).unwrap_or("");

                            let trimmed = content.trim();
                            if !trimmed.is_empty() {
                                final_response = trimmed.to_string();
                            }

                            let tool_msg = ChatMessage::tool_response(
                                &tool_call.id,
                                "Conversation completed.",
                            );
                            messages.push(tool_msg);
                            tracing::info!("chat_complete: 对话结束");
                            return Ok(final_response);
                        }
                        _ => {}
                    }
                    break;
                } else {
                    external_tool_calls.push(tool_call.clone());
                }
            }

            if internal_handled {
                continue;
            }

            // Handle external tool calls
            if let Some(ref content) = choice.message.content {
                event_ctx.reply_message(content).await;
            }

            let tool_call_requests: Vec<ToolCallRequest> = external_tool_calls
                .iter()
                .map(|tc| ToolCallRequest {
                    id: tc.id.clone(),
                    name: tc.function.name.clone(),
                    arguments: tc.function.arguments.clone(),
                })
                .collect();

            let assistant_msg = ChatMessage::assistant_with_tool_calls(
                choice.message.content.clone(),
                tool_call_requests,
            );
            messages.push(assistant_msg);

            for tool_call in external_tool_calls {
                let tool_name = &tool_call.function.name;
                let tool_id = &tool_call.id;

                tracing::info!("执行工具: {} (id: {})", tool_name, tool_id);

                let arguments: serde_json::Value =
                    serde_json::from_str(&tool_call.function.arguments).unwrap_or_default();

                let result =
                    execute_tool(tool_manager, mcp_manager, tool_name, arguments, event_ctx).await;

                let tool_response = match result {
                    Ok(content) => {
                        tracing::info!("工具 {} 执行成功, 结果长度={}", tool_name, content.len());
                        truncate_tool_result(&content, max_tool_result_length)
                    }
                    Err(e) => {
                        tracing::warn!("工具 {} 执行失败: {}", tool_name, e);
                        format!("工具执行失败: {}", e)
                    }
                };

                let tool_msg = ChatMessage::tool_response(tool_id, tool_response);
                messages.push(tool_msg);
            }

            continue;
        }

        final_response = choice.message.content.unwrap_or_default();
        tracing::info!(
            "模型未返回工具调用，直接返回文本响应 (len={})",
            final_response.len()
        );
        break;
    }

    if iteration >= max_iterations {
        tracing::warn!("达到最大迭代次数 {}，强制结束", max_iterations);
        if final_response.is_empty() {
            final_response = "对话轮次过多，请简化您的请求。".to_string();
        }
    }

    Ok(final_response)
}

/// Truncate tool results to avoid bloating the context window
fn truncate_tool_result(content: &str, max_len: usize) -> String {
    if content.len() <= max_len {
        return content.to_string();
    }

    let truncate_at = content
        .char_indices()
        .map(|(i, _)| i)
        .take_while(|&i| i <= max_len)
        .last()
        .unwrap_or(0);

    let mut truncated = &content[..truncate_at];

    // Try to truncate at a newline boundary for cleaner output
    if let Some(last_newline) = truncated.rfind('\n') {
        if last_newline > max_len / 2 {
            truncated = &content[..last_newline];
        }
    }

    // Try to truncate at a space boundary to avoid cutting words
    if !truncated.ends_with('\n') {
        if let Some(last_space) = truncated.rfind(' ') {
            if last_space > max_len / 2 {
                truncated = &content[..last_space];
            }
        }
    }

    format!(
        "{}\n\n... [结果已截断，原始长度 {} 字符，可调整 max_tool_result_length 配置]",
        truncated.trim_end(),
        content.len()
    )
}

/// Execute a tool and return the result
async fn execute_tool(
    tool_manager: &ToolManager,
    mcp_manager: &McpClientManager,
    tool_name: &str,
    arguments: serde_json::Value,
    _event_ctx: &EventContext,
) -> Result<String> {
    use crate::tools::ToolSource;

    // Get tool info to determine source
    let tools = tool_manager.list_tools().await;
    let tool_info = tools.iter().find(|t| t.name == tool_name);

    let source = tool_info
        .map(|t| ToolSource::from_str(&t.source))
        .unwrap_or(ToolSource::Builtin);

    tracing::info!(
        "执行工具: {} 参数: {:?}, 来源: {:?}",
        tool_name,
        arguments,
        source
    );

    match source {
        ToolSource::Mcp(server_name) => {
            // Call MCP tool
            let result = mcp_manager
                .call_tool(&server_name, tool_name, arguments)
                .await;
            match result {
                Ok(content) => Ok(content),
                Err(e) => Err(RustrbotError::ToolError(format!("MCP 工具调用失败: {}", e))),
            }
        }
        ToolSource::Builtin => {
            // Execute built-in tools
            match tool_name {
                "get_current_time" => {
                    let now = chrono::Local::now();
                    Ok(format!("当前时间: {}", now.format("%Y-%m-%d %H:%M:%S")))
                }
                "echo" => {
                    let message = arguments
                        .get("message")
                        .and_then(|v| v.as_str())
                        .unwrap_or("(无消息)");
                    Ok(format!("回显: {}", message))
                }
                _ => Ok(format!(
                    "工具 '{}' 执行完成。参数: {}",
                    tool_name, arguments
                )),
            }
        }
        ToolSource::Plugin(_) => Ok(format!("插件工具 '{}' 暂未实现。", tool_name)),
    }
}

fn get_active_provider(
    base_config: &BaseConfig,
    persona: &PersonaConfig,
) -> Result<(String, String)> {
    let providers = if !persona.llm_providers.is_empty() {
        &persona.llm_providers
    } else {
        &base_config.bot.llm_providers
    };

    let first = providers
        .first()
        .ok_or_else(|| RustrbotError::ProviderNotFound("未配置 LLM Provider".to_string()))?;

    let parts: Vec<&str> = first.splitn(2, '/').collect();
    if parts.len() == 2 {
        Ok((parts[0].to_string(), parts[1].to_string()))
    } else {
        Err(RustrbotError::ProviderNotFound(format!(
            "无效的 provider 格式: {}",
            first
        )))
    }
}

fn build_persona_history(persona: &PersonaConfig) -> Vec<ChatMessage> {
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

fn get_db_messages_as_chat(
    db: &DbConnection,
    conversation_id: &str,
    context_manager: &ContextManager,
) -> Result<Vec<ChatMessage>> {
    let db_messages = db.get_recent_messages(conversation_id, context_manager.max_history())?;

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

async fn maybe_update_memory(
    base_config: &BaseConfig,
    memory_manager: &MemoryManager,
    db: &DbConnection,
    conversation_id: &str,
    user_msg: &str,
    assistant_msg: &str,
) {
    use crate::config::CompressionMode;

    if let CompressionMode::Summary = base_config.context.compression_mode
        && let Ok(Some(current_memory)) = memory_manager.get_memory(db, conversation_id)
    {
        let new_length = current_memory.len() + user_msg.len() + assistant_msg.len();
        if new_length > 4096 {
            let _summary_prompt = memory_manager
                .build_summary_prompt(&format!("用户: {}\n助手: {}", user_msg, assistant_msg));
            info!("需要更新会话记忆，当前长度: {}", current_memory.len());
        }
    }
}

pub fn get_conversation_id(msg: &Message) -> String {
    if msg.group_id != 0 {
        format!("group:{}", msg.group_id)
    } else {
        format!("private:{}", msg.user_id)
    }
}

fn get_reply_message_content(db: &DbConnection, message_id: i64) -> Result<Option<String>> {
    let conn = db.get_connection();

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

async fn download_and_encode_image(url: &str) -> Result<String> {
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
