import { invoke } from "@tauri-apps/api/core";

import type {
  CalendarRangeQuery,
  CalendarRangeResult,
} from "@/types/calendar";
import type { ScheduleBatchResult, TaskDetail } from "@/types/task";

export const calendarApi = {
  getRange(input: CalendarRangeQuery): Promise<CalendarRangeResult> {
    return invoke<CalendarRangeResult>("calendar_get_range", { input });
  },

  setScheduledDate(
    workspaceId: string,
    taskId: string,
    scheduledDate: string | null,
  ): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_set_scheduled_date", {
      input: { workspaceId, taskId, scheduledDate },
    });
  },

  clearScheduledDate(workspaceId: string, taskId: string): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_clear_scheduled_date", {
      input: { workspaceId, id: taskId },
    });
  },

  scheduleBatch(
    workspaceId: string,
    taskIds: string[],
    scheduledDate: string,
  ): Promise<ScheduleBatchResult> {
    return invoke<ScheduleBatchResult>("task_schedule_batch", {
      input: { workspaceId, taskIds, scheduledDate },
    });
  },
};
