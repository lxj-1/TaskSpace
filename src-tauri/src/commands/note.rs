use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::note::{
    CreateNoteInput, DeleteNoteInput, ListNotesInput, TaskNote, UpdateNoteInput,
};
use crate::services::note_service::NoteService;
use crate::state::AppState;

#[tauri::command]
pub async fn note_add(
    state: State<'_, AppState>,
    input: CreateNoteInput,
) -> Result<TaskNote, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || NoteService::new(db).add_note(&input.task_id, &input.content)).await
}

#[tauri::command]
pub async fn note_update(
    state: State<'_, AppState>,
    input: UpdateNoteInput,
) -> Result<TaskNote, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || NoteService::new(db).update_note(&input.id, &input.content)).await
}

#[tauri::command]
pub async fn note_delete(
    state: State<'_, AppState>,
    input: DeleteNoteInput,
) -> Result<(), ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || NoteService::new(db).delete_note(&input.id)).await
}

#[tauri::command]
pub async fn note_list(
    state: State<'_, AppState>,
    input: ListNotesInput,
) -> Result<Vec<TaskNote>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || NoteService::new(db).list_notes(&input.task_id)).await
}
