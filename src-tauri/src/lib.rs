pub mod agent;
pub mod commands;
pub mod database;
pub mod errors;
pub mod models;
pub mod quick_add;
pub mod services;
pub mod shortcut;
pub mod state;
pub mod utils;
pub mod workspace;

#[cfg(test)]
mod tests;

use std::sync::atomic::Ordering;
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::services::reminder_service::ReminderService;
use crate::state::AppState;
use crate::workspace::WorkspaceManager;

/// 提醒检查间隔（秒）。
const REMINDER_INTERVAL_SECS: u64 = 15;

pub(crate) fn show_main_window(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let show_item = MenuItem::with_id(app, "show", "显示主窗口", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出 TaskSpace", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("TaskSpace")
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => {
                let state = app.state::<AppState>();
                state.quitting.store(true, Ordering::SeqCst);
                // 应用退出前注销全局快捷键。
                state.shortcuts.shutdown(app);
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// 后台提醒调度器：定期扫描所有已打开工作空间中的到期提醒并发送系统通知。
///
/// 通过数据库原子认领（status 0 → 1）防止重复通知。
fn spawn_reminder_scheduler(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(REMINDER_INTERVAL_SECS));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            let Some(state) = app.try_state::<AppState>() else {
                continue;
            };
            let open_ids = state.workspaces.list_open_ids();
            if open_ids.is_empty() {
                continue;
            }
            let now = crate::utils::now_ms();
            let handle = app.clone();
            let claimed = tokio::task::spawn_blocking(move || -> Vec<String> {
                let Some(state) = handle.try_state::<AppState>() else {
                    return Vec::new();
                };
                let mut titles = Vec::new();
                for id in open_ids {
                    if let Ok(db) = state.workspaces.get_open_db(&id) {
                        if let Ok(items) = ReminderService::new(db).claim_due_reminders(now) {
                            for (_reminder, title) in items {
                                titles.push(title);
                            }
                        }
                    }
                }
                titles
            })
            .await
            .unwrap_or_default();

            for title in claimed {
                let _ = app
                    .notification()
                    .builder()
                    .title("TaskSpace 提醒")
                    .body(format!("待办提醒：{title}"))
                    .show();
            }
        }
    });
}

/// 启动时打开所有已知工作空间（路径有效者），确保未触发提醒在应用启动后恢复调度。
fn spawn_open_all_workspaces(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let _ = tokio::task::spawn_blocking(move || -> Result<(), ()> {
            let Some(state) = app.try_state::<AppState>() else {
                return Ok(());
            };
            let list = state.workspaces.list_workspaces().map_err(|_| ())?;
            for info in list {
                if !info.is_open && info.status == "ok" {
                    let _ = state.workspaces.open_workspace(&info.id);
                }
            }
            Ok(())
        })
        .await;
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        quick_add::show_quick_add_window(app);
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let data_dir = app.path().app_data_dir()?;
            let default_root = data_dir.join("TaskSpaceData");
            let workspaces = WorkspaceManager::new(config_dir.clone())?;
            let version = app.package_info().version.to_string();
            let state = AppState::new(workspaces, config_dir, default_root, version);
            app.manage(state);

            // 按已保存设置注册全局快捷键；失败只记录状态，不阻止应用启动。
            {
                let state = app.state::<AppState>();
                state.shortcuts.init(app.handle());
            }

            setup_tray(app)?;
            spawn_open_all_workspaces(app.handle().clone());
            spawn_reminder_scheduler(app.handle().clone());

            #[cfg(target_os = "macos")]
            {
                let _ = app.notification().request_permission();
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let state = window.app_handle().state::<AppState>();
                if !state.quitting.load(Ordering::SeqCst) {
                    // 关闭主窗口默认隐藏到托盘，提醒调度继续工作。
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app::app_info,
            commands::workspace::workspace_list,
            commands::workspace::workspace_create,
            commands::workspace::workspace_open,
            commands::workspace::workspace_close,
            commands::workspace::workspace_rename,
            commands::workspace::workspace_relocate,
            commands::workspace::workspace_set_default,
            commands::workspace::workspace_set_agent_access,
            commands::task::task_create,
            commands::task::task_get,
            commands::task::task_update,
            commands::task::task_delete,
            commands::task::task_complete,
            commands::task::task_reopen,
            commands::task::task_list_pending,
            commands::task::task_list_completed,
            commands::task::task_list_terminated,
            commands::task::task_set_status,
            commands::task::task_create_derived,
            commands::task::task_create_superseding,
            commands::task::task_create_following,
            commands::group::group_list,
            commands::group::group_get,
            commands::group::group_create,
            commands::group::group_update,
            commands::group::group_delete,
            commands::group::group_timeline,
            commands::attachment::attachment_add,
            commands::attachment::attachment_list,
            commands::attachment::attachment_delete,
            commands::attachment::attachment_preview,
            commands::attachment::attachment_open,
            commands::attachment::attachment_reveal,
            commands::attachment::attachment_check,
            commands::task::task_set_scheduled_date,
            commands::task::task_clear_scheduled_date,
            commands::task::task_schedule_batch,
            commands::calendar::calendar_get_range,
            commands::settings::settings_get,
            commands::settings::settings_update_appearance,
            commands::settings::settings_update_global_shortcut,
            commands::settings::settings_set_last_workspace,
            commands::settings::settings_update_task_settings,
            commands::settings::global_shortcut_status,
            commands::quick_add::quick_add_context,
            commands::quick_add::quick_add_hide,
            commands::quick_add::quick_add_close,
            commands::quick_add::quick_add_open_main,
            commands::note::note_add,
            commands::note::note_update,
            commands::note::note_delete,
            commands::note::note_list,
            commands::step::step_add,
            commands::step::step_update,
            commands::step::step_delete,
            commands::step::step_set_completed,
            commands::step::step_reorder,
            commands::template::template_create,
            commands::template::template_get,
            commands::template::template_update,
            commands::template::template_delete,
            commands::template::template_list,
            commands::template::template_create_task,
            commands::search::search_tasks,
            commands::reminder::reminder_create,
            commands::reminder::reminder_update,
            commands::reminder::reminder_cancel,
            commands::backup::workspace_backup,
            commands::backup::workspace_verify_backup,
            commands::backup::workspace_restore,
        ])
        .run(tauri::generate_context!())
        .expect("TaskSpace 启动失败");
}
