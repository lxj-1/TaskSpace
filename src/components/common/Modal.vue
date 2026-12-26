<script setup lang="ts">
import { onBeforeUnmount, onMounted } from "vue";
import AppIcon from "./AppIcon.vue";

const props = withDefaults(
  defineProps<{
    open: boolean;
    title: string;
    width?: string;
    closeOnBackdrop?: boolean;
  }>(),
  { width: "460px", closeOnBackdrop: true },
);

const emit = defineEmits<{ (e: "close"): void }>();

function onKeydown(e: KeyboardEvent) {
  if (!props.open) return;
  if (e.key === "Escape") {
    e.stopPropagation();
    emit("close");
  }
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <Teleport to="body">
    <Transition name="fade">
      <div
        v-if="open"
        class="scroll-area fixed inset-0 z-40 flex items-start justify-center overflow-y-auto bg-overlay/40 px-4 pb-12 pt-[8vh] backdrop-blur-[2px]"
        @mousedown.self="closeOnBackdrop && emit('close')"
      >
        <div
          class="w-full rounded-2xl bg-surface-raised shadow-2xl ring-1 ring-slate-200/80"
          :style="{ maxWidth: width }"
          role="dialog"
          aria-modal="true"
          :aria-label="title"
        >
          <div
            class="flex items-center justify-between gap-4 border-b border-slate-100 px-5 py-3.5"
          >
            <h3 class="text-base font-semibold text-slate-800">{{ title }}</h3>
            <button
              class="btn-icon"
              type="button"
              aria-label="关闭"
              @click="emit('close')"
            >
              <AppIcon name="x" :size="18" />
            </button>
          </div>
          <div class="px-5 py-4">
            <slot />
          </div>
          <div
            v-if="$slots.footer"
            class="flex items-center justify-end gap-2 border-t border-slate-100 px-5 py-3"
          >
            <slot name="footer" />
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>
