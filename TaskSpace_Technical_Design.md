# TaskSpace --- Technical Design Specification

**文档版本：** 1.0\
**项目类型：** 本地优先桌面待办管理应用\
**目标平台：** Windows 10/11、macOS\
**核心技术：** Rust + Tauri 2 + Vue 3 + TypeScript + SQLite\
**开发方式：** 模块化开发、分阶段交付、测试驱动

------------------------------------------------------------------------

# 1. 项目概述

## 1.1 项目目标

TaskSpace 是一个轻量级、本地优先的桌面待办管理工具。

核心目标不仅是管理当前待办，还要长期保存用户的任务执行过程、工作步骤和完成经验，为未来接入
AI Agent 提供结构化数据基础。

软件不以复杂的项目管理为目标，不引入团队协作、在线账户、云同步等非必要功能。

## 1.2 核心功能

1.  工作空间管理
2.  待办创建、编辑、删除和完成
3.  待办过程说明记录
4.  完成说明记录
5.  截止时间和提醒
6.  已完成历史
7.  待办全文搜索
8.  多步骤待办
9.  待办模板
10. 数据备份与恢复
11. 为未来 Agent 访问预留接口

## 1.3 设计原则

-   Local-first：所有核心数据默认保存在本地。
-   Workspace Isolation：每个工作空间使用独立数据库。
-   Lightweight：保持简单、快速，避免不必要的功能。
-   Data Integrity：所有重要数据修改通过数据库事务完成。
-   Agent Friendly：数据结构清晰、可查询、可迁移。
-   Extensible：允许后续添加 CLI、MCP Server，不破坏现有数据库结构。

## 1.4 第一版明确不实现的功能

-   用户账户和登录
-   云同步
-   多人协作
-   团队权限管理
-   AI 自动总结
-   Agent 自动修改待办
-   复杂项目管理和甘特图
-   重复任务和周期任务
-   多级任务嵌套
-   手机端应用

------------------------------------------------------------------------

# 2. 技术架构

## 2.1 技术栈

  层级       技术                 用途
  ---------- -------------------- --------------------
  桌面框架   Tauri 2              桌面窗口、系统集成
  前端框架   Vue 3                UI
  前端语言   TypeScript           类型安全
  构建工具   Vite                 前端构建
  UI 样式    Tailwind CSS         界面样式
  后端语言   Rust                 业务逻辑
  数据库     SQLite               数据持久化
  数据访问   rusqlite             SQLite 操作
  异步任务   Tokio                后台调度
  全文搜索   SQLite FTS5          待办搜索
  序列化     serde                JSON 序列化
  唯一 ID    UUID v4              数据标识
  时间处理   chrono               日期和时间
  错误处理   thiserror + anyhow   错误管理

版本管理要求：

-   Rust 依赖使用 Cargo 管理。
-   前端依赖使用 npm 管理。
-   锁定 `Cargo.lock` 和 `package-lock.json`。
-   不要在开发过程中无理由升级主要依赖版本。
-   正式实施时检查依赖与目标操作系统的兼容性。

## 2.2 系统架构

``` text
┌────────────────────────────────────────────┐
│                 Vue 3 UI                    │
│                                            │
│  Workspace / Todo / History / Search       │
│  Template / Settings / Task Detail         │
└─────────────────────┬──────────────────────┘
                      │
                      ▼
┌────────────────────────────────────────────┐
│              Tauri Commands                │
│                                            │
│  参数校验 / DTO 转换 / 错误转换              │
└─────────────────────┬──────────────────────┘
                      │
                      ▼
┌────────────────────────────────────────────┐
│                Service Layer               │
│                                            │
│  WorkspaceService                          │
│  TaskService                                │
│  NoteService                                │
│  StepService                                │
│  TemplateService                            │
│  ReminderService                            │
│  SearchService                              │
│  BackupService                              │
└─────────────────────┬──────────────────────┘
                      │
                      ▼
┌────────────────────────────────────────────┐
│              Repository Layer              │
│                                            │
│  SQLite Repository                          │
│  Migration Manager                          │
│  Transaction Manager                         │
└─────────────────────┬──────────────────────┘
                      │
                      ▼
┌────────────────────────────────────────────┐
│              Workspace SQLite              │
│                                            │
│  tasks / notes / steps / templates          │
│  reminders / events / FTS5                  │
└────────────────────────────────────────────┘
```

## 2.3 架构约束

1.  Vue 不允许直接访问 SQLite。
2.  Vue 不允许自行实现数据库业务规则。
3.  Tauri Command 不应包含复杂业务逻辑。
4.  所有业务规则放在 Service 层。
5.  Repository 只负责数据库访问。
6.  Service 不应依赖 Vue 或具体 UI 实现。
7.  每个工作空间的数据库连接由 WorkspaceManager 管理。
8.  数据库修改必须通过事务保证一致性。
9.  所有时间统一存储为 UTC Unix 毫秒时间戳。
10. 前端展示时间时转换为用户本地时区。

## 2.4 数据库连接策略

第一版使用 `rusqlite`。

由于 SQLite 是同步数据库，数据库操作不得直接长时间阻塞 Tauri
的异步运行环境。

推荐：

-   每个工作空间维护一个独立的数据库连接管理器。
-   使用 `tokio::task::spawn_blocking` 执行数据库操作。
-   使用 SQLite WAL 模式。
-   开启 Foreign Keys。
-   使用合理的 Busy Timeout。
-   数据库事务集中管理。

初期不引入复杂连接池。

------------------------------------------------------------------------

# 3. 文件和目录结构

## 3.1 项目源代码

``` text
taskspace/
│
├── docs/
│   ├── DESIGN.md
│   ├── DATABASE.md
│   ├── API.md
│   └── DEVELOPMENT.md
│
├── src/
│   ├── assets/
│   │
│   ├── components/
│   │   ├── layout/
│   │   │   ├── AppSidebar.vue
│   │   │   ├── WorkspaceSelector.vue
│   │   │   └── MainLayout.vue
│   │   │
│   │   ├── task/
│   │   │   ├── TaskItem.vue
│   │   │   ├── TaskList.vue
│   │   │   ├── TaskEditor.vue
│   │   │   ├── TaskDetail.vue
│   │   │   ├── TaskNotes.vue
│   │   │   ├── TaskSteps.vue
│   │   │   └── CompletionEditor.vue
│   │   │
│   │   ├── template/
│   │   │   ├── TemplateList.vue
│   │   │   ├── TemplateEditor.vue
│   │   │   └── TemplateStepEditor.vue
│   │   │
│   │   └── common/
│   │
│   ├── pages/
│   │   ├── TodoPage.vue
│   │   ├── HistoryPage.vue
│   │   ├── SearchPage.vue
│   │   ├── TemplatePage.vue
│   │   └── SettingsPage.vue
│   │
│   ├── stores/
│   │   ├── workspace.ts
│   │   ├── task.ts
│   │   └── settings.ts
│   │
│   ├── services/
│   │   ├── taskApi.ts
│   │   ├── workspaceApi.ts
│   │   ├── templateApi.ts
│   │   └── searchApi.ts
│   │
│   ├── types/
│   │   ├── task.ts
│   │   ├── workspace.ts
│   │   └── template.ts
│   │
│   ├── router/
│   └── main.ts
│
├── src-tauri/
│   ├── capabilities/
│   ├── migrations/
│   │   ├── 0001_initial.sql
│   │   └── 0002_search.sql
│   │
│   ├── src/
│   │   ├── main.rs
│   │   ├── lib.rs
│   │   │
│   │   ├── commands/
│   │   │   ├── workspace.rs
│   │   │   ├── task.rs
│   │   │   ├── note.rs
│   │   │   ├── step.rs
│   │   │   ├── template.rs
│   │   │   ├── reminder.rs
│   │   │   ├── search.rs
│   │   │   └── backup.rs
│   │   │
│   │   ├── models/
│   │   │   ├── task.rs
│   │   │   ├── note.rs
│   │   │   ├── step.rs
│   │   │   ├── workspace.rs
│   │   │   ├── template.rs
│   │   │   └── reminder.rs
│   │   │
│   │   ├── services/
│   │   │   ├── task_service.rs
│   │   │   ├── note_service.rs
│   │   │   ├── step_service.rs
│   │   │   ├── workspace_service.rs
│   │   │   ├── template_service.rs
│   │   │   ├── reminder_service.rs
│   │   │   ├── search_service.rs
│   │   │   └── backup_service.rs
│   │   │
│   │   ├── database/
│   │   │   ├── connection.rs
│   │   │   ├── migration.rs
│   │   │   └── repositories/
│   │   │       ├── task_repository.rs
│   │   │       ├── note_repository.rs
│   │   │       ├── step_repository.rs
│   │   │       ├── template_repository.rs
│   │   │       └── reminder_repository.rs
│   │   │
│   │   ├── workspace/
│   │   │   ├── manager.rs
│   │   │   └── registry.rs
│   │   │
│   │   ├── agent/
│   │   │   └── mod.rs
│   │   │
│   │   ├── errors/
│   │   │   └── mod.rs
│   │   │
│   │   └── state.rs
│   │
│   └── Cargo.toml
│
├── package.json
├── package-lock.json
├── Cargo.lock
├── README.md
└── .gitignore
```

目录允许在实施过程中适当调整，但必须保持模块边界。

## 3.2 用户数据目录

源代码目录和用户数据目录必须完全分离。

示例：

``` text
TaskSpaceData/
│
├── config/
│   └── workspaces.json
│
├── Company_A/
│   ├── workspace.json
│   ├── workspace.db
│   └── attachments/
│
├── Company_B/
│   ├── workspace.json
│   ├── workspace.db
│   └── attachments/
│
└── Personal/
    ├── workspace.json
    ├── workspace.db
    └── attachments/
```

实际存储位置由用户选择，不强制要求所有工作空间位于同一个根目录。

### workspaces.json

保存全局工作空间注册信息：

``` json
{
  "version": 1,
  "default_workspace_id": "uuid",
  "workspaces": [
    {
      "id": "uuid",
      "name": "Company_A",
      "database_path": "D:/TaskSpace/Company_A/workspace.db",
      "workspace_path": "D:/TaskSpace/Company_A",
      "created_at": 1798194000000
    }
  ]
}
```

注意：

-   全局配置不存放待办内容。
-   路径保存为绝对路径。
-   路径不存在时不能自动删除空间注册信息。
-   应提供重新定位工作空间的功能。
-   写入配置时采用临时文件 + 原子替换策略。
-   读取配置时验证 JSON 版本。

### workspace.json

``` json
{
  "id": "uuid",
  "name": "Company_A",
  "version": 1,
  "created_at": 1798194000000,
  "database": "workspace.db"
}
```

该文件用于识别工作空间，方便迁移和恢复。

------------------------------------------------------------------------

# 4. 数据库设计

## 4.1 数据库总体设计

每个工作空间一个独立 SQLite 数据库。

数据库包含：

  表名                说明
  ------------------- ----------------
  workspace_meta      工作空间元数据
  tasks               待办基本信息
  task_notes          执行过程记录
  task_steps          待办步骤
  templates           待办模板
  template_steps      模板步骤
  reminders           提醒信息
  task_events         任务事件历史
  task_fts            全文搜索索引
  schema_migrations   数据库迁移记录

每个数据库内部不需要 workspace_id，因为数据库本身已经代表一个工作空间。

## 4.2 通用规则

-   主键：UUID v4，TEXT。
-   时间：INTEGER，UTC Unix 毫秒。
-   布尔值：INTEGER，0 或 1。
-   外键：开启 `PRAGMA foreign_keys = ON`。
-   数据库编码：UTF-8。
-   删除任务：软删除。
-   修改操作：事务。
-   数据库版本：独立迁移表管理。

## 4.3 workspace_meta

``` sql
CREATE TABLE workspace_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
```

保存：

-   workspace_id
-   workspace_name
-   created_at
-   updated_at
-   schema_version

工作空间名称在注册配置和数据库中各保存一份，修改名称时同步更新。

## 4.4 tasks

``` sql
CREATE TABLE tasks (
    id TEXT PRIMARY KEY,

    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',

    status INTEGER NOT NULL DEFAULT 0
        CHECK(status IN (0, 1)),

    priority INTEGER NOT NULL DEFAULT 0
        CHECK(priority IN (0, 1)),

    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,

    due_at INTEGER,
    completed_at INTEGER,

    completion_note TEXT NOT NULL DEFAULT '',

    template_id TEXT,

    deleted_at INTEGER,

    CHECK (
        (status = 0 AND completed_at IS NULL)
        OR
        (status = 1 AND completed_at IS NOT NULL)
    )
);
```

字段说明：

  字段              说明
  ----------------- ---------------------------
  id                任务 ID
  title             标题
  description       基础说明
  status            0 未完成，1 已完成
  priority          0 普通，1 重要
  created_at        创建时间
  updated_at        更新时间
  due_at            截止时间，可空
  completed_at      完成时间，可空
  completion_note   完成总结
  template_id       来源模板 ID，仅作来源记录
  deleted_at        软删除时间

索引：

``` sql
CREATE INDEX idx_tasks_status_created
ON tasks(status, created_at DESC)
WHERE deleted_at IS NULL;

CREATE INDEX idx_tasks_due
ON tasks(due_at)
WHERE status = 0 AND deleted_at IS NULL;

CREATE INDEX idx_tasks_completed
ON tasks(completed_at DESC)
WHERE status = 1 AND deleted_at IS NULL;
```

说明：

1.  已完成任务不从 tasks 删除。
2.  重新打开时 completed_at 设为 NULL。
3.  完成和重新打开都写入 task_events。
4.  删除任务采用软删除。
5.  deleted_at 非 NULL 的任务默认不出现在普通列表和搜索结果中。
6.  template_id 不建立外键，避免删除模板影响历史任务。

## 4.5 task_notes

用于保存待办执行过程中的说明记录。

``` sql
CREATE TABLE task_notes (
    id TEXT PRIMARY KEY,

    task_id TEXT NOT NULL,

    content TEXT NOT NULL,

    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,

    FOREIGN KEY(task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE
);
```

索引：

``` sql
CREATE INDEX idx_task_notes_task_created
ON task_notes(task_id, created_at);
```

规则：

-   一条记录对应一次说明。
-   不允许空内容。
-   支持编辑。
-   支持删除。
-   每条记录保留创建时间。
-   修改时更新 updated_at。
-   记录添加、修改、删除事件。
-   记录排序按创建时间升序。

第一版不需要富文本编辑器，支持纯文本和换行即可。

## 4.6 task_steps

用于实际待办的多步骤。

``` sql
CREATE TABLE task_steps (
    id TEXT PRIMARY KEY,

    task_id TEXT NOT NULL,

    title TEXT NOT NULL,

    sort_order INTEGER NOT NULL,

    is_completed INTEGER NOT NULL DEFAULT 0
        CHECK(is_completed IN (0, 1)),

    completed_at INTEGER,

    FOREIGN KEY(task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE,

    CHECK (
        (is_completed = 0 AND completed_at IS NULL)
        OR
        (is_completed = 1 AND completed_at IS NOT NULL)
    )
);
```

索引：

``` sql
CREATE INDEX idx_task_steps_task_order
ON task_steps(task_id, sort_order);
```

规则：

-   步骤顺序由 sort_order 控制。
-   创建任务时复制模板步骤。
-   每个任务的步骤独立。
-   勾选步骤自动写入完成时间。
-   取消勾选时清空完成时间。
-   任务完成不强制要求所有步骤完成。
-   修改步骤必须记录相应事件。

## 4.7 templates

``` sql
CREATE TABLE templates (
    id TEXT PRIMARY KEY,

    name TEXT NOT NULL,

    description TEXT NOT NULL DEFAULT '',

    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,

    deleted_at INTEGER
);
```

索引：

``` sql
CREATE INDEX idx_templates_updated
ON templates(updated_at DESC)
WHERE deleted_at IS NULL;
```

模板属于当前工作空间，不需要 workspace_id。

## 4.8 template_steps

``` sql
CREATE TABLE template_steps (
    id TEXT PRIMARY KEY,

    template_id TEXT NOT NULL,

    title TEXT NOT NULL,

    sort_order INTEGER NOT NULL,

    FOREIGN KEY(template_id)
        REFERENCES templates(id)
        ON DELETE CASCADE
);
```

索引：

``` sql
CREATE INDEX idx_template_steps_order
ON template_steps(template_id, sort_order);
```

模板使用规则：

1.  模板可以增加、修改、删除。
2.  模板步骤可以调整顺序。
3.  使用模板创建任务时，复制模板步骤。
4.  新任务生成独立的 task_steps。
5.  模板修改不影响已创建任务。
6.  创建任务时允许预先勾选已完成步骤。
7.  删除模板不影响历史任务。

## 4.9 reminders

第一版每个任务最多一个提醒。

``` sql
CREATE TABLE reminders (
    id TEXT PRIMARY KEY,

    task_id TEXT NOT NULL UNIQUE,

    remind_at INTEGER NOT NULL,

    status INTEGER NOT NULL DEFAULT 0
        CHECK(status IN (0, 1, 2)),

    notified_at INTEGER,

    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,

    FOREIGN KEY(task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE
);
```

状态：

-   0：待提醒
-   1：已触发
-   2：已取消

规则：

-   提醒时间必须由用户明确设置。
-   截止时间不自动等于提醒时间。
-   完成任务后取消未触发提醒。
-   重新打开任务不自动恢复旧提醒。
-   修改提醒时间时重置为待提醒。
-   触发后更新 notified_at。
-   应用启动时恢复尚未触发的提醒。

## 4.10 task_events

记录任务重要变化。

``` sql
CREATE TABLE task_events (
    id TEXT PRIMARY KEY,

    task_id TEXT NOT NULL,

    event_type TEXT NOT NULL,

    payload TEXT NOT NULL DEFAULT '{}',

    created_at INTEGER NOT NULL,

    FOREIGN KEY(task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE
);
```

事件类型：

``` text
TASK_CREATED
TASK_UPDATED
TASK_COMPLETED
TASK_REOPENED
TASK_DELETED
DUE_DATE_CHANGED
NOTE_ADDED
NOTE_UPDATED
NOTE_DELETED
STEP_ADDED
STEP_UPDATED
STEP_COMPLETED
STEP_UNCOMPLETED
STEP_DELETED
REMINDER_CREATED
REMINDER_UPDATED
REMINDER_CANCELLED
```

payload 使用 JSON。

例如：

``` json
{
  "old_due_at": 1798300000000,
  "new_due_at": 1798400000000
}
```

规则：

-   事件与对应业务修改必须在同一个事务中写入。
-   事件记录不允许通过普通 UI 编辑。
-   任务软删除时保留事件。
-   不记录每次打开页面等无意义行为。
-   第一版不提供完整事件回放，只提供历史查看能力。

## 4.11 task_fts

使用 SQLite FTS5。

``` sql
CREATE VIRTUAL TABLE task_fts USING fts5(
    task_id UNINDEXED,
    title,
    description,
    notes,
    completion_note,
    steps,
    tokenize = 'unicode61'
);
```

搜索范围：

-   标题：title
-   内部说明：description、notes、completion_note
-   全部：上述字段加 steps

建议通过 SearchService 统一维护索引。

任务创建、更新、说明变化、步骤变化、删除时，在相同事务中重新构建对应任务的搜索文档。

避免使用多个复杂触发器维护聚合文本。

搜索结果通过 task_id 关联 tasks 表，再根据用户选择过滤 status 和
deleted_at。

FTS5 的 MATCH 参数必须使用参数绑定，不能拼接用户输入到 SQL 中。

需要测试目标 SQLite 构建是否包含
FTS5。若系统环境不满足，应该在构建阶段明确处理，而不是静默关闭搜索。

## 4.12 schema_migrations

``` sql
CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at INTEGER NOT NULL
);
```

数据库升级必须通过版本迁移完成。

禁止通过每次启动时直接执行一套不区分版本的 CREATE TABLE 来管理数据库。

------------------------------------------------------------------------

# 5. 核心业务逻辑

## 5.1 创建待办

输入：

-   title：必填
-   description：可选
-   due_at：可选
-   reminder_at：可选
-   priority：可选
-   template_id：可选
-   completed_step_ids：可选

处理流程：

1.  校验标题。
2.  生成 UUID。
3.  写入 tasks。
4.  如果来自模板，读取模板步骤。
5.  复制步骤到 task_steps。
6.  根据 completed_step_ids 初始化步骤状态。
7.  创建提醒（如果用户设置）。
8.  写入 TASK_CREATED 事件。
9.  更新 task_fts。
10. 提交事务。

只输入标题即可成功创建。

## 5.2 完成待办

处理流程：

1.  检查任务存在且未删除。
2.  更新 status = 1。
3.  设置 completed_at。
4.  取消未触发提醒。
5.  写入 TASK_COMPLETED。
6.  更新搜索索引。
7.  提交事务。

完成说明可以在完成时填写，也可以完成后继续补充和编辑。

## 5.3 重新打开待办

1.  检查任务当前状态。
2.  设置 status = 0。
3.  清空 completed_at。
4.  写入 TASK_REOPENED。
5.  更新搜索索引。
6.  提交事务。

不自动恢复原提醒。

## 5.4 截止时间和提醒

截止时间和提醒时间分别保存。

允许：

-   有截止时间，无提醒。
-   有提醒时间，无截止时间。
-   同时设置。
-   两者都不设置。

提醒时间必须由用户选择，不能默认为截止时间。

## 5.5 删除待办

使用软删除。

更新 deleted_at，不立即物理删除数据。

默认界面隐藏软删除任务。

第一版不提供复杂回收站，但需要保留数据库恢复能力。

------------------------------------------------------------------------

# 6. Rust 模块与接口定义

## 6.1 WorkspaceManager

负责工作空间的打开、关闭和切换。

核心方法：

``` rust
pub struct WorkspaceManager {
    // 工作空间注册表和已打开数据库管理
}

impl WorkspaceManager {
    pub fn list_workspaces(&self) -> Result<Vec<WorkspaceInfo>>;

    pub fn create_workspace(
        &self,
        name: String,
        path: PathBuf,
    ) -> Result<WorkspaceInfo>;

    pub fn open_workspace(
        &self,
        workspace_id: Uuid,
    ) -> Result<WorkspaceInfo>;

    pub fn close_workspace(
        &self,
        workspace_id: Uuid,
    ) -> Result<()>;

    pub fn rename_workspace(
        &self,
        workspace_id: Uuid,
        name: String,
    ) -> Result<()>;

    pub fn relocate_workspace(
        &self,
        workspace_id: Uuid,
        new_path: PathBuf,
    ) -> Result<()>;
}
```

实际数据库连接和方法签名可以根据 Rust 所有权设计调整。

## 6.2 TaskService

``` rust
pub trait TaskService {
    fn create_task(&self, input: CreateTaskInput)
        -> Result<Task>;

    fn get_task(&self, id: Uuid)
        -> Result<Option<TaskDetail>>;

    fn update_task(&self, input: UpdateTaskInput)
        -> Result<Task>;

    fn delete_task(&self, id: Uuid)
        -> Result<()>;

    fn complete_task(&self, id: Uuid, note: Option<String>)
        -> Result<Task>;

    fn reopen_task(&self, id: Uuid)
        -> Result<Task>;

    fn list_pending(&self, query: TaskListQuery)
        -> Result<Vec<TaskSummary>>;

    fn list_completed(&self, query: TaskListQuery)
        -> Result<Vec<TaskSummary>>;
}
```

## 6.3 NoteService

``` rust
pub trait NoteService {
    fn add_note(&self, input: CreateNoteInput)
        -> Result<TaskNote>;

    fn update_note(&self, input: UpdateNoteInput)
        -> Result<TaskNote>;

    fn delete_note(&self, id: Uuid)
        -> Result<()>;

    fn list_notes(&self, task_id: Uuid)
        -> Result<Vec<TaskNote>>;
}
```

## 6.4 StepService

``` rust
pub trait StepService {
    fn add_step(&self, input: CreateStepInput)
        -> Result<TaskStep>;

    fn update_step(&self, input: UpdateStepInput)
        -> Result<TaskStep>;

    fn set_step_completed(
        &self,
        step_id: Uuid,
        completed: bool,
    ) -> Result<TaskStep>;

    fn reorder_steps(
        &self,
        task_id: Uuid,
        ordered_ids: Vec<Uuid>,
    ) -> Result<()>;

    fn delete_step(&self, step_id: Uuid)
        -> Result<()>;
}
```

## 6.5 TemplateService

``` rust
pub trait TemplateService {
    fn create_template(&self, input: CreateTemplateInput)
        -> Result<TaskTemplate>;

    fn update_template(&self, input: UpdateTemplateInput)
        -> Result<TaskTemplate>;

    fn delete_template(&self, id: Uuid)
        -> Result<()>;

    fn list_templates(&self)
        -> Result<Vec<TaskTemplate>>;

    fn get_template(&self, id: Uuid)
        -> Result<TemplateDetail>;

    fn create_task_from_template(
        &self,
        input: CreateTaskFromTemplateInput,
    ) -> Result<TaskDetail>;
}
```

## 6.6 SearchService

``` rust
pub trait SearchService {
    fn search(
        &self,
        query: SearchQuery,
    ) -> Result<Vec<SearchResult>>;
}
```

SearchQuery：

``` rust
pub struct SearchQuery {
    pub keyword: String,

    pub status: SearchStatus,

    pub fields: SearchFields,

    pub limit: u32,

    pub offset: u32,
}
```

枚举：

``` rust
pub enum SearchStatus {
    Pending,
    Completed,
    All,
}

pub enum SearchFields {
    Title,
    Notes,
    All,
}
```

搜索结果需要包含：

-   task_id
-   title
-   status
-   created_at
-   completed_at
-   workspace_name（由前端或全局搜索层补充）
-   matched_field
-   snippet

单个工作空间内搜索不需要 workspace_name。

## 6.7 ReminderService

``` rust
pub trait ReminderService {
    fn create_reminder(&self, input: CreateReminderInput)
        -> Result<Reminder>;

    fn update_reminder(&self, input: UpdateReminderInput)
        -> Result<Reminder>;

    fn cancel_reminder(&self, task_id: Uuid)
        -> Result<()>;

    fn get_due_reminders(&self, now: i64)
        -> Result<Vec<Reminder>>;

    fn mark_notified(&self, id: Uuid)
        -> Result<()>;
}
```

## 6.8 BackupService

``` rust
pub trait BackupService {
    fn backup_workspace(
        &self,
        workspace_id: Uuid,
        destination: PathBuf,
    ) -> Result<PathBuf>;

    fn verify_backup(
        &self,
        backup_path: PathBuf,
    ) -> Result<bool>;

    fn restore_workspace(
        &self,
        backup_path: PathBuf,
        destination: PathBuf,
    ) -> Result<WorkspaceInfo>;
}
```

备份必须考虑 SQLite WAL 文件，使用 SQLite Backup API
或其他可靠的一致性备份方案，不允许简单地在数据库运行时只复制主数据库文件。

------------------------------------------------------------------------

# 7. Tauri Command 接口

前端统一通过 Tauri Commands 调用 Rust。

所有业务 Command 都需要明确指定工作空间 ID，防止操作错误数据库。

## 7.1 Workspace

``` text
workspace_list
workspace_create
workspace_open
workspace_close
workspace_rename
workspace_relocate
workspace_set_default
```

## 7.2 Task

``` text
task_create
task_get
task_update
task_delete
task_complete
task_reopen
task_list_pending
task_list_completed
```

## 7.3 Notes

``` text
note_add
note_update
note_delete
note_list
```

## 7.4 Steps

``` text
step_add
step_update
step_delete
step_set_completed
step_reorder
```

## 7.5 Templates

``` text
template_create
template_get
template_update
template_delete
template_list
template_create_task
```

## 7.6 Search

``` text
search_tasks
```

## 7.7 Reminders

``` text
reminder_create
reminder_update
reminder_cancel
```

## 7.8 Backup

``` text
workspace_backup
workspace_verify_backup
workspace_restore
```

### Command 参数规范

例如：

``` typescript
interface CreateTaskInput {
  workspaceId: string;
  title: string;
  description?: string;
  dueAt?: number | null;
  reminderAt?: number | null;
  priority?: number;
}
```

创建模板任务：

``` typescript
interface CreateTaskFromTemplateInput {
  workspaceId: string;
  templateId: string;
  title?: string;
  description?: string;
  dueAt?: number | null;
  reminderAt?: number | null;
  completedStepIds: string[];
}
```

搜索：

``` typescript
interface SearchInput {
  workspaceId: string;
  keyword: string;
  status: "pending" | "completed" | "all";
  fields: "title" | "notes" | "all";
  limit: number;
  offset: number;
}
```

要求：

-   所有 ID 使用 UUID 字符串。
-   所有时间使用 Unix 毫秒。
-   可选字段明确区分未提供和主动清空。
-   所有返回对象必须具有稳定的数据结构。
-   不将 Rust 内部错误直接暴露给前端。
-   Command 返回统一 Result 结构。

推荐错误格式：

``` typescript
interface ApiError {
  code: string;
  message: string;
}
```

错误代码示例：

``` text
WORKSPACE_NOT_FOUND
WORKSPACE_DATABASE_ERROR
TASK_NOT_FOUND
TASK_ALREADY_COMPLETED
INVALID_INPUT
TEMPLATE_NOT_FOUND
REMINDER_INVALID_TIME
SEARCH_ERROR
DATABASE_MIGRATION_FAILED
```

------------------------------------------------------------------------

# 8. 前端界面设计

## 8.1 总体布局

采用三栏式桌面布局。

``` text
┌──────────────┬────────────────────┬─────────────────────┐
│ 工作空间      │ 当前任务列表        │ 任务详情             │
│              │                    │                     │
│ Company A    │ □ 任务 A            │ 标题                │
│ Company B    │ □ 任务 B            │                     │
│ Personal     │ □ 任务 C            │ 创建时间            │
│              │                    │ 截止时间            │
│              │                    │ 提醒                │
│              │                    │                     │
│              │                    │ 执行过程记录        │
│              │                    │                     │
│              │                    │ 完成说明            │
│              │                    │                     │
│ 待办          │                    │                     │
│ 已完成        │                    │                     │
│ 搜索          │                    │                     │
│ 模板          │                    │                     │
│ 设置          │                    │                     │
└──────────────┴────────────────────┴─────────────────────┘
```

## 8.2 首页待办

默认展示当前工作空间的未完成任务。

支持：

-   新建待办
-   编辑标题
-   勾选完成
-   查看任务详情
-   显示截止时间
-   显示逾期状态
-   显示步骤完成进度

默认排序：

1.  有截止时间且已逾期的任务。
2.  有截止时间的任务，按截止时间升序。
3.  无截止时间的任务，按创建时间降序。

不要在第一版增加复杂排序规则。

## 8.3 新建待办

最少输入：

``` text
待办标题：____________________

说明：________________________

截止时间：[可选]

提醒时间：[可选]

模板：[可选]

          [取消] [创建]
```

支持仅填写标题快速创建。

## 8.4 任务详情

包含：

-   标题
-   基础说明
-   创建时间
-   截止时间
-   提醒时间
-   执行步骤
-   执行过程记录
-   完成说明
-   完成 / 重新打开

说明记录按时间线展示。

## 8.5 已完成页面

显示所有已完成任务。

排序：

completed_at DESC。

支持：

-   查看详情
-   查看执行记录
-   查看完成说明
-   重新打开
-   搜索

## 8.6 搜索页面

提供以下筛选：

搜索范围：

-   待办中
-   已完成
-   全部

搜索位置：

-   标题
-   内部说明
-   全部

搜索结果需要显示匹配内容的上下文。

第一版先实现当前工作空间搜索，后续可增加跨工作空间搜索。

## 8.7 模板页面

支持：

-   创建模板
-   编辑模板
-   删除模板
-   添加模板步骤
-   删除模板步骤
-   调整步骤顺序
-   预览模板

从模板创建待办时显示步骤勾选页面。

## 8.8 快捷键

``` text
Ctrl + N          新建待办
Ctrl + K          搜索
Escape            关闭弹窗 / 返回
Enter             确认创建（适用时）
```

macOS 对应使用 Command 键。

------------------------------------------------------------------------

# 9. 提醒系统设计

第一版提醒机制：

-   应用启动时加载所有未触发提醒。
-   使用 Tokio 后台任务定期检查。
-   检查间隔建议 15～30 秒。
-   到达提醒时间时发送系统通知。
-   发送成功后更新提醒状态。
-   应用最小化到系统托盘后继续工作。
-   关闭主窗口时默认隐藏到托盘，而非退出。
-   用户主动退出应用时停止提醒调度。

重要限制：

第一版不承诺应用完全退出后仍然提醒。

如果未来需要在应用彻底退出后继续通知，再考虑 Windows 系统任务计划或
macOS LaunchAgent 等系统级调度机制。

提醒调度必须具备防重复机制，避免程序重启或调度任务重复执行时发送多次通知。

------------------------------------------------------------------------

# 10. Agent 扩展设计

第一版只预留模块，不实现 MCP Server。

## 10.1 设计目标

未来允许 Agent：

-   列出工作空间中的待办。
-   搜索历史任务。
-   读取任务详情。
-   读取执行过程。
-   读取完成总结。
-   查看步骤和历史事件。
-   根据历史记录生成建议。

## 10.2 未来接口

``` text
list_workspaces
list_tasks
search_tasks
get_task
get_task_notes
get_task_steps
get_task_events
```

初期全部只读。

## 10.3 安全原则

-   Agent 只能访问用户明确授权的工作空间。
-   默认只读。
-   不允许 Agent 直接修改数据库文件。
-   后续修改操作必须经过 TaskService。
-   对敏感工作空间允许关闭 Agent 访问。
-   不将数据库文件暴露到网络端口。

## 10.4 数据兼容性

数据库 Schema 必须支持版本迁移。

未来 Agent 不应依赖 SQLite 内部表结构作为唯一接口，而应使用稳定的 DTO
或服务 API。

------------------------------------------------------------------------

# 11. 错误处理与数据安全

## 11.1 数据库

-   开启 WAL。
-   开启外键约束。
-   配置 Busy Timeout。
-   使用事务。
-   防止并发修改导致数据不一致。
-   启动时检查数据库完整性。
-   数据库迁移前进行备份。

## 11.2 工作空间

-   不允许两个工作空间指向同一个数据库文件。
-   创建空间时检查路径合法性。
-   打开空间时检查 workspace_id。
-   数据库损坏时不能自动覆盖。
-   路径不存在时提示重新定位。
-   移动工作空间必须确保数据库关闭后执行。

## 11.3 备份

第一版提供手动备份。

备份文件建议：

``` text
Company_A_backup_20261225.db
```

恢复时：

1.  验证文件是否为合法 SQLite 数据库。
2.  检查工作空间 ID。
3.  检查 Schema 版本。
4.  执行完整性检查。
5.  确认目标路径。
6.  创建当前数据库备份。
7.  恢复目标数据库。

------------------------------------------------------------------------

# 12. 开发任务拆分

采用阶段式开发，不允许一次性生成全部代码。

## Phase 0：项目初始化

任务：

-   创建 Tauri 2 项目。
-   配置 Vue 3。
-   配置 TypeScript。
-   配置 Tailwind CSS。
-   配置 Rust 项目。
-   建立目录结构。
-   建立 Git 仓库。
-   建立基础 README。
-   验证 Windows 和 macOS 构建。

交付：

-   能正常启动的空白桌面应用。
-   前后端通信示例。
-   项目基础文档。

## Phase 1：数据库与工作空间

任务：

-   实现 WorkspaceManager。
-   实现全局注册配置。
-   实现工作空间创建。
-   实现工作空间打开。
-   实现工作空间切换。
-   实现路径验证。
-   实现 SQLite 初始化。
-   实现数据库迁移。
-   实现数据库连接管理。
-   实现工作空间重定位。

交付：

-   能创建多个独立工作空间。
-   每个工作空间有独立数据库。
-   能关闭、打开、切换工作空间。
-   数据能够在应用重启后保留。

## Phase 2：基础待办

任务：

-   实现 tasks 表。
-   实现 TaskRepository。
-   实现 TaskService。
-   实现 Task Commands。
-   实现待办列表。
-   实现待办创建。
-   实现待办编辑。
-   实现待办删除。
-   实现完成和重新打开。
-   实现基础说明。

交付：

-   完整的待办 CRUD。
-   状态流转正常。
-   创建时间和完成时间准确。
-   数据持久化正常。

## Phase 3：说明记录与事件

任务：

-   实现 task_notes。
-   实现 task_events。
-   实现说明添加、编辑、删除。
-   实现完成说明。
-   实现事件记录。
-   实现时间线展示。

交付：

-   可以完整记录任务执行过程。
-   完成后可以添加总结。
-   可以查看任务重要历史变化。

## Phase 4：多步骤与模板

任务：

-   实现 templates。
-   实现 template_steps。
-   实现 task_steps。
-   实现模板 CRUD。
-   实现模板步骤编辑。
-   实现模板任务创建。
-   实现创建时预勾选步骤。
-   实现步骤排序和进度显示。

交付：

-   模板创建和编辑正常。
-   模板生成的任务步骤独立。
-   修改模板不会影响历史任务。

## Phase 5：搜索

任务：

-   检查 SQLite FTS5 支持。
-   创建 task_fts。
-   实现索引维护。
-   实现 SearchService。
-   实现标题搜索。
-   实现说明搜索。
-   实现完成状态过滤。
-   实现搜索结果上下文。
-   实现分页。

交付：

-   三种搜索范围正确。
-   三种搜索字段正确。
-   数据更新后索引保持一致。

## Phase 6：提醒与托盘

任务：

-   实现 reminders。
-   实现提醒设置。
-   实现提醒修改和取消。
-   实现 Tokio 调度器。
-   实现系统通知。
-   实现系统托盘。
-   实现应用启动时恢复提醒。
-   实现防重复通知。

交付：

-   应用运行期间提醒正常。
-   最小化后提醒正常。
-   退出和重启后提醒状态正确。

## Phase 7：备份和稳定性

任务：

-   实现数据库备份。
-   实现备份验证。
-   实现数据库恢复。
-   实现数据库完整性检查。
-   测试异常退出。
-   测试数据库迁移。
-   测试多工作空间隔离。
-   完善错误提示。

交付：

-   具备基本数据保护能力。
-   具备可恢复能力。

## Phase 8：Agent 接口预留

任务：

-   整理稳定 DTO。
-   整理只读 Service 接口。
-   编写 Agent 接入说明。
-   明确未来 CLI 和 MCP 的调用边界。

交付：

-   Agent 接入设计文档。
-   不实现实际 AI 功能。

------------------------------------------------------------------------

# 13. 测试与验收标准

## 13.1 工作空间测试

  测试项目       验收条件
  -------------- ----------------------
  创建空间       正常创建目录和数据库
  重名空间       有明确处理规则
  创建多个空间   数据库相互独立
  切换空间       数据不串空间
  重启应用       空间信息正常恢复
  移动空间       可以重新定位并打开
  路径丢失       不丢失注册信息
  数据库异常     提示错误，不自动覆盖

## 13.2 待办测试

  测试项目       验收条件
  -------------- --------------------
  创建待办       只输入标题即可
  编辑待办       修改内容正确保存
  完成待办       自动记录完成时间
  重新打开       状态恢复为未完成
  修改截止时间   保存准确
  删除待办       软删除，不直接丢失
  完成说明       完成后可以继续编辑

## 13.3 说明记录测试

  测试项目   验收条件
  ---------- ------------------
  添加说明   成功保存
  编辑说明   内容更新
  删除说明   正确删除
  多条说明   按时间排序
  完成说明   与过程记录分离
  任务重开   原有记录完整保留

## 13.4 模板测试

  测试项目     验收条件
  ------------ ----------------
  创建模板     正常
  编辑模板     正常
  添加步骤     正常
  调整顺序     顺序正确
  生成待办     正确复制步骤
  预勾选步骤   状态正确
  修改模板     不影响历史任务
  删除模板     不影响已有任务

## 13.5 搜索测试

  测试项目         验收条件
  ---------------- ------------------
  标题搜索         正确命中
  过程说明搜索     正确命中
  完成说明搜索     正确命中
  标题与说明搜索   正确命中
  仅待办           不返回已完成任务
  仅已完成         不返回未完成任务
  全部搜索         两种状态均可检索
  删除任务         默认不返回
  更新说明         索引同步更新

## 13.6 提醒测试

  测试项目   验收条件
  ---------- ----------------
  创建提醒   正常
  修改提醒   正常
  取消提醒   不再触发
  完成任务   未触发提醒取消
  重启应用   未触发提醒恢复
  最小化     仍然能够提醒
  重复调度   不重复发送

## 13.7 性能目标

以普通办公电脑为测试环境。

建议目标：

-   冷启动：3 秒以内。
-   已启动状态下切换工作空间：1 秒以内。
-   创建和完成待办：交互响应 200 ms 以内。
-   常规任务列表：1000 条数据下正常流畅。
-   全文搜索：1 万条任务及其说明下，常见查询 500 ms 以内。
-   应用空闲时不应持续占用大量 CPU。

以上是工程目标，不是对所有设备的绝对保证，需要通过实际测试验证。

------------------------------------------------------------------------

# 14. 代码质量要求

1.  Rust 代码使用明确的模块边界。
2.  核心业务逻辑必须有单元测试。
3.  数据库 Repository 必须有集成测试。
4.  数据库 Schema 通过 Migration 管理。
5.  所有 Command 必须处理错误。
6.  不允许使用 unwrap() 处理正常业务流程中的潜在错误。
7.  不允许把 SQL 语句散落在 Command 中。
8.  不允许前端重复实现后端业务规则。
9.  不允许通过直接修改 SQLite 文件实现 Agent 操作。
10. 不允许为了扩展性过度抽象。
11. 不引入没有实际需求的依赖。
12. 每个阶段完成后必须执行编译、测试和格式检查。

建议使用：

``` bash
cargo fmt --check
cargo clippy --all-targets
cargo test
npm run type-check
npm run build
```

具体脚本名称由项目初始化时统一配置。

------------------------------------------------------------------------

# 15. 第一版最终交付标准

TaskSpace V1.0 需要达到：

-   可以在 Windows 和 macOS 正常运行。
-   可以创建多个工作空间。
-   每个工作空间使用独立 SQLite 数据库。
-   可以指定工作空间存储路径。
-   可以创建和管理待办。
-   可以记录执行过程。
-   可以添加完成总结。
-   可以设置截止时间。
-   可以管理提醒。
-   可以查看已完成历史。
-   可以搜索标题和内部说明。
-   可以创建多步骤模板。
-   可以从模板创建待办并选择当前阶段。
-   可以进行数据库备份和恢复。
-   所有数据在应用重启后正常保留。
-   不同工作空间的数据完全隔离。
-   具备数据库迁移能力。
-   不依赖网络即可完成核心操作。

**V1.0
的完成标准不是功能数量，而是整个数据生命周期可靠：创建、执行、记录、完成、搜索、备份、恢复。**

------------------------------------------------------------------------

# 16. 给 Claude Code 的执行要求

请严格按照以下要求执行项目。

## 第一阶段：理解和规划

1.  完整阅读本设计文档。
2.  检查当前项目目录。
3.  如果是空目录，初始化 Tauri 2 + Vue 3 + TypeScript 项目。
4.  如果已有项目，先检查现有代码，不要覆盖已有内容。
5.  将设计文档拆分为可执行的开发任务。
6.  明确 Rust 和前端之间的接口。
7.  检查依赖兼容性。

在完成架构规划后，先输出：

-   最终项目目录结构。
-   Cargo 依赖清单。
-   npm 依赖清单。
-   数据库初始化方案。
-   核心模块依赖关系。
-   Phase 0 和 Phase 1 的实施步骤。

不要立即生成全部功能代码。

## 第二阶段：逐步开发

按照 Phase 0 至 Phase 8 的顺序执行。

每个阶段必须：

1.  先说明本阶段目标。
2.  明确修改和新增的文件。
3.  实现业务逻辑。
4.  添加必要测试。
5.  执行编译和测试。
6.  修复发现的问题。
7.  更新开发文档。
8.  总结本阶段完成情况。

未经确认，不要跳过阶段，也不要为了快速完成而删除设计中的必要功能。

## 第三阶段：代码约束

-   优先保证可维护性，而不是追求代码量少。
-   不要把所有逻辑堆在 main.rs。
-   不要把数据库操作写进 Vue。
-   不要使用全局可变变量随意管理状态。
-   不要过度抽象。
-   不要擅自增加复杂功能。
-   不要擅自改变数据库组织方式。
-   遇到设计不明确的地方，先提出问题和建议，不要自行做重大架构决定。

## 第四阶段：完成报告

每个阶段完成后输出：

``` text
阶段名称：

已完成：
- ...

新增文件：
- ...

修改文件：
- ...

测试结果：
- ...

未完成：
- ...

潜在问题：
- ...

下一阶段：
- ...
```

------------------------------------------------------------------------

# 17. 项目核心决策记录

  项目       决策
  ---------- --------------------------
  产品名称   TaskSpace
  应用形态   纯桌面应用
  桌面框架   Tauri 2
  前端       Vue 3 + TypeScript
  后端       Rust
  数据库     SQLite
  工作空间   每个空间独立数据库
  搜索       SQLite FTS5
  数据路径   用户自定义
  说明记录   独立时间线记录
  完成说明   独立字段
  多步骤     task_steps
  模板       模板步骤复制到实际任务
  提醒       应用运行期间后台调度
  Agent      未来 CLI + MCP，只读优先
  数据原则   Local-first
  开发模式   分阶段、模块化、测试驱动

**最终设计原则：TaskSpace
是一个以任务为入口、以过程记录为核心、以工作空间为数据边界、以 Agent
可读取为长期扩展方向的轻量级本地桌面工具。**
