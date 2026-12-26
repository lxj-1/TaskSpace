<script setup lang="ts">
import { computed } from "vue";

import { calendarDrag } from "@/stores/calendarDrag";
import { calendarStore } from "@/stores/calendar";
import type { CalendarDaySummary } from "@/types/calendar";
import type { TaskSummary } from "@/types/task";
import { dateTitle, shortDate } from "@/utils/calendar";
import CalendarTaskItem from "./CalendarTaskItem.vue";

const props = defineProps<{
  date: string;
  day: CalendarDaySummary | null;
  inMonth: boolean;
  isToday: boolean;
  isSelected: boolean;
}>();

const emit = defineEmits<{
  (e: "open-day", date: string): void;
  (e: "select-task", taskId: string): void;
  (e: "toggle-task", task: TaskSummary): void;
}>();

/** 月视图日期格最多显示的任务条数，其余折叠为“还有 N 项” */
const MAX_ITEMS = 3;

const dayNumber = computed(() => Number(props.date.slice(8, 10)));

const visibleTasks = computed(() =>
  props.day ? calendarStore.visibleTasksForDay(props.day) : [],
);
const shownTasks = computed(() => visibleTasks.value.slice(0, MAX_ITEMS));
const restCount = computed(() =>
  Math.max(0, visibleTasks.value.length - MAX_ITEMS),
);

interface CountChip {
  key: string;
  count: number;
  dotCls: string;
  textCls: string;
  label: string;
}

const chips = computed<CountChip[]>(() => {
  const day = props.day;
  if (!day) return [];
  const list: CountChip[] = [];
  if (day.scheduledCount > 0) {
    list.push({
      key: "scheduled",
      count: day.scheduledCount,
      dotCls: "bg-accent",
      textCls: "text-accent-strong",
      label: "计划",
    });
  }
  if (day.dueCount > 0) {
    list.push({
      key: "due",
      count: day.dueCount,
      dotCls: "bg-amber-500",
      textCls: "text-amber-700",
      label: "截止",
    });
  }
  if (day.overdueCount > 0) {
    list.push({
      key: "overdue",
      count: day.overdueCount,
      dotCls: "bg-rose-500",
      textCls: "text-rose-600",
      label: "逾期",
    });
  }
  if (day.completedCount > 0) {
    list.push({
      key: "completed",
      count: day.completedCount,
      dotCls: "bg-emerald-500",
      textCls: "text-emerald-600",
      label: "已完成",
    });
  }
  return list;
});

function openDay(): void {
  emit("open-day", props.date);
}

// ---- 拖拽改期落点 ----

const isDropTarget = computed(
  () => calendarDrag.state.dropTargetDate === props.date,
);

const cellClass = computed(() => {
  if (isDropTarget.value) {
    return "bg-accent-soft/70 ring-2 ring-inset ring-accent";
  }
  if (props.isSelected) {
    return "bg-accent-soft/50 ring-1 ring-inset ring-accent/50";
  }
  return props.inMonth ? "bg-surface-raised" : "bg-slate-50/80";
});

function onDragOver(event: DragEvent): void {
  if (!calendarDrag.hasTask(event)) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
  calendarDrag.hover(props.date);
}

function onDrop(event: DragEvent): void {
  if (!calendarDrag.hasTask(event)) return;
  event.preventDefault();
  event.stopPropagation();
  void calendarDrag.drop(props.date);
}
</script>

<template>
  <div
    class="flex min-h-0 min-w-0 cursor-pointer flex-col overflow-hidden p-1.5 transition-colors"
    :class="cellClass"
    :title="`查看 ${dateTitle(date)}`"
    @click="openDay"
    @dragover="onDragOver"
    @drop="onDrop"
  >
    <div class="flex shrink-0 items-center justify-between gap-1">
      <button
        type="button"
        class="flex h-5 min-w-5 shrink-0 items-center justify-center rounded-full px-1 text-[11px] font-semibold transition"
        :class="
          isToday
            ? 'bg-accent text-accent-fg'
            : inMonth
              ? 'text-slate-700 hover:bg-slate-100'
              : 'text-slate-400 hover:bg-slate-100'
        "
        :title="isToday ? '今天（点击查看日视图）' : `查看 ${dateTitle(date)}`"
        @click.stop="openDay"
      >
        {{ dayNumber }}
      </button>

      <div
        v-if="chips.length"
        class="flex min-w-0 items-center gap-1 overflow-hidden text-[10px] leading-none"
      >
        <span
          v-for="chip in chips"
          :key="chip.key"
          class="inline-flex shrink-0 items-center gap-0.5"
          :class="chip.textCls"
          :title="`${chip.label} ${chip.count}`"
        >
          <span class="h-1.5 w-1.5 rounded-full" :class="chip.dotCls" />
          {{ chip.count }}
        </span>
      </div>
    </div>

    <div class="mt-1 min-h-0 flex-1 space-y-0.5 overflow-hidden">
      <CalendarTaskItem
        v-for="item in shownTasks"
        :key="item.task.id"
        :item="item"
        :board-date="date"
        variant="month"
        @select="emit('select-task', item.task.id)"
        @toggle="emit('toggle-task', item.task)"
      />
      <button
        v-if="restCount > 0"
        type="button"
        class="block w-full truncate rounded px-1 py-0.5 text-left text-[10px] font-medium text-slate-500 transition hover:bg-accent-soft hover:text-accent-strong"
        @click.stop="openDay"
      >
        还有 {{ restCount }} 项
      </button>
    </div>

    <div
      v-if="isDropTarget"
      class="pointer-events-none mt-0.5 shrink-0 rounded bg-accent px-1 py-0.5 text-center text-[10px] font-medium leading-3 text-accent-fg"
    >
      松手安排到 {{ shortDate(date) }}
    </div>
  </div>
</template>
