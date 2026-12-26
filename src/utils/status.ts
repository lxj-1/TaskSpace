import {
  STATUS_CANCELLED,
  STATUS_COMPLETED,
  STATUS_ON_HOLD,
  STATUS_SUPERSEDED,
  STATUS_TODO,
} from "@/types/task";

export type TaskStatusValue = 0 | 1 | 2 | 3 | 4;

const STATUS_LABELS: Record<number, string> = {
  [STATUS_TODO]: "待办",
  [STATUS_COMPLETED]: "已完成",
  [STATUS_CANCELLED]: "已取消",
  [STATUS_ON_HOLD]: "已搁置",
  [STATUS_SUPERSEDED]: "已替代",
};

/** 终态/非活动状态（已取消 / 已搁置 / 已替代）的列表展示色 */
const STATUS_TAG_CLASSES: Record<number, string> = {
  [STATUS_TODO]: "bg-accent-soft text-accent-strong",
  [STATUS_COMPLETED]: "bg-emerald-50 text-emerald-600",
  [STATUS_CANCELLED]: "bg-rose-50 text-rose-600",
  [STATUS_ON_HOLD]: "bg-amber-50 text-amber-700",
  [STATUS_SUPERSEDED]: "bg-slate-200 text-slate-600",
};

export function statusLabel(status: number | null | undefined): string {
  if (status == null) return "未知";
  return STATUS_LABELS[status] ?? "未知";
}

export function statusTagClass(status: number | null | undefined): string {
  if (status == null) return "bg-slate-100 text-slate-500";
  return STATUS_TAG_CLASSES[status] ?? "bg-slate-100 text-slate-500";
}

export function isTodoStatus(status: number | null | undefined): boolean {
  return status === STATUS_TODO;
}

export function isCompletedStatus(status: number | null | undefined): boolean {
  return status === STATUS_COMPLETED;
}

/** 已终止区域管理的状态：CANCELLED / ON_HOLD / SUPERSEDED */
export function isTerminatedStatus(status: number | null | undefined): boolean {
  return (
    status === STATUS_CANCELLED ||
    status === STATUS_ON_HOLD ||
    status === STATUS_SUPERSEDED
  );
}

export const TERMINATED_STATUS_OPTIONS: {
  value: number;
  label: string;
}[] = [
  { value: STATUS_CANCELLED, label: "已取消" },
  { value: STATUS_ON_HOLD, label: "已搁置" },
  { value: STATUS_SUPERSEDED, label: "已替代" },
];

/** 进入非活动状态时的原因占位提示 */
export function statusReasonPlaceholder(status: number): string {
  switch (status) {
    case STATUS_CANCELLED:
      return "例如：需求取消、重复任务…（可选）";
    case STATUS_ON_HOLD:
      return "例如：等待外部确认、暂缓处理…（可选）";
    case STATUS_SUPERSEDED:
      return "例如：已由新方案替代…（可选）";
    default:
      return "原因（可选）";
  }
}
