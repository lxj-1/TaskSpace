import type { TaskSummary } from "./task";

export type CalendarViewMode = "month" | "week" | "day";

export interface CalendarTaskItem {
  task: TaskSummary;
  scheduledDate: string | null;
  dueAt: number | null;
  completedAt: number | null;
  isScheduled: boolean;
  isDueOnDate: boolean;
  isOverdue: boolean;
  isCompletedOnDate: boolean;
}

export interface CalendarDaySummary {
  date: string;
  completedCount: number;
  scheduledCount: number;
  dueCount: number;
  overdueCount: number;
  tasks: CalendarTaskItem[];
}

export interface CalendarRangeResult {
  days: CalendarDaySummary[];
  overdueTasks: CalendarTaskItem[];
  pastUnfinished: CalendarTaskItem[];
}

export interface CalendarRangeQuery {
  workspaceId: string;
  startDate: string;
  endDate: string;
  includeCompleted: boolean;
  includeScheduled: boolean;
  includeDue: boolean;
}

export interface CalendarFilters {
  showScheduled: boolean;
  showDue: boolean;
  showCompleted: boolean;
  status: "all" | "pending" | "completed";
  priority: "all" | "normal" | "high";
}

/** 从已有待办中添加任务时的筛选条件 */
export type CalendarTaskPickerFilter =
  | "all"
  | "unscheduled"
  | "scheduled"
  | "with_due"
  | "without_due";

export interface CalendarTaskPickerState {
  open: boolean;
  targetDate: string;
}
