use tauri::State;

use crate::commands::run_blocking;
use crate::errors::ApiError;
use crate::models::calendar::{CalendarRangeQuery, CalendarRangeResult};
use crate::services::calendar_service::CalendarService;
use crate::state::AppState;

#[tauri::command]
pub async fn calendar_get_range(
    state: State<'_, AppState>,
    input: CalendarRangeQuery,
) -> Result<CalendarRangeResult, ApiError> {
    let db = state
        .workspaces
        .get_open_db(&input.workspace_id)
        .map_err(ApiError::from)?;
    run_blocking(move || CalendarService::new(db).get_range(input)).await
}
