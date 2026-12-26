import { invoke } from "@tauri-apps/api/core";
import type {
  AppInfo,
  BackupResult,
  BackupVerification,
  WorkspaceInfo,
} from "@/types/workspace";

export const workspaceApi = {
  appInfo(): Promise<AppInfo> {
    return invoke<AppInfo>("app_info");
  },

  list(): Promise<WorkspaceInfo[]> {
    return invoke<WorkspaceInfo[]>("workspace_list");
  },

  create(name: string, parentPath: string): Promise<WorkspaceInfo> {
    return invoke<WorkspaceInfo>("workspace_create", {
      input: { name, parentPath },
    });
  },

  open(id: string): Promise<WorkspaceInfo> {
    return invoke<WorkspaceInfo>("workspace_open", { input: { id } });
  },

  close(id: string): Promise<void> {
    return invoke<void>("workspace_close", { input: { id } });
  },

  rename(id: string, name: string): Promise<WorkspaceInfo> {
    return invoke<WorkspaceInfo>("workspace_rename", {
      input: { id, name },
    });
  },

  relocate(id: string, newPath: string): Promise<WorkspaceInfo> {
    return invoke<WorkspaceInfo>("workspace_relocate", {
      input: { id, newPath },
    });
  },

  setDefault(id: string): Promise<WorkspaceInfo> {
    return invoke<WorkspaceInfo>("workspace_set_default", { input: { id } });
  },

  setAgentAccess(id: string, enabled: boolean): Promise<WorkspaceInfo> {
    return invoke<WorkspaceInfo>("workspace_set_agent_access", {
      input: { id, enabled },
    });
  },

  backup(workspaceId: string, destinationDir: string): Promise<BackupResult> {
    return invoke<BackupResult>("workspace_backup", {
      input: { workspaceId, destinationDir },
    });
  },

  verifyBackup(backupPath: string): Promise<BackupVerification> {
    return invoke<BackupVerification>("workspace_verify_backup", {
      input: { backupPath },
    });
  },

  restore(backupPath: string, destinationPath: string): Promise<WorkspaceInfo> {
    return invoke<WorkspaceInfo>("workspace_restore", {
      input: { backupPath, destinationPath },
    });
  },
};
