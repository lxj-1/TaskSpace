import { reactive } from "vue";

export type ToastKind = "success" | "error" | "info";

export interface ToastItem {
  id: number;
  kind: ToastKind;
  message: string;
}

export type WorkspaceModalMode = "create" | "rename" | "relocate";

export interface WorkspaceModalState {
  open: boolean;
  mode: WorkspaceModalMode;
  workspaceId: string | null;
}

export interface TaskEditorState {
  open: boolean;
  mode: "create" | "edit";
  taskId: string | null;
  /** 新建待办时预填的计划日期（YYYY-MM-DD） */
  scheduledDate: string | null;
  /** 新建待办时预选的事项 ID（从事项详情页创建时自动继承） */
  presetGroupId: string | null;
}

const state = reactive({
  toasts: [] as ToastItem[],
  workspaceModal: { open: false, mode: "create", workspaceId: null } as WorkspaceModalState,
  taskEditor: {
    open: false,
    mode: "create",
    taskId: null,
    scheduledDate: null,
    presetGroupId: null,
  } as TaskEditorState,
});

let toastSeq = 0;

function pushToast(kind: ToastKind, message: string, timeout: number) {
  const id = ++toastSeq;
  state.toasts.push({ id, kind, message });
  window.setTimeout(() => {
    const index = state.toasts.findIndex((t) => t.id === id);
    if (index >= 0) state.toasts.splice(index, 1);
  }, timeout);
}

export const uiStore = {
  state,

  toast: {
    success(message: string) {
      pushToast("success", message, 2600);
    },
    info(message: string) {
      pushToast("info", message, 2600);
    },
    error(message: string) {
      pushToast("error", message, 5200);
    },
  },

  dismissToast(id: number) {
    const index = state.toasts.findIndex((t) => t.id === id);
    if (index >= 0) state.toasts.splice(index, 1);
  },

  openWorkspaceModal(mode: WorkspaceModalMode, workspaceId: string | null = null) {
    state.workspaceModal.open = true;
    state.workspaceModal.mode = mode;
    state.workspaceModal.workspaceId = workspaceId;
  },

  closeWorkspaceModal() {
    state.workspaceModal.open = false;
  },

  openTaskCreate(
    scheduledDate: string | null = null,
    presetGroupId: string | null = null,
  ) {
    state.taskEditor.open = true;
    state.taskEditor.mode = "create";
    state.taskEditor.taskId = null;
    state.taskEditor.scheduledDate = scheduledDate;
    state.taskEditor.presetGroupId = presetGroupId;
  },

  openTaskEdit(taskId: string) {
    state.taskEditor.open = true;
    state.taskEditor.mode = "edit";
    state.taskEditor.taskId = taskId;
    state.taskEditor.scheduledDate = null;
    state.taskEditor.presetGroupId = null;
  },

  closeTaskEditor() {
    state.taskEditor.open = false;
  },
};

/** 等待下一次渲染，用于弹窗内输入框聚焦 */
export function nextTickPromise(): Promise<void> {
  return new Promise((resolve) => {
    window.setTimeout(resolve, 0);
  });
}
