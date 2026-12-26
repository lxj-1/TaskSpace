-- 0004_task_lifecycle.sql
-- V1.2 任务生命周期与衍生/替代关系。
-- 1. 重建 tasks 表以扩展 status 允许值（0 待办 / 1 已完成 / 2 已取消 / 3 已搁置 / 4 已被替代），
--    并新增 status_reason（当前非活动状态原因）与 status_changed_at（进入当前状态的时间）。
-- 2. 新增 task_relations 表保存 DERIVED_FROM（衍生自）与 SUPERSEDES（替代）关系。
-- 历史数据：原有 TODO / COMPLETED 状态不变；不推测、不伪造历史原因或状态时间
-- （已完成任务仅以现有 completed_at 作为进入已完成状态的时间）。

CREATE TABLE tasks_v12 (
    id TEXT PRIMARY KEY,

    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',

    status INTEGER NOT NULL DEFAULT 0
        CHECK(status IN (0, 1, 2, 3, 4)),

    status_reason TEXT NOT NULL DEFAULT '',
    status_changed_at INTEGER,

    priority INTEGER NOT NULL DEFAULT 0
        CHECK(priority IN (0, 1)),

    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,

    due_at INTEGER,
    completed_at INTEGER,

    completion_note TEXT NOT NULL DEFAULT '',

    template_id TEXT,

    deleted_at INTEGER,

    scheduled_date TEXT NULL,

    CHECK (
        (status = 0 AND completed_at IS NULL)
        OR
        (status = 1 AND completed_at IS NOT NULL)
        OR
        (status IN (2, 3, 4) AND completed_at IS NULL)
    )
);

INSERT INTO tasks_v12 (
    id, title, description, status, status_reason, status_changed_at,
    priority, created_at, updated_at, due_at, completed_at, completion_note,
    template_id, deleted_at, scheduled_date
)
SELECT
    id, title, description, status,
    '',
    CASE WHEN status = 1 THEN completed_at ELSE NULL END,
    priority, created_at, updated_at, due_at, completed_at, completion_note,
    template_id, deleted_at, scheduled_date
FROM tasks;

DROP TABLE tasks;
ALTER TABLE tasks_v12 RENAME TO tasks;

CREATE INDEX IF NOT EXISTS idx_tasks_status_created
ON tasks(status, created_at DESC)
WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_due
ON tasks(due_at)
WHERE status = 0 AND deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_completed
ON tasks(completed_at DESC)
WHERE status = 1 AND deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_scheduled_date
ON tasks(scheduled_date)
WHERE status = 0 AND deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_status_changed
ON tasks(status, status_changed_at DESC)
WHERE deleted_at IS NULL;

-- 任务关系：source_task_id = 新任务，target_task_id = 原任务。
-- 例如 新任务 A --SUPERSEDES--> 旧任务 B 表示 A 替代 B。
CREATE TABLE IF NOT EXISTS task_relations (
    id TEXT PRIMARY KEY,

    source_task_id TEXT NOT NULL,
    target_task_id TEXT NOT NULL,

    relation_type TEXT NOT NULL
        CHECK(relation_type IN ('DERIVED_FROM', 'SUPERSEDES')),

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

CREATE INDEX IF NOT EXISTS idx_task_relations_source
ON task_relations(source_task_id);

CREATE INDEX IF NOT EXISTS idx_task_relations_target
ON task_relations(target_task_id);
