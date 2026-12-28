export const STATUS_TODO = 0;
/** 兼容 V1.0/V1.1 命名：待办状态即 TODO */
export const STATUS_PENDING = 0;
export const STATUS_COMPLETED = 1;
export const STATUS_CANCELLED = 2;
export const STATUS_ON_HOLD = 3;
export const STATUS_SUPERSEDED = 4;

export interface Task {
  id: string;
  title: string;
  description: string;
  status: number;
  priority: number;
  createdAt: number;
  updatedAt: number;
  dueAt: number | null;
  completedAt: number | null;
  completionNote: string;
  templateId: string | null;
  deletedAt: number | null;
  /** 计划完成日期（YYYY-MM-DD），与截止时间独立 */
  scheduledDate: string | null;
  /** 非活动状态（已取消 / 已搁置 / 已替代）的原因 */
  statusReason: string;
  /** 进入当前状态的时间（UTC 毫秒） */
  statusChangedAt: number | null;
  /** 所属事项 ID（未归类为 null） */
  groupId: string | null;
  /** 当前行动（可为空字符串） */
  currentAction: string;
}

export interface TaskSummary {
  id: string;
  title: string;
  description: string;
  status: number;
  priority: number;
  createdAt: number;
  updatedAt: number;
  dueAt: number | null;
  completedAt: number | null;
  completionNote: string;
  stepTotal: number;
  stepCompleted: number;
  noteCount: number;
  reminderAt: number | null;
  scheduledDate: string | null;
  statusReason: string;
  statusChangedAt: number | null;
  groupId: string | null;
  currentAction: string;
}

export interface TaskNote {
  id: string;
  taskId: string;
  content: string;
  createdAt: number;
  updatedAt: number;
}

export interface TaskStep {
  id: string;
  taskId: string;
  title: string;
  sortOrder: number;
  isCompleted: boolean;
  completedAt: number | null;
}

export const REMINDER_PENDING = 0;
export const REMINDER_FIRED = 1;
export const REMINDER_CANCELLED = 2;

export interface Reminder {
  id: string;
  taskId: string;
  remindAt: number;
  /** 0 待提醒 / 1 已触发 / 2 已取消 */
  status: number;
  notifiedAt: number | null;
  createdAt: number;
  updatedAt: number;
}

export interface TaskEvent {
  id: string;
  taskId: string;
  eventType: string;
  payload: Record<string, unknown>;
  createdAt: number;
}

export type RelationType = "DERIVED_FROM" | "SUPERSEDES" | "FOLLOWS";
export type RelationRole = "source" | "target";

/** 任务关系视图：包含关联任务的标题与状态快照 */
export interface TaskRelationView {
  id: string;
  relationType: RelationType | string;
  note: string;
  createdAt: number;
  /** 当前任务在关系中的角色：source（新任务） / target（原任务） */
  role: RelationRole | string;
  relatedTaskId: string;
  relatedTitle: string;
  relatedStatus: number;
  relatedStatusReason: string;
  relatedCreatedAt: number;
  relatedCompletedAt: number | null;
  /** 关联任务软删除时间（软删除不移除任务关系） */
  relatedDeletedAt: number | null;
}

/** 过程记录附件元数据 */
export interface Attachment {
  id: string;
  noteId: string;
  originalName: string;
  storedName: string;
  /** 工作空间内相对路径（attachments/...） */
  relativePath: string;
  mimeType: string;
  fileSize: number;
  sha256: string;
  createdAt: number;
  /** 物理文件当前是否存在（读取时实时检测） */
  fileExists: boolean;
}

export interface AttachmentPreview {
  id: string;
  mimeType: string;
  /** base64 data URL，仅图片附件支持 */
  dataUrl: string;
}

export interface AttachmentCheckResult {
  total: number;
  missing: Attachment[];
  corrupted: Attachment[];
}

export interface TaskDetail {
  task: Task;
  steps: TaskStep[];
  notes: TaskNote[];
  reminder: Reminder | null;
  events: TaskEvent[];
  /** 与当前任务相关的衍生 / 替代 / 后续关系 */
  relations?: TaskRelationView[];
  attachments?: Attachment[];
}

export interface CreateTaskInput {
  workspaceId: string;
  title: string;
  description?: string;
  dueAt?: number | null;
  reminderAt?: number | null;
  priority?: number;
  templateId?: string | null;
  completedStepIds?: string[];
  scheduledDate?: string | null;
  groupId?: string | null;
  currentAction?: string | null;
}

export interface UpdateTaskInput {
  workspaceId: string;
  id: string;
  title?: string;
  description?: string;
  priority?: number;
  /** 省略表示不修改；null 表示清空截止时间 */
  dueAt?: number | null;
  completionNote?: string;
  /** 省略表示不修改；null 表示取消计划日期 */
  scheduledDate?: string | null;
  /** 省略表示不修改；null 表示移出事项 */
  groupId?: string | null;
  /** 省略表示不修改；空字符串表示清空 */
  currentAction?: string;
}

export interface ScheduleBatchResult {
  updatedCount: number;
}

export interface CompleteTaskInput {
  workspaceId: string;
  id: string;
  completionNote?: string;
}

/** 设置任务生命周期状态（TODO / CANCELLED / ON_HOLD；恢复也用 TODO） */
export interface SetTaskStatusInput {
  workspaceId: string;
  id: string;
  status: number;
  reason?: string | null;
}

/** 创建衍生任务或替代任务 */
export interface CreateRelatedTaskInput {
  workspaceId: string;
  sourceTaskId: string;
  title: string;
  description?: string;
  priority?: number;
  dueAt?: number | null;
  scheduledDate?: string | null;
  note?: string | null;
  /** 衍生任务：复制原任务未完成步骤 */
  copyUnfinishedSteps?: boolean;
  /** 替代任务：原任务已有替代任务时是否确认继续 */
  confirmExistingSupersede?: boolean;
  /** 所属事项：省略继承原任务（无事项则自动创建未命名事项）；null 不归入任何事项；字符串指定事项 */
  groupId?: string | null;
  /** 当前行动 */
  currentAction?: string | null;
  /** 本次创建的幂等键：重复提交同一键时返回已创建的任务，避免重复事项 / 任务 / 关系 */
  requestId?: string;
}

export type SearchStatus =
  | "pending"
  | "completed"
  | "cancelled"
  | "on_hold"
  | "superseded"
  | "all";
export type SearchFields = "title" | "notes" | "all";

export interface SearchQuery {
  workspaceId: string;
  keyword: string;
  status?: SearchStatus;
  fields?: SearchFields;
  limit?: number;
  offset?: number;
}

export interface SearchResult {
  taskId: string;
  title: string;
  status: number;
  priority: number;
  createdAt: number;
  completedAt: number | null;
  dueAt: number | null;
  /** title / description / notes / completion_note / steps */
  matchedField: string;
  snippet: string;
}


// ---------------------------------------------------------------------------
// V1.3 事项（Task Groups）
// ---------------------------------------------------------------------------

export interface TaskGroupSummary {
  id: string;
  /** 已命名事项为名称；未命名事项为空字符串，展示时使用 groupDisplayName() */
  name: string;
  /** 是否为尚未命名的事项（自动创建、等待后续命名） */
  isUnnamed: boolean;
  description: string;
  createdAt: number;
  updatedAt: number;
  /** 成员任务总数（含所有状态） */
  taskTotal: number;
  taskPending: number;
  taskCompleted: number;
  /** 最近活动时间 */
  lastActivityAt: number;
}

export interface GroupRelationEdge {
  id: string;
  sourceTaskId: string;
  sourceTitle: string;
  sourceStatus: number;
  targetTaskId: string;
  targetTitle: string;
  targetStatus: number;
  relationType: RelationType | string;
  note: string;
  createdAt: number;
}

export interface TaskGroupDetail {
  group: TaskGroupSummary;
  tasks: TaskSummary[];
  /** 两个端点都属于当前事项的关系 */
  relations: GroupRelationEdge[];
  /** 仅一个端点属于当前事项的关系 */
  externalRelations: GroupRelationEdge[];
}

export interface TimelineEntry {
  id: string;
  source: "task" | "group" | string;
  eventType: string;
  taskId: string | null;
  taskTitle: string | null;
  groupId: string;
  payload: Record<string, unknown>;
  createdAt: number;
}

export interface CreateTaskGroupInput {
  workspaceId: string;
  name: string;
  description?: string | null;
}

export interface UpdateTaskGroupInput {
  workspaceId: string;
  id: string;
  name?: string;
  description?: string;
}
