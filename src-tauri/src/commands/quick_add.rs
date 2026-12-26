use tauri::{AppHandle, State};

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::quick_add::{self, QuickAddContext};
use crate::state::AppState;

#[tauri::command]
pub async fn quick_add_context(state: State<'_, AppState>) -> Result<QuickAddContext, ApiError> {
    let manager = state.workspaces.clone();
    let settings = state.settings.clone();
    run_blocking(move || quick_add::resolve_quick_add_context(&manager, &settings)).await
}

#[tauri::command]
pub fn quick_add_hide(app: AppHandle) {
    quick_add::hide_quick_add_window(&app);
}

#[tauri::command]
pub fn quick_add_close(app: AppHandle) {
    quick_add::close_quick_add_after_create(&app);
}

#[tauri::command]
pub fn quick_add_open_main(app: AppHandle) {
    crate::show_main_window(&app);
    quick_add::hide_quick_add_window(&app);
}
