use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::errors::{AppError, AppResult};
use crate::services::workspace_service::write_json_atomic;

pub const SETTINGS_VERSION: u32 = 1;
pub const DEFAULT_ACCENT: &str = "#3B82F6";
pub const SETTINGS_FILE: &str = "settings.json";

/// 外观模式：浅色 / 深色 / 跟随系统。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceMode {
    Light,
    Dark,
    System,
}

impl Default for AppearanceMode {
    fn default() -> Self {
        AppearanceMode::System
    }
}

/// 应用级外观设置（不属于任何工作空间）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppearanceSettings {
    pub mode: AppearanceMode,
    pub accent_color: String,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            mode: AppearanceMode::System,
            accent_color: DEFAULT_ACCENT.to_string(),
        }
    }
}

/// 平台默认全局快捷键（桌面全局唤起快速添加窗口）。
pub fn default_shortcut() -> String {
    if cfg!(target_os = "macos") {
        "Command+Shift+Space".to_string()
    } else {
        "Ctrl+Shift+Space".to_string()
    }
}

/// 校验快捷键字符串是否可被解析（必须包含修饰键 + 主键，如 `Ctrl+Shift+Space`）。
pub fn validate_shortcut(value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() || !trimmed.contains('+') {
        return Err(AppError::InvalidInput(
            "快捷键格式无效，示例：Ctrl+Shift+Space".into(),
        ));
    }
    use std::str::FromStr;
    tauri_plugin_global_shortcut::Shortcut::from_str(trimmed).map_err(|_| {
        AppError::InvalidInput(format!(
            "快捷键「{trimmed}」无效，示例：Ctrl+Shift+Space"
        ))
    })?;
    Ok(trimmed.to_string())
}

/// 全局快捷键设置（应用级，与工作空间无关）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalShortcutSettings {
    pub enabled: bool,
    pub shortcut: String,
}

impl Default for GlobalShortcutSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            shortcut: default_shortcut(),
        }
    }
}

/// 待办列表展示模式：紧凑 / 两级（默认）/ 详细。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskListDisplayMode {
    Compact,
    TwoLevel,
    Detailed,
}

impl Default for TaskListDisplayMode {
    fn default() -> Self {
        TaskListDisplayMode::TwoLevel
    }
}

fn deserialize_display_mode<'de, D>(deserializer: D) -> Result<TaskListDisplayMode, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let raw = Option::<String>::deserialize(deserializer)?;
    Ok(match raw.as_deref() {
        Some("compact") => TaskListDisplayMode::Compact,
        Some("detailed") => TaskListDisplayMode::Detailed,
        _ => TaskListDisplayMode::TwoLevel,
    })
}

/// 待办相关用户偏好（V1.3）：创建任务是否强制选择事项、列表展示模式。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskSettings {
    #[serde(default)]
    pub require_task_group: bool,
    #[serde(default, deserialize_with = "deserialize_display_mode")]
    pub task_list_display_mode: TaskListDisplayMode,
}

impl Default for TaskSettings {
    fn default() -> Self {
        Self {
            require_task_group: false,
            task_list_display_mode: TaskListDisplayMode::TwoLevel,
        }
    }
}

/// 更新待办相关设置输入。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTaskSettingsInput {
    pub require_task_group: bool,
    pub task_list_display_mode: TaskListDisplayMode,
}

/// 更新全局快捷键设置输入。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateGlobalShortcutInput {
    pub enabled: bool,
    pub shortcut: String,
}

/// 记录最近使用的工作空间输入。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetLastWorkspaceInput {
    #[serde(default)]
    pub workspace_id: Option<String>,
}

/// 应用级设置文件结构。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub version: u32,
    pub appearance: AppearanceSettings,
    #[serde(default)]
    pub global_shortcut: GlobalShortcutSettings,
    /// 最近一次使用的工作空间 ID（供全局快速添加解析默认目标）。
    #[serde(default)]
    pub last_workspace_id: Option<String>,
    /// 待办相关偏好（V1.3 新增；旧配置缺失时使用默认值）。
    #[serde(default)]
    pub task_settings: TaskSettings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            version: SETTINGS_VERSION,
            appearance: AppearanceSettings::default(),
            global_shortcut: GlobalShortcutSettings::default(),
            last_workspace_id: None,
            task_settings: TaskSettings::default(),
        }
    }
}

/// 更新外观设置输入。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAppearanceInput {
    pub mode: AppearanceMode,
    pub accent_color: String,
}

/// 校验并规范化强调色为 `#RRGGBB`（大写）。
pub fn normalize_accent_color(value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    let valid = trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit());
    if !valid {
        return Err(AppError::InvalidInput(
            "强调色必须是 #RRGGBB 格式的十六进制颜色".into(),
        ));
    }
    Ok(trimmed.to_ascii_uppercase())
}

fn validate_loaded(settings: &AppSettings) -> Option<AppSettings> {
    if settings.version != SETTINGS_VERSION {
        return None;
    }
    let accent = normalize_accent_color(&settings.appearance.accent_color).ok()?;
    // 快捷键非法时安全回退平台默认值，不影响其余设置加载。
    let shortcut = validate_shortcut(&settings.global_shortcut.shortcut)
        .unwrap_or_else(|_| default_shortcut());
    let last_workspace_id = settings
        .last_workspace_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string);
    Some(AppSettings {
        version: SETTINGS_VERSION,
        appearance: AppearanceSettings {
            mode: settings.appearance.mode,
            accent_color: accent,
        },
        global_shortcut: GlobalShortcutSettings {
            enabled: settings.global_shortcut.enabled,
            shortcut,
        },
        last_workspace_id,
        task_settings: settings.task_settings.clone(),
    })
}

/// 读取设置文件：不存在、损坏、版本不支持或字段非法时均安全回退默认值。
pub fn load_settings(path: &Path) -> AppSettings {
    let Ok(content) = std::fs::read_to_string(path) else {
        return AppSettings::default();
    };
    match serde_json::from_str::<AppSettings>(&content) {
        Ok(settings) => match validate_loaded(&settings) {
            Some(valid) => valid,
            None => {
                eprintln!("settings.json 内容无效，已回退默认外观设置");
                AppSettings::default()
            }
        },
        Err(err) => {
            eprintln!("settings.json 解析失败，已回退默认外观设置：{err}");
            AppSettings::default()
        }
    }
}

/// 应用级设置服务：独立于工作空间数据库，保存在应用配置目录的 `settings.json`。
pub struct SettingsService {
    path: PathBuf,
    lock: Mutex<()>,
}

impl SettingsService {
    pub fn new(config_dir: PathBuf) -> Self {
        Self {
            path: config_dir.join(SETTINGS_FILE),
            lock: Mutex::new(()),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get(&self) -> AppSettings {
        let _guard = self.lock();
        load_settings(&self.path)
    }

    /// 校验并持久化外观设置（临时文件 + 原子替换），保留快捷键等其他应用级设置。
    pub fn update_appearance(&self, input: UpdateAppearanceInput) -> AppResult<AppSettings> {
        let accent_color = normalize_accent_color(&input.accent_color)?;
        let _guard = self.lock();
        let mut settings = load_settings(&self.path);
        settings.version = SETTINGS_VERSION;
        settings.appearance = AppearanceSettings {
            mode: input.mode,
            accent_color,
        };
        write_json_atomic(&self.path, &settings)?;
        Ok(settings)
    }

    /// 校验并持久化全局快捷键设置。
    pub fn update_global_shortcut(
        &self,
        input: UpdateGlobalShortcutInput,
    ) -> AppResult<AppSettings> {
        let shortcut = validate_shortcut(&input.shortcut)?;
        let _guard = self.lock();
        let mut settings = load_settings(&self.path);
        settings.version = SETTINGS_VERSION;
        settings.global_shortcut = GlobalShortcutSettings {
            enabled: input.enabled,
            shortcut,
        };
        write_json_atomic(&self.path, &settings)?;
        Ok(settings)
    }

    /// 校验并持久化待办相关设置（列表展示模式、是否强制事项）。
    pub fn update_task_settings(&self, input: UpdateTaskSettingsInput) -> AppResult<AppSettings> {
        let _guard = self.lock();
        let mut settings = load_settings(&self.path);
        settings.version = SETTINGS_VERSION;
        settings.task_settings = TaskSettings {
            require_task_group: input.require_task_group,
            task_list_display_mode: input.task_list_display_mode,
        };
        write_json_atomic(&self.path, &settings)?;
        Ok(settings)
    }

    /// 记录最近一次使用的工作空间，用于全局快捷添加解析目标工作空间。
    pub fn set_last_workspace(&self, workspace_id: Option<&str>) -> AppResult<AppSettings> {
        let _guard = self.lock();
        let mut settings = load_settings(&self.path);
        settings.version = SETTINGS_VERSION;
        settings.last_workspace_id = workspace_id
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string);
        write_json_atomic(&self.path, &settings)?;
        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn missing_file_returns_defaults() {
        let dir = temp_dir();
        let service = SettingsService::new(dir.path().to_path_buf());
        let settings = service.get();
        assert_eq!(settings.version, SETTINGS_VERSION);
        assert_eq!(settings.appearance.mode, AppearanceMode::System);
        assert_eq!(settings.appearance.accent_color, "#3B82F6");
    }

    #[test]
    fn update_persists_and_reloads_across_restart() {
        let dir = temp_dir();
        {
            let service = SettingsService::new(dir.path().to_path_buf());
            let updated = service
                .update_appearance(UpdateAppearanceInput {
                    mode: AppearanceMode::Dark,
                    accent_color: "#8b5cf6".into(),
                })
                .unwrap();
            assert_eq!(updated.appearance.mode, AppearanceMode::Dark);
            assert_eq!(updated.appearance.accent_color, "#8B5CF6");
        }
        let service = SettingsService::new(dir.path().to_path_buf());
        let loaded = service.get();
        assert_eq!(loaded.appearance.mode, AppearanceMode::Dark);
        assert_eq!(loaded.appearance.accent_color, "#8B5CF6");

        // 落盘文件结构符合约定
        let raw = std::fs::read_to_string(dir.path().join(SETTINGS_FILE)).unwrap();
        let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["appearance"]["mode"], "dark");
        assert_eq!(json["appearance"]["accentColor"], "#8B5CF6");
    }

    #[test]
    fn rejects_invalid_accent_color() {
        let dir = temp_dir();
        let service = SettingsService::new(dir.path().to_path_buf());
        for bad in ["red", "#FFF", "3B82F6", "#GGGGGG", "#3B82F60", ""] {
            let err = service
                .update_appearance(UpdateAppearanceInput {
                    mode: AppearanceMode::Light,
                    accent_color: bad.into(),
                })
                .unwrap_err();
            assert!(matches!(err, AppError::InvalidInput(_)), "bad={bad}");
        }
        // 失败不应写入文件
        assert!(!dir.path().join(SETTINGS_FILE).exists());
    }

    #[test]
    fn corrupt_or_invalid_file_falls_back_to_defaults() {
        let dir = temp_dir();
        let path = dir.path().join(SETTINGS_FILE);
        for content in [
            "{not json",
            "{\"version\":99,\"appearance\":{\"mode\":\"dark\",\"accentColor\":\"#000000\"}}",
            "{\"version\":1,\"appearance\":{\"mode\":\"neon\",\"accentColor\":\"#000000\"}}",
            "{\"version\":1,\"appearance\":{\"mode\":\"dark\",\"accentColor\":\"oops\"}}",
        ] {
            std::fs::write(&path, content).unwrap();
            let service = SettingsService::new(dir.path().to_path_buf());
            let settings = service.get();
            assert_eq!(settings, AppSettings::default(), "content={content}");
        }
    }

    #[test]
    fn shortcut_validation_and_persistence_across_new_fields() {
        // 合法快捷键可解析并去除首尾空白
        assert_eq!(
            validate_shortcut("  Ctrl+Shift+Space ").unwrap(),
            "Ctrl+Shift+Space"
        );
        assert!(validate_shortcut("Ctrl+Alt+K").is_ok());
        // 非法快捷键被拒绝
        for bad in ["", "Space", "Ctrl+", "NotAKey+Shift", "Ctrl+Shift+NotAKey"] {
            let err = validate_shortcut(bad).unwrap_err();
            assert!(matches!(err, AppError::InvalidInput(_)), "bad={bad}");
        }
        assert_eq!(
            SettingsService::new(temp_dir().path().to_path_buf()).get().global_shortcut,
            GlobalShortcutSettings::default()
        );

        let dir = temp_dir();
        let service = SettingsService::new(dir.path().to_path_buf());
        let updated = service
            .update_global_shortcut(UpdateGlobalShortcutInput {
                enabled: false,
                shortcut: "Ctrl+Alt+K".into(),
            })
            .unwrap();
        assert!(!updated.global_shortcut.enabled);
        assert_eq!(updated.global_shortcut.shortcut, "Ctrl+Alt+K");
        // 非法快捷键不覆盖已有设置
        assert!(service
            .update_global_shortcut(UpdateGlobalShortcutInput {
                enabled: true,
                shortcut: "Ctrl+NotAKey".into(),
            })
            .is_err());
        assert_eq!(service.get().global_shortcut.shortcut, "Ctrl+Alt+K");

        // 保存外观不会丢失快捷键与最近工作空间
        service.set_last_workspace(Some(" ws-1 ")).unwrap();
        service
            .update_appearance(UpdateAppearanceInput {
                mode: AppearanceMode::Dark,
                accent_color: "#112233".into(),
            })
            .unwrap();
        let loaded = service.get();
        assert_eq!(loaded.appearance.mode, AppearanceMode::Dark);
        assert!(!loaded.global_shortcut.enabled);
        assert_eq!(loaded.global_shortcut.shortcut, "Ctrl+Alt+K");
        assert_eq!(loaded.last_workspace_id.as_deref(), Some("ws-1"));

        // 清空最近工作空间
        service.set_last_workspace(Some("   ")).unwrap();
        assert_eq!(service.get().last_workspace_id, None);
    }

    #[test]
    fn legacy_settings_without_new_fields_load_with_defaults() {
        let dir = temp_dir();
        let path = dir.path().join(SETTINGS_FILE);
        // 旧版本仅含外观字段，应平滑加载并补齐新字段默认值
        std::fs::write(
            &path,
            r##"{"version":1,"appearance":{"mode":"light","accentColor":"#123456"}}"##,
        )
        .unwrap();
        let service = SettingsService::new(dir.path().to_path_buf());
        let settings = service.get();
        assert_eq!(settings.appearance.mode, AppearanceMode::Light);
        assert_eq!(settings.appearance.accent_color, "#123456");
        assert_eq!(settings.global_shortcut, GlobalShortcutSettings::default());
        assert_eq!(settings.last_workspace_id, None);

        // 损坏的快捷键回退默认，其余设置保留
        std::fs::write(
            &path,
            r##"{"version":1,"appearance":{"mode":"dark","accentColor":"#123456"},"globalShortcut":{"enabled":true,"shortcut":"bad!"},"lastWorkspaceId":"ws-2"}"##,
        )
        .unwrap();
        let settings = service.get();
        assert_eq!(settings.appearance.mode, AppearanceMode::Dark);
        assert_eq!(settings.global_shortcut.shortcut, default_shortcut());
        assert!(settings.global_shortcut.enabled);
        assert_eq!(settings.last_workspace_id.as_deref(), Some("ws-2"));
    }
}
