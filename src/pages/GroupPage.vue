<script setup lang="ts">
import { computed, onMounted, reactive, ref } from "vue";
import { RouterLink, useRouter } from "vue-router";

import AppIcon from "@/components/common/AppIcon.vue";
import ConfirmDialog from "@/components/common/ConfirmDialog.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import Modal from "@/components/common/Modal.vue";
import { groupStore } from "@/stores/group";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { TaskGroupSummary } from "@/types/task";
import { formatDateTime, formatShortDateTime } from "@/utils/format";
import { groupDisplayName } from "@/utils/group";

const router = useRouter();
const ws = computed(() => workspaceStore.activeWorkspace.value);
const loading = computed(
  () =>
    workspaceStore.state.loading ||
    (groupStore.state.listLoading && groupStore.state.groups.length === 0),
);

const modalOpen = ref(false);
const modalMode = ref<"create" | "edit">("create");
const editingId = ref<string | null>(null);
/** 正在编辑的事项是否为未命名事项（允许暂不填写名称，仅补充描述） */
const editingWasUnnamed = ref(false);
const form = reactive({ name: "", description: "" });
const formError = ref("");
const saving = ref(false);

const deleteTarget = ref<TaskGroupSummary | null>(null);
const deleting = ref(false);

onMounted(() => {
  if (ws.value) void groupStore.loadGroups();
});

function openCreate(): void {
  if (!ws.value) {
    uiStore.openWorkspaceModal("create");
    return;
  }
  modalMode.value = "create";
  editingId.value = null;
  editingWasUnnamed.value = false;
  form.name = "";
  form.description = "";
  formError.value = "";
  modalOpen.value = true;
}

function openEdit(group: TaskGroupSummary): void {
  modalMode.value = "edit";
  editingId.value = group.id;
  editingWasUnnamed.value = group.isUnnamed;
  form.name = group.isUnnamed ? "" : group.name;
  form.description = group.description;
  formError.value = "";
  modalOpen.value = true;
}

async function save(): Promise<void> {
  if (saving.value) return;
  const name = form.name.trim();
  const allowUnnamed = modalMode.value === "edit" && editingWasUnnamed.value;
  if (!name && !allowUnnamed) {
    formError.value = "请输入事项名称";
    return;
  }
  saving.value = true;
  const description = form.description.trim();
  const result =
    modalMode.value === "create"
      ? await groupStore.createGroup(name, description)
      : editingId.value
        ? await groupStore.updateGroup(editingId.value, { name, description })
        : null;
  saving.value = false;
  if (result) modalOpen.value = false;
}

async function confirmDelete(): Promise<void> {
  const target = deleteTarget.value;
  if (!target || deleting.value) return;
  deleting.value = true;
  const ok = await groupStore.deleteGroup(target.id);
  deleting.value = false;
  if (ok) deleteTarget.value = null;
}

function openGroup(group: TaskGroupSummary): void {
  void router.push(`/groups/${group.id}`);
}
</script>

<template>
  <div class="flex flex-1 flex-col">
    <header class="flex flex-wrap items-end justify-between gap-3 px-6 pb-4 pt-6">
      <div>
        <h1 class="text-xl font-semibold text-slate-800">事项</h1>
        <p class="mt-0.5 text-xs text-slate-400">
          {{
            ws
              ? `${ws.name} · ${groupStore.state.groups.length} 个进行中的事项`
              : "按事项组织任务、关系与时间线"
          }}
        </p>
      </div>
      <button class="btn-primary" type="button" @click="openCreate">
        <AppIcon name="plus" :size="16" />
        新建事项
      </button>
    </header>

    <div class="flex-1 px-6 pb-8">
      <EmptyState
        v-if="!ws"
        icon="database"
        title="请先创建或打开工作空间"
        description="事项保存在工作空间内，每个工作空间拥有独立的事项与任务。"
      >
        <RouterLink to="/settings" class="btn-secondary">前往设置</RouterLink>
      </EmptyState>

      <div
        v-else-if="loading"
        class="grid gap-3 md:grid-cols-2"
      >
        <div
          v-for="i in 4"
          :key="i"
          class="h-[112px] animate-pulse rounded-xl bg-surface-raised ring-1 ring-slate-200/60"
        />
      </div>

      <template v-else>
        <div v-if="groupStore.state.groups.length" class="grid gap-3 md:grid-cols-2">
          <div
            v-for="group in groupStore.state.groups"
            :key="group.id"
            class="group cursor-pointer rounded-xl border border-slate-200 bg-surface-raised px-4 py-3.5 transition hover:border-accent/40 hover:shadow-sm"
            @click="openGroup(group)"
          >
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <h2 class="flex items-center gap-1.5 truncate text-sm font-semibold text-slate-800">
                  <span class="truncate" :class="group.isUnnamed ? 'text-slate-500' : ''">
                    {{ groupDisplayName(group) }}
                  </span>
                  <span
                    v-if="group.isUnnamed"
                    class="tag shrink-0 bg-amber-50 text-[10px] text-amber-700"
                  >
                    待命名
                  </span>
                </h2>
                <p class="mt-0.5 line-clamp-1 text-[11px] text-slate-400">
                  {{
                    group.isUnnamed
                      ? group.description || "为事项设置名称，方便后续查找"
                      : group.description || "暂无描述"
                  }}
                </p>
              </div>
              <div class="flex shrink-0 items-center gap-0.5 opacity-0 transition group-hover:opacity-100">
                <button
                  class="btn-icon !h-7 !w-7"
                  type="button"
                  :title="group.isUnnamed ? '为事项命名' : '编辑事项'"
                  @click.stop="openEdit(group)"
                >
                  <AppIcon name="edit" :size="14" />
                </button>
                <button
                  class="btn-icon !h-7 !w-7 hover:!bg-rose-50 hover:!text-rose-600"
                  type="button"
                  title="删除事项"
                  @click.stop="deleteTarget = group"
                >
                  <AppIcon name="trash" :size="14" />
                </button>
              </div>
            </div>

            <div class="mt-2.5 flex flex-wrap items-center gap-1.5 text-[11px]">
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
            </div>
            <div class="mt-2 flex flex-wrap gap-x-3 gap-y-0.5 text-[10px] text-slate-400">
              <span>创建于 {{ formatDateTime(group.createdAt) }}</span>
              <span>最近活动 {{ formatShortDateTime(group.lastActivityAt) }}</span>
            </div>
          </div>
        </div>

        <EmptyState
          v-else
          icon="folder"
          title="还没有事项"
          description="事项用于把围绕同一目标的任务、任务关系和时间线组织在一起。"
        >
          <button class="btn-secondary" type="button" @click="openCreate">
            <AppIcon name="plus" :size="15" />
            新建事项
          </button>
        </EmptyState>
      </template>
    </div>

    <Modal
      :open="modalOpen"
      :title="
        modalMode === 'create'
          ? '新建事项'
          : editingWasUnnamed
            ? '为事项命名'
            : '编辑事项'
      "
      width="480px"
      :close-on-backdrop="!saving"
      @close="!saving && (modalOpen = false)"
    >
      <form class="space-y-3" @submit.prevent="save">
        <div>
          <label class="label" for="group-name">
            事项名称{{ modalMode === "create" || !editingWasUnnamed ? " *" : "（可稍后补充）" }}
          </label>
          <input
            id="group-name"
            v-model="form.name"
            class="input"
            type="text"
            maxlength="100"
            :placeholder="
              editingWasUnnamed
                ? '为事项设置名称，方便后续查找'
                : '例如：SSD1963 显示屏驱动'
            "
            autocomplete="off"
          />
        </div>
        <div>
          <label class="label" for="group-desc">事项描述</label>
          <textarea
            id="group-desc"
            v-model="form.description"
            class="input min-h-[84px] resize-y leading-5"
            maxlength="5000"
            placeholder="可选：记录事项目标、范围或背景"
          />
        </div>
        <p v-if="formError" class="text-xs font-medium text-rose-600">{{ formError }}</p>
      </form>
      <template #footer>
        <button class="btn-secondary" type="button" :disabled="saving" @click="modalOpen = false">
          取消
        </button>
        <button class="btn-primary" type="button" :disabled="saving" @click="save">
          {{ saving ? "保存中…" : modalMode === "create" ? "创建事项" : "保存修改" }}
        </button>
      </template>
    </Modal>

    <ConfirmDialog
      :open="deleteTarget !== null"
      title="删除事项"
      :message="`确定删除事项「${deleteTarget ? groupDisplayName(deleteTarget) : ''}」吗？\n删除后，事项内的任务不会被删除，也不会删除任务关系；这些任务会变为未归类，仍保留在待办列表中。`"
      confirm-text="删除事项"
      danger
      :busy="deleting"
      @confirm="confirmDelete"
      @cancel="deleteTarget = null"
    />
  </div>
</template>
