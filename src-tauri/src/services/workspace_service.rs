use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::database::migration::migrate;
use crate::errors::{AppError, AppResult};

pub const META_WORKSPACE_ID: &str = "workspace_id";
pub const META_WORKSPACE_NAME: &str = "workspace_name";
pub const META_CREATED_AT: &str = "created_at";
pub const META_UPDATED_AT: &str = "updated_at";
pub const META_SCHEMA_VERSION: &str = "schema_version";
pub const META_AGENT_ENABLED: &str = "agent_enabled";

/// 工作空间目录内的 workspace.json，用于识别工作空间、方便迁移和恢复。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceManifest {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub created_at: i64,
    pub database: String,
}

pub const MANIFEST_FILE: &str = "workspace.json";
pub const DATABASE_FILE: &str = "workspace.db";
pub const MANIFEST_VERSION: u32 = 1;

pub fn read_meta_map(conn: &Connection) -> AppResult<HashMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM workspace_meta")?;
    let rows = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    Ok(rows)
}

pub fn get_meta_value(conn: &Connection, key: &str) -> AppResult<Option<String>> {
    use rusqlite::OptionalExtension;
    let value = conn
        .query_row(
            "SELECT value FROM workspace_meta WHERE key = ?1",
            rusqlite::params![key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(value)
}

pub fn set_meta_value(conn: &Connection, key: &str, value: &str) -> AppResult<()> {
    conn.execute(
        "INSERT INTO workspace_meta (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        rusqlite::params![key, value],
    )?;
    Ok(())
}

/// 初始化新工作空间数据库：执行迁移并写入 workspace_meta。
pub fn initialize_workspace_db(
    conn: &mut Connection,
    workspace_id: &str,
    name: &str,
    created_at: i64,
    db_path: &Path,
) -> AppResult<()> {
    migrate(conn, Some(db_path))?;
    let now = crate::utils::now_ms();
    set_meta_value(conn, META_WORKSPACE_ID, workspace_id)?;
    set_meta_value(conn, META_WORKSPACE_NAME, name)?;
    set_meta_value(conn, META_CREATED_AT, &created_at.to_string())?;
    set_meta_value(conn, META_UPDATED_AT, &now.to_string())?;
    set_meta_value(
        conn,
        META_SCHEMA_VERSION,
        &crate::database::latest_version().to_string(),
    )?;
    set_meta_value(conn, META_AGENT_ENABLED, "1")?;
    Ok(())
}

/// 原子写入 JSON 文件：先写同目录临时文件并刷盘，再重命名替换。
pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let content = serde_json::to_string_pretty(value)?;
    let tmp_path = path.with_extension("json.tmp");
    {
        use std::io::Write;
        let mut file = std::fs::File::create(&tmp_path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
    }
    std::fs::rename(&tmp_path, path)?;
    Ok(())
}

pub fn manifest_path(workspace_dir: &Path) -> PathBuf {
    workspace_dir.join(MANIFEST_FILE)
}

pub fn read_manifest(workspace_dir: &Path) -> AppResult<Option<WorkspaceManifest>> {
    let path = manifest_path(workspace_dir);
    if !path.exists() {
        return Ok(None);
    }
    let content = std::fs::read_to_string(&path)?;
    let manifest: WorkspaceManifest = serde_json::from_str(&content).map_err(|e| {
        AppError::WorkspaceInvalid(format!("workspace.json 解析失败：{e}"))
    })?;
    if manifest.version != MANIFEST_VERSION {
        return Err(AppError::WorkspaceInvalid(format!(
            "不支持的 workspace.json 版本：{}",
            manifest.version
        )));
    }
    Ok(Some(manifest))
}

pub fn write_manifest(workspace_dir: &Path, manifest: &WorkspaceManifest) -> AppResult<()> {
    write_json_atomic(&manifest_path(workspace_dir), manifest)
}

/// 读取数据库内的 workspace_id，用于打开 / 重定位 / 恢复时校验。
pub fn read_db_workspace_id(conn: &Connection) -> AppResult<Option<String>> {
    // workspace_meta 可能不存在（例如非法数据库），此时视为无效。
    let exists: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'workspace_meta'",
        [],
        |row| row.get(0),
    )?;
    if exists == 0 {
        return Ok(None);
    }
    get_meta_value(conn, META_WORKSPACE_ID)
}
