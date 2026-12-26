import { reactive } from "vue";

import { workspaceApi } from "@/services/workspaceApi";
import type { AppInfo } from "@/types/workspace";

const state = reactive({
  appInfo: null as AppInfo | null,
});

async function loadAppInfo(): Promise<void> {
  try {
    state.appInfo = await workspaceApi.appInfo();
  } catch (err) {
    console.error("读取应用信息失败", err);
  }
}

export const settingsStore = {
  state,
  loadAppInfo,
};
