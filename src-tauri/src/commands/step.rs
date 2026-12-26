use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::step::{
    CreateStepInput, DeleteStepInput, ReorderStepsInput, SetStepCompletedInput, TaskStep,
    UpdateStepInput,
};
use crate::services::step_service::StepService;
use crate::state::AppState;

#[tauri::command]
pub async fn step_add(
    state: State<'_, AppState>,
    input: CreateStepInput,
) -> Result<TaskStep, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || StepService::new(db).add_step(&input.task_id, &input.title)).await
}

#[tauri::command]
pub async fn step_update(
    state: State<'_, AppState>,
    input: UpdateStepInput,
) -> Result<TaskStep, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || StepService::new(db).update_step(&input.id, &input.title)).await
}

#[tauri::command]
pub async fn step_delete(
    state: State<'_, AppState>,
    input: DeleteStepInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || StepService::new(db).delete_step(&input.id)).await
}

#[tauri::command]
pub async fn step_set_completed(
    state: State<'_, AppState>,
    input: SetStepCompletedInput,
) -> Result<TaskStep, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || StepService::new(db).set_step_completed(&input.id, input.completed)).await
}

#[tauri::command]
pub async fn step_reorder(
    state: State<'_, AppState>,
    input: ReorderStepsInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || StepService::new(db).reorder_steps(&input.task_id, &input.ordered_ids))
        .await
}
