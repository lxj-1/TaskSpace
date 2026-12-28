use rusqlite::{params, Connection};

use crate::errors::AppResult;
use crate::models::task::TaskEvent;
use crate::utils::new_id;

/// 写入一条任务事件。必须在业务修改所在事务中调用。
pub fn insert(
    conn: &Connection,
    task_id: &str,
    event_type: &str,
    payload: &serde_json::Value,
    created_at: i64,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_events (id, task_id, event_type, payload, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            new_id(),
            task_id,
            event_type,
            serde_json::to_string(payload)?,
            created_at
        ],
    )?;
    Ok(())
}

pub fn list_by_task(conn: &Connection, task_id: &str) -> AppResult<Vec<TaskEvent>> {
    let mut stmt = conn.prepare(
        "SELECT id, task_id, event_type, payload, created_at
         FROM task_events WHERE task_id = ?1
         ORDER BY created_at ASC, rowid ASC",
    )?;
    let rows = stmt
        .query_map(params![task_id], |row| {
            let payload: String = row.get(3)?;
            Ok(TaskEvent {
                id: row.get(0)?,
                task_id: row.get(1)?,
                event_type: row.get(2)?,
                payload: serde_json::from_str(&payload).unwrap_or(serde_json::Value::Null),
                created_at: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 查询某个事项下全部未删除任务的事件（附带任务标题），按时间升序。
/// 供事项时间线合并展示，只读取真实发生的事件，不修改原始数据。
pub fn list_by_group_tasks(
    conn: &Connection,
    group_id: &str,
) -> AppResult<Vec<(TaskEvent, String)>> {
    let mut stmt = conn.prepare(
        "SELECT e.id, e.task_id, e.event_type, e.payload, e.created_at, t.title
         FROM task_events e
         JOIN tasks t ON t.id = e.task_id
         WHERE t.group_id = ?1 AND t.deleted_at IS NULL
         ORDER BY e.created_at ASC, e.rowid ASC",
    )?;
    let rows = stmt
        .query_map(params![group_id], |row| {
            let payload: String = row.get(3)?;
            let event = TaskEvent {
                id: row.get(0)?,
                task_id: row.get(1)?,
                event_type: row.get(2)?,
                payload: serde_json::from_str(&payload).unwrap_or(serde_json::Value::Null),
                created_at: row.get(4)?,
            };
            Ok((event, row.get::<_, String>(5)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
