<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { RouterLink } from "vue-router";

import AppIcon from "@/components/common/AppIcon.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { calendarStore } from "@/stores/calendar";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import { shortDate } from "@/utils/calendar";
import { dueLabel } from "@/utils/format";
import CalendarDayView from "@/components/calendar/CalendarDayView.vue";
import CalendarMonthView from "@/components/calendar/CalendarMonthView.vue";
import CalendarToolbar from "@/components/calendar/CalendarToolbar.vue";
import CalendarWeekView from "@/components/calendar/CalendarWeekView.vue";

const state = calendarStore.state;
const ws = computed(() => workspaceStore.activeWorkspace.value);
const noWorkspace = computed(() => workspaceStore.state.workspaces.length === 0);
const viewMode = computed(() => state.viewMode);
const overdueTasks = computed(() => state.overdueTasks);
const overdueOpen = ref(false);

onMounted(() => {
  calendarStore.activate();
});

onBeforeUnmount(() => {
  calendarStore.deactivate();
});

function openTask(taskId: string): void {
  void taskStore.selectTask(taskId);
}
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col">
    <CalendarToolbar />

    <!-- 尚无任何工作空间：引导创建 -->
    <div v-if="noWorkspace" class="px-6 pb-8">
      <div class="card flex flex-col items-center px-6 py-14 text-center">
        <div
          class="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl bg-gradient-to-br from-accent to-accent-hover text-accent-fg shadow-md"
        >
          <AppIcon name="calendar" :size="26" />
        </div>
        <h2 class="text-base font-semibold text-slate-800">
          创建你的第一个工作空间
        </h2>
        <p class="mt-2 max-w-md text-sm leading-6 text-slate-500">
          每个工作空间拥有独立的本地 SQLite 数据库；日历只展示当前工作空间的计划、截止与完成记录，不跨工作空间混合。
        </p>
        <button
          class="btn-primary mt-5"
          type="button"
          @click="uiStore.openWorkspaceModal('create')"
        >
          <AppIcon name="plus" :size="16" />
          创建工作空间
        </button>
      </div>
    </div>

    <!-- 有工作空间但当前不可用 -->
    <EmptyState
      v-else-if="!ws"
      icon="database"
      title="请选择一个可用的工作空间"
      description="在左侧切换到数据正常的工作空间，或前往设置重新定位数据库路径 / 从备份恢复。"
    >
      <RouterLink to="/settings" class="btn-secondary">前往设置</RouterLink>
    </EmptyState>

    <template v-else>
      <!-- 逾期摘要：不随切换月份忽略，保留原截止时间 -->
      <section v-if="overdueTasks.length" class="px-6 pb-3">
        <div class="rounded-xl border border-rose-200 bg-rose-50/60">
          <button
            type="button"
            class="flex w-full items-center gap-2 px-3.5 py-2.5 text-left"
            :aria-expanded="overdueOpen"
            @click="overdueOpen = !overdueOpen"
          >
            <AppIcon name="alert" :size="16" class="shrink-0 text-rose-500" />
            <span class="text-xs font-medium text-rose-700">
              有 {{ overdueTasks.length }} 项逾期任务（截止时间已过，尚未完成）
            </span>
            <span
              class="ml-auto flex shrink-0 items-center gap-1 text-[11px] font-medium text-rose-600"
            >
              {{ overdueOpen ? "收起" : "查看" }}
              <AppIcon
                :name="overdueOpen ? 'chevron-up' : 'chevron-down'"
                :size="13"
              />
            </span>
          </button>

          <div
            v-if="overdueOpen"
            class="scroll-area max-h-52 space-y-0.5 overflow-y-auto border-t border-rose-200/70 px-2 py-1.5"
          >
            <button
              v-for="item in overdueTasks"
              :key="item.task.id"
              type="button"
              class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left transition hover:bg-surface-raised"
              title="打开任务详情"
              @click="openTask(item.task.id)"
            >
              <AppIcon
                v-if="item.task.priority === 1"
                name="flag"
                :size="11"
                class="shrink-0 text-rose-500"
              />
              <span class="min-w-0 flex-1 truncate text-xs font-medium text-slate-700">
                {{ item.task.title }}
              </span>
              <span
                v-if="item.task.scheduledDate"
                class="tag shrink-0 bg-accent-soft text-accent-strong"
              >
                计划 {{ shortDate(item.task.scheduledDate) }}
              </span>
              <span
                v-if="item.task.dueAt != null"
                class="tag shrink-0 bg-rose-50 text-rose-600"
              >
                {{ dueLabel(item.task.dueAt).text }}
              </span>
            </button>
            <p class="px-2 py-1 text-[11px] leading-4 text-rose-600/80">
              逾期任务保留原截止时间，不会自动改成今天；可打开任务详情修改截止时间或重新安排计划。
            </p>
          </div>
        </div>
      </section>

      <div class="flex min-h-0 flex-1 flex-col">
        <CalendarMonthView v-if="viewMode === 'month'" />
        <CalendarWeekView v-else-if="viewMode === 'week'" />
        <CalendarDayView v-else />
      </div>
    </template>
  </div>
</template>
