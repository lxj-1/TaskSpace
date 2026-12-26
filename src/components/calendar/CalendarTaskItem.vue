<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import { calendarDrag, CALENDAR_TASK_MIME } from "@/stores/calendarDrag";
import { taskStore } from "@/stores/task";
import type { CalendarTaskItem } from "@/types/calendar";
import {
  isValidDateKey,
  shortDate,
  timeHm,
  todayKey,
  weekdayLabel,
} from "@/utils/calendar";
import { dueLabel, formatShortDateTime } from "@/utils/format";

const props = withDefaults(
  defineProps<{
    item: CalendarTaskItem;
    /** 条目所在自然日（YYYY-MM-DD），用于“改期”菜单的快捷选项 */
    boardDate: string;
    variant?: "month" | "week" | "day";
  }>(),
  { variant: "day" },
);

const emit = defineEmits<{
  (e: "select"): void;
  (e: "toggle"): void;
}>();

const task = computed(() => props.item.task);
const completed = computed(() => task.value.status === 1);

interface DotMark {
  key: string;
  cls: string;
  label: string;
}

/** 月视图用的小圆点：以颜色区分计划 / 截止 / 逾期 / 完成 */
const marks = computed<DotMark[]>(() => {
  if (completed.value) {
    return [{ key: "done", cls: "bg-emerald-500", label: "已完成" }];
  }
  const list: DotMark[] = [];
  if (props.item.isScheduled) {
    list.push({ key: "plan", cls: "bg-accent", label: "计划" });
  }
  if (props.item.isDueOnDate) {
    list.push(
      props.item.isOverdue
        ? { key: "overdue", cls: "bg-rose-500", label: "截止（已逾期）" }
        : { key: "due", cls: "bg-amber-500", label: "截止" },
    );
  }
  return list;
});

interface TagInfo {
  text: string;
  cls: string;
}

const tags = computed<TagInfo[]>(() => {
  if (completed.value) return [];
  const list: TagInfo[] = [];
  if (props.item.isScheduled) {
    const past =
      !!task.value.scheduledDate && task.value.scheduledDate < todayKey();
    list.push(
      past
        ? { text: "计划 · 已过期", cls: "bg-amber-50 text-amber-700" }
        : { text: "计划", cls: "bg-accent-soft text-accent-strong" },
    );
  }
  if (props.item.isDueOnDate) {
    list.push(
      props.item.isOverdue
        ? { text: "截止 · 已逾期", cls: "bg-rose-50 text-rose-600" }
        : { text: "截止", cls: "bg-amber-50 text-amber-700" },
    );
  }
  return list;
});

const dueText = computed(() =>
  props.item.dueAt != null ? dueLabel(props.item.dueAt).text : "",
);
const completedAtText = computed(() =>
  completed.value && props.item.completedAt != null
    ? timeHm(props.item.completedAt)
    : "",
);

const canDrag = computed(
  () => !completed.value && props.variant !== "day",
);

const tooltip = computed(() => {
  const parts = [task.value.title];
  if (task.value.scheduledDate) {
    parts.push(`计划 ${task.value.scheduledDate}`);
  }
  if (props.item.dueAt != null) {
    parts.push(`截止 ${formatShortDateTime(props.item.dueAt)}`);
  }
  if (completed.value && props.item.completedAt != null) {
    parts.push(`完成 ${formatShortDateTime(props.item.completedAt)}`);
  }
  if (canDrag.value) {
    parts.push("拖动到其他日期可改期");
  }
  return parts.join(" · ");
});

// ---- 拖拽改期 ----

function onDragStart(event: DragEvent): void {
  if (!canDrag.value || !event.dataTransfer) {
    event.preventDefault();
    return;
  }
  event.stopPropagation();
  event.dataTransfer.effectAllowed = "move";
  event.dataTransfer.setData(CALENDAR_TASK_MIME, task.value.id);
  event.dataTransfer.setData("text/plain", task.value.id);
  calendarDrag.start({
    taskId: task.value.id,
    taskTitle: task.value.title,
    scheduledDate: task.value.scheduledDate,
    sourceDate: props.boardDate,
  });
  closeMenu();
}

function onDragEnd(): void {
  calendarDrag.end();
}

// ---- 改期菜单 ----

const menuOpen = ref(false);
const menuDate = ref("");
const menuError = ref("");
const menuSaving = ref(false);
const menuStyle = ref<Record<string, string>>({});

function openMenu(event: MouseEvent): void {
  const target = event.currentTarget as HTMLElement | null;
  if (target) {
    const rect = target.getBoundingClientRect();
    const width = 256;
    const estimatedHeight = 216;
    const left = Math.max(
      8,
      Math.min(rect.right - width, window.innerWidth - width - 8),
    );
    let top = rect.bottom + 6;
    if (top + estimatedHeight > window.innerHeight - 8) {
      top = Math.max(8, rect.top - estimatedHeight - 6);
    }
    menuStyle.value = {
      left: `${left}px`,
      top: `${top}px`,
      width: `${width}px`,
    };
  } else {
    menuStyle.value = {};
  }
  menuDate.value = task.value.scheduledDate ?? props.boardDate;
  menuError.value = "";
  menuOpen.value = true;
}

function closeMenu(): void {
  menuOpen.value = false;
}

async function applyMenuDate(date: string): Promise<void> {
  if (menuSaving.value) return;
  if (!isValidDateKey(date)) {
    menuError.value = "请选择有效的日期";
    return;
  }
  menuError.value = "";
  menuSaving.value = true;
  const ok = await taskStore.setScheduledDate(task.value.id, date);
  menuSaving.value = false;
  if (ok) menuOpen.value = false;
}

async function clearSchedule(): Promise<void> {
  if (menuSaving.value) return;
  menuError.value = "";
  menuSaving.value = true;
  const ok = await taskStore.setScheduledDate(task.value.id, null);
  menuSaving.value = false;
  if (ok) menuOpen.value = false;
}

function onMenuKeydown(e: KeyboardEvent): void {
  if (e.key === "Escape") {
    e.stopPropagation();
    closeMenu();
  }
}

watch(menuOpen, (open) => {
  if (open) window.addEventListener("keydown", onMenuKeydown, true);
  else window.removeEventListener("keydown", onMenuKeydown, true);
});

watch(
  () => task.value.id,
  () => closeMenu(),
);

onBeforeUnmount(() => {
  window.removeEventListener("keydown", onMenuKeydown, true);
});
</script>

<template>
  <!-- 月视图：单行紧凑条目，彩色圆点区分归属 -->
  <div
    v-if="variant === 'month'"
    class="flex items-center gap-1 rounded px-1 py-0.5 text-[11px] leading-4 transition hover:bg-slate-100"
    :class="canDrag ? 'cursor-grab active:cursor-grabbing' : 'cursor-pointer'"
    :draggable="canDrag"
    :title="tooltip"
    @click.stop="emit('select')"
    @dragstart="onDragStart"
    @dragend="onDragEnd"
  >
    <span class="flex shrink-0 items-center gap-0.5">
      <span
        v-for="mark in marks"
        :key="mark.key"
        class="h-1.5 w-1.5 rounded-full"
        :class="mark.cls"
        :title="mark.label"
      />
    </span>
    <span
      class="min-w-0 flex-1 truncate"
      :class="completed ? 'text-slate-400 line-through' : 'text-slate-700'"
    >
      {{ task.title }}
    </span>
    <span v-if="task.priority === 1" class="shrink-0 text-rose-500">
      <AppIcon name="flag" :size="10" />
    </span>
  </div>

  <!-- 周视图：紧凑条目，带完成勾选与小标签 -->
  <div
    v-else-if="variant === 'week'"
    class="group rounded-lg border border-transparent px-1.5 py-1 transition hover:bg-slate-50"
    :class="canDrag ? 'cursor-grab active:cursor-grabbing' : 'cursor-pointer'"
    :draggable="canDrag"
    :title="tooltip"
    @click.stop="emit('select')"
    @dragstart="onDragStart"
    @dragend="onDragEnd"
  >
    <div class="flex items-start gap-1.5">
      <button
        type="button"
        class="mt-[2px] flex h-3.5 w-3.5 shrink-0 items-center justify-center rounded-full border transition"
        :class="
          completed
            ? 'border-emerald-500 bg-emerald-500 text-surface-raised'
            : 'border-slate-300 bg-surface-raised text-transparent hover:border-accent hover:bg-accent-soft hover:text-accent'
        "
        :title="completed ? '重新打开待办' : '标记为已完成'"
        @click.stop="emit('toggle')"
      >
        <AppIcon name="check" :size="9" :stroke-width="2.8" />
      </button>
      <div class="min-w-0 flex-1">
        <div class="flex items-start gap-1">
          <AppIcon
            v-if="task.priority === 1"
            name="flag"
            :size="10"
            class="mt-[3px] shrink-0 text-rose-500"
          />
          <p
            class="line-clamp-2 flex-1 text-[11px] font-medium leading-4"
            :class="completed ? 'text-slate-400' : 'text-slate-700'"
          >
            {{ task.title }}
          </p>
        </div>
        <div
          v-if="
            tags.length ||
            completedAtText ||
            (item.dueAt != null && item.isDueOnDate)
          "
          class="mt-0.5 flex flex-wrap items-center gap-1 text-[10px] leading-3"
        >
          <span
            v-for="tag in tags"
            :key="tag.text"
            class="inline-flex items-center rounded px-1 py-px font-medium"
            :class="tag.cls"
          >
            {{ tag.text }}
          </span>
          <span v-if="completed && completedAtText" class="text-emerald-600">
            {{ completedAtText }} 完成
          </span>
          <span
            v-else-if="item.dueAt != null && item.isDueOnDate"
            class="text-slate-400"
          >
            {{ item.isOverdue ? dueText : timeHm(item.dueAt) }}
          </span>
        </div>
      </div>
    </div>
  </div>

  <!-- 日视图：完整条目 -->
  <div
    v-else
    class="group flex cursor-pointer items-start gap-2.5 rounded-lg px-2 py-2 transition hover:bg-slate-50"
    @click="emit('select')"
  >
    <button
      type="button"
      class="mt-0.5 flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-full border transition"
      :class="
        completed
          ? 'border-emerald-500 bg-emerald-500 text-surface-raised'
          : 'border-slate-300 bg-surface-raised text-transparent hover:border-accent hover:bg-accent-soft hover:text-accent'
      "
      :title="completed ? '重新打开待办' : '标记为已完成'"
      @click.stop="emit('toggle')"
    >
      <AppIcon name="check" :size="11" :stroke-width="2.8" />
    </button>

    <div class="min-w-0 flex-1">
      <div class="flex items-start gap-1.5">
        <AppIcon
          v-if="task.priority === 1"
          name="flag"
          :size="13"
          class="mt-[3px] shrink-0 text-rose-500"
        />
        <p
          class="flex-1 break-words text-sm font-medium leading-5"
          :class="completed ? 'text-slate-500' : 'text-slate-800'"
        >
          {{ task.title }}
        </p>
      </div>
      <p
        v-if="!completed && task.description"
        class="mt-0.5 line-clamp-1 text-xs text-slate-400"
      >
        {{ task.description }}
      </p>

      <div class="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-[11px]">
        <span
          v-if="completed && completedAtText"
          class="tag bg-emerald-50 text-emerald-600"
        >
          <AppIcon name="check-circle" :size="11" />
          完成于 {{ completedAtText }}
        </span>
        <span
          v-for="tag in tags"
          :key="tag.text"
          class="tag"
          :class="tag.cls"
        >
          <AppIcon
            :name="tag.text.startsWith('计划') ? 'calendar' : 'clock'"
            :size="11"
          />
          {{ tag.text }}
        </span>
        <span
          v-if="item.dueAt != null && (item.isDueOnDate || item.isOverdue)"
          class="tag"
          :class="
            item.isOverdue
              ? 'bg-rose-50 text-rose-600'
              : 'bg-slate-100 text-slate-500'
          "
        >
          <AppIcon name="clock" :size="11" />
          {{ dueText }}
        </span>
        <span v-if="task.stepTotal > 0" class="tag bg-slate-100 text-slate-500">
          <AppIcon name="layers" :size="11" />
          步骤 {{ task.stepCompleted }}/{{ task.stepTotal }}
        </span>
        <span v-if="task.noteCount > 0" class="tag bg-slate-100 text-slate-500">
          <AppIcon name="note" :size="11" />
          {{ task.noteCount }} 条记录
        </span>
      </div>
    </div>

    <button
      v-if="!completed"
      type="button"
      class="btn-icon h-6 w-6 shrink-0"
      title="改期 / 取消计划日期"
      @click.stop="openMenu"
    >
      <AppIcon name="dots" :size="16" />
    </button>
  </div>

  <!-- 改期浮层：使用 fixed 定位，避免被月/周视图的 overflow-hidden 裁剪 -->
  <Teleport to="body">
    <template v-if="menuOpen">
      <div
        class="fixed inset-0 z-40"
        @click="closeMenu"
        @contextmenu.prevent="closeMenu"
      />
      <div
        class="fixed z-50 rounded-xl bg-surface-raised p-3 shadow-2xl ring-1 ring-slate-200"
        :style="menuStyle"
        role="dialog"
        aria-label="修改计划日期"
        @click.stop
      >
        <p class="text-xs font-semibold text-slate-800">计划日期</p>
        <p class="mt-0.5 text-[11px] leading-4 text-slate-400">
          当前：{{
            task.scheduledDate
              ? `${task.scheduledDate} ${weekdayLabel(task.scheduledDate)}`
              : "未安排"
          }}
        </p>

        <button
          v-if="task.scheduledDate !== boardDate"
          type="button"
          class="mt-2 w-full rounded-lg bg-accent-soft px-2.5 py-1.5 text-left text-xs font-medium text-accent-strong transition hover:bg-accent-soft/70 disabled:opacity-50"
          :disabled="menuSaving"
          @click="applyMenuDate(boardDate)"
        >
          安排在 {{ shortDate(boardDate) }}（当前显示日期）
        </button>

        <div class="mt-2 flex items-center gap-1.5">
          <input
            v-model="menuDate"
            class="input min-w-0 flex-1 !py-1 !text-xs"
            type="date"
            aria-label="新的计划日期"
            @keydown.enter.prevent="applyMenuDate(menuDate)"
          />
          <button
            class="btn-primary !px-2.5 !py-1 !text-xs"
            type="button"
            :disabled="menuSaving"
            @click="applyMenuDate(menuDate)"
          >
            保存
          </button>
        </div>
        <p v-if="menuError" class="mt-1 text-[11px] font-medium text-rose-600">
          {{ menuError }}
        </p>

        <div class="mt-2 flex items-center justify-between gap-2">
          <button
            class="btn-ghost !px-2 !py-1 !text-[11px] hover:!text-rose-600"
            type="button"
            :disabled="menuSaving || !task.scheduledDate"
            @click="clearSchedule"
          >
            取消计划日期
          </button>
          <button
            class="btn-ghost !px-2 !py-1 !text-[11px]"
            type="button"
            @click="closeMenu"
          >
            关闭
          </button>
        </div>
      </div>
    </template>
  </Teleport>
</template>
