use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use serde::Serialize;

use crate::services::backup_service::BackupService;
use crate::services::settings_service::SettingsService;
use crate::shortcut::ShortcutManager;
use crate::workspace::manager::WorkspaceManager;

/// 应用全局状态，由 Tauri 托管。
pub struct AppState {
    pub workspaces: Arc<WorkspaceManager>,
    pub backups: BackupService,
    /// 应用级设置（主题外观、快捷键、最近工作空间），独立于工作空间数据库。
    pub settings: Arc<SettingsService>,
    /// 全局快捷键运行时状态（注册 / 注销 / 失败原因）。
    pub shortcuts: Arc<ShortcutManager>,
    /// 用户是否主动退出应用（关闭窗口默认隐藏到托盘，不退出）。
    pub quitting: AtomicBool,
    pub app_info: AppInfo,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub config_dir: String,
    pub default_workspace_root: String,
    pub platform: String,
}

impl AppState {
    pub fn new(
        workspaces: Arc<WorkspaceManager>,
        config_dir: PathBuf,
        default_workspace_root: PathBuf,
        version: String,
    ) -> Self {
        let backups = BackupService::new(workspaces.clone());
        let settings = Arc::new(SettingsService::new(config_dir.clone()));
        let shortcuts = Arc::new(ShortcutManager::new(settings.clone()));
        let app_info = AppInfo {
            version,
            config_dir: config_dir.to_string_lossy().to_string(),
            default_workspace_root: default_workspace_root.to_string_lossy().to_string(),
            platform: std::env::consts::OS.to_string(),
        };
        Self {
            workspaces,
            backups,
            settings,
            shortcuts,
            quitting: AtomicBool::new(false),
            app_info,
        }
    }
}
