use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::errors::{AppError, AppResult};
use crate::services::workspace_service::write_json_atomic;

pub const REGISTRY_VERSION: u32 = 1;
pub const REGISTRY_FILE: &str = "workspaces.json";

/// 单个工作空间的全局注册信息（仅元信息，不存放待办内容）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WorkspaceEntry {
    pub id: String,
    pub name: String,
    pub database_path: String,
    pub workspace_path: String,
    pub created_at: i64,
}

/// 全局工作空间注册表。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Registry {
    pub version: u32,
    pub default_workspace_id: Option<String>,
    pub workspaces: Vec<WorkspaceEntry>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            version: REGISTRY_VERSION,
            default_workspace_id: None,
            workspaces: Vec::new(),
        }
    }
}

impl Registry {
    pub fn get(&self, id: &str) -> Option<&WorkspaceEntry> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut WorkspaceEntry> {
        self.workspaces.iter_mut().find(|w| w.id == id)
    }
}

pub fn registry_path(config_dir: &Path) -> PathBuf {
    config_dir.join(REGISTRY_FILE)
}

/// 读取注册表。文件不存在时返回空注册表；文件损坏或版本不支持时返回明确错误，
/// 不会自动覆盖用户数据。
pub fn load_registry(path: &Path) -> AppResult<Registry> {
    if !path.exists() {
        return Ok(Registry::default());
    }
    let content = std::fs::read_to_string(path)?;
    let registry: Registry = serde_json::from_str(&content)
        .map_err(|e| AppError::WorkspaceInvalid(format!("workspaces.json 解析失败：{e}")))?;
    if registry.version != REGISTRY_VERSION {
        return Err(AppError::WorkspaceInvalid(format!(
            "不支持的 workspaces.json 版本：{}",
            registry.version
        )));
    }
    Ok(registry)
}

/// 原子保存注册表（临时文件 + 重命名）。
pub fn save_registry(path: &Path, registry: &Registry) -> AppResult<()> {
    write_json_atomic(path, registry)
}
