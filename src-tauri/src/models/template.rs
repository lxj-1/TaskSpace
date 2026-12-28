use serde::{Deserialize, Serialize};

/// 模板步骤。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TemplateStep {
    pub id: String,
    pub template_id: String,
    pub title: String,
    pub sort_order: i64,
}

/// 待办模板（含步骤）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TaskTemplate {
    pub id: String,
    pub name: String,
    pub description: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub steps: Vec<TemplateStep>,
}

/// 模板步骤输入。`id` 存在表示保留并更新原步骤；不存在表示新增步骤。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateStepInput {
    #[serde(default)]
    pub id: Option<String>,
    pub title: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTemplateInput {
    pub workspace_id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub steps: Vec<TemplateStepInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateTemplateInput {
    pub workspace_id: String,
    pub id: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// 提供时整体同步步骤列表（新增、更新、删除、排序）。
    #[serde(default)]
    pub steps: Option<Vec<TemplateStepInput>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateIdInput {
    pub workspace_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateListInput {
    pub workspace_id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTaskFromTemplateInput {
    pub workspace_id: String,
    pub template_id: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub due_at: Option<i64>,
    #[serde(default)]
    pub reminder_at: Option<i64>,
    #[serde(default)]
    pub priority: Option<i64>,
    /// 预先勾选为已完成的模板步骤 ID。
    #[serde(default)]
    pub completed_step_ids: Vec<String>,
    /// 可选：所属事项 ID。
    #[serde(default)]
    pub group_id: Option<String>,
    /// 可选：当前行动。
    #[serde(default)]
    pub current_action: Option<String>,
}
