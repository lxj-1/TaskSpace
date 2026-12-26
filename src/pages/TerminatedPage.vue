<script setup lang="ts">
import { computed, ref } from "vue";
import { RouterLink } from "vue-router";

import AppIcon from "@/components/common/AppIcon.vue";
import ConfirmDialog from "@/components/common/ConfirmDialog.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import TaskItem from "@/components/task/TaskItem.vue";
import { taskApi } from "@/services/taskApi";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import {
  STATUS_CANCELLED,
  STATUS_ON_HOLD,
  STATUS_SUPERSEDED,
  type TaskSummary,
} from "@/types/task";
import { TERMINATED_STATUS_OPTIONS, statusLabel } from "@/utils/status";

const ws = computed(() => workspaceStore.activeWorkspace.value);
const all = computed(() => taskStore.state.terminated);

const statusFilter = ref<"all" | number>("all");
const keyword = ref("");
const sortOrder = ref<"desc" | "asc">("desc");

const loading = computed(
  () =>
    workspaceStore.state.switching ||
    (taskStore.state.loadingLists && all.value.length === 0),
);

const counts = computed(() => {
  const map: Record<number, number> = {
    [STATUS_CANCELLED]: 0,
    [STATUS_ON_HOLD]: 0,
    [STATUS_SUPERSEDED]: 0,
  };
  for (const t of all.value) {
    if (map[t.status] != null) map[t.status] += 1;
  }
  return map;
});

const filtered = computed(() => {
  const kw = keyword.value.trim().toLowerCase();
  const list = all.value.filter((t) => {
    if (statusFilter.value !== "all" && t.status !== statusFilter.value) return false;
    if (kw && !t.title.toLowerCase().includes(kw)) return false;
    return true;
  });
  const time = (t: TaskSummary) => t.statusChangedAt ?? t.updatedAt ?? 0;
  return [...list].sort((a, b) => {
    const diff = sortOrder.value === "desc" ? time(b) - time(a) : time(a) - time(b);
    if (diff !== 0) return diff;
    return sortOrder.value === "desc"
      ? b.updatedAt - a.updatedAt
      : a.updatedAt - b.updatedAt;
  });
});

function clearFilters(): void {
  statusFilter.value = "all";
  keyword.value = "";
}

// ---- 恢复任务 ----
const restoreTarget = ref<TaskSummary | null>(null);
const restoreMessage = ref("");
const restoring = ref(false);

function baseRestoreMessage(task: TaskSummary): string[] {
  return [
    `确定将「${task.title}」恢复为待办吗？`,
    "",
    "请注意：",
    "· 原任务可能已经逾期。",
    `· 原计划日期（${task.scheduledDate || "未设置"}）和截止日期不会自动改变。`,
    "· 原提醒不会自动重新激活，如需提醒请重新设置。",
  ];
}

async function askRestore(task: TaskSummary): Promise<void> {
  const wsId = workspaceStore.state.activeId;
  const lines = baseRestoreMessage(task);
  let hasRelations = false;
  if (wsId) {
    try {
      const detail = await taskApi.get(wsId, task.id);
      const relations = detail.relations ?? [];
      hasRelations = relations.length > 0;
      const superseders = relations.filter(
        (r) => r.relationType === "SUPERSEDES" && r.role === "target",
      );
      for (const r of superseders) {
        const deleted = r.relatedDeletedAt ? "（关联任务已删除）" : "";
        lines.push(
          `· 该任务已被「${r.relatedTitle}」替代${deleted}，当前状态：${statusLabel(r.relatedStatus)}，请检查替代任务。`,
        );
      }
    } catch {
      // 读取详情失败不阻止恢复确认，仅使用通用提示
      lines.push("· 如果该任务已有替代任务，请先检查替代任务。");
    }
  }
  if (hasRelations) {
    lines.push("· 恢复后仍保留全部过程记录、历史事件与任务关系。");
  }
  restoreMessage.value = lines.join("\n");
  restoreTarget.value = task;
}

async function confirmRestore(): Promise<void> {
  const target = restoreTarget.value;
  if (!target || restoring.value) return;
  restoring.value = true;
  const result = await taskStore.restoreTask(target.id);
  restoring.value = false;
  if (result) {
    restoreTarget.value = null;
    uiStore.toast.info("可在「待办」中查看已恢复的任务");
  }
}
</script>

<template>
  <div class="flex flex-1 flex-col">
    <header class="flex flex-wrap items-end justify-between gap-3 px-6 pb-4 pt-6">
      <div>
        <h1 class="text-xl font-semibold text-slate-800">已终止</h1>
        <p class="mt-0.5 text-xs text-slate-400">
          {{
            ws
              ? `${ws.name} · 已取消 ${counts[STATUS_CANCELLED] ?? 0} · 已搁置 ${counts[STATUS_ON_HOLD] ?? 0} · 已替代 ${counts[STATUS_SUPERSEDED] ?? 0}`
              : "管理已取消、已搁置与已替代的任务，可随时恢复为待办"
          }}
        </p>
      </div>
    </header>

    <div class="flex-1 px-6 pb-8">
      <EmptyState
        v-if="!ws"
        icon="database"
        title="请先选择工作空间"
        description="在左侧选择或创建一个工作空间后，即可查看已终止任务。"
      >
        <RouterLink to="/settings" class="btn-secondary">前往设置</RouterLink>
      </EmptyState>

      <template v-else>
        <!-- 筛选与排序 -->
        <div class="card mb-4 flex flex-wrap items-center gap-x-4 gap-y-2.5 px-4 py-3">
          <label class="flex items-center gap-2 text-xs text-slate-500">
            <span>状态</span>
            <select v-model="statusFilter" class="input w-auto py-1 text-xs">
              <option value="all">全部（{{ all.length }}）</option>
              <option
                v-for="opt in TERMINATED_STATUS_OPTIONS"
                :key="opt.value"
                :value="opt.value"
              >
                {{ opt.label }}（{{ counts[opt.value] ?? 0 }}）
              </option>
            </select>
          </label>
          <label class="flex items-center gap-2 text-xs text-slate-500">
            <span>排序</span>
            <select v-model="sortOrder" class="input w-auto py-1 text-xs">
              <option value="desc">最近状态变更优先</option>
              <option value="asc">最早状态变更优先</option>
            </select>
          </label>
          <div class="relative min-w-[200px] flex-1">
            <span
              class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-slate-400"
            >
              <AppIcon name="search" :size="14" />
            </span>
            <input
              v-model="keyword"
              class="input py-1 pl-8 pr-8 text-xs"
              type="text"
              placeholder="按标题搜索已终止任务…"
              autocomplete="off"
            />
            <button
              v-if="keyword"
              class="btn-icon absolute right-1 top-1/2 !h-6 !w-6 -translate-y-1/2"
              type="button"
              title="清空"
              @click="keyword = ''"
            >
              <AppIcon name="x" :size="13" />
            </button>
          </div>
          <button
            v-if="statusFilter !== 'all' || keyword"
            class="btn-ghost !px-2 !py-1 !text-xs"
            type="button"
            @click="clearFilters"
          >
            清除筛选
          </button>
        </div>

        <!-- 列表 -->
        <div v-if="loading && !all.length" class="space-y-2">
          <div
            v-for="i in 3"
            :key="i"
            class="h-[68px] animate-pulse rounded-xl bg-surface-raised ring-1 ring-slate-200/60"
          />
        </div>

        <div v-else-if="filtered.length" class="space-y-1.5">
          <TaskItem
            v-for="task in filtered"
            :key="task.id"
            :task="task"
            variant="terminated"
            :selected="taskStore.state.selectedId === task.id"
            @select="taskStore.selectTask(task.id)"
            @toggle="askRestore(task)"
          />
          <p class="px-1 pt-1 text-[11px] text-slate-400">
            共 {{ filtered.length }} 项 · 点击任务查看详情与关系，点击左侧按钮可恢复为待办
          </p>
        </div>

        <EmptyState
          v-else-if="all.length"
          icon="search"
          title="没有符合筛选条件的已终止任务"
          description="尝试更换状态筛选或搜索关键词。"
        >
          <button class="btn-secondary" type="button" @click="clearFilters">
            清除筛选
          </button>
        </EmptyState>

        <EmptyState
          v-else
          icon="archive"
          title="暂无已终止任务"
          description="在待办详情中取消或搁置任务后，会出现在这里；创建替代任务时原任务也会自动标记为已替代并归入此处。"
        >
          <RouterLink to="/todo" class="btn-secondary">回到待办</RouterLink>
        </EmptyState>
      </template>
    </div>

    <ConfirmDialog
      :open="restoreTarget !== null"
      title="恢复为待办"
      :message="restoreMessage"
      confirm-text="确认恢复"
      :busy="restoring"
      @confirm="confirmRestore"
      @cancel="restoreTarget = null"
    />
  </div>
</template>
