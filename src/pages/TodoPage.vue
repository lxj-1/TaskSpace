<script setup lang="ts">
import { computed } from "vue";
import { RouterLink } from "vue-router";

import AppIcon from "@/components/common/AppIcon.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import TaskList from "@/components/task/TaskList.vue";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";

const ws = computed(() => workspaceStore.activeWorkspace.value);
const noWorkspace = computed(() => workspaceStore.state.workspaces.length === 0);
const loading = computed(
  () =>
    workspaceStore.state.loading ||
    workspaceStore.state.switching ||
    (taskStore.state.loadingLists && taskStore.state.pending.length === 0),
);

function newTask() {
  if (!ws.value) {
    uiStore.openWorkspaceModal("create");
    return;
  }
  uiStore.openTaskCreate();
}
</script>

<template>
  <div class="flex flex-1 flex-col">
    <header class="flex flex-wrap items-end justify-between gap-3 px-6 pb-4 pt-6">
      <div>
        <h1 class="text-xl font-semibold text-slate-800">待办</h1>
        <p class="mt-0.5 text-xs text-slate-400">
          {{
            ws
              ? `${ws.name} · ${taskStore.state.pending.length} 项未完成`
              : "按工作空间隔离的本地待办"
          }}
        </p>
      </div>
      <button class="btn-primary" type="button" @click="newTask">
        <AppIcon name="plus" :size="16" />
        新建待办
        <kbd
          class="ml-1 hidden rounded bg-black/10 px-1.5 py-0.5 font-sans text-[10px] font-medium opacity-80 sm:inline"
        >
          Ctrl N
        </kbd>
      </button>
    </header>

    <div class="flex-1 px-6 pb-8">
      <!-- 尚无任何工作空间：引导创建 -->
      <div
        v-if="noWorkspace"
        class="card flex flex-col items-center px-6 py-14 text-center"
      >
        <div
          class="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl bg-gradient-to-br from-accent to-accent-hover text-accent-fg shadow-md"
        >
          <AppIcon name="database" :size="26" />
        </div>
        <h2 class="text-base font-semibold text-slate-800">创建你的第一个工作空间</h2>
        <p class="mt-2 max-w-md text-sm leading-6 text-slate-500">
          每个工作空间拥有独立的本地 SQLite 数据库，可按公司、项目或个人分开管理。
          所有待办、过程记录与完成说明只保存在你的电脑上，不依赖网络。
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

      <!-- 有工作空间但当前不可用 -->
      <EmptyState
        v-else-if="!ws"
        icon="database"
        title="请选择一个可用的工作空间"
        description="在左侧切换到数据正常的工作空间，或前往设置重新定位数据库路径 / 从备份恢复。"
      >
        <RouterLink to="/settings" class="btn-secondary">前往设置</RouterLink>
      </EmptyState>

      <!-- 待办列表 -->
      <template v-else>
        <TaskList
          :tasks="taskStore.state.pending"
          :loading="loading"
          variant="pending"
          empty-icon="inbox"
          empty-title="暂无待办"
          empty-description="点击「新建待办」或按 Ctrl + N，记录下一件要做的事。"
        >
          <button class="btn-secondary" type="button" @click="uiStore.openTaskCreate()">
            <AppIcon name="plus" :size="15" />
            新建待办
          </button>
        </TaskList>
      </template>
    </div>
  </div>
</template>
