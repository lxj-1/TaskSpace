<script setup lang="ts">
import { computed } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { settingsStore } from "@/stores/settings";
import type { TaskSummary } from "@/types/task";
import { shortDate, todayKey } from "@/utils/calendar";
import { dueLabel, formatShortDateTime } from "@/utils/format";
import { statusLabel, statusTagClass } from "@/utils/status";

const props = withDefaults(
  defineProps<{
    task: TaskSummary;
    variant?: "pending" | "history" | "terminated";
    selected?: boolean;
  }>(),
  { variant: "pending", selected: false },
);

const emit = defineEmits<{
  (e: "select"): void;
  (e: "toggle"): void;
}>();

const completed = computed(() => props.task.status === 1);
const terminated = computed(() => props.variant === "terminated");
const isPending = computed(() => props.variant === "pending");
const displayMode = computed(() => settingsStore.displayMode.value);
/** 待办列表按设置切换紧凑 / 两级 / 详细；历史与已终止保持完整信息 */
const pendingCompact = computed(() => isPending.value && displayMode.value === "compact");
const pendingTwoLevel = computed(() => isPending.value && displayMode.value === "two_level");
const pendingDetailed = computed(() => isPending.value && displayMode.value === "detailed");
const showCurrentAction = computed(
  () =>
    !completed.value &&
    !!props.task.currentAction &&
    ((pendingTwoLevel.value) || (pendingDetailed.value)),
);

const dueInfo = computed(() => {
  if (props.task.dueAt == null) return null;
  return dueLabel(props.task.dueAt);
});

const schedulePast = computed(
  () =>
    !completed.value &&
    props.task.status === 0 &&
    !!props.task.scheduledDate &&
    props.task.scheduledDate < todayKey(),
);
</script>

<template>
  <div
    class="group flex cursor-pointer items-start gap-3 rounded-xl border transition"
    :class="[
      pendingCompact ? 'px-3.5 py-2' : 'px-3.5 py-3',
      selected
        ? 'border-accent/40 bg-accent-soft/70 shadow-sm'
        : 'border-transparent bg-surface-raised ring-1 ring-slate-200/60 hover:border-slate-200 hover:shadow-sm',
    ]"
    @click="emit('select')"
  >
    <button
      type="button"
      class="mt-0.5 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-full border transition"
      :class="
        terminated
          ? 'border-slate-300 bg-surface-raised text-slate-400 hover:border-accent hover:bg-accent-soft hover:text-accent'
          : completed
            ? 'border-emerald-500 bg-emerald-500 text-surface-raised'
            : 'border-slate-300 bg-surface-raised text-transparent hover:border-accent hover:bg-accent-soft hover:text-accent'
      "
      :title="
        terminated
          ? '恢复为待办'
          : completed
            ? '重新打开待办'
            : '标记为已完成'
      "
      @click.stop="emit('toggle')"
    >
      <AppIcon
        :name="terminated ? 'rotate' : 'check'"
        :size="terminated ? 10 : 11"
        :stroke-width="2.8"
      />
    </button>

    <div class="min-w-0 flex-1">
      <div class="flex items-start gap-1.5">
        <span
          v-if="task.priority === 1"
          class="mt-[3px] shrink-0 text-rose-500"
          title="重要"
        >
          <AppIcon name="flag" :size="13" />
        </span>
        <p
          class="line-clamp-2 flex-1 text-sm font-medium leading-5"
          :class="
            completed ? 'text-slate-500' : terminated ? 'text-slate-700' : 'text-slate-800'
          "
        >
          {{ task.title }}
        </p>
        <span
          v-if="terminated"
          class="tag shrink-0"
          :class="statusTagClass(task.status)"
        >
          {{ statusLabel(task.status) }}
        </span>
      </div>

      <p
        v-if="showCurrentAction"
        class="mt-0.5 line-clamp-1 break-words text-xs leading-5 text-slate-500"
        :title="task.currentAction"
      >
        <span class="text-slate-400">当前行动：</span>{{ task.currentAction }}
      </p>

      <p
        v-if="pendingDetailed && task.description"
        class="mt-0.5 line-clamp-1 text-xs text-slate-400"
      >
        {{ task.description }}
      </p>
      <p
        v-if="variant === 'terminated' && task.currentAction"
        class="mt-0.5 line-clamp-2 break-words text-xs leading-5 text-slate-500"
      >
        <span class="text-slate-400">当前行动：</span>{{ task.currentAction }}
      </p>
      <p
        v-if="variant === 'terminated' && task.description"
        class="mt-0.5 line-clamp-1 text-xs text-slate-400"
      >
        {{ task.description }}
      </p>

      <p
        v-if="variant === 'history' && task.completionNote"
        class="mt-1 line-clamp-2 whitespace-pre-line text-xs leading-5 text-slate-500"
      >
        <span class="text-slate-400">完成说明：</span>{{ task.completionNote }}
      </p>

      <p
        v-if="terminated && task.statusReason"
        class="mt-1 line-clamp-2 break-words text-xs leading-5 text-slate-500"
      >
        <span class="text-slate-400">原因：</span>{{ task.statusReason }}
      </p>

      <div
        v-if="pendingDetailed || !isPending"
        class="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-[11px]"
      >
        <template v-if="variant === 'pending'">
          <span
            v-if="task.scheduledDate"
            class="tag"
            :class="
              schedulePast
                ? 'bg-amber-50 text-amber-700'
                : 'bg-accent-soft text-accent-strong'
            "
          >
            <AppIcon name="calendar" :size="11" />
            {{ schedulePast ? "计划已过期 " : "计划 " }}{{ shortDate(task.scheduledDate) }}
          </span>
          <span
            v-if="dueInfo"
            class="tag"
            :class="
              dueInfo.overdue
                ? 'bg-rose-50 text-rose-600'
                : 'bg-slate-100 text-slate-500'
            "
          >
            <AppIcon name="calendar" :size="11" />
            {{ dueInfo.text }}
          </span>
          <span
            v-if="task.reminderAt != null"
            class="tag bg-accent-soft text-accent-strong"
            :title="'提醒时间 ' + formatShortDateTime(task.reminderAt)"
          >
            <AppIcon name="clock" :size="11" />
            提醒 {{ formatShortDateTime(task.reminderAt) }}
          </span>
        </template>

        <template v-else-if="terminated">
          <span
            v-if="task.statusChangedAt != null"
            class="tag bg-slate-100 text-slate-500"
          >
            <AppIcon name="clock" :size="11" />
            {{ statusLabel(task.status) }}于 {{ formatShortDateTime(task.statusChangedAt) }}
          </span>
          <span
            v-if="task.scheduledDate"
            class="tag bg-slate-100 text-slate-500"
          >
            <AppIcon name="calendar" :size="11" />
            原计划 {{ shortDate(task.scheduledDate) }}
          </span>
          <span v-if="task.dueAt != null" class="tag bg-slate-100 text-slate-500">
            <AppIcon name="calendar" :size="11" />
            原截止 {{ formatShortDateTime(task.dueAt) }}
          </span>
        </template>

        <span
          v-else-if="completed && task.completedAt != null"
          class="tag bg-emerald-50 text-emerald-600"
        >
          <AppIcon name="check-circle" :size="11" />
          完成于 {{ formatShortDateTime(task.completedAt) }}
        </span>

        <span v-if="task.stepTotal > 0" class="tag bg-slate-100 text-slate-500">
          <AppIcon name="layers" :size="11" />
          步骤 {{ task.stepCompleted }}/{{ task.stepTotal }}
        </span>
        <span v-if="task.noteCount > 0" class="tag bg-slate-100 text-slate-500">
          <AppIcon name="note" :size="11" />
          {{ task.noteCount }} 条记录
        </span>
      </div>
    </div>
  </div>
</template>
