use crate::db::DbConnection;
use crate::error::Result;
use tracing::info;

#[derive(Debug, Clone)]
pub struct Conversation {
    pub id: String,
    pub persona_id: Option<String>,
    pub current_provider: Option<String>,
    pub fallback_until: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl DbConnection {
    pub fn get_or_create_conversation(
        &self,
        conversation_id: &str,
        default_persona: &str,
    ) -> Result<Conversation> {
        let conn = self.get_connection();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        conn.execute(
            "INSERT OR IGNORE INTO conversations (id, persona_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4)",
            (conversation_id, default_persona, now, now),
        )?;

        let conversation = conn.query_row(
            "SELECT id, persona_id, current_provider, fallback_until, created_at, updated_at FROM conversations WHERE id = ?1",
            [conversation_id],
            |row| {
                Ok(Conversation {
                    id: row.get(0)?,
                    persona_id: row.get(1)?,
                    current_provider: row.get(2)?,
                    fallback_until: row.get(3)?,
                    created_at: row.get(4)?,
                    updated_at: row.get(5)?,
                })
            },
        )?;

        Ok(conversation)
    }

    pub fn update_conversation_provider(
        &self,
        conversation_id: &str,
        provider: &str,
        fallback_duration: u64,
    ) -> Result<()> {
        let conn = self.get_connection();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        let fallback_until = now + fallback_duration as i64;

        conn.execute(
            "UPDATE conversations SET current_provider = ?1, fallback_until = ?2, updated_at = ?3 WHERE id = ?4",
            (provider, fallback_until, now, conversation_id),
        )?;

        Ok(())
    }

    pub fn clear_conversation_fallback(&self, conversation_id: &str) -> Result<()> {
        let conn = self.get_connection();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        conn.execute(
            "UPDATE conversations SET current_provider = NULL, fallback_until = NULL, updated_at = ?1 WHERE id = ?2",
            (now, conversation_id),
        )?;

        Ok(())
    }

    pub fn get_conversation_fallback_provider(
        &self,
        conversation_id: &str,
    ) -> Result<Option<String>> {
        let conn = self.get_connection();

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;

        let result = conn.query_row(
            "SELECT current_provider, fallback_until FROM conversations WHERE id = ?1",
            [conversation_id],
            |row| {
                let provider: Option<String> = row.get(0)?;
                let fallback_until: Option<i64> = row.get(1)?;
                Ok((provider, fallback_until))
            },
        )?;

        match result {
            (Some(provider), Some(until)) if now < until => Ok(Some(provider)),
            _ => Ok(None),
        }
    }

    pub fn verify_conversations_schema(&self) -> Result<()> {
        info!("自检表: conversations");
        self.check_table_exists("conversations")?;
        self.check_table_columns(
            "conversations",
            &[
                ("id", "TEXT", true),
                ("persona_id", "TEXT", false),
                ("current_provider", "TEXT", false),
                ("fallback_until", "INTEGER", false),
                ("created_at", "INTEGER", true),
                ("updated_at", "INTEGER", true),
                ("deleted_at", "INTEGER", false),
            ],
        )?;
        self.check_index_exists("idx_conversations_deleted")?;
        Ok(())
    }

    pub fn verify_conversation_memory_schema(&self) -> Result<()> {
        info!("自检表: conversation_memory");
        self.check_table_exists("conversation_memory")?;
        self.check_table_columns(
            "conversation_memory",
            &[
                ("conversation_id", "TEXT", true),
                ("content", "TEXT", true),
                ("updated_at", "INTEGER", true),
            ],
        )?;
        Ok(())
    }
}
