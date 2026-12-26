<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import { useRouter } from "vue-router";

import AppIcon from "@/components/common/AppIcon.vue";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import { initialOf } from "@/utils/format";

const router = useRouter();
const openMenu = ref(false);
const root = ref<HTMLElement | null>(null);

const active = computed(() => workspaceStore.activeWorkspace.value);
const workspaces = computed(() => workspaceStore.state.workspaces);

async function choose(id: string) {
  openMenu.value = false;
  await workspaceStore.select(id);
}

async function reload() {
  openMenu.value = false;
  await workspaceStore.reload();
}

function manage() {
  openMenu.value = false;
  void router.push("/settings");
}

function onDocClick(e: MouseEvent) {
  if (root.value && !root.value.contains(e.target as Node)) {
    openMenu.value = false;
  }
}

onMounted(() => document.addEventListener("mousedown", onDocClick));
onBeforeUnmount(() => document.removeEventListener("mousedown", onDocClick));

function statusDot(status: string): string {
  if (status === "ok") return "bg-emerald-500";
  if (status === "missing") return "bg-amber-500";
  return "bg-rose-500";
}
</script>

<template>
  <div ref="root" class="relative">
    <button
      v-if="active"
      class="flex w-full items-center gap-2.5 rounded-xl border border-slate-200 bg-surface-raised px-2.5 py-2 text-left transition hover:border-slate-300 hover:bg-slate-50"
      type="button"
      :aria-expanded="openMenu"
      @click="openMenu = !openMenu"
    >
      <span
        class="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-accent text-sm font-semibold text-accent-fg"
      >
        {{ initialOf(active.name) }}
      </span>
      <span class="min-w-0 flex-1">
        <span class="flex items-center gap-1.5">
          <span class="truncate text-sm font-semibold text-slate-800">{{ active.name }}</span>
          <span
            v-if="active.isDefault"
            class="tag shrink-0 bg-accent-soft text-accent-strong"
          >
            默认
          </span>
        </span>
        <span class="mt-0.5 block truncate text-[11px] text-slate-400">
          本地工作空间
        </span>
      </span>
      <AppIcon
        name="chevron-down"
        :size="16"
        class="text-slate-400 transition"
        :class="{ 'rotate-180': openMenu }"
      />
    </button>

    <button
      v-else
      class="btn-primary w-full"
      type="button"
      @click="uiStore.openWorkspaceModal('create')"
    >
      <AppIcon name="plus" :size="16" />
      创建工作空间
    </button>

    <Transition name="pop">
      <div
        v-if="openMenu"
        class="absolute left-0 right-0 top-full z-30 mt-1.5 overflow-hidden rounded-xl bg-surface-raised p-1.5 shadow-xl ring-1 ring-slate-200"
      >
        <p class="px-2 pb-1 pt-1 text-[11px] font-medium text-slate-400">
          切换工作空间
        </p>
        <div class="scroll-area max-h-64 space-y-0.5 overflow-y-auto">
          <button
            v-for="ws in workspaces"
            :key="ws.id"
            class="flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm transition hover:bg-slate-50"
            :class="ws.id === active?.id ? 'bg-accent-soft/70' : ''"
            type="button"
            @click="choose(ws.id)"
          >
            <span
              class="flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-xs font-semibold"
              :class="
                ws.id === active?.id
                  ? 'bg-accent text-accent-fg'
                  : 'bg-slate-100 text-slate-500'
              "
            >
              {{ initialOf(ws.name) }}
            </span>
            <span class="min-w-0 flex-1">
              <span class="flex items-center gap-1.5">
                <span class="truncate font-medium text-slate-700">{{ ws.name }}</span>
                <span
                  class="h-1.5 w-1.5 shrink-0 rounded-full"
                  :class="statusDot(ws.status)"
                  :title="
                    ws.status === 'ok'
                      ? '正常'
                      : ws.status === 'missing'
                        ? '路径丢失'
                        : '数据库异常'
                  "
                />
              </span>
              <span
                v-if="ws.status !== 'ok'"
                class="block truncate text-[11px] text-amber-600"
              >
                {{ ws.status === "missing" ? "路径丢失，需重新定位" : "数据库异常" }}
              </span>
              <span v-else class="block truncate text-[11px] text-slate-400">
                {{ ws.workspacePath }}
              </span>
            </span>
            <AppIcon
              v-if="ws.id === active?.id"
              name="check"
              :size="15"
              class="text-accent-strong"
            />
          </button>
        </div>
        <div class="mt-1.5 flex items-center gap-1 border-t border-slate-100 px-1 pt-1.5">
          <button
            class="flex flex-1 items-center justify-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium text-slate-500 transition hover:bg-slate-100 hover:text-slate-700"
            type="button"
            @click="uiStore.openWorkspaceModal('create')"
          >
            <AppIcon name="plus" :size="14" />
            新建
          </button>
          <button
            class="flex flex-1 items-center justify-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium text-slate-500 transition hover:bg-slate-100 hover:text-slate-700"
            type="button"
            @click="reload"
          >
            <AppIcon name="rotate" :size="14" />
            刷新
          </button>
          <button
            class="flex flex-1 items-center justify-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium text-slate-500 transition hover:bg-slate-100 hover:text-slate-700"
            type="button"
            @click="manage"
          >
            <AppIcon name="settings" :size="14" />
            管理
          </button>
        </div>
      </div>
    </Transition>
  </div>
</template>
