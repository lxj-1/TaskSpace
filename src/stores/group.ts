import { reactive } from "vue";

import { errorMessage } from "@/services/apiError";
import { groupApi } from "@/services/groupApi";
import type {
  TaskGroupDetail,
  TaskGroupSummary,
  TimelineEntry,
} from "@/types/task";
import { uiStore } from "./ui";
import { workspaceStore } from "./workspace";

const state = reactive({
  groups: [] as TaskGroupSummary[],
  listLoading: false,
  loaded: false,
  detail: null as TaskGroupDetail | null,
  detailLoading: false,
  detailId: null as string | null,
  timeline: [] as TimelineEntry[],
  timelineLoading: false,
});

function activeWorkspaceId(): string | null {
  return workspaceStore.state.activeId;
}

function reset(): void {
  state.groups = [];
  state.listLoading = false;
  state.loaded = false;
  state.detail = null;
  state.detailLoading = false;
  state.detailId = null;
  state.timeline = [];
  state.timelineLoading = false;
}

async function loadGroups(): Promise<void> {
  const wsId = activeWorkspaceId();
  if (!wsId) {
    state.groups = [];
    state.loaded = true;
    return;
  }
  state.listLoading = true;
  try {
    const groups = await groupApi.list(wsId);
    if (activeWorkspaceId() !== wsId) return;
    state.groups = groups;
    state.loaded = true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    state.listLoading = false;
  }
}

/** 已加载过事项列表时刷新（用于主界面任务变更后同步统计数字） */
function refreshIfLoaded(): void {
  if (state.loaded) void loadGroups();
}

async function createGroup(
  name: string,
  description?: string,
): Promise<TaskGroupSummary | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) return null;
  try {
    const group = await groupApi.create({
      workspaceId: wsId,
      name,
      description: description?.trim() ? description.trim() : null,
    });
    await loadGroups();
    uiStore.toast.success("事项已创建");
    return group;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

async function updateGroup(
  id: string,
  input: { name?: string; description?: string },
): Promise<TaskGroupSummary | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) return null;
  const wasUnnamed =
    state.groups.find((g) => g.id === id)?.isUnnamed ??
    (state.detail?.group.id === id ? state.detail.group.isUnnamed : false);
  try {
    const group = await groupApi.update({ workspaceId: wsId, id, ...input });
    await loadGroups();
    if (state.detail?.group.id === id) {
      state.detail = { ...state.detail, group };
    }
    uiStore.toast.success(
      wasUnnamed && input.name?.trim() ? "事项已命名" : "事项已更新",
    );
    return group;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

async function deleteGroup(id: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await groupApi.remove(wsId, id);
    if (state.detailId === id) {
      state.detail = null;
      state.detailId = null;
    }
    await loadGroups();
    uiStore.toast.success("事项已删除，原任务已保留并变为未归类");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function loadDetail(id: string): Promise<void> {
  const wsId = activeWorkspaceId();
  if (!wsId) {
    state.detail = null;
    return;
  }
  state.detailId = id;
  state.detailLoading = true;
  try {
    const detail = await groupApi.get(wsId, id);
    if (state.detailId === id) state.detail = detail;
  } catch (err) {
    if (state.detailId === id) state.detail = null;
    uiStore.toast.error(errorMessage(err));
  } finally {
    if (state.detailId === id) state.detailLoading = false;
  }
}

async function loadTimeline(id: string): Promise<void> {
  const wsId = activeWorkspaceId();
  if (!wsId) return;
  state.timelineLoading = true;
  try {
    const entries = await groupApi.timeline(wsId, id);
    if (state.detailId === id) state.timeline = entries;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    state.timelineLoading = false;
  }
}

export const groupStore = {
  state,
  reset,
  loadGroups,
  refreshIfLoaded,
  createGroup,
  updateGroup,
  deleteGroup,
  loadDetail,
  loadTimeline,
};
