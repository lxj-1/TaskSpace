<script setup lang="ts">
import { computed } from "vue";
import { RouterLink } from "vue-router";

import EmptyState from "@/components/common/EmptyState.vue";
import TaskList from "@/components/task/TaskList.vue";
import { taskStore } from "@/stores/task";
import { workspaceStore } from "@/stores/workspace";

const ws = computed(() => workspaceStore.activeWorkspace.value);
const loading = computed(
  () =>
    workspaceStore.state.switching ||
    (taskStore.state.loadingLists && taskStore.state.completed.length === 0),
);
</script>

<template>
  <div class="flex flex-1 flex-col">
    <header class="flex flex-wrap items-end justify-between gap-3 px-6 pb-4 pt-6">
      <div>
        <h1 class="text-xl font-semibold text-slate-800">已完成</h1>
        <p class="mt-0.5 text-xs text-slate-400">
          {{
            ws
              ? `${ws.name} · 共 ${taskStore.state.completed.length} 项已完成，按完成时间倒序`
              : "回看已完成的历史待办、过程记录与完成说明"
          }}
        </p>
      </div>
    </header>

    <div class="flex-1 px-6 pb-8">
      <EmptyState
        v-if="!ws"
        icon="database"
        title="请先选择工作空间"
        description="在左侧选择或创建一个工作空间后，即可查看已完成历史。"
      >
        <RouterLink to="/settings" class="btn-secondary">前往设置</RouterLink>
      </EmptyState>

      <TaskList
        v-else
        :tasks="taskStore.state.completed"
        :loading="loading"
        variant="history"
        empty-icon="check-circle"
        empty-title="还没有已完成的待办"
        empty-description="完成待办后会出现在这里，并保留执行步骤、过程记录与完成说明，便于日后回顾和沉淀经验。"
      >
        <RouterLink to="/todo" class="btn-secondary">回到待办</RouterLink>
      </TaskList>
    </div>
  </div>
</template>
