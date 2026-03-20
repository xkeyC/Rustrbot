use runbot::prelude::*;
use runbot::re_export::anyhow::Result;
use runbot::re_export::tokio;
use runbot::re_export::tracing::info;
use std::sync::Arc;
use tracing_subscriber::{fmt, EnvFilter};

#[tokio::main]
async fn main() {
    fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("debug,runbot=off"))
        )
        .init();
    let server = BotServerBuilder::new()
        .bind("0.0.0.0:39393")
        .add_processor(LOG_POST_PROCESSOR_FN)
        .build()
        .unwrap();
    loop_server(server).await.unwrap();
}

#[processor]
pub async fn log_post_processor_fn(_bot_ctx: Arc<BotContext>, post: &Post) -> Result<bool> {
    match post {
        Post::Message(msg) => {
            info!("[Message] user_id: {}, message: {:?}", msg.user_id, msg.raw_message);
        }
        Post::Notice(notice) => {
            info!("[Notice] {:?}", notice);
        }
        Post::Request(req) => {
            info!("[Request] {:?}", req);
        }
        Post::MetaEvent(meta) => {
            // info!("[MetaEvent] {:?}", meta);
        }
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
