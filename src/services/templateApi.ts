import { invoke } from "@tauri-apps/api/core";
import type {
  CreateTaskFromTemplateInput,
  CreateTemplateInput,
  TaskTemplate,
  UpdateTemplateInput,
} from "@/types/template";
import type { TaskDetail } from "@/types/task";

export const templateApi = {
  list(workspaceId: string): Promise<TaskTemplate[]> {
    return invoke<TaskTemplate[]>("template_list", {
      input: { workspaceId },
    });
  },

  get(workspaceId: string, id: string): Promise<TaskTemplate> {
    return invoke<TaskTemplate>("template_get", {
      input: { workspaceId, id },
    });
  },

  create(input: CreateTemplateInput): Promise<TaskTemplate> {
    return invoke<TaskTemplate>("template_create", { input });
  },

  update(input: UpdateTemplateInput): Promise<TaskTemplate> {
    return invoke<TaskTemplate>("template_update", { input });
  },

  delete(workspaceId: string, id: string): Promise<void> {
    return invoke<void>("template_delete", {
      input: { workspaceId, id },
    });
  },

  createTask(input: CreateTaskFromTemplateInput): Promise<TaskDetail> {
    return invoke<TaskDetail>("template_create_task", { input });
  },
};
