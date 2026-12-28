<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { useRouter } from "vue-router";

import AppIcon from "@/components/common/AppIcon.vue";
import Modal from "@/components/common/Modal.vue";
import { groupStore } from "@/stores/group";
import { settingsStore } from "@/stores/settings";
import { taskStore } from "@/stores/task";
import type { TaskTemplate } from "@/types/template";
import { fromDateTimeLocal } from "@/utils/format";
import { groupDisplayName } from "@/utils/group";

const props = defineProps<{
  open: boolean;
  template: TaskTemplate | null;
}>();

const emit = defineEmits<{ (e: "close"): void }>();

const router = useRouter();
const NEW_GROUP = "__new__";
const form = reactive({
  title: "",
  description: "",
  dueAt: "",
  reminderAt: "",
  priority: 0,
  currentAction: "",
  groupId: "",
  newGroupName: "",
});
const groups = computed(() => groupStore.state.groups);
const requireGroup = computed(() => settingsStore.requireTaskGroup.value);
const completedStepIds = ref<string[]>([]);
const error = ref("");
const busy = ref(false);

watch(
  () => props.open,
  (open) => {
    if (!open || !props.template) return;
    form.title = props.template.name;
    form.description = props.template.description;
    form.dueAt = "";
    form.reminderAt = "";
    form.priority = 0;
    form.currentAction = "";
    form.groupId = "";
    form.newGroupName = "";
    completedStepIds.value = [];
    error.value = "";
    busy.value = false;
    void groupStore.loadGroups();
    void settingsStore.ensureSettings();
  },
);

function toggleStep(id: string) {
  const index = completedStepIds.value.indexOf(id);
  if (index >= 0) completedStepIds.value.splice(index, 1);
  else completedStepIds.value.push(id);
}

async function submit() {
  if (!props.template || busy.value) return;
  error.value = "";
  const dueAt = form.dueAt ? fromDateTimeLocal(form.dueAt) : null;
  if (form.dueAt && dueAt == null) {
    error.value = "截止时间格式无效";
    return;
  }
  let reminderAt: number | null = null;
  if (form.reminderAt) {
    reminderAt = fromDateTimeLocal(form.reminderAt);
    if (reminderAt == null) {
      error.value = "提醒时间格式无效";
      return;
    }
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
  if (requireGroup.value && !groupId) {
    error.value = "请选择所属事项，或新建一个事项";
    return;
  }
  busy.value = true;
  const created = await taskStore.createTaskFromTemplate({
    templateId: props.template.id,
    title: form.title.trim() || undefined,
    description: form.description,
    dueAt,
    reminderAt,
    priority: form.priority,
    completedStepIds: [...completedStepIds.value],
    groupId,
    currentAction: form.currentAction.trim() || null,
  });
  busy.value = false;
  if (created) {
    emit("close");
    void router.push("/todo");
  }
}
</script>

<template>
  <Modal
    :open="open"
    :title="`从模板创建待办${template ? ' · ' + template.name : ''}`"
    width="520px"
    :close-on-backdrop="!busy"
    @close="!busy && emit('close')"
  >
    <form class="space-y-4" @submit.prevent="submit">
      <div>
        <label class="label" for="tpl-task-title">待办标题</label>
        <input
          id="tpl-task-title"
          v-model="form.title"
          class="input"
          type="text"
          maxlength="300"
          placeholder="留空则使用模板名称"
          autocomplete="off"
        />
      </div>

      <div>
        <label class="label" for="tpl-task-description">基础说明</label>
        <textarea
          id="tpl-task-description"
          v-model="form.description"
          class="input min-h-[64px] resize-y leading-5"
          maxlength="20000"
        />
      </div>

      <div>
        <label class="label" for="tpl-task-action">当前行动（可选）</label>
        <input
          id="tpl-task-action"
          v-model="form.currentAction"
          class="input"
          type="text"
          maxlength="500"
          placeholder="当前最应该执行的具体行动"
          autocomplete="off"
        />
      </div>

      <div>
        <label class="label" for="tpl-task-group">
          所属事项{{ requireGroup ? " *" : "（可选）" }}
        </label>
        <select id="tpl-task-group" v-model="form.groupId" class="input">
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
          placeholder="输入新事项名称，创建时一并创建"
          autocomplete="off"
        />
      </div>

      <div class="grid grid-cols-2 gap-3">
        <div>
          <label class="label" for="tpl-task-due">截止时间（可选）</label>
          <input
            id="tpl-task-due"
            v-model="form.dueAt"
            class="input"
            type="datetime-local"
          />
        </div>
        <div>
          <label class="label" for="tpl-task-reminder">提醒时间（可选）</label>
          <input
            id="tpl-task-reminder"
            v-model="form.reminderAt"
            class="input"
            type="datetime-local"
          />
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

      <div v-if="template">
        <span class="label">模板步骤（勾选当前已完成的步骤）</span>
        <div
          v-if="template.steps.length"
          class="space-y-1.5 rounded-lg border border-slate-200 bg-slate-50/70 px-3 py-2.5"
        >
          <label
            v-for="step in template.steps"
            :key="step.id"
            class="flex cursor-pointer items-center gap-2 text-sm text-slate-700"
          >
            <input
              type="checkbox"
              class="h-3.5 w-3.5 rounded border-slate-300 text-accent-strong focus:ring-accent/60"
              :checked="completedStepIds.includes(step.id)"
              @change="toggleStep(step.id)"
            />
            <span :class="completedStepIds.includes(step.id) ? 'text-slate-600' : ''">
              {{ step.title }}
            </span>
            <span
              v-if="completedStepIds.includes(step.id)"
              class="tag ml-auto bg-emerald-50 text-emerald-600"
            >
              已完成
            </span>
          </label>
        </div>
        <p v-else class="text-xs text-slate-400">该模板暂无步骤，将创建一个普通待办。</p>
        <p class="mt-1.5 text-[11px] leading-4 text-slate-400">
          创建后任务步骤与模板相互独立，之后修改模板不会影响这条待办。
        </p>
      </div>

      <p v-if="error" class="text-xs font-medium text-rose-600">{{ error }}</p>
    </form>

    <template #footer>
      <button
        class="btn-secondary"
        type="button"
        :disabled="busy"
        @click="emit('close')"
      >
        取消
      </button>
      <button class="btn-primary" type="button" :disabled="busy" @click="submit">
        <AppIcon v-if="!busy" name="plus" :size="15" />
        {{ busy ? "创建中…" : "创建待办" }}
      </button>
    </template>
  </Modal>
</template>
