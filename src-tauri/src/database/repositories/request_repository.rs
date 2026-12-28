use rusqlite::{params, Connection, OptionalExtension};

use crate::errors::AppResult;

/// 查询幂等键对应的已创建任务 ID（仅关联任务创建流程使用）。
pub fn find_task_id(conn: &Connection, request_key: &str) -> AppResult<Option<String>> {
    let task_id = conn
        .query_row(
            "SELECT task_id FROM related_task_requests WHERE request_key = ?1",
            params![request_key],
            |row| row.get(0),
        )
        .optional()?;
    Ok(task_id)
}

/// 记录幂等键与创建出的任务 ID；必须与任务创建处于同一事务。
pub fn insert(conn: &Connection, request_key: &str, task_id: &str, created_at: i64) -> AppResult<()> {
    conn.execute(
        "INSERT INTO related_task_requests (request_key, task_id, created_at)
         VALUES (?1, ?2, ?3)",
        params![request_key, task_id, created_at],
    )?;
    Ok(())
}
