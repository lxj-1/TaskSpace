use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::group::{
    CreateTaskGroupInput, TaskGroupDetail, TaskGroupIdInput, TaskGroupListInput,
    TaskGroupSummary, TimelineEntry, UpdateTaskGroupInput,
};
use crate::services::group_service::GroupService;
use crate::state::AppState;

#[tauri::command]
pub async fn group_list(
    state: State<'_, AppState>,
    input: TaskGroupListInput,
) -> Result<Vec<TaskGroupSummary>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || GroupService::new(db).list_groups()).await
}

#[tauri::command]
pub async fn group_get(
    state: State<'_, AppState>,
    input: TaskGroupIdInput,
) -> Result<TaskGroupDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    let group_id = input.id;
    run_blocking(move || GroupService::new(db).get_group(&group_id)).await
}

#[tauri::command]
pub async fn group_create(
    state: State<'_, AppState>,
    input: CreateTaskGroupInput,
) -> Result<TaskGroupSummary, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || GroupService::new(db).create_group(input)).await
}

#[tauri::command]
pub async fn group_update(
    state: State<'_, AppState>,
    input: UpdateTaskGroupInput,
) -> Result<TaskGroupSummary, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || GroupService::new(db).update_group(input)).await
}

#[tauri::command]
pub async fn group_delete(
    state: State<'_, AppState>,
    input: TaskGroupIdInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    let group_id = input.id;
    run_blocking(move || GroupService::new(db).delete_group(&group_id)).await
}

#[tauri::command]
pub async fn group_timeline(
    state: State<'_, AppState>,
    input: TaskGroupIdInput,
) -> Result<Vec<TimelineEntry>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    let group_id = input.id;
    run_blocking(move || GroupService::new(db).timeline(&group_id)).await
}
