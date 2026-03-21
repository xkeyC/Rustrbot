use std::sync::Arc;

use async_trait::async_trait;

use super::command::{Command, CommandResult};
use super::event::EventContext;
use crate::config::AdminConfig;
use crate::tools::ToolManager;

/// Tools management command
pub struct ToolsCommand {
    tool_manager: Arc<ToolManager>,
    admin_config: AdminConfig,
}

impl ToolsCommand {
    pub fn new(tool_manager: Arc<ToolManager>, admin_config: AdminConfig) -> Self {
        Self {
            tool_manager,
            admin_config,
        }
    }

    /// Check if user is admin
    fn is_admin(&self, user_id: i64) -> bool {
        let user_id_str = user_id.to_string();
        self.admin_config
            .admin_ids
            .iter()
            .any(|id| id == &user_id_str)
    }

    /// Handle tools list command
    async fn handle_list(&self, event_ctx: &EventContext) -> CommandResult {
        let grouped = self.tool_manager.list_tools_grouped().await;

        if grouped.is_empty() {
            event_ctx.send_message("当前没有注册的工具。").await;
            return Ok(true);
        }

        let mut msg = String::from("已注册的工具:\n");
        for (group, tools) in &grouped {
            msg.push_str(&format!("\n[{}]\n", group));
            for tool in tools {
                let status = if tool.active { "+" } else { "-" };
                let admin_tag = if tool.admin_only { " [管理员]" } else { "" };
                msg.push_str(&format!("  {} {}{}\n", status, tool.name, admin_tag));
            }
        }

        event_ctx.send_message(&msg).await;
        Ok(true)
    }

    /// Handle tools enable command
    async fn handle_enable(&self, args: &[&str], event_ctx: &EventContext) -> CommandResult {
        if args.is_empty() {
            event_ctx
                .send_message("用法:\n  /tools enable <工具名> - 启用单个工具\n  /tools enable --group <组名> - 启用整个工具组")
                .await;
            return Ok(true);
        }

        // Check for group mode
        if args[0] == "--group" || args[0] == "-g" {
            if args.len() < 2 {
                event_ctx
                    .send_message("用法: /tools enable --group <组名>")
                    .await;
                return Ok(true);
            }
            let group_name = args[1];
            match self.tool_manager.set_group_enabled(group_name, true).await {
                Ok(count) => {
                    event_ctx
                        .send_message(&format!("已启用工具组 {}: {} 个工具", group_name, count))
                        .await;
                }
                Err(e) => {
                    event_ctx
                        .send_message(&format!("启用工具组失败: {}", e))
                        .await;
                }
            }
        } else {
            let tool_name = args[0];
            match self.tool_manager.enable_tool(tool_name).await {
                Ok(true) => {
                    event_ctx
                        .send_message(&format!("已启用工具: {}", tool_name))
                        .await;
                }
                Ok(false) => {
                    event_ctx
                        .send_message(&format!("未找到工具: {}", tool_name))
                        .await;
                }
                Err(e) => {
                    event_ctx
                        .send_message(&format!("启用工具失败: {}", e))
                        .await;
                }
            }
        }

        Ok(true)
    }

    /// Handle tools disable command
    async fn handle_disable(&self, args: &[&str], event_ctx: &EventContext) -> CommandResult {
        if args.is_empty() {
            event_ctx
                .send_message("用法:\n  /tools disable <工具名> - 禁用单个工具\n  /tools disable --group <组名> - 禁用整个工具组")
                .await;
            return Ok(true);
        }

        // Check for group mode
        if args[0] == "--group" || args[0] == "-g" {
            if args.len() < 2 {
                event_ctx
                    .send_message("用法: /tools disable --group <组名>")
                    .await;
                return Ok(true);
            }
            let group_name = args[1];
            match self.tool_manager.set_group_enabled(group_name, false).await {
                Ok(count) => {
                    event_ctx
                        .send_message(&format!("已禁用工具组 {}: {} 个工具", group_name, count))
                        .await;
                }
                Err(e) => {
                    event_ctx
                        .send_message(&format!("禁用工具组失败: {}", e))
                        .await;
                }
            }
        } else {
            let tool_name = args[0];
            match self.tool_manager.disable_tool(tool_name).await {
                Ok(true) => {
                    event_ctx
                        .send_message(&format!("已禁用工具: {}", tool_name))
                        .await;
                }
                Ok(false) => {
                    event_ctx
                        .send_message(&format!("未找到工具: {}", tool_name))
                        .await;
                }
                Err(e) => {
                    event_ctx
                        .send_message(&format!("禁用工具失败: {}", e))
                        .await;
                }
            }
        }

        Ok(true)
    }

    /// Handle tools admin-only command
    async fn handle_admin_only(&self, args: &[&str], event_ctx: &EventContext) -> CommandResult {
        if args.len() < 2 {
            event_ctx
                .send_message(
                    "用法:\n  /tools admin <工具名> <true|false> - 设置工具权限\n  /tools admin --group <组名> <true|false> - 设置工具组权限",
                )
                .await;
            return Ok(true);
        }

        // Check for group mode
        if args[0] == "--group" || args[0] == "-g" {
            if args.len() < 3 {
                event_ctx
                    .send_message("用法: /tools admin --group <组名> <true|false>")
                    .await;
                return Ok(true);
            }
            let group_name = args[1];
            let admin_only = matches!(args[2].to_lowercase().as_str(), "true" | "yes" | "1");

            match self
                .tool_manager
                .set_group_admin_only(group_name, admin_only)
                .await
            {
                Ok(count) => {
                    let status = if admin_only {
                        "仅管理员"
                    } else {
                        "所有人"
                    };
                    event_ctx
                        .send_message(&format!(
                            "工具组 {} 现在{}可用 ({} 个工具)",
                            group_name, status, count
                        ))
                        .await;
                }
                Err(e) => {
                    event_ctx
                        .send_message(&format!("设置工具组权限失败: {}", e))
                        .await;
                }
            }
        } else {
            let tool_name = args[0];
            let admin_only = matches!(args[1].to_lowercase().as_str(), "true" | "yes" | "1");

            match self
                .tool_manager
                .set_admin_only(tool_name, admin_only)
                .await
            {
                Ok(true) => {
                    let status = if admin_only {
                        "仅管理员"
                    } else {
                        "所有人"
                    };
                    event_ctx
                        .send_message(&format!("工具 {} 现在{}可用", tool_name, status))
                        .await;
                }
                Ok(false) => {
                    event_ctx
                        .send_message(&format!("未找到工具: {}", tool_name))
                        .await;
                }
                Err(e) => {
                    event_ctx
                        .send_message(&format!("设置工具权限失败: {}", e))
                        .await;
                }
            }
        }

        Ok(true)
    }

    /// Handle tools reload command
    async fn handle_reload(&self, event_ctx: &EventContext) -> CommandResult {
        match self.tool_manager.reload().await {
            Ok(()) => {
                event_ctx.send_message("工具配置已重新加载。").await;
            }
            Err(e) => {
                event_ctx
                    .send_message(&format!("重新加载配置失败: {}", e))
                    .await;
            }
        }

        Ok(true)
    }

    /// Handle tools help command
    async fn handle_help(&self, event_ctx: &EventContext) -> CommandResult {
        let help = r#"工具管理命令:
  /tools - 显示所有已注册工具 (按组分类)
  /tools list - 显示所有已注册工具
  /tools enable <工具名> - 启用工具
  /tools enable --group <组名> - 启用整个工具组
  /tools disable <工具名> - 禁用工具
  /tools disable --group <组名> - 禁用整个工具组
  /tools admin <工具名> <true|false> - 设置工具权限
  /tools admin --group <组名> <true|false> - 设置工具组权限
  /tools reload - 重新加载工具配置
  /tools help - 显示此帮助信息

组名格式:
  mcp:<server_name> - MCP 服务器工具组
  builtin - 内置工具组"#;

        event_ctx.send_message(help).await;
        Ok(true)
    }
}

#[async_trait]
impl Command for ToolsCommand {
    fn name(&self) -> &str {
        "tools"
    }

    fn description(&self) -> &str {
        "管理 LLM 工具 (查看/启用/禁用/设为仅管理员使用)"
    }

    async fn execute(&self, args: &[&str], event_ctx: &EventContext) -> CommandResult {
        // Check if admin-only commands are requested
        let subcommand = args.first().map(|s| s.to_lowercase());
        let is_admin_cmd = matches!(
            subcommand.as_deref(),
            Some("enable") | Some("disable") | Some("admin") | Some("reload")
        );

        // Check admin permission for admin commands
        if is_admin_cmd && !self.is_admin(event_ctx.msg().user_id) {
            event_ctx
                .send_message("权限不足，此命令仅管理员可用。")
                .await;
            return Ok(true);
        }

        match subcommand.as_deref() {
            None | Some("list") => self.handle_list(event_ctx).await,
            Some("enable") => self.handle_enable(&args[1..], event_ctx).await,
            Some("disable") => self.handle_disable(&args[1..], event_ctx).await,
            Some("admin") => self.handle_admin_only(&args[1..], event_ctx).await,
            Some("reload") => self.handle_reload(event_ctx).await,
            Some("help") => self.handle_help(event_ctx).await,
            _ => {
                event_ctx
                    .send_message("未知的子命令，输入 /tools help 查看帮助。")
                    .await;
                Ok(true)
            }
        }
    }
}
