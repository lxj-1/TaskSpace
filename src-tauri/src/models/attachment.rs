use serde::{Deserialize, Serialize};

/// 过程记录附件元数据。物理文件保存在工作空间 `attachments/` 目录下，
/// `relative_path` 为相对工作空间根目录的路径（如 `attachments/ab/<uuid>.jpg`）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: String,
    pub note_id: String,
    pub original_name: String,
    pub stored_name: String,
    pub relative_path: String,
    pub mime_type: String,
    pub file_size: i64,
    pub sha256: String,
    pub created_at: i64,
    /// 物理文件当前是否存在（读取时实时检测，不落库）。
    pub file_exists: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddAttachmentsInput {
    pub workspace_id: String,
    pub note_id: String,
    /// 用户选择的源文件绝对路径（由文件选择框或拖拽提供）。
    pub source_paths: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentIdInput {
    pub workspace_id: String,
    pub id: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentListInput {
    pub workspace_id: String,
    pub note_id: String,
}

/// 仅需工作空间上下文的附件操作输入（如完整性检查）。
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentCheckInput {
    pub workspace_id: String,
}

/// 图片预览结果（base64 data URL），仅用于图片附件预览。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentPreview {
    pub id: String,
    pub mime_type: String,
    pub data_url: String,
}

/// 工作空间附件完整性检查结果。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentCheckResult {
    pub total: i64,
    pub missing: Vec<Attachment>,
    pub corrupted: Vec<Attachment>,
}

impl AttachmentCheckResult {
    pub fn is_ok(&self) -> bool {
        self.missing.is_empty() && self.corrupted.is_empty()
    }
}
