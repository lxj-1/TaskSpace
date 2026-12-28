<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { open } from "@tauri-apps/plugin-dialog";

import AppIcon from "@/components/common/AppIcon.vue";
import ConfirmDialog from "@/components/common/ConfirmDialog.vue";
import AppearanceSettings from "@/components/settings/AppearanceSettings.vue";
import GlobalShortcutSettings from "@/components/settings/GlobalShortcutSettings.vue";
import TaskPreferencesSettings from "@/components/settings/TaskPreferencesSettings.vue";
import { errorMessage } from "@/services/apiError";
import { workspaceApi } from "@/services/workspaceApi";
import { settingsStore } from "@/stores/settings";
import { uiStore } from "@/stores/ui";
import { workspaceStore } from "@/stores/workspace";
import type { BackupVerification, WorkspaceInfo } from "@/types/workspace";
import { formatDateTime, initialOf, joinPath, sanitizeFileName } from "@/utils/format";

const wsList = computed(() => workspaceStore.state.workspaces);
const activeId = computed(() => workspaceStore.state.activeId);
const appInfo = computed(() => settingsStore.state.appInfo);

// ---- 工作空间操作 ----
async function openWorkspace(ws: WorkspaceInfo) {
  await workspaceStore.select(ws.id);
}

function renameWs(ws: WorkspaceInfo) {
  uiStore.openWorkspaceModal("rename", ws.id);
}

function relocateWs(ws: WorkspaceInfo) {
  uiStore.openWorkspaceModal("relocate", ws.id);
}

async function setDefault(ws: WorkspaceInfo) {
  await workspaceStore.setDefault(ws.id);
}

async function toggleAgent(ws: WorkspaceInfo) {
  await workspaceStore.setAgentAccess(ws.id, !ws.agentEnabled);
}

function statusText(ws: WorkspaceInfo): string {
  if (ws.status === "missing") return "路径丢失";
  if (ws.status === "invalid") return "数据库异常";
  return ws.isOpen ? "已打开" : "正常";
}

function statusClass(ws: WorkspaceInfo): string {
  if (ws.status === "missing") return "bg-amber-50 text-amber-700";
  if (ws.status === "invalid") return "bg-rose-50 text-rose-600";
  return "bg-emerald-50 text-emerald-600";
}

// ---- 备份 ----
const backupWorkspaceId = ref("");
const backingUp = ref(false);
const lastBackupPath = ref("");

watch(
  () => wsList.value.map((w) => w.id).join(","),
  () => {
    const list = wsList.value;
    if (!backupWorkspaceId.value || !list.some((w) => w.id === backupWorkspaceId.value)) {
      backupWorkspaceId.value = activeId.value ?? list[0]?.id ?? "";
    }
  },
  { immediate: true },
);

async function chooseBackupDirAndBackup() {
  if (!backupWorkspaceId.value || backingUp.value) return;
  try {
    const dir = await open({
      directory: true,
      multiple: false,
      title: "选择备份保存目录",
    });
    if (typeof dir !== "string" || !dir) return;
    backingUp.value = true;
    const result = await workspaceApi.backup(backupWorkspaceId.value, dir);
    lastBackupPath.value = result.path;
    uiStore.toast.success("备份完成（数据库与附件）");
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    backingUp.value = false;
  }
}

function backupWorkspace(ws: WorkspaceInfo) {
  backupWorkspaceId.value = ws.id;
  void chooseBackupDirAndBackup();
}

// ---- 恢复 ----
const pickedBackupPath = ref("");
const pickedBackup = ref<BackupVerification | null>(null);
const restoreParentDir = ref("");
const restoreConfirmOpen = ref(false);
const restoring = ref(false);
const restoreResult = ref<WorkspaceInfo | null>(null);

const restoreDestination = computed(() => {
  const name = pickedBackup.value?.workspaceName;
  if (!restoreParentDir.value || !name) return "";
  return joinPath(restoreParentDir.value, sanitizeFileName(name));
});

async function pickBackupFile() {
  try {
    const selected = await open({
      title: "选择 TaskSpace 备份文件",
      multiple: false,
      filters: [{ name: "TaskSpace 备份", extensions: ["db"] }],
    });
    if (typeof selected !== "string" || !selected) return;
    pickedBackupPath.value = selected;
    pickedBackup.value = null;
    restoreResult.value = null;
    const verification = await workspaceApi.verifyBackup(selected);
    pickedBackup.value = verification;
    if (!verification.valid) uiStore.toast.error(verification.message);
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  }
}

async function startRestore() {
  const info = pickedBackup.value;
  if (!info || !info.valid || !info.workspaceName || restoring.value) return;
  try {
    const parent = await open({
      directory: true,
      multiple: false,
      title: "选择恢复到的父目录（将以其下同名子目录作为工作空间目录）",
    });
    if (typeof parent !== "string" || !parent) return;
    restoreParentDir.value = parent;
    restoreConfirmOpen.value = true;
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  }
}

async function confirmRestore() {
  if (!pickedBackupPath.value || restoring.value) return;
  restoring.value = true;
  try {
    const info = await workspaceApi.restore(
      pickedBackupPath.value,
      restoreDestination.value,
    );
    restoreConfirmOpen.value = false;
    restoreResult.value = info;
    await workspaceStore.reload();
    await workspaceStore.select(info.id, { silent: true });
    uiStore.toast.success(`备份已恢复为工作空间「${info.name}」`);
  } catch (err) {
    uiStore.toast.error(errorMessage(err));
  } finally {
    restoring.value = false;
  }
}
</script>

<template>
  <div class="flex flex-1 flex-col">
    <header class="px-6 pb-4 pt-6">
      <h1 class="text-xl font-semibold text-slate-800">设置</h1>
      <p class="mt-0.5 text-xs text-slate-400">
        管理工作空间、主题外观、备份与恢复本地数据，查看应用信息与快捷键。
      </p>
    </header>

    <div class="max-w-4xl space-y-6 px-6 pb-10">
      <!-- 外观与主题 -->
      <AppearanceSettings />

      <!-- 全局快捷添加 -->
      <GlobalShortcutSettings />

      <!-- 待办偏好 -->
      <TaskPreferencesSettings />

      <!-- 工作空间管理 -->
      <section class="card overflow-hidden">
        <div
          class="flex flex-wrap items-center justify-between gap-3 border-b border-slate-100 px-5 py-3.5"
        >
          <div>
            <h2 class="text-sm font-semibold text-slate-800">工作空间管理</h2>
            <p class="mt-0.5 text-[11px] text-slate-400">
              每个工作空间使用独立 SQLite 数据库；路径丢失时不会自动删除注册信息，可重新定位。
            </p>
          </div>
          <button
            class="btn-primary !py-1.5 !text-xs"
            type="button"
            @click="uiStore.openWorkspaceModal('create')"
          >
            <AppIcon name="plus" :size="14" />
            新建工作空间
          </button>
        </div>

        <div v-if="!wsList.length" class="px-5 py-8 text-center text-xs text-slate-400">
          还没有工作空间，点击右上角「新建工作空间」开始使用。
        </div>

        <div v-else class="divide-y divide-slate-100">
          <div
            v-for="ws in wsList"
            :key="ws.id"
            class="flex items-start gap-3 px-5 py-4"
          >
            <span
              class="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-sm font-semibold"
              :class="
                ws.id === activeId
                  ? 'bg-accent text-accent-fg'
                  : 'bg-slate-100 text-slate-500'
              "
            >
              {{ initialOf(ws.name) }}
            </span>

            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-1.5">
                <p class="text-sm font-semibold text-slate-800">{{ ws.name }}</p>
                <span v-if="ws.isDefault" class="tag bg-accent-soft text-accent-strong">默认</span>
                <span class="tag" :class="statusClass(ws)">{{ statusText(ws) }}</span>
                <span
                  v-if="ws.id === activeId"
                  class="tag bg-slate-700 text-surface-raised"
                >
                  当前
                </span>
              </div>
              <p class="mt-1 break-all text-[11px] leading-4 text-slate-400">
                {{ ws.workspacePath }}
              </p>

              <div class="mt-2 flex flex-wrap items-center gap-1">
                <button
                  v-if="ws.status === 'ok' && ws.id !== activeId"
                  class="btn-secondary !px-2.5 !py-1 !text-xs"
                  type="button"
                  @click="openWorkspace(ws)"
                >
                  打开并切换
                </button>
                <button
                  class="btn-ghost !px-2 !py-1 !text-xs"
                  type="button"
                  @click="renameWs(ws)"
                >
                  <AppIcon name="edit" :size="13" />
                  重命名
                </button>
                <button
                  class="btn-ghost !px-2 !py-1 !text-xs"
                  :class="ws.status !== 'ok' ? '!text-amber-700' : ''"
                  type="button"
                  @click="relocateWs(ws)"
                >
                  <AppIcon name="folder" :size="13" />
                  重新定位
                </button>
                <button
                  v-if="!ws.isDefault"
                  class="btn-ghost !px-2 !py-1 !text-xs"
                  type="button"
                  @click="setDefault(ws)"
                >
                  设为默认
                </button>
                <button
                  class="btn-ghost !px-2 !py-1 !text-xs"
                  type="button"
                  @click="backupWorkspace(ws)"
                >
                  <AppIcon name="archive" :size="13" />
                  备份
                </button>
              </div>
            </div>

            <div class="flex shrink-0 flex-col items-end gap-1">
              <button
                type="button"
                role="switch"
                :aria-checked="ws.agentEnabled"
                class="relative inline-flex h-5 w-9 items-center rounded-full transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-accent/60"
                :class="ws.agentEnabled ? 'bg-accent' : 'bg-slate-300'"
                :title="
                  ws.agentEnabled
                    ? '点击关闭该工作空间的 Agent 只读访问'
                    : '点击开启该工作空间的 Agent 只读访问'
                "
                @click="toggleAgent(ws)"
              >
                <span
                  class="inline-block h-4 w-4 transform rounded-full bg-white shadow transition-transform"
                  :class="ws.agentEnabled ? 'translate-x-[18px]' : 'translate-x-[2px]'"
                />
              </button>
              <span class="text-[10px] text-slate-400">Agent 只读</span>
            </div>
          </div>
        </div>
      </section>

      <!-- 备份与恢复 -->
      <section class="grid gap-4 lg:grid-cols-2">
        <div class="card p-5">
          <div class="flex items-center gap-2">
            <span class="flex h-8 w-8 items-center justify-center rounded-lg bg-accent-soft text-accent-strong">
              <AppIcon name="archive" :size="17" />
            </span>
            <h2 class="text-sm font-semibold text-slate-800">备份工作空间</h2>
          </div>
          <p class="mt-2 text-xs leading-5 text-slate-500">
            使用 SQLite 在线备份 API 生成一致性快照，正确支持 WAL 模式。备份文件包含全部待办、过程记录、步骤、模板与提醒。
          </p>
          <label class="label mt-3.5" for="backup-ws">选择要备份的工作空间</label>
          <select id="backup-ws" v-model="backupWorkspaceId" class="input">
            <option v-for="ws in wsList" :key="ws.id" :value="ws.id">
              {{ ws.name }}
            </option>
          </select>
          <button
            class="btn-primary mt-3 w-full"
            type="button"
            :disabled="backingUp || !backupWorkspaceId"
            @click="chooseBackupDirAndBackup"
          >
            <AppIcon name="folder" :size="15" />
            {{ backingUp ? "备份中…" : "选择目录并备份" }}
          </button>
          <p
            v-if="lastBackupPath"
            class="mt-2.5 break-all rounded-lg bg-emerald-50 px-2.5 py-2 text-[11px] leading-4 text-emerald-700"
          >
            最近备份：{{ lastBackupPath }}
          </p>
        </div>

        <div class="card p-5">
          <div class="flex items-center gap-2">
            <span class="flex h-8 w-8 items-center justify-center rounded-lg bg-amber-50 text-amber-600">
              <AppIcon name="rotate" :size="17" />
            </span>
            <h2 class="text-sm font-semibold text-slate-800">从备份恢复</h2>
          </div>
          <p class="mt-2 text-xs leading-5 text-slate-500">
            先校验备份的完整性与 Schema 版本，再恢复到指定父目录（自动以工作空间名称建立子目录）。若目标已有数据库，会先保留一份 pre_restore 备份。
          </p>
          <button
            class="btn-secondary mt-3.5 w-full"
            type="button"
            :disabled="restoring"
            @click="pickBackupFile"
          >
            <AppIcon name="search" :size="15" />
            选择备份文件（.db）并校验…
          </button>

          <div
            v-if="pickedBackupPath"
            class="mt-3 space-y-1.5 rounded-lg border px-3 py-2.5 text-xs"
            :class="
              pickedBackup && pickedBackup.valid
                ? 'border-emerald-200 bg-emerald-50/60'
                : 'border-rose-200 bg-rose-50/60'
            "
          >
            <p class="break-all text-[11px] text-slate-500">{{ pickedBackupPath }}</p>
            <template v-if="pickedBackup">
              <p
                class="font-medium"
                :class="pickedBackup.valid ? 'text-emerald-700' : 'text-rose-700'"
              >
                {{ pickedBackup.message }}
              </p>
              <div
                v-if="pickedBackup.valid"
                class="space-y-0.5 text-slate-600"
              >
                <p>工作空间：{{ pickedBackup.workspaceName }}</p>
                <p>Schema 版本：v{{ pickedBackup.schemaVersion }}</p>
                <p>创建时间：{{ formatDateTime(pickedBackup.createdAt) }}</p>
                <p>附件：{{ pickedBackup.attachmentCount }} 个</p>
                <p
                  v-if="pickedBackup.missingAttachments.length"
                  class="break-words text-amber-700"
                >
                  缺失附件文件：{{ pickedBackup.missingAttachments.join("、") }}
                </p>
              </div>
            </template>
            <p v-else class="text-slate-500">正在校验备份文件…</p>
          </div>

          <button
            v-if="pickedBackup?.valid"
            class="btn-primary mt-3 w-full"
            type="button"
            :disabled="restoring"
            @click="startRestore"
          >
            <AppIcon name="rotate" :size="15" />
            选择位置并恢复
          </button>

          <p
            v-if="restoreResult"
            class="mt-2.5 break-all rounded-lg bg-accent-soft px-2.5 py-2 text-[11px] leading-4 text-accent-strong"
          >
            已恢复并打开工作空间「{{ restoreResult.name }}」：{{ restoreResult.workspacePath }}
          </p>
        </div>
      </section>

      <!-- 关于 -->
      <section class="card overflow-hidden">
        <div class="border-b border-slate-100 px-5 py-3.5">
          <h2 class="text-sm font-semibold text-slate-800">关于 TaskSpace</h2>
        </div>
        <dl class="grid grid-cols-[132px_1fr] gap-x-4 gap-y-2.5 px-5 py-4 text-xs">
          <dt class="text-slate-400">应用版本</dt>
          <dd class="text-slate-600">{{ appInfo?.version ?? "—" }}</dd>
          <dt class="text-slate-400">运行平台</dt>
          <dd class="text-slate-600">{{ appInfo?.platform ?? "—" }}</dd>
          <dt class="text-slate-400">配置目录</dt>
          <dd class="break-all text-slate-600">{{ appInfo?.configDir ?? "—" }}</dd>
          <dt class="text-slate-400">默认存放目录</dt>
          <dd class="break-all text-slate-600">{{ appInfo?.defaultWorkspaceRoot ?? "—" }}</dd>
          <dt class="text-slate-400">快捷键</dt>
          <dd class="space-y-1 text-slate-600">
            <p><kbd class="rounded bg-slate-100 px-1.5 py-0.5 text-[11px]">Ctrl / ⌘ + N</kbd> 新建待办</p>
            <p><kbd class="rounded bg-slate-100 px-1.5 py-0.5 text-[11px]">Ctrl / ⌘ + K</kbd> 搜索</p>
            <p><kbd class="rounded bg-slate-100 px-1.5 py-0.5 text-[11px]">Ctrl / ⌘ + Shift + Space</kbd> 全局快速添加（可在上方自定义）</p>
            <p><kbd class="rounded bg-slate-100 px-1.5 py-0.5 text-[11px]">Enter</kbd> 确认创建 · <kbd class="rounded bg-slate-100 px-1.5 py-0.5 text-[11px]">Esc</kbd> 关闭弹窗 / 返回</p>
          </dd>
        </dl>
      </section>
    </div>

    <ConfirmDialog
      :open="restoreConfirmOpen"
      title="确认恢复备份"
      :message="`将把备份「${pickedBackup?.workspaceName ?? ''}」恢复到：\n${restoreDestination}\n\n恢复会覆盖目标位置的同名工作空间数据库（如有），并自动保留一份 pre_restore 备份。确定继续吗？`"
      confirm-text="确认恢复"
      :busy="restoring"
      @confirm="confirmRestore"
      @cancel="restoreConfirmOpen = false"
    />
  </div>
</template>
