use serde::Deserialize;
use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::workspace::WorkspaceInfo;
use crate::services::backup_service::{BackupResult, BackupVerification};
use crate::state::AppState;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupWorkspaceInput {
    pub workspace_id: String,
    pub destination_dir: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyBackupInput {
    pub backup_path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreWorkspaceInput {
    pub backup_path: String,
    pub destination_path: String,
}

#[tauri::command]
pub async fn workspace_backup(
    state: State<'_, AppState>,
    input: BackupWorkspaceInput,
) -> Result<BackupResult, ApiError> {
    let backups = state.backups.clone();
    run_blocking(move || backups.backup_workspace(&input.workspace_id, &input.destination_dir))
        .await
}

#[tauri::command]
pub async fn workspace_verify_backup(
    state: State<'_, AppState>,
    input: VerifyBackupInput,
) -> Result<BackupVerification, ApiError> {
    let backups = state.backups.clone();
    run_blocking(move || backups.verify_backup(&input.backup_path)).await
}

#[tauri::command]
pub async fn workspace_restore(
    state: State<'_, AppState>,
    input: RestoreWorkspaceInput,
) -> Result<WorkspaceInfo, ApiError> {
    let backups = state.backups.clone();
    run_blocking(move || backups.restore_workspace(&input.backup_path, &input.destination_path))
        .await
}
