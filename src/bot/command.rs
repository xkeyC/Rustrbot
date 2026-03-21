use anyhow::Result;
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Arc;
use tracing::error;

use super::event::EventContext;
use crate::error::Result as RustrResult;

pub type CommandResult = Result<bool>;

#[async_trait]
pub trait Command: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn admin_only(&self) -> bool {
        false
    }
    async fn execute(&self, args: &[&str], event_ctx: &EventContext) -> CommandResult;
}

pub struct CommandRegistry {
    commands: HashMap<String, Arc<dyn Command>>,
    admin_ids: Vec<String>,
}

impl CommandRegistry {
    pub fn new(admin_ids: Vec<String>) -> Self {
        Self {
            commands: HashMap::new(),
            admin_ids,
        }
    }

    pub fn register(&mut self, command: Arc<dyn Command>) {
        let name = command.name().to_string();
        self.commands.insert(name, command);
    }

    pub fn get(&self, name: &str) -> Option<&Arc<dyn Command>> {
        self.commands.get(name)
    }

    pub fn has_command(&self, name: &str) -> bool {
        self.commands.contains_key(name)
    }

    pub fn list_commands(&self) -> Vec<(&str, &str)> {
        self.commands
            .iter()
            .map(|(name, cmd)| (name.as_str(), cmd.description()))
            .collect()
    }

    fn is_admin(&self, user_id: i64) -> bool {
        let user_id_str = user_id.to_string();
        self.admin_ids.iter().any(|id| id == &user_id_str)
    }
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::new(vec![])
    }
}

pub struct PingCommand;

#[async_trait]
impl Command for PingCommand {
    fn name(&self) -> &str {
        "ping"
    }

    fn description(&self) -> &str {
        "检查 bot 是否在线"
    }

    async fn execute(&self, _args: &[&str], event_ctx: &EventContext) -> CommandResult {
        event_ctx.send_message("pong").await;
        Ok(true)
    }
}

pub struct HelpCommand {
    commands: Vec<(String, String)>,
}

impl HelpCommand {
    pub fn new(registry: &CommandRegistry) -> Self {
        Self {
            commands: registry
                .list_commands()
                .into_iter()
                .map(|(n, d)| (n.to_string(), d.to_string()))
                .collect(),
        }
    }
}

#[async_trait]
impl Command for HelpCommand {
    fn name(&self) -> &str {
        "help"
    }

    fn description(&self) -> &str {
        "显示帮助信息"
    }

    async fn execute(&self, _args: &[&str], event_ctx: &EventContext) -> CommandResult {
        let mut help = String::from("可用指令:\n");
        for (name, desc) in &self.commands {
            help.push_str(&format!("  {} - {}\n", name, desc));
        }

        event_ctx.send_message(&help).await;
        Ok(true)
    }
}

pub async fn handle(
    registry: &CommandRegistry,
    content: &str,
    event_ctx: &EventContext,
) -> RustrResult<bool> {
    let parts: Vec<&str> = content.splitn(2, ' ').collect();
    let cmd_name = parts[0].to_lowercase();
    let args = if parts.len() > 1 { parts[1] } else { "" };

    if let Some(cmd) = registry.get(&cmd_name) {
        if cmd.admin_only() && !registry.is_admin(event_ctx.msg().user_id) {
            event_ctx
                .send_message("权限不足，此命令仅管理员可用。")
                .await;
            return Ok(true);
        }

        let args_vec: Vec<&str> = if args.is_empty() {
            vec![]
        } else {
            args.split_whitespace().collect()
        };

        match cmd.execute(&args_vec, event_ctx).await {
            Ok(handled) => return Ok(handled),
            Err(e) => {
                error!("指令 {} 执行失败: {}", cmd_name, e);
                return Ok(false);
            }
        }
    }

    Ok(false)
}
