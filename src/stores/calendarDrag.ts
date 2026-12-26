import { reactive } from "vue";

import { taskStore } from "@/stores/task";

export const CALENDAR_TASK_MIME = "application/x-taskspace-task";

export interface CalendarDragPayload {
  taskId: string;
  taskTitle: string;
  scheduledDate: string | null;
  /** 拖起条目时所在的日期格，用于避免原地松手误改期 */
  sourceDate: string;
}

const state = reactive<{
  dragging: CalendarDragPayload | null;
  dropTargetDate: string | null;
}>({
  dragging: null,
  dropTargetDate: null,
});

function start(payload: CalendarDragPayload): void {
  state.dragging = payload;
  state.dropTargetDate = null;
}

function end(): void {
  state.dragging = null;
  state.dropTargetDate = null;
}

/** 当前拖拽是否携带有可安排的待办，用于月份格子忽略外部拖入内容（如文件） */
function hasTask(event: DragEvent): boolean {
  if (state.dragging) return true;
  const types = event.dataTransfer?.types;
  return !!types && Array.from(types).includes(CALENDAR_TASK_MIME);
}

/** 拖过某个日期格时更新高亮目标 */
function hover(date: string): void {
  if (!state.dragging) return;
  if (state.dropTargetDate !== date) state.dropTargetDate = date;
}

/**
 * 在某个日期格松手：把待办的计划日期改为该日期。
 * 原计划日期已经是目标日期、或未安排计划的任务放回原日期格时不做任何改动。
 */
async function drop(date: string): Promise<void> {
  const payload = state.dragging;
  state.dragging = null;
  state.dropTargetDate = null;
  if (!payload) return;
  if (payload.scheduledDate === date) return;
  if (payload.scheduledDate == null && payload.sourceDate === date) return;
  await taskStore.setScheduledDate(payload.taskId, date);
}

export const calendarDrag = {
  state,
  start,
  end,
  hasTask,
  hover,
  drop,
};
