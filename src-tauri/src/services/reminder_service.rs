use std::sync::Arc;

use serde_json::json;

use crate::database::repositories::{event_repository, reminder_repository};
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::reminder::{Reminder, REMINDER_FIRED, REMINDER_PENDING};
use crate::models::task::{STATUS_COMPLETED, STATUS_TODO};
use crate::services::task_service::find_active_task;
use crate::utils::{new_id, now_ms};

/// 只有待办中的任务可以创建或修改提醒；已完成沿用既有错误码，
/// 已取消 / 已搁置 / 已被替代统一提示需先恢复为待办。
fn ensure_remindable(task: &crate::models::task::Task) -> AppResult<()> {
    match task.status {
        STATUS_TODO => Ok(()),
        STATUS_COMPLETED => Err(AppError::TaskAlreadyCompleted),
        _ => Err(AppError::InvalidInput(
            "已取消、已搁置或已被替代的任务不能设置提醒，请先恢复为待办".into(),
        )),
    }
}

fn validate_remind_at(remind_at: i64, now: i64) -> AppResult<()> {
    if remind_at <= now {
        return Err(AppError::ReminderInvalidTime(
            "提醒时间必须晚于当前时间".into(),
        ));
    }
    Ok(())
}

pub struct ReminderService {
    db: Arc<WorkspaceDb>,
}

impl ReminderService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    /// 为任务创建提醒。每个任务最多一个提醒：
    /// 已有待提醒时返回错误；已有已触发/已取消记录时复用该记录重新激活。
    pub fn create_reminder(&self, task_id: &str, remind_at: i64) -> AppResult<Reminder> {
        self.db.with_tx(|tx| {
            let task = find_active_task(tx, task_id)?;
            ensure_remindable(&task)?;
            let now = now_ms();
            validate_remind_at(remind_at, now)?;

            let reminder = match reminder_repository::find_by_task(tx, task_id)? {
                Some(existing) if existing.status == REMINDER_PENDING => {
                    return Err(AppError::InvalidInput(
                        "该任务已设置提醒，请修改现有提醒".into(),
                    ));
                }
                Some(mut existing) => {
                    existing.remind_at = remind_at;
                    existing.status = REMINDER_PENDING;
                    existing.notified_at = None;
                    existing.updated_at = now;
                    reminder_repository::reset(tx, &existing)?;
                    existing
                }
                None => {
                    let reminder = Reminder {
                        id: new_id(),
                        task_id: task_id.to_string(),
                        remind_at,
                        status: REMINDER_PENDING,
                        notified_at: None,
                        created_at: now,
                        updated_at: now,
                    };
                    reminder_repository::insert(tx, &reminder)?;
                    reminder
                }
            };

            event_repository::insert(
                tx,
                &task.id,
                "REMINDER_CREATED",
                &json!({ "reminder_id": reminder.id, "remind_at": reminder.remind_at }),
                now,
            )?;
            Ok(reminder)
        })
    }

    /// 修改提醒时间并重置为待提醒状态。
    pub fn update_reminder(&self, id: &str, remind_at: i64) -> AppResult<Reminder> {
        self.db.with_tx(|tx| {
            let mut reminder =
                reminder_repository::find_by_id(tx, id)?.ok_or(AppError::ReminderNotFound)?;
            let task = find_active_task(tx, &reminder.task_id)?;
            ensure_remindable(&task)?;
            let now = now_ms();
            validate_remind_at(remind_at, now)?;
            let old_remind_at = reminder.remind_at;
            reminder.remind_at = remind_at;
            reminder.status = REMINDER_PENDING;
            reminder.notified_at = None;
            reminder.updated_at = now;
            reminder_repository::reset(tx, &reminder)?;
            event_repository::insert(
                tx,
                &task.id,
                "REMINDER_UPDATED",
                &json!({
                    "reminder_id": reminder.id,
                    "old_remind_at": old_remind_at,
                    "new_remind_at": remind_at,
                }),
                now,
            )?;
            Ok(reminder)
        })
    }

    /// 取消任务当前待触发的提醒。没有待触发提醒时视为成功且不写事件。
    pub fn cancel_reminder(&self, task_id: &str) -> AppResult<()> {
        self.db.with_tx(|tx| {
            let task = find_active_task(tx, task_id)?;
            let reminder = reminder_repository::find_by_task(tx, &task.id)?
                .ok_or(AppError::ReminderNotFound)?;
            if reminder.status != REMINDER_PENDING {
                return Ok(());
            }
            let now = now_ms();
            reminder_repository::cancel_pending_by_id(tx, &reminder.id, now)?;
            event_repository::insert(
                tx,
                &task.id,
                "REMINDER_CANCELLED",
                &json!({
                    "reminder_id": reminder.id,
                    "remind_at": reminder.remind_at,
                    "reason": "user_cancelled",
                }),
                now,
            )?;
            Ok(())
        })
    }

    /// 查询已到期的待提醒（不改变状态）。
    pub fn get_due_reminders(&self, now: i64) -> AppResult<Vec<Reminder>> {
        self.db.with_conn(|conn| {
            let rows = reminder_repository::list_due(conn, now)?;
            Ok(rows.into_iter().map(|(reminder, _)| reminder).collect())
        })
    }

    /// 认领所有到期提醒：原子地将状态从待提醒置为已触发并写入 notified_at。
    /// 返回本次成功认领的提醒及其所属任务标题；重复调用不会重复返回同一条提醒。
    pub fn claim_due_reminders(&self, now: i64) -> AppResult<Vec<(Reminder, String)>> {
        self.db.with_tx(|conn| {
            let due = reminder_repository::list_due(conn, now)?;
            let mut claimed = Vec::new();
            for (mut reminder, title) in due {
                if reminder_repository::claim(conn, &reminder.id, now)? {
                    reminder.status = REMINDER_FIRED;
                    reminder.notified_at = Some(now);
                    reminder.updated_at = now;
                    claimed.push((reminder, title));
                }
            }
            Ok(claimed)
        })
    }

    /// 将指定提醒标记为已触发（防重复：仅当仍为待提醒时生效）。
    pub fn mark_notified(&self, id: &str) -> AppResult<()> {
        self.db.with_tx(|tx| {
            let mut reminder =
                reminder_repository::find_by_id(tx, id)?.ok_or(AppError::ReminderNotFound)?;
            if reminder.status != REMINDER_PENDING {
                return Ok(());
            }
            let now = now_ms();
            reminder.status = REMINDER_FIRED;
            reminder.notified_at = Some(now);
            reminder.updated_at = now;
            reminder_repository::reset(tx, &reminder)?;
            Ok(())
        })
    }

    pub fn cancel_pending_for_task_in_tx(
        conn: &rusqlite::Connection,
        task_id: &str,
        now: i64,
    ) -> AppResult<bool> {
        reminder_repository::cancel_pending_for_task(conn, task_id, now)
    }
}
