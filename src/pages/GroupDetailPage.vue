<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";

import AppIcon from "@/components/common/AppIcon.vue";
import ConfirmDialog from "@/components/common/ConfirmDialog.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import Modal from "@/components/common/Modal.vue";
import GroupRelationGraph from "@/components/group/GroupRelationGraph.vue";
import GroupTimeline from "@/components/group/GroupTimeline.vue";
import TaskList from "@/components/task/TaskList.vue";
import { groupStore } from "@/stores/group";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { formatDateTime, formatShortDateTime } from "@/utils/format";
import { groupDisplayName } from "@/utils/group";

const route = useRoute();
const router = useRouter();

const groupId = computed(() => String(route.params.id ?? ""));
const detail = computed(() => groupStore.state.detail);
const group = computed(() =>
  detail.value && detail.value.group.id === groupId.value ? detail.value.group : null,
);
const tasks = computed(() => (group.value ? detail.value?.tasks ?? [] : []));
const pendingTasks = computed(() => tasks.value.filter((t) => t.status === 0));
const completedTasks = computed(() => tasks.value.filter((t) => t.status === 1));
const terminatedTasks = computed(() => tasks.value.filter((t) => t.status >= 2));
const relations = computed(() => detail.value?.relations ?? []);
const externalRelations = computed(() => detail.value?.externalRelations ?? []);
const timeline = computed(() => groupStore.state.timeline);
const loading = computed(
  () => groupStore.state.detailLoading && groupStore.state.detail?.group.id !== groupId.value,
);
const notFound = computed(
  () =>
    !groupStore.state.detailLoading &&
    groupStore.state.detailId === groupId.value &&
    !group.value,
);

const tab = ref<"relations" | "tasks" | "timeline">("relations");

const editOpen = ref(false);
const form = reactive({ name: "", description: "" });
const formError = ref("");
const saving = ref(false);
const deleteOpen = ref(false);
const deleting = ref(false);

async function loadAll(id: string): Promise<void> {
  if (!id) return;
  await Promise.all([groupStore.loadDetail(id), groupStore.loadTimeline(id)]);
}

function refreshDetail(): void {
  const id = groupId.value;
  if (!id) return;
  void groupStore.loadDetail(id);
  void groupStore.loadTimeline(id);
}

onMountedWatch();

function onMountedWatch(): void {
  watch(
    groupId,
    (id) => {
      tab.value = "relations";
      if (groupStore.state.detailId !== id) {
        groupStore.state.detail = null;
        groupStore.state.timeline = [];
      }
      void loadAll(id);
    },
    { immediate: true },
  );

  // 在右侧详情面板编辑任务（当前行动、事项、状态等）后同步刷新事项详情与时间线
  watch(
    () => [
      taskStore.state.detail?.task.id ?? "",
      taskStore.state.detail?.task.updatedAt ?? 0,
      taskStore.state.detail?.task.groupId ?? "",
      taskStore.state.detail?.attachments?.length ?? 0,
      taskStore.state.detail?.events.length ?? 0,
      taskStore.state.pending.length,
      taskStore.state.completed.length,
      taskStore.state.terminated.length,
    ],
    () => {
      refreshDetail();
    },
  );
}

function selectTask(taskId: string): void {
  void taskStore.selectTask(taskId);
}

function newTaskInGroup(): void {
  if (!group.value) return;
  uiStore.openTaskCreate(null, group.value.id);
}

function openEdit(): void {
  if (!group.value) return;
  form.name = group.value.isUnnamed ? "" : group.value.name;
  form.description = group.value.description;
  formError.value = "";
  editOpen.value = true;
}

async function saveEdit(): Promise<void> {
  if (!group.value || saving.value) return;
  const name = form.name.trim();
  if (!name && !group.value.isUnnamed) {
    formError.value = "请输入事项名称";
    return;
  }
  saving.value = true;
  const result = await groupStore.updateGroup(group.value.id, {
    name,
    description: form.description.trim(),
  });
  saving.value = false;
  if (result) editOpen.value = false;
}

async function confirmDelete(): Promise<void> {
  if (!group.value || deleting.value) return;
  deleting.value = true;
  const id = group.value.id;
  const ok = await groupStore.deleteGroup(id);
  deleting.value = false;
  if (ok) {
    deleteOpen.value = false;
    void router.push("/groups");
  }
}
</script>

<template>
  <div class="flex flex-1 flex-col">
    <header class="px-6 pb-4 pt-6">
      <button
        class="mb-3 inline-flex items-center gap-1 text-xs text-slate-400 hover:text-accent-strong"
        type="button"
        @click="router.push('/groups')"
      >
        <AppIcon name="chevron-left" :size="13" />
        返回事项列表
      </button>

      <div v-if="loading" class="flex items-center gap-2 text-sm text-slate-400">
        <div
          class="h-4 w-4 animate-spin rounded-full border-2 border-slate-200 border-t-accent"
        />
        加载事项…
      </div>

      <div v-else-if="group" class="flex flex-wrap items-start justify-between gap-3">
        <div class="min-w-0">
          <h1 class="flex flex-wrap items-center gap-2 break-words text-xl font-semibold text-slate-800">
            <span :class="group.isUnnamed ? 'text-slate-500' : ''">
              {{ groupDisplayName(group) }}
            </span>
            <span
              v-if="group.isUnnamed"
              class="tag bg-amber-50 text-[10px] text-amber-700"
            >
              待命名
            </span>
          </h1>
          <p class="mt-0.5 whitespace-pre-wrap break-words text-xs leading-5 text-slate-500">
            {{ group.description || (group.isUnnamed ? "尚未命名的事项" : "暂无描述") }}
          </p>
          <div
            v-if="group.isUnnamed"
            class="mt-1.5 flex flex-wrap items-center gap-1.5 text-xs text-amber-700"
          >
            <AppIcon name="edit" :size="12" />
            <span>为事项设置名称，方便后续查找</span>
            <button
              class="btn-ghost !px-2 !py-0.5 !text-[11px] !text-amber-800 hover:!text-amber-900"
              type="button"
              @click="openEdit"
            >
              设置名称
            </button>
          </div>
          <div class="mt-2 flex flex-wrap items-center gap-1.5 text-[11px]">
            <span class="tag bg-accent-soft text-accent-strong">
              <AppIcon name="inbox" :size="11" />
              待办 {{ group.taskPending }}
            </span>
            <span class="tag bg-emerald-50 text-emerald-600">
              <AppIcon name="check-circle" :size="11" />
              已完成 {{ group.taskCompleted }}
            </span>
            <span class="tag bg-slate-100 text-slate-500">
              共 {{ group.taskTotal }} 个任务
            </span>
            <span class="text-slate-400">
              创建于 {{ formatDateTime(group.createdAt) }} · 最近活动
              {{ formatShortDateTime(group.lastActivityAt) }}
            </span>
          </div>
        </div>
        <div class="flex shrink-0 items-center gap-1.5">
          <button class="btn-secondary !py-1.5 !text-xs" type="button" @click="openEdit">
            <AppIcon name="edit" :size="13" />
            {{ group.isUnnamed ? "为事项命名" : "编辑事项" }}
          </button>
          <button
            class="btn-secondary !py-1.5 !text-xs hover:!border-rose-200 hover:!text-rose-600"
            type="button"
            @click="deleteOpen = true"
          >
            <AppIcon name="trash" :size="13" />
            删除事项
          </button>
        </div>
      </div>

      <div v-else-if="notFound" class="text-sm text-slate-500">
        事项不存在或已被删除。
      </div>
    </header>

    <div v-if="group" class="flex-1 px-6 pb-8">
      <div class="mb-4 flex flex-wrap items-center gap-2">
        <div class="inline-flex rounded-lg bg-slate-100 p-0.5">
          <button
            type="button"
            class="flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition"
            :class="
              tab === 'relations'
                ? 'bg-surface-raised text-slate-800 shadow-sm'
                : 'text-slate-500 hover:text-slate-700'
            "
            @click="tab = 'relations'"
          >
            <AppIcon name="relation" :size="13" />
            关系视图
          </button>
          <button
            type="button"
            class="flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition"
            :class="
              tab === 'tasks'
                ? 'bg-surface-raised text-slate-800 shadow-sm'
                : 'text-slate-500 hover:text-slate-700'
            "
            @click="tab = 'tasks'"
          >
            <AppIcon name="list-tree" :size="13" />
            任务视图
            <span class="text-[10px] text-slate-400">{{ tasks.length }}</span>
          </button>
          <button
            type="button"
            class="flex items-center gap-1.5 rounded-md px-3 py-1.5 text-xs font-medium transition"
            :class="
              tab === 'timeline'
                ? 'bg-surface-raised text-slate-800 shadow-sm'
                : 'text-slate-500 hover:text-slate-700'
            "
            @click="tab = 'timeline'"
          >
            <AppIcon name="clock" :size="13" />
            时间线
          </button>
        </div>

        <button
          class="btn-primary ml-auto !py-1.5 !text-xs"
          type="button"
          @click="newTaskInGroup"
        >
          <AppIcon name="plus" :size="13" />
          在此事项中新建待办
        </button>
      </div>

      <!-- 关系视图 -->
      <div v-show="tab === 'relations'">
        <EmptyState
          v-if="!tasks.length"
          icon="relation"
          title="事项中还没有任务"
          description="从待办列表把任务加入该事项，或直接在此事项中新建待办，随后即可查看任务关系图。"
        >
          <button class="btn-secondary" type="button" @click="newTaskInGroup">
            <AppIcon name="plus" :size="15" />
            新建待办
          </button>
        </EmptyState>
        <GroupRelationGraph
          v-else
          :tasks="tasks"
          :relations="relations"
          :external-relations="externalRelations"
          @select="selectTask"
        />
      </div>

      <!-- 任务视图 -->
      <div v-show="tab === 'tasks'" class="space-y-5">
        <div v-if="pendingTasks.length">
          <h2 class="section-title mb-2">
            进行中
            <span class="ml-1 font-medium normal-case tracking-normal text-slate-400">
              {{ pendingTasks.length }}
            </span>
          </h2>
          <TaskList :tasks="pendingTasks" variant="pending" />
        </div>
        <div v-if="completedTasks.length">
          <h2 class="section-title mb-2">
            已完成
            <span class="ml-1 font-medium normal-case tracking-normal text-slate-400">
              {{ completedTasks.length }}
            </span>
          </h2>
          <TaskList :tasks="completedTasks" variant="history" />
        </div>
        <div v-if="terminatedTasks.length">
          <h2 class="section-title mb-2">
            已终止
            <span class="ml-1 font-medium normal-case tracking-normal text-slate-400">
              {{ terminatedTasks.length }}
            </span>
          </h2>
          <TaskList :tasks="terminatedTasks" variant="terminated" />
        </div>
        <EmptyState
          v-if="!tasks.length"
          icon="inbox"
          title="事项中还没有任务"
          description="新建任务或从待办列表将任务加入此事项。"
        >
          <button class="btn-secondary" type="button" @click="newTaskInGroup">
            <AppIcon name="plus" :size="15" />
            新建待办
          </button>
        </EmptyState>
      </div>

      <!-- 时间线视图 -->
      <div v-show="tab === 'timeline'">
        <GroupTimeline
          :entries="timeline"
          :loading="groupStore.state.timelineLoading"
          @select-task="selectTask"
        />
      </div>
    </div>

    <div v-else-if="notFound" class="px-6">
      <EmptyState
        icon="folder"
        title="事项不存在"
        description="该事项可能已被删除，或属于其他工作空间。"
      >
        <button class="btn-secondary" type="button" @click="router.push('/groups')">
          返回事项列表
        </button>
      </EmptyState>
    </div>

    <Modal
      :open="editOpen"
      :title="group?.isUnnamed ? '为事项命名' : '编辑事项'"
      width="480px"
      :close-on-backdrop="!saving"
      @close="!saving && (editOpen = false)"
    >
      <form class="space-y-3" @submit.prevent="saveEdit">
        <div>
          <label class="label" for="group-edit-name">
            事项名称{{ group?.isUnnamed ? "（可稍后补充）" : " *" }}
          </label>
          <input
            id="group-edit-name"
            v-model="form.name"
            class="input"
            type="text"
            maxlength="100"
            :placeholder="
              group?.isUnnamed ? '为事项设置名称，方便后续查找' : ''
            "
            autocomplete="off"
          />
        </div>
        <div>
          <label class="label" for="group-edit-desc">事项描述</label>
          <textarea
            id="group-edit-desc"
            v-model="form.description"
            class="input min-h-[84px] resize-y leading-5"
            maxlength="5000"
          />
        </div>
        <p v-if="formError" class="text-xs font-medium text-rose-600">{{ formError }}</p>
      </form>
      <template #footer>
        <button class="btn-secondary" type="button" :disabled="saving" @click="editOpen = false">
          取消
        </button>
        <button class="btn-primary" type="button" :disabled="saving" @click="saveEdit">
          {{ saving ? "保存中…" : "保存修改" }}
        </button>
      </template>
    </Modal>

    <ConfirmDialog
      :open="deleteOpen"
      title="删除事项"
      :message="`确定删除事项「${group ? groupDisplayName(group) : ''}」吗？\n事项内的任务不会被删除，也不会删除任务关系；任务会变为未归类，仍保留在待办列表中。`"
      confirm-text="删除事项"
      danger
      :busy="deleting"
      @confirm="confirmDelete"
      @cancel="deleteOpen = false"
    />
  </div>
</template>
