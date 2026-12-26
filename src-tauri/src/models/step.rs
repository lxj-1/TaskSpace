use serde::{Deserialize, Serialize};

/// 待办的实际执行步骤。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskStep {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub sort_order: i64,
    pub is_completed: bool,
    pub completed_at: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateStepInput {
    pub workspace_id: String,
    pub task_id: String,
    pub title: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStepInput {
    pub workspace_id: String,
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteStepInput {
    pub workspace_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetStepCompletedInput {
    pub workspace_id: String,
    pub id: String,
    pub completed: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReorderStepsInput {
    pub workspace_id: String,
    pub task_id: String,
    pub ordered_ids: Vec<String>,
}
