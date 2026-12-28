<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import Modal from "@/components/common/Modal.vue";
import { errorMessage } from "@/services/apiError";
import { taskApi } from "@/services/taskApi";
import { templateApi } from "@/services/templateApi";
import { groupStore } from "@/stores/group";
import { settingsStore } from "@/stores/settings";
import { taskStore } from "@/stores/task";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { TaskTemplate } from "@/types/template";
import { fromDateTimeLocal, toDateTimeLocal } from "@/utils/format";
import { groupDisplayName } from "@/utils/group";

const editor = computed(() => uiStore.state.taskEditor);
const wsId = computed(() => workspaceStore.state.activeId);

const templates = ref<TaskTemplate[]>([]);
const NEW_GROUP = "__new__";
const form = reactive({
  title: "",
  description: "",
  dueAt: "",
  reminderAt: "",
  priority: 0,
  templateId: "",
  scheduledDate: "",
  currentAction: "",
  /** 子串值："" 表示未归类；__new__ 表示新建事项；其余为事项 ID */
  groupId: "",
  newGroupName: "",
});
const groups = computed(() => groupStore.state.groups);
const requireGroup = computed(() => settingsStore.requireTaskGroup.value);
const completedStepIds = ref<string[]>([]);
const error = ref("");
const saving = ref(false);
const loading = ref(false);
const titleInput = ref<HTMLInputElement | null>(null);

const selectedTemplate = computed(
  () => templates.value.find((t) => t.id === form.templateId) ?? null,
);

const modalTitle = computed(() =>
  editor.value.mode === "create" ? "新建待办" : "编辑待办",
);

watch(
  () => [editor.value.open, editor.value.mode, editor.value.taskId] as const,
  async ([open]) => {
    if (!open) return;
    error.value = "";
    saving.value = false;
    loading.value = false;
    form.title = "";
    form.description = "";
    form.dueAt = "";
    form.reminderAt = "";
    form.priority = 0;
    form.templateId = "";
    form.currentAction = "";
    form.newGroupName = "";
    form.scheduledDate =
      editor.value.mode === "create" ? (editor.value.scheduledDate ?? "") : "";
    form.groupId =
      editor.value.mode === "create" ? (editor.value.presetGroupId ?? "") : "";
    completedStepIds.value = [];
    templates.value = [];

    if (!wsId.value) return;

    if (!groupStore.state.loaded) {
      void groupStore.loadGroups();
    }
    void settingsStore.ensureSettings();

    if (editor.value.mode === "create") {
      loading.value = true;
      try {
        const [tpls] = await Promise.all([
          templateApi.list(wsId.value),
          groupStore.loadGroups(),
        ]);
        templates.value = tpls;
      } catch {
        templates.value = [];
      } finally {
        loading.value = false;
      }
    } else if (editor.value.taskId) {
      loading.value = true;
      try {
        const [detail] = await Promise.all([
          taskApi.get(wsId.value, editor.value.taskId),
          groupStore.loadGroups(),
        ]);
        form.title = detail.task.title;
        form.description = detail.task.description;
        form.currentAction = detail.task.currentAction;
        form.groupId = detail.task.groupId ?? "";
        form.dueAt = toDateTimeLocal(detail.task.dueAt);
        form.priority = detail.task.priority;
        form.scheduledDate = detail.task.scheduledDate ?? "";
      } catch (err) {
        error.value = errorMessage(err);
      } finally {
        loading.value = false;
      }
    }
    window.setTimeout(() => titleInput.value?.focus(), 60);
  },
  { immediate: true },
);

function onTemplateChange() {
  completedStepIds.value = [];
}

function toggleCompletedStep(id: string) {
  const index = completedStepIds.value.indexOf(id);
  if (index >= 0) completedStepIds.value.splice(index, 1);
  else completedStepIds.value.push(id);
}

async function save() {
  if (saving.value || !wsId.value) return;
  error.value = "";
  const title = form.title.trim();
  if (!title) {
    error.value = "请输入待办标题";
    titleInput.value?.focus();
    return;
  }
  const dueAt = form.dueAt ? fromDateTimeLocal(form.dueAt) : null;
  if (form.dueAt && dueAt == null) {
    error.value = "截止时间格式无效";
    return;
  }
  const scheduledDate = form.scheduledDate || null;
  if (scheduledDate && !/^\d{4}-\d{2}-\d{2}$/.test(scheduledDate)) {
    error.value = "计划日期格式无效";
    return;
  }

  let groupId: string | null = null;
  if (form.groupId === NEW_GROUP) {
    const newName = form.newGroupName.trim();
    if (!newName) {
      error.value = "请输入新事项名称";
      return;
    }
    const created = await groupStore.createGroup(newName);
    if (!created) {
      error.value = "新建事项失败，请重试";
      return;
    }
    groupId = created.id;
  } else {
    groupId = form.groupId || null;
  }
  if (editor.value.mode === "create" && requireGroup.value && !groupId) {
    error.value = "请选择所属事项，或新建一个事项";
    return;
  }

  saving.value = true;
  if (editor.value.mode === "create") {
    let reminderAt: number | null = null;
    if (form.reminderAt) {
      reminderAt = fromDateTimeLocal(form.reminderAt);
      if (reminderAt == null) {
        error.value = "提醒时间格式无效";
        saving.value = false;
        return;
      }
    }
    const created = await taskStore.createTask({
      title,
      description: form.description,
      dueAt,
      reminderAt,
      priority: form.priority,
      templateId: form.templateId || null,
      completedStepIds: form.templateId ? [...completedStepIds.value] : [],
      scheduledDate,
      groupId,
      currentAction: form.currentAction.trim() || null,
    });
    saving.value = false;
    if (created) uiStore.closeTaskEditor();
  } else {
    const taskId = editor.value.taskId;
    if (!taskId) {
      saving.value = false;
      return;
    }
    const updated = await taskStore.updateTask({
      id: taskId,
      title,
      description: form.description,
      priority: form.priority,
      dueAt,
      scheduledDate,
      groupId,
      currentAction: form.currentAction.trim(),
    });
    saving.value = false;
    if (updated) {
      uiStore.toast.success("待办已更新");
      uiStore.closeTaskEditor();
    }
  }
}
</script>

<template>
  <Modal
    :open="editor.open"
    :title="modalTitle"
    width="520px"
    :close-on-backdrop="!saving"
    @close="!saving && uiStore.closeTaskEditor()"
  >
    <div
      v-if="loading"
      class="flex items-center justify-center gap-2 py-10 text-sm text-slate-400"
    >
      <div
        class="h-4 w-4 animate-spin rounded-full border-2 border-slate-200 border-t-accent"
      />
      加载中…
    </div>

    <form v-else class="space-y-4" @submit.prevent="save">
      <div>
        <label class="label" for="task-title">待办标题 *</label>
        <input
          id="task-title"
          ref="titleInput"
          v-model="form.title"
          class="input"
          type="text"
          maxlength="300"
          placeholder="要做什么？"
          autocomplete="off"
        />
      </div>

      <div>
        <label class="label" for="task-current-action">当前行动（可选）</label>
        <input
          id="task-current-action"
          v-model="form.currentAction"
          class="input"
          type="text"
          maxlength="500"
          placeholder="当前最应该执行的具体行动，例如：先确认初始化时序"
          autocomplete="off"
        />
      </div>

      <div>
        <label class="label" for="task-group">
          所属事项{{ requireGroup && editor.mode === "create" ? " *" : "（可选）" }}
        </label>
        <select id="task-group" v-model="form.groupId" class="input">
          <option value="">不归入任何事项</option>
          <option v-for="g in groups" :key="g.id" :value="g.id">{{ groupDisplayName(g) }}</option>
          <option :value="NEW_GROUP">＋ 新建事项…</option>
        </select>
        <input
          v-if="form.groupId === NEW_GROUP"
          v-model="form.newGroupName"
          class="input mt-1.5"
          type="text"
          maxlength="100"
          placeholder="输入新事项名称，保存时一并创建"
          autocomplete="off"
        />
        <p
          v-if="requireGroup && editor.mode === 'create'"
          class="mt-1 text-[11px] leading-4 text-slate-400"
        >
          已在设置中开启「创建任务时必须选择所属事项」；从事项详情页创建时会自动继承该事项。
        </p>
      </div>

      <div>
        <label class="label" for="task-description">基础说明</label>
        <textarea
          id="task-description"
          v-model="form.description"
          class="input min-h-[76px] resize-y leading-5"
          maxlength="20000"
          placeholder="可选：补充背景、目标或参考信息"
        />
      </div>

      <div class="grid grid-cols-2 gap-3">
        <div>
          <label class="label" for="task-due">截止时间（可选）</label>
          <div class="flex items-center gap-1">
            <input
              id="task-due"
              v-model="form.dueAt"
              class="input flex-1"
              type="datetime-local"
            />
            <button
              v-if="form.dueAt"
              class="btn-icon"
              type="button"
              title="清除截止时间"
              @click="form.dueAt = ''"
            >
              <AppIcon name="x" :size="14" />
            </button>
          </div>
        </div>

        <div>
          <label class="label" for="task-scheduled">计划完成日期（可选）</label>
          <div class="flex items-center gap-1">
            <input
              id="task-scheduled"
              v-model="form.scheduledDate"
              class="input flex-1"
              type="date"
            />
            <button
              v-if="form.scheduledDate"
              class="btn-icon"
              type="button"
              title="取消计划日期"
              @click="form.scheduledDate = ''"
            >
              <AppIcon name="x" :size="14" />
            </button>
          </div>
        </div>

        <div v-if="editor.mode === 'create'" class="col-span-2">
          <label class="label" for="task-reminder">提醒时间（可选）</label>
          <div class="flex items-center gap-1">
            <input
              id="task-reminder"
              v-model="form.reminderAt"
              class="input flex-1"
              type="datetime-local"
            />
            <button
              v-if="form.reminderAt"
              class="btn-icon"
              type="button"
              title="取消提醒"
              @click="form.reminderAt = ''"
            >
              <AppIcon name="x" :size="14" />
            </button>
          </div>
        </div>
      </div>

      <div>
        <span class="label">优先级</span>
        <div class="inline-flex rounded-lg bg-slate-100 p-0.5">
          <button
            type="button"
            class="rounded-md px-3 py-1 text-xs font-medium transition"
            :class="
              form.priority === 0
                ? 'bg-surface-raised text-slate-800 shadow-sm'
                : 'text-slate-500 hover:text-slate-700'
            "
            @click="form.priority = 0"
          >
            普通
          </button>
          <button
            type="button"
            class="flex items-center gap-1 rounded-md px-3 py-1 text-xs font-medium transition"
            :class="
              form.priority === 1
                ? 'bg-surface-raised text-rose-600 shadow-sm'
                : 'text-slate-500 hover:text-slate-700'
            "
            @click="form.priority = 1"
          >
            <AppIcon name="flag" :size="12" />
            重要
          </button>
        </div>
      </div>

      <div v-if="editor.mode === 'create'">
        <label class="label" for="task-template">使用模板（可选）</label>
        <select
          id="task-template"
          v-model="form.templateId"
          class="input"
          @change="onTemplateChange"
        >
          <option value="">不使用模板</option>
          <option v-for="tpl in templates" :key="tpl.id" :value="tpl.id">
            {{ tpl.name }}（{{ tpl.steps.length }} 个步骤）
          </option>
        </select>

        <div
          v-if="selectedTemplate"
          class="mt-2 rounded-lg border border-slate-200 bg-slate-50/70 px-3 py-2.5"
        >
          <p class="mb-1.5 text-xs text-slate-500">
            勾选「已完成」的步骤，创建时直接标记为完成；其余步骤保持待办。
          </p>
          <div v-if="selectedTemplate.steps.length" class="space-y-1.5">
            <label
              v-for="step in selectedTemplate.steps"
              :key="step.id"
              class="flex cursor-pointer items-center gap-2 text-sm text-slate-700"
            >
              <input
                type="checkbox"
                class="h-3.5 w-3.5 rounded border-slate-300 text-accent-strong focus:ring-accent/60"
                :checked="completedStepIds.includes(step.id)"
                @change="toggleCompletedStep(step.id)"
              />
              <span>{{ step.title }}</span>
            </label>
          </div>
          <p v-else class="text-xs text-slate-400">该模板暂无步骤。</p>
        </div>
      </div>

      <p
        v-if="editor.mode === 'edit'"
        class="rounded-lg bg-slate-50 px-3 py-2 text-xs leading-5 text-slate-500"
      >
        提醒时间、步骤、过程记录与完成说明请在右侧详情面板中管理；计划完成日期、当前行动与所属事项可在此处或详情面板中调整。
      </p>

      <p v-if="error" class="text-xs font-medium text-rose-600">{{ error }}</p>
    </form>

    <template #footer>
      <button
        class="btn-secondary"
        type="button"
        :disabled="saving"
        @click="uiStore.closeTaskEditor()"
      >
        取消
      </button>
      <button
        class="btn-primary"
        type="button"
        :disabled="saving || loading"
        @click="save"
      >
        <AppIcon v-if="!saving" :name="editor.mode === 'create' ? 'plus' : 'check'" :size="15" />
        {{ saving ? "保存中…" : editor.mode === "create" ? "创建" : "保存修改" }}
      </button>
    </template>
  </Modal>
</template>
