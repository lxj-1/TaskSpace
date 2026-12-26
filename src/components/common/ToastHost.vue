<script setup lang="ts">
import { uiStore } from "@/stores/ui";
import AppIcon from "./AppIcon.vue";

const kindClass: Record<string, string> = {
  success: "text-emerald-500",
  error: "text-rose-500",
  info: "text-sky-400",
};

const kindIcon: Record<string, string> = {
  success: "check-circle",
  error: "alert",
  info: "info",
};
</script>

<template>
  <Teleport to="body">
    <div
      class="pointer-events-none fixed bottom-5 right-5 z-50 flex w-80 flex-col gap-2"
    >
      <TransitionGroup name="fade">
        <div
          v-for="toast in uiStore.state.toasts"
          :key="toast.id"
          class="pointer-events-auto flex items-start gap-2.5 rounded-xl bg-overlay/95 px-3.5 py-3 text-sm text-white shadow-xl"
        >
          <AppIcon
            :name="kindIcon[toast.kind]"
            :size="18"
            :class="['mt-0.5', kindClass[toast.kind]]"
          />
          <p class="flex-1 whitespace-pre-line leading-5">{{ toast.message }}</p>
          <button
            class="mt-0.5 text-slate-400 transition hover:text-white"
            type="button"
            aria-label="关闭提示"
            @click="uiStore.dismissToast(toast.id)"
          >
            <AppIcon name="x" :size="15" />
          </button>
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>
