<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { errorMessage, toApiError } from "@/services/apiError";
import { settingsApi } from "@/services/settingsApi";
import { uiStore } from "@/stores/ui";
import type { ShortcutStatus } from "@/types/appearance";

const status = ref<ShortcutStatus | null>(null);
const enabled = ref(true);
const shortcutInput = ref("");
const loading = ref(true);
const saving = ref(false);
const recording = ref(false);
const error = ref("");
const loadError = ref("");

const defaultShortcut = computed(() => {
  if (typeof navigator === "undefined") return "Ctrl+Shift+Space";
  const platform = `${navigator.platform ?? ""} ${navigator.userAgent ?? ""}`;
  return /mac/i.test(platform) ? "Command+Shift+Space" : "Ctrl+Shift+Space";
});

const isDefaultShortcut = computed(
  () => shortcutInput.value.trim() === defaultShortcut.value,
);

const statusText = computed(() => {
  const s = status.value;
  if (!s) return "";
  if (!s.enabled) return "已停用：全局快捷键未启用，快捷键不会触发快速添加窗口。";
  if (s.registered) return `已生效：在任意应用中按 ${s.shortcut} 唤起快速添加窗口。`;
  return `未生效：${s.error ?? "快捷键注册失败，可能已被系统或其他应用占用。"}`;
});

function applyStatus(next: ShortcutStatus): void {
  status.value = next;
  enabled.value = next.enabled;
  shortcutInput.value = next.shortcut;
}

async function load(): Promise<void> {
  loading.value = true;
  loadError.value = "";
  try {
    applyStatus(await settingsApi.globalShortcutStatus());
  } catch (err) {
    loadError.value = errorMessage(err);
  } finally {
    loading.value = false;
  }
}

async function save(nextEnabled: boolean, shortcut: string): Promise<boolean> {
  if (saving.value) return false;
  error.value = "";
  saving.value = true;
  try {
    const updated = await settingsApi.updateGlobalShortcut({
      enabled: nextEnabled,
      shortcut,
    });
    applyStatus(updated);
    if (updated.enabled && !updated.registered) {
      uiStore.toast.error(updated.error ?? "快捷键注册失败，请更换快捷键");
    } else {
      uiStore.toast.success(
        updated.enabled ? "全局快捷键已保存并生效" : "全局快捷键已停用",
      );
    }
    return true;
  } catch (err) {
    error.value = toApiError(err).message;
    uiStore.toast.error(error.value);
    return false;
  } finally {
    saving.value = false;
  }
}

async function toggleEnabled(): Promise<void> {
  const next = !enabled.value;
  const shortcut = shortcutInput.value.trim() || status.value?.shortcut || "";
  await save(next, shortcut);
}

async function saveShortcut(): Promise<void> {
  const value = shortcutInput.value.trim();
  if (!value) {
    error.value = "请输入快捷键组合，例如 Ctrl+Shift+Space";
    return;
  }
  if (!value.includes("+")) {
    error.value = "快捷键需包含修饰键与主键，例如 Ctrl+Shift+Space";
    return;
  }
  await save(enabled.value, value);
}

async function resetDefault(): Promise<void> {
  if (recording.value) stopRecording();
  shortcutInput.value = defaultShortcut.value;
  await save(true, defaultShortcut.value);
}

// ---- 快捷键录制 ----
function stopRecording(): void {
  recording.value = false;
  window.removeEventListener("keydown", onRecordKeydown, true);
}

function modifierPrefix(e: KeyboardEvent): string[] {
  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");
  return mods;
}

function mainKeyName(key: string): string | null {
  if (key === " ") return "Space";
  if (key === "Enter") return "Enter";
  if (key === "Tab") return "Tab";
  if (/^[a-z0-9]$/i.test(key)) return key.toUpperCase();
  if (/^F([1-9]|1[0-2])$/.test(key)) return key;
  return null;
}

function onRecordKeydown(e: KeyboardEvent): void {
  if (!recording.value) return;
  // 录制期间拦截所有按键，避免触发页面其他快捷键
  e.preventDefault();
  e.stopPropagation();
  if (e.key === "Escape") {
    stopRecording();
    return;
  }
  const mods = modifierPrefix(e);
  const main = mainKeyName(e.key);
  // 仅按下修饰键时继续等待主键
  if (!main) return;
  if (!mods.length) {
    error.value = "快捷键至少需要包含一个修饰键（Ctrl / Alt / Shift / Super）";
    return;
  }
  error.value = "";
  shortcutInput.value = [...mods, main].join("+");
  stopRecording();
  void saveShortcut();
}

function startRecording(): void {
  if (saving.value) return;
  error.value = "";
  recording.value = true;
  window.addEventListener("keydown", onRecordKeydown, true);
}

onMounted(() => {
  void load();
});

onBeforeUnmount(() => {
  stopRecording();
});
</script>

<template>
  <section class="card overflow-hidden">
    <div
      class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-100 px-5 py-3.5"
    >
      <div>
        <h2 class="flex items-center gap-2 text-sm font-semibold text-slate-800">
          <AppIcon name="keyboard" :size="16" class="text-accent-strong" />
          全局快捷添加
        </h2>
        <p class="mt-0.5 text-[11px] text-slate-400">
          在任意应用中通过系统级快捷键唤起独立的快速添加窗口；主窗口关闭到托盘时依然有效。
        </p>
      </div>
      <button
        class="btn-secondary !py-1.5 !text-xs"
        type="button"
        :disabled="saving || loading || isDefaultShortcut"
        @click="resetDefault"
      >
        <AppIcon name="rotate" :size="13" />
        恢复默认
      </button>
    </div>

    <div class="space-y-4 px-5 py-4">
      <div
        v-if="loading"
        class="flex items-center gap-2 text-xs text-slate-400"
      >
        <div
          class="h-4 w-4 animate-spin rounded-full border-2 border-slate-200 border-t-accent"
        />
        正在读取快捷键状态…
      </div>

      <div
        v-else-if="loadError"
        class="flex items-start gap-2 rounded-lg bg-rose-50 px-3 py-2 text-xs text-rose-600"
      >
        <AppIcon name="alert" :size="15" class="mt-0.5 shrink-0" />
        <p class="flex-1">{{ loadError }}</p>
        <button class="underline" type="button" @click="load">重试</button>
      </div>

      <template v-else>
        <!-- 启用开关 -->
        <div class="flex items-start justify-between gap-4">
          <div>
            <p class="text-xs font-medium text-slate-700">启用全局快捷添加</p>
            <p class="mt-0.5 text-[11px] leading-4 text-slate-400">
              关闭后注销系统快捷键，不影响主窗口内 Ctrl / ⌘ + N 新建待办。
            </p>
          </div>
          <button
            type="button"
            role="switch"
            :aria-checked="enabled"
            :disabled="saving"
            class="relative mt-0.5 inline-flex h-5 w-9 shrink-0 items-center rounded-full transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-accent/60 disabled:opacity-60"
            :class="enabled ? 'bg-accent' : 'bg-slate-300'"
            :title="enabled ? '点击停用全局快捷键' : '点击启用全局快捷键'"
            @click="toggleEnabled"
          >
            <span
              class="inline-block h-4 w-4 transform rounded-full bg-white shadow transition-transform"
              :class="enabled ? 'translate-x-[18px]' : 'translate-x-[2px]'"
            />
          </button>
        </div>

        <!-- 快捷键输入与录制 -->
        <div>
          <label class="label" for="global-shortcut-input">快捷键组合</label>
          <div class="flex flex-wrap items-center gap-2">
            <input
              id="global-shortcut-input"
              v-model="shortcutInput"
              class="input min-w-[200px] flex-1 font-mono text-sm"
              type="text"
              placeholder="例如 Ctrl+Shift+Space"
              autocomplete="off"
              spellcheck="false"
              :readonly="recording"
              @keydown.enter.prevent="saveShortcut"
            />
            <button
              class="btn-secondary whitespace-nowrap !py-1.5 !text-xs"
              type="button"
              :disabled="saving"
              @click="recording ? stopRecording() : startRecording()"
            >
              <AppIcon :name="recording ? 'x' : 'keyboard'" :size="13" />
              {{ recording ? "取消录制（Esc）" : "录制快捷键" }}
            </button>
            <button
              class="btn-primary whitespace-nowrap !py-1.5 !text-xs"
              type="button"
              :disabled="saving"
              @click="saveShortcut"
            >
              {{ saving ? "保存中…" : "保存" }}
            </button>
          </div>
          <p
            v-if="recording"
            class="mt-1.5 text-[11px] font-medium text-accent-strong"
          >
            请按下包含修饰键的组合键（如 Ctrl + Shift + Space），Esc 取消录制。
          </p>
          <p
            v-else
            class="mt-1.5 text-[11px] leading-4 text-slate-400"
          >
            可点击「录制快捷键」或直接输入，需包含修饰键 + 主键；支持 Ctrl / Alt / Shift / Super（⌘）与字母、数字、Space、Enter、Tab、F1–F12。
            默认值为 {{ defaultShortcut }}。
          </p>
          <p
            v-if="error"
            class="mt-1.5 rounded-lg bg-rose-50 px-2.5 py-1.5 text-[11px] leading-4 text-rose-600"
          >
            {{ error }}
          </p>
        </div>

        <!-- 当前状态 -->
        <div
          class="flex items-start gap-2 rounded-lg border px-3 py-2.5 text-xs leading-5"
          :class="
            !status?.enabled
              ? 'border-slate-200 bg-slate-50 text-slate-500'
              : status?.registered
                ? 'border-emerald-200 bg-emerald-50/70 text-emerald-700'
                : 'border-amber-200 bg-amber-50/80 text-amber-800'
          "
        >
          <AppIcon
            :name="
              !status?.enabled
                ? 'info'
                : status?.registered
                  ? 'check-circle'
                  : 'alert'
            "
            :size="15"
            class="mt-0.5 shrink-0"
          />
          <div class="min-w-0 flex-1">
            <p class="font-medium">{{ statusText }}</p>
            <p
              v-if="status?.enabled && !status?.registered"
              class="mt-0.5 text-[11px] opacity-80"
            >
              快捷键配置已保存，但当前未注册成功；可更换其他组合键后重试，或检查是否被其他应用占用。
            </p>
            <p
              v-if="status?.enabled"
              class="mt-0.5 text-[11px] opacity-80"
            >
              窗口内按 Enter 创建任务、Esc 关闭；创建成功后窗口自动隐藏，任务写入默认工作空间（其次为最近使用的工作空间）。
            </p>
          </div>
        </div>
      </template>
    </div>
  </section>
</template>
