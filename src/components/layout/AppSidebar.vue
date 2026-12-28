<script setup lang="ts">
import { computed } from "vue";
import { RouterLink } from "vue-router";

import AppIcon from "@/components/common/AppIcon.vue";
import { groupStore } from "@/stores/group";
import { taskStore } from "@/stores/task";
import WorkspaceSelector from "./WorkspaceSelector.vue";

const navItems = computed(() => [
  {
    to: "/todo",
    label: "待办",
    icon: "inbox",
    badge: taskStore.state.pending.length,
  },
  {
    to: "/groups",
    label: "事项",
    icon: "folder",
    badge: groupStore.state.groups.length,
  },
  { to: "/calendar", label: "日历", icon: "calendar", badge: null },
  {
    to: "/history",
    label: "已完成",
    icon: "check-circle",
    badge: taskStore.state.completed.length,
  },
  {
    to: "/terminated",
    label: "已终止",
    icon: "archive",
    badge: taskStore.state.terminated.length,
  },
  { to: "/search", label: "搜索", icon: "search", badge: null },
  { to: "/templates", label: "模板", icon: "layers", badge: null },
  { to: "/settings", label: "设置", icon: "settings", badge: null },
]);
</script>

<template>
  <aside
    class="flex w-[228px] shrink-0 flex-col border-r border-slate-200/80 bg-surface-raised"
  >
    <div class="flex items-center gap-2.5 px-4 pb-4 pt-5">
      <div
        class="flex h-9 w-9 items-center justify-center rounded-xl bg-gradient-to-br from-accent to-accent-hover text-accent-fg shadow-sm"
      >
        <AppIcon name="check" :size="19" :stroke-width="2.4" />
      </div>
      <div>
        <p class="text-[15px] font-bold leading-5 tracking-tight text-slate-800">
          TaskSpace
        </p>
        <p class="text-[11px] leading-4 text-slate-400">本地优先 · 过程可追溯</p>
      </div>
    </div>

    <div class="px-3">
      <WorkspaceSelector />
    </div>

    <nav class="mt-4 flex-1 space-y-0.5 px-3">
      <RouterLink
        v-for="item in navItems"
        :key="item.to"
        :to="item.to"
        class="group flex items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm font-medium text-slate-600 transition-colors hover:bg-slate-100 hover:text-slate-800"
        active-class="!bg-accent-soft !text-accent-strong"
      >
        <AppIcon :name="item.icon" :size="17" />
        <span class="flex-1">{{ item.label }}</span>
        <span
          v-if="item.badge !== null && item.badge > 0"
          class="rounded-md bg-slate-100 px-1.5 py-0.5 text-[11px] font-semibold text-slate-500 group-[.router-link-active]:bg-surface-raised/70 group-[.router-link-active]:text-accent-strong"
        >
          {{ item.badge }}
        </span>
      </RouterLink>
    </nav>

    <div class="border-t border-slate-100 px-4 py-3.5">
      <p class="text-[11px] leading-5 text-slate-400">
        数据仅保存在本地 SQLite 数据库，不依赖网络。
      </p>
      <div class="mt-2 flex flex-wrap gap-x-3 gap-y-1 text-[11px] text-slate-400">
        <span><kbd class="rounded bg-slate-100 px-1 py-0.5 font-sans text-slate-500">Ctrl N</kbd> 新建</span>
        <span><kbd class="rounded bg-slate-100 px-1 py-0.5 font-sans text-slate-500">Ctrl K</kbd> 搜索</span>
      </div>
    </div>
  </aside>
</template>
