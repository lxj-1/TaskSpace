<script setup lang="ts">
import { computed } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { calendarDrag } from "@/stores/calendarDrag";
import { calendarStore } from "@/stores/calendar";
import { taskStore } from "@/stores/task";
import type { TaskSummary } from "@/types/task";
import {
  dateTitle,
  eachDay,
  monthDayLabel,
  rangeForView,
  shortDate,
  todayKey,
  weekdayLabel,
} from "@/utils/calendar";
import CalendarTaskItem from "./CalendarTaskItem.vue";

const state = calendarStore.state;

const range = computed(() => {
  const r = state.visibleRange;
  if (r.startDate && r.endDate) return r;
  return rangeForView("week", state.selectedDate);
});

const today = computed(() => todayKey());

const columns = computed(() => {
  const dates = eachDay(range.value.startDate, range.value.endDate).slice(0, 7);
  return dates.map((date) => {
    const day = calendarStore.dayForDate(date);
    return {
      date,
      day,
      tasks: day ? calendarStore.visibleTasksForDay(day) : [],
    };
  });
});

function selectTask(date: string, taskId: string): void {
  calendarStore.selectDate(date);
  void taskStore.selectTask(taskId);
}

function toggleTask(task: TaskSummary): void {
  void taskStore.toggleComplete(task);
}

function onDragOver(date: string, event: DragEvent): void {
  if (!calendarDrag.hasTask(event)) return;
  event.preventDefault();
  if (event.dataTransfer) event.dataTransfer.dropEffect = "move";
  calendarDrag.hover(date);
}

function onDrop(date: string, event: DragEvent): void {
  if (!calendarDrag.hasTask(event)) return;
  event.preventDefault();
  void calendarDrag.drop(date);
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col px-6 pb-6">
    <div class="grid min-h-0 flex-1 grid-cols-7 gap-2">
      <section
        v-for="col in columns"
        :key="col.date"
        class="flex min-h-0 min-w-0 flex-col overflow-hidden rounded-xl ring-1 transition"
        :class="
          calendarDrag.state.dropTargetDate === col.date
            ? 'bg-accent-soft/40 ring-2 ring-accent'
            : col.date === today
              ? 'bg-surface-raised ring-accent/50'
              : 'bg-surface-raised ring-slate-200/70'
        "
        @dragover="onDragOver(col.date, $event)"
        @drop="onDrop(col.date, $event)"
      >
        <header
          class="shrink-0 border-b border-slate-100 px-2.5 py-2"
          :class="
            col.date === today
              ? 'bg-accent-soft/60'
              : col.date === state.selectedDate
                ? 'bg-slate-50/70'
                : ''
          "
        >
          <button
            type="button"
            class="flex w-full items-center justify-between gap-1 text-left"
            :title="`查看 ${dateTitle(col.date)}`"
            @click="calendarStore.openDay(col.date)"
          >
            <span class="min-w-0">
              <span
                class="block text-[11px] leading-4"
                :class="
                  col.date === today
                    ? 'font-semibold text-accent-strong'
                    : 'text-slate-400'
                "
              >
                {{ col.date === today ? "今天" : weekdayLabel(col.date) }}
              </span>
              <span
                class="block text-sm font-semibold leading-5"
                :class="
                  col.date === today ? 'text-accent-strong' : 'text-slate-800'
                "
              >
                {{ monthDayLabel(col.date) }}
              </span>
            </span>
            <AppIcon name="chevron-right" :size="13" class="shrink-0 text-slate-400" />
          </button>

          <div
            v-if="col.day"
            class="mt-1.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[10px] leading-none"
          >
            <span
              v-if="col.day.scheduledCount"
              class="inline-flex items-center gap-0.5 text-accent-strong"
              title="计划任务"
            >
              <span class="h-1.5 w-1.5 rounded-full bg-accent" />
              {{ col.day.scheduledCount }}
            </span>
            <span
              v-if="col.day.dueCount"
              class="inline-flex items-center gap-0.5 text-amber-700"
              title="截止任务"
            >
              <span class="h-1.5 w-1.5 rounded-full bg-amber-500" />
              {{ col.day.dueCount }}
            </span>
            <span
              v-if="col.day.overdueCount"
              class="inline-flex items-center gap-0.5 text-rose-600"
              title="逾期任务"
            >
              <span class="h-1.5 w-1.5 rounded-full bg-rose-500" />
              {{ col.day.overdueCount }}
            </span>
            <span
              v-if="col.day.completedCount"
              class="inline-flex items-center gap-0.5 text-emerald-600"
              title="已完成"
            >
              <span class="h-1.5 w-1.5 rounded-full bg-emerald-500" />
              {{ col.day.completedCount }}
            </span>
          </div>
        </header>

        <div class="scroll-area min-h-0 flex-1 space-y-0.5 overflow-y-auto p-1.5">
          <div
            v-if="calendarDrag.state.dropTargetDate === col.date"
            class="pointer-events-none mb-1 rounded bg-accent px-2 py-1 text-center text-[11px] font-medium text-accent-fg"
          >
            松手安排到 {{ shortDate(col.date) }}
          </div>
          <CalendarTaskItem
            v-for="item in col.tasks"
            :key="item.task.id"
            :item="item"
            :board-date="col.date"
            variant="week"
            @select="selectTask(col.date, item.task.id)"
            @toggle="toggleTask(item.task)"
          />
          <p
            v-if="!col.tasks.length"
            class="px-1 py-4 text-center text-[11px] text-slate-400"
          >
            {{ col.day ? "暂无任务" : "加载中…" }}
          </p>
        </div>

        <button
          type="button"
          class="shrink-0 border-t border-slate-100 px-2 py-1.5 text-[11px] font-medium text-slate-500 transition hover:bg-slate-50 hover:text-accent-strong"
          @click="calendarStore.openDay(col.date)"
        >
          查看当天
        </button>
      </section>
    </div>
  </div>
</template>
