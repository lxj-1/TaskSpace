<script setup lang="ts">
import { ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import ConfirmDialog from "@/components/common/ConfirmDialog.vue";
import { errorMessage } from "@/services/apiError";
import { templateApi } from "@/services/templateApi";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { StepDraft, TaskTemplate } from "@/types/template";
import { formatShortDateTime } from "@/utils/format";
import TemplateStepEditor from "./TemplateStepEditor.vue";

const props = defineProps<{
  mode: "create" | "edit";
  template: TaskTemplate | null;
}>();

const emit = defineEmits<{
  (e: "saved", template: TaskTemplate): void;
  (e: "deleted"): void;
  (e: "cancel"): void;
  (e: "use"): void;
}>();

const name = ref("");
const description = ref("");
const steps = ref<StepDraft[]>([]);
const error = ref("");
const saving = ref(false);
const showDelete = ref(false);
const deleting = ref(false);

function loadDraft() {
  error.value = "";
  if (props.mode === "edit" && props.template) {
    name.value = props.template.name;
    description.value = props.template.description;
    steps.value = props.template.steps.map((s) => ({
      key: s.id,
      id: s.id,
      title: s.title,
    }));
  } else {
    name.value = "";
    description.value = "";
    steps.value = [];
  }
}

watch(
  () => [props.mode, props.template?.id, props.template?.updatedAt] as const,
  loadDraft,
  { immediate: true },
);

async function save() {
  const wsId = workspaceStore.state.activeId;
  if (!wsId || saving.value) return;
  error.value = "";
  const templateName = name.value.trim();
  if (!templateName) {
    error.value = "请输入模板名称";
    return;
  }
  const stepPayload: { id?: string; title: string }[] = [];
  for (let i = 0; i < steps.value.length; i += 1) {
    const title = steps.value[i].title.trim();
    if (!title) {
      error.value = `第 ${i + 1} 个步骤的标题不能为空`;
      return;
    }
    stepPayload.push({ id: steps.value[i].id, title });
  }

  saving.value = true;
  try {
    let saved: TaskTemplate;
    if (props.mode === "create") {
      saved = await templateApi.create({
        workspaceId: wsId,
        name: templateName,
        description: description.value,
        steps: stepPayload,
      });
      uiStore.toast.success("模板已创建");
    } else if (props.template) {
      saved = await templateApi.update({
        workspaceId: wsId,
        id: props.template.id,
        name: templateName,
        description: description.value,
        steps: stepPayload,
      });
      uiStore.toast.success("模板已保存");
    } else {
      return;
    }
    error.value = "";
    emit("saved", saved);
  } catch (err) {
    error.value = errorMessage(err);
    uiStore.toast.error(error.value);
  } finally {
    saving.value = false;
  }
}

async function confirmDelete() {
  const wsId = workspaceStore.state.activeId;
  const template = props.template;
  if (!wsId || !template || deleting.value) return;
  deleting.value = true;
  try {
    await templateApi.delete(wsId, template.id);
    uiStore.toast.success("模板已删除，历史待办不受影响");
    showDelete.value = false;
    emit("deleted");
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    deleting.value = false;
  }
}
</script>

<template>
  <div class="card flex flex-col">
    <header class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-100 px-5 py-3.5">
      <div>
        <h2 class="text-sm font-semibold text-slate-700">
          {{ mode === "create" ? "新建模板" : "编辑模板" }}
        </h2>
        <p class="mt-0.5 text-[11px] text-slate-400">
          {{
            mode === "create"
              ? "定义一套可复用的执行步骤"
              : `更新于 ${formatShortDateTime(template?.updatedAt ?? 0)} · 修改模板不会影响已创建的待办`
          }}
        </p>
      </div>
      <div v-if="mode === 'edit'" class="flex items-center gap-1.5">
        <button
          class="btn-secondary !py-1.5 !text-xs"
          type="button"
          @click="emit('use')"
        >
          <AppIcon name="plus" :size="14" />
          从模板创建待办
        </button>
        <button
          class="btn-ghost !px-2 !py-1.5 !text-xs hover:!bg-rose-50 hover:!text-rose-600"
          type="button"
          @click="showDelete = true"
        >
          <AppIcon name="trash" :size="14" />
          删除
        </button>
      </div>
    </header>

    <div class="space-y-4 px-5 py-4">
      <div>
        <label class="label" for="template-name">模板名称 *</label>
        <input
          id="template-name"
          v-model="name"
          class="input"
          type="text"
          maxlength="100"
          placeholder="例如：版本发布流程、周报撰写"
          autocomplete="off"
        />
      </div>

      <div>
        <label class="label" for="template-description">模板说明</label>
        <textarea
          id="template-description"
          v-model="description"
          class="input min-h-[68px] resize-y leading-5"
          maxlength="5000"
          placeholder="可选：说明这个模板的适用场景"
        />
      </div>

      <TemplateStepEditor v-model="steps" />

      <p v-if="error" class="text-xs font-medium text-rose-600">{{ error }}</p>
    </div>

    <footer class="flex items-center justify-end gap-2 border-t border-slate-100 px-5 py-3">
      <button
        v-if="mode === 'create'"
        class="btn-secondary"
        type="button"
        :disabled="saving"
        @click="emit('cancel')"
      >
        取消
      </button>
      <button class="btn-primary" type="button" :disabled="saving" @click="save">
        <AppIcon v-if="!saving" name="check" :size="15" />
        {{ saving ? "保存中…" : mode === "create" ? "创建模板" : "保存修改" }}
      </button>
    </footer>

    <ConfirmDialog
      :open="showDelete"
      title="删除模板"
      :message="`确定删除模板「${template?.name ?? ''}」吗？\n已通过这些模板创建的待办及其步骤会完整保留，不受影响。`"
      confirm-text="删除模板"
      danger
      :busy="deleting"
      @confirm="confirmDelete"
      @cancel="showDelete = false"
    />
  </div>
</template>
