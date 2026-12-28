use tauri::{AppHandle, State};

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::services::settings_service::{
    AppSettings, SetLastWorkspaceInput, UpdateAppearanceInput, UpdateGlobalShortcutInput,
    UpdateTaskSettingsInput,
};
use crate::shortcut::ShortcutStatus;
use crate::state::AppState;

#[tauri::command]
pub fn settings_get(state: State<'_, AppState>) -> AppSettings {
    state.settings.get()
}

#[tauri::command]
pub async fn settings_update_appearance(
    state: State<'_, AppState>,
    input: UpdateAppearanceInput,
) -> Result<AppSettings, ApiError> {
    let settings = state.settings.clone();
    run_blocking(move || settings.update_appearance(input)).await
}

#[tauri::command]
pub async fn settings_update_task_settings(
    state: State<'_, AppState>,
    input: UpdateTaskSettingsInput,
) -> Result<AppSettings, ApiError> {
    let settings = state.settings.clone();
    run_blocking(move || settings.update_task_settings(input)).await
}

#[tauri::command]
pub fn global_shortcut_status(state: State<'_, AppState>) -> ShortcutStatus {
    state.shortcuts.status()
}

#[tauri::command]
pub async fn settings_update_global_shortcut(
    state: State<'_, AppState>,
    app: AppHandle,
    input: UpdateGlobalShortcutInput,
) -> Result<ShortcutStatus, ApiError> {
    let shortcuts = state.shortcuts.clone();
    run_blocking(move || shortcuts.update(&app, input)).await
}

#[tauri::command]
pub async fn settings_set_last_workspace(
    state: State<'_, AppState>,
    input: SetLastWorkspaceInput,
) -> Result<AppSettings, ApiError> {
    let settings = state.settings.clone();
    run_blocking(move || settings.set_last_workspace(input.workspace_id.as_deref())).await
}
