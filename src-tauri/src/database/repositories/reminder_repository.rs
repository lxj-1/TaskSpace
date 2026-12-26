use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::errors::AppResult;
use crate::models::reminder::Reminder;

const REMINDER_COLUMNS: &str =
    "id, task_id, remind_at, status, notified_at, created_at, updated_at";

fn map_reminder(row: &Row<'_>) -> rusqlite::Result<Reminder> {
    Ok(Reminder {
        id: row.get(0)?,
        task_id: row.get(1)?,
        remind_at: row.get(2)?,
        status: row.get(3)?,
        notified_at: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

pub fn insert(conn: &Connection, reminder: &Reminder) -> AppResult<()> {
    conn.execute(
        "INSERT INTO reminders (id, task_id, remind_at, status, notified_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            reminder.id,
            reminder.task_id,
            reminder.remind_at,
            reminder.status,
            reminder.notified_at,
            reminder.created_at,
            reminder.updated_at
        ],
    )?;
    Ok(())
}

/// 更新提醒时间并重置为待提醒状态（同时清空触发时间）。
pub fn reset(conn: &Connection, reminder: &Reminder) -> AppResult<()> {
    conn.execute(
        "UPDATE reminders SET remind_at = ?2, status = ?3, notified_at = ?4, updated_at = ?5
         WHERE id = ?1",
        params![
            reminder.id,
            reminder.remind_at,
            reminder.status,
            reminder.notified_at,
            reminder.updated_at
        ],
    )?;
    Ok(())
}

pub fn find_by_id(conn: &Connection, id: &str) -> AppResult<Option<Reminder>> {
    let sql = format!("SELECT {REMINDER_COLUMNS} FROM reminders WHERE id = ?1");
    let reminder = conn.query_row(&sql, params![id], map_reminder).optional()?;
    Ok(reminder)
}

pub fn find_by_task(conn: &Connection, task_id: &str) -> AppResult<Option<Reminder>> {
    let sql = format!("SELECT {REMINDER_COLUMNS} FROM reminders WHERE task_id = ?1");
    let reminder = conn.query_row(&sql, params![task_id], map_reminder).optional()?;
    Ok(reminder)
}

/// 将某个任务的待触发提醒标记为已取消。返回是否实际发生了取消。
pub fn cancel_pending_for_task(conn: &Connection, task_id: &str, now: i64) -> AppResult<bool> {
    let changed = conn.execute(
        "UPDATE reminders SET status = 2, updated_at = ?2 WHERE task_id = ?1 AND status = 0",
        params![task_id, now],
    )?;
    Ok(changed > 0)
}

/// 取消指定提醒（仅当处于待提醒状态）。
pub fn cancel_pending_by_id(conn: &Connection, id: &str, now: i64) -> AppResult<bool> {
    let changed = conn.execute(
        "UPDATE reminders SET status = 2, updated_at = ?2 WHERE id = ?1 AND status = 0",
        params![id, now],
    )?;
    Ok(changed > 0)
}

/// 原子认领一条到期待提醒：只有状态仍为待提醒时才会更新成功，防止重复通知。
pub fn claim(conn: &Connection, id: &str, now: i64) -> AppResult<bool> {
    let changed = conn.execute(
        "UPDATE reminders SET status = 1, notified_at = ?2, updated_at = ?2
         WHERE id = ?1 AND status = 0 AND remind_at <= ?2",
        params![id, now],
    )?;
    Ok(changed == 1)
}

/// 查询所有到期的待提醒（含所属任务标题），按提醒时间升序。
pub fn list_due(conn: &Connection, now: i64) -> AppResult<Vec<(Reminder, String)>> {
    let sql = format!(
        "SELECT r.id, r.task_id, r.remind_at, r.status, r.notified_at, r.created_at, r.updated_at, t.title
         FROM reminders r
         JOIN tasks t ON t.id = r.task_id
         WHERE r.status = 0 AND r.remind_at <= ?1 AND t.deleted_at IS NULL AND t.status = 0
         ORDER BY r.remind_at ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![now], |row| {
            let reminder = map_reminder(row)?;
            let title: String = row.get(7)?;
            Ok((reminder, title))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
