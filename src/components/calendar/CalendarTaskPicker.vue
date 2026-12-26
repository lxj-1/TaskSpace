<script setup lang="ts">
import { computed, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import Modal from "@/components/common/Modal.vue";
import { taskStore } from "@/stores/task";
import type { CalendarTaskPickerFilter } from "@/types/calendar";
import { shortDate, weekdayLabel } from "@/utils/calendar";
import { dueLabel } from "@/utils/format";

const props = defineProps<{
  open: boolean;
  targetDate: string;
}>();

const emit = defineEmits<{ (e: "close"): void }>();

const search = ref("");
const filter = ref<CalendarTaskPickerFilter>("all");
const selectedIds = ref<string[]>([]);
const busy = ref(false);

watch(
  () => props.open,
  (open) => {
    if (!open) return;
    search.value = "";
    filter.value = "all";
    selectedIds.value = [];
    busy.value = false;
  },
  { immediate: true },
);

const pending = computed(() => taskStore.state.pending);

const filtered = computed(() => {
  const keyword = search.value.trim().toLowerCase();
  return pending.value.filter((task) => {
    if (keyword && !task.title.toLowerCase().includes(keyword)) return false;
    if (filter.value === "unscheduled" && task.scheduledDate) return false;
    if (filter.value === "scheduled" && !task.scheduledDate) return false;
    if (filter.value === "with_due" && task.dueAt == null) return false;
    if (filter.value === "without_due" && task.dueAt != null) return false;
    return true;
  });
});

const selectedSet = computed(() => new Set(selectedIds.value));

const selectedTasks = computed(() =>
  pending.value.filter((task) => selectedSet.value.has(task.id)),
);

/** 已选任务中，原计划日期与目标日期不同的任务（确认后会修改原计划日期） */
const movingTasks = computed(() =>
  selectedTasks.value.filter(
    (task) => task.scheduledDate && task.scheduledDate !== props.targetDate,
  ),
);

/** 已选任务中，计划日期已经是目标日期的任务（幂等，不会产生重复记录） */
const sameDateTasks = computed(() =>
  selectedTasks.value.filter((task) => task.scheduledDate === props.targetDate),
);

const allVisibleSelected = computed(
  () =>
    filtered.value.length > 0 &&
    filtered.value.every((task) => selectedSet.value.has(task.id)),
);

function toggle(id: string): void {
  const index = selectedIds.value.indexOf(id);
  if (index >= 0) selectedIds.value.splice(index, 1);
  else selectedIds.value.push(id);
}

function selectAllVisible(): void {
  const next = new Set(selectedIds.value);
  for (const task of filtered.value) next.add(task.id);
  selectedIds.value = [...next];
}

function clearSelection(): void {
  selectedIds.value = [];
}

function dueClass(dueAt: number): string {
  return dueLabel(dueAt).overdue
    ? "bg-rose-50 text-rose-600"
    : "bg-slate-100 text-slate-500";
}

async function confirm(): Promise<void> {
  if (!selectedIds.value.length || busy.value) return;
  busy.value = true;
  const ok = await taskStore.scheduleTasks(
    [...selectedIds.value],
    props.targetDate,
  );
  busy.value = false;
  if (ok) emit("close");
}
</script>

<template>
  <Modal
    :open="open"
    :title="`从已有待办中添加 · ${shortDate(targetDate)}`"
    width="600px"
    :close-on-backdrop="!busy"
    @close="!busy && emit('close')"
  >
    <div class="space-y-3">
      <div class="flex flex-wrap items-center gap-2">
        <div class="relative min-w-[180px] flex-1">
          <span
            class="pointer-events-none absolute inset-y-0 left-2.5 flex items-center text-slate-400"
          >
            <AppIcon name="search" :size="15" />
          </span>
          <input
            v-model="search"
            class="input !pl-8"
            type="text"
            placeholder="搜索待办标题…"
            aria-label="搜索待办标题"
          />
        </div>
        <select
          v-model="filter"
          class="input !w-auto !py-1.5 text-xs"
          aria-label="筛选待办"
        >
          <option value="all">全部待办</option>
          <option value="unscheduled">未安排日期</option>
          <option value="scheduled">已有计划日期</option>
          <option value="with_due">有截止日期</option>
          <option value="without_due">无截止日期</option>
        </select>
      </div>

      <p class="text-[11px] leading-4 text-slate-400">
        仅列出当前工作空间未完成的待办。确认后将把计划日期设为
        {{ targetDate }}（{{ weekdayLabel(targetDate) }}）；每个任务只有一个计划日期，不会创建副本。
      </p>

      <div
        v-if="selectedIds.length"
        class="rounded-lg border px-3 py-2 text-[11px] leading-5"
        :class="
          movingTasks.length
            ? 'border-amber-200 bg-amber-50/70 text-amber-800'
            : 'border-accent/20 bg-accent-soft/60 text-accent-strong'
        "
      >
        <p v-if="movingTasks.length">
          已选 {{ selectedIds.length }} 项，其中
          <span class="font-semibold">{{ movingTasks.length }}</span>
          项原计划在其他日期，确认后计划日期将改为 {{ targetDate }}（不会创建新任务，也不修改截止时间）。
        </p>
        <p v-else-if="sameDateTasks.length === selectedIds.length">
          已选 {{ selectedIds.length }} 项，均已在 {{ targetDate }}
          计划中，确认不会重复创建记录。
        </p>
        <p v-else>
          已选 {{ selectedIds.length }} 项，确认后将安排到 {{ targetDate }}。
        </p>
      </div>

      <div v-if="pending.length === 0" class="py-2">
        <EmptyState
          icon="inbox"
          title="没有可添加的待办"
          description="当前工作空间没有未完成的待办；可以先新建待办，或重新打开已完成的待办。"
        />
      </div>
      <div v-else-if="filtered.length === 0" class="py-2">
        <EmptyState
          icon="search"
          title="没有匹配的待办"
          description="尝试更换搜索关键词或筛选条件。"
        />
      </div>
      <div
        v-else
        class="scroll-area max-h-[42vh] space-y-1 overflow-y-auto pr-1"
      >
        <label
          v-for="task in filtered"
          :key="task.id"
          class="flex cursor-pointer items-start gap-2.5 rounded-lg border px-2.5 py-2 transition"
          :class="
            selectedSet.has(task.id)
              ? 'border-accent/40 bg-accent-soft/40'
              : 'border-transparent hover:bg-slate-50'
          "
        >
          <input
            class="peer sr-only"
            type="checkbox"
            :checked="selectedSet.has(task.id)"
            @change="toggle(task.id)"
          />
          <span
            class="mt-0.5 flex h-4 w-4 shrink-0 items-center justify-center rounded border transition peer-focus-visible:ring-2 peer-focus-visible:ring-accent/60"
            :class="
              selectedSet.has(task.id)
                ? 'border-accent bg-accent text-accent-fg'
                : 'border-slate-300 bg-surface-raised text-transparent'
            "
          >
            <AppIcon name="check" :size="11" :stroke-width="2.8" />
          </span>
          <span class="min-w-0 flex-1">
            <span class="flex items-start gap-1.5">
              <AppIcon
                v-if="task.priority === 1"
                name="flag"
                :size="12"
                class="mt-[3px] shrink-0 text-rose-500"
              />
              <span
                class="line-clamp-2 flex-1 text-sm font-medium leading-5"
                :class="
                  task.priority === 1 ? 'text-slate-800' : 'text-slate-700'
                "
              >
                {{ task.title }}
              </span>
            </span>
            <span
              class="mt-1 flex flex-wrap items-center gap-1.5 text-[11px]"
            >
              <span
                v-if="task.scheduledDate === targetDate"
                class="tag bg-accent-soft text-accent-strong"
              >
                <AppIcon name="calendar" :size="11" />
                已在当天
              </span>
              <span
                v-else-if="task.scheduledDate"
                class="tag bg-amber-50 text-amber-700"
              >
                <AppIcon name="calendar" :size="11" />
                原计划 {{ shortDate(task.scheduledDate) }} → 将改为
                {{ shortDate(targetDate) }}
              </span>
              <span v-else class="tag bg-slate-100 text-slate-500">
                <AppIcon name="calendar" :size="11" />
                未安排日期
              </span>
              <span
                v-if="task.dueAt != null"
                class="tag"
                :class="dueClass(task.dueAt)"
              >
                <AppIcon name="clock" :size="11" />
                {{ dueLabel(task.dueAt).text }}
              </span>
              <span
                v-if="task.stepTotal > 0"
                class="tag bg-slate-100 text-slate-500"
              >
                <AppIcon name="layers" :size="11" />
                步骤 {{ task.stepCompleted }}/{{ task.stepTotal }}
              </span>
            </span>
          </span>
        </label>
      </div>

      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex items-center gap-1">
          <button
            class="btn-ghost !px-2 !py-1 !text-[11px]"
            type="button"
            :disabled="!filtered.length || allVisibleSelected"
            @click="selectAllVisible"
          >
            全选当前 {{ filtered.length }} 项
          </button>
          <button
            v-if="selectedIds.length"
            class="btn-ghost !px-2 !py-1 !text-[11px]"
            type="button"
            @click="clearSelection"
          >
            清空选择
          </button>
        </div>
        <span class="text-[11px] text-slate-400">
          已选 {{ selectedIds.length }} 项
        </span>
      </div>
    </div>

    <template #footer>
      <button
        class="btn-secondary"
        type="button"
        :disabled="busy"
        @click="emit('close')"
      >
        取消
      </button>
      <button
        class="btn-primary"
        type="button"
        :disabled="!selectedIds.length || busy"
        @click="confirm"
      >
        {{ busy ? "安排中…" : `安排到 ${shortDate(targetDate)}` }}
      </button>
    </template>
  </Modal>
</template>
