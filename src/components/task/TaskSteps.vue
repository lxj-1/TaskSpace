<script setup lang="ts">
import { computed, ref } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { taskStore } from "@/stores/task";
import type { TaskStep } from "@/types/task";

const steps = computed<TaskStep[]>(() => taskStore.state.detail?.steps ?? []);
const completedCount = computed(() => steps.value.filter((s) => s.isCompleted).length);
const percent = computed(() =>
  steps.value.length ? Math.round((completedCount.value / steps.value.length) * 100) : 0,
);

const newTitle = ref("");
const addError = ref("");
const editingId = ref<string | null>(null);
const editTitle = ref("");
const editError = ref("");
const busy = ref(false);

async function addStep() {
  const title = newTitle.value.trim();
  if (!title) {
    addError.value = "请输入步骤标题";
    return;
  }
  addError.value = "";
  const task = taskStore.state.detail?.task;
  if (!task) return;
  busy.value = true;
  const ok = await taskStore.addStep(task.id, title);
  busy.value = false;
  if (ok) newTitle.value = "";
}

function startEdit(step: TaskStep) {
  editingId.value = step.id;
  editTitle.value = step.title;
  editError.value = "";
}

function cancelEdit() {
  editingId.value = null;
  editError.value = "";
}

async function saveEdit(step: TaskStep) {
  const title = editTitle.value.trim();
  if (!title) {
    editError.value = "步骤标题不能为空";
    return;
  }
  editError.value = "";
  const ok = await taskStore.updateStep(step.id, title);
  if (ok) editingId.value = null;
}

async function removeStep(step: TaskStep) {
  await taskStore.deleteStep(step.id);
  if (editingId.value === step.id) editingId.value = null;
}
</script>

<template>
  <section>
    <div class="mb-2 flex items-center justify-between">
      <h3 class="section-title">
        执行步骤
        <span v-if="steps.length" class="ml-1 font-medium normal-case tracking-normal text-slate-400">
          {{ completedCount }}/{{ steps.length }}
        </span>
      </h3>
      <span v-if="steps.length" class="text-[11px] text-slate-400">{{ percent }}%</span>
    </div>

    <div v-if="steps.length" class="mb-3 h-1.5 overflow-hidden rounded-full bg-slate-100">
      <div
        class="h-full rounded-full bg-emerald-500 transition-all duration-300"
        :style="{ width: percent + '%' }"
      />
    </div>

    <div v-if="steps.length" class="space-y-1">
      <div
        v-for="(step, index) in steps"
        :key="step.id"
        class="group flex items-start gap-2 rounded-lg px-1.5 py-1.5 transition hover:bg-slate-50"
      >
        <button
          type="button"
          class="mt-0.5 flex h-[17px] w-[17px] shrink-0 items-center justify-center rounded border transition"
          :class="
            step.isCompleted
              ? 'border-emerald-500 bg-emerald-500 text-surface-raised'
              : 'border-slate-300 bg-surface-raised text-transparent hover:border-accent hover:text-accent'
          "
          :title="step.isCompleted ? '取消完成' : '完成步骤'"
          @click="taskStore.toggleStep(step.id, !step.isCompleted)"
        >
          <AppIcon name="check" :size="11" :stroke-width="2.8" />
        </button>

        <div class="min-w-0 flex-1">
          <template v-if="editingId === step.id">
            <div class="flex items-center gap-1.5">
              <input
                v-model="editTitle"
                class="input py-1 text-sm"
                maxlength="200"
                @keydown.enter.prevent="saveEdit(step)"
                @keydown.esc.prevent="cancelEdit"
              />
              <button class="btn-icon !text-emerald-600" title="保存" @click="saveEdit(step)">
                <AppIcon name="check" :size="15" />
              </button>
              <button class="btn-icon" title="取消" @click="cancelEdit">
                <AppIcon name="x" :size="15" />
              </button>
            </div>
            <p v-if="editError" class="mt-1 text-[11px] text-rose-600">{{ editError }}</p>
          </template>
          <template v-else>
            <p
              class="break-words text-sm leading-5"
              :class="step.isCompleted ? 'text-slate-400 line-through' : 'text-slate-700'"
            >
              {{ step.title }}
            </p>
          </template>
        </div>

        <div
          v-if="editingId !== step.id"
          class="flex shrink-0 items-center gap-0.5 opacity-0 transition group-hover:opacity-100"
        >
          <button
            class="btn-icon !h-6 !w-6"
            type="button"
            title="上移"
            :disabled="index === 0"
            @click="taskStore.moveStep(step.id, -1)"
          >
            <AppIcon name="arrow-up" :size="13" />
          </button>
          <button
            class="btn-icon !h-6 !w-6"
            type="button"
            title="下移"
            :disabled="index === steps.length - 1"
            @click="taskStore.moveStep(step.id, 1)"
          >
            <AppIcon name="arrow-down" :size="13" />
          </button>
          <button
            class="btn-icon !h-6 !w-6"
            type="button"
            title="编辑步骤"
            @click="startEdit(step)"
          >
            <AppIcon name="edit" :size="13" />
          </button>
          <button
            class="btn-icon !h-6 !w-6 hover:!bg-rose-50 hover:!text-rose-600"
            type="button"
            title="删除步骤"
            @click="removeStep(step)"
          >
            <AppIcon name="trash" :size="13" />
          </button>
        </div>
      </div>
    </div>

    <p v-else class="mb-2 text-xs text-slate-400">
      还没有步骤。把复杂待办拆成可执行的小步骤，执行时逐个勾选。
    </p>

    <form class="mt-2 flex items-center gap-1.5" @submit.prevent="addStep">
      <input
        v-model="newTitle"
        class="input py-1.5 text-sm"
        type="text"
        maxlength="200"
        placeholder="添加步骤…"
        @input="addError = ''"
      />
      <button class="btn-secondary shrink-0 py-1.5" type="submit" :disabled="busy">
        <AppIcon name="plus" :size="14" />
        添加
      </button>
    </form>
    <p v-if="addError" class="mt-1 text-[11px] text-rose-600">{{ addError }}</p>
  </section>
</template>
