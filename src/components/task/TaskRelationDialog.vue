<script setup lang="ts">
import { computed, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import Modal from "@/components/common/Modal.vue";
import { taskStore } from "@/stores/task";
import type { Task } from "@/types/task";
import { fromDateTimeLocal } from "@/utils/format";

const props = withDefaults(
  defineProps<{
    open: boolean;
    mode: "derived" | "superseding";
    source: Task | null;
    /** 原任务未完成步骤数量（用于衍生任务复制选项提示） */
    unfinishedStepCount?: number;
  }>(),
  { unfinishedStepCount: 0 },
);

const emit = defineEmits<{ (e: "close"): void }>();

const title = ref("");
const description = ref("");
const priority = ref(0);
const scheduledDate = ref("");
const dueInput = ref("");
const note = ref("");
const copySteps = ref(true);
const busy = ref(false);
const error = ref("");
const conflictMessage = ref("");
const needConfirm = ref(false);

const isDerived = computed(() => props.mode === "derived");
const dialogTitle = computed(() =>
  isDerived.value ? "创建衍生任务" : "创建替代任务",
);

function reset(): void {
  const src = props.source;
  title.value = src?.title ?? "";
  description.value = src?.description ?? "";
  priority.value = src?.priority ?? 0;
  scheduledDate.value = "";
  dueInput.value = "";
  note.value = "";
  copySteps.value = true;
  busy.value = false;
  error.value = "";
  conflictMessage.value = "";
  needConfirm.value = false;
}

watch(
  () => [props.open, props.mode, props.source?.id] as const,
  ([open]) => {
    if (open) reset();
  },
);

function close(): void {
  if (busy.value) return;
  emit("close");
}

async function submit(confirmed = false): Promise<void> {
  const src = props.source;
  if (!src || busy.value) return;
  const trimmedTitle = title.value.trim();
  if (!trimmedTitle) {
    error.value = "请输入新任务标题";
    return;
  }
  const dueAt = dueInput.value ? fromDateTimeLocal(dueInput.value) : null;
  if (dueInput.value && dueAt == null) {
    error.value = "截止时间格式无效";
    return;
  }
  if (scheduledDate.value && !/^\d{4}-\d{2}-\d{2}$/.test(scheduledDate.value)) {
    error.value = "计划日期格式无效";
    return;
  }
  error.value = "";
  busy.value = true;
  const payload = {
    sourceTaskId: src.id,
    title: trimmedTitle,
    description: description.value.trim(),
    priority: priority.value === 1 ? 1 : 0,
    dueAt,
    scheduledDate: scheduledDate.value || null,
    note: note.value.trim() || null,
    copyUnfinishedSteps: isDerived.value && copySteps.value,
    confirmExistingSupersede: confirmed,
  };
  const result = isDerived.value
    ? await taskStore.createDerivedTask(payload)
    : await taskStore.createSupersedingTask(payload);
  busy.value = false;
  if (result.detail) {
    emit("close");
    return;
  }
  if (!isDerived.value && result.code === "SUPERSEDE_EXISTS") {
    conflictMessage.value = result.message ?? "原任务已存在替代任务，是否仍要创建？";
    needConfirm.value = true;
    return;
  }
  error.value = result.message ?? "创建失败，请重试";
}
</script>

<template>
  <Modal
    :open="open"
    :title="dialogTitle"
    width="540px"
    :close-on-backdrop="!busy"
    @close="close"
  >
    <div class="space-y-3">
      <div
        class="rounded-lg border border-slate-200 bg-slate-50/70 px-3 py-2 text-xs leading-5 text-slate-500"
      >
        <template v-if="isDerived">
          基于原任务「{{ source?.title }}」创建一个新任务，原任务状态保持不变；新任务会记录“衍生自原任务”的关系。
        </template>
        <template v-else>
          创建一个新任务替代「{{ source?.title }}」：新任务创建后，原任务将自动标记为「已替代」并取消未触发提醒。此操作不可自动撤回。
        </template>
      </div>

      <div>
        <label class="label" for="relation-title">任务标题</label>
        <input
          id="relation-title"
          v-model="title"
          class="input"
          type="text"
          maxlength="200"
          placeholder="请输入新任务标题"
          @keydown.enter.prevent="submit()"
        />
      </div>

      <div>
        <label class="label" for="relation-desc">基础说明</label>
        <textarea
          id="relation-desc"
          v-model="description"
          class="input min-h-[64px] resize-y"
          rows="3"
          placeholder="补充说明（可选）"
        />
      </div>

      <div class="grid grid-cols-3 gap-3">
        <div>
          <label class="label" for="relation-priority">优先级</label>
          <select id="relation-priority" v-model.number="priority" class="input">
            <option :value="0">普通</option>
            <option :value="1">重要</option>
          </select>
        </div>
        <div>
          <label class="label" for="relation-schedule">计划日期</label>
          <input
            id="relation-schedule"
            v-model="scheduledDate"
            class="input"
            type="date"
          />
        </div>
        <div>
          <label class="label" for="relation-due">截止时间</label>
          <input
            id="relation-due"
            v-model="dueInput"
            class="input"
            type="datetime-local"
          />
        </div>
      </div>
      <p class="text-[11px] leading-4 text-slate-400">
        原任务的计划日期与截止时间不会自动带入，请按新任务重新确认。
      </p>

      <div>
        <label class="label" for="relation-note">
          {{ isDerived ? "关系备注" : "替代原因" }}
        </label>
        <input
          id="relation-note"
          v-model="note"
          class="input"
          type="text"
          maxlength="500"
          :placeholder="
            isDerived
              ? '例如：从原任务拆分出的验证工作（可选）'
              : '例如：方案调整，由新任务替代（可选，留空自动填写“已被「新标题」替代”）'
          "
        />
      </div>

      <label
        v-if="isDerived"
        class="flex items-center gap-2 text-xs text-slate-600"
      >
        <input
          v-model="copySteps"
          type="checkbox"
          class="h-3.5 w-3.5 rounded border-slate-300 text-accent focus:ring-accent/40"
        />
        复制原任务未完成的步骤
        <span class="text-slate-400">
          （共 {{ unfinishedStepCount }} 项，复制后均为未完成）
        </span>
      </label>

      <div
        v-if="needConfirm"
        class="rounded-lg border border-amber-200 bg-amber-50/80 px-3 py-2.5 text-xs leading-5 text-amber-800"
      >
        <p class="flex items-start gap-1.5">
          <AppIcon name="alert" :size="14" class="mt-0.5 shrink-0" />
          <span>{{ conflictMessage }}</span>
        </p>
        <button
          class="btn-secondary mt-2 !border-amber-300 !bg-surface-raised !py-1 !text-xs"
          type="button"
          :disabled="busy"
          @click="submit(true)"
        >
          仍然创建替代任务
        </button>
      </div>

      <p
        v-if="error"
        class="rounded-lg bg-rose-50 px-2.5 py-1.5 text-xs leading-5 text-rose-600"
      >
        {{ error }}
      </p>
    </div>

    <template #footer>
      <button
        class="btn-secondary"
        type="button"
        :disabled="busy"
        @click="close"
      >
        取消
      </button>
      <button
        class="btn-primary"
        type="button"
        :disabled="busy"
        @click="submit(false)"
      >
        {{ busy ? "创建中…" : isDerived ? "创建衍生任务" : "创建替代任务" }}
      </button>
    </template>
  </Modal>
</template>
