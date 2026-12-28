<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, watch } from "vue";
import { RouterLink, useRouter } from "vue-router";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import AppIcon from "@/components/common/AppIcon.vue";
import ToastHost from "@/components/common/ToastHost.vue";
import TaskDetail from "@/components/task/TaskDetail.vue";
import TaskEditor from "@/components/task/TaskEditor.vue";
import { calendarStore } from "@/stores/calendar";
import { groupStore } from "@/stores/group";
import { settingsStore } from "@/stores/settings";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import AppSidebar from "./AppSidebar.vue";
import WorkspaceModal from "./WorkspaceModal.vue";

const router = useRouter();

const ready = computed(() => workspaceStore.state.ready);
const wsError = computed(() => workspaceStore.state.error);
const selectedId = computed(() => taskStore.state.selectedId);

watch(
  () => workspaceStore.state.activeId,
  async (id) => {
    taskStore.reset();
    groupStore.reset();
    // 工作空间切换后立即清空旧日历数据，避免串数据
    calendarStore.reset();
    if (id) {
      await Promise.all([taskStore.loadLists(), groupStore.loadGroups()]);
    }
    // 若当前正停留在日历页，重置后按新工作空间重新加载
    calendarStore.refreshIfActive();
  },
);

function focusSearch() {
  window.setTimeout(() => {
    const el = document.getElementById("search-input") as HTMLInputElement | null;
    el?.focus();
    el?.select();
  }, 60);
}

function onKeydown(e: KeyboardEvent) {
  if (!ready.value) return;
  const mod = e.ctrlKey || e.metaKey;
  if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "n") {
    e.preventDefault();
    if (uiStore.state.workspaceModal.open || uiStore.state.taskEditor.open) return;
    if (!workspaceStore.state.activeId) {
      uiStore.openWorkspaceModal("create");
      return;
    }
    if (router.currentRoute.value.name !== "todo") void router.push("/todo");
    uiStore.openTaskCreate();
    return;
  }
  if (mod && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
    e.preventDefault();
    if (router.currentRoute.value.name !== "search") {
      void router.push("/search").then(focusSearch);
    } else {
      focusSearch();
    }
  }
}

let unlistenDataChanged: UnlistenFn | null = null;

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  // 快速添加窗口创建任务后通知主窗口刷新列表与当前详情
  void listen("taskspace://data-changed", async () => {
    if (!workspaceStore.state.activeId) return;
    await taskStore.loadLists();
    if (taskStore.state.selectedId) await taskStore.refreshDetail();
    groupStore.refreshIfLoaded();
    calendarStore.refreshIfActive();
  })
    .then((unlisten) => {
      unlistenDataChanged = unlisten;
    })
    .catch(() => {});
  void settingsStore.loadAppInfo();
  void settingsStore.loadSettings();
  await workspaceStore.init();
  // 若初始化时 activeId 已在监听器注册前就绪，watch 仍会触发；此处兜底。
  if (workspaceStore.state.activeId && taskStore.state.pending.length === 0) {
    await taskStore.loadLists();
  }
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  unlistenDataChanged?.();
});
</script>

<template>
  <div class="flex h-screen w-full overflow-hidden bg-surface text-slate-800">
    <template v-if="ready">
      <AppSidebar />
      <div class="flex min-w-0 flex-1">
        <main class="scroll-area flex min-w-0 flex-1 flex-col overflow-y-auto">
          <div
            v-if="wsError"
            class="mx-6 mt-4 flex items-start gap-2.5 rounded-xl border border-amber-200 bg-amber-50 px-3.5 py-2.5 text-sm text-amber-800"
          >
            <AppIcon name="alert" :size="17" class="mt-0.5 text-amber-500" />
            <p class="flex-1 leading-5">{{ wsError }}</p>
            <RouterLink
              to="/settings"
              class="shrink-0 rounded-md px-2 py-0.5 text-xs font-semibold text-amber-700 underline-offset-2 hover:bg-amber-100 hover:underline"
            >
              前往设置
            </RouterLink>
          </div>
          <div class="flex min-h-0 flex-1 flex-col">
            <RouterView />
          </div>
        </main>

        <aside
          v-if="selectedId"
          class="scroll-area w-[430px] shrink-0 overflow-y-auto border-l border-slate-200 bg-surface-raised"
        >
          <TaskDetail />
        </aside>
      </div>

      <TaskEditor />
      <WorkspaceModal />
      <ToastHost />
    </template>

    <div
      v-else
      class="flex h-full w-full flex-col items-center justify-center gap-3 text-slate-400"
    >
      <div
        class="h-8 w-8 animate-spin rounded-full border-2 border-slate-200 border-t-accent"
      />
      <p class="text-sm">正在加载工作空间…</p>
    </div>
  </div>
</template>
