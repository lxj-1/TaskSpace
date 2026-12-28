export interface WorkspaceInfo {
  id: string;
  name: string;
  databasePath: string;
  workspacePath: string;
  createdAt: number;
  isOpen: boolean;
  isDefault: boolean;
  /** "ok" | "missing" | "invalid" */
  status: string;
  agentEnabled: boolean;
}

export interface AppInfo {
  version: string;
  configDir: string;
  defaultWorkspaceRoot: string;
  platform: string;
}

export interface BackupResult {
  path: string;
}

export interface BackupVerification {
  valid: boolean;
  message: string;
  workspaceId: string | null;
  workspaceName: string | null;
  schemaVersion: number | null;
  createdAt: number | null;
  /** 备份包内附件元数据数量（旧版备份为 0） */
  attachmentCount: number;
  /** 备份包中缺失物理文件的附件原始名称 */
  missingAttachments: string[];
}
