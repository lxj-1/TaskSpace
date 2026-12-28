<script setup lang="ts">
import { computed } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import type {
  GroupRelationEdge,
  RelationType,
  TaskSummary,
} from "@/types/task";
import { statusLabel } from "@/utils/status";

const props = withDefaults(
  defineProps<{
    tasks: TaskSummary[];
    relations: GroupRelationEdge[];
    externalRelations?: GroupRelationEdge[];
  }>(),
  { externalRelations: () => [] },
);

const emit = defineEmits<{ (e: "select", taskId: string): void }>();

const WIDTH = 720;
const HEIGHT = 440;
const NODE_W = 168;
const NODE_H = 48;

const nodes = computed(() => {
  const list = props.tasks;
  const n = list.length;
  const cx = WIDTH / 2;
  const cy = HEIGHT / 2;
  if (n === 0) return [];
  if (n === 1) {
    return [{ task: list[0], x: cx, y: cy }];
  }
  if (n === 2) {
    const gap = 220;
    return [
      { task: list[0], x: cx - gap / 2, y: cy },
      { task: list[1], x: cx + gap / 2, y: cy },
    ];
  }
  const radius = Math.min(170, Math.max(120, 48 * n));
  return list.map((task, index) => {
    const angle = -Math.PI / 2 + (index * 2 * Math.PI) / n;
    return {
      task,
      x: cx + radius * Math.cos(angle) * 1.5,
      y: cy + radius * Math.sin(angle) * 0.82,
    };
  });
});

const nodeMap = computed(() => {
  const map = new Map<string, { x: number; y: number }>();
  for (const node of nodes.value) map.set(node.task.id, node);
  return map;
});

interface RenderEdge {
  id: string;
  type: string;
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  labelX: number;
  labelY: number;
  marker: string;
  color: string;
  dash: string;
}

function edgeColor(type: string): string {
  if (type === "FOLLOWS") return "rgb(var(--c-accent))";
  if (type === "DERIVED_FROM") return "rgb(var(--c-violet-500))";
  return "rgb(var(--c-slate-400))";
}

function edgeDash(type: string): string {
  if (type === "DERIVED_FROM") return "4 4";
  if (type === "FOLLOWS") return "";
  return "6 3";
}

function shorten(
  from: { x: number; y: number },
  to: { x: number; y: number },
): { x1: number; y1: number; x2: number; y2: number } {
  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const dist = Math.hypot(dx, dy) || 1;
  const ux = dx / dist;
  const uy = dy / dist;
  const halfW = NODE_W / 2 + 6;
  const halfH = NODE_H / 2 + 6;
  // 沿连线方向与节点外接矩形求交点，裁掉线段两端，避免线条穿入节点框
  const scale = 1 / Math.max(Math.abs(ux) / halfW, Math.abs(uy) / halfH);
  const offset = Math.min(scale, dist / 2);
  return {
    x1: from.x + ux * offset,
    y1: from.y + uy * offset,
    x2: to.x - ux * offset,
    y2: to.y - uy * offset,
  };
}

const edges = computed<RenderEdge[]>(() => {
  const map = nodeMap.value;
  const result: RenderEdge[] = [];
  for (const rel of props.relations) {
    const source = map.get(rel.sourceTaskId);
    const target = map.get(rel.targetTaskId);
    if (!source || !target) continue;
    const seg = shorten(source, target);
    const marker =
      rel.relationType === "FOLLOWS"
        ? "url(#arrow-follows)"
        : rel.relationType === "DERIVED_FROM"
          ? "url(#arrow-derived)"
          : "url(#arrow-supersedes)";
    result.push({
      id: rel.id,
      type: rel.relationType,
      ...seg,
      labelX: (seg.x1 + seg.x2) / 2,
      labelY: (seg.y1 + seg.y2) / 2 - 6,
      marker,
      color: edgeColor(rel.relationType),
      dash: edgeDash(rel.relationType),
    });
  }
  return result;
});

function relationTypeLabel(type: RelationType | string): string {
  if (type === "FOLLOWS") return "后续";
  if (type === "DERIVED_FROM") return "衍生";
  if (type === "SUPERSEDES") return "替代";
  return type;
}

function taskStatusColor(status: number): string {
  if (status === 1) return "rgb(var(--c-emerald-500))";
  if (status === 2) return "rgb(var(--c-slate-400))";
  if (status === 3) return "rgb(var(--c-amber-500))";
  if (status === 4) return "rgb(var(--c-slate-400))";
  return "rgb(var(--c-accent))";
}

function shortTitle(title: string): string {
  const chars = Array.from(title);
  if (chars.length <= 10) return title;
  return chars.slice(0, 9).join("") + "…";
}

function nodeFill(status: number): string {
  if (status === 1) return "rgb(var(--c-emerald-50))";
  if (status === 0) return "rgb(var(--c-surface-raised))";
  return "rgb(var(--c-slate-50))";
}

const externalCount = computed(() => props.externalRelations.length);
</script>

<template>
  <div class="space-y-3">
    <div
      v-if="tasks.length"
      class="rounded-xl border border-slate-200 bg-surface-raised p-3"
    >
      <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
        <p class="text-xs font-medium text-slate-600">
          事项内任务关系图
          <span class="ml-1 font-normal text-slate-400">
            {{ tasks.length }} 个任务 · {{ relations.length }} 条关系
          </span>
        </p>
        <div class="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-slate-500">
          <span class="inline-flex items-center gap-1">
            <span class="inline-block h-0.5 w-4 rounded bg-accent" />后续（FOLLOWS）
          </span>
          <span class="inline-flex items-center gap-1">
            <span class="inline-block h-0.5 w-4 rounded" style="background: rgb(var(--c-violet-500))" />
            衍生（DERIVED_FROM）
          </span>
          <span class="inline-flex items-center gap-1">
            <span class="inline-block h-0.5 w-4 rounded" style="background: rgb(var(--c-slate-400))" />
            替代（SUPERSEDES）
          </span>
        </div>
      </div>

      <div class="overflow-x-auto">
        <svg
          :viewBox="`0 0 ${WIDTH} ${HEIGHT}`"
          class="h-auto w-full min-w-[560px]"
          role="img"
          aria-label="事项内任务关系图"
        >
          <defs>
            <marker
              id="arrow-follows"
              viewBox="0 0 10 10"
              refX="9"
              refY="5"
              markerWidth="7"
              markerHeight="7"
              orient="auto-start-reverse"
            >
              <path d="M0 0 L10 5 L0 10 z" fill="rgb(var(--c-accent))" />
            </marker>
            <marker
              id="arrow-derived"
              viewBox="0 0 10 10"
              refX="9"
              refY="5"
              markerWidth="7"
              markerHeight="7"
              orient="auto-start-reverse"
            >
              <path d="M0 0 L10 5 L0 10 z" fill="rgb(var(--c-violet-500))" />
            </marker>
            <marker
              id="arrow-supersedes"
              viewBox="0 0 10 10"
              refX="9"
              refY="5"
              markerWidth="7"
              markerHeight="7"
              orient="auto-start-reverse"
            >
              <path d="M0 0 L10 5 L0 10 z" fill="rgb(var(--c-slate-400))" />
            </marker>
          </defs>

          <!-- 连线 -->
          <g v-for="edge in edges" :key="edge.id">
            <line
              :x1="edge.x1"
              :y1="edge.y1"
              :x2="edge.x2"
              :y2="edge.y2"
              :stroke="edge.color"
              :stroke-width="1.6"
              :stroke-dasharray="edge.dash || undefined"
              :marker-end="edge.marker"
              opacity="0.85"
            />
            <text
              :x="edge.labelX"
              :y="edge.labelY"
              text-anchor="middle"
              font-size="10"
              :fill="edge.color"
            >
              {{ relationTypeLabel(edge.type) }}
            </text>
          </g>

          <!-- 节点 -->
          <g
            v-for="node in nodes"
            :key="node.task.id"
            class="cursor-pointer"
            @click="emit('select', node.task.id)"
          >
            <title>{{ node.task.title }}（{{ statusLabel(node.task.status) }}）</title>
            <rect
              :x="node.x - NODE_W / 2"
              :y="node.y - NODE_H / 2"
              :width="NODE_W"
              :height="NODE_H"
              rx="10"
              :fill="nodeFill(node.task.status)"
              stroke="rgb(var(--c-slate-200))"
              stroke-width="1"
            />
            <rect
              :x="node.x - NODE_W / 2"
              :y="node.y - NODE_H / 2"
              width="4"
              :height="NODE_H"
              rx="2"
              :fill="taskStatusColor(node.task.status)"
            />
            <text
              :x="node.x - NODE_W / 2 + 14"
              :y="node.y - 2"
              font-size="12"
              font-weight="600"
              fill="rgb(var(--c-slate-700))"
            >
              {{ shortTitle(node.task.title) }}
            </text>
            <text
              :x="node.x - NODE_W / 2 + 14"
              :y="node.y + 13"
              font-size="10"
              fill="rgb(var(--c-slate-400))"
            >
              {{ statusLabel(node.task.status) }}
              <template v-if="node.task.currentAction">
                · {{ shortTitle(node.task.currentAction) }}
              </template>
            </text>
          </g>
        </svg>
      </div>
      <p class="mt-1 text-[11px] text-slate-400">
        箭头方向：新任务 → 原任务（例如「后续任务 FOLLOWS 原任务」）。点击节点可打开任务详情。
      </p>
    </div>

    <div
      v-if="externalCount"
      class="rounded-xl border border-slate-200 bg-slate-50/60 px-3 py-2.5 text-xs"
    >
      <p class="font-medium text-slate-600">
        跨事项关联（{{ externalCount }}）
      </p>
      <p class="mt-1 text-[11px] leading-4 text-slate-400">
        以下关系的另一端不在当前事项中，仅作提示，不改变任务归属：
      </p>
      <ul class="mt-1.5 space-y-1">
        <li
          v-for="rel in externalRelations"
          :key="rel.id"
          class="flex flex-wrap items-center gap-1.5 text-[11px] text-slate-600"
        >
          <span class="tag bg-violet-50 text-violet-600">
            {{ relationTypeLabel(rel.relationType) }}
          </span>
          <button
            type="button"
            class="hover:text-accent-strong"
            @click="emit('select', rel.sourceTaskId)"
          >
            「{{ rel.sourceTitle }}」
          </button>
          <AppIcon name="chevron-right" :size="11" class="text-slate-400" />
          <button
            type="button"
            class="hover:text-accent-strong"
            @click="emit('select', rel.targetTaskId)"
          >
            「{{ rel.targetTitle }}」
          </button>
        </li>
      </ul>
    </div>

    <p
      v-if="!relations.length && tasks.length > 1"
      class="rounded-lg bg-slate-50 px-3 py-2 text-[11px] leading-4 text-slate-400"
    >
      当前事项中的任务之间还没有建立关系。可以在任务详情页创建衍生、替代或后续任务。
    </p>
  </div>
</template>
