<script setup lang="ts">
import { computed, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { taskStore } from "@/stores/task";
import type { TaskNote } from "@/types/task";
import { formatDateTime } from "@/utils/format";

const notes = computed<TaskNote[]>(() => taskStore.state.detail?.notes ?? []);
const taskId = computed(() => taskStore.state.detail?.task.id ?? null);

const newContent = ref("");
const addError = ref("");
const adding = ref(false);

const editingId = ref<string | null>(null);
const editContent = ref("");
const editError = ref("");
const savingEdit = ref(false);

watch(taskId, () => {
  newContent.value = "";
  addError.value = "";
  editingId.value = null;
});

async function addNote() {
  const content = newContent.value.trim();
  if (!content) {
    addError.value = "请输入说明内容";
    return;
  }
  if (!taskId.value || adding.value) return;
  addError.value = "";
  adding.value = true;
  const ok = await taskStore.addNote(taskId.value, content);
  adding.value = false;
  if (ok) newContent.value = "";
}

function startEdit(note: TaskNote) {
  editingId.value = note.id;
  editContent.value = note.content;
  editError.value = "";
}

function cancelEdit() {
  editingId.value = null;
  editError.value = "";
}

async function saveEdit(note: TaskNote) {
  const content = editContent.value.trim();
  if (!content) {
    editError.value = "说明内容不能为空";
    return;
  }
  if (savingEdit.value) return;
  editError.value = "";
  savingEdit.value = true;
  const ok = await taskStore.updateNote(note.id, content);
  savingEdit.value = false;
  if (ok) editingId.value = null;
}

async function removeNote(note: TaskNote) {
  await taskStore.deleteNote(note.id);
  if (editingId.value === note.id) editingId.value = null;
}
</script>

<template>
  <section>
    <div class="mb-2 flex items-center justify-between">
      <h3 class="section-title">
        过程记录
        <span v-if="notes.length" class="ml-1 font-medium normal-case tracking-normal text-slate-400">
          {{ notes.length }}
        </span>
      </h3>
      <span class="text-[11px] text-slate-400">按时间线排列</span>
    </div>

    <div v-if="notes.length" class="mb-3 space-y-0">
      <div
        v-for="(note, index) in notes"
        :key="note.id"
        class="group relative flex gap-2.5 pb-3"
      >
        <!-- 时间线 -->
        <div class="flex w-3 shrink-0 flex-col items-center">
          <span class="mt-1.5 h-2 w-2 rounded-full bg-accent ring-4 ring-accent-soft" />
          <span
            v-if="index < notes.length - 1"
            class="mt-0.5 w-px flex-1 bg-slate-200"
          />
        </div>

        <div class="min-w-0 flex-1 rounded-lg bg-slate-50/80 px-2.5 py-2">
          <div class="mb-1 flex items-center justify-between gap-2">
            <div class="flex items-center gap-1.5 text-[11px] text-slate-400">
              <span>{{ formatDateTime(note.createdAt) }}</span>
              <span
                v-if="note.updatedAt > note.createdAt"
                class="rounded bg-slate-200/70 px-1 py-px text-[10px] text-slate-500"
              >
                已编辑
              </span>
            </div>
            <div
              v-if="editingId !== note.id"
              class="flex shrink-0 items-center gap-0.5 opacity-0 transition group-hover:opacity-100"
            >
              <button
                class="btn-icon !h-6 !w-6"
                type="button"
                title="编辑记录"
                @click="startEdit(note)"
              >
                <AppIcon name="edit" :size="13" />
              </button>
              <button
                class="btn-icon !h-6 !w-6 hover:!bg-rose-50 hover:!text-rose-600"
                type="button"
                title="删除记录"
                @click="removeNote(note)"
              >
                <AppIcon name="trash" :size="13" />
              </button>
            </div>
          </div>

          <template v-if="editingId === note.id">
            <textarea
              v-model="editContent"
              class="input min-h-[72px] resize-y bg-surface-raised leading-5"
              maxlength="20000"
            />
            <p v-if="editError" class="mt-1 text-[11px] text-rose-600">{{ editError }}</p>
            <div class="mt-1.5 flex justify-end gap-1.5">
              <button class="btn-secondary !px-2 !py-1 !text-xs" type="button" @click="cancelEdit">
                取消
              </button>
              <button
                class="btn-primary !px-2 !py-1 !text-xs"
                type="button"
                :disabled="savingEdit"
                @click="saveEdit(note)"
              >
                {{ savingEdit ? "保存中…" : "保存" }}
              </button>
            </div>
          </template>
          <p v-else class="whitespace-pre-wrap break-words text-sm leading-5 text-slate-700">
            {{ note.content }}
          </p>
        </div>
      </div>
    </div>

    <p v-else class="mb-2 text-xs leading-5 text-slate-400">
      还没有过程记录。执行中的关键动作、排查思路和阶段结论都可以记在这里。
    </p>

    <div class="rounded-lg border border-slate-200 bg-surface-raised p-2">
      <textarea
        v-model="newContent"
        class="w-full resize-y bg-transparent text-sm leading-5 text-slate-800 placeholder:text-slate-400 focus:outline-none"
        rows="2"
        maxlength="20000"
        placeholder="添加一条过程记录…"
        @input="addError = ''"
      />
      <div class="mt-1 flex items-center justify-between">
        <span class="text-[11px] text-rose-600">{{ addError }}</span>
        <button
          class="btn-primary !px-2.5 !py-1 !text-xs"
          type="button"
          :disabled="adding"
          @click="addNote"
        >
          <AppIcon name="plus" :size="13" />
          {{ adding ? "添加中…" : "添加记录" }}
        </button>
      </div>
    </div>
  </section>
</template>
