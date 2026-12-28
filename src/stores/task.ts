import { reactive } from "vue";

import { errorMessage, toApiError } from "@/services/apiError";
import { calendarApi } from "@/services/calendarApi";
import { taskApi } from "@/services/taskApi";
import { templateApi } from "@/services/templateApi";
import {
  STATUS_CANCELLED,
  STATUS_ON_HOLD,
  STATUS_TODO,
  type CreateRelatedTaskInput,
  type CreateTaskInput,
  type TaskDetail,
  type TaskSummary,
  type UpdateTaskInput,
} from "@/types/task";
import type { CreateTaskFromTemplateInput } from "@/types/template";
import { calendarStore } from "./calendar";
import { groupStore } from "./group";
import { workspaceStore } from "./workspace";
import { uiStore } from "./ui";

export interface RelatedTaskResult {
  detail: TaskDetail | null;
  code?: string;
  message?: string;
}

const state = reactive({
  pending: [] as TaskSummary[],
  completed: [] as TaskSummary[],
  terminated: [] as TaskSummary[],
  selectedId: null as string | null,
  detail: null as TaskDetail | null,
  loadingLists: false,
  loadingDetail: false,
});

function activeWorkspaceId(): string | null {
  return workspaceStore.state.activeId;
}

/** 切换工作空间时清空当前列表与详情 */
function reset(): void {
  state.pending = [];
  state.completed = [];
  state.terminated = [];
  state.selectedId = null;
  state.detail = null;
}

async function loadLists(): Promise<void> {
  const wsId = activeWorkspaceId();
  if (!wsId) {
    state.pending = [];
    state.completed = [];
    state.terminated = [];
    return;
  }
  state.loadingLists = true;
  try {
    const [pending, completed, terminated] = await Promise.all([
      taskApi.listPending(wsId),
      taskApi.listCompleted(wsId),
      taskApi.listTerminated(wsId),
    ]);
    if (activeWorkspaceId() !== wsId) return;
    state.pending = pending;
    state.completed = completed;
    state.terminated = terminated;
    groupStore.refreshIfLoaded();
    if (state.selectedId) {
      const exists =
        pending.some((t) => t.id === state.selectedId) ||
        completed.some((t) => t.id === state.selectedId) ||
        terminated.some((t) => t.id === state.selectedId);
      if (!exists) {
        state.selectedId = null;
        state.detail = null;
      }
    }
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    state.loadingLists = false;
  }
}

async function refreshDetail(): Promise<void> {
  const wsId = activeWorkspaceId();
  const id = state.selectedId;
  if (!wsId || !id) {
    state.detail = null;
    return;
  }
  state.loadingDetail = true;
  try {
    const detail = await taskApi.get(wsId, id);
    if (state.selectedId === id) state.detail = detail;
  } catch {
    // 任务可能已被删除或已切换工作空间
    if (state.selectedId === id) state.detail = null;
  } finally {
    state.loadingDetail = false;
  }
}

async function reloadSelected(): Promise<void> {
  await Promise.all([refreshDetail(), loadLists()]);
}

async function selectTask(id: string | null): Promise<void> {
  if (state.selectedId === id) return;
  state.selectedId = id;
  state.detail = null;
  if (!id) return;
  await refreshDetail();
}

function applyDetail(detail: TaskDetail): void {
  if (state.selectedId === detail.task.id) state.detail = detail;
}

async function createTask(
  input: Omit<CreateTaskInput, "workspaceId">,
): Promise<TaskDetail | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) {
    uiStore.toast.error("请先创建或打开工作空间");
    return null;
  }
  try {
    const detail = await taskApi.create({ ...input, workspaceId: wsId });
    state.selectedId = detail.task.id;
    state.detail = detail;
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("待办已创建");
    return detail;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

async function updateTask(
  input: Omit<UpdateTaskInput, "workspaceId">,
): Promise<TaskDetail | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) return null;
  try {
    const detail = await taskApi.update({ ...input, workspaceId: wsId });
    applyDetail(detail);
    await loadLists();
    calendarStore.refreshIfActive();
    return detail;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

async function completeTask(
  id: string,
  completionNote?: string,
): Promise<TaskDetail | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) return null;
  try {
    const detail = await taskApi.complete({
      workspaceId: wsId,
      id,
      completionNote,
    });
    if (state.selectedId === id) state.detail = detail;
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("待办已完成");
    return detail;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

/** 列表勾选：未完成 → 以空完成说明直接完成 */
async function toggleComplete(task: { id: string; status: number }): Promise<void> {
  if (task.status === 1) {
    await reopenTask(task.id);
  } else {
    await completeTask(task.id);
  }
}

async function reopenTask(id: string): Promise<TaskDetail | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) return null;
  try {
    const detail = await taskApi.reopen(wsId, id);
    if (state.selectedId === id) state.detail = detail;
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("待办已重新打开");
    return detail;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

// ---- 任务生命周期状态 ----

async function setTaskStatus(
  id: string,
  status: number,
  reason?: string | null,
  successMessage?: string,
): Promise<TaskDetail | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) return null;
  try {
    const detail = await taskApi.setStatus({
      workspaceId: wsId,
      id,
      status,
      reason: reason?.trim() ? reason.trim() : null,
    });
    if (state.selectedId === id) state.detail = detail;
    await loadLists();
    calendarStore.refreshIfActive();
    if (successMessage) uiStore.toast.success(successMessage);
    return detail;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

/** 取消任务（进入已终止区域，保留原任务、原因与历史） */
async function cancelTask(id: string, reason?: string | null): Promise<TaskDetail | null> {
  return setTaskStatus(id, STATUS_CANCELLED, reason, "任务已取消");
}

/** 搁置任务（进入已终止区域，可稍后恢复） */
async function holdTask(id: string, reason?: string | null): Promise<TaskDetail | null> {
  return setTaskStatus(id, STATUS_ON_HOLD, reason, "任务已搁置");
}

/** 将已终止任务恢复为待办（不自动更改计划 / 截止日期，不自动激活旧提醒） */
async function restoreTask(id: string): Promise<TaskDetail | null> {
  return setTaskStatus(id, STATUS_TODO, null, "任务已恢复为待办");
}

// ---- 任务关系：衍生 / 替代 ----

async function createDerivedTask(
  input: Omit<CreateRelatedTaskInput, "workspaceId">,
): Promise<RelatedTaskResult> {
  const wsId = activeWorkspaceId();
  if (!wsId) {
    const message = "请先创建或打开工作空间";
    uiStore.toast.error(message);
    return { detail: null, message };
  }
  try {
    const detail = await taskApi.createDerived({ ...input, workspaceId: wsId });
    state.selectedId = detail.task.id;
    state.detail = detail;
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("衍生任务已创建");
    return { detail };
  } catch (err) {
    const info = toApiError(err);
    uiStore.toast.error(info.message);
    return { detail: null, code: info.code, message: info.message };
  }
}

async function createSupersedingTask(
  input: Omit<CreateRelatedTaskInput, "workspaceId">,
): Promise<RelatedTaskResult> {
  const wsId = activeWorkspaceId();
  if (!wsId) {
    const message = "请先创建或打开工作空间";
    uiStore.toast.error(message);
    return { detail: null, message };
  }
  try {
    const detail = await taskApi.createSuperseding({ ...input, workspaceId: wsId });
    state.selectedId = detail.task.id;
    state.detail = detail;
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("替代任务已创建，原任务已标记为已替代");
    return { detail };
  } catch (err) {
    const info = toApiError(err);
    // 原任务已存在替代任务：交由弹窗二次确认后带 confirmExistingSupersede 重试
    if (info.code !== "SUPERSEDE_EXISTS") {
      uiStore.toast.error(info.message);
    }
    return { detail: null, code: info.code, message: info.message };
  }
}

async function createFollowingTask(
  input: Omit<CreateRelatedTaskInput, "workspaceId">,
): Promise<RelatedTaskResult> {
  const wsId = activeWorkspaceId();
  if (!wsId) {
    const message = "请先创建或打开工作空间";
    uiStore.toast.error(message);
    return { detail: null, message };
  }
  try {
    const detail = await taskApi.createFollowing({ ...input, workspaceId: wsId });
    state.selectedId = detail.task.id;
    state.detail = detail;
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("后续任务已创建");
    return { detail };
  } catch (err) {
    const info = toApiError(err);
    uiStore.toast.error(info.message);
    return { detail: null, code: info.code, message: info.message };
  }
}

async function setCurrentAction(taskId: string, value: string): Promise<boolean> {
  const detail = await updateTask({ id: taskId, currentAction: value.trim() });
  if (detail) {
    uiStore.toast.success(value.trim() ? "当前行动已更新" : "当前行动已清空");
    return true;
  }
  return false;
}

async function setTaskGroup(taskId: string, groupId: string | null): Promise<boolean> {
  const detail = await updateTask({ id: taskId, groupId });
  if (detail) {
    uiStore.toast.success(groupId ? "已移动到事项" : "已移出事项");
    return true;
  }
  return false;
}

async function updateCompletionNote(note: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  const taskId = state.selectedId;
  if (!wsId || !taskId) return false;
  try {
    const detail = await taskApi.update({
      workspaceId: wsId,
      id: taskId,
      completionNote: note,
    });
    applyDetail(detail);
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("完成说明已保存");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function deleteTask(id: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.delete(wsId, id);
    if (state.selectedId === id) {
      state.selectedId = null;
      state.detail = null;
    }
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("待办已删除");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function createTaskFromTemplate(
  input: Omit<CreateTaskFromTemplateInput, "workspaceId">,
): Promise<TaskDetail | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) {
    uiStore.toast.error("请先创建或打开工作空间");
    return null;
  }
  try {
    const detail = await templateApi.createTask({ ...input, workspaceId: wsId });
    state.selectedId = detail.task.id;
    state.detail = detail;
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success("已从模板创建待办");
    return detail;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

// ---- 说明记录 ----

async function addNote(taskId: string, content: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.addNote(wsId, taskId, content);
    await reloadSelected();
    uiStore.toast.success("过程记录已添加");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function updateNote(id: string, content: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.updateNote(wsId, id, content);
    await reloadSelected();
    uiStore.toast.success("过程记录已更新");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function deleteNote(id: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.deleteNote(wsId, id);
    await reloadSelected();
    uiStore.toast.success("过程记录已删除");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

// ---- 附件 ----

async function addAttachments(noteId: string, sourcePaths: string[]): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId || !sourcePaths.length) return false;
  try {
    const list = await taskApi.addAttachments(wsId, noteId, sourcePaths);
    await reloadSelected();
    uiStore.toast.success(`已添加 ${list.length} 个附件`);
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function deleteAttachment(id: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.deleteAttachment(wsId, id);
    await reloadSelected();
    uiStore.toast.success("附件已删除");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

// ---- 步骤 ----

async function addStep(taskId: string, title: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.addStep(wsId, taskId, title);
    await reloadSelected();
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function updateStep(id: string, title: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.updateStep(wsId, id, title);
    await reloadSelected();
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function deleteStep(id: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.deleteStep(wsId, id);
    await reloadSelected();
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function toggleStep(stepId: string, completed: boolean): Promise<void> {
  const wsId = activeWorkspaceId();
  const detail = state.detail;
  if (!wsId || !detail) return;
  // 乐观更新
  const step = detail.steps.find((s) => s.id === stepId);
  if (step) {
    step.isCompleted = completed;
    step.completedAt = completed ? Date.now() : null;
  }
  try {
    await taskApi.setStepCompleted(wsId, stepId, completed);
    await reloadSelected();
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    await reloadSelected();
  }
}

async function moveStep(stepId: string, direction: -1 | 1): Promise<void> {
  const wsId = activeWorkspaceId();
  const detail = state.detail;
  if (!wsId || !detail) return;
  const index = detail.steps.findIndex((s) => s.id === stepId);
  const target = index + direction;
  if (index < 0 || target < 0 || target >= detail.steps.length) return;
  const ordered = detail.steps.map((s) => s.id);
  [ordered[index], ordered[target]] = [ordered[target], ordered[index]];
  try {
    await taskApi.reorderSteps(wsId, detail.task.id, ordered);
    await reloadSelected();
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  }
}

// ---- 提醒 ----

async function createReminder(remindAt: number): Promise<boolean> {
  const wsId = activeWorkspaceId();
  const taskId = state.selectedId;
  if (!wsId || !taskId) return false;
  try {
    await taskApi.createReminder(wsId, taskId, remindAt);
    await reloadSelected();
    uiStore.toast.success("提醒已设置");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function updateReminder(id: string, remindAt: number): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.updateReminder(wsId, id, remindAt);
    await reloadSelected();
    uiStore.toast.success("提醒已更新");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

async function cancelReminder(taskId: string): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  try {
    await taskApi.cancelReminder(wsId, taskId);
    await reloadSelected();
    uiStore.toast.success("提醒已取消");
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

// ---- 计划日期 ----

/** 设置、修改（传日期）或取消（传 null）单个任务的计划日期 */
async function setScheduledDate(
  taskId: string,
  scheduledDate: string | null,
): Promise<TaskDetail | null> {
  const wsId = activeWorkspaceId();
  if (!wsId) return null;
  try {
    const detail = scheduledDate
      ? await calendarApi.setScheduledDate(wsId, taskId, scheduledDate)
      : await calendarApi.clearScheduledDate(wsId, taskId);
    applyDetail(detail);
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success(scheduledDate ? "计划日期已更新" : "已取消计划日期");
    return detail;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return null;
  }
}

/** 批量把多个未完成任务安排到同一天 */
async function scheduleTasks(
  taskIds: string[],
  scheduledDate: string,
): Promise<boolean> {
  const wsId = activeWorkspaceId();
  if (!wsId) return false;
  if (!taskIds.length) return false;
  try {
    const result = await calendarApi.scheduleBatch(wsId, taskIds, scheduledDate);
    await loadLists();
    calendarStore.refreshIfActive();
    uiStore.toast.success(`已将 ${result.updatedCount} 项待办安排到 ${scheduledDate}`);
    return true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
    return false;
  }
}

export const taskStore = {
  state,
  reset,
  loadLists,
  refreshDetail,
  selectTask,
  createTask,
  updateTask,
  completeTask,
  toggleComplete,
  reopenTask,
  setTaskStatus,
  cancelTask,
  holdTask,
  restoreTask,
  createDerivedTask,
  createSupersedingTask,
  createFollowingTask,
  setCurrentAction,
  setTaskGroup,
  updateCompletionNote,
  deleteTask,
  createTaskFromTemplate,
  addNote,
  updateNote,
  deleteNote,
  addAttachments,
  deleteAttachment,
  addStep,
  updateStep,
  deleteStep,
  toggleStep,
  moveStep,
  createReminder,
  updateReminder,
  cancelReminder,
  setScheduledDate,
  scheduleTasks,
};
