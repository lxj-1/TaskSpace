# 更新日志

本项目自 1.2.0 起记录重要变更。格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循语义化版本；更早版本（1.0 / 1.1）的功能说明见 [README](./README.md) 与设计文档。

## [1.2.0] - 2026-12-26

### 新增

- **任务生命周期状态**：任务状态扩展为「待办 / 已完成 / 已取消 / 已搁置 / 已替代」（schema `status` 0–4）。取消、搁置可填写状态原因（`status_reason`），并记录状态变更时间（`status_changed_at`）。
- **已终止任务区域**：新增「已终止」页面与侧边栏入口，集中管理已取消 / 已搁置 / 已替代的任务；支持按状态筛选、标题搜索、按状态变更时间排序，并可二次确认恢复为待办（保留原 ID、创建时间、过程记录与历史）。
- **任务衍生与替代**：
  - 创建衍生任务：可选复制原任务的未完成步骤，原任务状态不变。
  - 创建替代任务：同一事务内创建新任务、写入 `SUPERSEDES` 关系并将原任务置为「已替代」；原任务已有替代任务时返回 `SUPERSEDE_EXISTS` 并在确认后重试；任一步骤失败整体回滚。
  - 任务详情页展示任务关系（`DERIVED_FROM` / `SUPERSEDES`）及关联任务的状态、原因、备注与删除标记，可点击跳转。
- **结构化变更历史**：新增事件 `TASK_STATUS_CHANGED`、`TASK_TITLE_CHANGED`、`TASK_DESCRIPTION_CHANGED`、`TASK_RELATION_CREATED`、`TASK_DERIVED_CREATED`、`TASK_SUPERSEDED`，与业务修改写在同一事务内；事件历史页面展示状态原因与关系变化。
- **全局快捷添加**：系统级全局快捷键（默认 Windows / Linux `Ctrl + Shift + Space`，macOS `Command + Shift + Space`）唤起独立的快速添加窗口。窗口内可输入标题回车创建，展开高级选项（描述 / 优先级 / 计划日期 / 截止时间），并可切换目标工作空间（按「默认 → 最近使用 → 首个可用」解析）；创建成功后窗口隐藏并通知主窗口刷新。快捷键支持在设置页录制 / 修改 / 停用 / 恢复默认，注册失败不影响启动并展示原因。
- **应用设置扩展**：`settings.json` 新增 `globalShortcut` 与 `lastWorkspaceId`，旧配置平滑兼容。

### 变更

- 提醒与生命周期联动：任务进入已取消 / 已搁置 / 已替代 / 已完成状态或被删除时，自动取消未触发提醒（已触发历史保留）；恢复为待办不会自动激活旧提醒。
- 仅待办任务可完成、可安排计划日期、可创建或修改提醒；已终止任务不进入普通待办列表、日历与逾期统计。
- 全文搜索状态筛选扩展为：待办中 / 已完成 / 已取消 / 已搁置 / 已替代 / 全部。
- Agent 只读访问层状态扩展为 `Pending / Completed / Cancelled / OnHold / Superseded / All`，新增任务关系查询 `get_task_relations`。
- 备份校验新增 `PRAGMA foreign_key_check` 外键完整性检查，拒绝存在无效引用的备份。
- 新增错误码：`SUPERSEDE_EXISTS`（已存在替代任务）、`SHORTCUT_UNAVAILABLE`（全局快捷键注册失败）。
- 应用版本号升至 `1.2.0`。

### 数据库迁移

- 新增 `0004_task_lifecycle.sql`：重建 `tasks` 表以扩展状态约束并新增 `status_reason`、`status_changed_at`；新增 `task_relations` 表及索引。迁移前自动备份数据库，迁移在关闭外键下执行并在结束后做 `PRAGMA foreign_key_check` 校验。
- 旧数据默认保持为待办；`status = 1` 的历史已完成任务以 `completed_at` 回填 `status_changed_at`。

### 升级注意

- 从 1.1.0 或更早版本升级时，数据库会在首次打开工作空间时自动迁移到 schema v4（迁移前自动备份），无需手动操作。
- 首次启动会尝试注册默认全局快捷键；若已被其他应用占用，注册失败不会影响启动，可在「设置 → 全局快捷键」中更换或停用。

### 验证

- 后端 `cargo test`：61 项全部通过（新增生命周期、提醒联动、衍生 / 替代与回滚、结构化事件、搜索与 Agent 状态、备份恢复、v3 → v4 迁移、设置与快速添加上下文解析等测试）。
- 前端 `npm run type-check`、`npm run build` 通过；`npm run tauri -- build --no-bundle` 构建成功。
