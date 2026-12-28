use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::errors::AppResult;
use crate::models::attachment::Attachment;

const ATTACHMENT_COLUMNS: &str =
    "id, note_id, original_name, stored_name, relative_path, mime_type, file_size, sha256, created_at";

fn map_attachment(row: &Row<'_>) -> rusqlite::Result<Attachment> {
    Ok(Attachment {
        id: row.get(0)?,
        note_id: row.get(1)?,
        original_name: row.get(2)?,
        stored_name: row.get(3)?,
        relative_path: row.get(4)?,
        mime_type: row.get(5)?,
        file_size: row.get(6)?,
        sha256: row.get(7)?,
        created_at: row.get(8)?,
        // 是否真实存在由 Service 层实时检测后覆盖。
        file_exists: true,
    })
}

pub fn insert(conn: &Connection, attachment: &Attachment) -> AppResult<()> {
    conn.execute(
        "INSERT INTO attachments (
            id, note_id, original_name, stored_name, relative_path,
            mime_type, file_size, sha256, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            attachment.id,
            attachment.note_id,
            attachment.original_name,
            attachment.stored_name,
            attachment.relative_path,
            attachment.mime_type,
            attachment.file_size,
            attachment.sha256,
            attachment.created_at,
        ],
    )?;
    Ok(())
}

pub fn find_by_id(conn: &Connection, id: &str) -> AppResult<Option<Attachment>> {
    let sql = format!("SELECT {ATTACHMENT_COLUMNS} FROM attachments WHERE id = ?1");
    let row = conn
        .query_row(&sql, params![id], map_attachment)
        .optional()?;
    Ok(row)
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM attachments WHERE id = ?1", params![id])?;
    Ok(())
}

/// 某条过程记录下的附件，按创建时间升序。
pub fn list_by_note(conn: &Connection, note_id: &str) -> AppResult<Vec<Attachment>> {
    let sql = format!(
        "SELECT {ATTACHMENT_COLUMNS} FROM attachments
         WHERE note_id = ?1 ORDER BY created_at ASC, rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![note_id], map_attachment)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 某个任务全部过程记录下的附件，按创建时间升序。
pub fn list_by_task(conn: &Connection, task_id: &str) -> AppResult<Vec<Attachment>> {
    let sql = format!(
        "SELECT a.id, a.note_id, a.original_name, a.stored_name, a.relative_path,
                a.mime_type, a.file_size, a.sha256, a.created_at
         FROM attachments a
         JOIN task_notes n ON n.id = a.note_id
         WHERE n.task_id = ?1
         ORDER BY a.created_at ASC, a.rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![task_id], map_attachment)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 全部附件元数据（完整性检查 / 备份校验使用）。
pub fn list_all(conn: &Connection) -> AppResult<Vec<Attachment>> {
    let sql = format!(
        "SELECT {ATTACHMENT_COLUMNS} FROM attachments ORDER BY created_at ASC, rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map([], map_attachment)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

// ---------------------------------------------------------------------------
// 待清理物理文件队列
// ---------------------------------------------------------------------------

pub fn enqueue_cleanup(conn: &Connection, relative_path: &str, created_at: i64) -> AppResult<()> {
    conn.execute(
        "INSERT INTO attachment_cleanup (id, relative_path, created_at) VALUES (?1, ?2, ?3)",
        params![crate::utils::new_id(), relative_path, created_at],
    )?;
    Ok(())
}

pub fn list_cleanup(conn: &Connection) -> AppResult<Vec<(String, String)>> {
    let mut stmt = conn.prepare(
        "SELECT id, relative_path FROM attachment_cleanup ORDER BY created_at ASC, rowid ASC",
    )?;
    let rows = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn remove_cleanup(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM attachment_cleanup WHERE id = ?1", params![id])?;
    Ok(())
}
