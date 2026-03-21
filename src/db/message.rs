use crate::db::DbConnection;
use crate::error::Result;
use tracing::info;

#[derive(Debug, Clone)]
pub struct Message {
    pub id: i64,
    pub conversation_id: String,
    pub role: String,
    pub content: Option<String>,
    pub raw: String,
    pub message_id: Option<i64>,
    pub user_id: Option<i64>,
    pub created_at: i64,
}

impl DbConnection {
    pub fn save_message(
        &self,
        conversation_id: &str,
        role: &str,
        content: Option<&str>,
        raw: &str,
        message_id: Option<i64>,
        user_id: Option<i64>,
    ) -> Result<i64> {
        let conn = self.get_connection();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        conn.execute(
            "INSERT INTO messages (conversation_id, role, content, raw, message_id, user_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            (conversation_id, role, content, raw, message_id, user_id, now),
        )?;

        let id = conn.last_insert_rowid();

        // 更新会话的 updated_at
        conn.execute(
            "UPDATE conversations SET updated_at = ?1 WHERE id = ?2",
            (now, conversation_id),
        )?;

        // 滚动删除：检查该会话消息数量，超过 10000 条时删除最旧的
        Self::trim_conversation_messages(&conn, conversation_id, 10000)?;

        Ok(id)
    }

    fn trim_conversation_messages(
        conn: &rusqlite::Connection,
        conversation_id: &str,
        max_messages: i64,
    ) -> Result<()> {
        // 获取该会话当前消息数量
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM messages WHERE conversation_id = ?1",
            [conversation_id],
            |row| row.get(0),
        )?;

        // 如果超过限制，删除最旧的消息
        if count > max_messages {
            let delete_count = count - max_messages;
            conn.execute(
                "DELETE FROM messages WHERE id IN (
                    SELECT id FROM messages 
                    WHERE conversation_id = ?1 
                    ORDER BY created_at ASC 
                    LIMIT ?2
                )",
                (conversation_id, delete_count),
            )?;
        }

        Ok(())
    }

    pub fn get_conversation_messages(
        &self,
        conversation_id: &str,
        limit: usize,
    ) -> Result<Vec<Message>> {
        let conn = self.get_connection();

        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, role, content, raw, message_id, user_id, created_at FROM messages WHERE conversation_id = ?1 ORDER BY created_at DESC LIMIT ?2"
        )?;

        let messages = stmt.query_map([conversation_id, limit.to_string().as_str()], |row| {
            Ok(Message {
                id: row.get(0)?,
                conversation_id: row.get(1)?,
                role: row.get(2)?,
                content: row.get(3)?,
                raw: row.get(4)?,
                message_id: row.get(5)?,
                user_id: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;

        let mut result = Vec::new();
        for msg in messages {
            result.push(msg?);
        }

        // 按时间正序排列
        result.reverse();

        Ok(result)
    }

    pub fn get_recent_messages(&self, conversation_id: &str, count: usize) -> Result<Vec<Message>> {
        let conn = self.get_connection();

        let mut stmt = conn.prepare(
            "SELECT id, conversation_id, role, content, raw, message_id, user_id, created_at FROM messages WHERE conversation_id = ?1 ORDER BY created_at DESC LIMIT ?2"
        )?;

        let messages = stmt.query_map([conversation_id, count.to_string().as_str()], |row| {
            Ok(Message {
                id: row.get(0)?,
                conversation_id: row.get(1)?,
                role: row.get(2)?,
                content: row.get(3)?,
                raw: row.get(4)?,
                message_id: row.get(5)?,
                user_id: row.get(6)?,
                created_at: row.get(7)?,
            })
        })?;

        let mut result = Vec::new();
        for msg in messages {
            result.push(msg?);
        }

        result.reverse();
        Ok(result)
    }

    pub fn verify_messages_schema(&self) -> Result<()> {
        info!("自检表: messages");
        self.check_table_exists("messages")?;
        self.check_table_columns(
            "messages",
            &[
                ("id", "INTEGER", true),
                ("conversation_id", "TEXT", true),
                ("role", "TEXT", true),
                ("content", "TEXT", false),
                ("raw", "TEXT", true),
                ("message_id", "INTEGER", false),
                ("user_id", "INTEGER", false),
                ("created_at", "INTEGER", true),
            ],
        )?;
        self.check_index_exists("idx_messages_conversation")?;
        self.check_index_exists("idx_messages_user")?;
        Ok(())
    }
}
