use serde::Serialize;

/// 返回给前端的统一错误结构。
///
/// Rust 内部错误不会直接暴露给前端，只暴露稳定的错误代码与可读的中文信息。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: String,
    pub message: String,
}

impl ApiError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::new("INTERNAL_ERROR", message)
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}] {}", self.code, self.message)
    }
}

impl std::error::Error for ApiError {}

/// 业务层统一错误类型。Command 层通过 `From<AppError> for ApiError` 转换。
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    InvalidInput(String),

    #[error("工作空间不存在")]
    WorkspaceNotFound,

    #[error("工作空间「{0}」未打开")]
    WorkspaceNotOpen(String),

    #[error("工作空间路径不存在：{0}")]
    WorkspacePathMissing(String),

    #[error("工作空间路径已被占用：{0}")]
    WorkspacePathInUse(String),

    #[error("工作空间名称已存在：{0}")]
    WorkspaceNameDuplicate(String),

    #[error("工作空间数据无效：{0}")]
    WorkspaceInvalid(String),

    #[error("工作空间正在使用中：{0}")]
    WorkspaceInUse(String),

    #[error("工作空间数据库损坏：{0}")]
    WorkspaceDatabaseCorrupt(String),

    #[error("任务不存在")]
    TaskNotFound,

    #[error("任务已完成")]
    TaskAlreadyCompleted,

    #[error("任务已被其他任务替代：{0}")]
    SupersedeExists(String),

    #[error("快捷键不可用：{0}")]
    ShortcutUnavailable(String),

    #[error("说明记录不存在")]
    NoteNotFound,

    #[error("事项不存在")]
    TaskGroupNotFound,

    #[error("附件不存在")]
    AttachmentNotFound,

    #[error("步骤不存在")]
    StepNotFound,

    #[error("模板不存在")]
    TemplateNotFound,

    #[error("提醒不存在")]
    ReminderNotFound,

    #[error("提醒时间无效：{0}")]
    ReminderInvalidTime(String),

    #[error("搜索结果错误：{0}")]
    SearchError(String),

    #[error("备份无效：{0}")]
    BackupInvalid(String),

    #[error("数据库迁移失败：{0}")]
    MigrationFailed(String),

    #[error("该工作空间未开启 Agent 访问")]
    AgentAccessDenied,

    #[error("数据库错误：{0}")]
    Database(#[from] rusqlite::Error),

    #[error("文件读写错误：{0}")]
    Io(#[from] std::io::Error),

    #[error("数据序列化错误：{0}")]
    Serde(#[from] serde_json::Error),

    #[error("内部错误：{0}")]
    Internal(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            AppError::InvalidInput(_) => "INVALID_INPUT",
            AppError::WorkspaceNotFound => "WORKSPACE_NOT_FOUND",
            AppError::WorkspaceNotOpen(_) => "WORKSPACE_NOT_OPEN",
            AppError::WorkspacePathMissing(_) => "WORKSPACE_PATH_MISSING",
            AppError::WorkspacePathInUse(_) => "WORKSPACE_PATH_IN_USE",
            AppError::WorkspaceNameDuplicate(_) => "WORKSPACE_NAME_DUPLICATE",
            AppError::WorkspaceInvalid(_) => "WORKSPACE_DATABASE_ERROR",
            AppError::WorkspaceInUse(_) => "WORKSPACE_IN_USE",
            AppError::WorkspaceDatabaseCorrupt(_) => "WORKSPACE_DATABASE_ERROR",
            AppError::TaskNotFound => "TASK_NOT_FOUND",
            AppError::TaskAlreadyCompleted => "TASK_ALREADY_COMPLETED",
            AppError::SupersedeExists(_) => "SUPERSEDE_EXISTS",
            AppError::ShortcutUnavailable(_) => "SHORTCUT_UNAVAILABLE",
            AppError::NoteNotFound => "NOTE_NOT_FOUND",
            AppError::TaskGroupNotFound => "GROUP_NOT_FOUND",
            AppError::AttachmentNotFound => "ATTACHMENT_NOT_FOUND",
            AppError::StepNotFound => "STEP_NOT_FOUND",
            AppError::TemplateNotFound => "TEMPLATE_NOT_FOUND",
            AppError::ReminderNotFound => "REMINDER_NOT_FOUND",
            AppError::ReminderInvalidTime(_) => "REMINDER_INVALID_TIME",
            AppError::SearchError(_) => "SEARCH_ERROR",
            AppError::BackupInvalid(_) => "BACKUP_INVALID",
            AppError::MigrationFailed(_) => "DATABASE_MIGRATION_FAILED",
            AppError::AgentAccessDenied => "AGENT_ACCESS_DENIED",
            AppError::Database(_) => "WORKSPACE_DATABASE_ERROR",
            AppError::Io(_) => "IO_ERROR",
            AppError::Serde(_) => "INTERNAL_ERROR",
            AppError::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

impl From<AppError> for ApiError {
    fn from(err: AppError) -> Self {
        ApiError::new(err.code(), err.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
