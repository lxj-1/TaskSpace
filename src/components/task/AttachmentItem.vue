<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { errorMessage } from "@/services/apiError";
import { taskApi } from "@/services/taskApi";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { Attachment } from "@/types/task";

const props = defineProps<{ attachment: Attachment }>();
const emit = defineEmits<{
  (e: "preview", attachment: Attachment): void;
  (e: "remove", attachment: Attachment): void;
}>();

const wsId = computed(() => workspaceStore.state.activeId);
const isImage = computed(() => props.attachment.mimeType.startsWith("image/"));
const thumb = ref<string | null>(null);
const thumbFailed = ref(false);

async function loadThumb(): Promise<void> {
  thumb.value = null;
  thumbFailed.value = false;
  if (!isImage.value || !props.attachment.fileExists || !wsId.value) return;
  try {
    const result = await taskApi.previewAttachment(wsId.value, props.attachment.id);
    thumb.value = result.dataUrl;
  } catch {
    thumbFailed.value = true;
  }
}

onMounted(() => {
  void loadThumb();
});

watch(
  () => [props.attachment.id, props.attachment.fileExists] as const,
  () => {
    void loadThumb();
  },
);

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(2)} MB`;
}

async function openAttachment(): Promise<void> {
  if (!wsId.value) return;
  try {
    await taskApi.openAttachment(wsId.value, props.attachment.id);
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  }
}

async function revealAttachment(): Promise<void> {
  if (!wsId.value) return;
  try {
    await taskApi.revealAttachment(wsId.value, props.attachment.id);
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  }
}
</script>

<template>
  <div
    class="flex items-center gap-2 rounded-lg border border-slate-200 bg-surface-raised px-2 py-1.5"
    :class="!attachment.fileExists ? 'border-amber-200 bg-amber-50/40' : ''"
  >
    <button
      v-if="isImage && thumb"
      type="button"
      class="h-10 w-10 shrink-0 overflow-hidden rounded-md border border-slate-200 bg-slate-50"
      title="预览图片"
      @click="emit('preview', attachment)"
    >
      <img :src="thumb" :alt="attachment.originalName" class="h-full w-full object-cover" />
    </button>
    <button
      v-else-if="isImage && !thumbFailed"
      type="button"
      class="flex h-10 w-10 shrink-0 items-center justify-center rounded-md border border-slate-200 bg-slate-50 text-slate-400"
      title="预览图片"
      @click="emit('preview', attachment)"
    >
      <AppIcon name="image" :size="16" />
    </button>
    <div
      v-else
      class="flex h-10 w-10 shrink-0 items-center justify-center rounded-md border border-slate-200 bg-slate-50 text-slate-400"
    >
      <AppIcon name="file" :size="16" />
    </div>

    <div class="min-w-0 flex-1">
      <p class="truncate text-xs font-medium text-slate-700" :title="attachment.originalName">
        {{ attachment.originalName }}
      </p>
      <p class="mt-0.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[10px] text-slate-400">
        <span>{{ formatSize(attachment.fileSize) }}</span>
        <span>·</span>
        <span class="truncate">{{ attachment.mimeType }}</span>
        <span v-if="!attachment.fileExists" class="tag bg-amber-50 text-amber-700">
          文件缺失
        </span>
      </p>
    </div>

    <div class="flex shrink-0 items-center gap-0.5">
      <button
        v-if="isImage && attachment.fileExists"
        class="btn-icon !h-6 !w-6"
        type="button"
        title="预览图片"
        @click="emit('preview', attachment)"
      >
        <AppIcon name="eye" :size="13" />
      </button>
      <button
        v-if="attachment.fileExists"
        class="btn-icon !h-6 !w-6"
        type="button"
        title="打开附件"
        @click="openAttachment"
      >
        <AppIcon name="external" :size="13" />
      </button>
      <button
        v-if="attachment.fileExists"
        class="btn-icon !h-6 !w-6"
        type="button"
        title="在文件管理器中定位"
        @click="revealAttachment"
      >
        <AppIcon name="folder" :size="13" />
      </button>
      <button
        class="btn-icon !h-6 !w-6 hover:!bg-rose-50 hover:!text-rose-600"
        type="button"
        title="删除附件"
        @click="emit('remove', attachment)"
      >
        <AppIcon name="trash" :size="13" />
      </button>
    </div>
  </div>
</template>
