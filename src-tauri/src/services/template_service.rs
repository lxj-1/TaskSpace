use std::collections::HashSet;
use std::sync::Arc;

use crate::database::repositories::template_repository;
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::task::{CreateTaskInput, TaskDetail};
use crate::models::template::{
    CreateTaskFromTemplateInput, CreateTemplateInput, TaskTemplate, TemplateStep, TemplateStepInput,
    UpdateTemplateInput,
};
use crate::services::task_service::TaskService;
use crate::utils::{new_id, now_ms, optional_text, require_text};

const MAX_TEMPLATE_NAME: usize = 100;
const MAX_TEMPLATE_DESCRIPTION: usize = 5_000;
const MAX_STEP_TITLE: usize = 200;

pub struct TemplateService {
    db: Arc<WorkspaceDb>,
}

impl TemplateService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    fn load_template(conn: &rusqlite::Connection, id: &str) -> AppResult<TaskTemplate> {
        let mut template = template_repository::find_template(conn, id)?
            .ok_or(AppError::TemplateNotFound)?;
        template.steps = template_repository::list_steps(conn, &template.id)?;
        Ok(template)
    }

    /// 创建模板及其步骤。
    pub fn create_template(&self, input: CreateTemplateInput) -> AppResult<TaskTemplate> {
        let name = require_text(&input.name, "模板名称", MAX_TEMPLATE_NAME)?;
        let description = optional_text(
            input.description.as_deref().unwrap_or(""),
            "模板说明",
            MAX_TEMPLATE_DESCRIPTION,
        )?;
        let mut step_titles = Vec::with_capacity(input.steps.len());
        for step in &input.steps {
            step_titles.push(require_text(&step.title, "步骤标题", MAX_STEP_TITLE)?);
        }
        self.db.with_tx(|tx| {
            let now = now_ms();
            let template_id = new_id();
            let template = TaskTemplate {
                id: template_id.clone(),
                name,
                description,
                created_at: now,
                updated_at: now,
                steps: Vec::new(),
            };
            template_repository::insert_template(tx, &template)?;
            for (index, title) in step_titles.into_iter().enumerate() {
                template_repository::insert_step(
                    tx,
                    &TemplateStep {
                        id: new_id(),
                        template_id: template_id.clone(),
                        title,
                        sort_order: index as i64,
                    },
                )?;
            }
            Self::load_template(tx, &template_id)
        })
    }

    /// 更新模板基础信息与步骤列表。
    ///
    /// `steps: Some(list)` 时按列表同步：带已有 ID 的步骤更新标题与顺序，新步骤插入，
    /// 未出现在列表中的旧步骤删除。修改模板不会影响已创建的任务。
    pub fn update_template(&self, input: UpdateTemplateInput) -> AppResult<TaskTemplate> {
        // 提前校验输入，避免进入事务后才发现错误。
        let new_name = match &input.name {
            Some(name) => Some(require_text(name, "模板名称", MAX_TEMPLATE_NAME)?),
            None => None,
        };
        let new_description = match &input.description {
            Some(description) => Some(optional_text(
                description,
                "模板说明",
                MAX_TEMPLATE_DESCRIPTION,
            )?),
            None => None,
        };
        let new_steps = match &input.steps {
            Some(steps) => {
                let mut validated = Vec::with_capacity(steps.len());
                for step in steps {
                    validated.push(TemplateStepInput {
                        id: step.id.clone(),
                        title: require_text(&step.title, "步骤标题", MAX_STEP_TITLE)?,
                    });
                }
                Some(validated)
            }
            None => None,
        };

        self.db.with_tx(|tx| {
            let mut template = template_repository::find_template(tx, &input.id)?
                .ok_or(AppError::TemplateNotFound)?;
            let now = now_ms();
            let mut changed = false;

            if let Some(name) = new_name {
                if name != template.name {
                    template.name = name;
                    changed = true;
                }
            }
            if let Some(description) = new_description {
                if description != template.description {
                    template.description = description;
                    changed = true;
                }
            }

            if let Some(steps) = new_steps {
                let existing = template_repository::list_steps(tx, &template.id)?;
                let existing_ids: HashSet<String> = existing.iter().map(|s| s.id.clone()).collect();
                let mut kept: HashSet<String> = HashSet::new();
                for (index, step) in steps.iter().enumerate() {
                    match &step.id {
                        Some(id) if existing_ids.contains(id) => {
                            if !kept.insert(id.clone()) {
                                return Err(AppError::InvalidInput(
                                    "模板步骤 ID 重复".into(),
                                ));
                            }
                            template_repository::update_step(tx, id, &step.title, index as i64)?;
                        }
                        Some(id) => {
                            return Err(AppError::InvalidInput(format!(
                                "模板步骤不存在：{id}"
                            )));
                        }
                        None => {
                            template_repository::insert_step(
                                tx,
                                &TemplateStep {
                                    id: new_id(),
                                    template_id: template.id.clone(),
                                    title: step.title.clone(),
                                    sort_order: index as i64,
                                },
                            )?;
                        }
                    }
                }
                for old in existing {
                    if !kept.contains(&old.id) {
                        template_repository::delete_step(tx, &old.id)?;
                    }
                }
                changed = true;
            }

            if changed {
                template.updated_at = now;
                template_repository::update_template(tx, &template)?;
            }
            Self::load_template(tx, &template.id)
        })
    }

    /// 软删除模板。已创建任务的步骤与 template_id 记录保持不变。
    pub fn delete_template(&self, id: &str) -> AppResult<()> {
        self.db.with_tx(|tx| {
            let template = template_repository::find_template(tx, id)?
                .ok_or(AppError::TemplateNotFound)?;
            template_repository::soft_delete_template(tx, &template.id, now_ms())?;
            Ok(())
        })
    }

    pub fn list_templates(&self) -> AppResult<Vec<TaskTemplate>> {
        self.db.with_conn(|conn| {
            let mut templates = template_repository::list_templates(conn)?;
            for template in &mut templates {
                template.steps = template_repository::list_steps(conn, &template.id)?;
            }
            Ok(templates)
        })
    }

    pub fn get_template(&self, id: &str) -> AppResult<TaskTemplate> {
        self.db.with_conn(|conn| Self::load_template(conn, id))
    }

    /// 从模板创建待办：复制模板步骤到任务步骤，`completed_step_ids` 中的模板步骤
    /// 会被初始化为已完成。任务创建后与模板完全独立。
    pub fn create_task_from_template(
        &self,
        input: CreateTaskFromTemplateInput,
    ) -> AppResult<TaskDetail> {
        let template = self.get_template(&input.template_id)?;
        let title = match input.title {
            Some(title) if !title.trim().is_empty() => title,
            _ => template.name.clone(),
        };
        let description = input.description.unwrap_or(template.description.clone());
        let create_input = CreateTaskInput {
            workspace_id: input.workspace_id,
            title,
            description: Some(description),
            due_at: input.due_at,
            reminder_at: input.reminder_at,
            priority: input.priority,
            template_id: Some(template.id),
            completed_step_ids: input.completed_step_ids,
            scheduled_date: None,
            group_id: input.group_id,
            current_action: input.current_action,
        };
        TaskService::new(self.db.clone()).create_task(create_input)
    }
}
