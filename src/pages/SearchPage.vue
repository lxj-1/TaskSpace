<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import { errorMessage } from "@/services/apiError";
import { searchApi } from "@/services/searchApi";
import { taskStore } from "@/stores/task";
import { workspaceStore } from "@/stores/workspace";
import type { SearchFields, SearchResult, SearchStatus } from "@/types/task";
import { formatShortDateTime } from "@/utils/format";
import { statusLabel, statusTagClass } from "@/utils/status";

const PAGE_SIZE = 50;

const keyword = ref("");
const status = ref<SearchStatus>("all");
const fields = ref<SearchFields>("all");
const results = ref<SearchResult[]>([]);
const loading = ref(false);
const searched = ref(false);
const hasMore = ref(false);
const error = ref("");
const offset = ref(0);

let timer: number | undefined;
let seq = 0;

const wsId = computed(() => workspaceStore.state.activeId);

const FIELD_LABELS: Record<string, string> = {
  title: "标题",
  description: "基础说明",
  notes: "过程记录",
  completion_note: "完成说明",
  steps: "步骤",
};
const FIELD_CLASSES: Record<string, string> = {
  title: "bg-accent-soft text-accent-strong",
  description: "bg-sky-50 text-sky-600",
  notes: "bg-amber-50 text-amber-700",
  completion_note: "bg-emerald-50 text-emerald-600",
  steps: "bg-violet-50 text-violet-600",
};

async function runSearch(reset: boolean) {
  const ws = wsId.value;
  if (!ws) return;
  const kw = keyword.value.trim();
  if (!kw) {
    results.value = [];
    searched.value = false;
    hasMore.value = false;
    error.value = "";
    loading.value = false;
    return;
  }
  const current = ++seq;
  loading.value = true;
  error.value = "";
  if (reset) offset.value = 0;
  try {
    const list = await searchApi.searchTasks({
      workspaceId: ws,
      keyword: kw,
      status: status.value,
      fields: fields.value,
      limit: PAGE_SIZE,
      offset: offset.value,
    });
    if (current !== seq) return;
    results.value = reset ? list : [...results.value, ...list];
    searched.value = true;
    hasMore.value = list.length === PAGE_SIZE;
  } catch (err) {
    if (current === seq) {
      error.value = errorMessage(err);
      searched.value = true;
      hasMore.value = false;
      if (reset) results.value = [];
    }
  } finally {
    if (current === seq) loading.value = false;
  }
}

function scheduleSearch() {
  window.clearTimeout(timer);
  timer = window.setTimeout(() => {
    void runSearch(true);
  }, 220);
}

function submitNow() {
  window.clearTimeout(timer);
  void runSearch(true);
}

function loadMore() {
  if (loading.value || !hasMore.value) return;
  offset.value += PAGE_SIZE;
  void runSearch(false);
}

watch([keyword, status, fields], scheduleSearch);
watch(wsId, () => {
  results.value = [];
  searched.value = false;
  hasMore.value = false;
  void runSearch(true);
});

onMounted(() => {
  document.getElementById("search-input")?.focus();
});
onBeforeUnmount(() => window.clearTimeout(timer));

interface Segment {
  text: string;
  hit: boolean;
}

function highlight(text: string, kw: string): Segment[] {
  const k = kw.trim();
  if (!k) return [{ text, hit: false }];
  const lower = text.toLowerCase();
  const target = k.toLowerCase();
  const out: Segment[] = [];
  let index = 0;
  while (index < text.length) {
    const found = lower.indexOf(target, index);
    if (found === -1) {
      out.push({ text: text.slice(index), hit: false });
      break;
    }
    if (found > index) out.push({ text: text.slice(index, found), hit: false });
    out.push({ text: text.slice(found, found + k.length), hit: true });
    index = found + k.length;
  }
  return out;
}

function fieldLabel(field: string): string {
  return FIELD_LABELS[field] ?? field;
}

function fieldClass(field: string): string {
  return FIELD_CLASSES[field] ?? "bg-slate-100 text-slate-500";
}

function openResult(result: SearchResult) {
  void taskStore.selectTask(result.taskId);
}
</script>

<template>
  <div class="flex flex-1 flex-col">
    <header class="px-6 pb-4 pt-6">
      <h1 class="text-xl font-semibold text-slate-800">搜索</h1>
      <p class="mt-0.5 text-xs text-slate-400">
        在当前工作空间中检索标题、基础说明、过程记录、完成说明与步骤。
      </p>
    </header>

    <div class="flex-1 px-6 pb-8">
      <div class="card mb-4 space-y-3 p-4">
        <div class="relative">
          <span class="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-slate-400">
            <AppIcon name="search" :size="17" />
          </span>
          <input
            id="search-input"
            v-model="keyword"
            class="input py-2 pl-9 pr-9 text-sm"
            type="text"
            placeholder="输入关键词，例如：周报、预算、发布流程…"
            autocomplete="off"
            spellcheck="false"
            @keydown.enter.prevent="submitNow"
            @keydown.esc="keyword = ''"
          />
          <button
            v-if="keyword"
            class="btn-icon absolute right-1.5 top-1/2 -translate-y-1/2"
            type="button"
            title="清空"
            @click="keyword = ''"
          >
            <AppIcon name="x" :size="15" />
          </button>
        </div>

        <div class="flex flex-wrap items-center gap-x-5 gap-y-2 text-xs text-slate-500">
          <label class="flex items-center gap-2">
            <span>搜索范围</span>
            <select v-model="status" class="input w-auto py-1 text-xs">
              <option value="all">全部</option>
              <option value="pending">待办中</option>
              <option value="completed">已完成</option>
              <option value="cancelled">已取消</option>
              <option value="on_hold">已搁置</option>
              <option value="superseded">已替代</option>
            </select>
          </label>
          <label class="flex items-center gap-2">
            <span>搜索位置</span>
            <select v-model="fields" class="input w-auto py-1 text-xs">
              <option value="all">全部内容（含步骤）</option>
              <option value="title">仅标题</option>
              <option value="notes">内部说明（说明 / 过程记录 / 完成说明）</option>
            </select>
          </label>
          <span class="ml-auto text-[11px] text-slate-400">
            支持中文子串与英文单词前缀匹配
          </span>
        </div>
      </div>

      <EmptyState
        v-if="!wsId"
        icon="search"
        title="请先选择工作空间"
        description="搜索在当前工作空间内进行，请在左侧选择或创建空间。"
      />

      <EmptyState
        v-else-if="!keyword.trim()"
        icon="search"
        title="输入关键词开始搜索"
        description="可按待办中、已完成、已取消、已搁置、已替代或全部范围搜索；结果会显示命中字段与上下文片段，点击结果可查看任务详情。"
      />

      <div
        v-else-if="error"
        class="card flex items-start gap-2.5 p-5 text-sm text-rose-600"
      >
        <AppIcon name="alert" :size="18" class="mt-0.5 shrink-0" />
        <p>搜索失败：{{ error }}</p>
      </div>

      <EmptyState
        v-else-if="searched && !loading && !results.length"
        icon="search"
        title="没有找到相关内容"
        description="尝试更换关键词，或调整搜索范围与搜索位置。"
      />

      <template v-else>
        <div
          v-if="searched"
          class="mb-2 flex items-center justify-between px-1 text-xs text-slate-400"
        >
          <span>
            找到 <span class="font-semibold text-slate-600">{{ results.length }}</span> 条结果
            <span v-if="hasMore">（还有更多）</span>
          </span>
          <span v-if="loading">正在搜索…</span>
        </div>

        <div class="space-y-2">
          <button
            v-for="result in results"
            :key="result.taskId"
            type="button"
            class="card block w-full px-4 py-3 text-left transition hover:border-accent/30 hover:ring-accent/30"
            :class="
              taskStore.state.selectedId === result.taskId
                ? '!ring-2 !ring-accent/40'
                : ''
            "
            @click="openResult(result)"
          >
            <div class="flex items-start gap-2">
              <span
                v-if="result.priority === 1"
                class="mt-[3px] shrink-0 text-rose-500"
                title="重要"
              >
                <AppIcon name="flag" :size="13" />
              </span>
              <p class="line-clamp-1 flex-1 text-sm font-medium text-slate-800">
                {{ result.title }}
              </p>
              <span
                class="tag shrink-0"
                :class="statusTagClass(result.status)"
              >
                {{ result.status === 0 ? "待办中" : statusLabel(result.status) }}
              </span>
            </div>

            <p
              v-if="result.snippet"
              class="mt-1.5 whitespace-pre-line break-words text-xs leading-5 text-slate-500"
            >
              <template
                v-for="(seg, i) in highlight(result.snippet, keyword)"
                :key="i"
              >
                <mark
                  v-if="seg.hit"
                  class="rounded-sm bg-amber-100 px-0.5 font-medium text-amber-900"
                >{{ seg.text }}</mark>
                <span v-else>{{ seg.text }}</span>
              </template>
            </p>

            <div class="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-slate-400">
              <span class="tag" :class="fieldClass(result.matchedField)">
                命中 · {{ fieldLabel(result.matchedField) }}
              </span>
              <span v-if="result.completedAt != null">
                完成于 {{ formatShortDateTime(result.completedAt) }}
              </span>
              <span v-else-if="result.dueAt != null">
                截止 {{ formatShortDateTime(result.dueAt) }}
              </span>
              <span class="ml-auto inline-flex items-center gap-0.5 text-accent">
                查看详情
                <AppIcon name="chevron-down" :size="12" class="-rotate-90" />
              </span>
            </div>
          </button>
        </div>

        <!-- 初次搜索加载中 -->
        <div
          v-if="loading && !results.length"
          class="flex items-center justify-center gap-2 py-8 text-sm text-slate-400"
        >
          <div
            class="h-4 w-4 animate-spin rounded-full border-2 border-slate-200 border-t-accent"
          />
          正在搜索…
        </div>

        <div v-if="hasMore" class="mt-4 flex justify-center">
          <button
            class="btn-secondary"
            type="button"
            :disabled="loading"
            @click="loadMore"
          >
            {{ loading ? "加载中…" : "加载更多" }}
          </button>
        </div>
      </template>
    </div>
  </div>
</template>
