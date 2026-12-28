<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import AppIcon from "@/components/common/AppIcon.vue";
import { errorMessage } from "@/services/apiError";
import { groupApi } from "@/services/groupApi";
import { quickAddApi } from "@/services/quickAddApi";
import { settingsApi } from "@/services/settingsApi";
import { taskApi } from "@/services/taskApi";
import { workspaceApi } from "@/services/workspaceApi";
import type { QuickAddGroup, QuickAddWorkspace } from "@/types/quickAdd";
import { fromDateTimeLocal } from "@/utils/format";
import { groupDisplayName } from "@/utils/group";

const titleInput = ref<HTMLInputElement | null>(null);
const title = ref("");
const workspaceId = ref("");
const workspaces = ref<QuickAddWorkspace[]>([]);
const loadingContext = ref(true);
const contextError = ref("");
const requireTaskGroup = ref(false);
const groups = ref<QuickAddGroup[]>([]);
const groupId = ref("");
const currentAction = ref("");

const showAdvanced = ref(false);
const description = ref("");
const priority = ref(0);
const scheduledDate = ref("");
const dueInput = ref("");

const submitting = ref(false);
const error = ref("");
const notice = ref("");

const hasWorkspace = computed(() => !!workspaceId.value);
const contextReady = computed(() => !loadingContext.value && !contextError.value);

let unlistenShown: UnlistenFn | null = null;

function resetForm(): void {
  title.value = "";
  description.value = "";
  priority.value = 0;
  scheduledDate.value = "";
  dueInput.value = "";
  currentAction.value = "";
  groupId.value = "";
  showAdvanced.value = false;
  error.value = "";
  notice.value = "";
}

async function refreshGroupsForWorkspace(id: string): Promise<void> {
  if (!id) {
    groups.value = [];
    groupId.value = "";
    return;
  }
  try {
    await workspaceApi.open(id);
    const list = await groupApi.list(id);
    if (workspaceId.value !== id) return;
    groups.value = list.map((g) => ({
      id: g.id,
      name: g.name,
      isUnnamed: g.isUnnamed,
    }));
    if (!groups.value.some((g) => g.id === groupId.value)) groupId.value = "";
  } catch {
    if (workspaceId.value === id) {
      groups.value = [];
      groupId.value = "";
    }
  }
}

watch(workspaceId, (id, oldId) => {
  if (oldId && id && id !== oldId) {
    void refreshGroupsForWorkspace(id);
  }
});

function focusTitle(): void {
  void nextTick(() => {
    const el = titleInput.value;
    if (!el) return;
    el.focus();
    el.select();
  });
}

async function loadContext(): Promise<void> {
  loadingContext.value = true;
  contextError.value = "";
  try {
    const ctx = await quickAddApi.context();
    workspaces.value = ctx.workspaces;
    requireTaskGroup.value = ctx.requireTaskGroup;
    // 保留用户已选择且仍可用的工作空间，否则使用后端解析结果
    if (!ctx.workspaces.some((w) => w.id === workspaceId.value)) {
      workspaceId.value = ctx.workspaceId ?? "";
      groups.value = ctx.groups;
      if (!groups.value.some((g) => g.id === groupId.value)) groupId.value = "";
    } else {
      await refreshGroupsForWorkspace(workspaceId.value);
    }
  } catch (err) {
    contextError.value = errorMessage(err);
    workspaces.value = [];
    workspaceId.value = "";
    groups.value = [];
    requireTaskGroup.value = false;
  } finally {
    loadingContext.value = false;
    focusTitle();
  }
}

function validateTitle(): string {
  const trimmed = title.value.trim();
  if (!trimmed) return "请输入任务标题";
  return "";
}

async function submit(): Promise<void> {
  if (submitting.value) return;
  notice.value = "";
  const titleError = validateTitle();
  if (titleError) {
    error.value = titleError;
    focusTitle();
    return;
  }
  if (!workspaceId.value) {
    error.value = "没有可用的工作空间，请先在主窗口创建或打开工作空间";
    return;
  }
  const dueAt = dueInput.value ? fromDateTimeLocal(dueInput.value) : null;
  if (dueInput.value && dueAt == null) {
    error.value = "截止时间格式无效";
    return;
  }
  if (scheduledDate.value && !/^\d{4}-\d{2}-\d{2}$/.test(scheduledDate.value)) {
    error.value = "计划日期格式无效";
    return;
  }
  if (requireTaskGroup.value && !groupId.value) {
    error.value = groups.value.length
      ? "请选择所属事项（当前设置要求创建任务必须选择事项）"
      : "当前工作空间还没有事项，请先在主窗口创建事项后再创建任务";
    return;
  }
  error.value = "";
  submitting.value = true;
  try {
    // 用户可能在窗口内切换到其他工作空间：先确保该空间数据库已打开（幂等）
    await workspaceApi.open(workspaceId.value);
    await taskApi.create({
      workspaceId: workspaceId.value,
      title: title.value.trim(),
      description: description.value.trim() || undefined,
      priority: priority.value === 1 ? 1 : 0,
      scheduledDate: scheduledDate.value || undefined,
      dueAt,
      groupId: groupId.value || null,
      currentAction: currentAction.value.trim() || undefined,
    });
    // 记录本次使用的工作空间，供下次全局快速添加优先解析
    void settingsApi.setLastWorkspace(workspaceId.value).catch(() => {});
    // 创建成功：清空输入框并关闭快速添加窗口（不强制显示主窗口）
    resetForm();
    try {
      await quickAddApi.close();
    } catch {
      // 关闭窗口失败不影响创建结果
    }
    notice.value = "已创建";
  } catch (err) {
    // 创建失败：保留用户输入，显示错误并允许重新提交
    error.value = errorMessage(err);
  } finally {
    submitting.value = false;
  }
}

async function cancel(): Promise<void> {
  try {
    await quickAddApi.hide();
  } catch {
    error.value = errorMessage("无法隐藏窗口");
  }
}

async function openMain(): Promise<void> {
  try {
    await quickAddApi.openMain();
  } catch (err) {
    error.value = errorMessage(err);
  }
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key === "Escape") {
    e.preventDefault();
    void cancel();
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  // 快捷键再次唤起时：重置输入并刷新工作空间上下文
  void listen("quick-add://shown", async () => {
    resetForm();
    await loadContext();
    focusTitle();
  })
    .then((unlisten) => {
      unlistenShown = unlisten;
    })
    .catch(() => {});
  await loadContext();
});

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onKeydown);
  unlistenShown?.();
});
</script>

<template>
  <div class="flex h-screen flex-col bg-surface text-slate-800">
    <header
      class="flex shrink-0 items-center justify-between gap-3 border-b border-slate-100 bg-surface-raised px-4 py-2.5"
    >
      <div class="flex min-w-0 items-center gap-2">
        <span
          class="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-accent-soft text-accent-strong"
        >
          <AppIcon name="plus" :size="15" :stroke-width="2.2" />
        </span>
        <p class="text-sm font-semibold text-slate-800">快速添加待办</p>
      </div>

      <label
        v-if="workspaces.length > 1"
        class="flex min-w-0 items-center gap-1.5 text-[11px] text-slate-400"
      >
        <span class="shrink-0">工作空间</span>
        <select
          v-model="workspaceId"
          class="input max-w-[180px] !py-1 !text-xs"
          aria-label="选择工作空间"
        >
          <option v-for="ws in workspaces" :key="ws.id" :value="ws.id">
            {{ ws.name }}{{ ws.isDefault ? "（默认）" : "" }}
          </option>
        </select>
      </label>
      <span
        v-else-if="workspaceId"
        class="tag max-w-[180px] truncate bg-accent-soft text-accent-strong"
        :title="workspaceId"
      >
        {{ workspaces.find((w) => w.id === workspaceId)?.name ?? "" }}
      </span>
    </header>

    <div class="scroll-area flex-1 overflow-y-auto px-4 py-3">
      <!-- 无可用工作空间 -->
      <div
        v-if="loadingContext"
        class="flex h-full flex-col items-center justify-center gap-2 text-xs text-slate-400"
      >
        <div
          class="h-4 w-4 animate-spin rounded-full border-2 border-slate-200 border-t-accent"
        />
        正在读取工作空间…
      </div>

      <div
        v-else-if="contextError"
        class="flex h-full flex-col items-center justify-center gap-3 text-center"
      >
        <AppIcon name="alert" :size="22" class="text-rose-500" />
        <p class="max-w-[360px] text-xs leading-5 text-rose-600">
          {{ contextError }}
        </p>
        <button class="btn-secondary !py-1.5 !text-xs" type="button" @click="loadContext">
          重试
        </button>
      </div>

      <div
        v-else-if="contextReady && !hasWorkspace"
        class="flex h-full flex-col items-center justify-center gap-3 text-center"
      >
        <AppIcon name="database" :size="24" class="text-slate-400" />
        <div>
          <p class="text-sm font-medium text-slate-700">还没有可用的工作空间</p>
          <p class="mt-1 text-xs leading-5 text-slate-400">
            请先打开主窗口创建或选择一个工作空间，再使用快速添加。
          </p>
        </div>
        <button class="btn-primary !py-1.5 !text-xs" type="button" @click="openMain">
          打开主窗口
        </button>
      </div>

      <!-- 快速添加表单 -->
      <form v-else class="space-y-2.5" @submit.prevent="submit">
        <input
          ref="titleInput"
          v-model="title"
          class="input py-2.5 text-[15px]"
          type="text"
          maxlength="200"
          placeholder="要做什么？按 Enter 立即创建"
          autocomplete="off"
          spellcheck="false"
          aria-label="任务标题"
          @keydown.enter.prevent="submit"
        />

        <div
          v-if="requireTaskGroup || groups.length"
          class="flex flex-wrap items-center gap-2 rounded-lg border border-slate-200 bg-surface-raised px-2.5 py-1.5"
        >
          <label
            class="shrink-0 text-[11px] text-slate-500"
            for="quick-group"
          >
            所属事项{{ requireTaskGroup ? " *" : "" }}
          </label>
          <select
            id="quick-group"
            v-model="groupId"
            class="input min-w-0 flex-1 !py-1 !text-xs"
          >
            <option value="">
              {{ requireTaskGroup ? "请选择事项" : "不归入事项（可选）" }}
            </option>
            <option v-for="g in groups" :key="g.id" :value="g.id">
              {{ groupDisplayName(g) }}
            </option>
          </select>
          <span
            v-if="requireTaskGroup && !groups.length"
            class="text-[11px] text-amber-700"
          >
            还没有事项，请先在主窗口创建
          </span>
        </div>

        <div class="flex items-center justify-between gap-2">
          <button
            class="btn-ghost !px-2 !py-1 !text-[11px]"
            type="button"
            :aria-expanded="showAdvanced"
            @click="showAdvanced = !showAdvanced"
          >
            <AppIcon :name="showAdvanced ? 'chevron-up' : 'chevron-down'" :size="12" />
            {{ showAdvanced ? "收起高级选项" : "高级选项" }}
          </button>
          <p
            v-if="notice"
            class="truncate text-[11px] font-medium text-emerald-600"
          >
            {{ notice }}
          </p>
        </div>

        <div
          v-if="showAdvanced"
          class="space-y-2 rounded-xl border border-slate-200 bg-surface-raised p-2.5"
        >
          <div>
            <label class="label !mb-1 !text-[11px]" for="quick-action">当前行动（可选）</label>
            <input
              id="quick-action"
              v-model="currentAction"
              class="input py-1.5 text-xs"
              type="text"
              maxlength="500"
              placeholder="当前最应该执行的具体行动"
              autocomplete="off"
            />
          </div>
          <div>
            <label class="label !mb-1 !text-[11px]" for="quick-description">任务描述</label>
            <textarea
              id="quick-description"
              v-model="description"
              class="input min-h-[52px] resize-y py-1.5 text-xs"
              rows="2"
              placeholder="补充说明（可选）"
            />
          </div>
          <div class="grid grid-cols-3 gap-2">
            <div>
              <label class="label !mb-1 !text-[11px]" for="quick-priority">优先级</label>
              <select
                id="quick-priority"
                v-model.number="priority"
                class="input py-1.5 text-xs"
              >
                <option :value="0">普通</option>
                <option :value="1">重要</option>
              </select>
            </div>
            <div>
              <label class="label !mb-1 !text-[11px]" for="quick-schedule">计划日期</label>
              <input
                id="quick-schedule"
                v-model="scheduledDate"
                class="input py-1.5 text-xs"
                type="date"
              />
            </div>
            <div>
              <label class="label !mb-1 !text-[11px]" for="quick-due">截止时间</label>
              <input
                id="quick-due"
                v-model="dueInput"
                class="input py-1.5 text-xs"
                type="datetime-local"
              />
            </div>
          </div>
        </div>

        <p
          v-if="error"
          class="flex items-start gap-1.5 rounded-lg bg-rose-50 px-2.5 py-1.5 text-xs leading-5 text-rose-600"
        >
          <AppIcon name="alert" :size="14" class="mt-0.5 shrink-0" />
          <span class="break-words">{{ error }}</span>
        </p>
      </form>
    </div>

    <footer
      v-if="contextReady && hasWorkspace"
      class="flex shrink-0 items-center justify-between gap-2 border-t border-slate-100 bg-surface-raised px-4 py-2.5"
    >
      <p class="hidden text-[11px] text-slate-400 sm:block">
        <kbd class="rounded bg-slate-100 px-1 py-0.5 font-sans text-slate-500">Enter</kbd>
        创建 ·
        <kbd class="rounded bg-slate-100 px-1 py-0.5 font-sans text-slate-500">Esc</kbd>
        关闭
      </p>
      <div class="ml-auto flex items-center gap-2">
        <button class="btn-secondary !py-1.5 !text-xs" type="button" @click="cancel">
          取消
        </button>
        <button
          class="btn-primary !py-1.5 !text-xs"
          type="button"
          :disabled="submitting"
          @click="submit"
        >
          {{ submitting ? "创建中…" : "创建" }}
        </button>
      </div>
    </footer>
  </div>
</template>
