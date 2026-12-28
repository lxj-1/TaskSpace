use std::sync::Arc;

use serde_json::json;

use crate::database::repositories::{attachment_repository, event_repository, note_repository};
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::note::TaskNote;
use crate::services::attachment_service::{process_pending_cleanup, workspace_dir_of};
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

    /// 删除说明记录，并同步全文索引；说明上的附件随外键级联删除元数据，
    /// 物理文件进入待清理队列并在提交后删除（失败时下次打开工作空间重试）。
    pub fn delete_note(&self, id: &str) -> AppResult<()> {
        let workspace_dir = workspace_dir_of(&self.db);
        self.db.with_tx(|tx| {
            let note = note_repository::find_by_id(tx, id)?.ok_or(AppError::NoteNotFound)?;
            let task = find_active_task(tx, &note.task_id)?;
            let now = now_ms();
            let attachments = attachment_repository::list_by_note(tx, id)?;
            for att in &attachments {
                attachment_repository::enqueue_cleanup(tx, &att.relative_path, now)?;
            }
            note_repository::delete(tx, id)?;
            event_repository::insert(
                tx,
                &task.id,
                "NOTE_DELETED",
                &json!({ "note_id": id, "attachment_count": attachments.len() }),
                now,
            )?;
            for att in &attachments {
                event_repository::insert(
                    tx,
                    &task.id,
                    "ATTACHMENT_DELETED",
                    &json!({
                        "attachment_id": att.id,
                        "note_id": att.note_id,
                        "original_name": att.original_name,
                        "mime_type": att.mime_type,
                        "file_size": att.file_size,
                        "reason": "note_deleted",
                    }),
                    now,
                )?;
            }
            search_service::reindex_task(tx, &task.id)?;
            Ok(())
        })?;
        if let Some(dir) = workspace_dir {
            let _ = self
                .db
                .with_conn(|conn| process_pending_cleanup(conn, &dir));
        }
        Ok(())
    }

    pub fn list_notes(&self, task_id: &str) -> AppResult<Vec<TaskNote>> {
        self.db.with_conn(|conn| {
            find_active_task(conn, task_id)?;
            note_repository::list_by_task(conn, task_id)
        })
    }
}
