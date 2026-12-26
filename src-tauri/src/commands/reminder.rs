use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::reminder::{
    CancelReminderInput, CreateReminderInput, Reminder, UpdateReminderInput,
};
use crate::services::reminder_service::ReminderService;
use crate::state::AppState;

#[tauri::command]
pub async fn reminder_create(
    state: State<'_, AppState>,
    input: CreateReminderInput,
) -> Result<Reminder, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || ReminderService::new(db).create_reminder(&input.task_id, input.remind_at))
        .await
}

#[tauri::command]
pub async fn reminder_update(
    state: State<'_, AppState>,
    input: UpdateReminderInput,
) -> Result<Reminder, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || ReminderService::new(db).update_reminder(&input.id, input.remind_at)).await
}

#[tauri::command]
pub async fn reminder_cancel(
    state: State<'_, AppState>,
    input: CancelReminderInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || ReminderService::new(db).cancel_reminder(&input.task_id)).await
}
