import { computed, reactive } from "vue";

import { errorMessage } from "@/services/apiError";
import { settingsApi } from "@/services/settingsApi";
import { workspaceApi } from "@/services/workspaceApi";
import type { WorkspaceInfo } from "@/types/workspace";
import { uiStore } from "./ui";

const ACTIVE_KEY = "taskspace.activeWorkspaceId";

const state = reactive({
  workspaces: [] as WorkspaceInfo[],
  activeId: null as string | null,
  ready: false,
  loading: false,
  switching: false,
  error: null as string | null,
});

const activeWorkspace = computed<WorkspaceInfo | null>(
  () => state.workspaces.find((w) => w.id === state.activeId) ?? null,
);

async function refresh(): Promise<void> {
  state.workspaces = await workspaceApi.list();
  if (state.activeId && !state.workspaces.some((w) => w.id === state.activeId)) {
    state.activeId = null;
  }
}

async function init(): Promise<void> {
  state.loading = true;
  state.error = null;
  try {
    await refresh();
    if (!state.workspaces.length) return;
    const saved = localStorage.getItem(ACTIVE_KEY);
    const target =
      state.workspaces.find((w) => w.id === saved && w.status === "ok") ??
      state.workspaces.find((w) => w.isDefault && w.status === "ok") ??
      state.workspaces.find((w) => w.status === "ok") ??
      null;
    if (target) {
      await select(target.id, { silent: true });
    } else {
      state.error =
        "当前工作空间的数据库不可用，请在「设置」中重新定位工作空间或从备份恢复。";
    }
  } catch (err) {
    state.error = errorMessage(err);
  } finally {
    state.ready = true;
    state.loading = false;
  }
}

async function select(
  id: string,
  options: { silent?: boolean } = {},
): Promise<boolean> {
  const ws = state.workspaces.find((w) => w.id === id);
  if (!ws) return false;
  if (ws.status !== "ok") {
    state.error =
      ws.status === "missing"
        ? `工作空间「${ws.name}」的数据路径不存在，请在设置中重新定位。`
        : `工作空间「${ws.name}」的数据库文件异常，请在设置中重新定位或恢复备份。`;
    if (!options.silent) uiStore.toast.error(state.error);
    return false;
  }
  if (state.activeId === id && ws.isOpen) return true;

  state.switching = true;
  state.error = null;
  try {
    await workspaceApi.open(id);
    state.activeId = id;
    localStorage.setItem(ACTIVE_KEY, id);
    // 记录最近使用的工作空间，供全局快速添加解析默认目标（失败不影响切换）
    void settingsApi.setLastWorkspace(id).catch(() => {});
    await refresh();
    if (!options.silent) uiStore.toast.info(`已切换到「${ws.name}」`);
    return true;
  } catch (err) {
    state.error = errorMessage(err);
    if (!options.silent) uiStore.toast.error(state.error);
    return false;
  } finally {
    state.switching = false;
  }
}

async function create(
  name: string,
  parentPath: string,
): Promise<WorkspaceInfo | null> {
  try {
    const info = await workspaceApi.create(name, parentPath);
    await refresh();
    await select(info.id, { silent: true });
    uiStore.toast.success(`工作空间「${info.name}」已创建`);
    return info;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

async function rename(id: string, name: string): Promise<boolean> {
  try {
    await workspaceApi.rename(id, name);
    await refresh();
    uiStore.toast.success("工作空间已重命名");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function relocate(id: string, newPath: string): Promise<boolean> {
  try {
    const info = await workspaceApi.relocate(id, newPath);
    await refresh();
    uiStore.toast.success(`工作空间已重新定位到 ${info.workspacePath}`);
    if (state.activeId === id) await select(id, { silent: true });
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function setDefault(id: string): Promise<boolean> {
  try {
    await workspaceApi.setDefault(id);
    await refresh();
    uiStore.toast.success("已设为默认工作空间");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function setAgentAccess(id: string, enabled: boolean): Promise<boolean> {
  try {
    await workspaceApi.setAgentAccess(id, enabled);
    await refresh();
    uiStore.toast.success(enabled ? "已允许 Agent 只读访问" : "已关闭 Agent 访问");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function reload(): Promise<void> {
  try {
    await refresh();
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  }
}

export const workspaceStore = {
  state,
  activeWorkspace,
  refresh,
  init,
  select,
  create,
  rename,
  relocate,
  setDefault,
  setAgentAccess,
  reload,
};
