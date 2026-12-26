use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::errors::AppResult;
use crate::models::note::TaskNote;

fn map_note(row: &Row<'_>) -> rusqlite::Result<TaskNote> {
    Ok(TaskNote {
        id: row.get(0)?,
        task_id: row.get(1)?,
        content: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
    })
}

const NOTE_COLUMNS: &str = "id, task_id, content, created_at, updated_at";

pub fn insert(conn: &Connection, note: &TaskNote) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_notes (id, task_id, content, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            note.id,
            note.task_id,
            note.content,
            note.created_at,
            note.updated_at
        ],
    )?;
    Ok(())
}

pub fn update(conn: &Connection, note: &TaskNote) -> AppResult<()> {
    conn.execute(
        "UPDATE task_notes SET content = ?2, updated_at = ?3 WHERE id = ?1",
        params![note.id, note.content, note.updated_at],
    )?;
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM task_notes WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn find_by_id(conn: &Connection, id: &str) -> AppResult<Option<TaskNote>> {
    let sql = format!("SELECT {NOTE_COLUMNS} FROM task_notes WHERE id = ?1");
    let note = conn.query_row(&sql, params![id], map_note).optional()?;
    Ok(note)
}

/// 按创建时间升序返回任务的说明记录。
pub fn list_by_task(conn: &Connection, task_id: &str) -> AppResult<Vec<TaskNote>> {
    let sql = format!(
        "SELECT {NOTE_COLUMNS} FROM task_notes WHERE task_id = ?1 ORDER BY created_at ASC, rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![task_id], map_note)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 查询任务全部说明内容，以空格拼接，用于全文搜索索引。
pub fn joined_contents(conn: &Connection, task_id: &str) -> AppResult<String> {
    let mut stmt =
        conn.prepare("SELECT content FROM task_notes WHERE task_id = ?1 ORDER BY created_at ASC, rowid ASC")?;
    let contents = stmt
        .query_map(params![task_id], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(contents.join(" "))
}
