use std::sync::Arc;

use rusqlite::{Connection, Transaction};
use serde_json::{json, Value};

use crate::database::repositories::{event_repository, group_repository, task_repository};
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::group::{
    CreateTaskGroupInput, TaskGroup, TaskGroupDetail, TaskGroupSummary, TimelineEntry,
    UpdateTaskGroupInput,
};
use crate::models::task::TaskSummary;
use crate::utils::{new_id, now_ms, optional_text, require_text};

pub const MAX_GROUP_NAME: usize = 100;
pub const MAX_GROUP_DESCRIPTION: usize = 5_000;

/// 读取未删除的事项；不存在或已删除时返回 `GROUP_NOT_FOUND`。
pub(crate) fn find_active_group(conn: &Connection, id: &str) -> AppResult<TaskGroup> {
    group_repository::find_by_id(conn, id)?
        .filter(|g| g.deleted_at.is_none())
        .ok_or(AppError::TaskGroupNotFound)
}

/// 在调用方事务中自动创建一个未命名事项（V1.3.1）。
///
/// 未命名事项持久化为 `name = ''` 且 `is_unnamed = 1`，占位文案不落库。
/// 同时写入 `GROUP_CREATED` 事项事件，payload 带 `operation_id` 便于与同一操作的任务事件关联排查。
pub(crate) fn create_unnamed_group_in_tx(
    tx: &Transaction<'_>,
    operation_id: &str,
    source_task_id: Option<&str>,
    now: i64,
) -> AppResult<TaskGroup> {
    let group = TaskGroup {
        id: new_id(),
        name: String::new(),
        is_unnamed: true,
        description: String::new(),
        created_at: now,
        updated_at: now,
        deleted_at: None,
    };
    group_repository::insert(tx, &group)?;
    group_repository::insert_event(
        tx,
        &group.id,
        "GROUP_CREATED",
        &json!({
            "name": group.name,
            "description": group.description,
            "is_unnamed": true,
            "auto_created": true,
            "reason": "related_task_created",
            "source_task_id": source_task_id,
            "operation_id": operation_id,
        }),
        now,
    )?;
    Ok(group)
}

pub struct GroupService {
    db: Arc<WorkspaceDb>,
}

impl GroupService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    pub fn create_group(&self, input: CreateTaskGroupInput) -> AppResult<TaskGroupSummary> {
        let name = require_text(&input.name, "事项名称", MAX_GROUP_NAME)?;
        let description = optional_text(
            input.description.as_deref().unwrap_or(""),
            "事项描述",
            MAX_GROUP_DESCRIPTION,
        )?;
        self.db.with_tx(|tx| {
            let now = now_ms();
            let group = TaskGroup {
                id: new_id(),
                name,
                is_unnamed: false,
                description,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };
            group_repository::insert(tx, &group)?;
            group_repository::insert_event(
                tx,
                &group.id,
                "GROUP_CREATED",
                &json!({
                    "name": group.name,
                    "description": group.description,
                    "is_unnamed": false,
                }),
                now,
            )?;
            group_repository::summary_by_id(tx, &group.id)?.ok_or_else(|| {
                AppError::Internal("事项创建后无法读取摘要".into())
            })
        })
    }

    /// 编辑事项名称与描述。可选字段未提供时不修改。
    ///
    /// V1.3.1：未命名事项（`is_unnamed = true`）设置非空名称后转为已命名（同一事项 ID 不变）；
    /// 对已命名事项提交空 / 全空白名称仍视为无效输入；对未命名事项提交空 / 全空白名称则保持未命名。
    pub fn update_group(&self, input: UpdateTaskGroupInput) -> AppResult<TaskGroupSummary> {
        let new_description = match &input.description {
            Some(description) => Some(optional_text(
                description,
                "事项描述",
                MAX_GROUP_DESCRIPTION,
            )?),
            None => None,
        };
        self.db.with_tx(|tx| {
            let mut group = find_active_group(tx, &input.id)?;
            let now = now_ms();
            let mut changed: Vec<&'static str> = Vec::new();
            let mut name_change: Option<(String, String)> = None;
            let mut named_from_unnamed = false;
            let mut description_change: Option<(String, String)> = None;

            if let Some(name_input) = &input.name {
                let trimmed = name_input.trim();
                if trimmed.is_empty() {
                    // 已命名事项不允许改为空名称；未命名事项保持未命名（描述仍可修改）。
                    if !group.is_unnamed {
                        return Err(AppError::InvalidInput("事项名称不能为空".into()));
                    }
                } else {
                    let name = require_text(trimmed, "事项名称", MAX_GROUP_NAME)?;
                    if group.is_unnamed {
                        // 未命名事项命名：old name 为空字符串，清空未命名标记。
                        group.name = name.clone();
                        group.is_unnamed = false;
                        named_from_unnamed = true;
                        name_change = Some((String::new(), name));
                        changed.push("name");
                    } else if name != group.name {
                        let old = std::mem::replace(&mut group.name, name.clone());
                        name_change = Some((old, name));
                        changed.push("name");
                    }
                }
            }
            if let Some(description) = new_description {
                if description != group.description {
                    let old = std::mem::replace(&mut group.description, description.clone());
                    description_change = Some((old, description));
                    changed.push("description");
                }
            }
            if changed.is_empty() {
                return group_repository::summary_by_id(tx, &group.id)?.ok_or_else(|| {
                    AppError::Internal("事项摘要读取失败".into())
                });
            }
            group.updated_at = now;
            group_repository::update(tx, &group)?;
            let mut payload = json!({ "changed": changed });
            if let Some((old_name, new_name)) = &name_change {
                payload["old_name"] = json!(old_name);
                payload["new_name"] = json!(new_name);
                if named_from_unnamed {
                    payload["was_unnamed"] = json!(true);
                }
            }
            if let Some((old_desc, new_desc)) = &description_change {
                payload["old_description"] = json!(old_desc);
                payload["new_description"] = json!(new_desc);
            }
            group_repository::insert_event(tx, &group.id, "GROUP_UPDATED", &payload, now)?;
            group_repository::summary_by_id(tx, &group.id)?.ok_or_else(|| {
                AppError::Internal("事项摘要读取失败".into())
            })
        })
    }

    /// 删除事项（保护性策略）：不删除任务、不删除任务关系；
    /// 事务内将成员任务变为未归类并写入 `TASK_GROUP_CHANGED` 事件，事项本身软删除。
    pub fn delete_group(&self, id: &str) -> AppResult<()> {
        self.db.with_tx(|tx| {
            let mut group = find_active_group(tx, id)?;
            let now = now_ms();
            let members = task_repository::list_by_group(tx, &group.id)?;
            let mut released = 0usize;
            for summary in &members {
                let Some(mut task) = task_repository::find_by_id(tx, &summary.id)? else {
                    continue;
                };
                if task.group_id.as_deref() != Some(group.id.as_str()) {
                    continue;
                }
                task.group_id = None;
                task.updated_at = now;
                task_repository::update(tx, &task)?;
                event_repository::insert(
                    tx,
                    &task.id,
                    "TASK_GROUP_CHANGED",
                    &json!({
                        "old_group_id": group.id,
                        "old_group_name": group.name,
                        "new_group_id": Value::Null,
                        "new_group_name": Value::Null,
                        "reason": "group_deleted",
                    }),
                    now,
                )?;
                released += 1;
            }
            group.deleted_at = Some(now);
            group.updated_at = now;
            group_repository::update(tx, &group)?;
            group_repository::insert_event(
                tx,
                &group.id,
                "GROUP_DELETED",
                &json!({
                    "name": group.name,
                    "description": group.description,
                    "released_task_count": released,
                }),
                now,
            )?;
            Ok(())
        })
    }

    pub fn list_groups(&self) -> AppResult<Vec<TaskGroupSummary>> {
        self.db
            .with_conn(|conn| group_repository::list_summaries(conn))
    }

    pub fn get_group(&self, id: &str) -> AppResult<TaskGroupDetail> {
        self.db.with_conn(|conn| {
            find_active_group(conn, id)?;
            let group = group_repository::summary_by_id(conn, id)?
                .ok_or(AppError::TaskGroupNotFound)?;
            let tasks: Vec<TaskSummary> = task_repository::list_by_group(conn, id)?;
            let relations = group_repository::list_internal_relations(conn, id)?;
            let external_relations = group_repository::list_external_relations(conn, id)?;
            Ok(TaskGroupDetail {
                group,
                tasks,
                relations,
                external_relations,
            })
        })
    }

    /// 事项时间线：合并当前事项成员任务的事件与事项级事件，按真实发生时间升序。
    pub fn timeline(&self, id: &str) -> AppResult<Vec<TimelineEntry>> {
        self.db.with_conn(|conn| {
            find_active_group(conn, id)?;
            let mut entries: Vec<TimelineEntry> = Vec::new();
            for event in group_repository::list_events(conn, id)? {
                entries.push(TimelineEntry {
                    id: event.id,
                    source: "group".to_string(),
                    event_type: event.event_type,
                    task_id: None,
                    task_title: None,
                    group_id: event.group_id,
                    payload: event.payload,
                    created_at: event.created_at,
                });
            }
            for (event, title) in event_repository::list_by_group_tasks(conn, id)? {
                entries.push(TimelineEntry {
                    id: event.id,
                    source: "task".to_string(),
                    event_type: event.event_type,
                    task_id: Some(event.task_id),
                    task_title: Some(title),
                    group_id: id.to_string(),
                    payload: event.payload,
                    created_at: event.created_at,
                });
            }
            entries.sort_by(|a, b| a.created_at.cmp(&b.created_at));
            Ok(entries)
        })
    }
}
