<script setup lang="ts">
import AppIcon from "@/components/common/AppIcon.vue";
import type { TaskTemplate } from "@/types/template";
import { formatShortDateTime } from "@/utils/format";

defineProps<{
  templates: TaskTemplate[];
  selectedId: string | null;
  loading?: boolean;
}>();

const emit = defineEmits<{
  (e: "select", id: string): void;
  (e: "create"): void;
}>();
</script>

<template>
  <div class="card flex flex-col overflow-hidden">
    <div class="flex items-center justify-between border-b border-slate-100 px-3.5 py-3">
      <div>
        <p class="text-sm font-semibold text-slate-700">全部模板</p>
        <p class="text-[11px] text-slate-400">共 {{ templates.length }} 个</p>
      </div>
      <button class="btn-primary !px-2.5 !py-1.5 !text-xs" type="button" @click="emit('create')">
        <AppIcon name="plus" :size="14" />
        新建模板
      </button>
    </div>

    <div class="scroll-area max-h-[calc(100vh-190px)] space-y-1 overflow-y-auto p-2">
      <div v-if="loading && !templates.length" class="space-y-2 p-1">
        <div v-for="i in 3" :key="i" class="h-16 animate-pulse rounded-lg bg-slate-100" />
      </div>

      <button
        v-for="tpl in templates"
        :key="tpl.id"
        type="button"
        class="block w-full rounded-lg px-2.5 py-2.5 text-left transition"
        :class="
          tpl.id === selectedId
            ? 'bg-accent-soft ring-1 ring-accent/30'
            : 'hover:bg-slate-50'
        "
        @click="emit('select', tpl.id)"
      >
        <div class="flex items-start justify-between gap-2">
          <p
            class="line-clamp-1 text-sm font-medium"
            :class="tpl.id === selectedId ? 'text-accent-strong' : 'text-slate-700'"
          >
            {{ tpl.name }}
          </p>
          <span class="tag shrink-0 bg-surface-raised/80 text-slate-500 ring-1 ring-slate-200">
            {{ tpl.steps.length }} 步
          </span>
        </div>
        <p v-if="tpl.description" class="mt-0.5 line-clamp-1 text-xs text-slate-400">
          {{ tpl.description }}
        </p>
        <p class="mt-1 text-[11px] text-slate-400">
          更新于 {{ formatShortDateTime(tpl.updatedAt) }}
        </p>
      </button>

      <p
        v-if="!templates.length && !loading"
        class="px-2 py-8 text-center text-xs leading-5 text-slate-400"
      >
        还没有模板。<br />把常做的流程保存为模板，下次一键生成带步骤的待办。
      </p>
    </div>
  </div>
</template>
