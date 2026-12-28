-- 0005_v13_groups_actions_attachments.sql
-- V1.3：事项管理（task_groups）、任务关系扩展（FOLLOWS）、当前行动（current_action）、
--       过程记录附件（attachments）与附件待清理队列。
-- 历史数据：已有任务 group_id = NULL、current_action = ''；不自动创建事项，不转换旧关系。

-- 1. 事项（软删除保留历史与事件）
CREATE TABLE IF NOT EXISTS task_groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_task_groups_active
ON task_groups(updated_at DESC)
WHERE deleted_at IS NULL;

-- 2. 事项级事件（创建 / 编辑 / 删除），供事项时间线合并展示
CREATE TABLE IF NOT EXISTS task_group_events (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    payload TEXT NOT NULL DEFAULT '{}',
    created_at INTEGER NOT NULL,

    FOREIGN KEY(group_id)
        REFERENCES task_groups(id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_task_group_events_group_created
ON task_group_events(group_id, created_at);

-- 3. 任务关系扩展 FOLLOWS（后续任务）：重建表以更新 relation_type 的 CHECK 约束。
--    方向约定不变：source_task_id = 新任务，target_task_id = 原任务。
CREATE TABLE task_relations_v13 (
    id TEXT PRIMARY KEY,

    source_task_id TEXT NOT NULL,
    target_task_id TEXT NOT NULL,

    relation_type TEXT NOT NULL
        CHECK(relation_type IN ('DERIVED_FROM', 'SUPERSEDES', 'FOLLOWS')),

    note TEXT NOT NULL DEFAULT '',

    created_at INTEGER NOT NULL,

    UNIQUE(source_task_id, target_task_id, relation_type),

    CHECK(source_task_id <> target_task_id),

    FOREIGN KEY(source_task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE,

    FOREIGN KEY(target_task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE
);

INSERT INTO task_relations_v13 (
    id, source_task_id, target_task_id, relation_type, note, created_at
)
SELECT id, source_task_id, target_task_id, relation_type, note, created_at
FROM task_relations;

DROP TABLE task_relations;
ALTER TABLE task_relations_v13 RENAME TO task_relations;

CREATE INDEX IF NOT EXISTS idx_task_relations_source
ON task_relations(source_task_id);

CREATE INDEX IF NOT EXISTS idx_task_relations_target
ON task_relations(target_task_id);

-- 4. 任务表扩展：所属事项与当前行动
ALTER TABLE tasks ADD COLUMN group_id TEXT NULL;
ALTER TABLE tasks ADD COLUMN current_action TEXT NOT NULL DEFAULT '';

CREATE INDEX IF NOT EXISTS idx_tasks_group
ON tasks(group_id)
WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_group_status_created
ON tasks(group_id, status, created_at DESC)
WHERE deleted_at IS NULL;

-- 5. 过程记录附件元数据（物理文件保存在工作空间 attachments/ 目录，不存 BLOB）
CREATE TABLE IF NOT EXISTS attachments (
    id TEXT PRIMARY KEY,

    note_id TEXT NOT NULL,

    original_name TEXT NOT NULL,
    stored_name TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    mime_type TEXT NOT NULL DEFAULT 'application/octet-stream',
    file_size INTEGER NOT NULL DEFAULT 0,
    sha256 TEXT NOT NULL DEFAULT '',

    created_at INTEGER NOT NULL,

    FOREIGN KEY(note_id)
        REFERENCES task_notes(id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_attachments_note
ON attachments(note_id, created_at);

-- 6. 待清理物理文件队列：删除元数据后若物理文件删除失败或进程中断，可稍后重试清理
CREATE TABLE IF NOT EXISTS attachment_cleanup (
    id TEXT PRIMARY KEY,
    relative_path TEXT NOT NULL,
    created_at INTEGER NOT NULL
);
