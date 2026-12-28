<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";

import AppIcon from "@/components/common/AppIcon.vue";
import ConfirmDialog from "@/components/common/ConfirmDialog.vue";
import Modal from "@/components/common/Modal.vue";
import { errorMessage } from "@/services/apiError";
import { taskApi } from "@/services/taskApi";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { Attachment, TaskNote } from "@/types/task";
import { formatDateTime } from "@/utils/format";
import AttachmentItem from "./AttachmentItem.vue";

const notes = computed<TaskNote[]>(() => taskStore.state.detail?.notes ?? []);
const taskId = computed(() => taskStore.state.detail?.task.id ?? null);
const allAttachments = computed<Attachment[]>(
  () => taskStore.state.detail?.attachments ?? [],
);
const wsId = computed(() => workspaceStore.state.activeId);

const newContent = ref("");
const addError = ref("");
const adding = ref(false);

const editingId = ref<string | null>(null);
const editContent = ref("");
const editError = ref("");
const savingEdit = ref(false);

const uploadingNoteId = ref<string | null>(null);
const dragNoteId = ref<string | null>(null);
const dragActive = ref(false);
let unlistenDrag: UnlistenFn | null = null;

const previewOpen = ref(false);
const previewLoading = ref(false);
const previewData = ref<{ src: string; name: string } | null>(null);

const removeTarget = ref<Attachment | null>(null);
const removing = ref(false);

watch(taskId, () => {
  newContent.value = "";
  addError.value = "";
  editingId.value = null;
  uploadingNoteId.value = null;
  previewOpen.value = false;
  previewData.value = null;
  removeTarget.value = null;
});

function noteAttachments(noteId: string): Attachment[] {
  return allAttachments.value.filter((a) => a.noteId === noteId);
}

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

async function uploadToNote(noteId: string, paths: string[]) {
  if (!paths.length || uploadingNoteId.value) return;
  uploadingNoteId.value = noteId;
  try {
    await taskStore.addAttachments(noteId, paths);
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    uploadingNoteId.value = null;
  }
}

async function pickAttachments(note: TaskNote) {
  if (uploadingNoteId.value) return;
  try {
    const selected = await open({
      title: "选择附件",
      multiple: true,
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    if (!paths.length) return;
    await uploadToNote(note.id, paths);
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  }
}

/** 根据拖放位置（物理像素）找到鼠标下方的过程记录卡片 */
function noteAtPosition(position: { x: number; y: number }): string | null {
  const scale = window.devicePixelRatio || 1;
  const el = document
    .elementFromPoint(position.x / scale, position.y / scale)
    ?.closest("[data-note-drop-id]");
  return el?.getAttribute("data-note-drop-id") ?? null;
}

onMounted(async () => {
  try {
    unlistenDrag = await getCurrentWebview().onDragDropEvent((event) => {
      const payload = event.payload;
      if (payload.type === "enter" || payload.type === "over") {
        dragActive.value = true;
        dragNoteId.value = noteAtPosition(payload.position);
      } else if (payload.type === "drop") {
        const targetId = noteAtPosition(payload.position);
        dragActive.value = false;
        dragNoteId.value = null;
        if (payload.paths.length) {
          // 未精确命中卡片时，仅有一条记录则默认添加到该记录
          const fallback = notes.value.length === 1 ? notes.value[0].id : null;
          const noteId = targetId ?? fallback;
          if (noteId) void uploadToNote(noteId, payload.paths);
        }
      } else {
        dragActive.value = false;
        dragNoteId.value = null;
      }
    });
  } catch {
    // 拖放事件不可用时仍可通过「添加附件」按钮选择文件
  }
});

onBeforeUnmount(() => {
  unlistenDrag?.();
});

async function openPreview(att: Attachment) {
  if (!wsId.value || previewLoading.value) return;
  previewLoading.value = true;
  try {
    const result = await taskApi.previewAttachment(wsId.value, att.id);
    previewData.value = { src: result.dataUrl, name: att.originalName };
    previewOpen.value = true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    previewLoading.value = false;
  }
}

async function confirmRemoveAttachment() {
  const target = removeTarget.value;
  if (!target || removing.value) return;
  removing.value = true;
  const ok = await taskStore.deleteAttachment(target.id);
  removing.value = false;
  if (ok) removeTarget.value = null;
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
      <span class="text-[11px] text-slate-400">
        {{ dragActive ? "拖放文件到一条记录即可添加附件" : "按时间线排列 · 支持图片与文件附件" }}
      </span>
    </div>

    <div v-if="notes.length" class="mb-3 space-y-0">
      <div
        v-for="(note, index) in notes"
        :key="note.id"
        class="group relative flex gap-2.5 rounded-lg pb-3 transition"
        :class="
          dragActive && dragNoteId === note.id
            ? 'bg-accent-soft/60 ring-2 ring-accent/50'
            : ''
        "
        :data-note-drop-id="note.id"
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
                title="添加附件"
                :disabled="uploadingNoteId === note.id"
                @click="pickAttachments(note)"
              >
                <AppIcon name="paperclip" :size="13" />
              </button>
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

          <!-- 附件列表 -->
          <div
            v-if="noteAttachments(note.id).length"
            class="mt-2 space-y-1"
          >
            <AttachmentItem
              v-for="att in noteAttachments(note.id)"
              :key="att.id"
              :attachment="att"
              @preview="openPreview"
              @remove="removeTarget = att"
            />
          </div>
          <button
            class="mt-1.5 inline-flex items-center gap-1 text-[11px] text-slate-400 transition hover:text-accent-strong"
            type="button"
            :disabled="uploadingNoteId === note.id"
            @click="pickAttachments(note)"
          >
            <AppIcon name="paperclip" :size="12" />
            {{ uploadingNoteId === note.id ? "正在添加附件…" : "添加附件" }}
          </button>
        </div>
      </div>
    </div>

    <p v-else class="mb-2 text-xs leading-5 text-slate-400">
      还没有过程记录。执行中的关键动作、排查思路和阶段结论都可以记在这里；记录添加后可以附带图片或文件。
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

    <Modal
      :open="previewOpen"
      :title="previewData?.name ?? '图片预览'"
      width="760px"
      @close="previewOpen = false"
    >
      <div class="flex items-center justify-center rounded-lg bg-slate-100 p-2">
        <img
          v-if="previewData"
          :src="previewData.src"
          :alt="previewData.name"
          class="max-h-[70vh] max-w-full rounded object-contain"
        />
      </div>
    </Modal>

    <ConfirmDialog
      :open="removeTarget !== null"
      title="删除附件"
      :message="`确定删除附件「${removeTarget?.originalName ?? ''}」吗？\n删除后将同时移除工作空间内的附件文件，且无法恢复。`"
      confirm-text="删除附件"
      danger
      :busy="removing"
      @confirm="confirmRemoveAttachment"
      @cancel="removeTarget = null"
    />
  </section>
</template>
