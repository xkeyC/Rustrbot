use async_trait::async_trait;
use runbot::prelude::*;
use runbot::re_export::tokio;
use runbot::re_export::tracing::{error, info};
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::{EnvFilter, fmt};

mod bot;
mod config;
mod db;
mod error;
mod llm;
mod tools;

use bot::{CommandRegistry, MessageHandler, PingCommand};
use config::ConfigLoader;
use db::DbConnection;

struct Args {
    config_dir: PathBuf,
    data_dir: PathBuf,
}

fn parse_args() -> Args {
    let mut args = std::env::args();
    let mut config_dir = PathBuf::from("config");
    let mut data_dir = PathBuf::from("data");

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--config-dir" | "-c" => {
                if let Some(path) = args.next() {
                    config_dir = PathBuf::from(path);
                }
            }
            "--data-dir" | "-d" => {
                if let Some(path) = args.next() {
                    data_dir = PathBuf::from(path);
                }
            }
            _ => {}
        }
    }

    Args { config_dir, data_dir }
}

struct RustrbotMessageProcessor {
    handler: Arc<MessageHandler>,
}

impl std::fmt::Debug for RustrbotMessageProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RustrbotMessageProcessor").finish()
    }
}

impl RustrbotMessageProcessor {
    fn new(handler: Arc<MessageHandler>) -> Self {
        Self { handler }
    }
}

#[async_trait]
impl MessageProcessor for RustrbotMessageProcessor {
    fn id(&self) -> &'static str {
        "rustrbot_message_processor"
    }

    async fn process_message(
        &self,
        bot_ctx: Arc<BotContext>,
        msg: &Message,
    ) -> anyhow::Result<bool> {
        match self.handler.on_message(bot_ctx.clone(), msg).await {
            Ok(handled) => Ok(handled),
            Err(e) => {
                error!("处理消息失败: {}", e);
                Ok(false)
            }
        }
    }
}

struct LogPostProcessor;

impl std::fmt::Debug for LogPostProcessor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LogPostProcessor").finish()
    }
}

#[async_trait]
impl PostProcessor for LogPostProcessor {
    fn id(&self) -> &'static str {
        "log_post_processor"
    }

    async fn process_post(&self, _bot_ctx: Arc<BotContext>, post: &Post) -> anyhow::Result<bool> {
        match post {
            Post::Message(msg) => {
                info!(
                    "[Message] user_id: {}, message: {:?}",
                    msg.user_id, msg.raw_message
                );
            }
            Post::Notice(notice) => {
                info!("[Notice] {:?}", notice);
            }
            Post::Request(req) => {
                info!("[Request] {:?}", req);
            }
            Post::MetaEvent(_meta) => {}
            Post::Response(resp) => {
                info!("[Response] {:?}", resp);
            }
            Post::MessageSent(msg) => {
                info!("[MessageSent] {:?}", msg);
            }
            Post::Unknown(value) => {
                info!("[Unknown] {:?}", value);
            }
        }
        Ok(false)
    }
}

#[tokio::main]
async fn main() {
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,runbot=off")),
        )
        .init();

    let args = parse_args();

    let config_loader = ConfigLoader::new(&args.config_dir);

    let (base_config, llm_config, personas) = match config_loader.load_all() {
        Ok(configs) => configs,
        Err(e) => {
            error!("加载配置失败: {}", e);
            return;
        }
    };

    let db = match DbConnection::new(&args.data_dir) {
        Ok(db) => db,
        Err(e) => {
            error!("初始化数据库失败: {}", e);
            return;
        }
    };

    let mut command_registry = CommandRegistry::new(base_config.admin.admin_ids.clone());
    command_registry.register(Arc::new(PingCommand));

    let handler = match MessageHandler::new(
        base_config.clone(),
        llm_config,
        personas,
        db,
        command_registry,
        &args.config_dir,
        &args.data_dir,
    )
    .await
    {
        Ok(h) => Arc::new(h),
        Err(e) => {
            error!("初始化消息处理器失败: {}", e);
            return;
        }
    };

    let message_processor: Box<dyn MessageProcessor> =
        Box::new(RustrbotMessageProcessor::new(handler.clone()));
    let log_processor: Box<dyn PostProcessor> = Box::new(LogPostProcessor);

    let server = BotServerBuilder::new()
        .bind(format!(
            "{}:{}",
            base_config.server.host, base_config.server.port
        ))
        .add_processor(log_processor)
        .add_processor(message_processor)
        .build()
        .unwrap();

    info!(
        "Rustrbot 启动成功，监听 {}:{}",
        base_config.server.host, base_config.server.port
    );
    loop_server(server).await.unwrap();
}
