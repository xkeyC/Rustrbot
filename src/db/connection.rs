use crate::error::Result;
use rusqlite::Connection;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tracing::info;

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
                if let Some(version_str) = file_name.split('_').next() {
                    if let Ok(version) = version_str.parse::<i64>() {
                        let content = std::fs::read_to_string(&path)?;
                        migration_files.push((version, file_name.to_string(), content));
                    }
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
}
