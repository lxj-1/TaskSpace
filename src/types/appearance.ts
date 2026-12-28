export type AppearanceMode = "light" | "dark" | "system";

export interface AppearanceSettings {
  mode: AppearanceMode;
  accentColor: string;
}

export interface GlobalShortcutSettings {
  enabled: boolean;
  shortcut: string;
}

export type TaskListDisplayMode = "compact" | "two_level" | "detailed";

/** 待办相关用户偏好（V1.3） */
export interface TaskSettings {
  /** 创建任务时是否强制要求选择所属事项 */
  requireTaskGroup: boolean;
  /** 待办列表展示模式 */
  taskListDisplayMode: TaskListDisplayMode;
}

export interface AppSettings {
  version: number;
  appearance: AppearanceSettings;
  globalShortcut: GlobalShortcutSettings;
  /** 最近一次使用的工作空间 ID（供全局快速添加解析目标） */
  lastWorkspaceId: string | null;
  taskSettings: TaskSettings;
}

export interface UpdateTaskSettingsInput {
  requireTaskGroup: boolean;
  taskListDisplayMode: TaskListDisplayMode;
}

export interface UpdateAppearanceInput {
  mode: AppearanceMode;
  accentColor: string;
}

export interface UpdateGlobalShortcutInput {
  enabled: boolean;
  shortcut: string;
}

/** 全局快捷键当前运行状态 */
export interface ShortcutStatus {
  enabled: boolean;
  shortcut: string;
  /** 是否已在操作系统中成功注册 */
  registered: boolean;
  /** 最近一次注册失败的原因 */
  error: string | null;
}
