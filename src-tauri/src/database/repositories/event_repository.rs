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
