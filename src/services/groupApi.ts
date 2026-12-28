import { invoke } from "@tauri-apps/api/core";

import type {
  CreateTaskGroupInput,
  TaskGroupDetail,
  TaskGroupSummary,
  TimelineEntry,
  UpdateTaskGroupInput,
} from "@/types/task";

export const groupApi = {
  list(workspaceId: string): Promise<TaskGroupSummary[]> {
    return invoke<TaskGroupSummary[]>("group_list", { input: { workspaceId } });
  },

  get(workspaceId: string, id: string): Promise<TaskGroupDetail> {
    return invoke<TaskGroupDetail>("group_get", { input: { workspaceId, id } });
  },

  create(input: CreateTaskGroupInput): Promise<TaskGroupSummary> {
    return invoke<TaskGroupSummary>("group_create", { input });
  },

  update(input: UpdateTaskGroupInput): Promise<TaskGroupSummary> {
    return invoke<TaskGroupSummary>("group_update", { input });
  },

  remove(workspaceId: string, id: string): Promise<void> {
    return invoke<void>("group_delete", { input: { workspaceId, id } });
  },

  timeline(workspaceId: string, id: string): Promise<TimelineEntry[]> {
    return invoke<TimelineEntry[]>("group_timeline", {
      input: { workspaceId, id },
    });
  },
};
