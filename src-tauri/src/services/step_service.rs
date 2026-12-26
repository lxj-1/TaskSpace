use std::collections::HashSet;
use std::sync::Arc;

use serde_json::json;

use crate::database::repositories::{event_repository, step_repository};
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::step::TaskStep;
use crate::services::search_service;
use crate::services::task_service::find_active_task;
use crate::utils::{new_id, now_ms, require_text};

const MAX_STEP_TITLE: usize = 200;

pub struct StepService {
    db: Arc<WorkspaceDb>,
}

impl StepService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    /// 新增步骤，追加到列表末尾。
    pub fn add_step(&self, task_id: &str, title: &str) -> AppResult<TaskStep> {
        let title = require_text(title, "步骤标题", MAX_STEP_TITLE)?;
        self.db.with_tx(|tx| {
            let task = find_active_task(tx, task_id)?;
            let now = now_ms();
            let sort_order = step_repository::max_sort_order(tx, task_id)? + 1;
            let step = TaskStep {
                id: new_id(),
                task_id: task_id.to_string(),
                title,
                sort_order,
                is_completed: false,
                completed_at: None,
            };
            step_repository::insert(tx, &step)?;
            event_repository::insert(
                tx,
                &task.id,
                "STEP_ADDED",
                &json!({ "step_id": step.id, "title": step.title }),
                now,
            )?;
            search_service::reindex_task(tx, &task.id)?;
            Ok(step)
        })
    }

    /// 修改步骤标题。
    pub fn update_step(&self, id: &str, title: &str) -> AppResult<TaskStep> {
        let title = require_text(title, "步骤标题", MAX_STEP_TITLE)?;
        self.db.with_tx(|tx| {
            let mut step = step_repository::find_by_id(tx, id)?.ok_or(AppError::StepNotFound)?;
            let task = find_active_task(tx, &step.task_id)?;
            if step.title == title {
                return Ok(step);
            }
            let now = now_ms();
            step.title = title;
            step_repository::update(tx, &step)?;
            event_repository::insert(
                tx,
                &task.id,
                "STEP_UPDATED",
                &json!({ "step_id": step.id, "title": step.title }),
                now,
            )?;
            search_service::reindex_task(tx, &task.id)?;
            Ok(step)
        })
    }

    /// 勾选/取消勾选步骤。勾选自动记录完成时间，取消勾选清空完成时间。
    pub fn set_step_completed(&self, id: &str, completed: bool) -> AppResult<TaskStep> {
        self.db.with_tx(|tx| {
            let mut step = step_repository::find_by_id(tx, id)?.ok_or(AppError::StepNotFound)?;
            let task = find_active_task(tx, &step.task_id)?;
            if step.is_completed == completed {
                return Ok(step);
            }
            let now = now_ms();
            step.is_completed = completed;
            step.completed_at = if completed { Some(now) } else { None };
            step_repository::update(tx, &step)?;
            let event_type = if completed {
                "STEP_COMPLETED"
            } else {
                "STEP_UNCOMPLETED"
            };
            event_repository::insert(
                tx,
                &task.id,
                event_type,
                &json!({ "step_id": step.id, "title": step.title }),
                now,
            )?;
            Ok(step)
        })
    }

    /// 删除步骤，并同步搜索索引中的步骤文本。
    pub fn delete_step(&self, id: &str) -> AppResult<()> {
        self.db.with_tx(|tx| {
            let step = step_repository::find_by_id(tx, id)?.ok_or(AppError::StepNotFound)?;
            let task = find_active_task(tx, &step.task_id)?;
            let now = now_ms();
            step_repository::delete(tx, id)?;
            event_repository::insert(
                tx,
                &task.id,
                "STEP_DELETED",
                &json!({ "step_id": id, "title": step.title }),
                now,
            )?;
            search_service::reindex_task(tx, &task.id)?;
            Ok(())
        })
    }

    /// 调整步骤顺序。`ordered_ids` 必须是该任务全部步骤 ID 的一个完整排列。
    pub fn reorder_steps(&self, task_id: &str, ordered_ids: &[String]) -> AppResult<()> {
        self.db.with_tx(|tx| {
            let task = find_active_task(tx, task_id)?;
            let steps = step_repository::list_by_task(tx, &task.id)?;
            let existing: HashSet<&str> = steps.iter().map(|s| s.id.as_str()).collect();
            let provided: HashSet<&str> = ordered_ids.iter().map(|s| s.as_str()).collect();
            if ordered_ids.len() != steps.len()
                || provided.len() != ordered_ids.len()
                || !existing.iter().all(|id| provided.contains(id))
            {
                return Err(AppError::InvalidInput(
                    "步骤顺序列表必须包含该任务的全部步骤且不能重复".into(),
                ));
            }
            let now = now_ms();
            for (index, id) in ordered_ids.iter().enumerate() {
                step_repository::update_sort_order(tx, id, index as i64)?;
            }
            event_repository::insert(
                tx,
                &task.id,
                "STEP_UPDATED",
                &json!({ "action": "reordered", "order": ordered_ids }),
                now,
            )?;
            Ok(())
        })
    }
}
