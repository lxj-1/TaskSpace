<script setup lang="ts">
import Modal from "./Modal.vue";

withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    message: string;
    confirmText?: string;
    cancelText?: string;
    danger?: boolean;
    busy?: boolean;
  }>(),
  {
    confirmText: "确认",
    cancelText: "取消",
    danger: false,
    busy: false,
  },
);

const emit = defineEmits<{
  (e: "confirm"): void;
  (e: "cancel"): void;
}>();
</script>

<template>
  <Modal
    :open="open"
    :title="title"
    width="400px"
    :close-on-backdrop="!busy"
    @close="!busy && emit('cancel')"
  >
    <p class="whitespace-pre-line text-sm leading-6 text-slate-600">
      {{ message }}
    </p>
    <template #footer>
      <button
        class="btn-secondary"
        type="button"
        :disabled="busy"
        @click="emit('cancel')"
      >
        {{ cancelText }}
      </button>
      <button
        :class="danger ? 'btn-danger' : 'btn-primary'"
        type="button"
        :disabled="busy"
        @click="emit('confirm')"
      >
        {{ busy ? "处理中…" : confirmText }}
      </button>
    </template>
  </Modal>
</template>
