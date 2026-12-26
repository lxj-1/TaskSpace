use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, Transaction, TransactionBehavior};
use uuid::Uuid;

use crate::errors::{AppError, AppResult};

/// 为数据库连接设置统一 PRAGMA：WAL、外键、Busy Timeout。
pub fn configure_connection(conn: &Connection) -> AppResult<()> {
    conn.busy_timeout(Duration::from_millis(5000))?;
    // PRAGMA journal_mode 返回一行结果，需要消费掉。
    let _mode: String = conn.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA synchronous = NORMAL;
         PRAGMA temp_store = MEMORY;",
    )?;
    Ok(())
}

pub fn open_connection(path: &Path) -> AppResult<Connection> {
    let conn = Connection::open(path)?;
    configure_connection(&conn)?;
    Ok(conn)
}

pub fn open_memory_connection() -> AppResult<Connection> {
    let conn = Connection::open_in_memory()?;
    configure_connection(&conn)?;
    Ok(conn)
}

/// 使用 SQLite Backup API 将源连接完整复制到目标文件。
/// 该方式对 WAL 模式下的数据库同样有效，不会出现只复制主文件导致的数据缺失。
pub fn backup_connection_to(src: &Connection, dest_path: &Path) -> AppResult<()> {
    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    if dest_path.exists() {
        std::fs::remove_file(dest_path)?;
    }
    let mut dest = Connection::open(dest_path)?;
    {
        let backup = rusqlite::backup::Backup::new(src, &mut dest)?;
        backup.run_to_completion(200, Duration::from_millis(2), None)?;
    }
    // 备份文件使用 DELETE 日志模式，单文件即可自包含。
    let _mode: String = dest.query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))?;
    Ok(())
}

/// 一个已打开工作空间的数据库句柄。
///
/// 内部持有单独的 `Connection`（受 `Mutex` 保护），所有业务操作串行执行；
/// 异步 Command 通过 `spawn_blocking` 调用这些同步方法，避免阻塞 Tauri 运行环境。
pub struct WorkspaceDb {
    workspace_id: Uuid,
    path: Option<PathBuf>,
    conn: Mutex<Connection>,
}

impl WorkspaceDb {
    pub fn open(workspace_id: Uuid, path: PathBuf) -> AppResult<Arc<Self>> {
        let conn = open_connection(&path)?;
        Ok(Arc::new(Self {
            workspace_id,
            path: Some(path),
            conn: Mutex::new(conn),
        }))
    }

    pub fn from_connection(workspace_id: Uuid, conn: Connection) -> Arc<Self> {
        Arc::new(Self {
            workspace_id,
            path: None,
            conn: Mutex::new(conn),
        })
    }

    pub fn workspace_id(&self) -> Uuid {
        self.workspace_id
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn lock_conn(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Internal("数据库连接锁已损坏".into()))
    }

    /// 在一个连接锁内执行操作。
    pub fn with_conn<T>(&self, f: impl FnOnce(&mut Connection) -> AppResult<T>) -> AppResult<T> {
        let mut guard = self.lock_conn()?;
        f(&mut guard)
    }

    /// 在一个数据库事务中执行操作。闭包返回 Err 时自动回滚。
    pub fn with_tx<T>(&self, f: impl FnOnce(&Transaction<'_>) -> AppResult<T>) -> AppResult<T> {
        let mut guard = self.lock_conn()?;
        let tx = guard.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = f(&tx)?;
        tx.commit()?;
        Ok(result)
    }
}
