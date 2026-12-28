<script setup lang="ts">
import { onMounted, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { settingsStore } from "@/stores/settings";
import { uiStore } from "@/stores/ui";
import type { TaskListDisplayMode } from "@/types/appearance";

const DISPLAY_MODES: {
  value: TaskListDisplayMode;
  label: string;
  description: string;
  icon: string;
}[] = [
  {
    value: "compact",
    label: "紧凑模式",
    description: "列表中只显示任务标题，适合任务较多时快速浏览。",
    icon: "list-tree",
  },
  {
    value: "two_level",
    label: "两级模式",
    description: "第一行显示任务标题，第二行显示当前行动；推荐作为默认模式。",
    icon: "layers",
  },
  {
    value: "detailed",
    label: "详细模式",
    description: "显示任务标题、当前行动、基础说明、步骤进度、计划与截止信息。",
    icon: "note",
  },
];

const mode = ref<TaskListDisplayMode>("two_level");
const requireGroup = ref(false);
const busy = ref(false);

function syncFromStore(): void {
  mode.value = settingsStore.taskSettings.value.taskListDisplayMode;
  requireGroup.value = settingsStore.taskSettings.value.requireTaskGroup;
}

watch(
  () => settingsStore.state.settings?.taskSettings,
  () => syncFromStore(),
  { deep: true },
);

onMounted(async () => {
  await settingsStore.ensureSettings();
  syncFromStore();
});

async function persist(): Promise<void> {
  if (busy.value) return;
  busy.value = true;
  const ok = await settingsStore.updateTaskSettings({
    requireTaskGroup: requireGroup.value,
    taskListDisplayMode: mode.value,
  });
  busy.value = false;
  if (ok) uiStore.toast.success("待办偏好已保存");
  else uiStore.toast.error("保存待办偏好失败，请重试");
}

function chooseMode(value: TaskListDisplayMode): void {
  if (mode.value === value) return;
  mode.value = value;
  void persist();
}

function toggleRequireGroup(): void {
  requireGroup.value = !requireGroup.value;
  void persist();
}
</script>

<template>
  <section class="card overflow-hidden">
    <div class="border-b border-slate-100 px-5 py-3.5">
      <h2 class="text-sm font-semibold text-slate-800">待办偏好</h2>
      <p class="mt-0.5 text-[11px] text-slate-400">
        待办列表展示方式与创建任务时的事项要求；修改后立即生效，不会改变已有任务的数据。
      </p>
    </div>

    <div class="space-y-5 px-5 py-4">
      <div>
        <span class="label">待办列表展示模式</span>
        <div class="grid gap-2 sm:grid-cols-3">
          <button
            v-for="item in DISPLAY_MODES"
            :key="item.value"
            type="button"
            class="rounded-xl border px-3 py-2.5 text-left transition"
            :class="
              mode === item.value
                ? 'border-accent bg-accent-soft/70 text-accent-strong'
                : 'border-slate-200 bg-surface-raised text-slate-600 hover:bg-slate-50'
            "
            :aria-pressed="mode === item.value"
            :disabled="busy"
            @click="chooseMode(item.value)"
          >
            <span class="flex items-center gap-1.5 text-xs font-semibold">
              <AppIcon :name="item.icon" :size="14" />
              {{ item.label }}
              <AppIcon
                v-if="mode === item.value"
                name="check"
                :size="12"
                :stroke-width="2.6"
                class="ml-auto"
              />
            </span>
            <span class="mt-1 block text-[11px] leading-4 text-slate-500">
              {{ item.description }}
            </span>
          </button>
        </div>
      </div>

      <label
        class="flex cursor-pointer items-start gap-2.5 rounded-lg border border-slate-200 bg-slate-50/60 px-3 py-2.5"
      >
        <input
          type="checkbox"
          class="mt-0.5 h-3.5 w-3.5 rounded border-slate-300 text-accent focus:ring-accent/40"
          :checked="requireGroup"
          :disabled="busy"
          @change="toggleRequireGroup"
        />
        <span class="min-w-0">
          <span class="block text-xs font-medium text-slate-700">
            创建任务时必须选择所属事项
          </span>
          <span class="mt-0.5 block text-[11px] leading-4 text-slate-400">
            开启后，新建任务（包括全局快捷添加）必须选择已有事项或新建事项；已有未归类任务不会自动创建事项，也仍可正常编辑。
          </span>
        </span>
      </label>
    </div>
  </section>
</template>
