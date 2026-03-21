use std::sync::Arc;

use async_trait::async_trait;

use super::command::{Command, CommandResult};
use super::event::EventContext;
use crate::tools::ToolManager;

pub struct AdminCommand {
    tool_manager: Arc<ToolManager>,
}

impl AdminCommand {
    pub fn new(tool_manager: Arc<ToolManager>) -> Self {
        Self { tool_manager }
    }

    async fn handle_tools_list(&self, event_ctx: &EventContext) -> CommandResult {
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

    async fn handle_tools_enable(&self, args: &[&str], event_ctx: &EventContext) -> CommandResult {
        if args.is_empty() {
            event_ctx
                .send_message("用法:\n  /admin tools enable <工具名> - 启用单个工具\n  /admin tools enable --group <组名> - 启用整个工具组")
                .await;
            return Ok(true);
        }

        if args[0] == "--group" || args[0] == "-g" {
            if args.len() < 2 {
                event_ctx
                    .send_message("用法: /admin tools enable --group <组名>")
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

    async fn handle_tools_disable(&self, args: &[&str], event_ctx: &EventContext) -> CommandResult {
        if args.is_empty() {
            event_ctx
                .send_message("用法:\n  /admin tools disable <工具名> - 禁用单个工具\n  /admin tools disable --group <组名> - 禁用整个工具组")
                .await;
            return Ok(true);
        }

        if args[0] == "--group" || args[0] == "-g" {
            if args.len() < 2 {
                event_ctx
                    .send_message("用法: /admin tools disable --group <组名>")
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

    async fn handle_tools_admin_only(
        &self,
        args: &[&str],
        event_ctx: &EventContext,
    ) -> CommandResult {
        if args.len() < 2 {
            event_ctx
                .send_message(
                    "用法:\n  /admin tools admin <工具名> <true|false> - 设置工具权限\n  /admin tools admin --group <组名> <true|false> - 设置工具组权限",
                )
                .await;
            return Ok(true);
        }

        if args[0] == "--group" || args[0] == "-g" {
            if args.len() < 3 {
                event_ctx
                    .send_message("用法: /admin tools admin --group <组名> <true|false>")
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

    async fn handle_tools_reload(&self, event_ctx: &EventContext) -> CommandResult {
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

    async fn handle_tools_help(&self, event_ctx: &EventContext) -> CommandResult {
        let help = r#"管理命令:
  /admin tools - 显示所有已注册工具 (按组分类)
  /admin tools list - 显示所有已注册工具
  /admin tools enable <工具名> - 启用工具
  /admin tools enable --group <组名> - 启用整个工具组
  /admin tools disable <工具名> - 禁用工具
  /admin tools disable --group <组名> - 禁用整个工具组
  /admin tools admin <工具名> <true|false> - 设置工具权限
  /admin tools admin --group <组名> <true|false> - 设置工具组权限
  /admin tools reload - 重新加载工具配置
  /admin tools help - 显示此帮助信息

组名格式:
  mcp:<server_name> - MCP 服务器工具组
  builtin - 内置工具组"#;

        event_ctx.send_message(help).await;
        Ok(true)
    }
}

#[async_trait]
impl Command for AdminCommand {
    fn name(&self) -> &str {
        "admin"
    }

    fn description(&self) -> &str {
        "管理员命令 (仅管理员可用)"
    }

    fn admin_only(&self) -> bool {
        true
    }

    async fn execute(&self, args: &[&str], event_ctx: &EventContext) -> CommandResult {
        let subcommand = args.first().map(|s| s.to_lowercase());

        match subcommand.as_deref() {
            Some("tools") | Some("t") => {
                let tools_args = if args.len() > 1 { &args[1..] } else { &[] };
                let tools_subcmd = tools_args.first().map(|s| s.to_lowercase());

                match tools_subcmd.as_deref() {
                    None | Some("list") | Some("l") => self.handle_tools_list(event_ctx).await,
                    Some("enable") | Some("e") => {
                        self.handle_tools_enable(&tools_args[1..], event_ctx).await
                    }
                    Some("disable") | Some("d") => {
                        self.handle_tools_disable(&tools_args[1..], event_ctx).await
                    }
                    Some("admin") | Some("a") => {
                        self.handle_tools_admin_only(&tools_args[1..], event_ctx)
                            .await
                    }
                    Some("reload") | Some("r") => self.handle_tools_reload(event_ctx).await,
                    Some("help") | Some("h") => self.handle_tools_help(event_ctx).await,
                    _ => {
                        event_ctx
                            .send_message("未知的子命令，输入 /admin tools help 查看帮助。")
                            .await;
                        Ok(true)
                    }
                }
            }
            Some("help") | Some("h") => self.handle_tools_help(event_ctx).await,
            _ => {
                event_ctx
                    .send_message("用法: /admin tools <子命令>\n输入 /admin tools help 查看帮助。")
                    .await;
                Ok(true)
            }
        }
    }
}
