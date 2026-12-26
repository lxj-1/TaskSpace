use serde::{Deserialize, Serialize};

/// 工作空间对外信息（列表 / 操作返回）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    pub id: String,
    pub name: String,
    pub database_path: String,
    pub workspace_path: String,
    pub created_at: i64,
    pub is_open: bool,
    pub is_default: bool,
    /// ok / missing / invalid
    pub status: String,
    /// 是否允许未来 Agent 只读访问
    pub agent_enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorkspaceInput {
    pub name: String,
    /// 工作空间存放的父目录（将在其中创建以名称命名的子目录）
    pub parent_path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceIdInput {
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenameWorkspaceInput {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelocateWorkspaceInput {
    pub id: String,
    pub new_path: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetAgentAccessInput {
    pub id: String,
    pub enabled: bool,
}
