use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use rusqlite::Connection;
use uuid::Uuid;

use crate::database::connection::{configure_connection, open_connection, WorkspaceDb};
use crate::database::migration::migrate;
use crate::errors::{AppError, AppResult};
use crate::models::workspace::WorkspaceInfo;
use crate::services::workspace_service::{
    get_meta_value, initialize_workspace_db, read_db_workspace_id, read_manifest, set_meta_value,
    write_manifest, WorkspaceManifest, DATABASE_FILE, MANIFEST_VERSION, META_AGENT_ENABLED,
    META_SCHEMA_VERSION, META_UPDATED_AT, META_WORKSPACE_NAME,
};
use crate::utils::{now_ms, require_text};

use super::registry::{load_registry, registry_path, save_registry, Registry, WorkspaceEntry};

const MAX_NAME: usize = 80;

fn canonical_uuid(id: &str) -> AppResult<String> {
    Uuid::parse_str(id.trim())
        .map(|u| u.to_string())
        .map_err(|_| AppError::InvalidInput("无效的工作空间 ID".into()))
}

fn validate_name(name: &str) -> AppResult<String> {
    let trimmed = require_text(name, "工作空间名称", MAX_NAME)?;
    if trimmed.ends_with('.') {
        return Err(AppError::InvalidInput(
            "工作空间名称不能以点结尾".into(),
        ));
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control())
    {
        return Err(AppError::InvalidInput(
            "工作空间名称不能包含 < > : \" / \\ | ? * 等字符".into(),
        ));
    }
    Ok(trimmed)
}

fn normalize_path(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let s = s.trim_end_matches('/').to_string();
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s
    }
}

fn quick_check(conn: &Connection) -> AppResult<()> {
    let result: String = conn
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .map_err(|e| AppError::WorkspaceDatabaseCorrupt(e.to_string()))?;
    if result != "ok" {
        return Err(AppError::WorkspaceDatabaseCorrupt(format!(
            "完整性检查失败：{result}"
        )));
    }
    Ok(())
}

/// 检查数据库文件是否属于指定工作空间且允许 Agent 访问。
/// 返回 `(状态: ok/invalid, agent_enabled)`。
fn inspect_database(path: &Path, expected_id: &str) -> (String, bool) {
    if !path.exists() {
        return ("missing".to_string(), true);
    }
    let conn = match Connection::open(path) {
        Ok(conn) => conn,
        Err(_) => return ("invalid".to_string(), true),
    };
    let _ = conn.busy_timeout(std::time::Duration::from_millis(1000));
    let db_id = match read_db_workspace_id(&conn) {
        Ok(Some(id)) => id,
        _ => return ("invalid".to_string(), true),
    };
    if db_id != expected_id {
        return ("invalid".to_string(), true);
    }
    let agent_enabled = match get_meta_value(&conn, META_AGENT_ENABLED) {
        Ok(Some(v)) => v != "0",
        _ => true,
    };
    ("ok".to_string(), agent_enabled)
}

/// 工作空间管理器：负责全局注册表、工作空间生命周期与已打开数据库连接。
pub struct WorkspaceManager {
    config_dir: PathBuf,
    registry_path: PathBuf,
    registry: RwLock<Registry>,
    open: RwLock<HashMap<String, Arc<WorkspaceDb>>>,
}

impl WorkspaceManager {
    pub fn new(config_dir: PathBuf) -> AppResult<Arc<Self>> {
        std::fs::create_dir_all(&config_dir)?;
        let path = registry_path(&config_dir);
        let registry = load_registry(&path)?;
        Ok(Arc::new(Self {
            config_dir,
            registry_path: path,
            registry: RwLock::new(registry),
            open: RwLock::new(HashMap::new()),
        }))
    }

    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    pub fn registry_file(&self) -> &Path {
        &self.registry_path
    }

    pub fn is_open(&self, id: &str) -> bool {
        self.open
            .read()
            .map(|map| map.contains_key(id))
            .unwrap_or(false)
    }

    pub fn list_open_ids(&self) -> Vec<String> {
        self.open
            .read()
            .map(|map| map.keys().cloned().collect())
            .unwrap_or_default()
    }

    fn registry_read(&self) -> AppResult<Registry> {
        self.registry
            .read()
            .map(|r| r.clone())
            .map_err(|_| AppError::Internal("工作空间注册表锁已损坏".into()))
    }

    fn save_registry_locked(&self, registry: &Registry) -> AppResult<()> {
        save_registry(&self.registry_path, registry)?;
        Ok(())
    }

    fn build_info(&self, entry: &WorkspaceEntry, registry: &Registry) -> WorkspaceInfo {
        let db_path = Path::new(&entry.database_path);
        let (status, agent_enabled) = match self.open.read().ok().and_then(|m| m.get(&entry.id).cloned()) {
            Some(db) => match db.with_conn(|conn| {
                let db_id = read_db_workspace_id(conn)?;
                let agent = get_meta_value(conn, META_AGENT_ENABLED)?;
                Ok((db_id, agent))
            }) {
                Ok((Some(db_id), agent)) if db_id == entry.id => (
                    "ok".to_string(),
                    agent.map(|v| v != "0").unwrap_or(true),
                ),
                _ => ("invalid".to_string(), true),
            },
            None => inspect_database(db_path, &entry.id),
        };
        WorkspaceInfo {
            id: entry.id.clone(),
            name: entry.name.clone(),
            database_path: entry.database_path.clone(),
            workspace_path: entry.workspace_path.clone(),
            created_at: entry.created_at,
            is_open: self.is_open(&entry.id),
            is_default: registry.default_workspace_id.as_deref() == Some(entry.id.as_str()),
            status,
            agent_enabled,
        }
    }

    pub fn list_workspaces(&self) -> AppResult<Vec<WorkspaceInfo>> {
        let registry = self.registry_read()?;
        Ok(registry
            .workspaces
            .iter()
            .map(|entry| self.build_info(entry, &registry))
            .collect())
    }

    fn info_for(&self, id: &str) -> AppResult<WorkspaceInfo> {
        let registry = self.registry_read()?;
        let entry = registry
            .get(id)
            .ok_or(AppError::WorkspaceNotFound)?
            .clone();
        Ok(self.build_info(&entry, &registry))
    }

    /// 创建新工作空间：在 `parent_path/<name>` 下创建独立目录与 SQLite 数据库。
    pub fn create_workspace(&self, raw_name: &str, parent_path: &str) -> AppResult<WorkspaceInfo> {
        let name = validate_name(raw_name)?;
        let parent_input = parent_path.trim();
        if parent_input.is_empty() {
            return Err(AppError::InvalidInput("请选择工作空间存放目录".into()));
        }
        let parent = PathBuf::from(parent_input);
        if parent.exists() && !parent.is_dir() {
            return Err(AppError::InvalidInput(
                "工作空间存放路径不是目录".into(),
            ));
        }
        std::fs::create_dir_all(&parent)?;
        let parent = parent.canonicalize().unwrap_or(parent);
        let workspace_dir = parent.join(&name);
        let db_path = workspace_dir.join(DATABASE_FILE);

        {
            let registry = self.registry_read()?;
            if registry
                .workspaces
                .iter()
                .any(|e| e.name.to_lowercase() == name.to_lowercase())
            {
                return Err(AppError::WorkspaceNameDuplicate(name));
            }
            let target_db_norm = normalize_path(&db_path);
            if registry
                .workspaces
                .iter()
                .any(|e| normalize_path(Path::new(&e.database_path)) == target_db_norm)
            {
                return Err(AppError::WorkspacePathInUse(
                    db_path.to_string_lossy().to_string(),
                ));
            }
        }

        // 目标目录：不存在则创建；已存在则必须为空目录。
        let dir_existed = workspace_dir.exists();
        if dir_existed {
            if !workspace_dir.is_dir() {
                return Err(AppError::WorkspacePathInUse(
                    workspace_dir.to_string_lossy().to_string(),
                ));
            }
            let non_empty = std::fs::read_dir(&workspace_dir)?.next().is_some();
            if non_empty {
                return Err(AppError::WorkspacePathInUse(format!(
                    "目标目录已存在且非空：{}",
                    workspace_dir.to_string_lossy()
                )));
            }
        } else {
            std::fs::create_dir_all(&workspace_dir)?;
        }

        let id = Uuid::new_v4().to_string();
        let created_at = now_ms();
        let init_result = (|| -> AppResult<()> {
            let mut conn = open_connection(&db_path)?;
            initialize_workspace_db(&mut conn, &id, &name, created_at, &db_path)?;
            drop(conn);
            write_manifest(
                &workspace_dir,
                &WorkspaceManifest {
                    id: id.clone(),
                    name: name.clone(),
                    version: MANIFEST_VERSION,
                    created_at,
                    database: DATABASE_FILE.to_string(),
                },
            )?;
            Ok(())
        })();

        if let Err(err) = init_result {
            let _ = std::fs::remove_dir_all(&workspace_dir);
            return Err(err);
        }

        let entry = WorkspaceEntry {
            id: id.clone(),
            name: name.clone(),
            database_path: db_path.to_string_lossy().to_string(),
            workspace_path: workspace_dir.to_string_lossy().to_string(),
            created_at,
        };

        // 打开数据库连接并注册到打开列表。
        let db = match WorkspaceDb::open(Uuid::parse_str(&id).map_err(|e| AppError::Internal(e.to_string()))?, db_path.clone()) {
            Ok(db) => db,
            Err(err) => {
                let _ = std::fs::remove_dir_all(&workspace_dir);
                return Err(err);
            }
        };

        {
            let mut registry = self
                .registry
                .write()
                .map_err(|_| AppError::Internal("工作空间注册表锁已损坏".into()))?;
            let mut next = registry.clone();
            if next.default_workspace_id.is_none() {
                next.default_workspace_id = Some(id.clone());
            }
            next.workspaces.push(entry);
            if let Err(err) = self.save_registry_locked(&next) {
                let _ = std::fs::remove_dir_all(&workspace_dir);
                return Err(err);
            }
            *registry = next;
        }

        if let Ok(mut map) = self.open.write() {
            map.insert(id.clone(), db);
        }

        self.info_for(&id)
    }

    /// 打开工作空间：校验路径、完整性、workspace_id，并在需要时执行迁移。
    pub fn open_workspace(&self, raw_id: &str) -> AppResult<WorkspaceInfo> {
        let id = canonical_uuid(raw_id)?;
        let registry = self.registry_read()?;
        let entry = registry.get(&id).ok_or(AppError::WorkspaceNotFound)?.clone();
        if self.is_open(&id) {
            return Ok(self.build_info(&entry, &registry));
        }

        let workspace_dir = PathBuf::from(&entry.workspace_path);
        let db_path = PathBuf::from(&entry.database_path);
        if !db_path.exists() {
            return Err(AppError::WorkspacePathMissing(entry.database_path.clone()));
        }

        // 校验 workspace.json（存在时必须匹配；缺失时在数据库校验通过后修复）。
        let manifest = read_manifest(&workspace_dir)?;
        if let Some(manifest) = &manifest {
            if manifest.id != entry.id {
                return Err(AppError::WorkspaceInvalid(
                    "workspace.json 中的工作空间 ID 与注册信息不一致".into(),
                ));
            }
        }

        let mut conn = Connection::open(&db_path)
            .map_err(|e| AppError::WorkspaceDatabaseCorrupt(format!("无法打开数据库：{e}")))?;
        if let Err(err) = configure_connection(&conn) {
            return Err(AppError::WorkspaceDatabaseCorrupt(err.to_string()));
        }
        quick_check(&conn)?;

        match read_db_workspace_id(&conn)? {
            Some(db_id) if db_id == entry.id => {}
            Some(_) => {
                return Err(AppError::WorkspaceInvalid(
                    "数据库中的 workspace_id 与注册信息不一致".into(),
                ))
            }
            None => {
                return Err(AppError::WorkspaceInvalid(
                    "数据库缺少 workspace_meta 元数据，无法确认工作空间".into(),
                ))
            }
        }

        migrate(&mut conn, Some(&db_path))?;
        let _ = set_meta_value(
            &conn,
            META_SCHEMA_VERSION,
            &crate::database::latest_version().to_string(),
        );
        if get_meta_value(&conn, META_AGENT_ENABLED)?.is_none() {
            let _ = set_meta_value(&conn, META_AGENT_ENABLED, "1");
        }
        // 处理上次删除附件失败或崩溃遗留的物理文件清理队列（尽力而为）。
        let _ = crate::services::attachment_service::process_pending_cleanup(&conn, &workspace_dir);
        drop(conn);

        if manifest.is_none() {
            let _ = write_manifest(
                &workspace_dir,
                &WorkspaceManifest {
                    id: entry.id.clone(),
                    name: entry.name.clone(),
                    version: MANIFEST_VERSION,
                    created_at: entry.created_at,
                    database: DATABASE_FILE.to_string(),
                },
            );
        }

        let uuid = Uuid::parse_str(&id).map_err(|e| AppError::Internal(e.to_string()))?;
        let db = WorkspaceDb::open(uuid, db_path)?;
        if let Ok(mut map) = self.open.write() {
            map.insert(id.clone(), db);
        }
        self.info_for(&id)
    }

    /// 关闭工作空间连接。未打开时直接返回成功。
    pub fn close_workspace(&self, raw_id: &str) -> AppResult<()> {
        let id = canonical_uuid(raw_id)?;
        if let Ok(mut map) = self.open.write() {
            map.remove(&id);
        }
        Ok(())
    }

    /// 重命名工作空间：同步更新注册表、workspace.json 与数据库元数据。
    pub fn rename_workspace(&self, raw_id: &str, raw_name: &str) -> AppResult<WorkspaceInfo> {
        let id = canonical_uuid(raw_id)?;
        let name = validate_name(raw_name)?;
        {
            let registry = self.registry_read()?;
            let entry = registry.get(&id).ok_or(AppError::WorkspaceNotFound)?;
            if registry
                .workspaces
                .iter()
                .any(|e| e.id != id && e.name.to_lowercase() == name.to_lowercase())
            {
                return Err(AppError::WorkspaceNameDuplicate(name));
            }
            let db_path = PathBuf::from(&entry.database_path);
            let workspace_dir = PathBuf::from(&entry.workspace_path);
            if db_path.exists() {
                let conn = Connection::open(&db_path)?;
                let now = now_ms();
                set_meta_value(&conn, META_WORKSPACE_NAME, &name)?;
                set_meta_value(&conn, META_UPDATED_AT, &now.to_string())?;
            }
            if workspace_dir.exists() {
                let manifest = read_manifest(&workspace_dir)?.unwrap_or(WorkspaceManifest {
                    id: entry.id.clone(),
                    name: name.clone(),
                    version: MANIFEST_VERSION,
                    created_at: entry.created_at,
                    database: DATABASE_FILE.to_string(),
                });
                write_manifest(
                    &workspace_dir,
                    &WorkspaceManifest {
                        name: name.clone(),
                        ..manifest
                    },
                )?;
            }
        }

        let mut registry = self
            .registry
            .write()
            .map_err(|_| AppError::Internal("工作空间注册表锁已损坏".into()))?;
        let mut next = registry.clone();
        let entry = next.get_mut(&id).ok_or(AppError::WorkspaceNotFound)?;
        entry.name = name;
        self.save_registry_locked(&next)?;
        *registry = next;
        drop(registry);
        self.info_for(&id)
    }

    /// 重新定位工作空间：要求工作空间已关闭，新目录需包含属于该工作空间的数据库。
    pub fn relocate_workspace(&self, raw_id: &str, new_path: &str) -> AppResult<WorkspaceInfo> {
        let id = canonical_uuid(raw_id)?;
        if self.is_open(&id) {
            return Err(AppError::WorkspaceInUse(
                "请先关闭工作空间后再重新定位".into(),
            ));
        }
        let new_dir_input = PathBuf::from(new_path.trim());
        if new_path.trim().is_empty() || !new_dir_input.is_dir() {
            return Err(AppError::WorkspacePathMissing(format!(
                "目标目录不存在：{}",
                new_path
            )));
        }
        let new_dir = new_dir_input.canonicalize().unwrap_or(new_dir_input);
        let new_db = new_dir.join(DATABASE_FILE);
        if !new_db.exists() {
            return Err(AppError::WorkspacePathMissing(format!(
                "目标目录中未找到 {}：{}",
                DATABASE_FILE,
                new_db.to_string_lossy()
            )));
        }

        let registry = self.registry_read()?;
        let existing = registry.get(&id).ok_or(AppError::WorkspaceNotFound)?.clone();
        let new_db_norm = normalize_path(&new_db);
        if registry.workspaces.iter().any(|e| {
            e.id != id && normalize_path(Path::new(&e.database_path)) == new_db_norm
        }) {
            return Err(AppError::WorkspacePathInUse(
                new_db.to_string_lossy().to_string(),
            ));
        }

        if let Some(manifest) = read_manifest(&new_dir)? {
            if manifest.id != id {
                return Err(AppError::WorkspaceInvalid(
                    "目标目录的 workspace.json 属于其他工作空间".into(),
                ));
            }
        }

        let conn = Connection::open(&new_db)
            .map_err(|e| AppError::WorkspaceDatabaseCorrupt(format!("无法打开数据库：{e}")))?;
        configure_connection(&conn)
            .map_err(|e| AppError::WorkspaceDatabaseCorrupt(e.to_string()))?;
        quick_check(&conn)?;
        match read_db_workspace_id(&conn)? {
            Some(db_id) if db_id == id => {}
            _ => {
                return Err(AppError::WorkspaceInvalid(
                    "目标数据库不属于该工作空间".into(),
                ))
            }
        }

        let entry = WorkspaceEntry {
            database_path: new_db.to_string_lossy().to_string(),
            workspace_path: new_dir.to_string_lossy().to_string(),
            ..existing
        };

        let mut registry = self
            .registry
            .write()
            .map_err(|_| AppError::Internal("工作空间注册表锁已损坏".into()))?;
        let mut next = registry.clone();
        let slot = next.get_mut(&id).ok_or(AppError::WorkspaceNotFound)?;
        slot.database_path = entry.database_path.clone();
        slot.workspace_path = entry.workspace_path.clone();
        self.save_registry_locked(&next)?;
        *registry = next;
        drop(registry);
        self.info_for(&id)
    }

    pub fn set_default_workspace(&self, raw_id: &str) -> AppResult<WorkspaceInfo> {
        let id = canonical_uuid(raw_id)?;
        let mut registry = self
            .registry
            .write()
            .map_err(|_| AppError::Internal("工作空间注册表锁已损坏".into()))?;
        let mut next = registry.clone();
        if next.get(&id).is_none() {
            return Err(AppError::WorkspaceNotFound);
        }
        next.default_workspace_id = Some(id.clone());
        self.save_registry_locked(&next)?;
        *registry = next;
        drop(registry);
        self.info_for(&id)
    }

    /// 开启 / 关闭某个工作空间的 Agent 只读访问权限（敏感工作空间可关闭）。
    pub fn set_agent_access(&self, raw_id: &str, enabled: bool) -> AppResult<WorkspaceInfo> {
        let id = canonical_uuid(raw_id)?;
        let value = if enabled { "1" } else { "0" };
        if let Some(db) = self.get_open_if_any(&id) {
            db.with_tx(|tx| {
                set_meta_value(tx, META_AGENT_ENABLED, value)?;
                set_meta_value(tx, META_UPDATED_AT, &now_ms().to_string())?;
                Ok(())
            })?;
        } else {
            let entry = self
                .registry_read()?
                .get(&id)
                .ok_or(AppError::WorkspaceNotFound)?
                .clone();
            let db_path = PathBuf::from(&entry.database_path);
            if !db_path.exists() {
                return Err(AppError::WorkspacePathMissing(entry.database_path));
            }
            let conn = Connection::open(&db_path)?;
            set_meta_value(&conn, META_AGENT_ENABLED, value)?;
            set_meta_value(&conn, META_UPDATED_AT, &now_ms().to_string())?;
        }
        self.info_for(&id)
    }

    fn get_open_if_any(&self, id: &str) -> Option<Arc<WorkspaceDb>> {
        self.open.read().ok().and_then(|m| m.get(id).cloned())
    }

    /// 获取已打开工作空间的数据库句柄；所有业务 Command 都必须先通过这里解析工作空间。
    pub fn get_open_db(&self, raw_id: &str) -> AppResult<Arc<WorkspaceDb>> {
        let id = canonical_uuid(raw_id)?;
        if let Some(db) = self.get_open_if_any(&id) {
            return Ok(db);
        }
        let registry = self.registry_read()?;
        match registry.get(&id) {
            Some(entry) => Err(AppError::WorkspaceNotOpen(entry.name.clone())),
            None => Err(AppError::WorkspaceNotFound),
        }
    }

    /// 供备份 / 恢复等内部模块使用：获取工作空间条目信息。
    pub fn get_entry(&self, id: &str) -> AppResult<WorkspaceEntry> {
        let canonical = canonical_uuid(id)?;
        self.registry_read()?
            .get(&canonical)
            .cloned()
            .ok_or(AppError::WorkspaceNotFound)
    }

    /// 注册或更新工作空间条目（备份恢复流程使用），并原子保存注册表。
    pub fn upsert_entry(&self, entry: WorkspaceEntry) -> AppResult<()> {
        let mut registry = self
            .registry
            .write()
            .map_err(|_| AppError::Internal("工作空间注册表锁已损坏".into()))?;
        let mut next = registry.clone();
        match next.get_mut(&entry.id) {
            Some(slot) => *slot = entry,
            None => {
                next.workspaces.push(entry);
                if next.default_workspace_id.is_none() {
                    next.default_workspace_id = next.workspaces.first().map(|w| w.id.clone());
                }
            }
        }
        self.save_registry_locked(&next)?;
        *registry = next;
        Ok(())
    }
}
