use std::sync::Arc;

use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::note::TaskNote;
use crate::models::step::TaskStep;
use crate::models::task::{TaskDetail, TaskEvent, TaskRelationView, TaskSummary};
use crate::models::workspace::WorkspaceInfo;
use crate::services::search_service::{SearchQuery, SearchResult, SearchService};
use crate::services::task_service::TaskService;
use crate::workspace::manager::WorkspaceManager;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentTaskStatus {
    Pending,
    Completed,
    Cancelled,
    OnHold,
    Superseded,
    All,
}

/// Agent 只读访问层。
///
/// 未来 CLI / MCP Server 接入时必须通过本层访问工作空间数据，不允许直接读写
/// SQLite 文件。本层只提供只读方法，且尊重每个工作空间的 Agent 访问开关。
pub struct AgentAccess {
    workspaces: Arc<WorkspaceManager>,
}

impl AgentAccess {
    pub fn new(workspaces: Arc<WorkspaceManager>) -> Self {
        Self { workspaces }
    }

    /// 仅返回已开启 Agent 访问的工作空间。
    pub fn list_workspaces(&self) -> AppResult<Vec<WorkspaceInfo>> {
        let list = self
            .workspaces
            .list_workspaces()?
            .into_iter()
            .filter(|w| w.agent_enabled)
            .collect();
        Ok(list)
    }

    fn ensure_workspace(&self, workspace_id: &str) -> AppResult<WorkspaceInfo> {
        let info = self
            .workspaces
            .list_workspaces()?
            .into_iter()
            .find(|w| w.id == workspace_id)
            .ok_or(AppError::WorkspaceNotFound)?;
        if !info.agent_enabled {
            return Err(AppError::AgentAccessDenied);
        }
        Ok(info)
    }

    fn ensure_db(&self, workspace_id: &str) -> AppResult<Arc<WorkspaceDb>> {
        let info = self.ensure_workspace(workspace_id)?;
        if !info.is_open {
            self.workspaces.open_workspace(workspace_id)?;
        }
        self.workspaces.get_open_db(workspace_id)
    }

    pub fn list_tasks(
        &self,
        workspace_id: &str,
        status: AgentTaskStatus,
    ) -> AppResult<Vec<TaskSummary>> {
        let db = self.ensure_db(workspace_id)?;
        let service = TaskService::new(db);
        match status {
            AgentTaskStatus::Pending => service.list_pending(),
            AgentTaskStatus::Completed => service.list_completed(),
            AgentTaskStatus::Cancelled
            | AgentTaskStatus::OnHold
            | AgentTaskStatus::Superseded => {
                let wanted = match status {
                    AgentTaskStatus::Cancelled => 2,
                    AgentTaskStatus::OnHold => 3,
                    AgentTaskStatus::Superseded => 4,
                    _ => unreachable!(),
                };
                Ok(service
                    .list_terminated()?
                    .into_iter()
                    .filter(|t| t.status == wanted)
                    .collect())
            }
            AgentTaskStatus::All => {
                let mut all = service.list_pending()?;
                all.extend(service.list_completed()?);
                all.extend(service.list_terminated()?);
                Ok(all)
            }
        }
    }

    pub fn search_tasks(
        &self,
        workspace_id: &str,
        mut query: SearchQuery,
    ) -> AppResult<Vec<SearchResult>> {
        let db = self.ensure_db(workspace_id)?;
        query.workspace_id = workspace_id.to_string();
        SearchService::new(db).search(query)
    }

    pub fn get_task(&self, workspace_id: &str, task_id: &str) -> AppResult<TaskDetail> {
        let db = self.ensure_db(workspace_id)?;
        TaskService::new(db).get_task(task_id)
    }

    pub fn get_task_notes(&self, workspace_id: &str, task_id: &str) -> AppResult<Vec<TaskNote>> {
        Ok(self.get_task(workspace_id, task_id)?.notes)
    }

    pub fn get_task_steps(&self, workspace_id: &str, task_id: &str) -> AppResult<Vec<TaskStep>> {
        Ok(self.get_task(workspace_id, task_id)?.steps)
    }

    pub fn get_task_events(&self, workspace_id: &str, task_id: &str) -> AppResult<Vec<TaskEvent>> {
        Ok(self.get_task(workspace_id, task_id)?.events)
    }

    pub fn get_task_relations(
        &self,
        workspace_id: &str,
        task_id: &str,
    ) -> AppResult<Vec<TaskRelationView>> {
        Ok(self.get_task(workspace_id, task_id)?.relations)
    }
}
