export interface QuickAddWorkspace {
  id: string;
  name: string;
  isDefault: boolean;
}

export interface QuickAddGroup {
  id: string;
  /** 已命名事项为名称；未命名事项为空字符串 */
  name: string;
  isUnnamed: boolean;
}

export interface QuickAddContext {
  workspaceId: string | null;
  workspaceName: string | null;
  workspaces: QuickAddWorkspace[];
  /** 是否要求创建任务时必须选择所属事项 */
  requireTaskGroup: boolean;
  /** 目标工作空间的可用事项 */
  groups: QuickAddGroup[];
}
