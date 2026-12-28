use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::errors::AppResult;
use crate::services::group_service::GroupService;
use crate::services::settings_service::SettingsService;
use crate::workspace::manager::WorkspaceManager;

pub const QUICK_ADD_LABEL: &str = "quick-add";
/// 快速添加窗口再次被唤起时通知前端重置并聚焦输入框。
pub const EVENT_QUICK_ADD_SHOWN: &str = "quick-add://shown";
/// 主窗口监听的数据变化事件（快速添加创建任务后触发列表刷新）。
pub const EVENT_DATA_CHANGED: &str = "taskspace://data-changed";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuickAddWorkspace {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

/// 快速添加窗口可选的事项（用于需要归属事项时快速选择，不要求完整管理能力）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuickAddGroup {
    pub id: String,
    /// 已命名事项为名称；未命名事项为空字符串，由前端展示占位文案（V1.3.1）。
    pub name: String,
    /// 是否为尚未命名的事项（V1.3.1）。
    pub is_unnamed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuickAddContext {
    /// 已解析的目标工作空间（按默认工作空间 → 最近使用 → 首个可用工作空间顺序）。
    pub workspace_id: Option<String>,
    pub workspace_name: Option<String>,
    /// 当前可用的工作空间列表，供用户切换（均保证已打开数据库）。
    pub workspaces: Vec<QuickAddWorkspace>,
    /// 是否要求创建任务时必须选择所属事项（全局设置，默认 false）。
    pub require_task_group: bool,
    /// 目标工作空间下的可用事项（供快捷创建选择；为空时需先在主窗口创建事项）。
    pub groups: Vec<QuickAddGroup>,
}

fn create_and_show_quick_add_window(app: &AppHandle) {
    let url = WebviewUrl::App("index.html#/quick-add".into());
    let builder = WebviewWindowBuilder::new(app, QUICK_ADD_LABEL, url)
        .title("快速添加待办")
        .inner_size(560.0, 360.0)
        .min_inner_size(460.0, 240.0)
        .always_on_top(true)
        .skip_taskbar(true)
        .center();
    match builder.build() {
        Ok(window) => {
            let _ = window.show();
            let _ = window.set_focus();
        }
        Err(err) => {
            eprintln!("创建快速添加窗口失败：{err}");
        }
    }
}

/// 显示快速添加窗口：已存在则复用并通知前端重置，不存在则懒创建。
pub fn show_quick_add_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(QUICK_ADD_LABEL) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        let _ = window.emit(EVENT_QUICK_ADD_SHOWN, ());
        return;
    }
    create_and_show_quick_add_window(app);
}

/// 隐藏快速添加窗口（保留窗口实例以便下次快速显示）。
pub fn hide_quick_add_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(QUICK_ADD_LABEL) {
        let _ = window.hide();
    }
}

/// 快速添加成功：隐藏窗口并通知主窗口刷新数据。
pub fn close_quick_add_after_create(app: &AppHandle) {
    hide_quick_add_window(app);
    let _ = app.emit_to("main", EVENT_DATA_CHANGED, ());
}

/// 解析快速添加的目标工作空间：
/// 1. 用户设置的默认工作空间；
/// 2. 最近一次使用的工作空间（settings.json `lastWorkspaceId`）；
/// 3. 首个可用工作空间；
/// 4. 均不可用时返回空，由前端提示先打开主窗口创建工作空间。
pub fn resolve_quick_add_context(
    manager: &WorkspaceManager,
    settings: &SettingsService,
) -> AppResult<QuickAddContext> {
    let all = manager.list_workspaces()?;
    let ok_workspaces: Vec<_> = all.into_iter().filter(|w| w.status == "ok").collect();

    let app_settings = settings.get();
    let last_id = app_settings.last_workspace_id.clone();
    let require_task_group = app_settings.task_settings.require_task_group;
    let mut ordered: Vec<_> = ok_workspaces.clone();
    ordered.sort_by_key(|w| {
        if w.is_default {
            0
        } else if last_id.as_deref() == Some(w.id.as_str()) {
            1
        } else {
            2
        }
    });

    let mut chosen: Option<&crate::models::workspace::WorkspaceInfo> = None;
    for candidate in &ordered {
        if candidate.is_open {
            chosen = Some(candidate);
            break;
        }
        if manager.open_workspace(&candidate.id).is_ok() {
            chosen = Some(candidate);
            break;
        }
    }

    let groups = match chosen {
        Some(ws) => manager
            .get_open_db(&ws.id)
            .ok()
            .and_then(|db| GroupService::new(db).list_groups().ok())
            .unwrap_or_default()
            .into_iter()
            .map(|g| QuickAddGroup {
                id: g.id,
                name: g.name,
                is_unnamed: g.is_unnamed,
            })
            .collect(),
        None => Vec::new(),
    };

    Ok(QuickAddContext {
        workspace_id: chosen.map(|w| w.id.clone()),
        workspace_name: chosen.map(|w| w.name.clone()),
        workspaces: ok_workspaces
            .into_iter()
            .map(|w| QuickAddWorkspace {
                id: w.id,
                name: w.name,
                is_default: w.is_default,
            })
            .collect(),
        require_task_group,
        groups,
    })
}
