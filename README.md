# TaskSpace

TaskSpace 是一个**本地优先（Local-first）**的桌面待办管理应用：不仅记录「要做什么」，也记录「怎么做的」和「最后怎么完成的」。

- 桌面端：**Tauri 2 + Rust + SQLite（FTS5）**
- 前端：**Vue 3 + TypeScript + Vite + Tailwind CSS**
- 平台：Windows 10/11、macOS
- 数据完全存储在本地，核心功能不依赖网络

> 版本更新说明见 [CHANGELOG.md](./CHANGELOG.md)；当前版本发布文案见 [docs/releases/v1.3.1.md](./docs/releases/v1.3.1.md)。

---

## 核心特性

| 模块 | 说明 |
| --- | --- |
| 多工作空间 | 每个工作空间拥有独立目录与 SQLite 数据库（`workspace.db`），同时附带 `workspace.json` 清单用于识别与迁移；数据完全隔离 |
| 待办管理 | 创建、编辑、删除（软删除）、完成、重新打开；支持截止时间、优先级（普通 / 重要）、独立的计划完成日期（`scheduled_date`，`YYYY-MM-DD`）、当前行动（`current_action`，最多 500 字符）与所属事项（`group_id`） |
| 事项管理 | 侧边栏「事项」页面按事项组织任务：卡片展示待办 / 已完成 / 任务总数与最近活动；支持新建、编辑、删除（删除只释放成员任务，不删除任务）；事项详情页提供关系视图（SVG 关系图 + 跨事项关联，节点可点击定位任务）、任务视图（按状态分组）与时间线（合并事项与成员任务事件）；可在事项内直接新建待办（自动预设所属事项）；设置中可开启「创建任务时必须选择事项」（默认关闭）。V1.3.1 支持未命名事项：列表 / 详情显示「未命名事项」与「待命名」标记，提供命名入口，命名后事项 ID、任务归属与关系不变 |
| 自动创建未命名事项（V1.3.1） | 从任务详情创建关联任务（FOLLOWS / DERIVED_FROM / SUPERSEDES）时：原任务已有事项则新任务默认继承；原任务没有事项则自动创建一个未命名事项，并将原任务与新任务同时归入（原任务状态不变，替代关系仍按既有规则处理）；创建弹窗明确提示归入行为，成功后提示「已创建未命名事项，原任务和新任务已归入」；用户主动选择其他事项或「不归入任何事项」时不迁移原任务、不合并事项；事项创建、归组、新任务、关系与事件同事务完成，支持 `requestId` 幂等防重复提交，事件共享 `operation_id` |
| 后续任务（`FOLLOWS`） | 任务详情页可「创建后续任务」：不改变原任务状态，任意状态的原任务均可创建；可填写后续说明；默认继承原任务所属事项（原任务无事项时自动创建未命名事项并将两者归入，也可选择其他事项或不归入）；关系区块按后续 / 前置 / 衍生 / 衍生来源 / 替代分组展示 |
| 当前行动与列表展示 | 「当前行动」用于表达此刻要做的事，可在新建 / 编辑 / 模板创建 / 快速添加 / 详情页内联编辑；列表展示模式支持紧凑（仅标题）、两级（标题 + 当前行动，默认）、详细（标题 + 当前行动 + 说明与全部元信息），在「设置 → 待办偏好」即时切换 |
| 全局快捷添加 | 系统级全局快捷键（默认 Windows / Linux `Ctrl+Shift+Space`、macOS `Command+Shift+Space`，可在设置中录制 / 修改 / 停用 / 恢复默认）唤起独立的快速添加窗口：输入标题按 `Enter` 创建、`Esc` 关闭；可展开高级选项（描述 / 当前行动 / 优先级 / 计划日期 / 截止时间）；可选择所属事项（开启「必须选择事项」后为必选）；目标工作空间按「默认 → 最近使用 → 首个可用」解析且可切换，无可用工作空间时提示打开主窗口；创建成功后窗口隐藏并通知主窗口刷新；快捷键注册失败不影响应用启动并展示原因 |
| 任务生命周期 | 状态：待办（TODO）/ 已完成（COMPLETED）/ 已取消（CANCELLED）/ 已搁置（ON_HOLD）/ 已替代（SUPERSEDED）；取消、搁置、替代记录状态原因与状态变更时间；非活动任务自动取消未触发提醒（保留已触发历史），不进入普通日历与逾期统计；已终止任务（已取消 / 已搁置 / 已替代）在独立「已终止」区域管理，支持状态筛选、标题搜索、按状态变更时间排序、查看原因与关系，并可二次确认恢复为待办（保留原 ID、创建时间、过程记录、历史与关系；不自动改日期、不自动激活旧提醒） |
| 任务衍生与替代 | 任务详情页可创建衍生任务（可复制未完成步骤，原任务状态不变）与替代任务（同一事务内创建新任务、建立 `SUPERSEDES` 关系并将原任务标记为已替代，任一步失败整体回滚；原任务已有替代任务时需二次确认）；展示任务关系、关联任务状态与备注，可点击跳转查看 |
| 变更历史 | 标题、基础说明、状态、关系、替代、当前行动、所属事项、后续任务、附件与事项等变化分别写入结构化事件（`TASK_TITLE_CHANGED` / `TASK_DESCRIPTION_CHANGED` / `TASK_STATUS_CHANGED` / `TASK_RELATION_CREATED` / `TASK_DERIVED_CREATED` / `TASK_SUPERSEDED` / `TASK_CURRENT_ACTION_CHANGED` / `TASK_GROUP_CHANGED` / `TASK_FOLLOW_UP_CREATED` / `ATTACHMENT_ADDED` / `ATTACHMENT_DELETED` / `GROUP_CREATED` / `GROUP_UPDATED` / `GROUP_DELETED`），与业务修改在同一事务内完成；事件历史展示状态变化原因与关系变化 |
| 日历与任务计划 | 月 / 周 / 日视图按本地自然日展示任务：计划日期（`scheduled_date`）、截止日期（`due_at` 本地自然日）与实际完成日期（`completed_at` 本地自然日）分别归属；同一任务同一天去重合并并用标签表达多种属性；日视图含已完成 / 今日计划 / 今日截止分组与统计；支持从已有待办中搜索多选安排日期、新建并安排当天、改期、取消计划与批量顺延过去未完成计划；月 / 周视图支持把未完成任务拖拽到其他日期直接改期（原计划日期不变则忽略，已完成任务不可拖拽）；提供逾期摘要与任务过多折叠；切换工作空间自动清空重载 |
| 主题与外观 | 浅色 / 深色 / 跟随系统（默认，实时监听系统主题）；6 种预设强调色与自定义 HEX（带格式校验），自动生成浅深主题的 hover / active / soft / strong 色阶；状态语义色（完成 / 警告 / 逾期）与强调色分离；外观为应用级设置，持久化到配置目录 `settings.json`（原子写入，损坏时回退默认值），不写入工作空间数据库 |
| 待办列表排序 | 未完成待办依次按：已逾期 → 有截止时间（升序）→ 无截止时间（创建时间降序）排列；已完成按完成时间降序 |
| 执行过程记录 | 每个待办可追加多条带时间戳的过程记录（`task_notes`） |
| 过程记录附件 | 每条过程记录可添加图片与文件（文件选择或拖拽到记录）：图片缩略图异步预览、打开、在文件管理器中定位、删除；显示文件名 / 大小 / MIME 与「文件缺失」标记；物理文件存于工作空间 `attachments/<id 前 2 位>/`（临时文件先写 `.tmp/` 再原子移动），数据库仅存元数据（`relative_path`、`sha256`、`mime_type`、`file_size`）；删除记录时同步清理附件；`attachment_check` 可统计缺失并校验 SHA-256 识别损坏；剪贴板粘贴图片暂未实现 |
| 多步骤 | 为待办添加步骤、勾选完成、上下调整顺序、删除；列表显示步骤完成进度 |
| 完成说明 | 完成任务时记录总结、经验或产出，独立字段保存，与过程记录分离 |
| 待办模板 | 创建带步骤的模板，从模板创建待办时自动复制步骤，并可预先勾选当前已完成阶段；从模板创建的任务与模板互相独立 |
| 全文搜索 | 搜索标题、基础说明、过程记录、完成说明、步骤；支持状态筛选（待办中 / 已完成 / 已取消 / 已搁置 / 已替代 / 全部）与字段筛选（标题 / 内部说明 / 全部）；英文使用 FTS5 前缀匹配，中文与特殊字符使用安全的子串匹配，并展示命中上下文 |
| 截止时间与提醒 | 设置截止时间与提醒时间；应用运行期间由后台任务每 15 秒轮询到期提醒，发送系统通知；提醒按原子认领机制发送，不重复通知 |
| 已完成历史 | 查看所有已完成待办、完成说明与执行记录，可重新打开 |
| 备份与恢复 | 在线备份当前工作空间（数据库 + 附件目录 `<备份名>.attachments/`）；备份校验（schema、完整性、外键、附件数量与缺失提示）；从备份创建新工作空间；恢复前自动生成保护性备份（含旧附件目录）并检测冲突；从备份恢复时一并恢复附件 |
| 系统托盘 | 关闭主窗口默认隐藏到系统托盘而不退出，提醒调度继续工作；托盘菜单可显示主窗口或彻底退出 |
| 数据迁移 | 基于 `schema_migrations` 的版本化迁移（当前最新版本 6：`0003_task_schedule.sql` 增加 `scheduled_date`；`0004_task_lifecycle.sql` 扩展任务状态为 0–4、新增 `status_reason` / `status_changed_at` 与任务关系表 `task_relations`；`0005_v13_groups_actions_attachments.sql` 新增事项、事项事件、附件与附件清理表，重建 `task_relations` 支持 `FOLLOWS`，`tasks` 新增 `group_id` / `current_action`；`0006_v131_related_task_groups.sql` 为 `task_groups` 增加 `is_unnamed` 并新增 `related_task_requests` 幂等请求表）；已有数据库在迁移前自动备份；迁移期间临时关闭外键并在完成后执行 `PRAGMA foreign_key_check` 校验；拒绝打开 schema 版本高于当前应用的数据库；旧数据默认 `group_id = NULL`、`current_action = ''`、`is_unnamed = 0` |
| Agent 预留 | 每个工作空间可开关 `agent_enabled`，只读访问层 `AgentAccess` 已预留，为未来 CLI / MCP 接入提供稳定数据结构与事件流（`task_events`）；V1.2 支持按全部生命周期状态列出任务与查询任务关系；V1.3 新增任务附件、当前行动、事项列表 / 详情 / 任务 / 时间线只读查询 |

### V1.3 暂不包含

用户账户与登录、云同步、多人协作、团队权限管理、应用完全退出后接收全局快捷键或开机自启、AI 自动规划、跨工作空间搜索、剪贴板图片粘贴附件、附件在线预览编辑、任务关系图的手动拖拽布局。

---

## 快速开始

### 环境要求

- Node.js ≥ 20（开发时使用 v22）
- Rust 工具链（stable）
- 平台构建依赖：
  - **Windows**：WebView2 Runtime（Windows 11 自带，Windows 10 通常已随 Edge 安装）；MSVC 构建工具，或 MinGW-w64（GNU 工具链，本仓库当前验证环境）
  - **macOS**：Xcode Command Line Tools

> 本机验证使用的是 `stable-x86_64-pc-windows-gnu` 工具链，链接器在 `~/.cargo/config.toml` 指向 MinGW 的 `gcc.exe`。因此在当前机器上执行 Rust/Tauri 命令前需要将工具链加入 `PATH`：
>
> ```bash
> export PATH="/c/Users/Lxj/.cargo/bin:/c/dev-env/mingw64/bin:$PATH"
> ```

### 安装依赖

```bash
npm install
```

### 开发模式

```bash
npm run tauri dev
```

Vite 开发服务器监听 `http://localhost:1420`，Tauri 窗口加载该地址，Rust 端热重载需重新运行命令。

### 类型检查与前端构建

```bash
npm run type-check     # vue-tsc --noEmit
npm run build          # 类型检查 + Vite 生产构建，输出到 dist/
```

### 运行后端测试

```bash
cd src-tauri
cargo test
```

### 构建桌面应用与安装包

```bash
# 仅构建可执行文件（不打包安装程序）
npm run tauri -- build --no-bundle

# 构建 Windows 安装包（NSIS，输出在 src-tauri/target/release/bundle/nsis/）
npm run tauri -- build
```

构建产物位置：

| 产物 | 路径 |
| --- | --- |
| Windows 可执行文件 | `src-tauri/target/release/taskspace.exe` |
| Windows 安装包（NSIS） | `src-tauri/target/release/bundle/nsis/TaskSpace_1.3.1_x64-setup.exe`（5.67 MiB，SHA-256：`37c2a6262fb28ed373abc20d8d1562285ab5e5f7a859102ab5315d3fb784b6ab`） |
| 前端静态资源 | `dist/` |

> 如使用 MSVC 工具链（默认 `x86_64-pc-windows-msvc`），无需配置 MinGW 链接器，按上方标准流程即可。仓库中 `src-tauri/Cargo.toml` 的 `crate-type` 为 `["staticlib", "rlib"]`（桌面端不需要 `cdylib`；MinGW `ld` 导出大量 Tauri 符号时会报 `export ordinal too large`）。
>
> 打包前请先**退出正在运行的 TaskSpace**（托盘图标右键 → 退出 TaskSpace），否则 Windows 会锁定 `taskspace.exe` 与 `WebView2Loader.dll`，导致覆盖构建失败。
>
> 打包 NSIS 安装包时需要从 GitHub 下载 NSIS 与插件。若当前网络无法直连 GitHub，可设置下载镜像后再执行打包：
>
> ```bash
> export TAURI_BUNDLER_TOOLS_GITHUB_MIRROR="https://gh-proxy.com"
> npm run tauri -- build
> ```

---

## 使用说明

1. 首次启动后，应用会提示创建第一个工作空间：输入名称并选择存放父目录，应用会在 `<父目录>/<工作空间名>/` 下创建 `workspace.db` 与 `workspace.json`。
2. Windows 安装包为中文界面的 NSIS 安装程序，默认按当前用户安装（无需管理员权限）。
2. 在左侧切换工作空间，进入「待办」页面。
3. 点击「新建待办」（或 `Ctrl + N`）：仅填写标题即可快速创建，也可选择模板、所属事项（可直接新建事项）、当前行动、截止时间、提醒时间与优先级；若已在「设置 → 待办偏好」开启「创建任务时必须选择事项」，则必须选择事项后才能创建。
4. 点击待办打开右侧详情面板：设置 / 内联编辑当前行动、切换所属事项、添加过程记录（可附带图片与文件）、管理步骤、设置提醒与计划完成日期、完成任务（填写完成说明）或重新打开。
5. （可选）在「模板」页面维护待办模板及其步骤，之后从模板快速创建待办（创建时可设置当前行动与所属事项）。
6. 在「日历」页面管理任务时间：支持月 / 周 / 日视图与上一周期 / 今天 / 下一周期导航；点击日期格进入当天日视图；在日视图查看统计与已完成 / 今日计划 / 今日截止分组，使用「从已有待办中添加」搜索多选安排日期，或用「新建并安排当天」自动填入计划日期；过去未完成计划可逐项或批量顺延、改期、取消或保留；页面顶部提供逾期任务摘要。
7. 在「事项」页面管理事项：卡片展示各事项的任务统计与最近活动，支持新建 / 编辑 / 删除；进入事项详情可切换「关系视图 / 任务视图 / 时间线」，在关系视图中点击节点或跨事项关联可定位任务，并可「在此事项中新建待办」。
8. 在「搜索」页面（`Ctrl + K`）按关键词、状态和字段范围搜索当前工作空间。
9. 在「已终止」页面管理已取消 / 已搁置 / 已替代的任务：按状态筛选、按标题搜索、按状态变更时间排序，查看任务详情、状态原因与关系；点击任务可查看详情，点击左侧按钮或详情中的「恢复为待办」可在二次确认后恢复（原计划 / 截止日期不变，原提醒不自动激活）。
10. 在任务详情页可完成、搁置、取消任务，或「创建衍生任务」「创建替代任务」「创建后续任务（FOLLOWS）」；「任务关系」区块按后续 / 前置 / 衍生 / 衍生来源 / 替代分组展示并可跳转关联任务；事件历史中可查看状态变更、关系创建、当前行动与所属事项变更、附件增删、标题 / 说明修改等结构化记录。
11. 在过程记录上可点击「添加附件」选择文件，或把文件拖拽到对应记录；图片显示缩略图，可预览、打开、定位或删除，缺失文件会标记「文件缺失」。
12. 在「设置」页面管理外观（浅色 / 深色 / 跟随系统、预设强调色与自定义 HEX、主题预览、恢复默认）、全局快捷添加（开关、快捷键录制 / 输入、状态与失败原因、恢复默认）、待办偏好（列表展示模式：紧凑 / 两级 / 详细；创建任务时必须选择事项），以及工作空间（重命名、重新定位、设为默认、备份、Agent 访问开关）与从备份恢复工作空间。
13. 在任意应用中按全局快捷键（默认 `Ctrl + Shift + Space`，macOS 为 `Command + Shift + Space`）唤起快速添加窗口：输入标题按 `Enter` 创建，`Esc` 隐藏窗口；可切换工作空间、选择所属事项，或展开高级选项填写当前行动、描述、优先级、计划日期与截止时间。

### 快捷键

| 快捷键 | 功能 |
| --- | --- |
| `Ctrl + N`（macOS 为 `Cmd + N`） | 新建待办 |
| `Ctrl + K`（macOS 为 `Cmd + K`） | 跳转到搜索页面 |
| `Ctrl + Shift + Space`（macOS 为 `Command + Shift + Space`） | 全局唤起快速添加窗口（可在设置中修改或停用） |
| `Esc` | 关闭弹窗 / 隐藏快速添加窗口 / 返回 |
| `Enter` | 在适用场景确认创建（如快速添加、添加步骤、模板等） |

---

## 数据存储

源代码目录与用户数据目录完全分离。应用配置与默认数据根目录由系统应用数据目录决定：

- **Windows**：`%LOCALAPPDATA%\com.taskspace.app\`（配置见 `workspaces.json` 与 `settings.json`，默认工作空间根目录为 `TaskSpaceData\`）
- **macOS**：`~/Library/Application Support/com.taskspace.app/`

工作空间目录结构示例：

```text
TaskSpaceData/
├── Company_A/
│   ├── workspace.json        # 工作空间清单（id / name / version / created_at / database）
│   ├── workspace.db          # SQLite 数据库（WAL 模式）
│   └── attachments/          # 过程记录附件（首次添加附件时创建，按附件 id 前 2 位分桶）
│       ├── ab/
│       │   └── <uuid>.png
│       └── .tmp/             # 写入中的临时文件（完成后原子移动）
└── Personal/
    ├── workspace.json
    └── workspace.db
```

全局注册表 `workspaces.json` 只保存工作空间元信息（ID、名称、数据库绝对路径、工作空间路径、创建时间、默认工作空间），不存放待办内容。应用级设置保存在同目录的 `settings.json`（`version`、`appearance: { mode, accentColor }`、`globalShortcut: { enabled, shortcut }`、`taskSettings: { requireTaskGroup, taskListDisplayMode }`、`lastWorkspaceId`），采用临时文件 + 原子替换写入；文件缺失、损坏或字段非法时回退默认值（非法快捷键回退平台默认值，非法展示模式回退「两级」），更新任一项都会保留其余字段。所有配置写入均采用临时文件 + 原子替换策略；路径丢失时保留注册信息并提示重新定位，不会静默删除数据。

---

## 项目结构

```text
.
├── index.html                     # 前端入口 HTML
├── package.json                   # npm 脚本与依赖
├── vite.config.ts                 # Vite 配置（端口 1420、@ 别名）
├── tailwind.config.js
├── src/                           # Vue 3 前端
│   ├── main.ts / App.vue
│   ├── assets/main.css            # Tailwind 与通用组件样式
│   ├── router/index.ts            # hash 路由：/todo /groups /groups/:id /calendar /history /terminated /search /templates /settings /quick-add
│   ├── types/                     # 前端类型定义（workspace / task / group / attachment / template / calendar / appearance / quickAdd）
│   ├── services/                  # Tauri invoke 封装（workspaceApi / taskApi / groupApi / templateApi / searchApi / calendarApi / settingsApi / quickAddApi）
│   ├── stores/                    # reactive 状态：workspace / task / group / ui / settings / calendar / appearance
│   ├── utils/                     # 时间与日期格式化、本地自然日运算、事件文案、状态文案
│   ├── components/
│   │   ├── common/                # 图标、弹窗、确认框、空状态、Toast
│   │   ├── layout/                # 主布局、侧边栏、工作空间切换与编辑弹窗
│   │   ├── task/                  # 列表项、详情、编辑器、步骤、记录与附件、完成说明、关系弹窗
│   │   ├── group/                 # 事项关系图（SVG）、事项时间线
│   │   ├── calendar/              # 工具栏、月/周/日视图、日期格、任务条目、统计、任务选择器
│   │   ├── settings/              # 外观与主题设置、全局快捷添加设置、待办偏好设置
│   │   └── template/              # 模板列表、编辑器、步骤编辑、从模板创建
│   └── pages/                     # Todo / Group / GroupDetail / Calendar / History / Terminated / Search / Template / Settings / QuickAdd
├── src-tauri/                     # Tauri + Rust 后端
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── capabilities/default.json
│   ├── migrations/
│   │   ├── 0001_initial.sql       # 初始表结构
│   │   ├── 0002_search.sql        # FTS5 全文索引虚拟表
│   │   ├── 0003_task_schedule.sql # 任务计划日期 scheduled_date 与部分索引
│   │   ├── 0004_task_lifecycle.sql # 任务生命周期状态扩展与任务关系表 task_relations（重建 tasks 表）
│   │   ├── 0005_v13_groups_actions_attachments.sql # 事项 / 事项事件 / 附件 / 附件清理表，重建 task_relations 支持 FOLLOWS，tasks 新增 group_id 与 current_action
│   │   └── 0006_v131_related_task_groups.sql # task_groups.is_unnamed 与关联任务幂等请求表 related_task_requests
│   └── src/
│       ├── main.rs / lib.rs       # 入口、托盘、提醒调度、全局快捷键插件、命令注册
│       ├── state.rs               # AppState（工作空间管理器、备份服务、设置服务、快捷键管理器、退出标志）
│       ├── shortcut.rs            # 全局快捷键管理器（注册 / 注销 / 失败回滚 / 状态）
│       ├── quick_add.rs           # 快速添加窗口生命周期与目标工作空间解析
│       ├── errors/                # AppError → 稳定错误码 → ApiError
│       ├── utils.rs               # 时间、ID、输入校验工具
│       ├── models/                # 数据模型与命令输入结构
│       ├── database/
│       │   ├── connection.rs      # 连接配置（WAL/外键/busy_timeout）、WorkspaceDb、在线备份
│       │   ├── migration.rs       # 版本化迁移、迁移前自动备份与外键完整性校验
│       │   └── repositories/      # task / group / attachment / note / step / template / reminder / event / relation 数据访问
│       ├── services/              # task / group / attachment / note / step / template / search / reminder / calendar / settings / workspace / backup
│       ├── workspace/             # 全局注册表与 WorkspaceManager
│       ├── agent/                 # AgentAccess 只读访问层
│       ├── commands/              # Tauri 命令（按模块拆分）
│       └── tests.rs               # 后端集成测试
├── scripts/gen_icons.py           # 生成应用图标（PNG / ICO / ICNS）
└── TaskSpace_Technical_Design.md  # 技术设计文档
```

---

## 架构要点

### 数据模型

- `tasks`：待办（`status` 0 待办 / 1 已完成 / 2 已取消 / 3 已搁置 / 4 已替代、`priority` 0 普通 / 1 重要、`due_at`、`scheduled_date` 计划完成日期 `YYYY-MM-DD`、`completed_at`、`completion_note`、`template_id`、`deleted_at` 软删除、`status_reason` 非活动状态原因、`status_changed_at` 进入当前状态的时间、`group_id` 所属事项（可空，外键指向 `task_groups` 并置空）、`current_action` 当前行动（非空，默认 `''`））
- `task_groups`：事项（`name`、`is_unnamed` 未命名标记（V1.3.1，未命名时 `name = ''`）、`description`、创建 / 更新时间，软删除 `deleted_at`）
- `related_task_requests`：关联任务创建请求幂等表（`request_key` 主键、`task_id`、创建时间），同一请求键重复提交返回已创建任务（V1.3.1）
- `task_relations`：任务关系（`source_task_id` 新任务、`target_task_id` 原任务、`relation_type` 为 `DERIVED_FROM` / `SUPERSEDES` / `FOLLOWS`、`note`、唯一约束与自引用检查；软删除任务保留关系）
- `attachments`：过程记录附件元数据（`note_id` 外键级联删除、`original_name`、`stored_name`、`relative_path`、`mime_type`、`file_size`、`sha256`、创建时间）；物理文件位于工作空间 `attachments/` 目录
- `attachment_cleanup`：附件物理删除失败或崩溃恢复队列（工作空间打开时处理待清理项）
- `task_group_events`：事项事件流（创建、更新、删除、成员释放等），用于事项时间线
- `task_notes`：执行过程记录（时间线）
- `task_steps`：执行步骤（排序、完成状态、完成时间）
- `templates` / `template_steps`：待办模板与模板步骤
- `reminders`：提醒（每个任务最多一条；状态 0 待提醒 / 1 已触发 / 2 已取消；任务完成 / 删除 / 取消 / 搁置 / 被替代时自动取消未触发提醒，已触发历史保留）
- `task_events`：任务事件流（创建、更新、完成、重开、状态变更、标题 / 说明变更、关系创建、衍生、替代、步骤/记录/提醒变更等），为审计与未来 Agent 提供统一事实来源
- `task_fts`：FTS5 全文索引虚拟表（`unicode61` 分词），在业务事务内与任务数据同步维护
- `schema_migrations` / `workspace_meta`：迁移版本与工作空间元数据

### 可靠性与数据完整性

- 所有涉及重要数据修改的操作都在 SQLite 事务（`TransactionBehavior::Immediate`）内完成。
- SQLite 连接启用 `journal_mode = WAL`、`foreign_keys = ON`、`busy_timeout = 5000ms`、`synchronous = NORMAL`。
- 备份使用 SQLite 在线备份 API，并同时打包附件目录（`<备份名>.attachments/`）；恢复前校验备份文件与 schema 版本（含附件数量与缺失提示）、检测目标冲突，对目标已有数据库与附件目录先生成恢复前保护备份，再清理 WAL/SHM 并原子替换，最后覆盖恢复附件。
- 附件写入先落盘 `.tmp/` 并计算 SHA-256，再原子移动到分桶目录；数据库记录与物理文件的一致性通过「删除队列 + 完整性检查」兜底：删除记录或过程记录时先登记 `attachment_cleanup`，工作空间打开时重试清理失败项；`attachment_check` 可报告缺失与 SHA-256 不一致的附件。
- 错误以稳定错误码（如 `WORKSPACE_NOT_FOUND`、`TASK_NOT_FOUND`、`REMINDER_INVALID_TIME`、`BACKUP_INVALID`、`GROUP_NOT_FOUND`、`ATTACHMENT_NOT_FOUND`）返回前端，不在 UI 暴露底层 Rust 错误。

### 接口

Rust 侧通过 `#[tauri::command]` 暴露 71 个命令，前端统一封装在 `src/services/*.ts`；命令命名与参数结构一一对应。业务逻辑全部位于 Rust `services/` 层，前端不直接操作数据库。

- V1.1 新增：日历查询（`calendar_get_range`）、计划日期设置 / 清除 / 批量安排（`task_set_scheduled_date`、`task_clear_scheduled_date`、`task_schedule_batch`）与外观设置（`settings_get`、`settings_update_appearance`）；事件 `TASK_SCHEDULED` / `TASK_SCHEDULE_CHANGED` / `TASK_SCHEDULE_CLEARED`，`TASK_COMPLETED` 记录 `scheduled_date_at_completion` 与 `due_at_at_completion`。
- V1.2 新增：已终止列表与生命周期（`task_list_terminated`、`task_set_status`）、衍生 / 替代任务（`task_create_derived`、`task_create_superseding`）、全局快捷键设置（`settings_update_global_shortcut`、`global_shortcut_status`、`settings_set_last_workspace`）与快速添加窗口（`quick_add_context`、`quick_add_hide`、`quick_add_close`、`quick_add_open_main`）；事件 `TASK_STATUS_CHANGED` / `TASK_TITLE_CHANGED` / `TASK_DESCRIPTION_CHANGED` / `TASK_RELATION_CREATED` / `TASK_DERIVED_CREATED` / `TASK_SUPERSEDED`。
- V1.2 稳定错误码新增：`SUPERSEDE_EXISTS`（原任务已存在替代任务，需要确认）、`SHORTCUT_UNAVAILABLE`（全局快捷键注册失败，如被占用）。
- V1.3 新增：后续任务（`task_create_following`）、事项（`group_list`、`group_get`、`group_create`、`group_update`、`group_delete`、`group_timeline`）、过程记录附件（`attachment_add`、`attachment_list`、`attachment_delete`、`attachment_preview`、`attachment_open`、`attachment_reveal`、`attachment_check`）与待办偏好设置（`settings_update_task_settings`）；事件 `TASK_CURRENT_ACTION_CHANGED` / `TASK_GROUP_CHANGED` / `TASK_FOLLOW_UP_CREATED` / `GROUP_CREATED` / `GROUP_UPDATED` / `GROUP_DELETED` / `ATTACHMENT_ADDED` / `ATTACHMENT_DELETED`；`quick_add_context` 返回 `requireTaskGroup` 与 `groups`。
- V1.3 稳定错误码新增：`GROUP_NOT_FOUND`（事项不存在）、`ATTACHMENT_NOT_FOUND`（附件不存在）。
- V1.3.1：未新增 Tauri 命令；`CreateRelatedTaskInput` 新增可选 `requestId`（幂等键），关联任务创建时原任务无事项会自动创建未命名事项并归组（原任务有事项则继承）；`TaskGroupSummary` / `QuickAddGroup` 新增 `isUnnamed`；`task_create_derived` / `task_create_superseding` / `task_create_following` 返回的 `TaskDetail` 中新任务的 `groupId` 指向继承或自动创建的事项。

---

## 测试

后端测试位于 `src-tauri/src/tests.rs` 与 `src-tauri/src/database/migration.rs`，覆盖：

- 数据库迁移（幂等、版本保护、FTS5 可用性、外键开启、v2 → v3 升级保留数据并新增计划日期列与部分索引、v3 → 最新 schema 升级保留数据并验证 v4 生命周期状态 / 字段 / `task_relations` 表与外键约束、v5 的 `group_id` 默认空 / `current_action` 默认空、`FOLLOWS` 关系约束与事项 / 附件 / 清理队列表存在性）
- V1.3 事项：事项 CRUD 与事件（`GROUP_CREATED` / `GROUP_UPDATED` / `GROUP_DELETED`）、部分更新保留未修改字段、删除事项释放成员任务并写入 `TASK_GROUP_CHANGED`、事项统计与时间线、无效事项 / 空名称校验
- V1.3 当前行动与所属事项：`update_task` 变更当前行动 / 所属事项时写入 `TASK_CURRENT_ACTION_CHANGED` / `TASK_GROUP_CHANGED`，无变化时不写事件
- V1.3 后续任务：`FOLLOWS` 关系方向与双侧事件、不改变原任务状态、任意状态原任务均可创建、默认继承所属事项与显式指定 / 置空事项
- V1.3 附件：添加 / 列出 / 预览（base64 data URL）/ 删除、物理文件落盘到分桶目录且保留源文件、任务详情与事件包含附件变更、删除过程记录联动清理物理文件并写入 `NOTE_DELETED`、完整性检查报告缺失文件、不存在的源文件被拒绝
- V1.3 备份恢复：备份包含附件目录、校验统计附件数量与缺失、恢复后附件可读且数据库与物理文件一致
- V1.3 待办偏好：`task_settings` 默认值（必须选择事项关闭、展示模式两级）、旧配置缺失字段回退默认、更新持久化并保留外观设置、非法展示模式回退「两级」且不影响其他字段
- V1.3 AgentAccess：只读查询事项列表 / 详情 / 任务 / 时间线、任务附件与当前行动
- V1.3.1 关联任务自动事项：原任务已有事项时三种关系均继承原事项且不新建事项；原任务未归类（及已完成原任务）时 FOLLOWS / DERIVED_FROM / SUPERSEDES 自动创建未命名事项并将原任务与新任务归入，原任务状态符合各自关系规则；事件（事项创建 / 原任务归入 / 新任务创建归入 / 关系建立）与事项时间线完整且共享 `operation_id`；未命名事项命名后 ID / 归属 / 关系不变，已命名事项拒绝空名称与全空白名称；显式指定其他事项 / 不归入时不迁移原任务、不合并事项；失败回滚不留下未命名事项或原任务归属；`requestId` 幂等重放（含 SUPERSEDES）与失败后重试；未命名事项的备份恢复与 AgentAccess 只读读取
- V1.2 生命周期：状态转换规则与拒绝非法转换、状态变更事件与原因、`set_status` 取消未触发提醒并保留已触发历史、已终止任务不进入日历 / 逾期 / 待办列表、搜索按新状态过滤、AgentAccess 按状态列举与查询关系、模板 / 备份恢复保留新状态与关系
- V1.2 衍生 / 替代：衍生任务复制未完成步骤并写入双侧事件、替代任务原子更新原任务为已替代并取消提醒、关系或状态更新失败时整体回滚、已有替代任务时返回 `SUPERSEDE_EXISTS` 并在确认后允许创建
- V1.2 变更历史与快捷添加：`update_task` 记录标题 / 说明结构化事件；应用设置快捷键校验 / 持久化 / 旧版配置兼容 / 损坏回退；快速添加上下文按「默认 → 最近使用 → 首个可用」解析并自动打开数据库
- 待办 CRUD、输入校验、完成/重开、软删除、排序规则、摘要进度、计划日期单任务与批量安排（原子性、幂等、事件）
- 日历查询（计划 / 截止 / 完成分组与同日去重、本地自然日边界与时区、夏令时边界、逾期与过去未完成计划、工作空间隔离、超长范围限制）
- 过程记录、步骤（顺序调整、完成校验）、模板（步骤同步、从模板创建与独立性）
- 搜索（中英文、字段与状态过滤、分页、特殊字符、索引与数据一致性）
- 提醒生命周期、到期认领幂等、事件记录
- 应用设置（`settings.json` 缺失回退默认、跨重启持久化、非法颜色拒绝且不落盘、损坏文件回退默认）
- 工作空间创建/列表/隔离/重启持久化/重命名/设置默认/路径丢失与重定位/损坏数据库保护/Agent 访问开关
- 备份校验与恢复往返、非法备份拒绝、跨工作空间目标拒绝

当前共 75 个后端测试全部通过。

```bash
cd src-tauri
cargo test
```

前端类型检查与生产构建：

```bash
npm run type-check
npm run build
```

---

## 许可

内部项目，未指定开源许可。
