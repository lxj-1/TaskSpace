<script setup lang="ts">
import { computed } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import type { CalendarDaySummary } from "@/types/calendar";

const props = withDefaults(
  defineProps<{
    day: CalendarDaySummary | null;
    isToday?: boolean;
  }>(),
  { isToday: false },
);

interface StatCard {
  key: string;
  label: string;
  value: number;
  icon: string;
  iconBg: string;
  iconText: string;
  hint: string;
}

const cards = computed<StatCard[]>(() => {
  const day = props.day;
  return [
    {
      key: "completed",
      label: "实际完成",
      value: day?.completedCount ?? 0,
      icon: "check-circle",
      iconBg: "bg-emerald-50",
      iconText: "text-emerald-600",
      hint: "当天完成的待办数量（按实际完成时间归属，不按计划或截止时间）",
    },
    {
      key: "scheduled",
      label: "计划未完成",
      value: day?.scheduledCount ?? 0,
      icon: "calendar",
      iconBg: "bg-accent-soft",
      iconText: "text-accent-strong",
      hint: "计划完成日期为当天、但尚未完成的待办数量",
    },
    {
      key: "due",
      label: props.isToday ? "今日截止" : "当天截止",
      value: day?.dueCount ?? 0,
      icon: "clock",
      iconBg: "bg-amber-50",
      iconText: "text-amber-600",
      hint: "截止时间（本地时区）落在当天、尚未完成的待办数量",
    },
    {
      key: "overdue",
      label: "逾期未完成",
      value: day?.overdueCount ?? 0,
      icon: "alert",
      iconBg: "bg-rose-50",
      iconText: "text-rose-600",
      hint: "当天的待办中，截止时间已早于当前时刻且尚未完成的数量",
    },
  ];
});
</script>

<template>
  <div class="grid grid-cols-2 gap-3 lg:grid-cols-4">
    <div
      v-for="card in cards"
      :key="card.key"
      class="card flex items-center gap-3 px-4 py-3"
      :title="card.hint"
    >
      <span
        class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg"
        :class="[card.iconBg, card.iconText]"
      >
        <AppIcon :name="card.icon" :size="17" />
      </span>
      <div class="min-w-0">
        <p class="text-[11px] leading-4 text-slate-400">{{ card.label }}</p>
        <p class="text-lg font-semibold leading-6 text-slate-800">
          {{ card.value }}
        </p>
      </div>
    </div>
  </div>
</template>
