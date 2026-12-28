import { computed, reactive } from "vue";

import { errorMessage } from "@/services/apiError";
import { settingsApi } from "@/services/settingsApi";
import { workspaceApi } from "@/services/workspaceApi";
import type {
  AppSettings,
  TaskListDisplayMode,
  TaskSettings,
  UpdateTaskSettingsInput,
} from "@/types/appearance";
import type { AppInfo } from "@/types/workspace";

const state = reactive({
  appInfo: null as AppInfo | null,
  settings: null as AppSettings | null,
  loadingSettings: false,
  savingTaskSettings: false,
});

const taskSettings = computed<TaskSettings>(
  () =>
    state.settings?.taskSettings ?? {
      requireTaskGroup: false,
      taskListDisplayMode: "two_level",
    },
);

const displayMode = computed<TaskListDisplayMode>(
  () => taskSettings.value.taskListDisplayMode,
);

const requireTaskGroup = computed(() => taskSettings.value.requireTaskGroup);

async function loadAppInfo(): Promise<void> {
  try {
    state.appInfo = await workspaceApi.appInfo();
  } catch (err) {
    console.error("读取应用信息失败", err);
  }
}

async function loadSettings(): Promise<AppSettings | null> {
  state.loadingSettings = true;
  try {
    const settings = await settingsApi.get();
    state.settings = settings;
    return settings;
  } catch (err) {
    console.error("读取应用设置失败", err);
    return null;
  } finally {
    state.loadingSettings = false;
  }
}

/** 确保设置已加载（首次调用时读取，后续直接返回缓存） */
async function ensureSettings(): Promise<AppSettings | null> {
  if (state.settings) return state.settings;
  return loadSettings();
}

async function updateTaskSettings(input: UpdateTaskSettingsInput): Promise<boolean> {
  if (state.savingTaskSettings) return false;
  state.savingTaskSettings = true;
  try {
    const settings = await settingsApi.updateTaskSettings(input);
    state.settings = settings;
    return true;
  } catch (err) {
    console.error(errorMessage(err));
    return false;
  } finally {
    state.savingTaskSettings = false;
  }
}

export const settingsStore = {
  state,
  taskSettings,
  displayMode,
  requireTaskGroup,
  loadAppInfo,
  loadSettings,
  ensureSettings,
  updateTaskSettings,
};
