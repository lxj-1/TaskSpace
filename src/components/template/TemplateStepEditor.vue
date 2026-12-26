<script setup lang="ts">
import { ref } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import type { StepDraft } from "@/types/template";

const props = defineProps<{
  modelValue: StepDraft[];
}>();

const emit = defineEmits<{
  (e: "update:modelValue", value: StepDraft[]): void;
}>();

const newTitle = ref("");
const addError = ref("");

let draftSeq = 0;
function nextKey(): string {
  draftSeq += 1;
  return `new-${Date.now()}-${draftSeq}`;
}

function addStep() {
  const title = newTitle.value.trim();
  if (!title) {
    addError.value = "请输入步骤标题";
    return;
  }
  if (props.modelValue.length >= 50) {
    addError.value = "模板步骤不能超过 50 个";
    return;
  }
  addError.value = "";
  emit("update:modelValue", [
    ...props.modelValue,
    { key: nextKey(), title },
  ]);
  newTitle.value = "";
}

function rename(key: string, value: string) {
  emit(
    "update:modelValue",
    props.modelValue.map((s) => (s.key === key ? { ...s, title: value } : s)),
  );
}

function move(index: number, direction: -1 | 1) {
  const target = index + direction;
  if (target < 0 || target >= props.modelValue.length) return;
  const next = [...props.modelValue];
  [next[index], next[target]] = [next[target], next[index]];
  emit("update:modelValue", next);
}

function remove(index: number) {
  emit(
    "update:modelValue",
    props.modelValue.filter((_, i) => i !== index),
  );
}
</script>

<template>
  <div>
    <span class="label">模板步骤</span>

    <div v-if="modelValue.length" class="mb-2 space-y-1.5">
      <div
        v-for="(step, index) in modelValue"
        :key="step.key"
        class="group flex items-center gap-1.5 rounded-lg border border-slate-200 bg-surface-raised px-2 py-1.5 focus-within:border-accent/40"
      >
        <span
          class="flex h-5 w-5 shrink-0 items-center justify-center rounded-md bg-slate-100 text-[11px] font-semibold text-slate-500"
        >
          {{ index + 1 }}
        </span>
        <input
          class="min-w-0 flex-1 bg-transparent text-sm text-slate-700 placeholder:text-slate-400 focus:outline-none"
          type="text"
          maxlength="200"
          :value="step.title"
          placeholder="步骤标题"
          @input="rename(step.key, ($event.target as HTMLInputElement).value)"
        />
        <div class="flex shrink-0 items-center gap-0.5">
          <button
            class="btn-icon !h-6 !w-6"
            type="button"
            title="上移"
            :disabled="index === 0"
            @click="move(index, -1)"
          >
            <AppIcon name="arrow-up" :size="13" />
          </button>
          <button
            class="btn-icon !h-6 !w-6"
            type="button"
            title="下移"
            :disabled="index === modelValue.length - 1"
            @click="move(index, 1)"
          >
            <AppIcon name="arrow-down" :size="13" />
          </button>
          <button
            class="btn-icon !h-6 !w-6 hover:!bg-rose-50 hover:!text-rose-600"
            type="button"
            title="删除步骤"
            @click="remove(index)"
          >
            <AppIcon name="trash" :size="13" />
          </button>
        </div>
      </div>
    </div>

    <p v-else class="mb-2 rounded-lg border border-dashed border-slate-200 px-3 py-3 text-xs text-slate-400">
      还没有步骤。可以在下方逐个添加，创建待办时会按顺序复制到任务中。
    </p>

    <form class="flex items-center gap-1.5" @submit.prevent="addStep">
      <input
        v-model="newTitle"
        class="input py-1.5 text-sm"
        type="text"
        maxlength="200"
        placeholder="输入新步骤标题，按 Enter 添加…"
        @input="addError = ''"
      />
      <button class="btn-secondary shrink-0 py-1.5" type="submit">
        <AppIcon name="plus" :size="14" />
        添加步骤
      </button>
    </form>
    <p v-if="addError" class="mt-1 text-[11px] text-rose-600">{{ addError }}</p>
  </div>
</template>
