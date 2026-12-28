<script setup lang="ts">
import EmptyState from "@/components/common/EmptyState.vue";
import { taskStore } from "@/stores/task";
import type { TaskSummary } from "@/types/task";
import TaskItem from "./TaskItem.vue";

withDefaults(
  defineProps<{
    tasks: TaskSummary[];
    variant?: "pending" | "history" | "terminated";
    loading?: boolean;
    emptyIcon?: string;
    emptyTitle?: string;
    emptyDescription?: string;
  }>(),
  {
    variant: "pending",
    loading: false,
    emptyIcon: "inbox",
    emptyTitle: "暂无待办",
    emptyDescription: "",
  },
);
</script>

<template>
  <div>
    <div v-if="loading && !tasks.length" class="space-y-2">
      <div
        v-for="i in 3"
        :key="i"
        class="h-[68px] animate-pulse rounded-xl bg-surface-raised ring-1 ring-slate-200/60"
      />
    </div>

    <div v-else-if="tasks.length" class="space-y-1.5">
      <TaskItem
        v-for="task in tasks"
        :key="task.id"
        :task="task"
        :variant="variant"
        :selected="taskStore.state.selectedId === task.id"
        @select="taskStore.selectTask(task.id)"
        @toggle="taskStore.toggleComplete(task)"
      />
    </div>

    <EmptyState
      v-else-if="!loading"
      :icon="emptyIcon"
      :title="emptyTitle"
      :description="emptyDescription"
    >
      <slot />
    </EmptyState>
  </div>
</template>
