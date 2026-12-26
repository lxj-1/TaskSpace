import { reactive } from "vue";

import { errorMessage } from "@/services/apiError";
import { calendarApi } from "@/services/calendarApi";
import type {
  CalendarDaySummary,
  CalendarFilters,
  CalendarRangeResult,
  CalendarTaskItem,
  CalendarViewMode,
} from "@/types/calendar";
import {
  addDays,
  addMonths,
  rangeForView,
  todayKey,
} from "@/utils/calendar";
import { uiStore } from "./ui";
import { workspaceStore } from "./workspace";

const DEFAULT_FILTERS: CalendarFilters = {
  showScheduled: true,
  showDue: true,
  showCompleted: true,
  status: "all",
  priority: "all",
};

const state = reactive({
  viewMode: "month" as CalendarViewMode,
  selectedDate: todayKey(),
  visibleRange: {
    startDate: "",
    endDate: "",
  },
  days: [] as CalendarDaySummary[],
  overdueTasks: [] as CalendarTaskItem[],
  pastUnfinished: [] as CalendarTaskItem[],
  loading: false,
  loaded: false,
  active: false,
  filters: { ...DEFAULT_FILTERS } as CalendarFilters,
});

let requestSeq = 0;

function currentWorkspaceId(): string | null {
  return workspaceStore.state.activeId;
}

/** 切换工作空间或退出日历页时清空数据，避免旧请求回写 */
function reset(): void {
  requestSeq += 1;
  state.days = [];
  state.overdueTasks = [];
  state.pastUnfinished = [];
  state.loading = false;
  state.loaded = false;
  state.visibleRange = { startDate: "", endDate: "" };
}

async function load(): Promise<void> {
  const wsId = currentWorkspaceId();
  if (!wsId) {
    state.days = [];
    state.overdueTasks = [];
    state.pastUnfinished = [];
    state.loaded = false;
    return;
  }
  const range = rangeForView(state.viewMode, state.selectedDate);
  state.visibleRange = range;
  const seq = ++requestSeq;
  state.loading = true;
  try {
    const result: CalendarRangeResult = await calendarApi.getRange({
      workspaceId: wsId,
      startDate: range.startDate,
      endDate: range.endDate,
      includeCompleted: state.filters.showCompleted,
      includeScheduled: state.filters.showScheduled,
      includeDue: state.filters.showDue,
    });
    // 防止快速切换日期 / 工作空间时旧请求覆盖新请求
    if (seq !== requestSeq || currentWorkspaceId() !== wsId) return;
    state.days = result.days;
    state.overdueTasks = result.overdueTasks;
    state.pastUnfinished = result.pastUnfinished;
    state.loaded = true;
  } catch (err) {
    if (seq === requestSeq) {
      uiStore.toast.error(errorMessage(err));
    }
  } finally {
    if (seq === requestSeq) state.loading = false;
  }
}

/** 任务数据变化后刷新日历（仅当日历页处于激活状态） */
function refreshIfActive(): void {
  if (!state.active) return;
  void load();
}

function activate(): void {
  state.active = true;
  if (!state.loaded) state.selectedDate = state.selectedDate || todayKey();
  void load();
}

function deactivate(): void {
  state.active = false;
}

function setViewMode(mode: CalendarViewMode): void {
  if (state.viewMode === mode) return;
  // 切换视图时保留当前日期上下文
  state.viewMode = mode;
  void load();
}

function selectDate(date: string): void {
  state.selectedDate = date;
  if (state.viewMode === "day") void load();
}

/** 从月 / 周视图进入某一天的日视图 */
function openDay(date: string): void {
  state.selectedDate = date;
  state.viewMode = "day";
  void load();
}

function goPrev(): void {
  if (state.viewMode === "month") {
    state.selectedDate = addMonths(state.selectedDate, -1);
  } else if (state.viewMode === "week") {
    state.selectedDate = addDays(state.selectedDate, -7);
  } else {
    state.selectedDate = addDays(state.selectedDate, -1);
  }
  void load();
}

function goNext(): void {
  if (state.viewMode === "month") {
    state.selectedDate = addMonths(state.selectedDate, 1);
  } else if (state.viewMode === "week") {
    state.selectedDate = addDays(state.selectedDate, 7);
  } else {
    state.selectedDate = addDays(state.selectedDate, 1);
  }
  void load();
}

function goToday(): void {
  state.selectedDate = todayKey();
  void load();
}

function setFilters(patch: Partial<CalendarFilters>): void {
  const next = { ...state.filters, ...patch };
  const visualChanged =
    next.showScheduled !== state.filters.showScheduled ||
    next.showDue !== state.filters.showDue ||
    next.showCompleted !== state.filters.showCompleted;
  state.filters = next;
  // 仅显示类别影响后端查询；状态 / 优先级筛选在前端即时完成
  if (visualChanged) void load();
}

function resetFilters(): void {
  state.filters = { ...DEFAULT_FILTERS };
  void load();
}

/** 按当前筛选条件过滤条目列表（状态、优先级；显示类别已由后端返回处理） */
function filterItems(items: CalendarTaskItem[]): CalendarTaskItem[] {
  const { status, priority } = state.filters;
  return items.filter((item) => {
    if (status === "pending" && item.task.status !== 0) return false;
    if (status === "completed" && item.task.status !== 1) return false;
    if (priority === "high" && item.task.priority !== 1) return false;
    if (priority === "normal" && item.task.priority !== 0) return false;
    return true;
  });
}

function dayForDate(date: string): CalendarDaySummary | null {
  return state.days.find((day) => day.date === date) ?? null;
}

function visibleTasksForDay(day: CalendarDaySummary): CalendarTaskItem[] {
  return filterItems(day.tasks);
}

export const calendarStore = {
  state,
  reset,
  load,
  activate,
  deactivate,
  refreshIfActive,
  setViewMode,
  selectDate,
  openDay,
  goPrev,
  goNext,
  goToday,
  setFilters,
  resetFilters,
  filterItems,
  dayForDate,
  visibleTasksForDay,
};
