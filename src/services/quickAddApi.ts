import { invoke } from "@tauri-apps/api/core";

import type { QuickAddContext } from "@/types/quickAdd";

export const quickAddApi = {
  /** 解析快速添加的目标工作空间（默认 → 最近使用 → 首个可用） */
  context(): Promise<QuickAddContext> {
    return invoke<QuickAddContext>("quick_add_context");
  },
  /** 仅隐藏快速添加窗口（保留实例，下次唤起更快） */
  hide(): Promise<void> {
    return invoke<void>("quick_add_hide");
  },
  /** 快速添加成功：隐藏窗口并通知主窗口刷新数据 */
  close(): Promise<void> {
    return invoke<void>("quick_add_close");
  },
  /** 显示主窗口并隐藏快速添加窗口 */
  openMain(): Promise<void> {
    return invoke<void>("quick_add_open_main");
  },
};
