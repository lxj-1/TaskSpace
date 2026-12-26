<script setup lang="ts">
import { computed, ref, watch } from "vue";

import AppIcon from "@/components/common/AppIcon.vue";
import EmptyState from "@/components/common/EmptyState.vue";
import TemplateCreateModal from "@/components/template/TemplateCreateModal.vue";
import TemplateEditor from "@/components/template/TemplateEditor.vue";
import TemplateList from "@/components/template/TemplateList.vue";
import { errorMessage } from "@/services/apiError";
import { templateApi } from "@/services/templateApi";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { TaskTemplate } from "@/types/template";

const wsId = computed(() => workspaceStore.state.activeId);
const templates = ref<TaskTemplate[]>([]);
const loading = ref(false);
const selectedId = ref<string | null>(null);
const creatingNew = ref(false);
const createModalOpen = ref(false);

const selectedTemplate = computed(
  () => templates.value.find((t) => t.id === selectedId.value) ?? null,
);

async function refresh() {
  if (!wsId.value) {
    templates.value = [];
    selectedId.value = null;
    return;
  }
  loading.value = true;
  try {
    const list = await templateApi.list(wsId.value);
    templates.value = list;
    if (!creatingNew.value) {
      if (!selectedId.value || !list.some((t) => t.id === selectedId.value)) {
        selectedId.value = list[0]?.id ?? null;
      }
    }
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    loading.value = false;
  }
}

watch(
  wsId,
  () => {
    selectedId.value = null;
    creatingNew.value = false;
    createModalOpen.value = false;
    void refresh();
  },
  { immediate: true },
);

function selectTemplate(id: string) {
  creatingNew.value = false;
  selectedId.value = id;
}

function startNew() {
  creatingNew.value = true;
  selectedId.value = null;
}

function cancelNew() {
  creatingNew.value = false;
  if (!selectedId.value) selectedId.value = templates.value[0]?.id ?? null;
}

async function onSaved(template: TaskTemplate) {
  creatingNew.value = false;
  selectedId.value = template.id;
  await refresh();
}

async function onDeleted() {
  selectedId.value = null;
  creatingNew.value = false;
  await refresh();
}
</script>

<template>
  <div class="flex flex-1 flex-col">
    <header class="flex items-end justify-between gap-4 px-6 pb-4 pt-6">
      <div>
        <h1 class="text-xl font-semibold text-slate-800">模板</h1>
        <p class="mt-0.5 text-xs text-slate-400">
          把重复流程沉淀为模板，创建待办时自动带入步骤，并按当前进度预勾选已完成步骤。
        </p>
      </div>
    </header>

    <div class="flex-1 px-6 pb-8">
      <EmptyState
        v-if="!wsId"
        icon="layers"
        title="请先选择工作空间"
        description="模板属于当前工作空间，请先在左侧选择或创建一个工作空间。"
      />

      <div v-else class="flex items-start gap-4">
        <div class="w-[280px] shrink-0">
          <TemplateList
            :templates="templates"
            :selected-id="selectedId"
            :loading="loading"
            @select="selectTemplate"
            @create="startNew"
          />
        </div>

        <div class="min-w-0 flex-1">
          <TemplateEditor
            v-if="creatingNew || selectedTemplate"
            :key="creatingNew ? 'new' : selectedTemplate!.id"
            :mode="creatingNew ? 'create' : 'edit'"
            :template="creatingNew ? null : selectedTemplate"
            @saved="onSaved"
            @deleted="onDeleted"
            @cancel="cancelNew"
            @use="createModalOpen = true"
          />
          <div v-else class="card">
            <EmptyState
              icon="layers"
              title="选择或创建一个模板"
              description="从左侧选择模板进行编辑，或点击「新建模板」定义一套可复用的步骤清单。"
            >
              <button class="btn-primary" type="button" @click="startNew">
                <AppIcon name="plus" :size="15" />
                新建模板
              </button>
            </EmptyState>
          </div>
        </div>
      </div>
    </div>

    <TemplateCreateModal
      :open="createModalOpen"
      :template="selectedTemplate"
      @close="createModalOpen = false"
    />
  </div>
</template>
