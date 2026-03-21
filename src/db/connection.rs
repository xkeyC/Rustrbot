use crate::error::Result;
use crate::error::RustrbotError;
use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tracing::info;

pub(crate) struct ColumnInfo {
    pub(crate) name: String,
    pub(crate) _type: String,
    pub(crate) notnull: bool,
    pub(crate) pk: bool,
}

#[derive(Clone)]
pub struct DbConnection {
    conn: Arc<Mutex<Connection>>,
}

impl DbConnection {
    pub fn new(data_dir: &Path) -> Result<Self> {
        if !data_dir.exists() {
            std::fs::create_dir_all(data_dir)?;
            info!("创建数据目录: {:?}", data_dir);
        }

        let db_path = data_dir.join("rustrbot.db");
        let conn = Connection::open(&db_path)?;
        info!("数据库已打开: {:?}", db_path);

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };

        db.init_migrations_table()?;
        db.run_migrations()?;
        db.verify_schema()?;

        Ok(db)
    }

    fn init_migrations_table(&self) -> Result<()> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS _migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                executed_at INTEGER NOT NULL
            );",
        )?;
        Ok(())
    }

    fn get_current_version(&self) -> Result<i64> {
        let conn = self.conn.lock().unwrap();
        let version: i64 = conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM _migrations",
            [],
            |row| row.get(0),
        )?;
        Ok(version)
    }

    fn run_migrations(&self) -> Result<()> {
        let migrations_dir = Path::new("migrations");
        if !migrations_dir.exists() {
            info!("migrations 目录不存在，跳过迁移");
            return Ok(());
        }

        let current_version = self.get_current_version()?;
        info!("当前数据库版本: {}", current_version);

        let mut migration_files: Vec<(i64, String, String)> = Vec::new();

        for entry in std::fs::read_dir(migrations_dir)? {
            let entry = entry?;
            let path = entry.path();

            if path.extension().and_then(|s| s.to_str()) != Some("sql") {
                continue;
            }

            if let Some(file_name) = path.file_stem().and_then(|s| s.to_str()) {
                // 解析版本号，格式: 001_init -> 1
                if let Some(version_str) = file_name.split('_').next()
                    && let Ok(version) = version_str.parse::<i64>()
                {
                    let content = std::fs::read_to_string(&path)?;
                    migration_files.push((version, file_name.to_string(), content));
                }
            }
        }

        // 按版本号排序
        migration_files.sort_by_key(|(v, _, _)| *v);

        let mut executed_count = 0;

        for (version, name, sql) in migration_files {
            if version <= current_version {
                continue;
            }

            info!("执行迁移: {} (版本 {})", name, version);

            let conn = self.conn.lock().unwrap();

            conn.execute_batch("BEGIN TRANSACTION;")?;

            match conn.execute_batch(&sql) {
                Ok(_) => {
                    let now = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs() as i64;

                    conn.execute(
                        "INSERT INTO _migrations (version, name, executed_at) VALUES (?1, ?2, ?3)",
                        (version, &name, now),
                    )?;
                    conn.execute_batch("COMMIT;")?;
                    info!("迁移 {} 完成", name);
                    executed_count += 1;
                }
                Err(e) => {
                    conn.execute_batch("ROLLBACK;")?;
                    return Err(e.into());
                }
            }
        }

        if executed_count == 0 {
            info!("数据库已是最新版本");
        } else {
            info!("共执行 {} 个迁移", executed_count);
        }

        Ok(())
    }

    pub fn get_connection(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap()
    }

    // ── 通用 schema 校验工具 ─────────────────────────────────────

    pub(crate) fn verify_schema(&self) -> Result<()> {
        info!("开始数据库结构自检...");
        self.verify_conversations_schema()?;
        self.verify_messages_schema()?;
        self.verify_conversation_memory_schema()?;
        self.verify_messages_cache_schema()?;
        info!("数据库结构自检通过");
        Ok(())
    }

    pub(crate) fn get_table_columns(&self, table: &str) -> Result<Vec<ColumnInfo>> {
        let conn = self.get_connection();

        let mut stmt = conn.prepare(&format!("PRAGMA table_info({})", table))?;
        let cols = stmt.query_map([], |row| {
            Ok(ColumnInfo {
                name: row.get::<_, String>(1)?,
                _type: row.get::<_, String>(2)?.to_uppercase(),
                notnull: row.get::<_, i64>(3)? != 0 || row.get::<_, i64>(5)? != 0,
                pk: row.get::<_, i64>(5)? != 0,
            })
        })?;

        let mut result = Vec::new();
        for col in cols {
            result.push(col?);
        }

        if result.is_empty() {
            return Err(RustrbotError::Config(format!(
                "数据库表 '{}' 不存在，迁移可能未正确执行。请删除 data/rustrbot.db 后重启。",
                table,
            )));
        }

        Ok(result)
    }

    pub(crate) fn check_table_exists(&self, table: &str) -> Result<()> {
        let conn = self.get_connection();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [table],
            |row| row.get(0),
        )?;

        if count == 0 {
            return Err(RustrbotError::Config(format!(
                "数据库表 '{}' 不存在，迁移可能未正确执行。请删除 data/rustrbot.db 后重启。",
                table,
            )));
        }

        Ok(())
    }

    pub(crate) fn check_table_columns(
        &self,
        table: &str,
        expected: &[(&str, &str, bool)],
    ) -> Result<()> {
        let actual = self.get_table_columns(table)?;

        for (exp_name, exp_type, exp_notnull) in expected {
            match actual.iter().find(|c| c.name == *exp_name) {
                None => {
                    return Err(RustrbotError::Config(format!(
                        "表 '{}' 缺少列 '{}'，数据库结构与代码版本不匹配。请删除 data/rustrbot.db 后重启。",
                        table, exp_name,
                    )));
                }
                Some(col) => {
                    let actual_type = col._type.clone();
                    let expected_type = exp_type.to_uppercase();
                    let type_ok = actual_type == expected_type
                        || (expected_type == "TEXT"
                            && (actual_type == "VARCHAR" || actual_type == "TEXT"))
                        || (expected_type == "INTEGER" && actual_type == "INTEGER");

                    if !type_ok {
                        return Err(RustrbotError::Config(format!(
                            "表 '{}' 列 '{}' 类型不匹配: 期望 '{}', 实际 '{}'。数据库结构与代码版本不匹配。",
                            table, exp_name, expected_type, actual_type,
                        )));
                    }

                    if *exp_notnull && !col.notnull {
                        return Err(RustrbotError::Config(format!(
                            "表 '{}' 列 '{}' 应为 NOT NULL，但实际为可空。数据库结构与代码版本不匹配。",
                            table, exp_name,
                        )));
                    }
                }
            }
        }

        Ok(())
    }

    pub(crate) fn check_index_exists(&self, index: &str) -> Result<()> {
        let conn = self.get_connection();
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = ?1",
            [index],
            |row| row.get(0),
        )?;

        if count == 0 {
            return Err(RustrbotError::Config(format!(
                "索引 '{}' 不存在，数据库结构与代码版本不匹配。请删除 data/rustrbot.db 后重启。",
                index,
            )));
        }

        Ok(())
    }
}
