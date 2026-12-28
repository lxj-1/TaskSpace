import { invoke } from "@tauri-apps/api/core";

import type {
  AppSettings,
  ShortcutStatus,
  UpdateAppearanceInput,
  UpdateGlobalShortcutInput,
  UpdateTaskSettingsInput,
} from "@/types/appearance";

export const settingsApi = {
  get(): Promise<AppSettings> {
    return invoke<AppSettings>("settings_get");
  },

  updateAppearance(input: UpdateAppearanceInput): Promise<AppSettings> {
    return invoke<AppSettings>("settings_update_appearance", { input });
  },

  globalShortcutStatus(): Promise<ShortcutStatus> {
    return invoke<ShortcutStatus>("global_shortcut_status");
  },

  updateGlobalShortcut(input: UpdateGlobalShortcutInput): Promise<ShortcutStatus> {
    return invoke<ShortcutStatus>("settings_update_global_shortcut", { input });
  },

  updateTaskSettings(input: UpdateTaskSettingsInput): Promise<AppSettings> {
    return invoke<AppSettings>("settings_update_task_settings", { input });
  },

  setLastWorkspace(workspaceId: string | null): Promise<AppSettings> {
    return invoke<AppSettings>("settings_set_last_workspace", {
      input: { workspaceId },
    });
  },
};
