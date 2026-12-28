export interface TemplateStep {
  id: string;
  templateId: string;
  title: string;
  sortOrder: number;
}

export interface TaskTemplate {
  id: string;
  name: string;
  description: string;
  createdAt: number;
  updatedAt: number;
  steps: TemplateStep[];
}

/** 模板步骤输入：带 id 表示保留并更新已有步骤，不带 id 表示新增步骤 */
export interface TemplateStepInput {
  id?: string;
  title: string;
}

/** 模板编辑器中步骤草稿（key 仅用于前端列表渲染） */
export interface StepDraft {
  key: string;
  id?: string;
  title: string;
}

export interface CreateTemplateInput {
  workspaceId: string;
  name: string;
  description?: string;
  steps?: TemplateStepInput[];
}

export interface UpdateTemplateInput {
  workspaceId: string;
  id: string;
  name?: string;
  description?: string;
  steps?: TemplateStepInput[];
}

export interface CreateTaskFromTemplateInput {
  workspaceId: string;
  templateId: string;
  title?: string;
  description?: string;
  dueAt?: number | null;
  reminderAt?: number | null;
  priority?: number;
  /** 预勾选为已完成的模板步骤 ID */
  completedStepIds?: string[];
  groupId?: string | null;
  currentAction?: string | null;
}
