export interface QuickAddWorkspace {
  id: string;
  name: string;
  isDefault: boolean;
}

export interface QuickAddContext {
  workspaceId: string | null;
  workspaceName: string | null;
  workspaces: QuickAddWorkspace[];
}
