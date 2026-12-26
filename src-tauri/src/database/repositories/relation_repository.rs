use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::errors::AppResult;
use crate::models::task::{TaskRelation, TaskRelationView};

const RELATION_COLUMNS: &str = "id, source_task_id, target_task_id, relation_type, note, created_at";

fn map_relation(row: &Row<'_>) -> rusqlite::Result<TaskRelation> {
    Ok(TaskRelation {
        id: row.get(0)?,
        source_task_id: row.get(1)?,
        target_task_id: row.get(2)?,
        relation_type: row.get(3)?,
        note: row.get(4)?,
        created_at: row.get(5)?,
    })
}

pub fn insert(conn: &Connection, relation: &TaskRelation) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_relations (
            id, source_task_id, target_task_id, relation_type, note, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            relation.id,
            relation.source_task_id,
            relation.target_task_id,
            relation.relation_type,
            relation.note,
            relation.created_at,
        ],
    )?;
    Ok(())
}

pub fn find_existing(
    conn: &Connection,
    source_task_id: &str,
    target_task_id: &str,
    relation_type: &str,
) -> AppResult<Option<TaskRelation>> {
    let sql = format!(
        "SELECT {RELATION_COLUMNS} FROM task_relations
         WHERE source_task_id = ?1 AND target_task_id = ?2 AND relation_type = ?3"
    );
    let relation = conn
        .query_row(
            &sql,
            params![source_task_id, target_task_id, relation_type],
            map_relation,
        )
        .optional()?;
    Ok(relation)
}

/// 查询指向某个任务的替代关系（即哪些任务替代了它），包含替代任务标题与状态。
pub fn list_incoming_supersedes(
    conn: &Connection,
    target_task_id: &str,
) -> AppResult<Vec<(TaskRelation, String, i64)>> {
    let mut stmt = conn.prepare(
        "SELECT r.id, r.source_task_id, r.target_task_id, r.relation_type, r.note, r.created_at,
                t.title, t.status
         FROM task_relations r
         JOIN tasks t ON t.id = r.source_task_id
         WHERE r.target_task_id = ?1 AND r.relation_type = 'SUPERSEDES'
         ORDER BY r.created_at DESC",
    )?;
    let rows = stmt
        .query_map(params![target_task_id], |row| {
            let relation = map_relation(row)?;
            let title: String = row.get(6)?;
            let status: i64 = row.get(7)?;
            Ok((relation, title, status))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 从指定任务视角查询全部关系（衍生与替代），附带关联任务信息。
pub fn list_views_for_task(
    conn: &Connection,
    task_id: &str,
) -> AppResult<Vec<TaskRelationView>> {
    let mut stmt = conn.prepare(
        "SELECT r.id,
                r.relation_type,
                r.note,
                r.created_at,
                CASE WHEN r.source_task_id = ?1 THEN 'source' ELSE 'target' END AS role,
                t.id,
                t.title,
                t.status,
                t.status_reason,
                t.created_at,
                t.completed_at,
                t.deleted_at
         FROM task_relations r
         JOIN tasks t
           ON t.id = CASE WHEN r.source_task_id = ?1 THEN r.target_task_id ELSE r.source_task_id END
         WHERE r.source_task_id = ?1 OR r.target_task_id = ?1
         ORDER BY r.created_at DESC, r.rowid DESC",
    )?;
    let rows = stmt
        .query_map(params![task_id], |row| {
            Ok(TaskRelationView {
                id: row.get(0)?,
                relation_type: row.get(1)?,
                note: row.get(2)?,
                created_at: row.get(3)?,
                role: row.get(4)?,
                related_task_id: row.get(5)?,
                related_title: row.get(6)?,
                related_status: row.get(7)?,
                related_status_reason: row.get(8)?,
                related_created_at: row.get(9)?,
                related_completed_at: row.get(10)?,
                related_deleted_at: row.get(11)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
