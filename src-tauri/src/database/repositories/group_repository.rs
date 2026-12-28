use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::errors::AppResult;
use crate::models::group::{
    GroupRelationEdge, TaskGroup, TaskGroupEvent, TaskGroupSummary,
};

const GROUP_COLUMNS: &str = "id, name, is_unnamed, description, created_at, updated_at, deleted_at";

fn map_group(row: &Row<'_>) -> rusqlite::Result<TaskGroup> {
    Ok(TaskGroup {
        id: row.get(0)?,
        name: row.get(1)?,
        is_unnamed: row.get(2)?,
        description: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
        deleted_at: row.get(6)?,
    })
}

pub fn insert(conn: &Connection, group: &TaskGroup) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_groups (id, name, is_unnamed, description, created_at, updated_at, deleted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            group.id,
            group.name,
            group.is_unnamed as i64,
            group.description,
            group.created_at,
            group.updated_at,
            group.deleted_at,
        ],
    )?;
    Ok(())
}

pub fn update(conn: &Connection, group: &TaskGroup) -> AppResult<()> {
    conn.execute(
        "UPDATE task_groups
         SET name = ?2, is_unnamed = ?3, description = ?4, updated_at = ?5, deleted_at = ?6
         WHERE id = ?1",
        params![
            group.id,
            group.name,
            group.is_unnamed as i64,
            group.description,
            group.updated_at,
            group.deleted_at,
        ],
    )?;
    Ok(())
}

pub fn find_by_id(conn: &Connection, id: &str) -> AppResult<Option<TaskGroup>> {
    let sql = format!("SELECT {GROUP_COLUMNS} FROM task_groups WHERE id = ?1");
    let group = conn.query_row(&sql, params![id], map_group).optional()?;
    Ok(group)
}

const SUMMARY_SELECT: &str = "
SELECT g.id, g.name, g.is_unnamed, g.description, g.created_at, g.updated_at,
       (SELECT COUNT(*) FROM tasks t
         WHERE t.group_id = g.id AND t.deleted_at IS NULL) AS task_total,
       (SELECT COUNT(*) FROM tasks t
         WHERE t.group_id = g.id AND t.deleted_at IS NULL AND t.status = 0) AS task_pending,
       (SELECT COUNT(*) FROM tasks t
         WHERE t.group_id = g.id AND t.deleted_at IS NULL AND t.status = 1) AS task_completed,
       MAX(
           g.updated_at,
           COALESCE((
               SELECT MAX(t.updated_at) FROM tasks t
                WHERE t.group_id = g.id AND t.deleted_at IS NULL
           ), 0),
           COALESCE((
               SELECT MAX(e.created_at) FROM task_events e
                 JOIN tasks t ON t.id = e.task_id
                WHERE t.group_id = g.id AND t.deleted_at IS NULL
           ), 0)
       ) AS last_activity_at
FROM task_groups g
";

fn map_summary(row: &Row<'_>) -> rusqlite::Result<TaskGroupSummary> {
    Ok(TaskGroupSummary {
        id: row.get(0)?,
        name: row.get(1)?,
        is_unnamed: row.get(2)?,
        description: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
        task_total: row.get(6)?,
        task_pending: row.get(7)?,
        task_completed: row.get(8)?,
        last_activity_at: row.get(9)?,
    })
}

/// 全部未删除事项，按最近活动时间倒序。
pub fn list_summaries(conn: &Connection) -> AppResult<Vec<TaskGroupSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE g.deleted_at IS NULL
         ORDER BY last_activity_at DESC, g.created_at DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map([], map_summary)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn summary_by_id(conn: &Connection, id: &str) -> AppResult<Option<TaskGroupSummary>> {
    let sql = format!("{SUMMARY_SELECT} WHERE g.id = ?1 AND g.deleted_at IS NULL");
    let summary = conn.query_row(&sql, params![id], map_summary).optional()?;
    Ok(summary)
}

const EDGE_SELECT: &str = "
SELECT r.id, r.source_task_id, ts.title, ts.status,
       r.target_task_id, tt.title, tt.status,
       r.relation_type, r.note, r.created_at
FROM task_relations r
JOIN tasks ts ON ts.id = r.source_task_id
JOIN tasks tt ON tt.id = r.target_task_id
";

fn map_edge(row: &Row<'_>) -> rusqlite::Result<GroupRelationEdge> {
    Ok(GroupRelationEdge {
        id: row.get(0)?,
        source_task_id: row.get(1)?,
        source_title: row.get(2)?,
        source_status: row.get(3)?,
        target_task_id: row.get(4)?,
        target_title: row.get(5)?,
        target_status: row.get(6)?,
        relation_type: row.get(7)?,
        note: row.get(8)?,
        created_at: row.get(9)?,
    })
}

/// 两个端点都属于当前事项且都未删除的关系。
pub fn list_internal_relations(
    conn: &Connection,
    group_id: &str,
) -> AppResult<Vec<GroupRelationEdge>> {
    let sql = format!(
        "{EDGE_SELECT}
         WHERE ts.group_id = ?1 AND tt.group_id = ?1
           AND ts.deleted_at IS NULL AND tt.deleted_at IS NULL
         ORDER BY r.created_at ASC, r.rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![group_id], map_edge)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 只有一个端点属于当前事项的关系（跨事项提示），不改变归属。
pub fn list_external_relations(
    conn: &Connection,
    group_id: &str,
) -> AppResult<Vec<GroupRelationEdge>> {
    let sql = format!(
        "{EDGE_SELECT}
         WHERE ((ts.group_id = ?1 AND (tt.group_id IS NULL OR tt.group_id <> ?1))
             OR (tt.group_id = ?1 AND (ts.group_id IS NULL OR ts.group_id <> ?1)))
           AND ts.deleted_at IS NULL AND tt.deleted_at IS NULL
         ORDER BY r.created_at ASC, r.rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![group_id], map_edge)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

// ---------------------------------------------------------------------------
// 事项事件
// ---------------------------------------------------------------------------

pub fn insert_event(
    conn: &Connection,
    group_id: &str,
    event_type: &str,
    payload: &serde_json::Value,
    created_at: i64,
) -> AppResult<()> {
    conn.execute(
        "INSERT INTO task_group_events (id, group_id, event_type, payload, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            crate::utils::new_id(),
            group_id,
            event_type,
            serde_json::to_string(payload)?,
            created_at,
        ],
    )?;
    Ok(())
}

pub fn list_events(conn: &Connection, group_id: &str) -> AppResult<Vec<TaskGroupEvent>> {
    let mut stmt = conn.prepare(
        "SELECT id, group_id, event_type, payload, created_at
         FROM task_group_events WHERE group_id = ?1
         ORDER BY created_at ASC, rowid ASC",
    )?;
    let rows = stmt
        .query_map(params![group_id], |row| {
            let payload: String = row.get(3)?;
            Ok(TaskGroupEvent {
                id: row.get(0)?,
                group_id: row.get(1)?,
                event_type: row.get(2)?,
                payload: serde_json::from_str(&payload).unwrap_or(serde_json::Value::Null),
                created_at: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
