use std::path::{Path, PathBuf};
use std::sync::Arc;

use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};

use crate::database::connection::{backup_connection_to, configure_connection, WorkspaceDb};
use crate::database::migration::{latest_version, migrate};
use crate::errors::{AppError, AppResult};
use crate::models::workspace::WorkspaceInfo;
use crate::services::workspace_service::{
    read_db_workspace_id, set_meta_value, write_manifest, WorkspaceManifest, DATABASE_FILE,
    MANIFEST_VERSION, META_SCHEMA_VERSION, META_UPDATED_AT,
};
use crate::database::repositories::attachment_repository;
use crate::services::attachment_service::{resolve_attachment_path, workspace_dir_of, ATTACHMENTS_DIR};
use crate::utils::now_ms;
use crate::workspace::manager::WorkspaceManager;
use crate::workspace::registry::WorkspaceEntry;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupVerification {
    pub valid: bool,
    pub message: String,
    pub workspace_id: Option<String>,
    pub workspace_name: Option<String>,
    pub schema_version: Option<i64>,
    pub created_at: Option<i64>,
    /// 备份包中附件元数据条数（旧版备份为 0）。
    pub attachment_count: i64,
    /// 备份包中缺失物理文件的附件原始文件名列表。
    pub missing_attachments: Vec<String>,
}

struct BackupMeta {
    workspace_id: String,
    workspace_name: String,
    schema_version: i64,
    created_at: i64,
    attachment_count: i64,
    missing_attachments: Vec<String>,
}

/// 备份附件目录路径：与备份数据库同目录、同名前缀的 `<stem>.attachments` 目录。
pub fn backup_attachments_dir(backup_db_path: &Path) -> PathBuf {
    let stem = backup_db_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "backup".to_string());
    let parent = backup_db_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    parent.join(format!("{stem}.attachments"))
}

/// 递归复制目录（跳过暂存目录 `.tmp`）。目标目录不存在时自动创建。
fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let name = entry.file_name();
        if name == ".tmp" {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        if file_type.is_dir() {
            copy_dir_all(&src_path, &dst_path)?;
        } else {
            std::fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

/// 从数据库快照中读取附件元数据，将工作空间中存在的附件物理文件复制到备份包。
/// 快照与物理文件不一致（文件缺失）时跳过缺失文件，不使整个备份失败。
fn copy_backup_attachments(
    db_snapshot_path: &Path,
    final_db_path: &Path,
    workspace_dir: Option<&Path>,
) -> AppResult<()> {
    let final_att_dir = backup_attachments_dir(final_db_path);
    let final_stem = final_db_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "backup".to_string());
    let parent = final_db_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let tmp_att_dir = parent.join(format!(".{final_stem}.attachments.tmp"));
    if tmp_att_dir.exists() {
        let _ = std::fs::remove_dir_all(&tmp_att_dir);
    }
    let Some(workspace_dir) = workspace_dir else {
        return Ok(());
    };
    let rows = {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = Connection::open_with_flags(db_snapshot_path, flags)
            .map_err(|e| AppError::BackupInvalid(format!("无法读取备份快照：{e}")))?;
        attachment_repository::list_all(&conn).unwrap_or_default()
    };
    if rows.is_empty() {
        if final_att_dir.exists() {
            let _ = std::fs::remove_dir_all(&final_att_dir);
        }
        return Ok(());
    }
    let mut copied = 0usize;
    for attachment in &rows {
        let Ok(src) = resolve_attachment_path(workspace_dir, &attachment.relative_path) else {
            continue;
        };
        if !src.is_file() {
            continue;
        }
        // 备份目录内不重复 `attachments/` 前缀，直接按分桶相对路径存放。
        let prefix = format!("{ATTACHMENTS_DIR}/");
        let inner = attachment
            .relative_path
            .strip_prefix(&prefix)
            .unwrap_or(&attachment.relative_path);
        let dst = tmp_att_dir.join(inner);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&src, &dst)?;
        copied += 1;
    }
    if copied > 0 {
        if final_att_dir.exists() {
            let _ = std::fs::remove_dir_all(&final_att_dir);
        }
        std::fs::rename(&tmp_att_dir, &final_att_dir)?;
    } else {
        let _ = std::fs::remove_dir_all(&tmp_att_dir);
    }
    Ok(())
}

/// 将名称转换为安全的文件名片段。
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches('.').to_string();
    if cleaned.is_empty() {
        "workspace".to_string()
    } else {
        cleaned
    }
}

fn validate_backup(path: &Path) -> AppResult<BackupMeta> {
    if !path.exists() {
        return Err(AppError::BackupInvalid("备份文件不存在".into()));
    }
    if !path.is_file() {
        return Err(AppError::BackupInvalid("备份路径不是文件".into()));
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(path, flags)
        .map_err(|e| AppError::BackupInvalid(format!("无法作为 SQLite 数据库打开：{e}")))?;

    // 1. 完整性检查
    let check: String = conn
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .map_err(|e| AppError::BackupInvalid(format!("完整性检查失败：{e}")))?;
    if check != "ok" {
        return Err(AppError::BackupInvalid(format!(
            "完整性检查失败：{check}"
        )));
    }

    // 2. 必要数据表
    for table in ["workspace_meta", "tasks", "schema_migrations"] {
        let exists: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            rusqlite::params![table],
            |row| row.get(0),
        )?;
        if exists == 0 {
            return Err(AppError::BackupInvalid(format!(
                "不是有效的 TaskSpace 备份文件：缺少数据表 {table}"
            )));
        }
    }

    // 3. workspace_id / name
    let workspace_id = crate::services::workspace_service::get_meta_value(&conn, "workspace_id")?
        .ok_or_else(|| AppError::BackupInvalid("缺少工作空间 ID".into()))?;
    uuid::Uuid::parse_str(&workspace_id)
        .map_err(|_| AppError::BackupInvalid("工作空间 ID 格式无效".into()))?;
    let workspace_name = crate::services::workspace_service::get_meta_value(&conn, "workspace_name")?
        .filter(|n| !n.trim().is_empty())
        .ok_or_else(|| AppError::BackupInvalid("缺少工作空间名称".into()))?;
    let created_at = crate::services::workspace_service::get_meta_value(&conn, "created_at")?
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(0);

    // 4. Schema 版本
    let schema_version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|e| AppError::BackupInvalid(format!("无法读取 Schema 版本：{e}")))?;
    if schema_version < 1 {
        return Err(AppError::BackupInvalid("备份缺少 Schema 版本记录".into()));
    }
    if schema_version > latest_version() {
        return Err(AppError::BackupInvalid(format!(
            "备份来自更高版本的应用（Schema v{schema_version}），当前支持 v{}",
            latest_version()
        )));
    }

    // 5. 外键完整性：任务关系等引用不得指向不存在的任务
    let violation_count: i64 = {
        let mut stmt = conn
            .prepare("PRAGMA foreign_key_check")
            .map_err(|e| AppError::BackupInvalid(format!("外键检查失败：{e}")))?;
        let mut rows = stmt
            .query([])
            .map_err(|e| AppError::BackupInvalid(format!("外键检查失败：{e}")))?;
        let mut count = 0i64;
        while rows
            .next()
            .map_err(|e| AppError::BackupInvalid(format!("外键检查失败：{e}")))?
            .is_some()
        {
            count += 1;
        }
        count
    };
    if violation_count > 0 {
        return Err(AppError::BackupInvalid(format!(
            "备份数据存在 {violation_count} 条无效关联引用（任务关系或子表引用了不存在的任务）"
        )));
    }

    // 6. 附件完整性：元数据与备份包附件目录中的物理文件比对
    let has_attachments_table: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'attachments'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(0);
    let mut attachment_count = 0i64;
    let mut missing_attachments: Vec<String> = Vec::new();
    if has_attachments_table > 0 {
        let att_dir = backup_attachments_dir(path);
        let mut stmt = conn
            .prepare("SELECT original_name, relative_path FROM attachments ORDER BY created_at ASC, rowid ASC")
            .map_err(|e| AppError::BackupInvalid(format!("无法读取附件记录：{e}")))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| AppError::BackupInvalid(format!("无法读取附件记录：{e}")))?;
        for row in rows {
            let (original_name, relative_path) = row
                .map_err(|e| AppError::BackupInvalid(format!("无法读取附件记录：{e}")))?;
            attachment_count += 1;
            let prefix = format!("{ATTACHMENTS_DIR}/");
            let inner = relative_path
                .strip_prefix(&prefix)
                .unwrap_or(&relative_path);
            let safe_rel = !relative_path.contains("..")
                && !relative_path.starts_with('/')
                && !relative_path.starts_with('\\')
                && !relative_path.contains(':');
            let file_ok = safe_rel && att_dir.join(inner).is_file();
            if !file_ok {
                missing_attachments.push(original_name);
            }
        }
    }

    Ok(BackupMeta {
        workspace_id,
        workspace_name,
        schema_version,
        created_at,
        attachment_count,
        missing_attachments,
    })
}

#[derive(Clone)]
pub struct BackupService {
    workspaces: Arc<WorkspaceManager>,
}

impl BackupService {
    pub fn new(workspaces: Arc<WorkspaceManager>) -> Self {
        Self { workspaces }
    }

    /// 使用 SQLite Backup API 将工作空间数据库备份到指定目录。
    /// 若工作空间当前未打开，会临时打开备份后重新关闭。
    pub fn backup_workspace(
        &self,
        workspace_id: &str,
        destination_dir: &str,
    ) -> AppResult<BackupResult> {
        let dir_input = destination_dir.trim();
        if dir_input.is_empty() {
            return Err(AppError::InvalidInput("请选择备份保存目录".into()));
        }
        let entry = self.workspaces.get_entry(workspace_id)?;
        let dest_dir = PathBuf::from(dir_input);
        std::fs::create_dir_all(&dest_dir)?;
        let dest_dir = dest_dir.canonicalize().unwrap_or(dest_dir);

        let was_open = self.workspaces.is_open(&entry.id);
        if !was_open {
            self.workspaces.open_workspace(&entry.id)?;
        }

        let result = (|| -> AppResult<PathBuf> {
            let db: Arc<WorkspaceDb> = self.workspaces.get_open_db(&entry.id)?;
            let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
            let base = format!("{}_backup_{}", sanitize_file_name(&entry.name), stamp);
            let mut final_path = dest_dir.join(format!("{base}.db"));
            let mut counter = 2;
            while final_path.exists() {
                final_path = dest_dir.join(format!("{base}_{counter}.db"));
                counter += 1;
            }
            let tmp_path = dest_dir.join(format!(".{base}.db.tmp"));
            if tmp_path.exists() {
                let _ = std::fs::remove_file(&tmp_path);
            }
            db.with_conn(|conn| backup_connection_to(conn, &tmp_path))?;
            let workspace_dir = workspace_dir_of(&db);
            if let Err(err) =
                copy_backup_attachments(&tmp_path, &final_path, workspace_dir.as_deref())
            {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(err);
            }
            std::fs::rename(&tmp_path, &final_path).map_err(|e| {
                let _ = std::fs::remove_file(&tmp_path);
                AppError::Io(e)
            })?;
            Ok(final_path)
        })();

        if !was_open {
            let _ = self.workspaces.close_workspace(&entry.id);
        }

        let final_path = result?;
        Ok(BackupResult {
            path: final_path.to_string_lossy().to_string(),
        })
    }

    /// 校验备份文件是否合法，返回详细信息（不会自动恢复或修改文件）。
    pub fn verify_backup(&self, backup_path: &str) -> AppResult<BackupVerification> {
        let path = PathBuf::from(backup_path.trim());
        match validate_backup(&path) {
            Ok(meta) => {
                let message = if meta.missing_attachments.is_empty() {
                    "备份文件有效，可以用于恢复".to_string()
                } else {
                    let preview = meta
                        .missing_attachments
                        .iter()
                        .take(5)
                        .cloned()
                        .collect::<Vec<_>>()
                        .join("、");
                    let suffix = if meta.missing_attachments.len() > 5 {
                        " 等"
                    } else {
                        ""
                    };
                    format!(
                        "备份文件有效，但缺少 {} 个附件文件（{}），恢复后这些附件将显示为缺失，不影响其他数据",
                        meta.missing_attachments.len(),
                        format_args!("{preview}{suffix}")
                    )
                };
                Ok(BackupVerification {
                    valid: true,
                    message,
                    workspace_id: Some(meta.workspace_id),
                    workspace_name: Some(meta.workspace_name),
                    schema_version: Some(meta.schema_version),
                    created_at: Some(meta.created_at),
                    attachment_count: meta.attachment_count,
                    missing_attachments: meta.missing_attachments,
                })
            }
            Err(err) => Ok(BackupVerification {
                valid: false,
                message: err.to_string(),
                workspace_id: None,
                workspace_name: None,
                schema_version: None,
                created_at: None,
                attachment_count: 0,
                missing_attachments: Vec::new(),
            }),
        }
    }

    /// 从备份恢复工作空间到指定目录（`destination_path` 为恢复后的工作空间目录）。
    ///
    /// 流程：校验备份 → 冲突检查 → 关闭已打开连接 → 备份目标现有数据库 → 覆盖恢复 →
    /// 执行迁移 → 写入 workspace.json → 更新注册表 → 打开工作空间并返回。
    pub fn restore_workspace(
        &self,
        backup_path: &str,
        destination_path: &str,
    ) -> AppResult<WorkspaceInfo> {
        let backup_file = PathBuf::from(backup_path.trim());
        let meta = validate_backup(&backup_file)?;

        let dest_input = destination_path.trim();
        if dest_input.is_empty() {
            return Err(AppError::InvalidInput("请选择恢复目标目录".into()));
        }
        let dest_dir = PathBuf::from(dest_input);
        let dest_existed = dest_dir.exists();
        if dest_existed && !dest_dir.is_dir() {
            return Err(AppError::WorkspacePathInUse(format!(
                "恢复目标不是目录：{}",
                dest_dir.to_string_lossy()
            )));
        }

        // 目标目录已有内容时的冲突检查。
        let dest_db = dest_dir.join(DATABASE_FILE);
        let dest_manifest = dest_dir.join("workspace.json");
        if dest_existed && dest_db.exists() {
            let existing_conn = Connection::open(&dest_db)
                .map_err(|e| AppError::WorkspaceDatabaseCorrupt(format!("目标数据库无法打开：{e}")))?;
            let existing_id = read_db_workspace_id(&existing_conn).ok().flatten();
            if existing_id.as_deref() != Some(meta.workspace_id.as_str()) {
                return Err(AppError::WorkspacePathInUse(format!(
                    "目标目录已存在其他工作空间的数据：{}",
                    dest_dir.to_string_lossy()
                )));
            }
        } else if dest_existed && dest_manifest.exists() {
            return Err(AppError::WorkspacePathInUse(format!(
                "目标目录已存在其他工作空间：{}",
                dest_dir.to_string_lossy()
            )));
        } else if dest_existed {
            let non_empty = std::fs::read_dir(&dest_dir)?.next().is_some();
            if non_empty {
                return Err(AppError::WorkspacePathInUse(format!(
                    "目标目录非空：{}",
                    dest_dir.to_string_lossy()
                )));
            }
        }

        // 注册表中的路径冲突检查（不同工作空间指向同一路径）。
        let canonical_dest = {
            std::fs::create_dir_all(&dest_dir)?;
            dest_dir.canonicalize().unwrap_or_else(|_| dest_dir.clone())
        };
        let target_db = canonical_dest.join(DATABASE_FILE);
        let target_norm = target_db.to_string_lossy().replace('\\', "/").to_lowercase();
        for info in self.workspaces.list_workspaces()? {
            if info.id == meta.workspace_id {
                continue;
            }
            let other_norm = info
                .database_path
                .replace('\\', "/")
                .to_lowercase();
            if other_norm == target_norm {
                return Err(AppError::WorkspacePathInUse(info.database_path));
            }
        }

        // 恢复前确保原工作空间连接关闭。
        let _ = self.workspaces.close_workspace(&meta.workspace_id);

        // 目标已有数据库 / 附件目录时，先为其创建一份保护性备份。
        let pre_stamp = chrono::Local::now().format("%Y%m%d_%H%M%S").to_string();
        if target_db.exists() {
            let pre_backup = canonical_dest.join(format!("pre_restore_backup_{pre_stamp}.db"));
            let src = Connection::open(&target_db)?;
            backup_connection_to(&src, &pre_backup)?;
            drop(src);
        }
        let target_att_dir = canonical_dest.join(ATTACHMENTS_DIR);
        if target_att_dir.exists() {
            let pre_att_backup =
                canonical_dest.join(format!("pre_restore_backup_{pre_stamp}_attachments"));
            copy_dir_all(&target_att_dir, &pre_att_backup)?;
        }
        // 清理旧的 WAL / SHM 文件，避免与新数据库文件不匹配。
        for suffix in ["-wal", "-shm"] {
            let leftover = PathBuf::from(format!("{}{}", target_db.to_string_lossy(), suffix));
            if leftover.exists() {
                let _ = std::fs::remove_file(leftover);
            }
        }

        // 复制备份到目标数据库。
        let tmp_copy = canonical_dest.join(".workspace.db.restore.tmp");
        if tmp_copy.exists() {
            let _ = std::fs::remove_file(&tmp_copy);
        }
        std::fs::copy(&backup_file, &tmp_copy)?;
        if target_db.exists() {
            std::fs::remove_file(&target_db)?;
        }
        std::fs::rename(&tmp_copy, &target_db)?;

        // 校验并升级恢复出来的数据库。
        let restore_result = (|| -> AppResult<()> {
            let mut conn = Connection::open(&target_db)?;
            configure_connection(&conn)?;
            match read_db_workspace_id(&conn)? {
                Some(id) if id == meta.workspace_id => {}
                _ => {
                    return Err(AppError::WorkspaceInvalid(
                        "恢复后的数据库工作空间 ID 不匹配".into(),
                    ))
                }
            }
            migrate(&mut conn, Some(&target_db))?;
            set_meta_value(&conn, META_SCHEMA_VERSION, &latest_version().to_string())?;
            set_meta_value(&conn, META_UPDATED_AT, &now_ms().to_string())?;
            Ok(())
        })();

        if let Err(err) = restore_result {
            let _ = std::fs::remove_file(&target_db);
            return Err(err);
        }

        // 恢复附件目录：先移除目标当前附件（已保留 pre-restore 副本），再复制备份包附件。
        if target_att_dir.exists() {
            std::fs::remove_dir_all(&target_att_dir)?;
        }
        let backup_att_dir = backup_attachments_dir(&backup_file);
        if backup_att_dir.is_dir() {
            copy_dir_all(&backup_att_dir, &target_att_dir)?;
        }

        write_manifest(
            &canonical_dest,
            &WorkspaceManifest {
                id: meta.workspace_id.clone(),
                name: meta.workspace_name.clone(),
                version: MANIFEST_VERSION,
                created_at: meta.created_at,
                database: DATABASE_FILE.to_string(),
            },
        )?;

        self.workspaces.upsert_entry(WorkspaceEntry {
            id: meta.workspace_id.clone(),
            name: meta.workspace_name.clone(),
            database_path: target_db.to_string_lossy().to_string(),
            workspace_path: canonical_dest.to_string_lossy().to_string(),
            created_at: meta.created_at,
        })?;

        self.workspaces.open_workspace(&meta.workspace_id)
    }
}
