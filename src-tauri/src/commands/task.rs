use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::task::{
    CompleteTaskInput, CreateRelatedTaskInput, CreateTaskInput, ScheduleBatchResult,
    ScheduleTasksInput, SetTaskScheduledDateInput, SetTaskStatusInput, TaskDetail, TaskIdInput,
    TaskIdListInput, TaskSummary, UpdateTaskInput,
};
use crate::services::task_service::TaskService;
use crate::state::AppState;

#[tauri::command]
pub async fn task_create(
    state: State<'_, AppState>,
    input: CreateTaskInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).create_task(input)).await
}

#[tauri::command]
pub async fn task_get(
    state: State<'_, AppState>,
    input: TaskIdInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).get_task(&input.id)).await
}

#[tauri::command]
pub async fn task_update(
    state: State<'_, AppState>,
    input: UpdateTaskInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).update_task(input)).await
}

#[tauri::command]
pub async fn task_delete(
    state: State<'_, AppState>,
    input: TaskIdInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).delete_task(&input.id)).await
}

#[tauri::command]
pub async fn task_complete(
    state: State<'_, AppState>,
    input: CompleteTaskInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).complete_task(input)).await
}

#[tauri::command]
pub async fn task_reopen(
    state: State<'_, AppState>,
    input: TaskIdInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).reopen_task(&input.id)).await
}

#[tauri::command]
pub async fn task_list_pending(
    state: State<'_, AppState>,
    input: TaskIdListInput,
) -> Result<Vec<TaskSummary>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).list_pending()).await
}

#[tauri::command]
pub async fn task_list_completed(
    state: State<'_, AppState>,
    input: TaskIdListInput,
) -> Result<Vec<TaskSummary>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).list_completed()).await
}

#[tauri::command]
pub async fn task_set_scheduled_date(
    state: State<'_, AppState>,
    input: SetTaskScheduledDateInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    let task_id = input.task_id;
    let scheduled_date = input.scheduled_date;
    run_blocking(move || TaskService::new(db).set_scheduled_date(&task_id, scheduled_date)).await
}

#[tauri::command]
pub async fn task_clear_scheduled_date(
    state: State<'_, AppState>,
    input: TaskIdInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    let task_id = input.id;
    run_blocking(move || TaskService::new(db).clear_scheduled_date(&task_id)).await
}

#[tauri::command]
pub async fn task_list_terminated(
    state: State<'_, AppState>,
    input: TaskIdListInput,
) -> Result<Vec<TaskSummary>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).list_terminated()).await
}

#[tauri::command]
pub async fn task_set_status(
    state: State<'_, AppState>,
    input: SetTaskStatusInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).set_task_status(input)).await
}

#[tauri::command]
pub async fn task_create_derived(
    state: State<'_, AppState>,
    input: CreateRelatedTaskInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).create_derived_task(input)).await
}

#[tauri::command]
pub async fn task_create_superseding(
    state: State<'_, AppState>,
    input: CreateRelatedTaskInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).create_superseding_task(input)).await
}

#[tauri::command]
pub async fn task_create_following(
    state: State<'_, AppState>,
    input: CreateRelatedTaskInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TaskService::new(db).create_following_task(input)).await
}

#[tauri::command]
pub async fn task_schedule_batch(
    state: State<'_, AppState>,
    input: ScheduleTasksInput,
) -> Result<ScheduleBatchResult, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    let task_ids = input.task_ids;
    let scheduled_date = input.scheduled_date;
    run_blocking(move || TaskService::new(db).schedule_tasks_batch(task_ids, &scheduled_date)).await
}
