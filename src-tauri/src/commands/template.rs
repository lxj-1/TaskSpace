use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::task::TaskDetail;
use crate::models::template::{
    CreateTaskFromTemplateInput, CreateTemplateInput, TaskTemplate, TemplateIdInput,
    TemplateListInput, UpdateTemplateInput,
};
use crate::services::template_service::TemplateService;
use crate::state::AppState;

#[tauri::command]
pub async fn template_create(
    state: State<'_, AppState>,
    input: CreateTemplateInput,
) -> Result<TaskTemplate, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TemplateService::new(db).create_template(input)).await
}

#[tauri::command]
pub async fn template_get(
    state: State<'_, AppState>,
    input: TemplateIdInput,
) -> Result<TaskTemplate, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TemplateService::new(db).get_template(&input.id)).await
}

#[tauri::command]
pub async fn template_update(
    state: State<'_, AppState>,
    input: UpdateTemplateInput,
) -> Result<TaskTemplate, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TemplateService::new(db).update_template(input)).await
}

#[tauri::command]
pub async fn template_delete(
    state: State<'_, AppState>,
    input: TemplateIdInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TemplateService::new(db).delete_template(&input.id)).await
}

#[tauri::command]
pub async fn template_list(
    state: State<'_, AppState>,
    input: TemplateListInput,
) -> Result<Vec<TaskTemplate>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TemplateService::new(db).list_templates()).await
}

#[tauri::command]
pub async fn template_create_task(
    state: State<'_, AppState>,
    input: CreateTaskFromTemplateInput,
) -> Result<TaskDetail, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || TemplateService::new(db).create_task_from_template(input)).await
}
