use crate::db::DbConnection;
use crate::error::Result;
use tracing::info;

pub struct MemoryManager {
    max_length: usize,
}

impl MemoryManager {
    pub fn new(max_length: usize) -> Self {
        Self { max_length }
    }

    pub fn get_memory(&self, db: &DbConnection, conversation_id: &str) -> Result<Option<String>> {
        let conn = db.get_connection();

        let result: std::result::Result<String, _> = conn.query_row(
            "SELECT content FROM conversation_memory WHERE conversation_id = ?1",
            [conversation_id],
            |row| row.get(0),
        );

        match result {
            Ok(content) => {
                if content.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(content))
                }
            }
            Err(_) => Ok(None),
        }
    }

    pub fn update_memory(
        &self,
        db: &DbConnection,
        conversation_id: &str,
        memory: &str,
    ) -> Result<()> {
        let conn = db.get_connection();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        conn.execute(
            "INSERT INTO conversation_memory (conversation_id, content, updated_at) 
             VALUES (?1, ?2, ?3)
             ON CONFLICT(conversation_id) 
             DO UPDATE SET content = ?2, updated_at = ?3",
            (conversation_id, memory, now),
        )?;

        info!(
            "更新会话 {} 的记忆 ({} 字符)",
            conversation_id,
            memory.len()
        );
        Ok(())
    }

    pub fn truncate_memory(&self, memory: &str) -> String {
        if memory.len() <= self.max_length {
            return memory.to_string();
        }

        let mut truncated = memory.chars().take(self.max_length).collect::<String>();

        if let Some(last_newline) = truncated.rfind('\n') {
            truncated.truncate(last_newline);
        }

        truncated.push_str("\n...(已截断)");
        truncated
    }

    pub fn build_summary_prompt(&self, recent_messages: &str) -> String {
        format!(
            r#"请根据以下对话历史，生成一个简洁的会话总结。总结应包含：
1. 对话的核心主题和关键信息
2. 用户的主要需求或问题
3. 已得出的结论或解决方案
4. 需要记住的重要细节（如用户名、偏好、项目信息等）

请用中文总结，控制在 4096 字符以内。

对话历史：
{}"#,
            recent_messages
        )
    }
}
