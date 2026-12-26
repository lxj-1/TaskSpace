use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::errors::AppResult;
use crate::models::step::TaskStep;

const STEP_COLUMNS: &str = "id, task_id, title, sort_order, is_completed, completed_at";

fn map_step(row: &Row<'_>) -> rusqlite::Result<TaskStep> {
    let is_completed: i64 = row.get(4)?;
    Ok(TaskStep {
        id: row.get(0)?,
        task_id: row.get(1)?,
        title: row.get(2)?,
        sort_order: row.get(3)?,
        is_completed: is_completed != 0,
        completed_at: row.get(5)?,
    })
}

pub fn insert(conn: &Connection, step: &TaskStep) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_steps (id, task_id, title, sort_order, is_completed, completed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            step.id,
            step.task_id,
            step.title,
            step.sort_order,
            if step.is_completed { 1 } else { 0 },
            step.completed_at
        ],
    )?;
    Ok(())
}

pub fn update(conn: &Connection, step: &TaskStep) -> AppResult<()> {
    conn.execute(
        "UPDATE task_steps SET title = ?2, sort_order = ?3, is_completed = ?4, completed_at = ?5
         WHERE id = ?1",
        params![
            step.id,
            step.title,
            step.sort_order,
            if step.is_completed { 1 } else { 0 },
            step.completed_at
        ],
    )?;
    Ok(())
}

pub fn update_sort_order(conn: &Connection, id: &str, sort_order: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE task_steps SET sort_order = ?2 WHERE id = ?1",
        params![id, sort_order],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM task_steps WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn find_by_id(conn: &Connection, id: &str) -> AppResult<Option<TaskStep>> {
    let sql = format!("SELECT {STEP_COLUMNS} FROM task_steps WHERE id = ?1");
    let step = conn.query_row(&sql, params![id], map_step).optional()?;
    Ok(step)
}

pub fn list_by_task(conn: &Connection, task_id: &str) -> AppResult<Vec<TaskStep>> {
    let sql = format!(
        "SELECT {STEP_COLUMNS} FROM task_steps WHERE task_id = ?1 ORDER BY sort_order ASC, rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![task_id], map_step)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn max_sort_order(conn: &Connection, task_id: &str) -> AppResult<i64> {
    let value: Option<i64> = conn.query_row(
        "SELECT MAX(sort_order) FROM task_steps WHERE task_id = ?1",
        params![task_id],
        |row| row.get(0),
    )?;
    Ok(value.unwrap_or(-1))
}

/// 查询任务全部步骤标题，以空格拼接，用于全文搜索索引。
pub fn joined_titles(conn: &Connection, task_id: &str) -> AppResult<String> {
    let mut stmt = conn.prepare(
        "SELECT title FROM task_steps WHERE task_id = ?1 ORDER BY sort_order ASC, rowid ASC",
    )?;
    let titles = stmt
        .query_map(params![task_id], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(titles.join(" "))
}
