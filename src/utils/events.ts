import type { TaskEvent } from "@/types/task";
import { formatShortDateTime } from "./format";

const EVENT_LABELS: Record<string, string> = {
  TASK_CREATED: "创建待办",
  TASK_UPDATED: "更新待办",
  TASK_COMPLETED: "完成待办",
  TASK_REOPENED: "重新打开待办",
  TASK_DELETED: "删除待办",
  TASK_STATUS_CHANGED: "变更状态",
  TASK_TITLE_CHANGED: "修改标题",
  TASK_DESCRIPTION_CHANGED: "修改基础说明",
  TASK_RELATION_CREATED: "建立任务关系",
  TASK_DERIVED_CREATED: "创建衍生任务",
  TASK_FOLLOW_UP_CREATED: "创建后续任务",
  TASK_SUPERSEDED: "被新任务替代",
  TASK_CURRENT_ACTION_CHANGED: "修改当前行动",
  TASK_GROUP_CHANGED: "变更所属事项",
  GROUP_CREATED: "创建事项",
  GROUP_UPDATED: "更新事项",
  GROUP_DELETED: "删除事项",
  ATTACHMENT_ADDED: "添加附件",
  ATTACHMENT_DELETED: "删除附件",
  DUE_DATE_CHANGED: "修改截止时间",
  TASK_SCHEDULED: "安排计划日期",
  TASK_SCHEDULE_CHANGED: "修改计划日期",
  TASK_SCHEDULE_CLEARED: "取消计划日期",
  NOTE_ADDED: "添加过程记录",
  NOTE_UPDATED: "编辑过程记录",
  NOTE_DELETED: "删除过程记录",
  STEP_ADDED: "添加步骤",
  STEP_UPDATED: "更新步骤",
  STEP_COMPLETED: "完成步骤",
  STEP_UNCOMPLETED: "取消完成步骤",
  STEP_DELETED: "删除步骤",
  REMINDER_CREATED: "设置提醒",
  REMINDER_UPDATED: "修改提醒",
  REMINDER_CANCELLED: "取消提醒",
};

const FIELD_LABELS: Record<string, string> = {
  title: "标题",
  description: "说明",
  priority: "优先级",
  completion_note: "完成说明",
  due_at: "截止时间",
};

function fmtTime(value: unknown): string {
  if (typeof value === "number") return formatShortDateTime(value);
  return "未设置";
}

function fmtDate(value: unknown): string {
  if (typeof value === "string" && value) return value;
  return "未安排";
}

function str(value: unknown): string {
  return typeof value === "string" ? value : "";
}

function relationSummary(p: Record<string, unknown>): string {
  const type = str(p.relation_type);
  const role = str(p.role);
  const title = str(p.related_title) || str(p.derived_title) || str(p.superseded_by_title);
  let text = "";
  if (type === "DERIVED_FROM") {
    text =
      role === "target"
        ? title
          ? `新增衍生任务「${title}」`
          : "新增衍生任务"
        : title
          ? `衍生自「${title}」`
          : "由原任务衍生";
  } else if (type === "SUPERSEDES") {
    text =
      role === "target"
        ? title
          ? `被「${title}」替代`
          : "被新任务替代"
        : title
          ? `替代了「${title}」`
          : "替代原任务";
  } else if (type === "FOLLOWS") {
    text =
      role === "target"
        ? title
          ? `新增后续任务「${title}」`
          : "新增后续任务"
        : title
          ? `承接自「${title}」`
          : "承接自原任务";
  } else if (title) {
    text = `关联任务「${title}」`;
  }
  const note = str(p.note);
  if (note) text += `（${note}）`;
  return text;
}

export function eventLabel(type: string): string {
  return EVENT_LABELS[type] ?? type;
}

export function eventDetail(event: TaskEvent): string {
  const p = event.payload ?? {};
  switch (event.eventType) {
    case "TASK_UPDATED": {
      const changed = Array.isArray(p.changed) ? (p.changed as string[]) : [];
      if (p.action === "reordered") {
        const order = Array.isArray(p.order) ? (p.order as string[]).length : 0;
        return `调整了步骤顺序（共 ${order} 步）`;
      }
      if (changed.length) {
        return `修改了 ${changed.map((c) => FIELD_LABELS[c] ?? c).join("、")}`;
      }
      return "";
    }
    case "TASK_TITLE_CHANGED":
      return `${str(p.old_title) || "（空）"} → ${str(p.new_title) || "（空）"}`;
    case "TASK_DESCRIPTION_CHANGED": {
      const before = str(p.old_description).length;
      const after = str(p.new_description).length;
      return `基础说明已更新（${before} 字 → ${after} 字）`;
    }
    case "TASK_STATUS_CHANGED": {
      const from = str(p.old_status_label) || "未知";
      const to = str(p.new_status_label) || "未知";
      const reason = str(p.reason);
      return `${from} → ${to}${reason ? `（原因：${reason}）` : ""}`;
    }
    case "TASK_RELATION_CREATED":
    case "TASK_DERIVED_CREATED":
      return relationSummary(p);
    case "TASK_FOLLOW_UP_CREATED": {
      const title = str(p.follow_up_title) || str(p.related_title);
      const note = str(p.note);
      return `${title ? `新增后续任务「${title}」` : "新增后续任务"}${note ? `（${note}）` : ""}`;
    }
    case "TASK_CURRENT_ACTION_CHANGED": {
      const from = str(p.old_current_action);
      const to = str(p.new_current_action);
      if (!from && to) return `设置为「${to}」`;
      if (from && !to) return `清空（原：「${from}」）`;
      return `「${from}」 → 「${to}」`;
    }
    case "TASK_GROUP_CHANGED": {
      const oldName = str(p.old_group_name);
      const newName = str(p.new_group_name);
      const oldId = str(p.old_group_id);
      const newId = str(p.new_group_id);
      if (p.reason === "group_deleted") {
        if (oldName) return `事项「${oldName}」已删除，任务变为未归类`;
        if (oldId) return "未命名事项已删除，任务变为未归类";
        return "事项已删除，任务变为未归类";
      }
      if (!oldId && newId && !newName) return "加入未命名事项";
      if (oldId && !newId) return oldName ? `移出事项「${oldName}」` : "移出未命名事项";
      if (oldId && newId && !newName) {
        return oldName ? `「${oldName}」 → 「未命名事项」` : "";
      }
      if (!oldName && newName) return `加入事项「${newName}」`;
      if (oldName && !newName && newId) return `「${oldName}」 → 「未命名事项」`;
      if (oldName && newName) return `「${oldName}」 → 「${newName}」`;
      if (!oldId && newId) return "加入未命名事项";
      return "";
    }
    case "GROUP_CREATED":
      if (p.is_unnamed === true || p.auto_created === true) {
        return str(p.name) ? `「${str(p.name)}」` : "自动创建未命名事项";
      }
      return str(p.name) ? `「${str(p.name)}」` : "";
    case "GROUP_UPDATED": {
      const changed = Array.isArray(p.changed) ? (p.changed as string[]) : [];
      const parts: string[] = [];
      const oldName = str(p.old_name);
      const newName = str(p.new_name);
      if (p.was_unnamed === true && newName) {
        parts.push(`为未命名事项设置名称「${newName}」`);
      } else if (oldName || newName) {
        parts.push(
          `名称：「${oldName || "未命名事项"}」→「${newName || "未命名事项"}」`,
        );
      }
      if (changed.includes("description")) parts.push("描述已更新");
      if (
        !changed.includes("name") &&
        newName &&
        p.was_unnamed !== true
      ) {
        parts.push(`名称改为「${newName}」`);
      }
      return parts.join(" · ");
    }
    case "GROUP_DELETED": {
      const name = str(p.name);
      const released = typeof p.released_task_count === "number" ? p.released_task_count : 0;
      const label = name ? `「${name}」` : "未命名事项";
      return `${label}已删除${released ? `，${released} 个任务变为未归类` : ""}`;
    }
    case "ATTACHMENT_ADDED":
      return `${str(p.original_name)}${typeof p.file_size === "number" ? `（${Math.max(1, Math.round(p.file_size / 1024))} KB）` : ""}`;
    case "ATTACHMENT_DELETED": {
      const name = str(p.original_name);
      return `${name}${p.reason === "note_deleted" ? "（随过程记录删除）" : ""}`;
    }
    case "TASK_SUPERSEDED": {
      const title = str(p.superseded_by_title);
      const reason = str(p.reason);
      const parts: string[] = [];
      if (title) parts.push(`由「${title}」替代`);
      if (reason) parts.push(`原因：${reason}`);
      return parts.join(" · ");
    }
    case "DUE_DATE_CHANGED":
      return `${fmtTime(p.old_due_at)} → ${fmtTime(p.new_due_at)}`;
    case "TASK_SCHEDULED":
    case "TASK_SCHEDULE_CHANGED":
    case "TASK_SCHEDULE_CLEARED":
      return `${fmtDate(p.old_scheduled_date)} → ${fmtDate(p.new_scheduled_date)}`;
    case "TASK_COMPLETED": {
      const parts: string[] = [];
      if (p.has_completion_note) parts.push("附有完成说明");
      if (typeof p.scheduled_date_at_completion === "string") {
        parts.push(`完成时计划 ${p.scheduled_date_at_completion}`);
      }
      return parts.join(" · ");
    }
    case "TASK_CREATED":
      return typeof p.title === "string" ? p.title : "";
    case "STEP_ADDED":
    case "STEP_UPDATED":
    case "STEP_DELETED":
    case "STEP_COMPLETED":
    case "STEP_UNCOMPLETED":
      return typeof p.title === "string" ? `「${p.title}」` : "";
    case "REMINDER_CREATED":
    case "REMINDER_UPDATED":
    case "REMINDER_CANCELLED": {
      if (event.eventType === "REMINDER_CANCELLED") {
        if (p.reason === "task_completed") return "完成任务时自动取消";
        if (p.reason === "task_deleted") return "删除任务时自动取消";
        if (p.reason === "task_cancelled") return "任务取消时自动取消";
        if (p.reason === "task_on_hold") return "任务搁置时自动取消";
        if (p.reason === "task_superseded") return "任务被替代时自动取消";
        return "手动取消";
      }
      if (event.eventType === "REMINDER_UPDATED") {
        return `${fmtTime(p.old_remind_at)} → ${fmtTime(p.new_remind_at)}`;
      }
      return fmtTime(p.remind_at);
    }
    default:
      return "";
  }
}
