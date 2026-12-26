use std::collections::HashSet;
use std::sync::Arc;

use rusqlite::{Connection, Transaction};
use serde_json::{json, Value};

use crate::database::repositories::{
    event_repository, note_repository, relation_repository, reminder_repository, step_repository,
    task_repository, template_repository,
};
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::reminder::{Reminder, REMINDER_CANCELLED, REMINDER_PENDING};
use crate::models::step::TaskStep;
use crate::models::task::{
    status_label, CompleteTaskInput, CreateRelatedTaskInput, CreateTaskInput, ScheduleBatchResult,
    SetTaskStatusInput, Task, TaskDetail, TaskRelation, TaskSummary, UpdateTaskInput,
    PRIORITY_HIGH, PRIORITY_NORMAL, RELATION_DERIVED_FROM, RELATION_SUPERSEDES, STATUS_CANCELLED,
    STATUS_COMPLETED, STATUS_ON_HOLD, STATUS_PENDING, STATUS_SUPERSEDED, STATUS_TODO,
};
use crate::services::search_service;
use crate::utils::{new_id, now_ms, optional_text, require_text, validate_date_str};

const MAX_TITLE: usize = 300;
const MAX_DESCRIPTION: usize = 20_000;
const MAX_NOTE: usize = 20_000;
const MAX_STATUS_REASON: usize = 500;

/// 读取任务详情（任务 + 步骤 + 说明 + 提醒 + 事件 + 关系）。
pub(crate) fn load_task_detail(conn: &Connection, id: &str) -> AppResult<TaskDetail> {
    let task = task_repository::find_by_id(conn, id)?
        .filter(|t| t.deleted_at.is_none())
        .ok_or(AppError::TaskNotFound)?;
    let steps = step_repository::list_by_task(conn, id)?;
    let notes = note_repository::list_by_task(conn, id)?;
    let reminder = reminder_repository::find_by_task(conn, id)?;
    let events = event_repository::list_by_task(conn, id)?;
    let relations = relation_repository::list_views_for_task(conn, id)?;
    Ok(TaskDetail {
        task,
        steps,
        notes,
        reminder,
        events,
        relations,
    })
}

pub(crate) fn find_active_task(conn: &Connection, id: &str) -> AppResult<Task> {
    task_repository::find_by_id(conn, id)?
        .filter(|t| t.deleted_at.is_none())
        .ok_or(AppError::TaskNotFound)
}

fn validate_priority(priority: i64) -> AppResult<i64> {
    if priority == PRIORITY_NORMAL || priority == PRIORITY_HIGH {
        Ok(priority)
    } else {
        Err(AppError::InvalidInput("优先级只能是 0（普通）或 1（重要）".into()))
    }
}

fn validate_due_at(due_at: i64) -> AppResult<i64> {
    if due_at > 0 {
        Ok(due_at)
    } else {
        Err(AppError::InvalidInput("截止时间无效".into()))
    }
}

fn validate_reminder_time(remind_at: i64, now: i64) -> AppResult<i64> {
    if remind_at <= now {
        return Err(AppError::ReminderInvalidTime(
            "提醒时间必须晚于当前时间".into(),
        ));
    }
    Ok(remind_at)
}

fn validate_optional_scheduled_date(value: Option<&str>) -> AppResult<Option<String>> {
    match value {
        Some(date) => Ok(Some(validate_date_str(date)?)),
        None => Ok(None),
    }
}

/// 校验并规范化状态原因（简短文本，可为空）。
fn normalize_status_reason(reason: Option<&str>) -> AppResult<String> {
    let text = reason.unwrap_or("").trim();
    optional_text(text, "状态原因", MAX_STATUS_REASON)
}

/// 写入计划日期变更事件，必须在任务更新所在事务中调用。
/// 返回是否写入事件（日期未发生变化时不写入）。
fn record_schedule_change(
    tx: &Transaction<'_>,
    task_id: &str,
    old: &Option<String>,
    new: &Option<String>,
    now: i64,
) -> AppResult<()> {
    if old == new {
        return Ok(());
    }
    let event_type = match (old, new) {
        (None, Some(_)) => "TASK_SCHEDULED",
        (Some(_), Some(_)) => "TASK_SCHEDULE_CHANGED",
        (Some(_), None) => "TASK_SCHEDULE_CLEARED",
        (None, None) => return Ok(()),
    };
    event_repository::insert(
        tx,
        task_id,
        event_type,
        &json!({
            "old_scheduled_date": old,
            "new_scheduled_date": new,
        }),
        now,
    )?;
    Ok(())
}

/// 取消任务尚未触发的提醒并记录事件；已触发 / 已取消的提醒记录保持不变。
fn cancel_pending_reminders_for_status(
    tx: &Transaction<'_>,
    task_id: &str,
    now: i64,
    reason: &str,
) -> AppResult<()> {
    let cancelled = reminder_repository::cancel_pending_for_task(tx, task_id, now)?;
    if cancelled {
        if let Some(reminder) = reminder_repository::find_by_task(tx, task_id)? {
            if reminder.status == REMINDER_CANCELLED {
                event_repository::insert(
                    tx,
                    task_id,
                    "REMINDER_CANCELLED",
                    &json!({
                        "reminder_id": reminder.id,
                        "remind_at": reminder.remind_at,
                        "reason": reason,
                    }),
                    now,
                )?;
            }
        }
    }
    Ok(())
}

fn record_status_event(
    tx: &Transaction<'_>,
    task_id: &str,
    old_status: i64,
    new_status: i64,
    reason: &str,
    now: i64,
) -> AppResult<()> {
    event_repository::insert(
        tx,
        task_id,
        "TASK_STATUS_CHANGED",
        &json!({
            "old_status": old_status,
            "new_status": new_status,
            "old_status_label": status_label(old_status),
            "new_status_label": status_label(new_status),
            "reason": reason,
        }),
        now,
    )?;
    Ok(())
}

fn transition_reminder_reason(new_status: i64) -> &'static str {
    match new_status {
        STATUS_CANCELLED => "task_cancelled",
        STATUS_ON_HOLD => "task_on_hold",
        STATUS_SUPERSEDED => "task_superseded",
        _ => "",
    }
}

/// 任务状态转换核心逻辑，必须在事务中调用。
///
/// 允许的转换：
/// - TODO -> CANCELLED / ON_HOLD / SUPERSEDED
/// - CANCELLED / ON_HOLD / SUPERSEDED -> TODO
/// - COMPLETED -> TODO（沿用重新打开逻辑）
/// 其他转换一律拒绝；每次转换写入 TASK_STATUS_CHANGED，进入非活动状态时取消未触发提醒。
fn transition_status_in_tx(
    tx: &Transaction<'_>,
    mut task: Task,
    new_status: i64,
    reason: &str,
    now: i64,
) -> AppResult<Task> {
    let old_status = task.status;
    if old_status == new_status {
        return Err(AppError::InvalidInput("任务已处于该状态".into()));
    }

    match new_status {
        STATUS_TODO => {
            if !matches!(
                old_status,
                STATUS_COMPLETED | STATUS_CANCELLED | STATUS_ON_HOLD | STATUS_SUPERSEDED
            ) {
                return Err(AppError::InvalidInput("当前状态不能恢复为待办".into()));
            }
        }
        STATUS_CANCELLED | STATUS_ON_HOLD | STATUS_SUPERSEDED => {
            if old_status != STATUS_TODO {
                return Err(AppError::InvalidInput(
                    "只有待办中的任务可以转换为该状态".into(),
                ));
            }
        }
        STATUS_COMPLETED => {
            return Err(AppError::InvalidInput(
                "请使用完成待办操作将任务标记为已完成".into(),
            ));
        }
        _ => {
            return Err(AppError::InvalidInput("无效的任务状态".into()));
        }
    }

    let stored_reason = if new_status == STATUS_TODO {
        String::new()
    } else {
        reason.to_string()
    };

    task.status = new_status;
    task.status_reason = stored_reason.clone();
    task.status_changed_at = Some(now);
    task.updated_at = now;
    if new_status == STATUS_TODO {
        task.completed_at = None;
    }
    task_repository::update(tx, &task)?;

    if new_status != STATUS_TODO {
        cancel_pending_reminders_for_status(
            tx,
            &task.id,
            now,
            transition_reminder_reason(new_status),
        )?;
    }

    record_status_event(tx, &task.id, old_status, new_status, &stored_reason, now)?;
    if old_status == STATUS_COMPLETED && new_status == STATUS_TODO {
        // 保留既有 TASK_REOPENED 事件，兼容 V1.1 时间线语义。
        event_repository::insert(tx, &task.id, "TASK_REOPENED", &json!({}), now)?;
    }

    search_service::reindex_task(tx, &task.id)?;
    Ok(task)
}

pub struct TaskService {
    db: Arc<WorkspaceDb>,
}

impl TaskService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    /// 创建待办。只提供标题即可创建；可选模板、提醒、截止时间与优先级。
    pub fn create_task(&self, input: CreateTaskInput) -> AppResult<TaskDetail> {
        let now = now_ms();
        let title = require_text(&input.title, "标题", MAX_TITLE)?;
        let description = optional_text(
            input.description.as_deref().unwrap_or(""),
            "说明",
            MAX_DESCRIPTION,
        )?;
        let priority = validate_priority(input.priority.unwrap_or(PRIORITY_NORMAL))?;
        let due_at = match input.due_at {
            Some(ts) => Some(validate_due_at(ts)?),
            None => None,
        };
        let reminder_at = match input.reminder_at {
            Some(ts) => Some(validate_reminder_time(ts, now)?),
            None => None,
        };
        let scheduled_date = validate_optional_scheduled_date(input.scheduled_date.as_deref())?;

        self.db.with_tx(|tx| {
            // 如果来自模板，先读取模板步骤（模板必须存在且未删除）。
            let template_steps = match &input.template_id {
                Some(template_id) => {
                    let template = template_repository::find_template(tx, template_id)?
                        .ok_or(AppError::TemplateNotFound)?;
                    template_repository::list_steps(tx, &template.id)?
                }
                None => Vec::new(),
            };

            let task_id = new_id();
            let task = Task {
                id: task_id.clone(),
                title,
                description,
                status: STATUS_PENDING,
                priority,
                created_at: now,
                updated_at: now,
                due_at,
                completed_at: None,
                completion_note: String::new(),
                template_id: input.template_id.clone(),
                deleted_at: None,
                scheduled_date: scheduled_date.clone(),
                status_reason: String::new(),
                status_changed_at: None,
            };
            task_repository::insert(tx, &task)?;

            // 复制模板步骤到任务步骤，并按 completed_step_ids 预勾选。
            for (index, step) in template_steps.iter().enumerate() {
                let completed = input.completed_step_ids.iter().any(|id| id == &step.id);
                let task_step = TaskStep {
                    id: new_id(),
                    task_id: task_id.clone(),
                    title: step.title.clone(),
                    sort_order: index as i64,
                    is_completed: completed,
                    completed_at: if completed { Some(now) } else { None },
                };
                step_repository::insert(tx, &task_step)?;
            }

            // 创建提醒。
            if let Some(remind_at) = reminder_at {
                let reminder = Reminder {
                    id: new_id(),
                    task_id: task_id.clone(),
                    remind_at,
                    status: REMINDER_PENDING,
                    notified_at: None,
                    created_at: now,
                    updated_at: now,
                };
                reminder_repository::insert(tx, &reminder)?;
                event_repository::insert(
                    tx,
                    &task_id,
                    "REMINDER_CREATED",
                    &json!({ "reminder_id": reminder.id, "remind_at": remind_at }),
                    now,
                )?;
            }

            event_repository::insert(
                tx,
                &task_id,
                "TASK_CREATED",
                &json!({
                    "title": task.title,
                    "priority": task.priority,
                    "due_at": task.due_at,
                    "template_id": task.template_id,
                    "scheduled_date": task.scheduled_date,
                }),
                now,
            )?;
            if scheduled_date.is_some() {
                record_schedule_change(tx, &task_id, &None, &scheduled_date, now)?;
            }

            search_service::reindex_task(tx, &task_id)?;
            load_task_detail(tx, &task_id)
        })
    }

    pub fn get_task(&self, id: &str) -> AppResult<TaskDetail> {
        self.db.with_conn(|conn| load_task_detail(conn, id))
    }

    /// 更新待办基础字段。可选字段未提供时不修改；`due_at: null` 表示清空截止时间。
    ///
    /// 标题、说明、截止时间的变化分别写入 TASK_TITLE_CHANGED / TASK_DESCRIPTION_CHANGED /
    /// DUE_DATE_CHANGED 事件；优先级与完成说明变化保留 TASK_UPDATED 事件。
    pub fn update_task(&self, input: UpdateTaskInput) -> AppResult<TaskDetail> {
        self.db.with_tx(|tx| {
            let mut task = find_active_task(tx, &input.id)?;
            let now = now_ms();
            let mut changed: Vec<&'static str> = Vec::new();
            let mut title_changed: Option<(String, String)> = None;
            let mut description_changed: Option<(String, String)> = None;
            let mut due_changed: Option<(Option<i64>, Option<i64>)> = None;
            let mut schedule_changed: Option<(Option<String>, Option<String>)> = None;

            if let Some(title) = &input.title {
                let title = require_text(title, "标题", MAX_TITLE)?;
                if title != task.title {
                    let old = std::mem::replace(&mut task.title, title.clone());
                    title_changed = Some((old, title));
                }
            }
            if let Some(description) = &input.description {
                let description = optional_text(description, "说明", MAX_DESCRIPTION)?;
                if description != task.description {
                    let old = std::mem::replace(&mut task.description, description.clone());
                    description_changed = Some((old, description));
                }
            }
            if let Some(priority) = input.priority {
                let priority = validate_priority(priority)?;
                if priority != task.priority {
                    task.priority = priority;
                    changed.push("priority");
                }
            }
            if let Some(note) = &input.completion_note {
                if task.status != STATUS_COMPLETED {
                    return Err(AppError::InvalidInput(
                        "只有已完成任务可以编辑完成说明".into(),
                    ));
                }
                let note = optional_text(note, "完成说明", MAX_NOTE)?;
                if note != task.completion_note {
                    task.completion_note = note;
                    changed.push("completion_note");
                }
            }
            if let Some(due_input) = input.due_at {
                let new_due = match due_input {
                    Some(ts) => Some(validate_due_at(ts)?),
                    None => None,
                };
                if new_due != task.due_at {
                    let old_due = task.due_at;
                    task.due_at = new_due;
                    due_changed = Some((old_due, new_due));
                }
            }

            if let Some(schedule_input) = input.scheduled_date {
                let new_schedule = validate_optional_scheduled_date(schedule_input.as_deref())?;
                if new_schedule != task.scheduled_date {
                    if task.status != STATUS_TODO {
                        return Err(AppError::InvalidInput(
                            "只有待办中的任务可以修改计划日期".into(),
                        ));
                    }
                    let old_schedule = task.scheduled_date.clone();
                    task.scheduled_date = new_schedule.clone();
                    schedule_changed = Some((old_schedule, new_schedule));
                }
            }

            if changed.is_empty()
                && title_changed.is_none()
                && description_changed.is_none()
                && due_changed.is_none()
                && schedule_changed.is_none()
            {
                return load_task_detail(tx, &input.id);
            }

            task.updated_at = now;
            task_repository::update(tx, &task)?;

            if let Some((old_title, new_title)) = &title_changed {
                event_repository::insert(
                    tx,
                    &task.id,
                    "TASK_TITLE_CHANGED",
                    &json!({ "old_title": old_title, "new_title": new_title }),
                    now,
                )?;
            }
            if let Some((old_description, new_description)) = &description_changed {
                event_repository::insert(
                    tx,
                    &task.id,
                    "TASK_DESCRIPTION_CHANGED",
                    &json!({
                        "old_description": old_description,
                        "new_description": new_description,
                    }),
                    now,
                )?;
            }
            if let Some((old_due, new_due)) = due_changed {
                event_repository::insert(
                    tx,
                    &task.id,
                    "DUE_DATE_CHANGED",
                    &json!({ "old_due_at": old_due, "new_due_at": new_due }),
                    now,
                )?;
            }
            if let Some((old_schedule, new_schedule)) = &schedule_changed {
                record_schedule_change(tx, &task.id, old_schedule, new_schedule, now)?;
            }
            if !changed.is_empty() {
                event_repository::insert(
                    tx,
                    &task.id,
                    "TASK_UPDATED",
                    &json!({ "changed": changed }),
                    now,
                )?;
            }

            search_service::reindex_task(tx, &task.id)?;
            load_task_detail(tx, &task.id)
        })
    }

    /// 完成待办（仅待办中的任务可以完成）。可同时填写完成说明；未触发的提醒会被取消。
    pub fn complete_task(&self, input: CompleteTaskInput) -> AppResult<TaskDetail> {
        self.db.with_tx(|tx| {
            let mut task = find_active_task(tx, &input.id)?;
            if task.status == STATUS_COMPLETED {
                return Err(AppError::TaskAlreadyCompleted);
            }
            if task.status != STATUS_TODO {
                return Err(AppError::InvalidInput(
                    "只有待办中的任务可以标记为完成，请先恢复为待办".into(),
                ));
            }
            let now = now_ms();
            let note = match &input.completion_note {
                Some(note) => optional_text(note, "完成说明", MAX_NOTE)?,
                None => task.completion_note.clone(),
            };

            task.status = STATUS_COMPLETED;
            task.completed_at = Some(now);
            task.status_changed_at = Some(now);
            task.status_reason.clear();
            task.updated_at = now;
            task.completion_note = note.clone();
            task_repository::update(tx, &task)?;

            // 取消未触发的提醒。
            cancel_pending_reminders_for_status(tx, &task.id, now, "task_completed")?;

            record_status_event(tx, &task.id, STATUS_TODO, STATUS_COMPLETED, "", now)?;
            event_repository::insert(
                tx,
                &task.id,
                "TASK_COMPLETED",
                &json!({
                    "has_completion_note": !task.completion_note.is_empty(),
                    "scheduled_date_at_completion": task.scheduled_date,
                    "due_at_at_completion": task.due_at,
                }),
                now,
            )?;

            search_service::reindex_task(tx, &task.id)?;
            load_task_detail(tx, &task.id)
        })
    }

    /// 重新打开已完成任务。不自动恢复旧提醒。
    pub fn reopen_task(&self, id: &str) -> AppResult<TaskDetail> {
        self.db.with_tx(|tx| {
            let task = find_active_task(tx, id)?;
            if task.status == STATUS_TODO {
                return Err(AppError::InvalidInput("任务尚未完成，无需重新打开".into()));
            }
            if task.status != STATUS_COMPLETED {
                return Err(AppError::InvalidInput(
                    "只有已完成任务可以重新打开；已终止任务请使用恢复操作".into(),
                ));
            }
            let now = now_ms();
            transition_status_in_tx(tx, task, STATUS_TODO, "", now)?;
            load_task_detail(tx, id)
        })
    }

    /// 状态转换：取消（CANCELLED）、搁置（ON_HOLD）、替代（SUPERSEDED）与恢复为待办（TODO）。
    pub fn set_task_status(&self, input: SetTaskStatusInput) -> AppResult<TaskDetail> {
        if !crate::models::task::is_valid_status(input.status) {
            return Err(AppError::InvalidInput("无效的任务状态".into()));
        }
        let reason = normalize_status_reason(input.reason.as_deref())?;
        self.db.with_tx(|tx| {
            let task = find_active_task(tx, &input.id)?;
            let now = now_ms();
            transition_status_in_tx(tx, task, input.status, &reason, now)?;
            load_task_detail(tx, &input.id)
        })
    }

    /// 软删除待办：设置 deleted_at，移除搜索索引，保留事件、历史数据与任务关系。
    pub fn delete_task(&self, id: &str) -> AppResult<()> {
        self.db.with_tx(|tx| {
            let mut task = find_active_task(tx, id)?;
            let now = now_ms();

            cancel_pending_reminders_for_status(tx, &task.id, now, "task_deleted")?;

            task.deleted_at = Some(now);
            task.updated_at = now;
            task_repository::update(tx, &task)?;
            event_repository::insert(tx, &task.id, "TASK_DELETED", &json!({}), now)?;
            search_service::reindex_task(tx, &task.id)?;
            Ok(())
        })
    }

    pub fn list_pending(&self) -> AppResult<Vec<TaskSummary>> {
        self.db.with_conn(|conn| task_repository::list_pending(conn))
    }

    pub fn list_completed(&self) -> AppResult<Vec<TaskSummary>> {
        self.db.with_conn(|conn| task_repository::list_completed(conn))
    }

    pub fn list_terminated(&self) -> AppResult<Vec<TaskSummary>> {
        self.db.with_conn(|conn| task_repository::list_terminated(conn))
    }

    /// 设置、修改或取消（`scheduled_date = None`）单个任务的计划日期。
    /// 不修改 `due_at` 与 `completed_at`；只有待办中的任务可以安排计划。
    pub fn set_scheduled_date(
        &self,
        task_id: &str,
        scheduled_date: Option<String>,
    ) -> AppResult<TaskDetail> {
        let new_date = validate_optional_scheduled_date(scheduled_date.as_deref())?;
        self.db.with_tx(|tx| {
            let mut task = find_active_task(tx, task_id)?;
            if task.status != STATUS_TODO {
                return Err(AppError::InvalidInput(
                    "只有待办中的任务可以安排计划日期".into(),
                ));
            }
            if task.scheduled_date == new_date {
                return load_task_detail(tx, task_id);
            }
            let now = now_ms();
            let old_date = task.scheduled_date.clone();
            task.scheduled_date = new_date.clone();
            task.updated_at = now;
            task_repository::update(tx, &task)?;
            record_schedule_change(tx, &task.id, &old_date, &new_date, now)?;
            load_task_detail(tx, task_id)
        })
    }

    /// 取消任务计划日期（`scheduled_date = NULL`）。
    pub fn clear_scheduled_date(&self, task_id: &str) -> AppResult<TaskDetail> {
        self.set_scheduled_date(task_id, None)
    }

    /// 批量把多个未完成任务安排到同一计划日期。
    /// 全部校验与更新在同一事务中完成；任一任务无效时整批失败，不产生部分成功。
    pub fn schedule_tasks_batch(
        &self,
        task_ids: Vec<String>,
        scheduled_date: &str,
    ) -> AppResult<ScheduleBatchResult> {
        if task_ids.is_empty() {
            return Err(AppError::InvalidInput("请至少选择一个任务".into()));
        }
        let new_date = validate_date_str(scheduled_date)?;
        let mut seen: HashSet<String> = HashSet::new();
        let mut unique_ids: Vec<String> = Vec::with_capacity(task_ids.len());
        for raw_id in &task_ids {
            let id = raw_id.trim().to_string();
            if id.is_empty() {
                return Err(AppError::InvalidInput("任务 ID 不能为空".into()));
            }
            if seen.insert(id.clone()) {
                unique_ids.push(id);
            }
        }

        self.db.with_tx(|tx| {
            let now = now_ms();
            // 先完整校验，避免部分更新后才发现无效任务。
            let mut tasks = Vec::with_capacity(unique_ids.len());
            for id in &unique_ids {
                let task = task_repository::find_by_id(tx, id)?
                    .filter(|t| t.deleted_at.is_none())
                    .ok_or(AppError::TaskNotFound)?;
                if task.status != STATUS_TODO {
                    return Err(AppError::InvalidInput(
                        "只有待办中的任务可以安排计划日期".into(),
                    ));
                }
                tasks.push(task);
            }

            for mut task in tasks {
                let old_date = task.scheduled_date.clone();
                if old_date.as_deref() == Some(new_date.as_str()) {
                    continue;
                }
                task.scheduled_date = Some(new_date.clone());
                task.updated_at = now;
                task_repository::update(tx, &task)?;
                record_schedule_change(tx, &task.id, &old_date, &Some(new_date.clone()), now)?;
            }
            Ok(ScheduleBatchResult {
                updated_count: unique_ids.len() as u32,
            })
        })
    }

    // -----------------------------------------------------------------------
    // 任务衍生与替代
    // -----------------------------------------------------------------------

    fn validate_related_input(
        input: &CreateRelatedTaskInput,
    ) -> AppResult<(String, String, i64, Option<i64>, Option<String>, String)> {
        let title = require_text(&input.title, "标题", MAX_TITLE)?;
        let description = optional_text(
            input.description.as_deref().unwrap_or(""),
            "说明",
            MAX_DESCRIPTION,
        )?;
        let priority = validate_priority(input.priority.unwrap_or(PRIORITY_NORMAL))?;
        let due_at = match input.due_at {
            Some(ts) => Some(validate_due_at(ts)?),
            None => None,
        };
        let scheduled_date = validate_optional_scheduled_date(input.scheduled_date.as_deref())?;
        let note = normalize_status_reason(input.note.as_deref())?;
        Ok((title, description, priority, due_at, scheduled_date, note))
    }

    /// 在事务中插入关联任务的基础记录（不写关系、不处理原任务状态）。
    /// 返回新任务 ID。
    #[allow(clippy::too_many_arguments)]
    fn insert_related_task_in_tx(
        tx: &Transaction<'_>,
        title: String,
        description: String,
        priority: i64,
        due_at: Option<i64>,
        scheduled_date: Option<String>,
        copied_steps: &[String],
        relation_type: &str,
        related_task_id: &str,
        now: i64,
    ) -> AppResult<String> {
        let task_id = new_id();
        let task = Task {
            id: task_id.clone(),
            title,
            description,
            status: STATUS_TODO,
            priority,
            created_at: now,
            updated_at: now,
            due_at,
            completed_at: None,
            completion_note: String::new(),
            template_id: None,
            deleted_at: None,
            scheduled_date: scheduled_date.clone(),
            status_reason: String::new(),
            status_changed_at: None,
        };
        task_repository::insert(tx, &task)?;

        for (index, step_title) in copied_steps.iter().enumerate() {
            step_repository::insert(
                tx,
                &TaskStep {
                    id: new_id(),
                    task_id: task_id.clone(),
                    title: step_title.clone(),
                    sort_order: index as i64,
                    is_completed: false,
                    completed_at: None,
                },
            )?;
        }

        event_repository::insert(
            tx,
            &task_id,
            "TASK_CREATED",
            &json!({
                "title": task.title,
                "priority": task.priority,
                "due_at": task.due_at,
                "template_id": Value::Null,
                "scheduled_date": task.scheduled_date,
                "related_task_id": related_task_id,
                "relation_type": relation_type,
            }),
            now,
        )?;
        if scheduled_date.is_some() {
            record_schedule_change(tx, &task_id, &None, &scheduled_date, now)?;
        }
        search_service::reindex_task(tx, &task_id)?;
        Ok(task_id)
    }

    /// 创建衍生任务：新任务 DERIVED_FROM 原任务，原任务状态保持不变。
    pub fn create_derived_task(&self, input: CreateRelatedTaskInput) -> AppResult<TaskDetail> {
        let (title, description, priority, due_at, scheduled_date, note) =
            Self::validate_related_input(&input)?;
        self.db.with_tx(|tx| {
            let source = find_active_task(tx, &input.source_task_id)?;
            let now = now_ms();

            let copied_steps: Vec<String> = if input.copy_unfinished_steps {
                step_repository::list_by_task(tx, &source.id)?
                    .into_iter()
                    .filter(|s| !s.is_completed)
                    .map(|s| s.title)
                    .collect()
            } else {
                Vec::new()
            };

            let new_task_id = Self::insert_related_task_in_tx(
                tx,
                title.clone(),
                description,
                priority,
                due_at,
                scheduled_date,
                &copied_steps,
                RELATION_DERIVED_FROM,
                &source.id,
                now,
            )?;

            let relation = TaskRelation {
                id: new_id(),
                source_task_id: new_task_id.clone(),
                target_task_id: source.id.clone(),
                relation_type: RELATION_DERIVED_FROM.to_string(),
                note: note.clone(),
                created_at: now,
            };
            relation_repository::insert(tx, &relation)?;

            let relation_payload = json!({
                "relation_id": relation.id,
                "relation_type": RELATION_DERIVED_FROM,
                "source_task_id": new_task_id,
                "target_task_id": source.id,
                "note": note,
            });
            event_repository::insert(
                tx,
                &new_task_id,
                "TASK_RELATION_CREATED",
                &json!({
                    "relation_id": relation.id,
                    "relation_type": RELATION_DERIVED_FROM,
                    "role": "source",
                    "related_task_id": source.id,
                    "related_title": source.title,
                    "note": note,
                }),
                now,
            )?;
            // 原任务记录关系创建与衍生事件，但不改变状态。
            event_repository::insert(
                tx,
                &source.id,
                "TASK_RELATION_CREATED",
                &json!({
                    "relation_id": relation.id,
                    "relation_type": RELATION_DERIVED_FROM,
                    "role": "target",
                    "related_task_id": new_task_id,
                    "related_title": title,
                    "note": note,
                }),
                now,
            )?;
            event_repository::insert(
                tx,
                &source.id,
                "TASK_DERIVED_CREATED",
                &json!({
                    "relation_id": relation.id,
                    "derived_task_id": new_task_id,
                    "derived_title": title,
                    "note": note,
                    "relation": relation_payload,
                }),
                now,
            )?;

            search_service::reindex_task(tx, &source.id)?;
            load_task_detail(tx, &new_task_id)
        })
    }

    /// 创建替代任务：新任务 SUPERSEDES 原任务，原任务自动进入 SUPERSEDED 并取消未触发提醒。
    /// 新任务、关系、原任务状态与全部事件在同一事务内完成，任一步失败整体回滚。
    pub fn create_superseding_task(&self, input: CreateRelatedTaskInput) -> AppResult<TaskDetail> {
        let (title, description, priority, due_at, scheduled_date, note) =
            Self::validate_related_input(&input)?;
        self.db.with_tx(|tx| {
            let mut source = find_active_task(tx, &input.source_task_id)?;
            let now = now_ms();

            match source.status {
                STATUS_TODO | STATUS_SUPERSEDED => {}
                STATUS_COMPLETED => {
                    return Err(AppError::InvalidInput(
                        "已完成任务不能被替代，请先重新打开任务".into(),
                    ));
                }
                _ => {
                    return Err(AppError::InvalidInput(
                        "只有待办中的任务可以创建替代任务".into(),
                    ));
                }
            }

            let existing = relation_repository::list_incoming_supersedes(tx, &source.id)?;
            if !existing.is_empty() && !input.confirm_existing_supersede {
                let titles = existing
                    .iter()
                    .map(|(_, t, _)| format!("「{}」", t))
                    .collect::<Vec<_>>()
                    .join("、");
                return Err(AppError::SupersedeExists(format!(
                    "原任务已存在替代任务：{titles}，请确认是否仍要创建新的替代任务"
                )));
            }

            let old_status = source.status;
            let new_task_id = Self::insert_related_task_in_tx(
                tx,
                title.clone(),
                description,
                priority,
                due_at,
                scheduled_date,
                &[],
                RELATION_SUPERSEDES,
                &source.id,
                now,
            )?;

            let relation = TaskRelation {
                id: new_id(),
                source_task_id: new_task_id.clone(),
                target_task_id: source.id.clone(),
                relation_type: RELATION_SUPERSEDES.to_string(),
                note: note.clone(),
                created_at: now,
            };
            relation_repository::insert(tx, &relation)?;

            let effective_reason = if note.trim().is_empty() {
                format!("已被「{}」替代", title)
            } else {
                note.clone()
            };

            source.status = STATUS_SUPERSEDED;
            source.status_reason = effective_reason.clone();
            source.status_changed_at = Some(now);
            source.completed_at = None;
            source.updated_at = now;
            task_repository::update(tx, &source)?;

            cancel_pending_reminders_for_status(tx, &source.id, now, "task_superseded")?;

            // 新任务上的关系事件。
            event_repository::insert(
                tx,
                &new_task_id,
                "TASK_RELATION_CREATED",
                &json!({
                    "relation_id": relation.id,
                    "relation_type": RELATION_SUPERSEDES,
                    "role": "source",
                    "related_task_id": source.id,
                    "related_title": source.title,
                    "note": note,
                }),
                now,
            )?;

            // 原任务上的状态变化与替代事件。
            if old_status != STATUS_SUPERSEDED {
                record_status_event(
                    tx,
                    &source.id,
                    old_status,
                    STATUS_SUPERSEDED,
                    &effective_reason,
                    now,
                )?;
            }
            event_repository::insert(
                tx,
                &source.id,
                "TASK_SUPERSEDED",
                &json!({
                    "relation_id": relation.id,
                    "superseded_by_task_id": new_task_id,
                    "superseded_by_title": title,
                    "reason": effective_reason,
                    "note": note,
                }),
                now,
            )?;

            search_service::reindex_task(tx, &source.id)?;
            load_task_detail(tx, &new_task_id)
        })
    }
}

