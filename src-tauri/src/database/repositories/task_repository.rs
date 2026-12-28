use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::errors::AppResult;
use crate::models::task::{Task, TaskSummary};

const TASK_COLUMNS: &str = "id, title, description, status, priority, created_at, updated_at, \
                            due_at, completed_at, completion_note, template_id, deleted_at, \
                            scheduled_date, status_reason, status_changed_at, group_id, current_action";

fn map_task(row: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        status: row.get(3)?,
        priority: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        due_at: row.get(7)?,
        completed_at: row.get(8)?,
        completion_note: row.get(9)?,
        template_id: row.get(10)?,
        deleted_at: row.get(11)?,
        scheduled_date: row.get(12)?,
        status_reason: row.get(13)?,
        status_changed_at: row.get(14)?,
        group_id: row.get(15)?,
        current_action: row.get(16)?,
    })
}

pub fn insert(conn: &Connection, task: &Task) -> AppResult<()> {
    conn.execute(
        "INSERT INTO tasks (
            id, title, description, status, priority, created_at, updated_at,
            due_at, completed_at, completion_note, template_id, deleted_at, scheduled_date,
            status_reason, status_changed_at, group_id, current_action
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            task.id,
            task.title,
            task.description,
            task.status,
            task.priority,
            task.created_at,
            task.updated_at,
            task.due_at,
            task.completed_at,
            task.completion_note,
            task.template_id,
            task.deleted_at,
            task.scheduled_date,
            task.status_reason,
            task.status_changed_at,
            task.group_id,
            task.current_action,
        ],
    )?;
    Ok(())
}

/// 更新任务可变字段（包含软删除标记），不修改创建时间。
pub fn update(conn: &Connection, task: &Task) -> AppResult<()> {
    conn.execute(
        "UPDATE tasks SET
            title = ?2,
            description = ?3,
            status = ?4,
            priority = ?5,
            updated_at = ?6,
            due_at = ?7,
            completed_at = ?8,
            completion_note = ?9,
            template_id = ?10,
            deleted_at = ?11,
            scheduled_date = ?12,
            status_reason = ?13,
            status_changed_at = ?14,
            group_id = ?15,
            current_action = ?16
         WHERE id = ?1",
        params![
            task.id,
            task.title,
            task.description,
            task.status,
            task.priority,
            task.updated_at,
            task.due_at,
            task.completed_at,
            task.completion_note,
            task.template_id,
            task.deleted_at,
            task.scheduled_date,
            task.status_reason,
            task.status_changed_at,
            task.group_id,
            task.current_action,
        ],
    )?;
    Ok(())
}

/// 按 ID 查询任务（包含已软删除任务，由 Service 决定如何处理）。
pub fn find_by_id(conn: &Connection, id: &str) -> AppResult<Option<Task>> {
    let sql = format!("SELECT {TASK_COLUMNS} FROM tasks WHERE id = ?1");
    let task = conn.query_row(&sql, params![id], map_task).optional()?;
    Ok(task)
}

const SUMMARY_SELECT: &str = "
SELECT t.id, t.title, t.description, t.status, t.priority, t.created_at, t.updated_at,
       t.due_at, t.completed_at, t.completion_note,
       (SELECT COUNT(*) FROM task_steps s WHERE s.task_id = t.id) AS step_total,
       (SELECT COUNT(*) FROM task_steps s WHERE s.task_id = t.id AND s.is_completed = 1) AS step_completed,
       (SELECT COUNT(*) FROM task_notes n WHERE n.task_id = t.id) AS note_count,
       (SELECT r.remind_at FROM reminders r WHERE r.task_id = t.id AND r.status = 0 LIMIT 1) AS reminder_at,
       t.scheduled_date,
       t.status_reason,
       t.status_changed_at,
       t.group_id,
       t.current_action
FROM tasks t
";

fn map_summary(row: &Row<'_>) -> rusqlite::Result<TaskSummary> {
    Ok(TaskSummary {
        id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        status: row.get(3)?,
        priority: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        due_at: row.get(7)?,
        completed_at: row.get(8)?,
        completion_note: row.get(9)?,
        step_total: row.get(10)?,
        step_completed: row.get(11)?,
        note_count: row.get(12)?,
        reminder_at: row.get(13)?,
        scheduled_date: row.get(14)?,
        status_reason: row.get(15)?,
        status_changed_at: row.get(16)?,
        group_id: row.get(17)?,
        current_action: row.get(18)?,
    })
}

fn query_summaries(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> AppResult<Vec<TaskSummary>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt
        .query_map(params, map_summary)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 未完成任务列表排序：
/// 1. 有截止时间且已逾期（due_at 升序，逾期时间越早越靠前）
/// 2. 有截止时间未逾期（due_at 升序）
/// 3. 无截止时间（created_at 降序）
///
/// SQLite 中 `(t.due_at IS NULL)` 对非空值为 0、空值为 1，配合 `due_at ASC` 即可
/// 将逾期与未逾期合并为按时间升序（逾期必然早于当前时间），无截止时间排在最后。
pub fn list_pending(conn: &Connection) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.status = 0
         ORDER BY (t.due_at IS NULL) ASC, t.due_at ASC, t.created_at DESC"
    );
    query_summaries(conn, &sql, [])
}

/// 已完成任务列表，按完成时间降序。
pub fn list_completed(conn: &Connection) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.status = 1
         ORDER BY t.completed_at DESC, t.updated_at DESC"
    );
    query_summaries(conn, &sql, [])
}

/// 已终止任务列表（已取消 / 已搁置 / 已被替代），按状态变更时间降序。
pub fn list_terminated(conn: &Connection) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.status IN (2, 3, 4)
         ORDER BY COALESCE(t.status_changed_at, t.updated_at) DESC, t.updated_at DESC"
    );
    query_summaries(conn, &sql, [])
}

/// 某个事项下的全部未删除任务（所有状态），待办优先，其次按状态变更时间倒序。
pub fn list_by_group(conn: &Connection, group_id: &str) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.group_id = ?1
         ORDER BY (t.status = 0) DESC, COALESCE(t.status_changed_at, t.updated_at) DESC, t.created_at DESC"
    );
    query_summaries(conn, &sql, params![group_id])
}

/// 计划日期落在 `[start_date, end_date]` 内的未完成、未删除任务。
pub fn list_pending_scheduled_between(
    conn: &Connection,
    start_date: &str,
    end_date: &str,
) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.status = 0
           AND t.scheduled_date IS NOT NULL
           AND t.scheduled_date >= ?1 AND t.scheduled_date <= ?2
         ORDER BY t.scheduled_date ASC, (t.due_at IS NULL) ASC, t.due_at ASC, t.created_at DESC"
    );
    query_summaries(conn, &sql, params![start_date, end_date])
}

/// 截止时间落在 UTC 毫秒区间 `[start_ms, end_ms)` 内的未完成、未删除任务。
pub fn list_pending_due_between(
    conn: &Connection,
    start_ms: i64,
    end_ms: i64,
) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.status = 0
           AND t.due_at IS NOT NULL
           AND t.due_at >= ?1 AND t.due_at < ?2
         ORDER BY t.due_at ASC, t.created_at DESC"
    );
    query_summaries(conn, &sql, params![start_ms, end_ms])
}

/// 完成时间落在 UTC 毫秒区间 `[start_ms, end_ms)` 内的已完成、未删除任务。
pub fn list_completed_between(
    conn: &Connection,
    start_ms: i64,
    end_ms: i64,
) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.status = 1
           AND t.completed_at IS NOT NULL
           AND t.completed_at >= ?1 AND t.completed_at < ?2
         ORDER BY t.completed_at DESC, t.updated_at DESC"
    );
    query_summaries(conn, &sql, params![start_ms, end_ms])
}

/// 计划日期早于 `before_date` 且仍未完成、未删除的任务（过去未完成计划）。
pub fn list_pending_scheduled_before(
    conn: &Connection,
    before_date: &str,
) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.status = 0
           AND t.scheduled_date IS NOT NULL
           AND t.scheduled_date < ?1
         ORDER BY t.scheduled_date ASC, (t.due_at IS NULL) ASC, t.due_at ASC, t.created_at DESC"
    );
    query_summaries(conn, &sql, params![before_date])
}

/// 全部未完成、未删除且 `due_at < now_ms` 的逾期任务。
pub fn list_overdue(conn: &Connection, now_ms: i64) -> AppResult<Vec<TaskSummary>> {
    let sql = format!(
        "{SUMMARY_SELECT}
         WHERE t.deleted_at IS NULL AND t.status = 0
           AND t.due_at IS NOT NULL
           AND t.due_at < ?1
         ORDER BY t.due_at ASC, t.created_at DESC"
    );
    query_summaries(conn, &sql, params![now_ms])
}
