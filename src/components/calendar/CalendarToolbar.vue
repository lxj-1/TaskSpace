<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { calendarStore } from "@/stores/calendar";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { CalendarFilters, CalendarViewMode } from "@/types/calendar";
import { dateTitle, monthTitle, rangeForView, weekRangeTitle } from "@/utils/calendar";

const state = calendarStore.state;
const ws = computed(() => workspaceStore.activeWorkspace.value);

const VIEW_OPTIONS: { value: CalendarViewMode; label: string }[] = [
  { value: "month", label: "月视图" },
  { value: "week", label: "周视图" },
  { value: "day", label: "日视图" },
];

const range = computed(() => {
  const r = state.visibleRange;
  if (r.startDate && r.endDate) return r;
  return rangeForView(state.viewMode, state.selectedDate);
});

const title = computed(() => {
  if (state.viewMode === "month") return monthTitle(state.selectedDate);
  if (state.viewMode === "week") {
    return weekRangeTitle(range.value.startDate, range.value.endDate);
  }
  return dateTitle(state.selectedDate);
});

const subtitle = computed(() => {
  const base = ws.value
    ? `${ws.value.name} · 计划、截止与完成按本地自然日归属`
    : "按工作空间隔离的任务日历";
  return state.loading ? `${base} · 正在加载…` : base;
});

const filters = computed(() => state.filters);

const activeFilterCount = computed(() => {
  const f = state.filters;
  let count = 0;
  if (!f.showScheduled) count += 1;
  if (!f.showDue) count += 1;
  if (!f.showCompleted) count += 1;
  if (f.status !== "all") count += 1;
  if (f.priority !== "all") count += 1;
  return count;
});

const filtersDefault = computed(() => activeFilterCount.value === 0);

const filterOpen = ref(false);

function setCategory(
  key: "showScheduled" | "showDue" | "showCompleted",
  event: Event,
): void {
  const checked = (event.target as HTMLInputElement).checked;
  if (key === "showScheduled") calendarStore.setFilters({ showScheduled: checked });
  else if (key === "showDue") calendarStore.setFilters({ showDue: checked });
  else calendarStore.setFilters({ showCompleted: checked });
}

function onStatusChange(event: Event): void {
  const value = (event.target as HTMLSelectElement).value as CalendarFilters["status"];
  calendarStore.setFilters({ status: value });
}

function onPriorityChange(event: Event): void {
  const value = (event.target as HTMLSelectElement).value as CalendarFilters["priority"];
  calendarStore.setFilters({ priority: value });
}

function newTask(): void {
  if (!ws.value) {
    uiStore.openWorkspaceModal("create");
    return;
  }
  uiStore.openTaskCreate();
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key === "Escape") filterOpen.value = false;
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <header class="px-6 pb-4 pt-6">
    <div class="flex flex-wrap items-end justify-between gap-3">
      <div>
        <h1 class="text-xl font-semibold text-slate-800">日历</h1>
        <p class="mt-0.5 text-xs text-slate-400">{{ subtitle }}</p>
      </div>
      <button class="btn-primary" type="button" @click="newTask">
        <AppIcon name="plus" :size="16" />
        新建待办
      </button>
    </div>

    <div class="mt-4 flex flex-wrap items-center gap-2">
      <div class="flex items-center gap-1">
        <button
          class="btn-icon"
          type="button"
          title="上一周期"
          aria-label="上一周期"
          @click="calendarStore.goPrev()"
        >
          <AppIcon name="chevron-left" :size="18" />
        </button>
        <button
          class="btn-secondary !py-1.5 !text-xs"
          type="button"
          title="回到今天"
          @click="calendarStore.goToday()"
        >
          今天
        </button>
        <button
          class="btn-icon"
          type="button"
          title="下一周期"
          aria-label="下一周期"
          @click="calendarStore.goNext()"
        >
          <AppIcon name="chevron-right" :size="18" />
        </button>
      </div>

      <h2 class="min-w-0 text-sm font-semibold text-slate-800">{{ title }}</h2>

      <div class="ml-auto flex flex-wrap items-center gap-2">
        <div
          class="inline-flex rounded-lg bg-slate-100 p-0.5"
          role="group"
          aria-label="视图切换"
        >
          <button
            v-for="option in VIEW_OPTIONS"
            :key="option.value"
            type="button"
            class="rounded-md px-2.5 py-1.5 text-xs font-medium transition"
            :class="
              state.viewMode === option.value
                ? 'bg-surface-raised text-slate-800 shadow-sm'
                : 'text-slate-500 hover:text-slate-700'
            "
            :aria-pressed="state.viewMode === option.value"
            @click="calendarStore.setViewMode(option.value)"
          >
            {{ option.label }}
          </button>
        </div>

        <div class="relative">
          <button
            class="btn-secondary !py-1.5 !text-xs"
            :class="
              activeFilterCount
                ? '!text-accent-strong !ring-accent/40'
                : ''
            "
            type="button"
            :aria-expanded="filterOpen"
            @click="filterOpen = !filterOpen"
          >
            <AppIcon name="sliders" :size="14" />
            筛选
            <span
              v-if="activeFilterCount"
              class="ml-0.5 inline-flex h-4 min-w-4 items-center justify-center rounded-full bg-accent px-1 text-[10px] font-semibold text-accent-fg"
            >
              {{ activeFilterCount }}
            </span>
          </button>

          <div
            v-if="filterOpen"
            class="fixed inset-0 z-20"
            @click="filterOpen = false"
          />

          <div
            v-if="filterOpen"
            class="absolute right-0 top-full z-30 mt-1.5 w-64 rounded-xl bg-surface-raised p-3 shadow-2xl ring-1 ring-slate-200"
            role="dialog"
            aria-label="日历筛选"
          >
            <p class="section-title mb-2">显示内容</p>
            <div class="space-y-1.5">
              <label
                class="flex cursor-pointer items-center gap-2 text-xs text-slate-600"
              >
                <input
                  type="checkbox"
                  class="h-3.5 w-3.5 rounded border-slate-300 text-accent focus:ring-accent/40"
                  :checked="filters.showScheduled"
                  @change="setCategory('showScheduled', $event)"
                />
                计划任务
              </label>
              <label
                class="flex cursor-pointer items-center gap-2 text-xs text-slate-600"
              >
                <input
                  type="checkbox"
                  class="h-3.5 w-3.5 rounded border-slate-300 text-accent focus:ring-accent/40"
                  :checked="filters.showDue"
                  @change="setCategory('showDue', $event)"
                />
                截止任务
              </label>
              <label
                class="flex cursor-pointer items-center gap-2 text-xs text-slate-600"
              >
                <input
                  type="checkbox"
                  class="h-3.5 w-3.5 rounded border-slate-300 text-accent focus:ring-accent/40"
                  :checked="filters.showCompleted"
                  @change="setCategory('showCompleted', $event)"
                />
                完成记录
              </label>
            </div>

            <p class="section-title mb-1.5 mt-3">任务状态</p>
            <select
              class="input !py-1 !text-xs"
              :value="filters.status"
              aria-label="任务状态筛选"
              @change="onStatusChange"
            >
              <option value="all">全部状态</option>
              <option value="pending">仅未完成</option>
              <option value="completed">仅已完成</option>
            </select>

            <p class="section-title mb-1.5 mt-3">优先级</p>
            <select
              class="input !py-1 !text-xs"
              :value="filters.priority"
              aria-label="优先级筛选"
              @change="onPriorityChange"
            >
              <option value="all">全部优先级</option>
              <option value="normal">仅普通</option>
              <option value="high">仅重要</option>
            </select>

            <div
              class="mt-3 flex items-center justify-between gap-2 border-t border-slate-100 pt-2.5"
            >
              <p class="text-[11px] leading-4 text-slate-400">
                状态与优先级即时生效；显示内容会重新查询。
              </p>
              <button
                class="btn-ghost shrink-0 !px-2 !py-1 !text-[11px]"
                type="button"
                :disabled="filtersDefault"
                @click="calendarStore.resetFilters()"
              >
                重置
              </button>
            </div>
          </div>
        </div>
      </div>
    </div>
  </header>
</template>
