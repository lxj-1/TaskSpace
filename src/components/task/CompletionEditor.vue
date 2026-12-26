<script setup lang="ts">
import { ref, watch } from "vue";

const props = withDefaults(
  defineProps<{
    mode: "complete" | "edit";
    initialNote: string;
    busy?: boolean;
  }>(),
  { busy: false },
);

const emit = defineEmits<{
  (e: "submit", note: string): void;
  (e: "cancel"): void;
}>();

const note = ref(props.initialNote);

watch(
  () => props.initialNote,
  (value) => {
    note.value = value;
  },
);
</script>

<template>
  <div>
    <label class="label" :for="mode === 'complete' ? 'complete-note' : 'edit-complete-note'">
      {{ mode === "complete" ? "完成说明（可选）" : "完成说明" }}
    </label>
    <textarea
      :id="mode === 'complete' ? 'complete-note' : 'edit-complete-note'"
      v-model="note"
      class="input resize-y leading-5"
      :class="mode === 'complete' ? 'min-h-[72px]' : 'min-h-[84px]'"
      maxlength="20000"
      :placeholder="
        mode === 'complete'
          ? '这次任务的结果、结论、产出物或可复用的经验…'
          : '补充或修改完成说明…'
      "
    />
    <div class="mt-2 flex items-center justify-end gap-2">
      <button
        v-if="mode === 'complete'"
        class="btn-secondary"
        type="button"
        :disabled="busy"
        @click="emit('cancel')"
      >
        取消
      </button>
      <button
        class="btn-primary"
        type="button"
        :disabled="busy"
        @click="emit('submit', note)"
      >
        {{ busy ? "保存中…" : mode === "complete" ? "确认完成" : "保存完成说明" }}
      </button>
    </div>
  </div>
</template>
