use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::attachment::{
    AddAttachmentsInput, Attachment, AttachmentCheckInput, AttachmentCheckResult,
    AttachmentIdInput, AttachmentListInput, AttachmentPreview,
};
use crate::services::attachment_service::AttachmentService;
use crate::state::AppState;

#[tauri::command]
pub async fn attachment_add(
    state: State<'_, AppState>,
    input: AddAttachmentsInput,
) -> Result<Vec<Attachment>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || {
        AttachmentService::new(db).add_attachments(&input.note_id, input.source_paths)
    })
    .await
}

#[tauri::command]
pub async fn attachment_list(
    state: State<'_, AppState>,
    input: AttachmentListInput,
) -> Result<Vec<Attachment>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || AttachmentService::new(db).list_by_note(&input.note_id)).await
}

#[tauri::command]
pub async fn attachment_delete(
    state: State<'_, AppState>,
    input: AttachmentIdInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || AttachmentService::new(db).delete_attachment(&input.id)).await
}

#[tauri::command]
pub async fn attachment_preview(
    state: State<'_, AppState>,
    input: AttachmentIdInput,
) -> Result<AttachmentPreview, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || AttachmentService::new(db).preview(&input.id)).await
}

#[tauri::command]
pub async fn attachment_open(
    state: State<'_, AppState>,
    input: AttachmentIdInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || AttachmentService::new(db).open(&input.id)).await
}

#[tauri::command]
pub async fn attachment_reveal(
    state: State<'_, AppState>,
    input: AttachmentIdInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || AttachmentService::new(db).reveal(&input.id)).await
}

#[tauri::command]
pub async fn attachment_check(
    state: State<'_, AppState>,
    input: AttachmentCheckInput,
) -> Result<AttachmentCheckResult, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || AttachmentService::new(db).check_integrity()).await
}
