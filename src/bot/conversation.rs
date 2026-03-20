use crate::config::BaseConfig;
use crate::db::DbConnection;

pub struct ConversationManager {
    db: DbConnection,
    config: BaseConfig,
}

impl ConversationManager {
    pub fn new(db: DbConnection, config: BaseConfig) -> Self {
        Self { db, config }
    }

    pub fn get_conversation_id(&self, user_id: i64, group_id: Option<i64>) -> String {
        if let Some(gid) = group_id {
            format!("group:{}", gid)
        } else {
            format!("private:{}", user_id)
        }
    }
}
