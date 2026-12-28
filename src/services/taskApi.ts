import { invoke } from "@tauri-apps/api/core";
import type {
  Attachment,
  AttachmentCheckResult,
  AttachmentPreview,
  CompleteTaskInput,
  CreateRelatedTaskInput,
  CreateTaskInput,
  Reminder,
  SetTaskStatusInput,
  TaskDetail,
  TaskNote,
  TaskStep,
  TaskSummary,
  UpdateTaskInput,
} from "@/types/task";

export const taskApi = {
  create(input: CreateTaskInput): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_create", { input });
  },

  get(workspaceId: string, id: string): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_get", { input: { workspaceId, id } });
  },

  update(input: UpdateTaskInput): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_update", { input });
  },

  delete(workspaceId: string, id: string): Promise<void> {
    return invoke<void>("task_delete", { input: { workspaceId, id } });
  },

  complete(input: CompleteTaskInput): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_complete", { input });
  },

  reopen(workspaceId: string, id: string): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_reopen", { input: { workspaceId, id } });
  },

  listPending(workspaceId: string): Promise<TaskSummary[]> {
    return invoke<TaskSummary[]>("task_list_pending", {
      input: { workspaceId },
    });
  },

  listCompleted(workspaceId: string): Promise<TaskSummary[]> {
    return invoke<TaskSummary[]>("task_list_completed", {
      input: { workspaceId },
    });
  },

  listTerminated(workspaceId: string): Promise<TaskSummary[]> {
    return invoke<TaskSummary[]>("task_list_terminated", {
      input: { workspaceId },
    });
  },

  setStatus(input: SetTaskStatusInput): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_set_status", { input });
  },

  createDerived(input: CreateRelatedTaskInput): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_create_derived", { input });
  },

  createSuperseding(input: CreateRelatedTaskInput): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_create_superseding", { input });
  },

  createFollowing(input: CreateRelatedTaskInput): Promise<TaskDetail> {
    return invoke<TaskDetail>("task_create_following", { input });
  },

  // ---- 附件 ----
  addAttachments(
    workspaceId: string,
    noteId: string,
    sourcePaths: string[],
  ): Promise<Attachment[]> {
    return invoke<Attachment[]>("attachment_add", {
      input: { workspaceId, noteId, sourcePaths },
    });
  },

  listAttachments(workspaceId: string, noteId: string): Promise<Attachment[]> {
    return invoke<Attachment[]>("attachment_list", {
      input: { workspaceId, noteId },
    });
  },

  deleteAttachment(workspaceId: string, id: string): Promise<void> {
    return invoke<void>("attachment_delete", { input: { workspaceId, id } });
  },

  previewAttachment(workspaceId: string, id: string): Promise<AttachmentPreview> {
    return invoke<AttachmentPreview>("attachment_preview", {
      input: { workspaceId, id },
    });
  },

  openAttachment(workspaceId: string, id: string): Promise<void> {
    return invoke<void>("attachment_open", { input: { workspaceId, id } });
  },

  revealAttachment(workspaceId: string, id: string): Promise<void> {
    return invoke<void>("attachment_reveal", { input: { workspaceId, id } });
  },

  checkAttachments(workspaceId: string): Promise<AttachmentCheckResult> {
    return invoke<AttachmentCheckResult>("attachment_check", {
      input: { workspaceId },
    });
  },

  // ---- 说明记录 ----
  addNote(workspaceId: string, taskId: string, content: string): Promise<TaskNote> {
    return invoke<TaskNote>("note_add", {
      input: { workspaceId, taskId, content },
    });
  },

  updateNote(workspaceId: string, id: string, content: string): Promise<TaskNote> {
    return invoke<TaskNote>("note_update", {
      input: { workspaceId, id, content },
    });
  },

  deleteNote(workspaceId: string, id: string): Promise<void> {
    return invoke<void>("note_delete", { input: { workspaceId, id } });
  },

  listNotes(workspaceId: string, taskId: string): Promise<TaskNote[]> {
    return invoke<TaskNote[]>("note_list", {
      input: { workspaceId, taskId },
    });
  },

  // ---- 步骤 ----
  addStep(workspaceId: string, taskId: string, title: string): Promise<TaskStep> {
    return invoke<TaskStep>("step_add", {
      input: { workspaceId, taskId, title },
    });
  },

  updateStep(workspaceId: string, id: string, title: string): Promise<TaskStep> {
    return invoke<TaskStep>("step_update", {
      input: { workspaceId, id, title },
    });
  },

  deleteStep(workspaceId: string, id: string): Promise<void> {
    return invoke<void>("step_delete", { input: { workspaceId, id } });
  },

  setStepCompleted(
    workspaceId: string,
    id: string,
    completed: boolean,
  ): Promise<TaskStep> {
    return invoke<TaskStep>("step_set_completed", {
      input: { workspaceId, id, completed },
    });
  },

  reorderSteps(
    workspaceId: string,
    taskId: string,
    orderedIds: string[],
  ): Promise<void> {
    return invoke<void>("step_reorder", {
      input: { workspaceId, taskId, orderedIds },
    });
  },

  // ---- 提醒 ----
  createReminder(
    workspaceId: string,
    taskId: string,
    remindAt: number,
  ): Promise<Reminder> {
    return invoke<Reminder>("reminder_create", {
      input: { workspaceId, taskId, remindAt },
    });
  },

  updateReminder(
    workspaceId: string,
    id: string,
    remindAt: number,
  ): Promise<Reminder> {
    return invoke<Reminder>("reminder_update", {
      input: { workspaceId, id, remindAt },
    });
  },

  cancelReminder(workspaceId: string, taskId: string): Promise<void> {
    return invoke<void>("reminder_cancel", {
      input: { workspaceId, taskId },
    });
  },
};
