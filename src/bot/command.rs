use std::collections::HashMap;
use std::sync::Arc;
use runbot::prelude::*;
use async_trait::async_trait;
use anyhow::Result;

pub type CommandResult = Result<bool>;

#[async_trait]
pub trait Command: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    async fn execute(&self, args: &[&str], msg: &Message, bot_ctx: Arc<BotContext>) -> CommandResult;
}

pub struct CommandRegistry {
    commands: HashMap<String, Arc<dyn Command>>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self {
            commands: HashMap::new(),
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
}

impl Default for CommandRegistry {
    fn default() -> Self {
        Self::new()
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

    async fn execute(&self, _args: &[&str], msg: &Message, bot_ctx: Arc<BotContext>) -> CommandResult {
        let target_id = if msg.group_id != 0 {
            msg.group_id
        } else {
            msg.user_id
        };

        match msg.message_type {
            MessageType::Group => {
                bot_ctx.send_group_message(target_id, "pong").await?;
            }
            MessageType::Private => {
                bot_ctx.send_private_message(target_id, "pong").await?;
            }
            _ => return Ok(false),
        }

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

    async fn execute(&self, _args: &[&str], msg: &Message, bot_ctx: Arc<BotContext>) -> CommandResult {
        let mut help = String::from("可用指令:\n");
        for (name, desc) in &self.commands {
            help.push_str(&format!("  {} - {}\n", name, desc));
        }

        let target_id = if msg.group_id != 0 {
            msg.group_id
        } else {
            msg.user_id
        };

        match msg.message_type {
            MessageType::Group => {
                bot_ctx.send_group_message(target_id, help).await?;
            }
            MessageType::Private => {
                bot_ctx.send_private_message(target_id, help).await?;
            }
            _ => return Ok(false),
        }

        Ok(true)
    }
}
