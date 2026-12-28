use std::sync::Arc;
use std::time::Duration;

use chrono::{Datelike, Local, NaiveDate, TimeZone};
use tempfile::TempDir;

use crate::agent::AgentAccess;
use crate::database::{open_connection, WorkspaceDb};
use crate::models::group::{CreateTaskGroupInput, UpdateTaskGroupInput};
use crate::services::attachment_service::AttachmentService;
use crate::services::backup_service::backup_attachments_dir;
use crate::errors::AppError;
use crate::models::calendar::{
    CalendarDaySummary, CalendarRangeQuery, CalendarRangeResult, CalendarTaskItem,
};
use crate::models::note::TaskNote;
use crate::models::reminder::{Reminder, REMINDER_CANCELLED, REMINDER_FIRED, REMINDER_PENDING};
use crate::models::step::TaskStep;
use crate::models::task::{
    CompleteTaskInput, CreateRelatedTaskInput, CreateTaskInput, SetTaskStatusInput, TaskDetail,
    TaskSummary, UpdateTaskInput, STATUS_CANCELLED, STATUS_COMPLETED, STATUS_ON_HOLD,
    STATUS_SUPERSEDED, STATUS_TODO,
};
use crate::models::template::{
    CreateTaskFromTemplateInput, CreateTemplateInput, TemplateStepInput, UpdateTemplateInput,
};
use crate::services::backup_service::BackupService;
use crate::services::calendar_service::CalendarService;
use crate::services::group_service::GroupService;
use crate::services::note_service::NoteService;
use crate::services::reminder_service::ReminderService;
use crate::services::search_service::{SearchFields, SearchQuery, SearchResult, SearchService, SearchStatus};
use crate::services::settings_service::{
    AppearanceMode, SettingsService, TaskListDisplayMode, UpdateTaskSettingsInput,
};
use crate::services::step_service::StepService;
use crate::services::task_service::TaskService;
use crate::services::template_service::TemplateService;
use crate::services::workspace_service::initialize_workspace_db;
use crate::utils::now_ms;
use crate::workspace::WorkspaceManager;

fn test_db() -> (TempDir, Arc<WorkspaceDb>) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("workspace.db");
    let id = uuid::Uuid::new_v4().to_string();
    let mut conn = open_connection(&path).unwrap();
    initialize_workspace_db(&mut conn, &id, "Test", 1_700_000_000_000, &path).unwrap();
    drop(conn);
    let db = WorkspaceDb::open(uuid::Uuid::parse_str(&id).unwrap(), path).unwrap();
    (dir, db)
}

fn create_input(title: &str) -> CreateTaskInput {
    CreateTaskInput {
        workspace_id: "ws".into(),
        title: title.into(),
        description: None,
        due_at: None,
        reminder_at: None,
        priority: None,
        template_id: None,
        completed_step_ids: vec![],
        scheduled_date: None,
        group_id: None,
        current_action: None,
    }
}

fn create_task(db: &Arc<WorkspaceDb>, title: &str) -> TaskDetail {
    TaskService::new(db.clone())
        .create_task(create_input(title))
        .unwrap()
}

fn search(
    db: &Arc<WorkspaceDb>,
    keyword: &str,
    status: SearchStatus,
    fields: SearchFields,
) -> Vec<SearchResult> {
    SearchService::new(db.clone())
        .search(SearchQuery {
            workspace_id: "ws".into(),
            keyword: keyword.into(),
            status,
            fields,
            limit: 50,
            offset: 0,
        })
        .unwrap()
}

fn event_types(detail: &TaskDetail) -> Vec<String> {
    detail.events.iter().map(|e| e.event_type.clone()).collect()
}

fn add_note(db: &Arc<WorkspaceDb>, task_id: &str, content: &str) -> TaskNote {
    NoteService::new(db.clone())
        .add_note(task_id, content)
        .unwrap()
}

fn add_step(db: &Arc<WorkspaceDb>, task_id: &str, title: &str) -> TaskStep {
    StepService::new(db.clone())
        .add_step(task_id, title)
        .unwrap()
}

// ---------------------------------------------------------------------------
// 待办基础 CRUD
// ---------------------------------------------------------------------------

#[test]
fn create_task_with_title_only() {
    let (_dir, db) = test_db();
    let detail = create_task(&db, "  写周报  ");
    let task = &detail.task;
    assert_eq!(task.title, "写周报");
    assert_eq!(task.status, 0);
    assert_eq!(task.priority, 0);
    assert_eq!(task.description, "");
    assert_eq!(task.completion_note, "");
    assert!(task.due_at.is_none());
    assert!(task.completed_at.is_none());
    assert!(task.deleted_at.is_none());
    assert!(task.created_at > 0);
    assert_eq!(task.created_at, task.updated_at);
    assert!(uuid::Uuid::parse_str(&task.id).is_ok());
    assert!(detail.steps.is_empty());
    assert!(detail.notes.is_empty());
    assert!(detail.reminder.is_none());
    assert_eq!(event_types(&detail), vec!["TASK_CREATED"]);
}

#[test]
fn create_task_validates_input() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());

    let mut input = create_input("   ");
    let err = service.create_task(input).unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
    assert_eq!(err.code(), "INVALID_INPUT");

    input = create_input("ok");
    input.priority = Some(5);
    assert!(matches!(
        service.create_task(input).unwrap_err(),
        AppError::InvalidInput(_)
    ));

    let mut input = create_input("ok");
    input.reminder_at = Some(now_ms() - 1000);
    let err = service.create_task(input).unwrap_err();
    assert_eq!(err.code(), "REMINDER_INVALID_TIME");

    let mut input = create_input("ok");
    input.due_at = Some(-5);
    assert!(matches!(
        service.create_task(input).unwrap_err(),
        AppError::InvalidInput(_)
    ));
}

#[test]
fn update_task_fields_and_events() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let created = create_task(&db, "原标题");
    let due = now_ms() + 86_400_000;

    let detail = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: Some("新标题".into()),
            description: Some("补充说明".into()),
            priority: Some(1),
            due_at: Some(Some(due)),
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert_eq!(detail.task.title, "新标题");
    assert_eq!(detail.task.description, "补充说明");
    assert_eq!(detail.task.priority, 1);
    assert_eq!(detail.task.due_at, Some(due));
    assert!(event_types(&detail).contains(&"TASK_UPDATED".to_string()));
    assert!(event_types(&detail).contains(&"DUE_DATE_CHANGED".to_string()));
    let due_event = detail
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "DUE_DATE_CHANGED")
        .unwrap();
    assert_eq!(due_event.payload["old_due_at"], serde_json::Value::Null);
    assert_eq!(due_event.payload["new_due_at"], due);

    // 不提供 dueAt 时保持原截止时间
    let detail = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: None,
            description: Some("更新说明".into()),
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert_eq!(detail.task.due_at, Some(due));
    assert_eq!(detail.task.title, "新标题");

    // 没有实际变化时不写新事件
    let event_count = detail.events.len();
    let detail = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: Some("新标题".into()),
            description: None,
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert_eq!(detail.events.len(), event_count);

    // dueAt: null 清空截止时间
    let detail = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: None,
            description: None,
            priority: None,
            due_at: Some(None),
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert_eq!(detail.task.due_at, None);
    let last_due = detail
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "DUE_DATE_CHANGED")
        .unwrap();
    assert_eq!(last_due.payload["old_due_at"], due);
    assert_eq!(last_due.payload["new_due_at"], serde_json::Value::Null);
}

#[test]
fn update_task_rejects_empty_title() {
    let (_dir, db) = test_db();
    let created = create_task(&db, "任务");
    let err = TaskService::new(db.clone())
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: Some("   ".into()),
            description: None,
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
}

#[test]
fn complete_and_reopen_task() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let created = create_task(&db, "完成我");

    let completed = service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            completion_note: Some("已交付".into()),
        })
        .unwrap();
    assert_eq!(completed.task.status, 1);
    assert_eq!(completed.task.completion_note, "已交付");
    let completed_at = completed.task.completed_at.unwrap();
    assert!(completed_at > 0);
    assert!(event_types(&completed).contains(&"TASK_COMPLETED".to_string()));

    // 重复完成返回明确错误
    let err = service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            completion_note: None,
        })
        .unwrap_err();
    assert_eq!(err.code(), "TASK_ALREADY_COMPLETED");

    // 完成后仍可编辑完成说明
    let edited = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: None,
            description: None,
            priority: None,
            due_at: None,
            completion_note: Some("已交付并归档".into()),
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert_eq!(edited.task.completion_note, "已交付并归档");
    assert!(event_types(&edited).contains(&"TASK_UPDATED".to_string()));

    // 重新打开
    let reopened = service.reopen_task(&created.task.id).unwrap();
    assert_eq!(reopened.task.status, 0);
    assert!(reopened.task.completed_at.is_none());
    assert_eq!(reopened.task.completion_note, "已交付并归档");
    assert!(event_types(&reopened).contains(&"TASK_REOPENED".to_string()));

    // 未完成任务不能设置完成说明，也不能重复重新打开
    let err = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: None,
            description: None,
            priority: None,
            due_at: None,
            completion_note: Some("x".into()),
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
    let err = service.reopen_task(&created.task.id).unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
}

#[test]
fn delete_task_is_soft_delete() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let created = create_task(&db, "待删除任务");
    service.delete_task(&created.task.id).unwrap();

    let err = service.get_task(&created.task.id).unwrap_err();
    assert_eq!(err.code(), "TASK_NOT_FOUND");
    assert!(service.list_pending().unwrap().is_empty());
    assert!(search(&db, "待删除任务", SearchStatus::All, SearchFields::All).is_empty());

    // 数据库中仍保留记录，仅设置 deleted_at；事件保留
    let raw = db
        .with_conn(|conn| {
            let count: i64 = conn.query_row(
                "SELECT COUNT(*) FROM tasks WHERE id = ?1 AND deleted_at IS NOT NULL",
                rusqlite::params![created.task.id],
                |r| r.get(0),
            )?;
            let events: i64 = conn.query_row(
                "SELECT COUNT(*) FROM task_events WHERE task_id = ?1",
                rusqlite::params![created.task.id],
                |r| r.get(0),
            )?;
            Ok((count, events))
        })
        .unwrap();
    assert_eq!(raw.0, 1);
    assert_eq!(raw.1, 2); // TASK_CREATED + TASK_DELETED

    // 再次删除返回 TASK_NOT_FOUND
    assert_eq!(
        service.delete_task(&created.task.id).unwrap_err().code(),
        "TASK_NOT_FOUND"
    );
}

#[test]
fn pending_list_sorting_rules() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let now = now_ms();

    let no_due_old = create_task(&db, "无截止-旧").task.id;
    std::thread::sleep(Duration::from_millis(3));
    let no_due_new = create_task(&db, "无截止-新").task.id;

    let mut future_later = create_input("截止-较晚");
    future_later.due_at = Some(now + 10_000_000);
    let future_later = service.create_task(future_later).unwrap().task.id;

    let mut future_soon = create_input("截止-较早");
    future_soon.due_at = Some(now + 5_000_000);
    let future_soon = service.create_task(future_soon).unwrap().task.id;

    let mut overdue_a = create_input("逾期-较早");
    overdue_a.due_at = Some(now - 100_000);
    let overdue_a = service.create_task(overdue_a).unwrap().task.id;

    let mut overdue_b = create_input("逾期-较晚");
    overdue_b.due_at = Some(now - 50_000);
    let overdue_b = service.create_task(overdue_b).unwrap().task.id;

    let ids: Vec<String> = service
        .list_pending()
        .unwrap()
        .into_iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(
        ids,
        vec![
            overdue_a,
            overdue_b,
            future_soon,
            future_later,
            no_due_new,
            no_due_old
        ]
    );
}

#[test]
fn summary_contains_step_and_note_progress() {
    let (_dir, db) = test_db();
    let task_id = create_task(&db, "带步骤任务").task.id;
    let s1 = add_step(&db, &task_id, "步骤一");
    add_step(&db, &task_id, "步骤二");
    StepService::new(db.clone())
        .set_step_completed(&s1.id, true)
        .unwrap();
    add_note(&db, &task_id, "过程记录");

    let list: Vec<TaskSummary> = TaskService::new(db.clone()).list_pending().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].step_total, 2);
    assert_eq!(list[0].step_completed, 1);
    assert_eq!(list[0].note_count, 1);
}

// ---------------------------------------------------------------------------
// 说明记录
// ---------------------------------------------------------------------------

#[test]
fn notes_crud_ordering_and_events() {
    let (_dir, db) = test_db();
    let service = NoteService::new(db.clone());
    let task_id = create_task(&db, "记录过程").task.id;

    let first = add_note(&db, &task_id, "  第一条  ");
    assert_eq!(first.content, "第一条");
    std::thread::sleep(Duration::from_millis(3));
    let second = add_note(&db, &task_id, "第二条");

    let notes = service.list_notes(&task_id).unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].id, first.id);
    assert_eq!(notes[1].id, second.id);

    // 空内容不允许
    assert!(matches!(
        service.add_note(&task_id, "   ").unwrap_err(),
        AppError::InvalidInput(_)
    ));
    // 更新不存在的说明
    let err = service.update_note("missing", "x").unwrap_err();
    assert_eq!(err.code(), "NOTE_NOT_FOUND");

    let updated = service.update_note(&second.id, "第二条（已修订）").unwrap();
    assert_eq!(updated.content, "第二条（已修订）");
    assert!(updated.updated_at >= second.updated_at);

    service.delete_note(&first.id).unwrap();
    let notes = service.list_notes(&task_id).unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].id, second.id);

    let detail = TaskService::new(db.clone()).get_task(&task_id).unwrap();
    let types = event_types(&detail);
    assert_eq!(
        types,
        vec![
            "TASK_CREATED",
            "NOTE_ADDED",
            "NOTE_ADDED",
            "NOTE_UPDATED",
            "NOTE_DELETED"
        ]
    );

    // 任务重开后说明完整保留
    TaskService::new(db.clone())
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: task_id.clone(),
            completion_note: None,
        })
        .unwrap();
    let reopened = TaskService::new(db.clone()).reopen_task(&task_id).unwrap();
    assert_eq!(reopened.notes.len(), 1);
    assert_eq!(reopened.notes[0].content, "第二条（已修订）");
}

// ---------------------------------------------------------------------------
// 步骤
// ---------------------------------------------------------------------------

#[test]
fn steps_crud_toggle_reorder_and_events() {
    let (_dir, db) = test_db();
    let service = StepService::new(db.clone());
    let task_id = create_task(&db, "多步骤任务").task.id;

    let s1 = add_step(&db, &task_id, "第一步");
    let s2 = add_step(&db, &task_id, "第二步");
    let s3 = add_step(&db, &task_id, "第三步");
    assert_eq!((s1.sort_order, s2.sort_order, s3.sort_order), (0, 1, 2));

    let done = service.set_step_completed(&s1.id, true).unwrap();
    assert!(done.is_completed);
    assert!(done.completed_at.is_some());
    // 幂等：重复勾选不改变
    let again = service.set_step_completed(&s1.id, true).unwrap();
    assert_eq!(again.completed_at, done.completed_at);
    let undone = service.set_step_completed(&s1.id, false).unwrap();
    assert!(!undone.is_completed);
    assert!(undone.completed_at.is_none());

    let renamed = service.update_step(&s2.id, "第二步（修订）").unwrap();
    assert_eq!(renamed.title, "第二步（修订）");
    assert!(matches!(
        service.update_step(&s2.id, " ").unwrap_err(),
        AppError::InvalidInput(_)
    ));

    // 调整顺序
    service
        .reorder_steps(&task_id, &[s3.id.clone(), s1.id.clone(), s2.id.clone()])
        .unwrap();
    let detail = TaskService::new(db.clone()).get_task(&task_id).unwrap();
    let order: Vec<&str> = detail.steps.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(order, vec![s3.id.as_str(), s1.id.as_str(), s2.id.as_str()]);
    let orders: Vec<i64> = detail.steps.iter().map(|s| s.sort_order).collect();
    assert_eq!(orders, vec![0, 1, 2]);

    // 非法重排：缺项 / 重复 / 包含其他任务步骤
    assert!(matches!(
        service
            .reorder_steps(&task_id, &[s3.id.clone(), s1.id.clone()])
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));
    assert!(matches!(
        service
            .reorder_steps(&task_id, &[s3.id.clone(), s1.id.clone(), s1.id.clone()])
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));
    assert!(matches!(
        service
            .reorder_steps(&task_id, &[s3.id.clone(), s1.id.clone(), "other".into()])
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));

    service.delete_step(&s3.id).unwrap();
    let detail = TaskService::new(db.clone()).get_task(&task_id).unwrap();
    assert_eq!(detail.steps.len(), 2);
    assert_eq!(
        detail.steps[0].id, s1.id,
        "删除后剩余步骤保持原有相对顺序"
    );

    let types = event_types(&detail);
    for expected in [
        "STEP_ADDED",
        "STEP_COMPLETED",
        "STEP_UNCOMPLETED",
        "STEP_UPDATED",
        "STEP_DELETED",
    ] {
        assert!(types.contains(&expected.to_string()), "缺少事件 {expected}");
    }
}

// ---------------------------------------------------------------------------
// 模板
// ---------------------------------------------------------------------------

fn step_inputs(titles: &[&str]) -> Vec<TemplateStepInput> {
    titles
        .iter()
        .map(|t| TemplateStepInput {
            id: None,
            title: t.to_string(),
        })
        .collect()
}

#[test]
fn template_crud_and_step_sync() {
    let (_dir, db) = test_db();
    let service = TemplateService::new(db.clone());

    assert!(matches!(
        service
            .create_template(CreateTemplateInput {
                workspace_id: "ws".into(),
                name: " ".into(),
                description: None,
                steps: vec![],
            })
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));

    let created = service
        .create_template(CreateTemplateInput {
            workspace_id: "ws".into(),
            name: "版本发布".into(),
            description: Some("发布流程".into()),
            steps: step_inputs(&["打包", "测试", "上线"]),
        })
        .unwrap();
    assert_eq!(created.steps.len(), 3);
    assert_eq!(created.steps[0].title, "打包");
    assert_eq!(created.steps[2].sort_order, 2);

    let list = service.list_templates().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].steps.len(), 3);

    // 同步步骤：保留第一个（改标题并移到末尾的第一步位置），删除另外两个，新增一个
    let keep_id = created.steps[0].id.clone();
    let updated = service
        .update_template(UpdateTemplateInput {
            workspace_id: "ws".into(),
            id: created.id.clone(),
            name: Some("版本发布 v2".into()),
            description: Some("新的说明".into()),
            steps: Some(vec![
                TemplateStepInput {
                    id: Some(keep_id.clone()),
                    title: "打包并校验".into(),
                },
                TemplateStepInput {
                    id: None,
                    title: "上线".into(),
                },
            ]),
        })
        .unwrap();
    assert_eq!(updated.name, "版本发布 v2");
    assert_eq!(updated.description, "新的说明");
    assert_eq!(updated.steps.len(), 2);
    assert_eq!(updated.steps[0].id, keep_id);
    assert_eq!(updated.steps[0].title, "打包并校验");
    assert_eq!(updated.steps[1].title, "上线");
    assert_eq!(updated.steps[1].sort_order, 1);

    // 不存在的步骤 ID 被拒绝
    assert!(matches!(
        service
            .update_template(UpdateTemplateInput {
                workspace_id: "ws".into(),
                id: created.id.clone(),
                name: None,
                description: None,
                steps: Some(vec![TemplateStepInput {
                    id: Some("missing".into()),
                    title: "x".into(),
                }]),
            })
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));

    service.delete_template(&created.id).unwrap();
    assert!(service.list_templates().unwrap().is_empty());
    assert_eq!(
        service.get_template(&created.id).unwrap_err().code(),
        "TEMPLATE_NOT_FOUND"
    );
    assert_eq!(
        service
            .delete_template(&created.id)
            .unwrap_err()
            .code(),
        "TEMPLATE_NOT_FOUND"
    );
}

#[test]
fn create_task_from_template_copies_steps_and_is_independent() {
    let (_dir, db) = test_db();
    let templates = TemplateService::new(db.clone());
    let tasks = TaskService::new(db.clone());

    let template = templates
        .create_template(CreateTemplateInput {
            workspace_id: "ws".into(),
            name: "上线检查".into(),
            description: Some("模板默认说明".into()),
            steps: step_inputs(&["备份数据库", "部署新版本", "冒烟测试"]),
        })
        .unwrap();

    let detail = templates
        .create_task_from_template(CreateTaskFromTemplateInput {
            workspace_id: "ws".into(),
            template_id: template.id.clone(),
            title: None,
            description: None,
            due_at: None,
            reminder_at: None,
            priority: Some(1),
            completed_step_ids: vec![template.steps[0].id.clone()],
            group_id: None,
            current_action: None,
        })
        .unwrap();

    assert_eq!(detail.task.title, "上线检查");
    assert_eq!(detail.task.description, "模板默认说明");
    assert_eq!(detail.task.template_id.as_deref(), Some(template.id.as_str()));
    assert_eq!(detail.task.priority, 1);
    assert_eq!(detail.steps.len(), 3);
    assert_eq!(detail.steps[0].title, "备份数据库");
    assert!(detail.steps[0].is_completed);
    assert!(detail.steps[0].completed_at.is_some());
    assert!(!detail.steps[1].is_completed);
    assert!(detail.steps[1].completed_at.is_none());
    // 任务步骤拥有独立 ID，不复用模板步骤 ID
    assert_ne!(detail.steps[0].id, template.steps[0].id);

    // 修改模板不影响已创建任务
    templates
        .update_template(UpdateTemplateInput {
            workspace_id: "ws".into(),
            id: template.id.clone(),
            name: Some("改名后的模板".into()),
            description: None,
            steps: Some(vec![TemplateStepInput {
                id: None,
                title: "完全不同的步骤".into(),
            }]),
        })
        .unwrap();
    let after_update = tasks.get_task(&detail.task.id).unwrap();
    assert_eq!(after_update.steps.len(), 3);
    assert_eq!(after_update.steps[1].title, "部署新版本");

    // 删除模板不影响已有任务
    templates.delete_template(&template.id).unwrap();
    let after_delete = tasks.get_task(&detail.task.id).unwrap();
    assert_eq!(after_delete.task.template_id.as_deref(), Some(template.id.as_str()));
    assert_eq!(after_delete.steps.len(), 3);

    // 删除后的模板不能再创建任务
    let err = templates
        .create_task_from_template(CreateTaskFromTemplateInput {
            workspace_id: "ws".into(),
            template_id: template.id.clone(),
            title: Some("新任务".into()),
            description: None,
            due_at: None,
            reminder_at: None,
            priority: None,
            completed_step_ids: vec![],
            group_id: None,
            current_action: None,
        })
        .unwrap_err();
    assert_eq!(err.code(), "TEMPLATE_NOT_FOUND");
}

// ---------------------------------------------------------------------------
// 搜索
// ---------------------------------------------------------------------------

fn seed_search_data(db: &Arc<WorkspaceDb>) -> (String, String, String) {
    let tasks = TaskService::new(db.clone());
    let notes = NoteService::new(db.clone());
    let steps = StepService::new(db.clone());

    let mut input = create_input("Write weekly report");
    input.description = Some("quarterly numbers summary".into());
    let t1 = tasks.create_task(input).unwrap();
    notes.add_note(&t1.task.id, "call Alice about budget").unwrap();
    steps.add_step(&t1.task.id, "collect invoices").unwrap();
    tasks
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: t1.task.id.clone(),
            completion_note: Some("submitted to manager".into()),
        })
        .unwrap();

    let t2 = tasks.create_task(create_input("Fix login bug")).unwrap();

    let mut input = create_input("Write weekly report draft");
    input.description = Some("another document".into());
    let t3 = tasks.create_task(input).unwrap();
    tasks
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: t3.task.id.clone(),
            completion_note: Some("final draft saved".into()),
        })
        .unwrap();

    (t1.task.id, t2.task.id, t3.task.id)
}

#[test]
fn search_title_notes_completion_and_fields() {
    let (_dir, db) = test_db();
    let (t1, _t2, t3) = seed_search_data(&db);

    // 标题搜索：命中两个任务
    let results = search(&db, "report", SearchStatus::All, SearchFields::Title);
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|r| r.matched_field == "title"));
    assert!(results.iter().all(|r| r.snippet.contains("report")));
    assert!(results.iter().any(|r| r.task_id == t1));

    // FTS 前缀匹配
    let results = search(&db, "rep", SearchStatus::All, SearchFields::Title);
    assert_eq!(results.len(), 2);

    // 只搜标题时不应命中说明
    assert!(!search(&db, "budget", SearchStatus::All, SearchFields::Title)
        .iter()
        .any(|r| r.task_id == t1));

    // 说明/过程记录/完成说明
    let results = search(&db, "budget", SearchStatus::All, SearchFields::Notes);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "notes");
    assert!(results[0].snippet.contains("budget"));

    let results = search(&db, "quarterly", SearchStatus::All, SearchFields::Notes);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "description");

    let results = search(&db, "manager", SearchStatus::All, SearchFields::Notes);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "completion_note");

    // 步骤只在「全部」范围中
    assert!(search(&db, "invoices", SearchStatus::All, SearchFields::Notes).is_empty());
    let results = search(&db, "invoices", SearchStatus::All, SearchFields::All);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "steps");

    // 多词 AND
    let results = search(&db, "weekly numbers", SearchStatus::All, SearchFields::All);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].task_id, t1);

    // 无结果
    assert!(search(&db, "nonexistentword", SearchStatus::All, SearchFields::All).is_empty());
    assert!(search(&db, "   ", SearchStatus::All, SearchFields::All).is_empty());

    // 状态过滤：t1 与 t3 均已完成，「draft」仅命中 t3
    let completed: Vec<String> = search(&db, "draft", SearchStatus::Completed, SearchFields::Title)
        .into_iter()
        .map(|r| r.task_id)
        .collect();
    assert_eq!(completed, vec![t3.clone()]);
    assert!(search(&db, "report", SearchStatus::Pending, SearchFields::Title).is_empty());
    let all = search(&db, "report", SearchStatus::All, SearchFields::Title);
    assert_eq!(all.len(), 2);
    assert!(all.iter().any(|r| r.task_id == t1));
    assert!(all.iter().any(|r| r.task_id == t3));
}

#[test]
fn search_chinese_substring() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let notes = NoteService::new(db.clone());
    let steps = StepService::new(db.clone());

    let mut input = create_input("完成季度报告");
    input.description = Some("包含销售数据".into());
    let task = tasks.create_task(input).unwrap();
    notes
        .add_note(&task.task.id, "联系王经理确认预算")
        .unwrap();
    steps.add_step(&task.task.id, "整理发票").unwrap();
    tasks
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: task.task.id.clone(),
            completion_note: Some("已发送给老板".into()),
        })
        .unwrap();

    let results = search(&db, "季度", SearchStatus::All, SearchFields::Title);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "title");
    assert!(results[0].snippet.contains("季度"));

    let results = search(&db, "销售数据", SearchStatus::All, SearchFields::Notes);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "description");

    let results = search(&db, "王经理", SearchStatus::All, SearchFields::Notes);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "notes");

    let results = search(&db, "老板", SearchStatus::All, SearchFields::Notes);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "completion_note");

    let results = search(&db, "发票", SearchStatus::All, SearchFields::All);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].matched_field, "steps");

    assert!(search(&db, "发票", SearchStatus::All, SearchFields::Notes).is_empty());
    assert!(search(&db, "不存在的词", SearchStatus::All, SearchFields::All).is_empty());
}

#[test]
fn search_index_stays_in_sync_with_mutations() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let notes = NoteService::new(db.clone());
    let steps = StepService::new(db.clone());

    let task = tasks.create_task(create_input("alpha 主题")).unwrap();
    let note = notes.add_note(&task.task.id, "beta 说明").unwrap();
    let step = steps.add_step(&task.task.id, "gamma 步骤").unwrap();

    assert_eq!(search(&db, "alpha", SearchStatus::All, SearchFields::Title).len(), 1);
    assert_eq!(search(&db, "beta", SearchStatus::All, SearchFields::Notes).len(), 1);
    assert_eq!(search(&db, "gamma", SearchStatus::All, SearchFields::All).len(), 1);

    // 更新标题
    tasks
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: task.task.id.clone(),
            title: Some("delta 标题".into()),
            description: None,
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert!(search(&db, "alpha", SearchStatus::All, SearchFields::All).is_empty());
    assert_eq!(search(&db, "delta", SearchStatus::All, SearchFields::Title).len(), 1);

    // 更新说明
    notes.update_note(&note.id, "epsilon 修订").unwrap();
    assert!(search(&db, "beta", SearchStatus::All, SearchFields::All).is_empty());
    assert_eq!(search(&db, "epsilon", SearchStatus::All, SearchFields::Notes).len(), 1);

    // 更新步骤
    steps.update_step(&step.id, "zeta 步骤").unwrap();
    assert!(search(&db, "gamma", SearchStatus::All, SearchFields::All).is_empty());
    assert_eq!(search(&db, "zeta", SearchStatus::All, SearchFields::All).len(), 1);

    // 删除步骤 / 删除说明
    steps.delete_step(&step.id).unwrap();
    assert!(search(&db, "zeta", SearchStatus::All, SearchFields::All).is_empty());
    notes.delete_note(&note.id).unwrap();
    assert!(search(&db, "epsilon", SearchStatus::All, SearchFields::All).is_empty());

    // 完成说明进入索引
    tasks
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: task.task.id.clone(),
            completion_note: Some("theta 总结".into()),
        })
        .unwrap();
    assert_eq!(search(&db, "theta", SearchStatus::All, SearchFields::Notes).len(), 1);
    // 编辑完成说明后同步
    tasks
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: task.task.id.clone(),
            title: None,
            description: None,
            priority: None,
            due_at: None,
            completion_note: Some("iota 总结".into()),
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert!(search(&db, "theta", SearchStatus::All, SearchFields::All).is_empty());
    assert_eq!(search(&db, "iota", SearchStatus::All, SearchFields::Notes).len(), 1);

    // 删除任务后不可搜索，且索引条目被移除
    tasks.delete_task(&task.task.id).unwrap();
    assert!(search(&db, "iota", SearchStatus::All, SearchFields::All).is_empty());
    let fts_count: i64 = db
        .with_conn(|conn| {
            let count: i64 = conn.query_row("SELECT COUNT(*) FROM task_fts", [], |r| r.get(0))?;
            Ok(count)
        })
        .unwrap();
    assert_eq!(fts_count, 0);
}

#[test]
fn search_pagination_and_special_characters() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    for i in 0..5 {
        tasks
            .create_task(create_input(&format!("pagematch item {i}")))
            .unwrap();
    }
    let run = |limit: u32, offset: u32| {
        SearchService::new(db.clone())
            .search(SearchQuery {
                workspace_id: "ws".into(),
                keyword: "pagematch".into(),
                status: SearchStatus::All,
                fields: SearchFields::Title,
                limit,
                offset,
            })
            .unwrap()
    };
    assert_eq!(run(2, 0).len(), 2);
    assert_eq!(run(2, 2).len(), 2);
    assert_eq!(run(2, 4).len(), 1);
    assert_eq!(run(2, 10).len(), 0);

    // 特殊字符不应导致 SQL 错误或注入
    for keyword in ["\"", "*", "AND OR NOT", "100%", "a_b", "'; DROP TABLE tasks; --", "()"] {
        let _ = search(&db, keyword, SearchStatus::All, SearchFields::All);
    }
    // LIKE 通配符按字面匹配
    let mut input = create_input("100% 完成");
    input.description = Some("a_b 标识".into());
    tasks.create_task(input).unwrap();
    assert_eq!(search(&db, "100%", SearchStatus::All, SearchFields::Title).len(), 1);
    assert_eq!(search(&db, "a_b", SearchStatus::All, SearchFields::Notes).len(), 1);
    // 数据库中任务表仍然存在
    assert_eq!(tasks.list_pending().unwrap().len(), 6);
}

// ---------------------------------------------------------------------------
// 提醒
// ---------------------------------------------------------------------------

#[test]
fn reminder_lifecycle_and_events() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let reminders = ReminderService::new(db.clone());
    let task_id = create_task(&db, "带提醒任务").task.id;

    // 过去时间被拒绝
    let err = reminders.create_reminder(&task_id, now_ms() - 1).unwrap_err();
    assert_eq!(err.code(), "REMINDER_INVALID_TIME");

    let at = now_ms() + 60_000;
    let reminder = reminders.create_reminder(&task_id, at).unwrap();
    assert_eq!(reminder.status, REMINDER_PENDING);
    assert_eq!(reminder.remind_at, at);

    // 已有待提醒时禁止重复创建
    assert!(matches!(
        reminders.create_reminder(&task_id, at + 1000).unwrap_err(),
        AppError::InvalidInput(_)
    ));
    assert!(reminders.create_reminder("missing-task", at).is_err());

    // 修改提醒时间
    let updated = reminders.update_reminder(&reminder.id, at + 5000).unwrap();
    assert_eq!(updated.id, reminder.id);
    assert_eq!(updated.remind_at, at + 5000);
    assert_eq!(updated.status, REMINDER_PENDING);

    // 取消提醒
    reminders.cancel_reminder(&task_id).unwrap();
    let detail = tasks.get_task(&task_id).unwrap();
    assert_eq!(detail.reminder.as_ref().unwrap().status, REMINDER_CANCELLED);
    // 已取消后再次取消是幂等的
    reminders.cancel_reminder(&task_id).unwrap();

    // 取消后再次创建：复用同一记录重新激活
    let recreated = reminders.create_reminder(&task_id, at + 9000).unwrap();
    assert_eq!(recreated.id, reminder.id);
    assert_eq!(recreated.status, REMINDER_PENDING);
    assert!(recreated.notified_at.is_none());

    let detail = tasks.get_task(&task_id).unwrap();
    let types = event_types(&detail);
    for expected in [
        "TASK_CREATED",
        "REMINDER_CREATED",
        "REMINDER_UPDATED",
        "REMINDER_CANCELLED",
    ] {
        assert!(types.contains(&expected.to_string()), "缺少事件 {expected}");
    }

    // 完成任务自动取消未触发提醒
    tasks
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: task_id.clone(),
            completion_note: None,
        })
        .unwrap();
    let detail = tasks.get_task(&task_id).unwrap();
    assert_eq!(detail.reminder.as_ref().unwrap().status, REMINDER_CANCELLED);
    let cancel_event = detail
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "REMINDER_CANCELLED")
        .unwrap();
    assert_eq!(cancel_event.payload["reason"], "task_completed");

    // 已完成任务不能创建 / 修改提醒
    assert_eq!(
        reminders.create_reminder(&task_id, now_ms() + 60_000).unwrap_err().code(),
        "TASK_ALREADY_COMPLETED"
    );
    assert_eq!(
        reminders.update_reminder(&reminder.id, now_ms() + 60_000).unwrap_err().code(),
        "TASK_ALREADY_COMPLETED"
    );

    // 重新打开不自动恢复旧提醒
    tasks.reopen_task(&task_id).unwrap();
    let detail = tasks.get_task(&task_id).unwrap();
    assert_eq!(detail.reminder.as_ref().unwrap().status, REMINDER_CANCELLED);
}

#[test]
fn reminder_due_claim_is_idempotent() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let reminders = ReminderService::new(db.clone());
    let task_id = create_task(&db, "到期提醒任务").task.id;

    let at = now_ms() + 60_000;
    let reminder = reminders.create_reminder(&task_id, at).unwrap();
    assert!(reminders.get_due_reminders(at - 1).unwrap().is_empty());

    // 到期但未认领前可查询到
    assert_eq!(reminders.get_due_reminders(at).unwrap().len(), 1);

    let claimed: Vec<(Reminder, String)> = reminders.claim_due_reminders(at).unwrap();
    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed[0].0.id, reminder.id);
    assert_eq!(claimed[0].0.status, REMINDER_FIRED);
    assert_eq!(claimed[0].0.notified_at, Some(at));
    assert_eq!(claimed[0].1, "到期提醒任务");

    // 防重复：再次认领不会返回同一条
    assert!(reminders.claim_due_reminders(at).unwrap().is_empty());
    assert!(reminders.claim_due_reminders(at + 10_000).unwrap().is_empty());
    assert!(reminders.get_due_reminders(at + 10_000).unwrap().is_empty());

    let detail = tasks.get_task(&task_id).unwrap();
    assert_eq!(detail.reminder.as_ref().unwrap().status, REMINDER_FIRED);

    // 已触发后 mark_notified 不会重复修改
    reminders.mark_notified(&reminder.id).unwrap();
    let detail = tasks.get_task(&task_id).unwrap();
    assert_eq!(detail.reminder.as_ref().unwrap().notified_at, Some(at));
    assert_eq!(
        reminders.mark_notified("missing").unwrap_err().code(),
        "REMINDER_NOT_FOUND"
    );
}

#[test]
fn reminder_mark_notified_marks_pending_fired() {
    let (_dir, db) = test_db();
    let reminders = ReminderService::new(db.clone());
    let task_id = create_task(&db, "手动标记").task.id;
    let reminder = reminders.create_reminder(&task_id, now_ms() + 60_000).unwrap();
    reminders.mark_notified(&reminder.id).unwrap();
    let detail = TaskService::new(db.clone()).get_task(&task_id).unwrap();
    let r = detail.reminder.unwrap();
    assert_eq!(r.status, REMINDER_FIRED);
    assert!(r.notified_at.is_some());
}

// ---------------------------------------------------------------------------
// 序列化兼容（前后端接口）
// ---------------------------------------------------------------------------

#[test]
fn update_input_distinguishes_missing_and_null_due_at() {
    let missing: UpdateTaskInput =
        serde_json::from_str(r#"{"workspaceId":"w","id":"t"}"#).unwrap();
    assert!(missing.due_at.is_none());

    let cleared: UpdateTaskInput =
        serde_json::from_str(r#"{"workspaceId":"w","id":"t","dueAt":null}"#).unwrap();
    assert_eq!(cleared.due_at, Some(None));

    let set: UpdateTaskInput =
        serde_json::from_str(r#"{"workspaceId":"w","id":"t","dueAt":1798300000000}"#).unwrap();
    assert_eq!(set.due_at, Some(Some(1798300000000)));
}

#[test]
fn search_query_defaults_and_enum_names() {
    let query: SearchQuery =
        serde_json::from_str(r#"{"workspaceId":"w","keyword":"abc"}"#).unwrap();
    assert_eq!(query.status, SearchStatus::All);
    assert_eq!(query.fields, SearchFields::All);
    assert_eq!(query.limit, 50);
    assert_eq!(query.offset, 0);

    let query: SearchQuery = serde_json::from_str(
        r#"{"workspaceId":"w","keyword":"abc","status":"pending","fields":"title","limit":10,"offset":20}"#,
    )
    .unwrap();
    assert_eq!(query.status, SearchStatus::Pending);
    assert_eq!(query.fields, SearchFields::Title);
    assert_eq!(query.limit, 10);
    assert_eq!(query.offset, 20);
}

// ---------------------------------------------------------------------------
// 工作空间管理
// ---------------------------------------------------------------------------

fn test_manager() -> (TempDir, TempDir, Arc<WorkspaceManager>) {
    let config = tempfile::tempdir().unwrap();
    let data = tempfile::tempdir().unwrap();
    let manager = WorkspaceManager::new(config.path().to_path_buf()).unwrap();
    (config, data, manager)
}

#[test]
fn workspace_create_list_and_isolate_data() {
    let (config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();

    let a = manager.create_workspace("Company_A", &parent).unwrap();
    let b = manager.create_workspace("Company_B", &parent).unwrap();
    assert_ne!(a.id, b.id);
    assert!(a.is_open && a.is_default);
    assert_eq!(a.status, "ok");
    assert_eq!(b.status, "ok");
    assert!(b.is_open);
    assert!(!b.is_default);

    // 目录结构：Company_A/workspace.db + workspace.json
    let a_dir = std::path::PathBuf::from(&a.workspace_path);
    assert!(a_dir.join("workspace.db").exists());
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(a_dir.join("workspace.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["id"], a.id.as_str());
    assert_eq!(manifest["name"], "Company_A");
    assert_eq!(manifest["database"], "workspace.db");
    assert_eq!(manifest["version"], 1);

    // 注册表文件落盘
    let registry_path = config.path().join("workspaces.json");
    let registry: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(registry_path).unwrap()).unwrap();
    assert_eq!(registry["version"], 1);
    assert_eq!(registry["default_workspace_id"], a.id.as_str());
    assert_eq!(registry["workspaces"].as_array().unwrap().len(), 2);

    // 数据隔离
    let task_a = TaskService::new(manager.get_open_db(&a.id).unwrap())
        .create_task(create_input("A 的任务"))
        .unwrap();
    assert_eq!(
        TaskService::new(manager.get_open_db(&b.id).unwrap())
            .list_pending()
            .unwrap()
            .len(),
        0
    );
    let task_b = TaskService::new(manager.get_open_db(&b.id).unwrap())
        .create_task(create_input("B 的任务"))
        .unwrap();
    let list_a = TaskService::new(manager.get_open_db(&a.id).unwrap())
        .list_pending()
        .unwrap();
    assert_eq!(list_a.len(), 1);
    assert_eq!(list_a[0].id, task_a.task.id);
    let list_b = TaskService::new(manager.get_open_db(&b.id).unwrap())
        .list_pending()
        .unwrap();
    assert_eq!(list_b.len(), 1);
    assert_eq!(list_b[0].id, task_b.task.id);

    // 空名称、非法字符、重名
    assert!(matches!(
        manager.create_workspace("   ", &parent).unwrap_err(),
        AppError::InvalidInput(_)
    ));
    assert!(matches!(
        manager.create_workspace("bad/name", &parent).unwrap_err(),
        AppError::InvalidInput(_)
    ));
    assert_eq!(
        manager.create_workspace("company_a", &parent).unwrap_err().code(),
        "WORKSPACE_NAME_DUPLICATE"
    );

    // 目标目录已存在且非空
    let occupied = data.path().join("Occupied");
    std::fs::create_dir_all(&occupied).unwrap();
    std::fs::write(occupied.join("readme.txt"), "x").unwrap();
    assert_eq!(
        manager.create_workspace("Occupied", &parent).unwrap_err().code(),
        "WORKSPACE_PATH_IN_USE"
    );
}

#[test]
fn workspace_state_persists_across_restart() {
    let (config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let a = manager.create_workspace("Persisted", &parent).unwrap();
    TaskService::new(manager.get_open_db(&a.id).unwrap())
        .create_task(create_input("重启后还在"))
        .unwrap();
    drop(manager);

    let manager = WorkspaceManager::new(config.path().to_path_buf()).unwrap();
    let list = manager.list_workspaces().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, a.id);
    assert!(!list[0].is_open, "重启后尚未打开工作空间");
    assert!(list[0].is_default);
    assert_eq!(list[0].status, "ok");

    // 默认工作空间未打开时返回 WORKSPACE_NOT_OPEN
    match manager.get_open_db(&a.id) {
        Ok(_) => panic!("未打开的工作空间不应返回数据库"),
        Err(err) => assert_eq!(err.code(), "WORKSPACE_NOT_OPEN"),
    }
    let opened = manager.open_workspace(&a.id).unwrap();
    assert!(opened.is_open);
    let tasks = TaskService::new(manager.get_open_db(&a.id).unwrap())
        .list_pending()
        .unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].title, "重启后还在");

    // 未知 / 非法 ID
    assert_eq!(
        manager.open_workspace(&uuid::Uuid::new_v4().to_string()).unwrap_err().code(),
        "WORKSPACE_NOT_FOUND"
    );
    assert!(matches!(
        manager.open_workspace("not-a-uuid").unwrap_err(),
        AppError::InvalidInput(_)
    ));
}

#[test]
fn workspace_missing_path_keeps_registration_and_supports_relocate() {
    let (config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let a = manager.create_workspace("MoveMe", &parent).unwrap();
    let task_id = TaskService::new(manager.get_open_db(&a.id).unwrap())
        .create_task(create_input("搬家任务"))
        .unwrap()
        .task
        .id;
    manager.close_workspace(&a.id).unwrap();

    // 移动目录到新位置（模拟用户手动移动工作空间）
    let moved_parent = data.path().join("moved");
    std::fs::create_dir_all(&moved_parent).unwrap();
    let moved_dir = moved_parent.join("MoveMe");
    std::fs::rename(&a.workspace_path, &moved_dir).unwrap();

    // 路径不存在时注册信息不会丢失
    let list = manager.list_workspaces().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].status, "missing");
    assert!(!list[0].is_open);
    assert_eq!(
        manager.open_workspace(&a.id).unwrap_err().code(),
        "WORKSPACE_PATH_MISSING"
    );

    // 重新定位到移动后的目录
    let relocated = manager
        .relocate_workspace(&a.id, &moved_dir.to_string_lossy())
        .unwrap();
    assert_eq!(relocated.status, "ok");
    assert_eq!(
        std::fs::canonicalize(&relocated.workspace_path).unwrap(),
        std::fs::canonicalize(&moved_dir).unwrap()
    );

    manager.open_workspace(&a.id).unwrap();
    let detail = TaskService::new(manager.get_open_db(&a.id).unwrap())
        .get_task(&task_id)
        .unwrap();
    assert_eq!(detail.task.title, "搬家任务");

    // 打开状态下禁止重定位
    assert_eq!(
        manager.relocate_workspace(&a.id, &moved_dir.to_string_lossy()).unwrap_err().code(),
        "WORKSPACE_IN_USE"
    );
    manager.close_workspace(&a.id).unwrap();

    // 重定位到不含数据库的目录被拒绝
    let empty = data.path().join("empty-target");
    std::fs::create_dir_all(&empty).unwrap();
    assert_eq!(
        manager.relocate_workspace(&a.id, &empty.to_string_lossy()).unwrap_err().code(),
        "WORKSPACE_PATH_MISSING"
    );

    // 重定位到其他工作空间已占用的数据库路径被拒绝
    // （先做注册表路径冲突检查，避免打开并修改其他工作空间的数据库）
    let b = manager.create_workspace("Other", &parent).unwrap();
    manager.close_workspace(&b.id).unwrap();
    assert_eq!(
        manager.relocate_workspace(&a.id, &b.workspace_path).unwrap_err().code(),
        "WORKSPACE_PATH_IN_USE"
    );

    // 重启后注册表仍指向更新后的路径
    drop(manager);
    let manager = WorkspaceManager::new(config.path().to_path_buf()).unwrap();
    let list = manager.list_workspaces().unwrap();
    let relocated_info = list.iter().find(|w| w.id == a.id).unwrap();
    assert_eq!(relocated_info.status, "ok");
}

#[test]
fn workspace_rename_and_set_default() {
    let (config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let a = manager.create_workspace("OldName", &parent).unwrap();
    let b = manager.create_workspace("Second", &parent).unwrap();

    let renamed = manager.rename_workspace(&a.id, "NewName").unwrap();
    assert_eq!(renamed.name, "NewName");
    // workspace.json 同步
    let manifest: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(std::path::Path::new(&a.workspace_path).join("workspace.json"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(manifest["name"], "NewName");
    // 数据库元数据同步
    let meta_name: String = manager
        .get_open_db(&a.id)
        .unwrap()
        .with_conn(|conn| {
            crate::services::workspace_service::get_meta_value(conn, "workspace_name")?
                .ok_or(AppError::Internal("missing".into()))
        })
        .unwrap();
    assert_eq!(meta_name, "NewName");

    // 重名被拒绝
    assert_eq!(
        manager.rename_workspace(&a.id, "second").unwrap_err().code(),
        "WORKSPACE_NAME_DUPLICATE"
    );
    // 改成自己的名字（大小写变化）允许
    assert_eq!(manager.rename_workspace(&a.id, "newname").unwrap().name, "newname");

    let default = manager.set_default_workspace(&b.id).unwrap();
    assert!(default.is_default);
    assert!(!manager.list_workspaces().unwrap().iter().find(|w| w.id == a.id).unwrap().is_default);

    drop(manager);
    let manager = WorkspaceManager::new(config.path().to_path_buf()).unwrap();
    let list = manager.list_workspaces().unwrap();
    assert_eq!(list.iter().find(|w| w.id == b.id).unwrap().name, "Second");
    assert!(list.iter().find(|w| w.id == b.id).unwrap().is_default);
    assert_eq!(list.iter().find(|w| w.id == a.id).unwrap().name, "newname");
}

#[test]
fn workspace_rejects_corrupt_database_without_overwrite() {
    let (config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let a = manager.create_workspace("CorruptMe", &parent).unwrap();
    manager.close_workspace(&a.id).unwrap();

    // 用垃圾数据覆盖数据库文件
    let db_path = std::path::Path::new(&a.database_path);
    std::fs::write(db_path, b"this is not a sqlite database").unwrap();
    let before = std::fs::read(db_path).unwrap();

    let err = manager.open_workspace(&a.id).unwrap_err();
    assert_eq!(err.code(), "WORKSPACE_DATABASE_ERROR");
    // 不自动覆盖损坏文件
    assert_eq!(std::fs::read(db_path).unwrap(), before);
    let list = manager.list_workspaces().unwrap();
    assert_eq!(list[0].status, "invalid");

    drop(manager);
    let manager = WorkspaceManager::new(config.path().to_path_buf()).unwrap();
    assert_eq!(manager.list_workspaces().unwrap().len(), 1);
}

#[test]
fn workspace_agent_access_toggle_and_agent_read_api() {
    let (_config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let a = manager.create_workspace("AgentWs", &parent).unwrap();
    let task_id = TaskService::new(manager.get_open_db(&a.id).unwrap())
        .create_task(create_input("给 Agent 看的任务"))
        .unwrap()
        .task
        .id;
    NoteService::new(manager.get_open_db(&a.id).unwrap())
        .add_note(&task_id, "过程说明")
        .unwrap();

    let agent = AgentAccess::new(manager.clone());
    assert_eq!(agent.list_workspaces().unwrap().len(), 1);
    assert_eq!(agent.list_tasks(&a.id, crate::agent::AgentTaskStatus::Pending).unwrap().len(), 1);
    let detail = agent.get_task(&a.id, &task_id).unwrap();
    assert_eq!(detail.task.title, "给 Agent 看的任务");
    assert_eq!(agent.get_task_notes(&a.id, &task_id).unwrap().len(), 1);
    assert!(agent.get_task_steps(&a.id, &task_id).unwrap().is_empty());
    assert!(!agent.get_task_events(&a.id, &task_id).unwrap().is_empty());
    let found = agent
        .search_tasks(
            &a.id,
            SearchQuery {
                workspace_id: a.id.clone(),
                keyword: "Agent".into(),
                status: SearchStatus::All,
                fields: SearchFields::All,
                limit: 10,
                offset: 0,
            },
        )
        .unwrap();
    assert_eq!(found.len(), 1);

    // 关闭 Agent 访问
    let updated = manager.set_agent_access(&a.id, false).unwrap();
    assert!(!updated.agent_enabled);
    assert!(agent.list_workspaces().unwrap().is_empty());
    assert_eq!(
        agent.get_task(&a.id, &task_id).unwrap_err().code(),
        "AGENT_ACCESS_DENIED"
    );
    // 正常服务不受影响
    assert!(TaskService::new(manager.get_open_db(&a.id).unwrap())
        .get_task(&task_id)
        .is_ok());

    // 重新开启：状态持久化到数据库
    manager.set_agent_access(&a.id, true).unwrap();
    manager.close_workspace(&a.id).unwrap();
    assert!(manager.list_workspaces().unwrap()[0].agent_enabled);
    assert_eq!(agent.list_workspaces().unwrap().len(), 1);
}

// ---------------------------------------------------------------------------
// 备份与恢复
// ---------------------------------------------------------------------------

#[test]
fn backup_verify_and_restore_roundtrip() {
    let (config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let backups = BackupService::new(manager.clone());
    let backup_dir = tempfile::tempdir().unwrap();

    let a = manager.create_workspace("Company_A", &parent).unwrap();
    let db = manager.get_open_db(&a.id).unwrap();
    let task = TaskService::new(db.clone())
        .create_task(create_input("备份前任务"))
        .unwrap();
    NoteService::new(db.clone())
        .add_note(&task.task.id, "备份前的说明")
        .unwrap();

    // 关闭状态下也能备份，且备份后保持关闭
    manager.close_workspace(&a.id).unwrap();
    let backup = backups
        .backup_workspace(&a.id, &backup_dir.path().to_string_lossy())
        .unwrap();
    assert!(std::path::Path::new(&backup.path).exists());
    let file_name = std::path::Path::new(&backup.path)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    assert!(file_name.starts_with("Company_A_backup_"));
    assert!(file_name.ends_with(".db"));
    assert!(!manager.is_open(&a.id));

    // 校验备份
    let verification = backups.verify_backup(&backup.path).unwrap();
    assert!(verification.valid, "{}", verification.message);
    assert_eq!(verification.workspace_id.as_deref(), Some(a.id.as_str()));
    assert_eq!(verification.workspace_name.as_deref(), Some("Company_A"));
    assert_eq!(verification.schema_version, Some(crate::database::latest_version()));
    assert!(verification.created_at.is_some());

    // 恢复到新目录
    let restore_root = tempfile::tempdir().unwrap();
    let dest = restore_root.path().join("Company_A_restored");
    let restored = backups
        .restore_workspace(&backup.path, &dest.to_string_lossy())
        .unwrap();
    assert_eq!(restored.id, a.id);
    assert_eq!(restored.name, "Company_A");
    assert_eq!(restored.status, "ok");
    assert!(restored.is_open);
    assert!(dest.join("workspace.db").exists());
    assert!(dest.join("workspace.json").exists());

    // 恢复的数据完整
    let restored_db = manager.get_open_db(&a.id).unwrap();
    let restored_task = TaskService::new(restored_db.clone())
        .get_task(&task.task.id)
        .unwrap();
    assert_eq!(restored_task.task.title, "备份前任务");
    assert_eq!(restored_task.notes.len(), 1);
    assert_eq!(restored_task.notes[0].content, "备份前的说明");

    // 注册表指向新路径并持久化
    let registry: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(config.path().join("workspaces.json")).unwrap())
            .unwrap();
    assert_eq!(registry["workspaces"].as_array().unwrap().len(), 1);
    assert_eq!(
        registry["workspaces"][0]["workspace_path"],
        restored.workspace_path.as_str()
    );

    // 再次恢复同一备份到新目录（原工作空间已移动，不产生重复注册）
    let dest2 = restore_root.path().join("Company_A_copy");
    let restored2 = backups
        .restore_workspace(&backup.path, &dest2.to_string_lossy())
        .unwrap();
    assert_eq!(restored2.id, a.id);
    assert_eq!(manager.list_workspaces().unwrap().len(), 1);
}

#[test]
fn verify_rejects_invalid_backup_files() {
    let (_config, _data, manager) = test_manager();
    let backups = BackupService::new(manager);
    let dir = tempfile::tempdir().unwrap();

    let missing = dir.path().join("missing.db");
    let result = backups.verify_backup(&missing.to_string_lossy()).unwrap();
    assert!(!result.valid);

    let garbage = dir.path().join("garbage.db");
    std::fs::write(&garbage, b"not a database").unwrap();
    let result = backups.verify_backup(&garbage.to_string_lossy()).unwrap();
    assert!(!result.valid);

    // 合法 SQLite 数据库但不是 TaskSpace 备份
    let other = dir.path().join("other.db");
    {
        let conn = rusqlite::Connection::open(&other).unwrap();
        conn.execute("CREATE TABLE foo (id INTEGER)", []).unwrap();
    }
    let result = backups.verify_backup(&other.to_string_lossy()).unwrap();
    assert!(!result.valid);
    assert!(result.message.contains("TaskSpace"));

    // 来自更高 Schema 版本的备份应被拒绝
    let future = dir.path().join("future.db");
    {
        let conn = rusqlite::Connection::open(&future).unwrap();
        conn.execute_batch(
            "CREATE TABLE workspace_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE tasks (id TEXT PRIMARY KEY);
             CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, name TEXT NOT NULL, applied_at INTEGER NOT NULL);
             INSERT INTO workspace_meta VALUES ('workspace_id', '2793d682-0a0a-4f0a-9d0a-6f4b0a5c6d7e');
             INSERT INTO workspace_meta VALUES ('workspace_name', 'Future');
             INSERT INTO workspace_meta VALUES ('created_at', '100');
             INSERT INTO schema_migrations VALUES (999, 'future', 0);",
        )
        .unwrap();
    }
    let result = backups.verify_backup(&future.to_string_lossy()).unwrap();
    assert!(!result.valid);
    assert!(result.message.contains("更高版本"));

    // 恢复无效备份返回错误
    let err = backups
        .restore_workspace(&garbage.to_string_lossy(), &dir.path().join("dest").to_string_lossy())
        .unwrap_err();
    assert_eq!(err.code(), "BACKUP_INVALID");
}

#[test]
fn restore_into_other_workspace_path_is_rejected() {
    let (_config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let backups = BackupService::new(manager.clone());
    let backup_dir = tempfile::tempdir().unwrap();

    let a = manager.create_workspace("SourceWs", &parent).unwrap();
    // 让 A 拥有数据库
    let _ = TaskService::new(manager.get_open_db(&a.id).unwrap())
        .create_task(create_input("A"));
    let backup = backups
        .backup_workspace(&a.id, &backup_dir.path().to_string_lossy())
        .unwrap();

    let b = manager.create_workspace("TargetWs", &parent).unwrap();
    // 恢复到 B 所在目录：该目录已有其他工作空间数据，必须拒绝
    let err = backups
        .restore_workspace(&backup.path, &b.workspace_path)
        .unwrap_err();
    assert_eq!(err.code(), "WORKSPACE_PATH_IN_USE");
}

// ---------------------------------------------------------------------------
// V1.1 计划日期与日历
// ---------------------------------------------------------------------------

fn local_today() -> NaiveDate {
    Local::now().date_naive()
}

fn date_with_offset(days: i64) -> String {
    local_today()
        .checked_add_signed(chrono::Duration::days(days))
        .unwrap()
        .format("%Y-%m-%d")
        .to_string()
}

fn local_ms_at(date: &str, hour: u32, minute: u32) -> i64 {
    let d = NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
    Local
        .with_ymd_and_hms(d.year(), d.month(), d.day(), hour, minute, 0)
        .single()
        .unwrap()
        .timestamp_millis()
}

fn create_with(
    db: &Arc<WorkspaceDb>,
    title: &str,
    scheduled: Option<&str>,
    due: Option<i64>,
) -> TaskDetail {
    let mut input = create_input(title);
    input.scheduled_date = scheduled.map(|s| s.to_string());
    input.due_at = due;
    TaskService::new(db.clone()).create_task(input).unwrap()
}

fn query_calendar(db: &Arc<WorkspaceDb>, start: &str, end: &str) -> CalendarRangeResult {
    CalendarService::new(db.clone())
        .get_range(CalendarRangeQuery {
            workspace_id: "ws".into(),
            start_date: start.into(),
            end_date: end.into(),
            include_completed: true,
            include_scheduled: true,
            include_due: true,
        })
        .unwrap()
}

fn find_item<'a>(day: &'a CalendarDaySummary, task_id: &str) -> Option<&'a CalendarTaskItem> {
    day.tasks.iter().find(|item| item.task.id == task_id)
}

#[test]
fn calendar_query_validates_dates_and_range() {
    let (_dir, db) = test_db();
    let service = CalendarService::new(db.clone());
    let query = |start: &str, end: &str| CalendarRangeQuery {
        workspace_id: "ws".into(),
        start_date: start.into(),
        end_date: end.into(),
        include_completed: true,
        include_scheduled: true,
        include_due: true,
    };
    for bad in ["2026-02-30", "2026-1-5", "20260105", "", "abcd-ef-gh"] {
        let err = service.get_range(query(bad, "2026-12-31")).unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)), "bad={bad}");
    }
    let err = service
        .get_range(query("2026-12-31", "2026-12-01"))
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
    let err = service
        .get_range(query("2020-01-01", "2026-01-01"))
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));

    // 跨月范围：起止日均包含，日期连续补齐
    let result = service.get_range(query("2026-11-29", "2026-12-05")).unwrap();
    let dates: Vec<&str> = result.days.iter().map(|d| d.date.as_str()).collect();
    assert_eq!(
        dates,
        vec![
            "2026-11-29",
            "2026-11-30",
            "2026-12-01",
            "2026-12-02",
            "2026-12-03",
            "2026-12-04",
            "2026-12-05",
        ]
    );
}

#[test]
fn calendar_groups_scheduled_due_completed_and_dedupes() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let yesterday = date_with_offset(-1);
    let today = date_with_offset(0);
    let tomorrow = date_with_offset(1);

    let plain = create_with(&db, "无日期", None, None);
    let only_sched = create_with(&db, "仅计划", Some(&today), None);
    let only_due = create_with(&db, "仅截止", None, Some(local_ms_at(&tomorrow, 12, 0)));
    let both = create_with(
        &db,
        "计划且截止",
        Some(&today),
        Some(local_ms_at(&today, 23, 59)),
    );
    let different = create_with(
        &db,
        "不同日期",
        Some(&yesterday),
        Some(local_ms_at(&today, 23, 58)),
    );
    let done = create_with(
        &db,
        "今天完成",
        Some(&today),
        Some(local_ms_at(&today, 23, 57)),
    );
    let done_detail = service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: done.task.id.clone(),
            completion_note: Some("完成".into()),
        })
        .unwrap();
    let deleted = create_with(&db, "已删除", Some(&today), None);
    service.delete_task(&deleted.task.id).unwrap();

    let result = query_calendar(&db, &today, &today);
    assert_eq!(result.days.len(), 1);
    let day = &result.days[0];

    // 无计划、无截止日期的任务不出现在日历格
    assert!(find_item(day, &plain.task.id).is_none());
    // 计划任务出现在计划日期
    let s = find_item(day, &only_sched.task.id).unwrap();
    assert!(s.is_scheduled && !s.is_due_on_date && !s.is_overdue && !s.is_completed_on_date);
    // 同一天计划+截止只出现一次，两个标记都为 true
    let both_items: Vec<_> = day
        .tasks
        .iter()
        .filter(|item| item.task.id == both.task.id)
        .collect();
    assert_eq!(both_items.len(), 1);
    assert!(both_items[0].is_scheduled && both_items[0].is_due_on_date);
    // 计划与截止不同日期时分别显示对应属性
    let diff_today = find_item(day, &different.task.id).unwrap();
    assert!(!diff_today.is_scheduled && diff_today.is_due_on_date);
    let y_day = &query_calendar(&db, &yesterday, &yesterday).days[0];
    let diff_yesterday = find_item(y_day, &different.task.id).unwrap();
    assert!(diff_yesterday.is_scheduled && !diff_yesterday.is_due_on_date);
    // 截止任务按截止日期展示
    assert!(find_item(day, &only_due.task.id).is_none());
    let t_day = &query_calendar(&db, &tomorrow, &tomorrow).days[0];
    assert!(find_item(t_day, &only_due.task.id).unwrap().is_due_on_date);
    // 已完成任务按实际完成日期展示，不再计入计划/截止
    let done_item = find_item(day, &done_detail.task.id).unwrap();
    assert!(done_item.is_completed_on_date && !done_item.is_scheduled && !done_item.is_due_on_date);
    // 软删除任务不显示（任何日期）
    for day_summary in &query_calendar(&db, &yesterday, &tomorrow).days {
        assert!(day_summary
            .tasks
            .iter()
            .all(|item| item.task.id != deleted.task.id));
    }

    // 每日统计口径
    assert_eq!(day.completed_count, 1);
    assert_eq!(day.scheduled_count, 2); // only_sched + both
    assert_eq!(day.due_count, 2); // both + different
    assert_eq!(
        day.overdue_count,
        day.tasks.iter().filter(|item| item.is_overdue).count() as u32
    );
    assert_eq!(y_day.scheduled_count, 1);

    // 筛选：隐藏计划类别时，同一天另有截止属性的任务仍作为截止任务出现
    let due_only = CalendarService::new(db.clone())
        .get_range(CalendarRangeQuery {
            workspace_id: "ws".into(),
            start_date: today.clone(),
            end_date: today.clone(),
            include_completed: false,
            include_scheduled: false,
            include_due: true,
        })
        .unwrap();
    let filtered_day = &due_only.days[0];
    assert!(find_item(filtered_day, &only_sched.task.id).is_none());
    assert!(find_item(filtered_day, &done_detail.task.id).is_none());
    let both_due = find_item(filtered_day, &both.task.id).unwrap();
    assert!(!both_due.is_scheduled && both_due.is_due_on_date);
    assert_eq!(filtered_day.scheduled_count, 0);
    assert_eq!(filtered_day.due_count, 2);
    assert_eq!(filtered_day.completed_count, 0);
    assert!(due_only.past_unfinished.is_empty());
}

#[test]
fn calendar_overdue_and_past_unfinished() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let yesterday = date_with_offset(-1);
    let today = date_with_offset(0);
    let overdue_due = local_ms_at(&yesterday, 12, 0);
    let overdue = create_with(&db, "逾期任务", Some(&yesterday), Some(overdue_due));
    let done = create_with(&db, "已完成不逾期", Some(&yesterday), Some(overdue_due));
    service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: done.task.id.clone(),
            completion_note: None,
        })
        .unwrap();

    let result = query_calendar(&db, &today, &today);
    // 已完成任务不参与未完成计划与逾期统计
    assert!(find_item(&result.days[0], &overdue.task.id).is_none());
    assert_eq!(result.days[0].scheduled_count, 0);
    assert_eq!(result.days[0].due_count, 0);
    assert_eq!(result.days[0].overdue_count, 0);
    assert_eq!(result.days[0].completed_count, 1);
    // 逾期摘要与过去未完成计划
    assert_eq!(result.overdue_tasks.len(), 1);
    assert_eq!(result.overdue_tasks[0].task.id, overdue.task.id);
    assert!(result.overdue_tasks[0].is_overdue);
    assert_eq!(result.past_unfinished.len(), 1);
    assert_eq!(result.past_unfinished[0].task.id, overdue.task.id);
    assert_eq!(
        result.past_unfinished[0].scheduled_date.as_deref(),
        Some(yesterday.as_str())
    );

    // 切换可见月份不丢失逾期摘要
    let far = date_with_offset(30);
    assert_eq!(query_calendar(&db, &far, &far).overdue_tasks.len(), 1);
    // 关闭日期类别的查询不再返回对应摘要
    let no_due = CalendarService::new(db.clone())
        .get_range(CalendarRangeQuery {
            workspace_id: "ws".into(),
            start_date: today.clone(),
            end_date: today.clone(),
            include_completed: true,
            include_scheduled: true,
            include_due: false,
        })
        .unwrap();
    assert!(no_due.overdue_tasks.is_empty());
    let no_sched = CalendarService::new(db.clone())
        .get_range(CalendarRangeQuery {
            workspace_id: "ws".into(),
            start_date: today.clone(),
            end_date: today.clone(),
            include_completed: true,
            include_scheduled: false,
            include_due: true,
        })
        .unwrap();
    assert!(no_sched.past_unfinished.is_empty());
}

#[test]
fn calendar_local_day_boundary_for_due() {
    let (_dir, db) = test_db();
    let today = local_today();
    let today_str = today.format("%Y-%m-%d").to_string();
    let yesterday = today.checked_sub_signed(chrono::Duration::days(1)).unwrap();
    let yesterday_str = yesterday.format("%Y-%m-%d").to_string();
    let midnight = Local
        .with_ymd_and_hms(today.year(), today.month(), today.day(), 0, 0, 0)
        .earliest()
        .unwrap()
        .timestamp_millis();

    let at_midnight = create_with(&db, "零点截止", None, Some(midnight));
    let before_midnight = create_with(&db, "零点前一毫秒截止", None, Some(midnight - 1));

    let today_res = query_calendar(&db, &today_str, &today_str);
    let yesterday_res = query_calendar(&db, &yesterday_str, &yesterday_str);
    assert!(find_item(&today_res.days[0], &at_midnight.task.id).is_some());
    assert!(find_item(&today_res.days[0], &before_midnight.task.id).is_none());
    assert!(find_item(&yesterday_res.days[0], &before_midnight.task.id).is_some());
    assert!(find_item(&yesterday_res.days[0], &at_midnight.task.id).is_none());
}

#[test]
fn calendar_workspace_isolation() {
    let (_config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let a = manager.create_workspace("CalA", &parent).unwrap();
    let b = manager.create_workspace("CalB", &parent).unwrap();
    let today = date_with_offset(0);
    let db_a = manager.get_open_db(&a.id).unwrap();
    let db_b = manager.get_open_db(&b.id).unwrap();
    let task_a = create_with(&db_a, "A 的任务", Some(&today), None);

    let res_a = query_calendar(&db_a, &today, &today);
    assert_eq!(res_a.days[0].tasks.len(), 1);
    assert_eq!(res_a.days[0].tasks[0].task.id, task_a.task.id);

    let res_b = query_calendar(&db_b, &today, &today);
    assert!(res_b.days[0].tasks.is_empty());
    assert!(res_b.past_unfinished.is_empty());
    assert!(res_b.overdue_tasks.is_empty());
}

#[test]
fn schedule_single_task_events_and_fields() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let today = date_with_offset(0);
    let tomorrow = date_with_offset(1);
    let due = local_ms_at(&tomorrow, 18, 0);
    let created = create_with(&db, "计划任务", None, Some(due));
    assert!(created.task.scheduled_date.is_none());

    // 创建时即可设置计划日期并记录事件
    let with_sched = create_with(&db, "创建即计划", Some(&today), None);
    assert_eq!(
        with_sched.task.scheduled_date.as_deref(),
        Some(today.as_str())
    );
    assert!(event_types(&with_sched).contains(&"TASK_SCHEDULED".to_string()));
    let created_event = with_sched
        .events
        .iter()
        .find(|e| e.event_type == "TASK_CREATED")
        .unwrap();
    assert_eq!(created_event.payload["scheduled_date"], today.as_str());

    // 无效日期拒绝
    for bad in ["2026-02-30", "2026-1-1", "not-a-date"] {
        let err = service
            .set_scheduled_date(&created.task.id, Some(bad.into()))
            .unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)), "bad={bad}");
    }
    let mut bad_create = create_input("无效计划");
    bad_create.scheduled_date = Some("2026-02-30".into());
    assert!(matches!(
        service.create_task(bad_create).unwrap_err(),
        AppError::InvalidInput(_)
    ));

    // 设置计划日期：不影响 due_at / completed_at
    let updated = service
        .set_scheduled_date(&created.task.id, Some(today.clone()))
        .unwrap();
    assert_eq!(
        updated.task.scheduled_date.as_deref(),
        Some(today.as_str())
    );
    assert_eq!(updated.task.due_at, Some(due));
    assert!(updated.task.completed_at.is_none());
    let ev = updated
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "TASK_SCHEDULED")
        .unwrap();
    assert_eq!(ev.payload["old_scheduled_date"], serde_json::Value::Null);
    assert_eq!(ev.payload["new_scheduled_date"], today.as_str());

    // 修改计划日期
    let changed = service
        .set_scheduled_date(&created.task.id, Some(tomorrow.clone()))
        .unwrap();
    assert_eq!(changed.task.due_at, Some(due));
    let ev = changed
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "TASK_SCHEDULE_CHANGED")
        .unwrap();
    assert_eq!(ev.payload["old_scheduled_date"], today.as_str());
    assert_eq!(ev.payload["new_scheduled_date"], tomorrow.as_str());

    // 幂等：相同日期不写事件
    let count = changed.events.len();
    let same = service
        .set_scheduled_date(&created.task.id, Some(tomorrow.clone()))
        .unwrap();
    assert_eq!(same.events.len(), count);

    // 取消计划
    let cleared = service.clear_scheduled_date(&created.task.id).unwrap();
    assert!(cleared.task.scheduled_date.is_none());
    assert_eq!(cleared.task.due_at, Some(due));
    let ev = cleared
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "TASK_SCHEDULE_CLEARED")
        .unwrap();
    assert_eq!(ev.payload["old_scheduled_date"], tomorrow.as_str());
    assert_eq!(ev.payload["new_scheduled_date"], serde_json::Value::Null);

    // update_task 支持 scheduled_date（提供 / 省略）
    let via_update = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: None,
            description: None,
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: Some(Some(today.clone())),
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert_eq!(
        via_update.task.scheduled_date.as_deref(),
        Some(today.as_str())
    );
    let untouched = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            title: Some("改名".into()),
            description: None,
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert_eq!(
        untouched.task.scheduled_date.as_deref(),
        Some(today.as_str())
    );

    // 完成事件记录完成时的计划日期与截止时间
    let done = service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: created.task.id.clone(),
            completion_note: None,
        })
        .unwrap();
    let completed_event = done
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "TASK_COMPLETED")
        .unwrap();
    assert_eq!(completed_event.payload["scheduled_date_at_completion"], today.as_str());
    assert_eq!(completed_event.payload["due_at_at_completion"], due);

    // 已完成任务不能安排 / 取消计划
    assert!(matches!(
        service
            .set_scheduled_date(&created.task.id, Some(tomorrow.clone()))
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));
    assert!(matches!(
        service.clear_scheduled_date(&created.task.id).unwrap_err(),
        AppError::InvalidInput(_)
    ));
    // 软删除任务不能安排
    let to_delete = create_with(&db, "待删除", None, None);
    service.delete_task(&to_delete.task.id).unwrap();
    assert_eq!(
        service
            .set_scheduled_date(&to_delete.task.id, Some(today.clone()))
            .unwrap_err()
            .code(),
        "TASK_NOT_FOUND"
    );
}

#[test]
fn schedule_tasks_batch_is_atomic_and_idempotent() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let today = date_with_offset(0);
    let tomorrow = date_with_offset(1);
    let a = create_with(&db, "A", None, None);
    let b = create_with(&db, "B", Some(&today), None);
    let done = create_with(&db, "已完成", None, None);
    service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: done.task.id.clone(),
            completion_note: None,
        })
        .unwrap();
    let deleted = create_with(&db, "已删除", None, None);
    service.delete_task(&deleted.task.id).unwrap();

    let res = service
        .schedule_tasks_batch(
            vec![a.task.id.clone(), b.task.id.clone(), a.task.id.clone()],
            &tomorrow,
        )
        .unwrap();
    assert_eq!(res.updated_count, 2);
    let detail_a = service.get_task(&a.task.id).unwrap();
    let detail_b = service.get_task(&b.task.id).unwrap();
    assert_eq!(detail_a.task.scheduled_date.as_deref(), Some(tomorrow.as_str()));
    assert_eq!(detail_b.task.scheduled_date.as_deref(), Some(tomorrow.as_str()));
    assert!(event_types(&detail_a).contains(&"TASK_SCHEDULED".to_string()));
    assert!(event_types(&detail_b).contains(&"TASK_SCHEDULE_CHANGED".to_string()));

    // 重复安排到同一日期幂等，不重复写事件
    let b_events = detail_b.events.len();
    service
        .schedule_tasks_batch(vec![b.task.id.clone()], &tomorrow)
        .unwrap();
    assert_eq!(service.get_task(&b.task.id).unwrap().events.len(), b_events);

    // 包含已完成任务 / 不存在任务时整批失败，其他任务不被修改
    let c = create_with(&db, "C", None, None);
    let err = service
        .schedule_tasks_batch(vec![c.task.id.clone(), done.task.id.clone()], &today)
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
    assert!(service
        .get_task(&c.task.id)
        .unwrap()
        .task
        .scheduled_date
        .is_none());

    let err = service
        .schedule_tasks_batch(vec![c.task.id.clone(), "missing-id".into()], &today)
        .unwrap_err();
    assert_eq!(err.code(), "TASK_NOT_FOUND");
    assert!(service
        .get_task(&c.task.id)
        .unwrap()
        .task
        .scheduled_date
        .is_none());

    let err = service
        .schedule_tasks_batch(vec![deleted.task.id.clone()], &today)
        .unwrap_err();
    assert_eq!(err.code(), "TASK_NOT_FOUND");
    assert!(matches!(
        service.schedule_tasks_batch(vec![], &today).unwrap_err(),
        AppError::InvalidInput(_)
    ));
    assert!(matches!(
        service
            .schedule_tasks_batch(vec![c.task.id.clone()], "2026-02-30")
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));

    // 重复提交不创建重复任务
    service
        .schedule_tasks_batch(vec![a.task.id.clone(), a.task.id.clone()], &tomorrow)
        .unwrap();
    let pending = service.list_pending().unwrap();
    assert_eq!(pending.iter().filter(|t| t.title == "A").count(), 1);

    // 列表摘要包含计划日期
    let a_summary = pending.iter().find(|t| t.id == a.task.id).unwrap();
    assert_eq!(a_summary.scheduled_date.as_deref(), Some(tomorrow.as_str()));
}

#[test]
fn calendar_large_range_query() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let base = local_today();
    for i in 0..200 {
        let date = base
            .checked_add_signed(chrono::Duration::days((i % 30) as i64))
            .unwrap()
            .format("%Y-%m-%d")
            .to_string();
        let mut input = create_input(&format!("批量任务 {i}"));
        input.scheduled_date = Some(date);
        service.create_task(input).unwrap();
    }
    let start = date_with_offset(0);
    let end = base
        .checked_add_signed(chrono::Duration::days(29))
        .unwrap()
        .format("%Y-%m-%d")
        .to_string();
    let result = query_calendar(&db, &start, &end);
    assert_eq!(result.days.len(), 30);
    let total: usize = result.days.iter().map(|day| day.tasks.len()).sum();
    assert_eq!(total, 200);
}

// ---------------------------------------------------------------------------
// V1.2 任务状态体系、任务关系与变更历史
// ---------------------------------------------------------------------------

fn status_input(task_id: &str, status: i64, reason: Option<&str>) -> SetTaskStatusInput {
    SetTaskStatusInput {
        workspace_id: "ws".into(),
        id: task_id.to_string(),
        status,
        reason: reason.map(str::to_string),
    }
}

fn related_input(
    source_task_id: &str,
    title: &str,
    note: Option<&str>,
) -> CreateRelatedTaskInput {
    CreateRelatedTaskInput {
        workspace_id: "ws".into(),
        source_task_id: source_task_id.to_string(),
        title: title.to_string(),
        description: None,
        priority: None,
        due_at: None,
        scheduled_date: None,
        note: note.map(str::to_string),
        copy_unfinished_steps: false,
        confirm_existing_supersede: false,
        group_id: None,
        current_action: None,
        request_id: None,
    }
}

#[test]
fn status_transitions_and_events() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let created = create_task(&db, "生命周期任务");
    let id = created.task.id.clone();
    assert_eq!(created.task.status, STATUS_TODO);
    assert_eq!(created.task.status_reason, "");
    assert!(created.task.status_changed_at.is_none());

    // TODO -> CANCELLED
    let cancelled = service
        .set_task_status(status_input(&id, STATUS_CANCELLED, Some(" 需求已取消 ")))
        .unwrap();
    assert_eq!(cancelled.task.status, STATUS_CANCELLED);
    assert_eq!(cancelled.task.status_reason, "需求已取消");
    assert!(cancelled.task.completed_at.is_none());
    assert!(cancelled.task.status_changed_at.is_some());
    let status_event = cancelled
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "TASK_STATUS_CHANGED")
        .unwrap();
    assert_eq!(status_event.payload["old_status"], 0);
    assert_eq!(status_event.payload["new_status"], 2);
    assert_eq!(status_event.payload["old_status_label"], "TODO");
    assert_eq!(status_event.payload["new_status_label"], "CANCELLED");
    assert_eq!(status_event.payload["reason"], "需求已取消");

    // 取消后不进入待办列表，进入已终止列表
    assert!(service.list_pending().unwrap().is_empty());
    let terminated = service.list_terminated().unwrap();
    assert_eq!(terminated.len(), 1);
    assert_eq!(terminated[0].status, STATUS_CANCELLED);
    assert_eq!(terminated[0].status_reason, "需求已取消");
    assert!(terminated[0].status_changed_at.is_some());

    // 已取消任务不能直接完成、搁置或安排计划
    let err = service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: id.clone(),
            completion_note: None,
        })
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
    let err = service
        .set_task_status(status_input(&id, STATUS_ON_HOLD, None))
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
    assert!(service.set_scheduled_date(&id, Some("2026-12-30".into())).is_err());

    // CANCELLED -> TODO（恢复）：原因清空，保留原 ID 与创建时间
    let restored = service
        .set_task_status(status_input(&id, STATUS_TODO, None))
        .unwrap();
    assert_eq!(restored.task.status, STATUS_TODO);
    assert_eq!(restored.task.status_reason, "");
    assert_eq!(restored.task.created_at, created.task.created_at);
    assert_eq!(restored.task.id, id);
    assert_eq!(service.list_pending().unwrap().len(), 1);
    assert!(service.list_terminated().unwrap().is_empty());

    // TODO -> ON_HOLD -> TODO
    let on_hold = service
        .set_task_status(status_input(&id, STATUS_ON_HOLD, Some("等待供应商资料")))
        .unwrap();
    assert_eq!(on_hold.task.status, STATUS_ON_HOLD);
    assert_eq!(on_hold.task.status_reason, "等待供应商资料");
    service
        .set_task_status(status_input(&id, STATUS_TODO, None))
        .unwrap();

    // TODO -> SUPERSEDED（直接转换）-> TODO
    let superseded = service
        .set_task_status(status_input(&id, STATUS_SUPERSEDED, Some("方案变更")))
        .unwrap();
    assert_eq!(superseded.task.status, STATUS_SUPERSEDED);
    service
        .set_task_status(status_input(&id, STATUS_TODO, None))
        .unwrap();

    // 无效目标状态与相同状态
    assert!(matches!(
        service.set_task_status(status_input(&id, 99, None)).unwrap_err(),
        AppError::InvalidInput(_)
    ));
    assert!(matches!(
        service.set_task_status(status_input(&id, STATUS_TODO, None)).unwrap_err(),
        AppError::InvalidInput(_)
    ));
    // 不允许直接通过 set_status 标记完成
    assert!(matches!(
        service.set_task_status(status_input(&id, STATUS_COMPLETED, None)).unwrap_err(),
        AppError::InvalidInput(_)
    ));

    // 完成后不能直接取消 / 搁置 / 替代，但可通过状态转换重新打开
    let completed = service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: id.clone(),
            completion_note: None,
        })
        .unwrap();
    assert_eq!(completed.task.status, STATUS_COMPLETED);
    assert!(completed
        .events
        .iter()
        .any(|e| e.event_type == "TASK_STATUS_CHANGED"));
    assert!(completed
        .events
        .iter()
        .any(|e| e.event_type == "TASK_COMPLETED"));
    for target in [STATUS_CANCELLED, STATUS_ON_HOLD, STATUS_SUPERSEDED] {
        let err = service
            .set_task_status(status_input(&id, target, None))
            .unwrap_err();
        assert!(matches!(err, AppError::InvalidInput(_)));
    }
    let reopened = service
        .set_task_status(status_input(&id, STATUS_TODO, None))
        .unwrap();
    assert_eq!(reopened.task.status, STATUS_TODO);
    assert!(reopened.task.completed_at.is_none());
    assert!(reopened
        .events
        .iter()
        .any(|e| e.event_type == "TASK_REOPENED"));
    assert!(reopened
        .events
        .iter()
        .any(|e| e.event_type == "TASK_STATUS_CHANGED"));
}

#[test]
fn status_change_cancels_pending_reminders_and_preserves_history() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let reminders = ReminderService::new(db.clone());

    // 待触发提醒：取消任务时被取消
    let task_id = create_task(&db, "带提醒的终止任务").task.id;
    let future = now_ms() + 3_600_000;
    reminders.create_reminder(&task_id, future).unwrap();
    let cancelled = tasks
        .set_task_status(status_input(&task_id, STATUS_CANCELLED, Some("不做了")))
        .unwrap();
    let reminder = cancelled.reminder.as_ref().unwrap();
    assert_eq!(reminder.status, REMINDER_CANCELLED);
    let cancel_event = cancelled
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "REMINDER_CANCELLED")
        .unwrap();
    assert_eq!(cancel_event.payload["reason"], "task_cancelled");
    // 已取消提醒记录保留，不会进入到期扫描
    assert!(reminders.get_due_reminders(future + 1).unwrap().is_empty());

    // 非待办状态不能新建 / 修改提醒
    let err = reminders.create_reminder(&task_id, future + 1000).unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
    let err = reminders.update_reminder(&reminder.id, future + 2000).unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));

    // 恢复为待办后不自动重新激活旧提醒
    let restored = tasks
        .set_task_status(status_input(&task_id, STATUS_TODO, None))
        .unwrap();
    assert_eq!(restored.reminder.as_ref().unwrap().status, REMINDER_CANCELLED);
    assert!(reminders.get_due_reminders(future + 1).unwrap().is_empty());
    // 用户可手动重新设置提醒
    let recreated = reminders.create_reminder(&task_id, future + 5000).unwrap();
    assert_eq!(recreated.status, REMINDER_PENDING);

    // 已触发提醒：搁置任务后保留已触发历史
    let fired_task = create_task(&db, "已触发提醒任务").task.id;
    let remind_at = now_ms() + 3_600_000;
    let fired_reminder = reminders.create_reminder(&fired_task, remind_at).unwrap();
    let claimed = reminders.claim_due_reminders(remind_at + 1).unwrap();
    assert_eq!(claimed.len(), 1);
    let held = tasks
        .set_task_status(status_input(&fired_task, STATUS_ON_HOLD, Some("暂停")))
        .unwrap();
    let reminder = held.reminder.as_ref().unwrap();
    assert_eq!(reminder.id, fired_reminder.id);
    assert_eq!(reminder.status, REMINDER_FIRED);
    assert!(reminder.notified_at.is_some());
}

#[test]
fn derived_task_relation_steps_and_events() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let source = create_task(&db, "完成显示屏驱动");
    let source_id = source.task.id.clone();
    let step_a = add_step(&db, &source_id, "步骤一");
    let step_b = add_step(&db, &source_id, "步骤二");
    StepService::new(db.clone())
        .set_step_completed(&step_a.id, true)
        .unwrap();
    NoteService::new(db.clone())
        .add_note(&source_id, "原任务过程记录")
        .unwrap();

    let mut input = related_input(&source_id, "验证 RGB 输出时序", Some("先验证时序"));
    input.copy_unfinished_steps = true;
    let derived = service.create_derived_task(input).unwrap();

    // 新任务：TODO、新 ID、复制未完成步骤（跳过已完成步骤）
    assert_eq!(derived.task.status, STATUS_TODO);
    assert_ne!(derived.task.id, source_id);
    assert_eq!(derived.task.created_at, derived.task.updated_at);
    assert_eq!(derived.steps.len(), 1);
    assert_eq!(derived.steps[0].title, step_b.title);
    assert!(!derived.steps[0].is_completed);
    assert!(derived.notes.is_empty());
    assert!(derived.reminder.is_none());
    // 新任务关系视角：source / DERIVED_FROM / 关联原任务
    assert_eq!(derived.relations.len(), 1);
    let rel = &derived.relations[0];
    assert_eq!(rel.relation_type, "DERIVED_FROM");
    assert_eq!(rel.role, "source");
    assert_eq!(rel.related_task_id, source_id);
    assert_eq!(rel.related_title, "完成显示屏驱动");
    assert_eq!(rel.note, "先验证时序");
    assert!(event_types(&derived).contains(&"TASK_CREATED".to_string()));
    assert!(event_types(&derived).contains(&"TASK_RELATION_CREATED".to_string()));

    // 原任务状态不变，视角为 target，记录衍生事件
    let source_detail = service.get_task(&source_id).unwrap();
    assert_eq!(source_detail.task.status, STATUS_TODO);
    assert_eq!(source_detail.relations.len(), 1);
    assert_eq!(source_detail.relations[0].role, "target");
    assert_eq!(source_detail.relations[0].related_task_id, derived.task.id);
    assert!(event_types(&source_detail).contains(&"TASK_DERIVED_CREATED".to_string()));
    assert!(event_types(&source_detail).contains(&"TASK_RELATION_CREATED".to_string()));

    // 允许同一原任务存在多个衍生任务；不复制步骤时不创建步骤
    let second = service
        .create_derived_task(related_input(&source_id, "另一个衍生任务", None))
        .unwrap();
    assert!(second.steps.is_empty());
    let source_detail = service.get_task(&source_id).unwrap();
    assert_eq!(source_detail.relations.len(), 2);
    assert_eq!(service.list_pending().unwrap().len(), 3);

    // 软删除衍生任务后，原任务的关系仍然保留（关联任务标记为已删除）
    service.delete_task(&second.task.id).unwrap();
    let source_detail = service.get_task(&source_id).unwrap();
    assert_eq!(source_detail.relations.len(), 2);
    let deleted_rel = source_detail
        .relations
        .iter()
        .find(|r| r.related_task_id == second.task.id)
        .unwrap();
    assert!(deleted_rel.related_deleted_at.is_some());
}

#[test]
fn superseding_task_links_replaces_original_and_cancels_reminders() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let reminders = ReminderService::new(db.clone());
    let source = create_task(&db, "使用 SPI 完成显示屏驱动");
    let source_id = source.task.id.clone();
    let future = now_ms() + 3_600_000;
    reminders.create_reminder(&source_id, future).unwrap();

    let replacement = service
        .create_superseding_task(related_input(
            &source_id,
            "改用 8080 并口完成显示屏驱动",
            Some("原接口硬件不支持"),
        ))
        .unwrap();
    assert_eq!(replacement.task.status, STATUS_TODO);
    assert_ne!(replacement.task.id, source_id);
    assert_eq!(replacement.relations.len(), 1);
    let rel = &replacement.relations[0];
    assert_eq!(rel.relation_type, "SUPERSEDES");
    assert_eq!(rel.role, "source");
    assert_eq!(rel.related_task_id, source_id);
    assert_eq!(rel.note, "原接口硬件不支持");

    // 原任务自动变为 SUPERSEDED，原因、时间与事件写入，提醒取消
    let old = service.get_task(&source_id).unwrap();
    assert_eq!(old.task.status, STATUS_SUPERSEDED);
    assert_eq!(old.task.status_reason, "原接口硬件不支持");
    assert!(old.task.status_changed_at.is_some());
    assert!(old.task.completed_at.is_none());
    assert_eq!(old.reminder.as_ref().unwrap().status, REMINDER_CANCELLED);
    assert_eq!(old.relations.len(), 1);
    assert_eq!(old.relations[0].role, "target");
    assert_eq!(old.relations[0].relation_type, "SUPERSEDES");
    assert_eq!(old.relations[0].related_task_id, replacement.task.id);
    assert_eq!(old.relations[0].note, "原接口硬件不支持");
    let types = event_types(&old);
    assert!(types.contains(&"TASK_STATUS_CHANGED".to_string()));
    assert!(types.contains(&"TASK_SUPERSEDED".to_string()));
    let superseded_event = old
        .events
        .iter()
        .find(|e| e.event_type == "TASK_SUPERSEDED")
        .unwrap();
    assert_eq!(superseded_event.payload["superseded_by_task_id"], replacement.task.id.as_str());
    assert_eq!(superseded_event.payload["reason"], "原接口硬件不支持");
    let cancel_event = old
        .events
        .iter()
        .rev()
        .find(|e| e.event_type == "REMINDER_CANCELLED")
        .unwrap();
    assert_eq!(cancel_event.payload["reason"], "task_superseded");

    // 列表：旧任务离开待办进入已终止，新任务在待办
    let pending = service.list_pending().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].id, replacement.task.id);
    let terminated = service.list_terminated().unwrap();
    assert_eq!(terminated.len(), 1);
    assert_eq!(terminated[0].id, source_id);
    assert_eq!(terminated[0].status, STATUS_SUPERSEDED);

    // 原任务已存在替代任务：未确认时提示，确认后允许再次创建
    let err = service
        .create_superseding_task(related_input(&source_id, "第三次方案", None))
        .unwrap_err();
    assert_eq!(err.code(), "SUPERSEDE_EXISTS");
    let mut confirmed = related_input(&source_id, "第三次方案", None);
    confirmed.confirm_existing_supersede = true;
    let third = service.create_superseding_task(confirmed).unwrap();
    assert_eq!(third.task.status, STATUS_TODO);
    let old = service.get_task(&source_id).unwrap();
    assert_eq!(old.task.status, STATUS_SUPERSEDED);
    assert_eq!(old.relations.len(), 2);

    // 已完成、已取消任务不能创建替代任务
    let completed_id = create_task(&db, "已完成任务").task.id;
    service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: completed_id.clone(),
            completion_note: None,
        })
        .unwrap();
    assert!(matches!(
        service
            .create_superseding_task(related_input(&completed_id, "替代已完成", None))
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));
    let cancelled_id = create_task(&db, "已取消任务").task.id;
    service
        .set_task_status(status_input(&cancelled_id, STATUS_CANCELLED, None))
        .unwrap();
    assert!(matches!(
        service
            .create_superseding_task(related_input(&cancelled_id, "替代已取消", None))
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));

    // 替代任务可以恢复为待办；恢复后关系仍然保留，不自动激活旧提醒
    let restored = service
        .set_task_status(status_input(&source_id, STATUS_TODO, None))
        .unwrap();
    assert_eq!(restored.task.status, STATUS_TODO);
    assert_eq!(restored.relations.len(), 2);
    assert_eq!(
        restored.reminder.as_ref().map(|r| r.status),
        Some(REMINDER_CANCELLED)
    );
}

#[test]
fn superseding_task_is_atomic_when_relation_or_status_update_fails() {
    // 模拟关系写入失败：新任务与事件写入后整体回滚
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let source_id = create_task(&db, "原任务").task.id;
    db.with_conn(|conn| {
        conn.execute_batch(
            "CREATE TRIGGER fail_relation_insert BEFORE INSERT ON task_relations
             BEGIN SELECT RAISE(ABORT, 'simulated relation failure'); END;",
        )?;
        Ok(())
    })
    .unwrap();
    assert!(service
        .create_superseding_task(related_input(&source_id, "替代任务", None))
        .is_err());
    let old = service.get_task(&source_id).unwrap();
    assert_eq!(old.task.status, STATUS_TODO);
    assert_eq!(old.task.status_reason, "");
    assert!(old.relations.is_empty());
    assert_eq!(service.list_pending().unwrap().len(), 1);
    assert!(service.list_terminated().unwrap().is_empty());

    // 模拟旧任务状态更新失败：关系与新任务同样回滚
    let (_dir2, db2) = test_db();
    let service2 = TaskService::new(db2.clone());
    let source2_id = create_task(&db2, "原任务2").task.id;
    db2.with_conn(|conn| {
        conn.execute_batch(
            "CREATE TRIGGER fail_supersede_update BEFORE UPDATE ON tasks
             WHEN NEW.status = 4
             BEGIN SELECT RAISE(ABORT, 'simulated status failure'); END;",
        )?;
        Ok(())
    })
    .unwrap();
    assert!(service2
        .create_superseding_task(related_input(&source2_id, "替代任务2", None))
        .is_err());
    let old2 = service2.get_task(&source2_id).unwrap();
    assert_eq!(old2.task.status, STATUS_TODO);
    assert!(old2.relations.is_empty());
    assert_eq!(service2.list_pending().unwrap().len(), 1);
}

#[test]
fn update_task_records_structured_change_events() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let created = create_task(&db, "原标题");
    let id = created.task.id.clone();
    let new_due = now_ms() + 3_600_000;

    let detail = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: id.clone(),
            title: Some("新标题".into()),
            description: Some("新说明".into()),
            priority: None,
            due_at: Some(Some(new_due)),
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: None,
        })
        .unwrap();
    let title_event = detail
        .events
        .iter()
        .find(|e| e.event_type == "TASK_TITLE_CHANGED")
        .unwrap();
    assert_eq!(title_event.payload["old_title"], "原标题");
    assert_eq!(title_event.payload["new_title"], "新标题");
    let desc_event = detail
        .events
        .iter()
        .find(|e| e.event_type == "TASK_DESCRIPTION_CHANGED")
        .unwrap();
    assert_eq!(desc_event.payload["old_description"], "");
    assert_eq!(desc_event.payload["new_description"], "新说明");
    assert!(detail
        .events
        .iter()
        .any(|e| e.event_type == "DUE_DATE_CHANGED"));
    // 仅标题 / 说明变化不再写泛化的 TASK_UPDATED
    assert!(!event_types(&detail).contains(&"TASK_UPDATED".to_string()));
}

#[test]
fn terminated_tasks_search_calendar_agent_and_templates() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let cancelled_id = create_task(&db, "取消的关键词任务").task.id;
    service
        .set_task_status(status_input(&cancelled_id, STATUS_CANCELLED, Some("不做")))
        .unwrap();
    let held_id = create_task(&db, "搁置的关键词任务").task.id;
    service
        .set_task_status(status_input(&held_id, STATUS_ON_HOLD, Some("等待")))
        .unwrap();
    let superseded_id = create_task(&db, "替代的关键词任务").task.id;
    service
        .set_task_status(status_input(&superseded_id, STATUS_SUPERSEDED, Some("旧方案")))
        .unwrap();
    let active = create_task(&db, "活跃任务");
    let today = local_today().format("%Y-%m-%d").to_string();
    service
        .set_scheduled_date(&active.task.id, Some(today.clone()))
        .unwrap();
    service
        .set_scheduled_date(&cancelled_id, Some(today.clone()))
        .unwrap_err();

    // 搜索按新状态筛选；All 包含已终止
    let all = search(&db, "关键词", SearchStatus::All, SearchFields::All);
    assert_eq!(all.len(), 3);
    let cancelled = search(&db, "关键词", SearchStatus::Cancelled, SearchFields::All);
    assert_eq!(cancelled.len(), 1);
    assert_eq!(cancelled[0].task_id, cancelled_id);
    let on_hold = search(&db, "关键词", SearchStatus::OnHold, SearchFields::All);
    assert_eq!(on_hold.len(), 1);
    assert_eq!(on_hold[0].task_id, held_id);
    let superseded = search(&db, "关键词", SearchStatus::Superseded, SearchFields::All);
    assert_eq!(superseded.len(), 1);
    assert_eq!(superseded[0].task_id, superseded_id);

    // 日历只展示活动任务与完成记录，不包含已终止任务
    let calendar = query_calendar(&db, &today, &today);
    let day = &calendar.days[0];
    assert!(day.tasks.iter().any(|t| t.task.id == active.task.id));
    assert!(!day.tasks.iter().any(|t| t.task.id == cancelled_id));
    assert!(calendar.overdue_tasks.is_empty());

    // 搜索状态序列化名
    let q: SearchQuery =
        serde_json::from_str(r#"{"workspaceId":"w","keyword":"x","status":"on_hold"}"#).unwrap();
    assert_eq!(q.status, SearchStatus::OnHold);
    let q: SearchQuery =
        serde_json::from_str(r#"{"workspaceId":"w","keyword":"x","status":"superseded"}"#).unwrap();
    assert_eq!(q.status, SearchStatus::Superseded);
    let q: SearchQuery =
        serde_json::from_str(r#"{"workspaceId":"w","keyword":"x","status":"cancelled"}"#).unwrap();
    assert_eq!(q.status, SearchStatus::Cancelled);

    // 模板创建的任务始终为 TODO，不复制历史、关系与提醒
    let templates = TemplateService::new(db.clone());
    let tpl = templates
        .create_template(CreateTemplateInput {
            workspace_id: "ws".into(),
            name: "模板".into(),
            description: None,
            steps: vec![],
        })
        .unwrap();
    let from_template = templates
        .create_task_from_template(CreateTaskFromTemplateInput {
            workspace_id: "ws".into(),
            template_id: tpl.id,
            title: Some("模板任务".into()),
            description: None,
            due_at: None,
            reminder_at: None,
            priority: Some(1),
            completed_step_ids: vec![],
            group_id: None,
            current_action: None,
        })
        .unwrap();
    assert_eq!(from_template.task.status, STATUS_TODO);
    assert!(from_template.relations.is_empty());
    assert!(from_template.reminder.is_none());
    assert_eq!(event_types(&from_template), vec!["TASK_CREATED"]);

    // AgentAccess 只读访问新增状态与关系
    let (config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let ws = manager.create_workspace("AgentV12", &parent).unwrap();
    let wsdb = manager.get_open_db(&ws.id).unwrap();
    let ws_service = TaskService::new(wsdb);
    let origin = ws_service
        .create_task(create_input("Agent 原任务"))
        .unwrap()
        .task
        .id;
    let derived = ws_service
        .create_derived_task(related_input(&origin, "Agent 衍生", None))
        .unwrap();
    ws_service
        .set_task_status(status_input(&derived.task.id, STATUS_ON_HOLD, Some("等待")))
        .unwrap();
    let agent = AgentAccess::new(manager.clone());
    assert_eq!(
        agent.list_tasks(&ws.id, crate::agent::AgentTaskStatus::OnHold).unwrap().len(),
        1
    );
    assert_eq!(
        agent.list_tasks(&ws.id, crate::agent::AgentTaskStatus::Pending).unwrap().len(),
        1
    );
    assert_eq!(
        agent.list_tasks(&ws.id, crate::agent::AgentTaskStatus::All).unwrap().len(),
        2
    );
    let rels = agent.get_task_relations(&ws.id, &origin).unwrap();
    assert_eq!(rels.len(), 1);
    assert_eq!(rels[0].relation_type, "DERIVED_FROM");
    let _ = config;
}

#[test]
fn backup_restore_preserves_new_status_and_relations() {
    let (config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let backups = BackupService::new(manager.clone());
    let backup_dir = tempfile::tempdir().unwrap();
    let ws = manager.create_workspace("LifecycleBackup", &parent).unwrap();
    let db = manager.get_open_db(&ws.id).unwrap();
    let service = TaskService::new(db.clone());
    let old_id = create_task(&db, "旧方案").task.id;
    let new_detail = service
        .create_superseding_task(related_input(&old_id, "新方案", Some("方案切换")))
        .unwrap();
    let cancelled_id = create_task(&db, "取消任务").task.id;
    service
        .set_task_status(status_input(&cancelled_id, STATUS_CANCELLED, Some("需求取消")))
        .unwrap();

    let backup = backups
        .backup_workspace(&ws.id, &backup_dir.path().to_string_lossy())
        .unwrap();
    let verification = backups.verify_backup(&backup.path).unwrap();
    assert!(verification.valid, "{}", verification.message);

    let restore_root = tempfile::tempdir().unwrap();
    let dest = restore_root.path().join("restored");
    let restored = backups
        .restore_workspace(&backup.path, &dest.to_string_lossy())
        .unwrap();
    assert_eq!(restored.id, ws.id);
    let restored_db = manager.get_open_db(&ws.id).unwrap();
    let restored_service = TaskService::new(restored_db);
    let old = restored_service.get_task(&old_id).unwrap();
    assert_eq!(old.task.status, STATUS_SUPERSEDED);
    assert_eq!(old.task.status_reason, "方案切换");
    assert_eq!(old.relations.len(), 1);
    assert_eq!(old.relations[0].related_task_id, new_detail.task.id);
    assert_eq!(old.relations[0].relation_type, "SUPERSEDES");
    let new_task = restored_service.get_task(&new_detail.task.id).unwrap();
    assert_eq!(new_task.relations.len(), 1);
    assert_eq!(new_task.relations[0].role, "source");
    let cancelled = restored_service.get_task(&cancelled_id).unwrap();
    assert_eq!(cancelled.task.status, STATUS_CANCELLED);
    assert_eq!(cancelled.task.status_reason, "需求取消");
    assert_eq!(restored_service.list_terminated().unwrap().len(), 2);
    let _ = config;
}

#[test]
fn quick_add_context_resolves_default_last_and_first_available() {
    use crate::quick_add::{resolve_quick_add_context, QuickAddContext};
    use crate::services::settings_service::SettingsService;

    let (config, data, manager) = test_manager();
    let settings = SettingsService::new(config.path().to_path_buf());
    let parent = data.path().to_string_lossy().to_string();

    // 无任何工作空间：返回空上下文而非错误
    let empty: QuickAddContext = resolve_quick_add_context(&manager, &settings).unwrap();
    assert!(empty.workspace_id.is_none());
    assert!(empty.workspace_name.is_none());
    assert!(empty.workspaces.is_empty());

    let a = manager.create_workspace("QuickA", &parent).unwrap();
    let b = manager.create_workspace("QuickB", &parent).unwrap();
    let _c = manager.create_workspace("QuickC", &parent).unwrap();
    assert!(a.is_default);

    // 默认工作空间优先于最近使用；关闭后能被自动重新打开
    settings.set_last_workspace(Some(&b.id)).unwrap();
    manager.close_workspace(&a.id).unwrap();
    manager.close_workspace(&b.id).unwrap();
    let ctx = resolve_quick_add_context(&manager, &settings).unwrap();
    assert_eq!(ctx.workspace_id.as_deref(), Some(a.id.as_str()));
    assert_eq!(ctx.workspace_name.as_deref(), Some("QuickA"));
    assert_eq!(ctx.workspaces.len(), 3);
    assert!(ctx.workspaces.iter().any(|w| w.is_default && w.id == a.id));
    assert!(manager.is_open(&a.id));

    // 默认工作空间不可用（数据库缺失）时回退最近使用，并按需自动打开
    manager.close_workspace(&a.id).unwrap();
    manager.close_workspace(&b.id).unwrap();
    let a_db = std::path::PathBuf::from(&a.workspace_path).join("workspace.db");
    std::fs::remove_file(&a_db).unwrap();
    let ctx = resolve_quick_add_context(&manager, &settings).unwrap();
    assert_eq!(ctx.workspace_id.as_deref(), Some(b.id.as_str()));
    assert_eq!(ctx.workspace_name.as_deref(), Some("QuickB"));
    assert_eq!(ctx.workspaces.len(), 2);
    assert!(manager.is_open(&b.id));
    assert!(!ctx.workspaces.iter().any(|w| w.id == a.id));

    // 最近使用指向不存在的工作空间时，回退首个可用工作空间
    settings.set_last_workspace(Some("not-a-workspace")).unwrap();
    manager.close_workspace(&b.id).unwrap();
    let ctx = resolve_quick_add_context(&manager, &settings).unwrap();
    assert!(matches!(ctx.workspace_id.as_deref(), Some(id) if id == b.id.as_str() || id != ""));
    assert_eq!(ctx.workspace_id.as_deref(), Some(b.id.as_str()));
    assert!(manager.is_open(&b.id));
}


// ---------------------------------------------------------------------------
// V1.3：事项、当前行动、FOLLOWS、附件、备份与 AgentAccess
// ---------------------------------------------------------------------------

#[test]
fn v13_group_crud_events_and_delete_releases_tasks() {
    let (_dir, db) = test_db();
    let groups = GroupService::new(db.clone());
    let tasks = TaskService::new(db.clone());

    let created_group = groups
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "  SSD1963 驱动  ".into(),
            description: Some("显示驱动开发".into()),
        })
        .unwrap();
    assert_eq!(created_group.name, "SSD1963 驱动");
    assert_eq!(created_group.description, "显示驱动开发");
    assert_eq!(created_group.task_total, 0);

    let mut input = create_input("确认初始化时序");
    input.group_id = Some(created_group.id.clone());
    input.current_action = Some("先确认 SSD1963 初始化时序".into());
    let task = tasks.create_task(input).unwrap();
    assert_eq!(task.task.group_id.as_deref(), Some(created_group.id.as_str()));
    assert_eq!(task.task.current_action, "先确认 SSD1963 初始化时序");
    assert!(task
        .events
        .iter()
        .any(|e| e.event_type == "TASK_GROUP_CHANGED" && e.payload["new_group_id"] == created_group.id));
    assert!(task
        .events
        .iter()
        .any(|e| e.event_type == "TASK_CURRENT_ACTION_CHANGED"
            && e.payload["new_current_action"] == "先确认 SSD1963 初始化时序"));

    let detail = groups.get_group(&created_group.id).unwrap();
    assert_eq!(detail.tasks.len(), 1);
    assert_eq!(detail.group.task_total, 1);
    assert_eq!(detail.group.task_pending, 1);
    assert_eq!(detail.group.task_completed, 0);
    assert!(detail.group.last_activity_at >= detail.group.created_at);

    // 部分更新只修改名称，保留描述
    let updated = groups
        .update_group(UpdateTaskGroupInput {
            workspace_id: "ws".into(),
            id: created_group.id.clone(),
            name: Some("SSD1963 显示屏驱动".into()),
            description: None,
        })
        .unwrap();
    assert_eq!(updated.name, "SSD1963 显示屏驱动");
    assert_eq!(updated.description, "显示驱动开发");

    let timeline = groups.timeline(&created_group.id).unwrap();
    assert!(timeline
        .iter()
        .any(|t| t.source == "group" && t.event_type == "GROUP_CREATED"));
    assert!(timeline
        .iter()
        .any(|t| t.source == "group" && t.event_type == "GROUP_UPDATED"));
    assert!(timeline
        .iter()
        .any(|t| t.source == "task"
            && t.event_type == "TASK_CREATED"
            && t.task_id.as_deref() == Some(task.task.id.as_str())));

    // 删除事项：任务保留但变为未归类，记录事件；事项不可再访问
    groups.delete_group(&created_group.id).unwrap();
    assert!(groups.list_groups().unwrap().is_empty());
    assert_eq!(
        groups.get_group(&created_group.id).unwrap_err().code(),
        "GROUP_NOT_FOUND"
    );
    let released = tasks.get_task(&task.task.id).unwrap();
    assert!(released.task.group_id.is_none());
    assert!(released.events.iter().any(|e| {
        e.event_type == "TASK_GROUP_CHANGED" && e.payload["reason"] == "group_deleted"
    }));

    // 无效事项 / 空名称校验
    let mut bad = create_input("无效事项任务");
    bad.group_id = Some("not-exists".into());
    assert_eq!(tasks.create_task(bad).unwrap_err().code(), "GROUP_NOT_FOUND");
    let err = groups
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "   ".into(),
            description: None,
        })
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
}

#[test]
fn v13_current_action_and_group_updates_record_events() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let group = GroupService::new(db.clone())
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "事项 A".into(),
            description: None,
        })
        .unwrap();
    let task = create_task(&db, "当前行动任务");
    assert_eq!(task.task.current_action, "");
    assert!(task.task.group_id.is_none());

    // 反序列化语义：省略 = 不修改；null = 移出事项；空字符串 = 清空当前行动
    let missing: UpdateTaskInput =
        serde_json::from_str(r#"{"workspaceId":"ws","id":"t"}"#).unwrap();
    assert!(missing.group_id.is_none());
    assert!(missing.current_action.is_none());
    let cleared: UpdateTaskInput =
        serde_json::from_str(r#"{"workspaceId":"ws","id":"t","groupId":null,"currentAction":""}"#)
            .unwrap();
    assert_eq!(cleared.group_id, Some(None));
    assert_eq!(cleared.current_action.as_deref(), Some(""));

    let updated = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: task.task.id.clone(),
            title: None,
            description: None,
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: None,
            group_id: Some(Some(group.id.clone())),
            current_action: Some("  下一步：验证刷新率  ".into()),
        })
        .unwrap();
    assert_eq!(updated.task.group_id.as_deref(), Some(group.id.as_str()));
    assert_eq!(updated.task.current_action, "下一步：验证刷新率");
    assert!(updated
        .events
        .iter()
        .any(|e| e.event_type == "TASK_GROUP_CHANGED"
            && e.payload["new_group_id"] == group.id
            && e.payload["new_group_name"] == "事项 A"));
    assert!(updated
        .events
        .iter()
        .any(|e| e.event_type == "TASK_CURRENT_ACTION_CHANGED"
            && e.payload["old_current_action"] == ""
            && e.payload["new_current_action"] == "下一步：验证刷新率"));

    // 列表摘要同步包含当前行动与事项
    let summaries = service.list_pending().unwrap();
    let summary = summaries.iter().find(|t| t.id == task.task.id).unwrap();
    assert_eq!(summary.current_action, "下一步：验证刷新率");
    assert_eq!(summary.group_id.as_deref(), Some(group.id.as_str()));

    // 清空当前行动并移出事项
    let cleared_task = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: task.task.id.clone(),
            title: None,
            description: None,
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: None,
            group_id: Some(None),
            current_action: Some("   ".into()),
        })
        .unwrap();
    assert!(cleared_task.task.group_id.is_none());
    assert_eq!(cleared_task.task.current_action, "");
    assert!(cleared_task
        .events
        .iter()
        .any(|e| e.event_type == "TASK_CURRENT_ACTION_CHANGED"
            && e.payload["old_current_action"] == "下一步：验证刷新率"
            && e.payload["new_current_action"] == ""));

    // 当前行动超长被拒绝
    let too_long = "x".repeat(crate::services::task_service::MAX_CURRENT_ACTION + 1);
    let err = service
        .update_task(UpdateTaskInput {
            workspace_id: "ws".into(),
            id: task.task.id.clone(),
            title: None,
            description: None,
            priority: None,
            due_at: None,
            completion_note: None,
            scheduled_date: None,
            group_id: None,
            current_action: Some(too_long),
        })
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
}

#[test]
fn v13_follows_relation_keeps_source_state_and_inherits_group() {
    let (_dir, db) = test_db();
    let service = TaskService::new(db.clone());
    let groups = GroupService::new(db.clone());
    let group_a = groups
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "事项 A".into(),
            description: None,
        })
        .unwrap();
    let group_b = groups
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "事项 B".into(),
            description: None,
        })
        .unwrap();

    let mut input = create_input("完成 SSD1963 驱动");
    input.group_id = Some(group_a.id.clone());
    let source = service.create_task(input).unwrap();

    // 默认继承原任务事项
    let mut follow_input = related_input(&source.task.id, "优化刷新性能", Some("承接驱动工作"));
    follow_input.current_action = Some("先分析刷新瓶颈".into());
    let follow = service.create_following_task(follow_input).unwrap();
    assert_eq!(follow.task.group_id.as_deref(), Some(group_a.id.as_str()));
    assert_eq!(follow.task.current_action, "先分析刷新瓶颈");
    assert_eq!(follow.task.status, STATUS_TODO);

    // 原任务状态不变，并记录后续任务事件与关系事件
    let source_detail = service.get_task(&source.task.id).unwrap();
    assert_eq!(source_detail.task.status, STATUS_TODO);
    assert!(source_detail.events.iter().any(|e| e.event_type == "TASK_FOLLOW_UP_CREATED"
        && e.payload["follow_up_task_id"] == follow.task.id));
    assert!(source_detail
        .events
        .iter()
        .any(|e| e.event_type == "TASK_RELATION_CREATED"
            && e.payload["relation_type"] == "FOLLOWS"
            && e.payload["role"] == "target"));
    assert!(source_detail.relations.iter().any(|r| r.relation_type == "FOLLOWS"
        && r.role == "target"
        && r.related_task_id == follow.task.id));
    assert!(follow.relations.iter().any(|r| r.relation_type == "FOLLOWS"
        && r.role == "source"
        && r.related_task_id == source.task.id));

    // 已完成任务也允许创建后续任务，且原任务保持已完成
    service
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: source.task.id.clone(),
            completion_note: None,
        })
        .unwrap();
    let mut second = related_input(&source.task.id, "增加 JPEG 解码", None);
    second.group_id = Some(Some(group_b.id.clone()));
    let second_follow = service.create_following_task(second).unwrap();
    assert_eq!(second_follow.task.group_id.as_deref(), Some(group_b.id.as_str()));
    let source_after = service.get_task(&source.task.id).unwrap();
    assert_eq!(source_after.task.status, STATUS_COMPLETED);
    assert_eq!(
        source_after
            .relations
            .iter()
            .filter(|r| r.relation_type == "FOLLOWS")
            .count(),
        2
    );

    // 明确不继承事项
    let mut third = related_input(&source.task.id, "独立后续任务", None);
    third.group_id = Some(None);
    let third_follow = service.create_following_task(third).unwrap();
    assert!(third_follow.task.group_id.is_none());

    // 事项关系视图：内部关系包含事项内任务间的关系，跨事项关系进入 external
    let detail = groups.get_group(&group_a.id).unwrap();
    assert!(detail
        .relations
        .iter()
        .any(|r| r.relation_type == "FOLLOWS"
            && r.source_task_id == follow.task.id
            && r.target_task_id == source.task.id));
    assert!(detail
        .external_relations
        .iter()
        .any(|r| r.source_task_id == second_follow.task.id));

    // 指定不存在的目标事项被拒绝
    let mut bad = related_input(&source.task.id, "坏事项", None);
    bad.group_id = Some(Some("missing-group".into()));
    assert_eq!(
        service.create_following_task(bad).unwrap_err().code(),
        "GROUP_NOT_FOUND"
    );

    // 衍生 / 替代任务同样默认继承事项
    let derived = service
        .create_derived_task(related_input(&source.task.id, "衍生任务", None))
        .unwrap();
    assert_eq!(derived.task.group_id.as_deref(), Some(group_a.id.as_str()));
}

#[test]
fn v13_attachments_lifecycle_preview_and_integrity() {
    let (dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let notes = NoteService::new(db.clone());
    let attachments = AttachmentService::new(db.clone());
    let workspace_dir = dir.path();

    let task = create_task(&db, "带附件的任务");
    let note = notes.add_note(&task.task.id, "测试截图").unwrap();

    let src_dir = tempfile::tempdir().unwrap();
    let png_path = src_dir.path().join("截图.png");
    let png_bytes = b"\\x89PNG\\r\\n\\x1a\\nfake-png-content";
    std::fs::write(&png_path, png_bytes).unwrap();

    let added = attachments
        .add_attachments(&note.id, vec![png_path.to_string_lossy().to_string()])
        .unwrap();
    assert_eq!(added.len(), 1);
    let att = &added[0];
    assert_eq!(att.original_name, "截图.png");
    assert_eq!(att.mime_type, "image/png");
    assert_eq!(att.file_size, png_bytes.len() as i64);
    assert_eq!(att.sha256.len(), 64);
    assert!(att.relative_path.starts_with("attachments/"));
    assert!(att.file_exists);

    // 物理文件已复制到工作空间附件目录，源文件保留
    let stored_path = workspace_dir.join(&att.relative_path);
    assert!(stored_path.is_file());
    assert!(png_path.is_file());
    assert_eq!(std::fs::read(&stored_path).unwrap(), png_bytes);
    let stored_name = att.stored_name.clone();

    // 任务详情与列表包含附件元数据
    let detail = tasks.get_task(&task.task.id).unwrap();
    assert_eq!(detail.attachments.len(), 1);
    assert_eq!(detail.attachments[0].id, att.id);
    assert!(detail.attachments[0].file_exists);
    assert_eq!(attachments.list_by_note(&note.id).unwrap().len(), 1);
    assert!(detail.events.iter().any(|e| e.event_type == "ATTACHMENT_ADDED"));

    // 图片预览返回 data URL
    let preview = attachments.preview(&att.id).unwrap();
    assert_eq!(preview.mime_type, "image/png");
    assert!(preview.data_url.starts_with("data:image/png;base64,"));

    // 完整性检查通过
    let check = attachments.check_integrity().unwrap();
    assert!(check.is_ok());
    assert_eq!(check.total, 1);

    // 物理文件丢失时检查报告 missing，且不伪造数据
    std::fs::remove_file(&stored_path).unwrap();
    let check = attachments.check_integrity().unwrap();
    assert!(!check.is_ok());
    assert_eq!(check.missing.len(), 1);
    assert_eq!(check.missing[0].id, att.id);
    let detail = tasks.get_task(&task.task.id).unwrap();
    assert!(!detail.attachments[0].file_exists);

    // 删除附件：元数据与事件移除
    attachments.delete_attachment(&att.id).unwrap();
    let detail = tasks.get_task(&task.task.id).unwrap();
    assert!(detail.attachments.is_empty());
    assert!(detail.events.iter().any(|e| e.event_type == "ATTACHMENT_DELETED"));

    // 删除说明记录时联动清理物理附件
    let att2 = attachments
        .add_attachments(&note.id, vec![src_dir.path().join("截图.png").to_string_lossy().to_string()])
        .unwrap();
    let stored2 = workspace_dir.join(&att2[0].relative_path);
    assert!(stored2.is_file());
    notes.delete_note(&note.id).unwrap();
    assert!(!stored2.exists());
    let detail = tasks.get_task(&task.task.id).unwrap();
    assert!(detail.attachments.is_empty());
    assert!(detail.events.iter().any(|e| e.event_type == "ATTACHMENT_DELETED"
        && e.payload["reason"] == "note_deleted"));
    assert!(detail
        .events
        .iter()
        .any(|e| e.event_type == "NOTE_DELETED" && e.payload["attachment_count"] == 1));

    // 不存在的文件被拒绝
    let note2 = notes.add_note(&task.task.id, "另一条说明").unwrap();
    let err = attachments
        .add_attachments(&note2.id, vec!["Z:/definitely/not/exist.pdf".to_string()])
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_) | AppError::Io(_)));
    let _ = stored_name;
}

#[test]
fn v13_backup_and_restore_includes_attachments() {
    let (_config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let backups = BackupService::new(manager.clone());
    let backup_dir = tempfile::tempdir().unwrap();

    let ws = manager.create_workspace("AttachWs", &parent).unwrap();
    let db = manager.get_open_db(&ws.id).unwrap();
    let task = TaskService::new(db.clone())
        .create_task(create_input("附件备份任务"))
        .unwrap();
    let note = NoteService::new(db.clone())
        .add_note(&task.task.id, "带图说明")
        .unwrap();
    let src_dir = tempfile::tempdir().unwrap();
    let src_file = src_dir.path().join("a.txt");
    std::fs::write(&src_file, b"attachment-backup-content").unwrap();
    let att = AttachmentService::new(db.clone())
        .add_attachments(&note.id, vec![src_file.to_string_lossy().to_string()])
        .unwrap()
        .remove(0);

    let backup = backups
        .backup_workspace(&ws.id, &backup_dir.path().to_string_lossy())
        .unwrap();
    let backup_db = std::path::PathBuf::from(&backup.path);
    let att_dir = backup_attachments_dir(&backup_db);
    assert!(att_dir.is_dir());
    let inner_rel = att
        .relative_path
        .strip_prefix("attachments/")
        .unwrap()
        .to_string();
    assert!(att_dir.join(&inner_rel).is_file());

    let verification = backups.verify_backup(&backup.path).unwrap();
    assert!(verification.valid, "{}", verification.message);
    assert_eq!(verification.attachment_count, 1);
    assert!(verification.missing_attachments.is_empty());

    // 恢复到新目录，附件物理文件一并恢复
    let restore_root = tempfile::tempdir().unwrap();
    let dest = restore_root.path().join("AttachWs_restored");
    let restored = backups
        .restore_workspace(&backup.path, &dest.to_string_lossy())
        .unwrap();
    let restored_db = manager.get_open_db(&restored.id).unwrap();
    let detail = TaskService::new(restored_db.clone())
        .get_task(&task.task.id)
        .unwrap();
    assert_eq!(detail.attachments.len(), 1);
    assert!(detail.attachments[0].file_exists);
    let restored_file = std::path::Path::new(&restored.workspace_path)
        .join(&detail.attachments[0].relative_path);
    assert!(restored_file.is_file());
    assert_eq!(
        std::fs::read(&restored_file).unwrap(),
        b"attachment-backup-content"
    );
    let check = AttachmentService::new(restored_db)
        .check_integrity()
        .unwrap();
    assert!(check.is_ok());

    // 备份包中缺少附件文件：校验仍有效并给出缺失提示，恢复后标记缺失但不阻塞打开
    std::fs::remove_file(att_dir.join(&inner_rel)).unwrap();
    let verification = backups.verify_backup(&backup.path).unwrap();
    assert!(verification.valid);
    assert_eq!(verification.missing_attachments, vec!["a.txt".to_string()]);
    assert!(verification.message.contains("缺少 1 个附件文件"));
    let dest_missing = restore_root.path().join("AttachWs_missing");
    let restored_missing = backups
        .restore_workspace(&backup.path, &dest_missing.to_string_lossy())
        .unwrap();
    let restored_missing_db = manager.get_open_db(&restored_missing.id).unwrap();
    let detail = TaskService::new(restored_missing_db.clone())
        .get_task(&task.task.id)
        .unwrap();
    assert_eq!(detail.attachments.len(), 1);
    assert!(!detail.attachments[0].file_exists);
}

#[test]
fn v13_settings_task_settings_defaults_and_update() {
    let dir = tempfile::tempdir().unwrap();
    let service = SettingsService::new(dir.path().to_path_buf());
    let settings = service.get();
    assert!(!settings.task_settings.require_task_group);
    assert_eq!(
        settings.task_settings.task_list_display_mode,
        TaskListDisplayMode::TwoLevel
    );

    // 旧配置缺失 taskSettings 时使用默认值
    std::fs::write(
        dir.path().join("settings.json"),
        r##"{"version":1,"appearance":{"mode":"light","accentColor":"#123456"}}"##,
    )
    .unwrap();
    let loaded = service.get();
    assert!(!loaded.task_settings.require_task_group);
    assert_eq!(
        loaded.task_settings.task_list_display_mode,
        TaskListDisplayMode::TwoLevel
    );

    // 更新并持久化，保留原有外观设置
    let updated = service
        .update_task_settings(UpdateTaskSettingsInput {
            require_task_group: true,
            task_list_display_mode: TaskListDisplayMode::Compact,
        })
        .unwrap();
    assert!(updated.task_settings.require_task_group);
    assert_eq!(
        updated.task_settings.task_list_display_mode,
        TaskListDisplayMode::Compact
    );
    assert_eq!(updated.appearance.mode, AppearanceMode::Light);
    let reloaded = SettingsService::new(dir.path().to_path_buf()).get();
    assert!(reloaded.task_settings.require_task_group);
    assert_eq!(
        reloaded.task_settings.task_list_display_mode,
        TaskListDisplayMode::Compact
    );

    // 非法展示模式回退默认两级模式，不影响其他字段
    std::fs::write(
        dir.path().join("settings.json"),
        r##"{"version":1,"appearance":{"mode":"dark","accentColor":"#123456"},"taskSettings":{"requireTaskGroup":true,"taskListDisplayMode":"bogus"}}"##,
    )
    .unwrap();
    let loaded = service.get();
    assert!(loaded.task_settings.require_task_group);
    assert_eq!(
        loaded.task_settings.task_list_display_mode,
        TaskListDisplayMode::TwoLevel
    );
}

#[test]
fn v13_agent_access_reads_groups_attachments_and_current_action() {
    let (_config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let ws = manager.create_workspace("AgentV13", &parent).unwrap();
    let db = manager.get_open_db(&ws.id).unwrap();
    let group = GroupService::new(db.clone())
        .create_group(CreateTaskGroupInput {
            workspace_id: ws.id.clone(),
            name: "Agent 事项".into(),
            description: Some("只读访问".into()),
        })
        .unwrap();
    let mut input = create_input("Agent 任务");
    input.group_id = Some(group.id.clone());
    input.current_action = Some("读取当前行动".into());
    let task = TaskService::new(db.clone()).create_task(input).unwrap();
    let note = NoteService::new(db.clone())
        .add_note(&task.task.id, "过程说明")
        .unwrap();
    let src_dir = tempfile::tempdir().unwrap();
    let src_file = src_dir.path().join("spec.txt");
    std::fs::write(&src_file, b"spec").unwrap();
    let att = AttachmentService::new(db.clone())
        .add_attachments(&note.id, vec![src_file.to_string_lossy().to_string()])
        .unwrap()
        .remove(0);

    let agent = AgentAccess::new(manager.clone());
    let groups = agent.list_groups(&ws.id).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].name, "Agent 事项");
    let detail = agent.get_group(&ws.id, &group.id).unwrap();
    assert_eq!(detail.tasks.len(), 1);
    assert_eq!(agent.get_group_tasks(&ws.id, &group.id).unwrap().len(), 1);
    assert!(!agent.get_group_timeline(&ws.id, &group.id).unwrap().is_empty());
    assert_eq!(
        agent.get_task_current_action(&ws.id, &task.task.id).unwrap(),
        "读取当前行动"
    );
    let task_attachments = agent.get_task_attachments(&ws.id, &task.task.id).unwrap();
    assert_eq!(task_attachments.len(), 1);
    assert_eq!(task_attachments[0].id, att.id);
    // 相对路径位于工作空间 attachments 目录下，不暴露绝对路径
    assert!(task_attachments[0].relative_path.starts_with("attachments/"));
    assert!(!task_attachments[0].relative_path.contains(':'));

    // 关闭 Agent 访问后，新增只读接口同样被拒绝
    manager.set_agent_access(&ws.id, false).unwrap();
    assert_eq!(
        agent.list_groups(&ws.id).unwrap_err().code(),
        "AGENT_ACCESS_DENIED"
    );
    assert_eq!(
        agent
            .get_task_attachments(&ws.id, &task.task.id)
            .unwrap_err()
            .code(),
        "AGENT_ACCESS_DENIED"
    );
}

// ---------------------------------------------------------------------------
// V1.3.1：创建关联任务时自动创建或继承事项
// ---------------------------------------------------------------------------

#[test]
fn v131_related_tasks_inherit_existing_group_without_creating_group() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let groups = GroupService::new(db.clone());
    let group = groups
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "已有事项".into(),
            description: None,
        })
        .unwrap();
    let mut input = create_input("原任务");
    input.group_id = Some(group.id.clone());
    let source = tasks.create_task(input).unwrap();

    let follow = tasks
        .create_following_task(related_input(&source.task.id, "后续任务", None))
        .unwrap();
    let derived = tasks
        .create_derived_task(related_input(&source.task.id, "衍生任务", None))
        .unwrap();
    let mut supersede_input = related_input(&source.task.id, "替代任务", None);
    supersede_input.confirm_existing_supersede = true;
    let superseded = tasks.create_superseding_task(supersede_input).unwrap();

    for detail in [&follow, &derived, &superseded] {
        assert_eq!(detail.task.group_id.as_deref(), Some(group.id.as_str()));
        assert!(detail.events.iter().any(|e| {
            e.event_type == "TASK_GROUP_CHANGED" && e.payload["new_group_name"] == "已有事项"
        }));
    }
    // 不创建新事项，原任务归属不变
    let list = groups.list_groups().unwrap();
    assert_eq!(list.len(), 1);
    assert!(!list[0].is_unnamed);
    let source_after = tasks.get_task(&source.task.id).unwrap();
    assert_eq!(source_after.task.group_id.as_deref(), Some(group.id.as_str()));
    assert_eq!(source_after.task.status, STATUS_SUPERSEDED);
    let detail = groups.get_group(&group.id).unwrap();
    assert_eq!(detail.group.task_total, 4);
    assert_eq!(detail.tasks.len(), 4);
}

#[test]
fn v131_related_tasks_create_unnamed_group_when_source_ungrouped() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let groups = GroupService::new(db.clone());

    // FOLLOWS：原任务未归类
    let source_follow = create_task(&db, "未归类后续原任务");
    assert!(source_follow.task.group_id.is_none());
    let follow = tasks
        .create_following_task(related_input(&source_follow.task.id, "后续任务", None))
        .unwrap();
    let group_id = follow.task.group_id.clone().expect("自动创建未命名事项并归入新任务");
    let source_after = tasks.get_task(&source_follow.task.id).unwrap();
    assert_eq!(source_after.task.group_id.as_deref(), Some(group_id.as_str()));
    assert_eq!(source_after.task.status, STATUS_TODO);

    let group_detail = groups.get_group(&group_id).unwrap();
    assert!(group_detail.group.is_unnamed);
    assert_eq!(group_detail.group.name, "");
    assert_eq!(group_detail.group.task_total, 2);
    assert_eq!(group_detail.group.task_pending, 2);
    assert_eq!(group_detail.tasks.len(), 2);

    // 事件：新事项创建、原任务归入、新任务创建 / 归入、关系建立，并共享 operation_id
    let group_timeline = groups.timeline(&group_id).unwrap();
    let created_event = group_timeline
        .iter()
        .find(|e| e.source == "group" && e.event_type == "GROUP_CREATED")
        .expect("事项创建事件");
    assert_eq!(created_event.payload["is_unnamed"], true);
    assert_eq!(created_event.payload["auto_created"], true);
    assert_eq!(
        created_event.payload["source_task_id"],
        source_follow.task.id.as_str()
    );
    let op_id = created_event.payload["operation_id"]
        .as_str()
        .expect("operation_id")
        .to_string();
    let source_group_event = source_after
        .events
        .iter()
        .find(|e| e.event_type == "TASK_GROUP_CHANGED")
        .expect("原任务归入事项事件");
    assert!(source_group_event.payload["old_group_id"].is_null());
    assert_eq!(
        source_group_event.payload["new_group_id"],
        group_id.as_str()
    );
    assert_eq!(source_group_event.payload["new_group_name"], "");
    assert_eq!(source_group_event.payload["operation_id"], op_id.as_str());
    let follow_group_event = follow
        .events
        .iter()
        .find(|e| e.event_type == "TASK_GROUP_CHANGED")
        .expect("新任务归入事项事件");
    assert_eq!(follow_group_event.payload["new_group_id"], group_id.as_str());
    assert_eq!(follow_group_event.payload["new_group_name"], "");
    assert_eq!(follow_group_event.payload["operation_id"], op_id.as_str());
    let relation_event = follow
        .events
        .iter()
        .find(|e| e.event_type == "TASK_RELATION_CREATED")
        .expect("关系创建事件");
    assert_eq!(relation_event.payload["relation_type"], "FOLLOWS");
    assert_eq!(relation_event.payload["operation_id"], op_id.as_str());

    // 事项时间线包含事项创建、原任务加入、新任务加入与关系建立
    assert!(group_timeline.iter().any(|e| {
        e.source == "task"
            && e.event_type == "TASK_GROUP_CHANGED"
            && e.task_id.as_deref() == Some(source_follow.task.id.as_str())
    }));
    assert!(group_timeline.iter().any(|e| {
        e.source == "task"
            && e.event_type == "TASK_CREATED"
            && e.task_id.as_deref() == Some(follow.task.id.as_str())
    }));
    assert!(group_timeline.iter().any(|e| {
        e.source == "task"
            && e.event_type == "TASK_GROUP_CHANGED"
            && e.task_id.as_deref() == Some(follow.task.id.as_str())
    }));
    assert!(group_timeline.iter().any(|e| {
        e.source == "task"
            && e.event_type == "TASK_RELATION_CREATED"
            && e.task_id.as_deref() == Some(source_follow.task.id.as_str())
    }));

    // DERIVED_FROM：原任务状态不变，独立创建自己的未命名事项
    let source_derived = create_task(&db, "未归类衍生原任务");
    let derived = tasks
        .create_derived_task(related_input(&source_derived.task.id, "衍生任务", None))
        .unwrap();
    let derived_group = derived.task.group_id.clone().unwrap();
    assert_ne!(derived_group, group_id);
    let source_derived_after = tasks.get_task(&source_derived.task.id).unwrap();
    assert_eq!(
        source_derived_after.task.group_id.as_deref(),
        Some(derived_group.as_str())
    );
    assert_eq!(source_derived_after.task.status, STATUS_TODO);
    let derived_detail = groups.get_group(&derived_group).unwrap();
    assert!(derived_detail.group.is_unnamed);
    assert_eq!(derived_detail.group.name, "");
    assert_eq!(derived_detail.group.task_total, 2);

    // SUPERSEDES：自动创建未命名事项，同时原任务状态遵循替代规则变为 SUPERSEDED
    let source_supersede = create_task(&db, "未归类替代原任务");
    let superseding = tasks
        .create_superseding_task(related_input(&source_supersede.task.id, "替代任务", None))
        .unwrap();
    let supersede_group = superseding.task.group_id.clone().unwrap();
    assert_ne!(supersede_group, group_id);
    assert_ne!(supersede_group, derived_group);
    let source_supersede_after = tasks.get_task(&source_supersede.task.id).unwrap();
    assert_eq!(
        source_supersede_after.task.group_id.as_deref(),
        Some(supersede_group.as_str())
    );
    assert_eq!(source_supersede_after.task.status, STATUS_SUPERSEDED);
    assert_eq!(superseding.task.status, STATUS_TODO);
    let supersede_detail = groups.get_group(&supersede_group).unwrap();
    assert!(supersede_detail.group.is_unnamed);
    assert_eq!(supersede_detail.group.task_total, 2);

    // 已完成且未归类的原任务创建 FOLLOWS：自动归组但原任务仍保持已完成
    let completed_source = create_task(&db, "已完成未归类原任务");
    tasks
        .complete_task(CompleteTaskInput {
            workspace_id: "ws".into(),
            id: completed_source.task.id.clone(),
            completion_note: None,
        })
        .unwrap();
    let completed_follow = tasks
        .create_following_task(related_input(&completed_source.task.id, "已完成后的后续", None))
        .unwrap();
    let completed_group = completed_follow.task.group_id.clone().unwrap();
    let completed_after = tasks.get_task(&completed_source.task.id).unwrap();
    assert_eq!(completed_after.task.status, STATUS_COMPLETED);
    assert_eq!(
        completed_after.task.group_id.as_deref(),
        Some(completed_group.as_str())
    );
    assert_ne!(completed_group, supersede_group);

    // 共 4 个自动创建的未命名事项，无重复
    assert_eq!(groups.list_groups().unwrap().len(), 4);
}

#[test]
fn v131_naming_unnamed_group_keeps_id_tasks_and_relations() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let groups = GroupService::new(db.clone());

    let source = create_task(&db, "待命名事项原任务");
    let follow = tasks
        .create_following_task(related_input(&source.task.id, "待命名事项后续", None))
        .unwrap();
    let group_id = follow.task.group_id.clone().unwrap();

    // 未命名事项提交空 / 全空白名称并修改描述：保持未命名，不变成看似已命名
    let kept = groups
        .update_group(UpdateTaskGroupInput {
            workspace_id: "ws".into(),
            id: group_id.clone(),
            name: Some("   ".into()),
            description: Some("稍后补充说明".into()),
        })
        .unwrap();
    assert_eq!(kept.id, group_id);
    assert!(kept.is_unnamed);
    assert_eq!(kept.name, "");
    assert_eq!(kept.description, "稍后补充说明");

    // 设置名称：同一事项记录、ID 不变、is_unnamed 清除
    let named = groups
        .update_group(UpdateTaskGroupInput {
            workspace_id: "ws".into(),
            id: group_id.clone(),
            name: Some("  正式名称  ".into()),
            description: None,
        })
        .unwrap();
    assert_eq!(named.id, group_id);
    assert!(!named.is_unnamed);
    assert_eq!(named.name, "正式名称");
    assert_eq!(named.description, "稍后补充说明");

    // 任务归属与任务关系不变
    let source_after = tasks.get_task(&source.task.id).unwrap();
    let follow_after = tasks.get_task(&follow.task.id).unwrap();
    assert_eq!(source_after.task.group_id.as_deref(), Some(group_id.as_str()));
    assert_eq!(follow_after.task.group_id.as_deref(), Some(group_id.as_str()));
    assert_eq!(source_after.relations.len(), 1);
    assert_eq!(follow_after.relations.len(), 1);
    assert_eq!(follow_after.relations[0].related_task_id, source.task.id);

    // 命名事件可追溯（was_unnamed / old_name 为空）
    let timeline = groups.timeline(&group_id).unwrap();
    let rename_event = timeline
        .iter()
        .filter(|e| e.source == "group" && e.event_type == "GROUP_UPDATED")
        .find(|e| e.payload["was_unnamed"] == true)
        .expect("命名事件");
    assert_eq!(rename_event.payload["old_name"], "");
    assert_eq!(rename_event.payload["new_name"], "正式名称");

    // 已命名事项提交空 / 全空白名称被拒绝，不会变成伪未命名
    let err = groups
        .update_group(UpdateTaskGroupInput {
            workspace_id: "ws".into(),
            id: group_id.clone(),
            name: Some("   ".into()),
            description: None,
        })
        .unwrap_err();
    assert!(matches!(err, AppError::InvalidInput(_)));
    let unchanged = groups.list_groups().unwrap();
    assert_eq!(unchanged.len(), 1);
    assert!(!unchanged[0].is_unnamed);
    assert_eq!(unchanged[0].name, "正式名称");

    // 普通新建事项仍要求非空名称，且创建即为已命名
    let normal = groups
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "普通事项".into(),
            description: None,
        })
        .unwrap();
    assert!(!normal.is_unnamed);
    assert!(matches!(
        groups
            .create_group(CreateTaskGroupInput {
                workspace_id: "ws".into(),
                name: "  ".into(),
                description: None,
            })
            .unwrap_err(),
        AppError::InvalidInput(_)
    ));
}

#[test]
fn v131_explicit_group_selection_does_not_move_source() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let groups = GroupService::new(db.clone());
    let group_x = groups
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "事项 X".into(),
            description: None,
        })
        .unwrap();
    let group_y = groups
        .create_group(CreateTaskGroupInput {
            workspace_id: "ws".into(),
            name: "事项 Y".into(),
            description: None,
        })
        .unwrap();

    // 原任务未归类，用户主动指定其他已有事项：新任务进入该事项，原任务保持未归类，不创建未命名事项
    let source = create_task(&db, "未归类原任务");
    let mut selected = related_input(&source.task.id, "归入事项 X 的衍生任务", None);
    selected.group_id = Some(Some(group_x.id.clone()));
    let derived = tasks.create_derived_task(selected).unwrap();
    assert_eq!(derived.task.group_id.as_deref(), Some(group_x.id.as_str()));
    let source_after = tasks.get_task(&source.task.id).unwrap();
    assert!(source_after.task.group_id.is_none());
    assert!(!source_after
        .events
        .iter()
        .any(|e| e.event_type == "TASK_GROUP_CHANGED"));
    assert_eq!(groups.list_groups().unwrap().len(), 2);

    // 原任务未归类，用户明确选择“不归入任何事项”：不创建事项、不迁移原任务
    let mut none_input = related_input(&source.task.id, "不归入的后续任务", None);
    none_input.group_id = Some(None);
    let follow = tasks.create_following_task(none_input).unwrap();
    assert!(follow.task.group_id.is_none());
    assert!(tasks.get_task(&source.task.id).unwrap().task.group_id.is_none());
    assert_eq!(groups.list_groups().unwrap().len(), 2);

    // 原任务已有事项，用户指定另一个事项：新任务进入所选事项，原任务留在原事项，不合并事项
    let mut grouped_input = create_input("事项 X 原任务");
    grouped_input.group_id = Some(group_x.id.clone());
    let grouped_source = tasks.create_task(grouped_input).unwrap();
    let mut switch_input = related_input(&grouped_source.task.id, "改投事项 Y 的后续任务", None);
    switch_input.group_id = Some(Some(group_y.id.clone()));
    let switched = tasks.create_following_task(switch_input).unwrap();
    assert_eq!(switched.task.group_id.as_deref(), Some(group_y.id.as_str()));
    let grouped_source_after = tasks.get_task(&grouped_source.task.id).unwrap();
    assert_eq!(
        grouped_source_after.task.group_id.as_deref(),
        Some(group_x.id.as_str())
    );
    let x_detail = groups.get_group(&group_x.id).unwrap();
    let y_detail = groups.get_group(&group_y.id).unwrap();
    assert_eq!(x_detail.group.task_total, 2);
    assert_eq!(y_detail.group.task_total, 1);

    // 指定不存在的目标事项仍被拒绝，且不留下事项或归属变化
    let mut bad = related_input(&source.task.id, "坏事项", None);
    bad.group_id = Some(Some("missing-group".into()));
    assert_eq!(
        tasks.create_following_task(bad).unwrap_err().code(),
        "GROUP_NOT_FOUND"
    );
    assert_eq!(groups.list_groups().unwrap().len(), 2);
    assert!(tasks.get_task(&source.task.id).unwrap().task.group_id.is_none());
}

#[test]
fn v131_failed_related_task_rolls_back_unnamed_group_and_source_group() {
    // 模拟关系写入失败：新任务、关系、事件、自动事项与原任务归组整体回滚
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let groups = GroupService::new(db.clone());
    let source = create_task(&db, "无事项原任务");
    db.with_conn(|conn| {
        conn.execute_batch(
            "CREATE TRIGGER fail_relation_insert BEFORE INSERT ON task_relations
             BEGIN SELECT RAISE(ABORT, 'simulated relation failure'); END;",
        )?;
        Ok(())
    })
    .unwrap();
    let mut failed_input = related_input(&source.task.id, "衍生失败", None);
    failed_input.request_id = Some("req-retry-after-failure".into());
    assert!(tasks.create_derived_task(failed_input).is_err());

    assert!(groups.list_groups().unwrap().is_empty());
    let source_after = tasks.get_task(&source.task.id).unwrap();
    assert!(source_after.task.group_id.is_none());
    assert_eq!(source_after.task.status, STATUS_TODO);
    assert!(source_after.relations.is_empty());
    assert!(!source_after
        .events
        .iter()
        .any(|e| e.event_type == "TASK_GROUP_CHANGED"));
    assert_eq!(tasks.list_pending().unwrap().len(), 1);

    // 失败不占用幂等键：移除故障后同一请求键可正常创建
    db.with_conn(|conn| {
        conn.execute_batch("DROP TRIGGER fail_relation_insert;")?;
        Ok(())
    })
    .unwrap();
    let mut retry_input = related_input(&source.task.id, "衍生成功", None);
    retry_input.request_id = Some("req-retry-after-failure".into());
    let created = tasks.create_derived_task(retry_input).unwrap();
    let group_id = created.task.group_id.clone().unwrap();
    assert_eq!(groups.list_groups().unwrap().len(), 1);
    assert_eq!(
        tasks.get_task(&source.task.id).unwrap().task.group_id.as_deref(),
        Some(group_id.as_str())
    );

    // 模拟替代流程中原任务状态更新失败：自动事项与归组同样回滚
    let (_dir2, db2) = test_db();
    let tasks2 = TaskService::new(db2.clone());
    let groups2 = GroupService::new(db2.clone());
    let source2 = create_task(&db2, "无事项替代原任务");
    db2.with_conn(|conn| {
        conn.execute_batch(
            "CREATE TRIGGER fail_supersede_update BEFORE UPDATE ON tasks
             WHEN NEW.status = 4
             BEGIN SELECT RAISE(ABORT, 'simulated status failure'); END;",
        )?;
        Ok(())
    })
    .unwrap();
    assert!(tasks2
        .create_superseding_task(related_input(&source2.task.id, "替代失败", None))
        .is_err());
    assert!(groups2.list_groups().unwrap().is_empty());
    let source2_after = tasks2.get_task(&source2.task.id).unwrap();
    assert!(source2_after.task.group_id.is_none());
    assert_eq!(source2_after.task.status, STATUS_TODO);
    assert!(source2_after.relations.is_empty());
    assert_eq!(tasks2.list_pending().unwrap().len(), 1);
}

#[test]
fn v131_related_task_request_id_is_idempotent() {
    let (_dir, db) = test_db();
    let tasks = TaskService::new(db.clone());
    let groups = GroupService::new(db.clone());
    let source = create_task(&db, "幂等原任务");

    let mut first_input = related_input(&source.task.id, "幂等后续任务", None);
    first_input.request_id = Some("req-follow-1".into());
    let first = tasks.create_following_task(first_input).unwrap();
    let mut retry_input = related_input(&source.task.id, "幂等后续任务", None);
    retry_input.request_id = Some("req-follow-1".into());
    let second = tasks.create_following_task(retry_input).unwrap();
    assert_eq!(first.task.id, second.task.id);

    // 不重复创建事项、任务与关系
    let list = groups.list_groups().unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].is_unnamed);
    assert_eq!(list[0].task_total, 2);
    assert_eq!(tasks.list_pending().unwrap().len(), 2);
    let source_after = tasks.get_task(&source.task.id).unwrap();
    assert_eq!(source_after.relations.len(), 1);

    // 不同的请求键视为新的操作
    let mut third_input = related_input(&source.task.id, "第二个后续任务", None);
    third_input.request_id = Some("req-follow-2".into());
    let third = tasks.create_following_task(third_input).unwrap();
    assert_ne!(third.task.id, first.task.id);
    assert_eq!(third.task.group_id, first.task.group_id);
    assert_eq!(groups.list_groups().unwrap().len(), 1);
    assert_eq!(tasks.get_task(&source.task.id).unwrap().relations.len(), 2);

    // 空白请求键视为未提供（保持旧行为，可创建新任务）
    let mut blank_input = related_input(&source.task.id, "空白请求键任务", None);
    blank_input.request_id = Some("   ".into());
    let blank = tasks.create_following_task(blank_input).unwrap();
    assert_ne!(blank.task.id, third.task.id);

    // SUPERSEDES 幂等重放发生在 SUPERSEDE_EXISTS 校验之前：重复提交直接返回已创建任务
    let source2 = create_task(&db, "幂等替代原任务");
    let mut sup_input = related_input(&source2.task.id, "幂等替代任务", None);
    sup_input.request_id = Some("req-supersede-1".into());
    let sup_first = tasks.create_superseding_task(sup_input).unwrap();
    let mut sup_retry = related_input(&source2.task.id, "幂等替代任务", None);
    sup_retry.request_id = Some("req-supersede-1".into());
    let sup_second = tasks.create_superseding_task(sup_retry).unwrap();
    assert_eq!(sup_first.task.id, sup_second.task.id);
    let source2_after = tasks.get_task(&source2.task.id).unwrap();
    assert_eq!(source2_after.relations.len(), 1);
    assert_eq!(source2_after.task.status, STATUS_SUPERSEDED);
    assert_eq!(groups.list_groups().unwrap().len(), 2);
}

#[test]
fn v131_backup_restore_and_agent_read_preserve_unnamed_group() {
    let (_config, data, manager) = test_manager();
    let parent = data.path().to_string_lossy().to_string();
    let backups = BackupService::new(manager.clone());
    let backup_dir = tempfile::tempdir().unwrap();

    let ws = manager.create_workspace("UnnamedGroupWs", &parent).unwrap();
    let db = manager.get_open_db(&ws.id).unwrap();
    let tasks = TaskService::new(db.clone());
    let source = tasks.create_task(create_input("备份用未归类原任务")).unwrap();
    let follow = tasks
        .create_following_task(related_input(&source.task.id, "备份用后续任务", None))
        .unwrap();
    let group_id = follow.task.group_id.clone().unwrap();

    // AgentAccess 只读查询可看到未命名事项与其成员任务
    let agent = AgentAccess::new(manager.clone());
    let agent_groups = agent.list_groups(&ws.id).unwrap();
    assert_eq!(agent_groups.len(), 1);
    assert!(agent_groups[0].is_unnamed);
    assert_eq!(agent_groups[0].name, "");
    assert_eq!(agent_groups[0].task_total, 2);
    let agent_detail = agent.get_group(&ws.id, &group_id).unwrap();
    assert!(agent_detail.group.is_unnamed);
    assert_eq!(agent_detail.tasks.len(), 2);

    let backup = backups
        .backup_workspace(&ws.id, &backup_dir.path().to_string_lossy())
        .unwrap();
    let verification = backups.verify_backup(&backup.path).unwrap();
    assert!(verification.valid, "{}", verification.message);

    let restore_root = tempfile::tempdir().unwrap();
    let dest = restore_root.path().join("restored");
    let restored = backups
        .restore_workspace(&backup.path, &dest.to_string_lossy())
        .unwrap();
    assert_eq!(restored.id, ws.id);
    let restored_db = manager.get_open_db(&ws.id).unwrap();
    let restored_groups = GroupService::new(restored_db.clone());
    let group_detail = restored_groups.get_group(&group_id).unwrap();
    assert!(group_detail.group.is_unnamed);
    assert_eq!(group_detail.group.name, "");
    assert_eq!(group_detail.group.task_total, 2);
    let restored_tasks = TaskService::new(restored_db);
    let source_restored = restored_tasks.get_task(&source.task.id).unwrap();
    assert_eq!(source_restored.task.group_id.as_deref(), Some(group_id.as_str()));
    assert_eq!(source_restored.relations.len(), 1);
    assert_eq!(source_restored.relations[0].relation_type, "FOLLOWS");
    let follow_restored = restored_tasks.get_task(&follow.task.id).unwrap();
    assert_eq!(follow_restored.task.group_id.as_deref(), Some(group_id.as_str()));
}
