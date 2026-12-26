<script setup lang="ts">
import { ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import {
  ACCENT_PRESETS,
  MODE_OPTIONS,
  appearanceStore,
  normalizeHexColor,
} from "@/stores/appearance";
import type { AppearanceMode } from "@/types/appearance";

const state = appearanceStore.state;
const customHex = ref(state.accentColor);
const hexError = ref("");

watch(
  () => state.accentColor,
  (value) => {
    customHex.value = value;
    hexError.value = "";
  },
);

function chooseMode(mode: AppearanceMode): void {
  void appearanceStore.setMode(mode);
}

function chooseAccent(color: string): void {
  void appearanceStore.setAccentColor(color);
}

function onHexInput(event: Event): void {
  const value = (event.target as HTMLInputElement).value;
  customHex.value = value;
  const normalized = normalizeHexColor(value);
  if (!normalized) {
    hexError.value = "格式需为 #RRGGBB，例如 #3B82F6";
    return;
  }
  hexError.value = "";
  if (normalized !== state.accentColor) {
    void appearanceStore.setAccentColor(normalized);
  }
}

function applyCustomHex(): void {
  const normalized = normalizeHexColor(customHex.value);
  if (!normalized) {
    hexError.value = "格式需为 #RRGGBB，例如 #3B82F6";
    return;
  }
  hexError.value = "";
  if (normalized !== state.accentColor) {
    void appearanceStore.setAccentColor(normalized);
  }
}

function onColorPicker(event: Event): void {
  const value = (event.target as HTMLInputElement).value;
  const normalized = normalizeHexColor(value);
  if (!normalized) return;
  customHex.value = normalized;
  hexError.value = "";
  if (normalized !== state.accentColor) {
    void appearanceStore.setAccentColor(normalized);
  }
}

function resetDefaults(): void {
  void appearanceStore.resetDefaults();
}
</script>

<template>
  <section class="card overflow-hidden">
    <div
      class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-100 px-5 py-3.5"
    >
      <div>
        <h2 class="text-sm font-semibold text-slate-800">外观</h2>
        <p class="mt-0.5 text-[11px] text-slate-400">
          主题设置属于应用级偏好，保存在应用配置目录，不随工作空间切换或写入工作空间数据库。
        </p>
      </div>
      <button
        class="btn-secondary !py-1.5 !text-xs"
        type="button"
        :disabled="appearanceStore.isDefault()"
        @click="resetDefaults"
      >
        <AppIcon name="rotate" :size="13" />
        恢复默认
      </button>
    </div>

    <div class="grid gap-5 px-5 py-4 lg:grid-cols-[1fr_300px]">
      <div class="space-y-5">
        <!-- 外观模式 -->
        <div>
          <span class="label">外观模式</span>
          <div class="inline-flex rounded-lg bg-slate-100 p-0.5">
            <button
              v-for="option in MODE_OPTIONS"
              :key="option.value"
              type="button"
              class="flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition"
              :class="
                state.mode === option.value
                  ? 'bg-surface-raised text-slate-800 shadow-sm'
                  : 'text-slate-500 hover:text-slate-700'
              "
              :aria-pressed="state.mode === option.value"
              @click="chooseMode(option.value)"
            >
              <AppIcon :name="option.icon" :size="13" />
              {{ option.label }}
            </button>
          </div>
          <p class="mt-1.5 text-[11px] leading-4 text-slate-400">
            跟随系统时会实时监听系统主题变化并自动切换；当前显示为
            {{ state.resolvedTheme === "dark" ? "深色" : "浅色" }}。
          </p>
        </div>

        <!-- 预设强调色 -->
        <div>
          <span class="label">强调色</span>
          <div class="flex flex-wrap gap-2">
            <button
              v-for="preset in ACCENT_PRESETS"
              :key="preset.id"
              type="button"
              class="flex items-center gap-2 rounded-lg border px-2.5 py-1.5 text-xs font-medium transition"
              :class="
                appearanceStore.isPresetActive(preset.color)
                  ? 'border-accent bg-accent-soft text-accent-strong'
                  : 'border-slate-200 bg-surface-raised text-slate-600 hover:bg-slate-50'
              "
              :title="preset.color"
              :aria-pressed="appearanceStore.isPresetActive(preset.color)"
              @click="chooseAccent(preset.color)"
            >
              <span
                class="flex h-4 w-4 items-center justify-center rounded-full ring-1 ring-black/10"
                :style="{ backgroundColor: preset.color }"
              >
                <AppIcon
                  v-if="appearanceStore.isPresetActive(preset.color)"
                  name="check"
                  :size="10"
                  :stroke-width="2.8"
                  class="text-white"
                />
              </span>
              {{ preset.name }}
            </button>
          </div>
          <p class="mt-1.5 text-[11px] leading-4 text-slate-400">
            强调色仅用于按钮、选中态、焦点和勾选框等交互元素，完成 / 警告 / 逾期等状态色保持独立。
          </p>
        </div>

        <!-- 自定义颜色 -->
        <div>
          <span class="label">自定义颜色</span>
          <div class="flex flex-wrap items-start gap-2">
            <label
              class="relative inline-flex h-9 w-9 shrink-0 cursor-pointer items-center justify-center overflow-hidden rounded-lg border border-slate-200 bg-surface-raised"
              title="打开取色器"
            >
              <input
                type="color"
                class="absolute inset-0 h-full w-full cursor-pointer opacity-0"
                :value="state.accentColor"
                aria-label="选择自定义强调色"
                @input="onColorPicker"
              />
              <span
                class="h-5 w-5 rounded-full ring-1 ring-black/10"
                :style="{ backgroundColor: state.accentColor }"
              />
            </label>
            <div class="min-w-[150px] flex-1">
              <div class="flex items-center gap-2">
                <input
                  class="input font-mono uppercase"
                  type="text"
                  maxlength="7"
                  placeholder="#3B82F6"
                  :value="customHex"
                  aria-label="强调色 HEX 值"
                  @input="onHexInput"
                  @keydown.enter.prevent="applyCustomHex"
                />
                <button
                  class="btn-secondary shrink-0 whitespace-nowrap !py-1.5 !text-xs"
                  type="button"
                  @click="applyCustomHex"
                >
                  应用
                </button>
              </div>
              <p
                v-if="hexError"
                class="mt-1 text-[11px] font-medium text-rose-600"
              >
                {{ hexError }}
              </p>
              <p v-else class="mt-1 text-[11px] text-slate-400">
                支持标准 HEX 颜色（如 #3B82F6），自动生成深浅主题的悬停、激活与浅色背景。
              </p>
            </div>
          </div>
        </div>
      </div>

      <!-- 主题预览 -->
      <div class="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
        <p class="section-title mb-2">当前主题预览</p>
        <div class="space-y-2.5 rounded-lg bg-surface-raised p-3 ring-1 ring-slate-200/70">
          <div class="flex items-center gap-2">
            <button class="btn-primary !px-2.5 !py-1 !text-xs" type="button">
              <AppIcon name="check" :size="12" />
              主要按钮
            </button>
            <button class="btn-secondary !px-2.5 !py-1 !text-xs" type="button">
              次要按钮
            </button>
            <button class="btn-ghost !px-2 !py-1 !text-xs" type="button">
              文字按钮
            </button>
          </div>
          <input
            class="input !py-1 !text-xs"
            type="text"
            value="输入框焦点样式"
            readonly
          />
          <div class="flex items-center gap-2 rounded-lg bg-accent-soft px-2.5 py-1.5">
            <span class="h-1.5 w-1.5 rounded-full bg-accent" />
            <span class="text-xs font-medium text-accent-strong">已选中的列表项</span>
            <AppIcon name="check" :size="13" class="ml-auto text-accent" />
          </div>
          <div class="flex flex-wrap items-center gap-1.5">
            <span class="tag bg-emerald-50 text-emerald-600">已完成</span>
            <span class="tag bg-amber-50 text-amber-700">待处理</span>
            <span class="tag bg-rose-50 text-rose-600">已逾期</span>
            <span class="tag bg-accent-soft text-accent-strong">计划</span>
          </div>
          <label class="flex items-center gap-2 text-xs text-slate-600">
            <input
              type="checkbox"
              checked
              class="h-3.5 w-3.5 rounded border-slate-300 text-accent focus:ring-accent/40"
            />
            勾选框样式
          </label>
        </div>
      </div>
    </div>
  </section>
</template>
