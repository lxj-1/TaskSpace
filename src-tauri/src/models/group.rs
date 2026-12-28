use serde::{Deserialize, Serialize};

use super::task::TaskSummary;

/// 事项（任务分组）。软删除保留历史，删除后成员任务变为未归类。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskGroup {
    pub id: String,
    /// 已命名时为首尾去空白后的名称；未命名事项为空字符串（占位文案不落库）。
    pub name: String,
    /// 是否为尚未命名的事项（V1.3.1）。未命名事项 name 恒为空字符串。
    pub is_unnamed: bool,
    pub description: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
}

/// 事项列表摘要：包含任务统计与最近活动时间。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskGroupSummary {
    pub id: String,
    pub name: String,
    /// 是否为尚未命名的事项（V1.3.1）。
    pub is_unnamed: bool,
    pub description: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// 当前包含的未删除任务总数（含所有状态）。
    pub task_total: i64,
    /// 待办中的任务数量（status = 0）。
    pub task_pending: i64,
    /// 已完成任务数量（status = 1）。
    pub task_completed: i64,
    /// 最近活动时间：事项自身更新、成员任务更新或成员任务事件的最晚时间。
    pub last_activity_at: i64,
}

/// 事项内部 / 跨事项的任务关系边（用于关系视图）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GroupRelationEdge {
    pub id: String,
    pub source_task_id: String,
    pub source_title: String,
    pub source_status: i64,
    pub target_task_id: String,
    pub target_title: String,
    pub target_status: i64,
    pub relation_type: String,
    pub note: String,
    pub created_at: i64,
}

/// 事项级事件（创建 / 编辑 / 删除）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskGroupEvent {
    pub id: String,
    pub group_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub created_at: i64,
}

/// 事项时间线条目：合并任务事件与事项事件。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEntry {
    pub id: String,
    /// 事件来源：`task`（任务事件）或 `group`（事项事件）。
    pub source: String,
    pub event_type: String,
    pub task_id: Option<String>,
    pub task_title: Option<String>,
    pub group_id: String,
    pub payload: serde_json::Value,
    pub created_at: i64,
}

/// 事项详情：事项摘要 + 成员任务 + 内部关系 + 跨事项关系提示。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskGroupDetail {
    pub group: TaskGroupSummary,
    pub tasks: Vec<TaskSummary>,
    /// 两个端点都属于当前事项的关系（关系图主要连线）。
    pub relations: Vec<GroupRelationEdge>,
    /// 仅一个端点属于当前事项的关系（外部关联提示，不改变归属）。
    pub external_relations: Vec<GroupRelationEdge>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskGroupListInput {
    pub workspace_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskGroupIdInput {
    pub workspace_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskGroupInput {
    pub workspace_id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTaskGroupInput {
    pub workspace_id: String,
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}
