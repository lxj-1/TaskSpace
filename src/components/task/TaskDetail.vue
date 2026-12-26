<script setup lang="ts">
import { computed, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import ConfirmDialog from "@/components/common/ConfirmDialog.vue";
import {
  REMINDER_CANCELLED,
  REMINDER_FIRED,
  REMINDER_PENDING,
  STATUS_CANCELLED,
  STATUS_COMPLETED,
  STATUS_ON_HOLD,
  STATUS_SUPERSEDED,
  STATUS_TODO,
  type TaskRelationView,
} from "@/types/task";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { eventDetail, eventLabel } from "@/utils/events";
import {
  isTerminatedStatus,
  statusLabel,
  statusReasonPlaceholder,
  statusTagClass,
} from "@/utils/status";
import { todayKey, weekdayLabel } from "@/utils/calendar";
import {
  dueLabel,
  formatDateTime,
  formatShortDateTime,
  fromDateTimeLocal,
  toDateTimeLocal,
} from "@/utils/format";
import CompletionEditor from "./CompletionEditor.vue";
import TaskNotes from "./TaskNotes.vue";
import TaskRelationDialog from "./TaskRelationDialog.vue";
import TaskSteps from "./TaskSteps.vue";

const detail = computed(() => taskStore.state.detail);
const task = computed(() => detail.value?.task ?? null);
const status = computed(() => task.value?.status ?? STATUS_TODO);
const completed = computed(() => status.value === STATUS_COMPLETED);
const isTodo = computed(() => status.value === STATUS_TODO);
const isTerminated = computed(() => isTerminatedStatus(status.value));
const isSuperseded = computed(() => status.value === STATUS_SUPERSEDED);
const canSupersede = computed(() => isTodo.value || isSuperseded.value);
const reminder = computed(() => detail.value?.reminder ?? null);
const relations = computed(() => detail.value?.relations ?? []);
const unfinishedStepCount = computed(
  () => detail.value?.steps.filter((s) => !s.isCompleted).length ?? 0,
);
const dueInfo = computed(() =>
  task.value?.dueAt != null ? dueLabel(task.value.dueAt) : null,
);
const eventsDesc = computed(() => [...(detail.value?.events ?? [])].reverse());

const scheduledText = computed(() => {
  const date = task.value?.scheduledDate;
  if (!date) return "";
  return `${date} ${weekdayLabel(date)}`;
});
const scheduledPast = computed(() => {
  const date = task.value?.scheduledDate;
  return !!date && isTodo.value && date < todayKey();
});

const editingReminder = ref(false);
const reminderInput = ref("");
const reminderError = ref("");
const editingSchedule = ref(false);
const scheduleInput = ref("");
const scheduleError = ref("");
const showCompletion = ref(false);
const completing = ref(false);
const savingNote = ref(false);
const showDelete = ref(false);
const deleting = ref(false);
const eventsOpen = ref(false);

// ---- V1.2 生命周期操作与任务关系 ----
const statusAction = ref<"cancel" | "hold" | null>(null);
const reasonInput = ref("");
const statusBusy = ref(false);
const showRestore = ref(false);
const restoring = ref(false);
const relationMode = ref<"derived" | "superseding" | null>(null);

const restoreMessage = computed(() => {
  const current = task.value;
  if (!current) return "";
  const lines = [
    `确定将「${current.title}」恢复为待办吗？`,
    "",
    "请注意：",
    "· 原任务可能已经逾期。",
    `· 原计划日期（${current.scheduledDate || "未设置"}）和截止日期不会自动改变。`,
    "· 原提醒不会自动重新激活，如需提醒请重新设置。",
  ];
  const superseders = relations.value.filter(
    (r) => r.relationType === "SUPERSEDES" && r.role === "target",
  );
  for (const r of superseders) {
    const deleted = r.relatedDeletedAt ? "（关联任务已删除）" : "";
    lines.push(
      `· 该任务已被「${r.relatedTitle}」替代${deleted}，当前状态：${statusLabel(r.relatedStatus)}，请检查替代任务。`,
    );
  }
  if (relations.value.length) {
    lines.push("· 恢复后仍保留全部任务关系。");
  }
  return lines.join("\n");
});

function relationPhrase(r: TaskRelationView): string {
  if (r.relationType === "DERIVED_FROM") {
    return r.role === "source" ? "衍生自" : "衍生任务";
  }
  if (r.relationType === "SUPERSEDES") {
    return r.role === "source" ? "替代了" : "被替代为";
  }
  return "关联";
}

function openRelated(r: TaskRelationView): void {
  if (r.relatedDeletedAt) return;
  void taskStore.selectTask(r.relatedTaskId);
}

function openStatusAction(kind: "cancel" | "hold"): void {
  showCompletion.value = false;
  reasonInput.value = "";
  statusAction.value = kind;
}

async function confirmStatusAction(): Promise<void> {
  const current = task.value;
  const action = statusAction.value;
  if (!current || !action || statusBusy.value) return;
  statusBusy.value = true;
  const result =
    action === "cancel"
      ? await taskStore.cancelTask(current.id, reasonInput.value)
      : await taskStore.holdTask(current.id, reasonInput.value);
  statusBusy.value = false;
  if (result) {
    statusAction.value = null;
    reasonInput.value = "";
  }
}

async function confirmRestore(): Promise<void> {
  const current = task.value;
  if (!current || restoring.value) return;
  restoring.value = true;
  const result = await taskStore.restoreTask(current.id);
  restoring.value = false;
  if (result) showRestore.value = false;
}

watch(
  () => task.value?.id,
  () => {
    editingReminder.value = false;
    reminderInput.value = "";
    reminderError.value = "";
    editingSchedule.value = false;
    scheduleInput.value = "";
    scheduleError.value = "";
    showCompletion.value = false;
    showDelete.value = false;
    eventsOpen.value = false;
    statusAction.value = null;
    reasonInput.value = "";
    showRestore.value = false;
    relationMode.value = null;
  },
);

function openScheduleEditor() {
  scheduleError.value = "";
  scheduleInput.value = task.value?.scheduledDate ?? "";
  editingSchedule.value = true;
}

async function saveSchedule() {
  if (!task.value) return;
  const value = scheduleInput.value;
  if (!value) {
    await clearSchedule();
    return;
  }
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) {
    scheduleError.value = "请选择有效的计划日期";
    return;
  }
  const ok = await taskStore.setScheduledDate(task.value.id, value);
  if (ok) editingSchedule.value = false;
}

async function clearSchedule() {
  if (!task.value) return;
  const ok = await taskStore.setScheduledDate(task.value.id, null);
  if (ok) editingSchedule.value = false;
}

function openReminderEditor() {
  reminderError.value = "";
  const current = reminder.value;
  reminderInput.value =
    current && current.status === REMINDER_PENDING
      ? toDateTimeLocal(current.remindAt)
      : "";
  editingReminder.value = true;
}

async function saveReminder() {
  reminderError.value = "";
  const ms = fromDateTimeLocal(reminderInput.value);
  if (ms == null) {
    reminderError.value = "请选择提醒时间";
    return;
  }
  if (ms <= Date.now()) {
    reminderError.value = "提醒时间必须晚于当前时间";
    return;
  }
  const current = reminder.value;
  const ok =
    current && current.status === REMINDER_PENDING
      ? await taskStore.updateReminder(current.id, ms)
      : await taskStore.createReminder(ms);
  if (ok) editingReminder.value = false;
}

async function cancelReminder() {
  if (!task.value) return;
  await taskStore.cancelReminder(task.value.id);
}

async function finishTask(note: string) {
  if (!task.value || completing.value) return;
  completing.value = true;
  const ok = await taskStore.completeTask(task.value.id, note);
  completing.value = false;
  if (ok) showCompletion.value = false;
}

async function reopenTask() {
  if (!task.value) return;
  showCompletion.value = false;
  await taskStore.reopenTask(task.value.id);
}

async function saveCompletionNote(note: string) {
  if (savingNote.value) return;
  savingNote.value = true;
  await taskStore.updateCompletionNote(note);
  savingNote.value = false;
}

async function confirmDelete() {
  if (!task.value || deleting.value) return;
  deleting.value = true;
  const ok = await taskStore.deleteTask(task.value.id);
  deleting.value = false;
  if (ok) showDelete.value = false;
}
</script>

<template>
  <div
    v-if="!detail && taskStore.state.loadingDetail"
    class="flex h-full items-center justify-center gap-2 p-10 text-sm text-slate-400"
  >
    <div
      class="h-4 w-4 animate-spin rounded-full border-2 border-slate-200 border-t-accent"
    />
    加载详情…
  </div>

  <div v-else-if="detail && task" class="flex min-h-full flex-col">
    <header
      class="sticky top-0 z-10 border-b border-slate-100 bg-surface-raised/95 px-5 py-3.5 backdrop-blur"
    >
      <div class="flex items-start justify-between gap-2">
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-1.5">
            <span
              class="tag"
              :class="statusTagClass(status)"
            >
              {{ isTodo ? "进行中" : statusLabel(status) }}
            </span>
            <span v-if="task.priority === 1" class="tag bg-rose-50 text-rose-600">
              <AppIcon name="flag" :size="11" />
              重要
            </span>
            <span
              v-if="task.templateId"
              class="tag bg-violet-50 text-violet-600"
            >
              来自模板
            </span>
          </div>
          <h2 class="mt-1.5 break-words text-[17px] font-semibold leading-6 text-slate-800">
            {{ task.title }}
          </h2>
        </div>
        <div class="flex shrink-0 items-center gap-0.5">
          <button
            class="btn-icon"
            type="button"
            title="编辑待办"
            @click="uiStore.openTaskEdit(task.id)"
          >
            <AppIcon name="edit" :size="16" />
          </button>
          <button
            class="btn-icon hover:!bg-rose-50 hover:!text-rose-600"
            type="button"
            title="删除待办"
            @click="showDelete = true"
          >
            <AppIcon name="trash" :size="16" />
          </button>
          <button
            class="btn-icon"
            type="button"
            title="关闭详情"
            @click="taskStore.selectTask(null)"
          >
            <AppIcon name="x" :size="17" />
          </button>
        </div>
      </div>
    </header>

    <div class="flex-1 space-y-6 px-5 py-4">
      <!-- 已终止状态摘要 -->
      <section
        v-if="isTerminated"
        class="rounded-xl border border-slate-200 bg-slate-50/70 p-3"
      >
        <div class="flex items-center justify-between gap-2">
          <p class="text-xs font-medium text-slate-700">
            当前状态：{{ statusLabel(status) }}
          </p>
          <span class="text-[11px] text-slate-400">
            {{ task.statusChangedAt ? formatDateTime(task.statusChangedAt) : "" }}
          </span>
        </div>
        <p class="mt-1.5 break-words text-xs leading-5 text-slate-600">
          <span class="text-slate-400">状态原因：</span>
          {{ task.statusReason || "未填写" }}
        </p>
        <p class="mt-1 text-[11px] leading-4 text-slate-400">
          已终止任务不参与普通待办与逾期统计，可随时恢复为待办。
        </p>
      </section>

      <!-- 时间信息 -->
      <section class="grid grid-cols-2 gap-x-4 gap-y-3">
        <div>
          <p class="text-[11px] text-slate-400">创建时间</p>
          <p class="mt-0.5 text-xs text-slate-600">
            {{ formatDateTime(task.createdAt) }}
          </p>
        </div>
        <div>
          <p class="text-[11px] text-slate-400">截止时间</p>
          <div class="mt-0.5 flex flex-wrap items-center gap-1.5 text-xs">
            <span
              :class="
                dueInfo?.overdue && isTodo
                  ? 'font-medium text-rose-600'
                  : task.dueAt
                    ? 'text-slate-600'
                    : 'text-slate-400'
              "
            >
              {{ task.dueAt ? formatDateTime(task.dueAt) : "未设置" }}
            </span>
            <span
              v-if="task.dueAt && dueInfo"
              class="tag"
              :class="
                dueInfo.overdue && isTodo
                  ? 'bg-rose-50 text-rose-600'
                  : 'bg-slate-100 text-slate-500'
              "
            >
              {{ dueInfo.text }}
            </span>
          </div>
        </div>
        <div class="col-span-2">
          <p class="text-[11px] text-slate-400">计划完成日期</p>
          <div v-if="editingSchedule" class="mt-1 space-y-1">
            <div class="flex items-center gap-1.5">
              <input
                v-model="scheduleInput"
                class="input flex-1 py-1 text-xs"
                type="date"
                @keydown.enter.prevent="saveSchedule"
              />
              <button
                class="btn-primary !px-2.5 !py-1 !text-xs"
                type="button"
                @click="saveSchedule"
              >
                保存
              </button>
              <button
                class="btn-secondary !px-2.5 !py-1 !text-xs"
                type="button"
                @click="editingSchedule = false"
              >
                取消
              </button>
            </div>
            <p
              v-if="scheduleError"
              class="text-[11px] font-medium text-rose-600"
            >
              {{ scheduleError }}
            </p>
          </div>
          <div v-else class="mt-0.5 flex flex-wrap items-center gap-1.5 text-xs">
            <span
              :class="
                task.scheduledDate
                  ? scheduledPast
                    ? 'font-medium text-amber-700'
                    : 'text-slate-600'
                  : 'text-slate-400'
              "
            >
              {{ task.scheduledDate ? scheduledText : "未安排" }}
            </span>
            <span
              v-if="task.scheduledDate && scheduledPast"
              class="tag bg-amber-50 text-amber-700"
            >
              已过期未完成
            </span>
            <template v-if="isTodo">
              <button
                class="btn-ghost !px-2 !py-0.5 !text-[11px]"
                type="button"
                @click="openScheduleEditor"
              >
                {{ task.scheduledDate ? "修改" : "设置" }}
              </button>
              <button
                v-if="task.scheduledDate"
                class="btn-ghost !px-2 !py-0.5 !text-[11px] hover:!text-rose-600"
                type="button"
                @click="clearSchedule"
              >
                清除
              </button>
            </template>
          </div>
        </div>
        <div v-if="task.completedAt != null" class="col-span-2">
          <p class="text-[11px] text-slate-400">完成时间</p>
          <p class="mt-0.5 text-xs font-medium text-emerald-600">
            {{ formatDateTime(task.completedAt) }}
          </p>
        </div>
      </section>

      <!-- 待办操作：完成 / 搁置 / 取消 / 创建关联任务 -->
      <section v-if="isTodo" class="space-y-2.5">
        <div>
          <button
            v-if="!showCompletion"
            class="btn-primary w-full"
            type="button"
            @click="showCompletion = true"
          >
            <AppIcon name="check" :size="16" />
            标记为已完成
          </button>
          <div
            v-else
            class="rounded-xl border border-emerald-200 bg-emerald-50/60 p-3"
          >
            <CompletionEditor
              mode="complete"
              :initial-note="task.completionNote"
              :busy="completing"
              @submit="finishTask"
              @cancel="showCompletion = false"
            />
          </div>
        </div>

        <div class="grid grid-cols-2 gap-2">
          <button
            class="btn-secondary"
            type="button"
            :disabled="statusBusy"
            @click="openStatusAction('hold')"
          >
            <AppIcon name="pause" :size="14" />
            搁置
          </button>
          <button
            class="btn-secondary"
            type="button"
            :disabled="statusBusy"
            @click="openStatusAction('cancel')"
          >
            <AppIcon name="ban" :size="14" />
            取消
          </button>
        </div>

        <div
          v-if="statusAction"
          class="space-y-2 rounded-xl border border-slate-200 bg-slate-50/70 p-3"
        >
          <label class="label !mb-0" for="status-reason">
            {{ statusAction === "cancel" ? "取消原因（可选）" : "搁置原因（可选）" }}
          </label>
          <input
            id="status-reason"
            v-model="reasonInput"
            class="input py-1.5 text-xs"
            type="text"
            maxlength="500"
            :placeholder="
              statusReasonPlaceholder(
                statusAction === 'cancel' ? STATUS_CANCELLED : STATUS_ON_HOLD,
              )
            "
            @keydown.enter.prevent="confirmStatusAction"
          />
          <p class="text-[11px] leading-4 text-slate-400">
            {{
              statusAction === "cancel"
                ? "取消后任务进入「已终止」区域，保留全部过程记录与历史，可随时恢复。"
                : "搁置后任务进入「已终止」区域，未触发的提醒会自动取消，可随时恢复。"
            }}
          </p>
          <div class="flex justify-end gap-2">
            <button
              class="btn-secondary !py-1 !text-xs"
              type="button"
              :disabled="statusBusy"
              @click="statusAction = null"
            >
              返回
            </button>
            <button
              class="btn-primary !py-1 !text-xs"
              type="button"
              :disabled="statusBusy"
              @click="confirmStatusAction"
            >
              {{
                statusBusy
                  ? "处理中…"
                  : statusAction === "cancel"
                    ? "确认取消任务"
                    : "确认搁置任务"
              }}
            </button>
          </div>
        </div>

        <div class="grid grid-cols-2 gap-2 pt-1">
          <button
            class="btn-secondary !py-1.5 !text-xs"
            type="button"
            @click="relationMode = 'derived'"
          >
            <AppIcon name="relation" :size="14" />
            创建衍生任务
          </button>
          <button
            class="btn-secondary !py-1.5 !text-xs"
            type="button"
            @click="relationMode = 'superseding'"
          >
            <AppIcon name="swap" :size="14" />
            创建替代任务
          </button>
        </div>
      </section>

      <!-- 已完成：重新打开 / 完成说明 / 衍生任务 -->
      <section v-else-if="completed" class="space-y-2.5">
        <button
          class="btn-secondary w-full"
          type="button"
          @click="reopenTask"
        >
          <AppIcon name="rotate" :size="15" />
          重新打开待办
        </button>
        <div class="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
          <CompletionEditor
            mode="edit"
            :initial-note="task.completionNote"
            :busy="savingNote"
            @submit="saveCompletionNote"
          />
        </div>
        <button
          class="btn-secondary w-full !py-1.5 !text-xs"
          type="button"
          @click="relationMode = 'derived'"
        >
          <AppIcon name="relation" :size="14" />
          创建衍生任务
        </button>
      </section>

      <!-- 已终止：恢复为待办 / 关联任务 -->
      <section v-else class="space-y-2.5">
        <button
          class="btn-primary w-full"
          type="button"
          :disabled="restoring"
          @click="showRestore = true"
        >
          <AppIcon name="rotate" :size="15" />
          恢复为待办
        </button>
        <div class="grid grid-cols-2 gap-2">
          <button
            class="btn-secondary !py-1.5 !text-xs"
            type="button"
            @click="relationMode = 'derived'"
          >
            <AppIcon name="relation" :size="14" />
            创建衍生任务
          </button>
          <button
            v-if="canSupersede"
            class="btn-secondary !py-1.5 !text-xs"
            type="button"
            @click="relationMode = 'superseding'"
          >
            <AppIcon name="swap" :size="14" />
            创建替代任务
          </button>
        </div>
        <p class="text-[11px] leading-4 text-slate-400">
          恢复后保留原任务 ID、创建时间、过程记录、历史事件与任务关系；原计划和截止日期不会自动改变，原提醒不会自动重新激活。
        </p>
      </section>

      <!-- 提醒 -->
      <section>
        <h3 class="section-title mb-2">提醒</h3>
        <div class="rounded-lg border border-slate-200 px-3 py-2.5 text-xs">
          <template v-if="editingReminder">
            <div class="flex items-center gap-1.5">
              <input
                v-model="reminderInput"
                class="input flex-1 py-1 text-xs"
                type="datetime-local"
                @keydown.enter.prevent="saveReminder"
              />
              <button
                class="btn-primary !px-2.5 !py-1 !text-xs"
                type="button"
                @click="saveReminder"
              >
                保存
              </button>
              <button
                class="btn-secondary !px-2.5 !py-1 !text-xs"
                type="button"
                @click="editingReminder = false"
              >
                取消
              </button>
            </div>
            <p class="mt-1.5 text-[11px] leading-4 text-slate-400">
              提醒时间需晚于当前时间。应用运行期间（包括最小化到系统托盘）到点会发送系统通知。
            </p>
            <p v-if="reminderError" class="mt-1 text-[11px] font-medium text-rose-600">
              {{ reminderError }}
            </p>
          </template>

          <template v-else-if="reminder && reminder.status === REMINDER_PENDING">
            <div class="flex items-center justify-between gap-2">
              <div class="flex flex-wrap items-center gap-1.5 text-accent-strong">
                <AppIcon name="clock" :size="14" />
                <span class="font-medium">{{ formatDateTime(reminder.remindAt) }}</span>
                <span class="tag bg-accent-soft text-accent-strong">待提醒</span>
              </div>
              <div v-if="isTodo" class="flex shrink-0 items-center gap-0.5">
                <button
                  class="btn-ghost !px-2 !py-1 !text-xs"
                  type="button"
                  @click="openReminderEditor"
                >
                  修改
                </button>
                <button
                  class="btn-ghost !px-2 !py-1 !text-xs hover:!text-rose-600"
                  type="button"
                  @click="cancelReminder"
                >
                  取消
                </button>
              </div>
            </div>
          </template>

          <template v-else-if="reminder && reminder.status === REMINDER_FIRED">
            <div class="flex flex-wrap items-center gap-1.5 text-emerald-600">
              <AppIcon name="check-circle" :size="14" />
              <span>已触发</span>
              <span class="text-slate-400">
                {{ formatDateTime(reminder.notifiedAt ?? reminder.remindAt) }}
              </span>
            </div>
            <button
              v-if="isTodo"
              class="mt-2 text-[11px] font-medium text-accent-strong hover:underline"
              type="button"
              @click="openReminderEditor"
            >
              重新设置提醒
            </button>
          </template>

          <template v-else>
            <div class="flex items-center justify-between gap-2">
              <span class="text-slate-400">
                {{
                  reminder && reminder.status === REMINDER_CANCELLED
                    ? "提醒已取消"
                    : "未设置提醒"
                }}
              </span>
              <button
                v-if="isTodo"
                class="btn-ghost !px-2 !py-1 !text-xs !text-accent-strong"
                type="button"
                @click="openReminderEditor"
              >
                <AppIcon name="plus" :size="12" />
                {{
                  reminder && reminder.status === REMINDER_CANCELLED
                    ? "重新设置"
                    : "设置提醒"
                }}
              </button>
            </div>
          </template>
        </div>
      </section>

      <!-- 基础说明 -->
      <section>
        <h3 class="section-title mb-2">基础说明</h3>
        <p
          v-if="task.description"
          class="whitespace-pre-wrap break-words rounded-lg bg-slate-50 px-3 py-2.5 text-sm leading-6 text-slate-600"
        >
          {{ task.description }}
        </p>
        <p v-else class="text-xs text-slate-400">暂无说明</p>
      </section>

      <TaskSteps />

      <TaskNotes />

      <!-- 任务关系 -->
      <section>
        <h3 class="section-title mb-2">
          任务关系
          <span
            v-if="relations.length"
            class="ml-1 font-medium normal-case tracking-normal text-slate-400"
          >
            {{ relations.length }}
          </span>
        </h3>
        <div v-if="relations.length" class="space-y-1.5">
          <div
            v-for="r in relations"
            :key="r.id"
            class="rounded-lg border border-slate-200 bg-surface-raised px-3 py-2 text-xs"
          >
            <div class="flex items-start justify-between gap-2">
              <button
                type="button"
                class="min-w-0 flex-1 text-left leading-5"
                :class="
                  r.relatedDeletedAt
                    ? 'cursor-default'
                    : 'hover:text-accent-strong'
                "
                :disabled="!!r.relatedDeletedAt"
                :title="r.relatedDeletedAt ? '关联任务已删除' : '点击查看关联任务'"
                @click="openRelated(r)"
              >
                <span
                  class="tag mr-1.5"
                  :class="
                    r.relationType === 'SUPERSEDES'
                      ? 'bg-slate-200 text-slate-600'
                      : 'bg-violet-50 text-violet-600'
                  "
                >
                  {{ r.relationType === "SUPERSEDES" ? "替代" : "衍生" }}
                </span>
                <span class="text-slate-400">{{ relationPhrase(r) }}</span>
                <span class="font-medium text-slate-700">
                  「{{ r.relatedTitle }}」
                </span>
              </button>
              <span
                class="tag shrink-0"
                :class="statusTagClass(r.relatedStatus)"
              >
                {{ statusLabel(r.relatedStatus) }}
              </span>
            </div>
            <p
              v-if="r.note"
              class="mt-1 break-words text-[11px] leading-4 text-slate-500"
            >
              备注：{{ r.note }}
            </p>
            <p
              v-if="r.relatedStatusReason"
              class="mt-1 break-words text-[11px] leading-4 text-slate-500"
            >
              关联任务状态原因：{{ r.relatedStatusReason }}
            </p>
            <div class="mt-1 flex flex-wrap gap-x-3 gap-y-0.5 text-[10px] text-slate-400">
              <span>关联任务创建于 {{ formatShortDateTime(r.relatedCreatedAt) }}</span>
              <span>关系建立于 {{ formatShortDateTime(r.createdAt) }}</span>
              <span v-if="r.relatedDeletedAt" class="text-rose-500">
                关联任务已删除
              </span>
            </div>
          </div>
        </div>
        <p v-else class="text-xs text-slate-400">暂无衍生或替代关系</p>
      </section>

      <!-- 事件历史 -->
      <section class="pb-4">
        <button
          class="flex w-full items-center justify-between text-left"
          type="button"
          @click="eventsOpen = !eventsOpen"
        >
          <h3 class="section-title">
            事件历史
            <span class="ml-1 font-medium normal-case tracking-normal text-slate-400">
              {{ detail.events.length }}
            </span>
          </h3>
          <AppIcon
            :name="eventsOpen ? 'chevron-up' : 'chevron-down'"
            :size="15"
            class="text-slate-400"
          />
        </button>
        <div v-if="eventsOpen" class="mt-2 space-y-1.5">
          <div
            v-for="ev in eventsDesc"
            :key="ev.id"
            class="rounded-lg bg-slate-50/80 px-2.5 py-1.5"
          >
            <div class="flex items-start justify-between gap-2">
              <p class="text-xs leading-5 text-slate-500">
                <span class="font-medium text-slate-600">{{ eventLabel(ev.eventType) }}</span>
                <span v-if="eventDetail(ev)" class="text-slate-400">
                  · {{ eventDetail(ev) }}
                </span>
              </p>
              <span class="shrink-0 text-[10px] leading-5 text-slate-400">
                {{ formatShortDateTime(ev.createdAt) }}
              </span>
            </div>
          </div>
        </div>
      </section>
    </div>

    <ConfirmDialog
      :open="showDelete"
      title="删除待办"
      :message="`确定删除「${task.title}」吗？\n删除后该待办将从列表与搜索中移除，数据库保留历史记录（软删除）。`"
      confirm-text="删除"
      danger
      :busy="deleting"
      @confirm="confirmDelete"
      @cancel="showDelete = false"
    />

    <ConfirmDialog
      :open="showRestore"
      title="恢复为待办"
      :message="restoreMessage"
      confirm-text="确认恢复"
      :busy="restoring"
      @confirm="confirmRestore"
      @cancel="showRestore = false"
    />

    <TaskRelationDialog
      :open="relationMode !== null"
      :mode="relationMode ?? 'derived'"
      :source="task"
      :unfinished-step-count="unfinishedStepCount"
      @close="relationMode = null"
    />
  </div>
</template>
