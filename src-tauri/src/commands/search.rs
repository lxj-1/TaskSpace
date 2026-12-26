use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::services::search_service::{SearchQuery, SearchResult, SearchService};
use crate::state::AppState;

#[tauri::command]
pub async fn search_tasks(
    state: State<'_, AppState>,
    input: SearchQuery,
) -> Result<Vec<SearchResult>, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || SearchService::new(db).search(input)).await
}
