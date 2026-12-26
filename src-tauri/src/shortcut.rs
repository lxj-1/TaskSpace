use std::sync::{Arc, Mutex};

use serde::Serialize;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use crate::errors::{AppError, AppResult};
use crate::services::settings_service::{
    validate_shortcut, SettingsService, UpdateGlobalShortcutInput,
};

/// 全局快捷键当前运行状态（返回给设置页面展示）。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutStatus {
    pub enabled: bool,
    pub shortcut: String,
    /// 当前快捷键是否已在操作系统中成功注册。
    pub registered: bool,
    /// 最近一次注册失败的原因（如被其他应用占用）。
    pub error: Option<String>,
}

/// 全局快捷键运行时管理：读取应用设置、注册 / 注销快捷键、记录注册结果。
///
/// 注册失败不会影响主应用启动或设置持久化；失败原因通过 `status()` 暴露给前端。
pub struct ShortcutManager {
    settings: Arc<SettingsService>,
    registered: Mutex<Option<String>>,
    error: Mutex<Option<String>>,
}

impl ShortcutManager {
    pub fn new(settings: Arc<SettingsService>) -> Self {
        Self {
            settings,
            registered: Mutex::new(None),
            error: Mutex::new(None),
        }
    }

    pub fn status(&self) -> ShortcutStatus {
        let settings = self.settings.get();
        let registered = self
            .registered
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let error = self
            .error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let is_registered = registered
            .as_deref()
            .map(|s| s == settings.global_shortcut.shortcut.as_str())
            .unwrap_or(false);
        ShortcutStatus {
            enabled: settings.global_shortcut.enabled,
            shortcut: settings.global_shortcut.shortcut,
            registered: is_registered,
            error: if is_registered { None } else { error },
        }
    }

    /// 启动时按已保存设置注册快捷键。失败只记录状态，不阻止应用启动。
    pub fn init(&self, app: &AppHandle) {
        let settings = self.settings.get();
        if !settings.global_shortcut.enabled {
            return;
        }
        let shortcut = settings.global_shortcut.shortcut;
        match register_shortcut(app, &shortcut) {
            Ok(()) => {
                *self
                    .registered
                    .lock()
                    .unwrap_or_else(|e| e.into_inner()) = Some(shortcut);
                *self.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
            }
            Err(err) => {
                eprintln!("全局快捷键「{shortcut}」注册失败（不影响应用使用）：{err}");
                *self.registered.lock().unwrap_or_else(|e| e.into_inner()) = None;
                *self.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(err);
            }
        }
    }

    fn current_registered(&self) -> Option<String> {
        self.registered
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn unregister_current(&self, app: &AppHandle) -> Option<String> {
        let previous = self.current_registered();
        if let Some(s) = &previous {
            unregister_shortcut(app, s);
        }
        *self.registered.lock().unwrap_or_else(|e| e.into_inner()) = None;
        previous
    }

    /// 更新快捷键设置并立即应用。新快捷键注册失败时回滚设置与原快捷键，并返回错误。
    pub fn update(
        &self,
        app: &AppHandle,
        input: UpdateGlobalShortcutInput,
    ) -> AppResult<ShortcutStatus> {
        let normalized = validate_shortcut(&input.shortcut)?;
        let previous = self.current_registered();

        if !input.enabled {
            self.unregister_current(app);
            self.settings.update_global_shortcut(UpdateGlobalShortcutInput {
                enabled: false,
                shortcut: normalized,
            })?;
            *self.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return Ok(self.status());
        }

        // 已经是当前已注册的同一快捷键：只需确保设置已保存。
        if previous.as_deref() == Some(normalized.as_str()) {
            self.settings.update_global_shortcut(UpdateGlobalShortcutInput {
                enabled: true,
                shortcut: normalized,
            })?;
            *self.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return Ok(self.status());
        }

        // 先注销旧快捷键，再注册新快捷键，避免同一组合重复注册失败。
        self.unregister_current(app);
        if let Err(err) = register_shortcut(app, &normalized) {
            // 回滚：尝试恢复之前的快捷键，保证旧设置仍然可用。
            if let Some(old) = &previous {
                if register_shortcut(app, old).is_ok() {
                    *self.registered.lock().unwrap_or_else(|e| e.into_inner()) = Some(old.clone());
                }
            }
            *self.error.lock().unwrap_or_else(|e| e.into_inner()) = Some(err.clone());
            return Err(AppError::ShortcutUnavailable(format!(
                "快捷键「{normalized}」注册失败，可能已被其他应用占用（{err}）"
            )));
        }

        if let Err(err) = self.settings.update_global_shortcut(UpdateGlobalShortcutInput {
            enabled: true,
            shortcut: normalized.clone(),
        }) {
            // 保存设置失败：撤销刚注册的新快捷键并恢复旧快捷键。
            unregister_shortcut(app, &normalized);
            if let Some(old) = &previous {
                if register_shortcut(app, old).is_ok() {
                    *self.registered.lock().unwrap_or_else(|e| e.into_inner()) = Some(old.clone());
                }
            }
            return Err(err);
        }

        *self.registered.lock().unwrap_or_else(|e| e.into_inner()) = Some(normalized);
        *self.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(self.status())
    }

    /// 应用退出前注销全局快捷键。
    pub fn shutdown(&self, app: &AppHandle) {
        self.unregister_current(app);
    }
}

fn register_shortcut(app: &AppHandle, shortcut: &str) -> Result<(), String> {
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| e.to_string())
}

fn unregister_shortcut(app: &AppHandle, shortcut: &str) {
    let _ = app.global_shortcut().unregister(shortcut);
}
