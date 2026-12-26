<script setup lang="ts">
import { computed, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import ConfirmDialog from "@/components/common/ConfirmDialog.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { calendarStore } from "@/stores/calendar";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { CalendarTaskItem } from "@/types/calendar";
import { STATUS_COMPLETED } from "@/types/task";
import type { TaskSummary } from "@/types/task";
import { isValidDateKey, shortDate, todayKey } from "@/utils/calendar";
import { dueLabel } from "@/utils/format";
import CalendarStats from "./CalendarStats.vue";
import CalendarTaskItemComponent from "./CalendarTaskItem.vue";
import CalendarTaskPicker from "./CalendarTaskPicker.vue";

const state = calendarStore.state;
const selectedDate = computed(() => state.selectedDate);
const isToday = computed(() => selectedDate.value === todayKey());
const day = computed(() => calendarStore.dayForDate(selectedDate.value));

const visibleTasks = computed(() =>
  day.value ? calendarStore.visibleTasksForDay(day.value) : [],
);

/** 已完成：按实际完成时间归属当天 */
const completedItems = computed(() =>
  visibleTasks.value.filter((item) => item.task.status === STATUS_COMPLETED),
);

/** 今日计划：计划日期为当天且尚未完成 */
const plannedItems = computed(() =>
  visibleTasks.value.filter(
    (item) => item.task.status !== STATUS_COMPLETED && item.isScheduled,
  ),
);

/** 今日截止：截止时间落在当天且尚未完成；计划也在当天的已合并在“今日计划”中 */
const dueItems = computed(() =>
  visibleTasks.value.filter(
    (item) =>
      item.task.status !== STATUS_COMPLETED &&
      !item.isScheduled &&
      item.isDueOnDate,
  ),
);

const filtersActive = computed(() => {
  const f = state.filters;
  return (
    !f.showScheduled ||
    !f.showDue ||
    !f.showCompleted ||
    f.status !== "all" ||
    f.priority !== "all"
  );
});

// ---- 过去未完成计划 ----

/** 用户选择“保留”的任务（仅本次视图会话不再提示，不修改数据） */
const hiddenPastIds = ref<string[]>([]);

/**
 * 真正的“过去未完成计划”：计划日期早于今天且尚未完成。
 * 后端返回的是早于当前查询范围起始日的任务；当用户查看未来日期时，
 * 需要再过滤掉今天及之后才计划的任务，避免把未来计划误报为过去计划。
 */
const pastItems = computed(() =>
  state.pastUnfinished.filter((item) => {
    const scheduled = item.task.scheduledDate;
    if (!scheduled) return false;
    if (scheduled >= todayKey()) return false;
    return !hiddenPastIds.value.includes(item.task.id);
  }),
);

const editingPastId = ref<string | null>(null);
const pastDateInput = ref("");
const pastError = ref("");

const bulkConfirmOpen = ref(false);
const bulkBusy = ref(false);

watch([selectedDate, () => workspaceStore.state.activeId], () => {
  hiddenPastIds.value = [];
  editingPastId.value = null;
  pastDateInput.value = "";
  pastError.value = "";
  bulkConfirmOpen.value = false;
});

const bulkMessage = computed(() => {
  const items = pastItems.value;
  const preview = items
    .slice(0, 8)
    .map((item) => `· ${item.task.title}`)
    .join("\n");
  const more =
    items.length > 8 ? `\n… 以及另外 ${items.length - 8} 项` : "";
  return `将把以下 ${items.length} 项待办的计划日期全部改为 ${selectedDate.value}：\n${preview}${more}\n\n不会修改截止时间，也不会创建新任务。继续吗？`;
});

function postponeToSelected(item: CalendarTaskItem): void {
  void taskStore.setScheduledDate(item.task.id, selectedDate.value);
}

function startPastReschedule(item: CalendarTaskItem): void {
  editingPastId.value = item.task.id;
  pastDateInput.value = item.task.scheduledDate ?? selectedDate.value;
  pastError.value = "";
}

async function savePastReschedule(item: CalendarTaskItem): Promise<void> {
  if (!isValidDateKey(pastDateInput.value)) {
    pastError.value = "请选择有效的日期";
    return;
  }
  pastError.value = "";
  const ok = await taskStore.setScheduledDate(
    item.task.id,
    pastDateInput.value,
  );
  if (ok) {
    editingPastId.value = null;
    pastDateInput.value = "";
  }
}

function cancelPastSchedule(item: CalendarTaskItem): void {
  void taskStore.setScheduledDate(item.task.id, null);
}

function keepPast(item: CalendarTaskItem): void {
  if (!hiddenPastIds.value.includes(item.task.id)) {
    hiddenPastIds.value = [...hiddenPastIds.value, item.task.id];
  }
}

async function confirmBulkPostpone(): Promise<void> {
  if (bulkBusy.value) return;
  const ids = pastItems.value.map((item) => item.task.id);
  if (!ids.length) {
    bulkConfirmOpen.value = false;
    return;
  }
  bulkBusy.value = true;
  const ok = await taskStore.scheduleTasks(ids, selectedDate.value);
  bulkBusy.value = false;
  if (ok) bulkConfirmOpen.value = false;
}

// ---- 任务操作 ----

const pickerOpen = ref(false);

function openPicker(): void {
  pickerOpen.value = true;
}

function newTaskForDay(): void {
  uiStore.openTaskCreate(selectedDate.value);
}

function selectTask(taskId: string): void {
  void taskStore.selectTask(taskId);
}

function toggleTask(task: TaskSummary): void {
  void taskStore.toggleComplete(task);
}
</script>

<template>
  <div class="scroll-area min-h-0 flex-1 overflow-y-auto px-6 pb-10">
    <div class="space-y-4">
      <!-- 过去未完成计划提示 -->
      <section
        v-if="pastItems.length"
        class="rounded-xl border border-amber-200 bg-amber-50/70 px-4 py-3"
      >
        <div class="flex flex-wrap items-start justify-between gap-2">
          <div class="flex min-w-0 items-start gap-2">
            <AppIcon
              name="alert"
              :size="17"
              class="mt-0.5 shrink-0 text-amber-600"
            />
            <div class="min-w-0">
              <p class="text-sm font-semibold text-amber-800">
                有 {{ pastItems.length }} 项过去计划尚未完成
              </p>
              <p class="mt-0.5 text-[11px] leading-4 text-amber-700">
                不会自动完成或改期；可逐项顺延到
                {{ shortDate(selectedDate) }}、改期、取消计划，或保留原计划日期。
              </p>
            </div>
          </div>
          <button
            class="inline-flex shrink-0 items-center gap-1.5 rounded-lg bg-surface-raised px-2.5 py-1 text-xs font-medium text-amber-700 ring-1 ring-inset ring-amber-200 transition hover:bg-amber-100 focus:outline-none focus-visible:ring-2 focus-visible:ring-accent/60"
            type="button"
            @click="bulkConfirmOpen = true"
          >
            <AppIcon name="rotate" :size="13" />
            全部顺延到当天
          </button>
        </div>

        <ul class="mt-2.5 space-y-1">
          <li
            v-for="item in pastItems"
            :key="item.task.id"
            class="flex flex-wrap items-center gap-2 rounded-lg bg-surface-raised/90 px-2.5 py-2 ring-1 ring-amber-200/60"
          >
            <button
              type="button"
              class="flex min-w-0 flex-1 items-center gap-1.5 text-left"
              title="打开任务详情"
              @click="selectTask(item.task.id)"
            >
              <AppIcon
                v-if="item.task.priority === 1"
                name="flag"
                :size="12"
                class="shrink-0 text-rose-500"
              />
              <span class="truncate text-xs font-medium text-slate-800">
                {{ item.task.title }}
              </span>
              <span class="tag shrink-0 bg-amber-50 text-amber-700">
                原计划 {{ shortDate(item.task.scheduledDate ?? "") }}
              </span>
              <span
                v-if="item.task.dueAt != null"
                class="tag shrink-0"
                :class="
                  item.isOverdue
                    ? 'bg-rose-50 text-rose-600'
                    : 'bg-slate-100 text-slate-500'
                "
              >
                {{ dueLabel(item.task.dueAt).text }}
              </span>
            </button>

            <div
              v-if="editingPastId === item.task.id"
              class="flex min-w-0 flex-wrap items-center gap-1.5"
            >
              <input
                v-model="pastDateInput"
                class="input !w-36 !py-1 !text-xs"
                type="date"
                aria-label="新的计划日期"
                @keydown.enter.prevent="savePastReschedule(item)"
              />
              <button
                class="btn-primary !px-2.5 !py-1 !text-xs"
                type="button"
                @click="savePastReschedule(item)"
              >
                保存
              </button>
              <button
                class="btn-secondary !px-2.5 !py-1 !text-xs"
                type="button"
                @click="editingPastId = null"
              >
                取消
              </button>
              <span v-if="pastError" class="text-[11px] font-medium text-rose-600">
                {{ pastError }}
              </span>
            </div>
            <div v-else class="flex shrink-0 flex-wrap items-center gap-0.5">
              <button
                class="btn-ghost !px-2 !py-1 !text-[11px] !text-accent-strong"
                type="button"
                title="将计划日期改为当前日视图日期"
                @click="postponeToSelected(item)"
              >
                顺延到 {{ shortDate(selectedDate) }}
              </button>
              <button
                class="btn-ghost !px-2 !py-1 !text-[11px]"
                type="button"
                @click="startPastReschedule(item)"
              >
                改期
              </button>
              <button
                class="btn-ghost !px-2 !py-1 !text-[11px]"
                type="button"
                @click="cancelPastSchedule(item)"
              >
                取消计划
              </button>
              <button
                class="btn-ghost !px-2 !py-1 !text-[11px]"
                type="button"
                title="保留原计划日期，本次不再提示"
                @click="keepPast(item)"
              >
                保留
              </button>
            </div>
          </li>
        </ul>
      </section>

      <!-- 首次加载骨架 -->
      <template v-if="state.loading && !state.loaded">
        <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
          <div
            v-for="i in 4"
            :key="i"
            class="h-[66px] animate-pulse rounded-xl bg-surface-raised ring-1 ring-slate-200/60"
          />
        </div>
        <div
          class="h-40 animate-pulse rounded-xl bg-surface-raised ring-1 ring-slate-200/60"
        />
      </template>

      <template v-else>
        <!-- 当日统计 -->
        <CalendarStats :day="day" :is-today="isToday" />

        <!-- 操作入口 -->
        <div class="flex flex-wrap items-center gap-2">
          <button
            class="btn-primary"
            type="button"
            :title="`新建待办并将计划日期设为 ${selectedDate}`"
            @click="newTaskForDay"
          >
            <AppIcon name="plus" :size="15" />
            新建并安排当天
          </button>
          <button class="btn-secondary" type="button" @click="openPicker">
            <AppIcon name="search" :size="15" />
            从已有待办中添加
          </button>
          <span class="ml-auto text-[11px] text-slate-400">
            同一天同一任务只显示一次；已完成任务按实际完成日期归属。
          </span>
        </div>

        <!-- 空状态 / 分组列表 -->
        <div v-if="visibleTasks.length === 0" class="card">
          <EmptyState
            icon="calendar"
            :title="
              filtersActive ? '当前筛选条件下没有任务' : '当天没有任务安排'
            "
            :description="
              filtersActive
                ? '放宽筛选条件，或重置筛选查看当天的全部计划、截止与完成记录。'
                : '可以从已有待办中选择任务安排到这一天，或新建一个待办并自动填入当天计划日期。'
            "
          >
            <button
              v-if="filtersActive"
              class="btn-secondary"
              type="button"
              @click="calendarStore.resetFilters()"
            >
              重置筛选
            </button>
          </EmptyState>
        </div>

        <template v-else>
          <!-- 已完成 -->
          <section v-if="completedItems.length" class="card overflow-hidden">
            <header
              class="flex flex-wrap items-center gap-2 border-b border-slate-100 px-4 py-2.5"
            >
              <span class="h-2 w-2 rounded-full bg-emerald-500" />
              <h2 class="text-sm font-semibold text-slate-800">已完成</h2>
              <span class="tag bg-emerald-50 text-emerald-600">
                {{ completedItems.length }}
              </span>
              <span class="ml-auto text-[11px] text-slate-400">
                按实际完成时间归属当天
              </span>
            </header>
            <div class="divide-y divide-slate-100 px-2 py-1">
              <CalendarTaskItemComponent
                v-for="item in completedItems"
                :key="item.task.id"
                :item="item"
                :board-date="selectedDate"
                variant="day"
                @select="selectTask(item.task.id)"
                @toggle="toggleTask(item.task)"
              />
            </div>
          </section>

          <!-- 今日计划 -->
          <section v-if="plannedItems.length" class="card overflow-hidden">
            <header
              class="flex flex-wrap items-center gap-2 border-b border-slate-100 px-4 py-2.5"
            >
              <span class="h-2 w-2 rounded-full bg-accent" />
              <h2 class="text-sm font-semibold text-slate-800">今日计划</h2>
              <span class="tag bg-accent-soft text-accent-strong">
                {{ plannedItems.length }}
              </span>
              <span class="ml-auto text-[11px] text-slate-400">
                计划完成日期落在当天、尚未完成
              </span>
            </header>
            <div class="divide-y divide-slate-100 px-2 py-1">
              <CalendarTaskItemComponent
                v-for="item in plannedItems"
                :key="item.task.id"
                :item="item"
                :board-date="selectedDate"
                variant="day"
                @select="selectTask(item.task.id)"
                @toggle="toggleTask(item.task)"
              />
            </div>
          </section>

          <!-- 今日截止 -->
          <section v-if="dueItems.length" class="card overflow-hidden">
            <header
              class="flex flex-wrap items-center gap-2 border-b border-slate-100 px-4 py-2.5"
            >
              <span class="h-2 w-2 rounded-full bg-amber-500" />
              <h2 class="text-sm font-semibold text-slate-800">今日截止</h2>
              <span class="tag bg-amber-50 text-amber-700">
                {{ dueItems.length }}
              </span>
              <span class="ml-auto text-[11px] text-slate-400">
                截止时间按本地时区落在当天、尚未完成
              </span>
            </header>
            <div class="divide-y divide-slate-100 px-2 py-1">
              <CalendarTaskItemComponent
                v-for="item in dueItems"
                :key="item.task.id"
                :item="item"
                :board-date="selectedDate"
                variant="day"
                @select="selectTask(item.task.id)"
                @toggle="toggleTask(item.task)"
              />
            </div>
          </section>
        </template>
      </template>
    </div>

    <CalendarTaskPicker
      :open="pickerOpen"
      :target-date="selectedDate"
      @close="pickerOpen = false"
    />

    <ConfirmDialog
      :open="bulkConfirmOpen"
      title="确认批量顺延"
      :message="bulkMessage"
      confirm-text="确认顺延"
      :busy="bulkBusy"
      @confirm="confirmBulkPostpone"
      @cancel="bulkConfirmOpen = false"
    />
  </div>
</template>
