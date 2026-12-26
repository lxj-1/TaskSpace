<script setup lang="ts">
import { computed } from "vue";

import { calendarStore } from "@/stores/calendar";
import { taskStore } from "@/stores/task";
import type { TaskSummary } from "@/types/task";
import { WEEKDAY_LABELS, eachDay, rangeForView, todayKey } from "@/utils/calendar";
import CalendarDayCell from "./CalendarDayCell.vue";

const state = calendarStore.state;

const range = computed(() => {
  const r = state.visibleRange;
  if (r.startDate && r.endDate) return r;
  return rangeForView("month", state.selectedDate);
});

const dates = computed(() =>
  eachDay(range.value.startDate, range.value.endDate).slice(0, 42),
);

const monthKey = computed(() => state.selectedDate.slice(0, 7));
const today = computed(() => todayKey());

function openDay(date: string): void {
  calendarStore.openDay(date);
}

function selectTask(date: string, taskId: string): void {
  calendarStore.selectDate(date);
  void taskStore.selectTask(taskId);
}

function toggleTask(task: TaskSummary): void {
  void taskStore.toggleComplete(task);
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col px-6 pb-6">
    <div class="card flex min-h-0 flex-1 flex-col overflow-hidden">
      <div
        class="grid shrink-0 grid-cols-7 border-b border-slate-100 bg-slate-50/70 text-center"
      >
        <div
          v-for="label in WEEKDAY_LABELS"
          :key="label"
          class="py-2 text-[11px] font-medium text-slate-500"
        >
          周{{ label }}
        </div>
      </div>

      <div
        class="grid min-h-0 flex-1 grid-cols-7 grid-rows-6 gap-px bg-slate-200/70"
      >
        <CalendarDayCell
          v-for="date in dates"
          :key="date"
          :date="date"
          :day="calendarStore.dayForDate(date)"
          :in-month="date.slice(0, 7) === monthKey"
          :is-today="date === today"
          :is-selected="date === state.selectedDate"
          @open-day="openDay"
          @select-task="selectTask(date, $event)"
          @toggle-task="toggleTask"
        />
      </div>
    </div>
  </div>
</template>
