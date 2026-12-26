use std::sync::Arc;

use serde_json::json;

use crate::database::repositories::{event_repository, note_repository};
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::note::TaskNote;
use crate::services::search_service;
use crate::services::task_service::find_active_task;
use crate::utils::{new_id, now_ms, require_text};

const MAX_NOTE: usize = 20_000;

pub struct NoteService {
    db: Arc<WorkspaceDb>,
}

impl NoteService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    /// 添加一条执行过程说明。内容不能为空，按创建时间升序展示。
    pub fn add_note(&self, task_id: &str, content: &str) -> AppResult<TaskNote> {
        let content = require_text(content, "说明内容", MAX_NOTE)?;
        self.db.with_tx(|tx| {
            find_active_task(tx, task_id)?;
            let now = now_ms();
            let note = TaskNote {
                id: new_id(),
                task_id: task_id.to_string(),
                content,
                created_at: now,
                updated_at: now,
            };
            note_repository::insert(tx, &note)?;
            event_repository::insert(
                tx,
                task_id,
                "NOTE_ADDED",
                &json!({ "note_id": note.id }),
                now,
            )?;
            search_service::reindex_task(tx, task_id)?;
            Ok(note)
        })
    }

    /// 编辑说明内容，更新 updated_at，并同步全文索引。
    pub fn update_note(&self, id: &str, content: &str) -> AppResult<TaskNote> {
        let content = require_text(content, "说明内容", MAX_NOTE)?;
        self.db.with_tx(|tx| {
            let mut note = note_repository::find_by_id(tx, id)?.ok_or(AppError::NoteNotFound)?;
            let task = find_active_task(tx, &note.task_id)?;
            if note.content == content {
                return Ok(note);
            }
            let now = now_ms();
            note.content = content;
            note.updated_at = now;
            note_repository::update(tx, &note)?;
            event_repository::insert(
                tx,
                &task.id,
                "NOTE_UPDATED",
                &json!({ "note_id": note.id }),
                now,
            )?;
            search_service::reindex_task(tx, &task.id)?;
            Ok(note)
        })
    }

    /// 删除说明记录，并同步全文索引。
    pub fn delete_note(&self, id: &str) -> AppResult<()> {
        self.db.with_tx(|tx| {
            let note = note_repository::find_by_id(tx, id)?.ok_or(AppError::NoteNotFound)?;
            let task = find_active_task(tx, &note.task_id)?;
            let now = now_ms();
            note_repository::delete(tx, id)?;
            event_repository::insert(
                tx,
                &task.id,
                "NOTE_DELETED",
                &json!({ "note_id": id }),
                now,
            )?;
            search_service::reindex_task(tx, &task.id)?;
            Ok(())
        })
    }

    pub fn list_notes(&self, task_id: &str) -> AppResult<Vec<TaskNote>> {
        self.db.with_conn(|conn| {
            find_active_task(conn, task_id)?;
            note_repository::list_by_task(conn, task_id)
        })
    }
}
