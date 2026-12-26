use serde::{Deserialize, Serialize};

pub const REMINDER_PENDING: i64 = 0;
pub const REMINDER_FIRED: i64 = 1;
pub const REMINDER_CANCELLED: i64 = 2;

/// 待办提醒。第一版每个任务最多一个提醒。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub task_id: String,
    pub remind_at: i64,
    /// 0 待提醒 / 1 已触发 / 2 已取消
    pub status: i64,
    pub notified_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateReminderInput {
    pub workspace_id: String,
    pub task_id: String,
    pub remind_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReminderInput {
    pub workspace_id: String,
    pub id: String,
    pub remind_at: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelReminderInput {
    pub workspace_id: String,
    pub task_id: String,
}
