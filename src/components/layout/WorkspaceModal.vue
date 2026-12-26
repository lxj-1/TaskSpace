<script setup lang="ts">
import { computed, reactive, ref, watch } from "vue";
import { open } from "@tauri-apps/plugin-dialog";

import Modal from "@/components/common/Modal.vue";
import AppIcon from "@/components/common/AppIcon.vue";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import { settingsStore } from "@/stores/settings";

const form = reactive({ name: "", path: "" });
const error = ref("");
const busy = ref(false);

const modal = computed(() => uiStore.state.workspaceModal);
const target = computed(
  () =>
    workspaceStore.state.workspaces.find((w) => w.id === modal.value.workspaceId) ??
    null,
);

const title = computed(() => {
  if (modal.value.mode === "rename") return "重命名工作空间";
  if (modal.value.mode === "relocate") return "重新定位工作空间";
  return "新建工作空间";
});

watch(
  () => [modal.value.open, modal.value.mode, modal.value.workspaceId],
  ([isOpen]) => {
    if (!isOpen) return;
    error.value = "";
    busy.value = false;
    if (modal.value.mode === "create") {
      form.name = "";
      form.path = settingsStore.state.appInfo?.defaultWorkspaceRoot ?? "";
      if (!settingsStore.state.appInfo) void settingsStore.loadAppInfo();
    } else if (modal.value.mode === "rename") {
      form.name = target.value?.name ?? "";
      form.path = "";
    } else {
      form.name = target.value?.name ?? "";
      form.path = "";
    }
  },
  { immediate: true },
);

// appInfo 稍后加载完成时补齐默认路径（仅新建且用户尚未修改）
watch(
  () => settingsStore.state.appInfo?.defaultWorkspaceRoot,
  (root) => {
    if (modal.value.open && modal.value.mode === "create" && !form.path && root) {
      form.path = root;
    }
  },
);

async function pickDirectory() {
  try {
    const selected = await open({
      directory: true,
      multiple: false,
      title: modal.value.mode === "relocate" ? "选择移动后的工作空间目录" : "选择工作空间存放目录",
      defaultPath: form.path || undefined,
    });
    if (typeof selected === "string" && selected) form.path = selected;
  } catch (err) {
    uiStore.toast.error(`无法打开目录选择器：${String(err)}`);
  }
}

async function submit() {
  if (busy.value) return;
  const name = form.name.trim();
  const path = form.path.trim();
  error.value = "";

  if (modal.value.mode === "relocate") {
    if (!path) {
      error.value = "请选择工作空间当前所在的目录";
      return;
    }
    busy.value = true;
    const ok = await workspaceStore.relocate(modal.value.workspaceId!, path);
    busy.value = false;
    if (ok) uiStore.closeWorkspaceModal();
    return;
  }

  if (!name) {
    error.value = "请输入工作空间名称";
    return;
  }
  if (modal.value.mode === "create" && !path) {
    error.value = "请选择工作空间存放目录";
    return;
  }

  busy.value = true;
  if (modal.value.mode === "create") {
    const info = await workspaceStore.create(name, path);
    busy.value = false;
    if (info) uiStore.closeWorkspaceModal();
  } else {
    const ok = await workspaceStore.rename(modal.value.workspaceId!, name);
    busy.value = false;
    if (ok) uiStore.closeWorkspaceModal();
  }
}

const hints = computed(() => {
  if (modal.value.mode === "create") {
    return `将在所选目录下创建名为「${form.name.trim() || "工作空间名称"}」的独立文件夹，并初始化专属 SQLite 数据库。`;
  }
  if (modal.value.mode === "rename") {
    return "重命名会同步更新工作空间注册信息、workspace.json 与数据库元数据，不影响已有待办。";
  }
  return "请选择工作空间被移动后的文件夹（其中需包含 workspace.db）。重定位前需确保工作空间处于关闭状态。";
});
</script>

<template>
  <Modal
    :open="modal.open"
    :title="title"
    width="480px"
    :close-on-backdrop="!busy"
    @close="!busy && uiStore.closeWorkspaceModal()"
  >
    <form class="space-y-4" @submit.prevent="submit">
      <div v-if="modal.mode !== 'relocate'">
        <label class="label" for="workspace-name">工作空间名称</label>
        <input
          id="workspace-name"
          v-model="form.name"
          class="input"
          type="text"
          maxlength="80"
          placeholder="例如：Company_A、个人待办"
          autocomplete="off"
          autofocus
        />
      </div>

      <div v-if="modal.mode !== 'rename'">
        <label class="label" for="workspace-path">
          {{ modal.mode === "relocate" ? "工作空间目录" : "存放目录" }}
        </label>
        <div class="flex gap-2">
          <input
            id="workspace-path"
            v-model="form.path"
            class="input flex-1"
            type="text"
            :placeholder="modal.mode === 'relocate' ? '请选择已移动到新位置的目录' : '请选择目录'"
            spellcheck="false"
          />
          <button class="btn-secondary shrink-0" type="button" @click="pickDirectory">
            <AppIcon name="folder" :size="15" />
            选择目录
          </button>
        </div>
      </div>

      <p class="rounded-lg bg-slate-50 px-3 py-2 text-xs leading-5 text-slate-500">
        {{ hints }}
      </p>
      <p v-if="error" class="text-xs font-medium text-rose-600">{{ error }}</p>
    </form>

    <template #footer>
      <button
        class="btn-secondary"
        type="button"
        :disabled="busy"
        @click="uiStore.closeWorkspaceModal()"
      >
        取消
      </button>
      <button class="btn-primary" type="button" :disabled="busy" @click="submit">
        {{ busy ? "处理中…" : modal.mode === "create" ? "创建空间" : "保存" }}
      </button>
    </template>
  </Modal>
</template>
