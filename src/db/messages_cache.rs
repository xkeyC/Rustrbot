use crate::db::DbConnection;
use crate::error::Result;
use tracing::info;

#[derive(Debug, Clone)]
pub struct CachedMessage {
    pub id: i64,
    pub session_id: String,
    pub user_id: i64,
    pub nickname: String,
    pub card: String,
    pub content: String,
    pub created_at: i64,
}

impl CachedMessage {
    pub fn display_name(&self) -> &str {
        if self.card.is_empty() {
            &self.nickname
        } else {
            &self.card
        }
    }
}

impl DbConnection {
    pub fn save_cached_message(
        &self,
        session_id: &str,
        user_id: i64,
        nickname: &str,
        card: &str,
        content: &str,
        max_per_session: usize,
    ) -> Result<i64> {
        let conn = self.get_connection();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        conn.execute(
            "INSERT INTO messages_cache (session_id, user_id, nickname, card, content, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            (session_id, user_id, nickname, card, content, now),
        )?;

        let id = conn.last_insert_rowid();

        // 滚动删除：超过 max_per_session 条时删除最旧的
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM messages_cache WHERE session_id = ?1",
            [session_id],
            |row| row.get(0),
        )?;

        if count > max_per_session as i64 {
            let delete_count = count - max_per_session as i64;
            conn.execute(
                "DELETE FROM messages_cache WHERE id IN (
                    SELECT id FROM messages_cache
                    WHERE session_id = ?1
                    ORDER BY created_at ASC
                    LIMIT ?2
                )",
                (session_id, delete_count),
            )?;
        }

        Ok(id)
    }

    pub fn get_cached_messages(
        &self,
        session_id: &str,
        count: usize,
    ) -> Result<Vec<CachedMessage>> {
        let conn = self.get_connection();

        let mut stmt = conn.prepare(
            "SELECT id, session_id, user_id, nickname, card, content, created_at
             FROM messages_cache
             WHERE session_id = ?1
             ORDER BY created_at DESC
             LIMIT ?2",
        )?;

        let messages = stmt.query_map([session_id, count.to_string().as_str()], |row| {
            Ok(CachedMessage {
                id: row.get(0)?,
                session_id: row.get(1)?,
                user_id: row.get(2)?,
                nickname: row.get(3)?,
                card: row.get(4)?,
                content: row.get(5)?,
                created_at: row.get(6)?,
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

    pub fn verify_messages_cache_schema(&self) -> Result<()> {
        info!("自检表: messages_cache");
        self.check_table_exists("messages_cache")?;
        self.check_table_columns(
            "messages_cache",
            &[
                ("id", "INTEGER", true),
                ("session_id", "TEXT", true),
                ("user_id", "INTEGER", true),
                ("nickname", "TEXT", true),
                ("card", "TEXT", true),
                ("content", "TEXT", true),
                ("created_at", "INTEGER", true),
            ],
        )?;
        self.check_index_exists("idx_messages_cache_session")?;
        Ok(())
    }
}
