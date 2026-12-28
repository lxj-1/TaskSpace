<script setup lang="ts">
import { computed } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import type { TimelineEntry } from "@/types/task";
import { eventDetail, eventLabel } from "@/utils/events";
import { formatShortDateTime } from "@/utils/format";

const props = withDefaults(
  defineProps<{
    entries: TimelineEntry[];
    loading?: boolean;
  }>(),
  { loading: false },
);

const emit = defineEmits<{ (e: "select-task", taskId: string): void }>();

const ordered = computed(() => [...props.entries].reverse());

function detailText(entry: TimelineEntry): string {
  return eventDetail({
    id: entry.id,
    taskId: entry.taskId ?? "",
    eventType: entry.eventType,
    payload: entry.payload,
    createdAt: entry.createdAt,
  });
}
</script>

<template>
  <div>
    <div v-if="loading && !entries.length" class="space-y-2">
      <div
        v-for="i in 4"
        :key="i"
        class="h-12 animate-pulse rounded-lg bg-surface-raised ring-1 ring-slate-200/60"
      />
    </div>

    <div v-else-if="entries.length" class="relative space-y-0">
      <div
        v-for="(entry, index) in ordered"
        :key="`${entry.source}-${entry.id}`"
        class="relative flex gap-3 pb-3"
      >
        <div class="flex w-3 shrink-0 flex-col items-center">
          <span
            class="mt-1.5 h-2 w-2 rounded-full ring-4"
            :class="
              entry.source === 'group'
                ? 'bg-violet-500 ring-violet-100'
                : 'bg-accent ring-accent-soft'
            "
          />
          <span
            v-if="index < ordered.length - 1"
            class="mt-0.5 w-px flex-1 bg-slate-200"
          />
        </div>
        <div class="min-w-0 flex-1 rounded-lg bg-slate-50/80 px-2.5 py-2">
          <div class="flex flex-wrap items-start justify-between gap-2">
            <p class="min-w-0 flex-1 break-words text-xs leading-5 text-slate-600">
              <span
                class="tag mr-1.5"
                :class="
                  entry.source === 'group'
                    ? 'bg-violet-50 text-violet-600'
                    : 'bg-accent-soft text-accent-strong'
                "
              >
                {{ entry.source === "group" ? "事项" : "任务" }}
              </span>
              <span class="font-medium text-slate-700">
                {{ eventLabel(entry.eventType) }}
              </span>
              <template v-if="entry.source === 'task' && entry.taskId">
                <span class="text-slate-400"> · </span>
                <button
                  type="button"
                  class="font-medium text-accent-strong hover:underline"
                  @click="emit('select-task', entry.taskId)"
                >
                  {{ entry.taskTitle || "查看任务" }}
                </button>
              </template>
              <span v-if="detailText(entry)" class="text-slate-400">
                · {{ detailText(entry) }}
              </span>
            </p>
            <span class="flex shrink-0 items-center gap-1 text-[10px] leading-5 text-slate-400">
              <AppIcon name="clock" :size="10" />
              {{ formatShortDateTime(entry.createdAt) }}
            </span>
          </div>
        </div>
      </div>
    </div>

    <p v-else class="rounded-lg bg-slate-50 px-3 py-3 text-xs leading-5 text-slate-400">
      暂无事项动态。事项创建、编辑以及事项内任务的创建、状态变化、备注与附件等都会记录在这里。
    </p>
  </div>
</template>
