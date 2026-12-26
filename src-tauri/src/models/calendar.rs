use serde::{Deserialize, Serialize};

use super::task::TaskSummary;

fn default_true() -> bool {
    true
}

/// 日历范围查询参数。所有日期均为用户本地自然日 `YYYY-MM-DD`。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarRangeQuery {
    pub workspace_id: String,
    pub start_date: String,
    pub end_date: String,
    #[serde(default = "default_true")]
    pub include_completed: bool,
    #[serde(default = "default_true")]
    pub include_scheduled: bool,
    #[serde(default = "default_true")]
    pub include_due: bool,
}

/// 日历中的任务条目：任务摘要 + 当天归属标记。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarTaskItem {
    pub task: TaskSummary,
    pub scheduled_date: Option<String>,
    pub due_at: Option<i64>,
    pub completed_at: Option<i64>,
    /// 该任务在此日期被计划（未完成任务的 scheduled_date 等于该日期）。
    pub is_scheduled: bool,
    /// 该任务的截止时间按本地时区落在该日期（未完成任务）。
    pub is_due_on_date: bool,
    /// 任务未完成且 due_at 早于当前时刻。
    pub is_overdue: bool,
    /// 该任务在此日期实际完成（按 completed_at 本地日期归属）。
    pub is_completed_on_date: bool,
}

/// 单个自然日的任务摘要与统计。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarDaySummary {
    pub date: String,
    pub completed_count: u32,
    pub scheduled_count: u32,
    pub due_count: u32,
    pub overdue_count: u32,
    pub tasks: Vec<CalendarTaskItem>,
}

/// 日历范围查询结果。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarRangeResult {
    pub days: Vec<CalendarDaySummary>,
    /// 当前工作空间全部未完成逾期任务（不随可见范围裁剪）。
    pub overdue_tasks: Vec<CalendarTaskItem>,
    /// 起始日期之前仍未完成的计划任务（用于顺延提示）。
    pub past_unfinished: Vec<CalendarTaskItem>,
}
