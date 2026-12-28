use serde::{Deserialize, Serialize};

use super::attachment::Attachment;
use super::note::TaskNote;
use super::reminder::Reminder;
use super::step::TaskStep;
use crate::models::deserialize_double_option;

pub const STATUS_PENDING: i64 = 0;
/// 待处理（V1.2 语义名，与 STATUS_PENDING 等值）。
pub const STATUS_TODO: i64 = 0;
pub const STATUS_COMPLETED: i64 = 1;
pub const STATUS_CANCELLED: i64 = 2;
pub const STATUS_ON_HOLD: i64 = 3;
pub const STATUS_SUPERSEDED: i64 = 4;

pub const RELATION_DERIVED_FROM: &str = "DERIVED_FROM";
pub const RELATION_SUPERSEDES: &str = "SUPERSEDES";
/// 后续任务：新任务自然承接原任务；不改变原任务状态。
pub const RELATION_FOLLOWS: &str = "FOLLOWS";

pub const PRIORITY_NORMAL: i64 = 0;
pub const PRIORITY_HIGH: i64 = 1;

pub fn is_valid_status(status: i64) -> bool {
    (STATUS_TODO..=STATUS_SUPERSEDED).contains(&status)
}

/// 是否为活动任务（待办）。
pub fn is_active_status(status: i64) -> bool {
    status == STATUS_TODO
}

/// 是否为已终止状态（已取消 / 已搁置 / 已被替代）。
pub fn is_terminated_status(status: i64) -> bool {
    matches!(
        status,
        STATUS_CANCELLED | STATUS_ON_HOLD | STATUS_SUPERSEDED
    )
}

pub fn status_label(status: i64) -> &'static str {
    match status {
        STATUS_TODO => "TODO",
        STATUS_COMPLETED => "COMPLETED",
        STATUS_CANCELLED => "CANCELLED",
        STATUS_ON_HOLD => "ON_HOLD",
        STATUS_SUPERSEDED => "SUPERSEDED",
        _ => "UNKNOWN",
    }
}

/// 数据库中的任务完整记录。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: i64,
    pub priority: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub due_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub completion_note: String,
    pub template_id: Option<String>,
    pub deleted_at: Option<i64>,
    /// 计划完成日期（自然日 `YYYY-MM-DD`），与截止时间 `due_at` 相互独立。
    pub scheduled_date: Option<String>,
    /// 当前非活动状态的简短原因（待办 / 已完成时为空）。
    pub status_reason: String,
    /// 进入当前状态的时间（UTC 毫秒）。旧版本未记录时为空，不推测历史。
    pub status_changed_at: Option<i64>,
    /// 所属事项 ID（V1.3）。为空表示未归类。
    pub group_id: Option<String>,
    /// 当前行动（V1.3）：当前最应该执行的具体动作，可为空。
    pub current_action: String,
}

/// 列表展示使用的任务摘要。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskSummary {
    pub id: String,
    pub title: String,
    pub description: String,
    pub status: i64,
    pub priority: i64,
    pub created_at: i64,
    pub updated_at: i64,
    pub due_at: Option<i64>,
    pub completed_at: Option<i64>,
    pub completion_note: String,
    pub step_total: i64,
    pub step_completed: i64,
    pub note_count: i64,
    /// 待提醒提醒时间（仅待触发提醒），用于列表展示。
    pub reminder_at: Option<i64>,
    /// 计划完成日期（自然日 `YYYY-MM-DD`）。
    pub scheduled_date: Option<String>,
    /// 当前非活动状态的简短原因。
    pub status_reason: String,
    /// 进入当前状态的时间（UTC 毫秒）。
    pub status_changed_at: Option<i64>,
    /// 所属事项 ID（为空表示未归类）。
    pub group_id: Option<String>,
    /// 当前行动（可为空）。
    pub current_action: String,
}

/// 任务关系记录（数据库中原始行）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskRelation {
    pub id: String,
    pub source_task_id: String,
    pub target_task_id: String,
    pub relation_type: String,
    pub note: String,
    pub created_at: i64,
}

/// 从当前任务视角看到的一条任务关系（含关联任务摘要信息）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskRelationView {
    pub id: String,
    pub relation_type: String,
    pub note: String,
    pub created_at: i64,
    /// 当前任务在该关系中的角色：`source`（新任务）或 `target`（原任务）。
    pub role: String,
    pub related_task_id: String,
    pub related_title: String,
    pub related_status: i64,
    pub related_status_reason: String,
    pub related_created_at: i64,
    pub related_completed_at: Option<i64>,
    /// 关联任务的软删除时间（软删除不会移除任务关系）。
    pub related_deleted_at: Option<i64>,
}

/// 任务重要变化事件。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskEvent {
    pub id: String,
    pub task_id: String,
    pub event_type: String,
    pub payload: serde_json::Value,
    pub created_at: i64,
}

/// 任务详情：任务 + 步骤 + 说明 + 提醒 + 事件历史。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskDetail {
    pub task: Task,
    pub steps: Vec<TaskStep>,
    pub notes: Vec<TaskNote>,
    pub reminder: Option<Reminder>,
    pub events: Vec<TaskEvent>,
    /// 与当前任务相关的衍生 / 替代 / 后续关系。
    pub relations: Vec<TaskRelationView>,
    /// 任务全部过程记录下的附件元数据（按创建时间升序）。
    pub attachments: Vec<Attachment>,
}

/// 创建待办输入。仅 `title` 必填。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskInput {
    pub workspace_id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub due_at: Option<i64>,
    #[serde(default)]
    pub reminder_at: Option<i64>,
    #[serde(default)]
    pub priority: Option<i64>,
    /// 可选：从模板创建（模板步骤 ID 用于 completedStepIds）。
    #[serde(default)]
    pub template_id: Option<String>,
    /// 可选：预先勾选已完成的模板步骤 ID。
    #[serde(default)]
    pub completed_step_ids: Vec<String>,
    /// 可选：计划完成日期（`YYYY-MM-DD`）。
    #[serde(default)]
    pub scheduled_date: Option<String>,
    /// 可选：所属事项 ID（为空表示未归类）。
    #[serde(default)]
    pub group_id: Option<String>,
    /// 可选：当前行动。
    #[serde(default)]
    pub current_action: Option<String>,
}

/// 更新待办输入。仅提供的字段会被修改；`dueAt: null` 表示清空截止时间。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTaskInput {
    pub workspace_id: String,
    pub id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub priority: Option<i64>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub due_at: Option<Option<i64>>,
    /// 完成说明：仅已完成任务允许修改。
    #[serde(default)]
    pub completion_note: Option<String>,
    /// 计划完成日期：省略表示不修改；`null` 表示取消计划；字符串表示设置/修改。
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub scheduled_date: Option<Option<String>>,
    /// 所属事项：省略表示不修改；`null` 表示移出事项；字符串表示加入/移动到指定事项。
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub group_id: Option<Option<String>>,
    /// 当前行动：省略表示不修改；空字符串表示清空。
    #[serde(default)]
    pub current_action: Option<String>,
}

/// 设置 / 取消单个任务的计划日期。`scheduled_date` 为 `null` 时取消计划。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetTaskScheduledDateInput {
    pub workspace_id: String,
    pub task_id: String,
    #[serde(default)]
    pub scheduled_date: Option<String>,
}

/// 批量设置计划日期输入。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleTasksInput {
    pub workspace_id: String,
    pub task_ids: Vec<String>,
    pub scheduled_date: String,
}

/// 批量安排结果。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleBatchResult {
    pub updated_count: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskIdInput {
    pub workspace_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskIdListInput {
    pub workspace_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompleteTaskInput {
    pub workspace_id: String,
    pub id: String,
    #[serde(default)]
    pub completion_note: Option<String>,
}

/// 任务状态转换输入（取消 / 搁置 / 恢复 / 重新打开等）。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetTaskStatusInput {
    pub workspace_id: String,
    pub id: String,
    pub status: i64,
    #[serde(default)]
    pub reason: Option<String>,
}

/// 在当前任务基础上创建衍生任务或替代任务。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRelatedTaskInput {
    pub workspace_id: String,
    /// 原任务 ID。
    pub source_task_id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub priority: Option<i64>,
    #[serde(default)]
    pub due_at: Option<i64>,
    #[serde(default)]
    pub scheduled_date: Option<String>,
    /// 关系说明 / 替代原因。
    #[serde(default)]
    pub note: Option<String>,
    /// 衍生任务：是否复制原任务未完成的步骤。
    #[serde(default)]
    pub copy_unfinished_steps: bool,
    /// 替代任务：原任务已存在替代任务时是否确认继续创建。
    #[serde(default)]
    pub confirm_existing_supersede: bool,
    /// 所属事项：省略表示继承原任务事项；`null` 表示不归入任何事项；字符串表示指定事项。
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub group_id: Option<Option<String>>,
    /// 可选：当前行动。
    #[serde(default)]
    pub current_action: Option<String>,
    /// 可选：本次创建的幂等键（V1.3.1）。同一键重复提交时返回已创建的任务，不重复创建事项 / 任务 / 关系。
    #[serde(default)]
    pub request_id: Option<String>,
}
