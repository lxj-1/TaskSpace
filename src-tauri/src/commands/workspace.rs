use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::workspace::{
    CreateWorkspaceInput, RelocateWorkspaceInput, RenameWorkspaceInput, SetAgentAccessInput,
    WorkspaceIdInput, WorkspaceInfo,
};
use crate::state::AppState;

#[tauri::command]
pub async fn workspace_list(state: State<'_, AppState>) -> Result<Vec<WorkspaceInfo>, ApiError> {
    let manager = state.workspaces.clone();
    run_blocking(move || manager.list_workspaces()).await
}

#[tauri::command]
pub async fn workspace_create(
    state: State<'_, AppState>,
    input: CreateWorkspaceInput,
) -> Result<WorkspaceInfo, ApiError> {
    let manager = state.workspaces.clone();
    run_blocking(move || manager.create_workspace(&input.name, &input.parent_path)).await
}

#[tauri::command]
pub async fn workspace_open(
    state: State<'_, AppState>,
    input: WorkspaceIdInput,
) -> Result<WorkspaceInfo, ApiError> {
    let manager = state.workspaces.clone();
    run_blocking(move || manager.open_workspace(&input.id)).await
}

#[tauri::command]
pub async fn workspace_close(
    state: State<'_, AppState>,
    input: WorkspaceIdInput,
) -> Result<(), ApiError> {
    let manager = state.workspaces.clone();
    run_blocking(move || manager.close_workspace(&input.id)).await
}

#[tauri::command]
pub async fn workspace_rename(
    state: State<'_, AppState>,
    input: RenameWorkspaceInput,
) -> Result<WorkspaceInfo, ApiError> {
    let manager = state.workspaces.clone();
    run_blocking(move || manager.rename_workspace(&input.id, &input.name)).await
}

#[tauri::command]
pub async fn workspace_relocate(
    state: State<'_, AppState>,
    input: RelocateWorkspaceInput,
) -> Result<WorkspaceInfo, ApiError> {
    let manager = state.workspaces.clone();
    run_blocking(move || manager.relocate_workspace(&input.id, &input.new_path)).await
}

#[tauri::command]
pub async fn workspace_set_default(
    state: State<'_, AppState>,
    input: WorkspaceIdInput,
) -> Result<WorkspaceInfo, ApiError> {
    let manager = state.workspaces.clone();
    run_blocking(move || manager.set_default_workspace(&input.id)).await
}

#[tauri::command]
pub async fn workspace_set_agent_access(
    state: State<'_, AppState>,
    input: SetAgentAccessInput,
) -> Result<WorkspaceInfo, ApiError> {
    let manager = state.workspaces.clone();
    run_blocking(move || manager.set_agent_access(&input.id, input.enabled)).await
}
