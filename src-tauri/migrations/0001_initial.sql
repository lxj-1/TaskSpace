-- 0001_initial.sql
-- TaskSpace 初始表结构：工作空间元数据、待办、说明、步骤、模板、提醒、事件。

CREATE TABLE IF NOT EXISTS workspace_meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS tasks (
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

CREATE INDEX IF NOT EXISTS idx_tasks_status_created
ON tasks(status, created_at DESC)
WHERE deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_due
ON tasks(due_at)
WHERE status = 0 AND deleted_at IS NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_completed
ON tasks(completed_at DESC)
WHERE status = 1 AND deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS task_notes (
    id TEXT PRIMARY KEY,

    task_id TEXT NOT NULL,

    content TEXT NOT NULL,

    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,

    FOREIGN KEY(task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_task_notes_task_created
ON task_notes(task_id, created_at);

CREATE TABLE IF NOT EXISTS task_steps (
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

CREATE INDEX IF NOT EXISTS idx_task_steps_task_order
ON task_steps(task_id, sort_order);

CREATE TABLE IF NOT EXISTS templates (
    id TEXT PRIMARY KEY,

    name TEXT NOT NULL,

    description TEXT NOT NULL DEFAULT '',

    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,

    deleted_at INTEGER
);

CREATE INDEX IF NOT EXISTS idx_templates_updated
ON templates(updated_at DESC)
WHERE deleted_at IS NULL;

CREATE TABLE IF NOT EXISTS template_steps (
    id TEXT PRIMARY KEY,

    template_id TEXT NOT NULL,

    title TEXT NOT NULL,

    sort_order INTEGER NOT NULL,

    FOREIGN KEY(template_id)
        REFERENCES templates(id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_template_steps_order
ON template_steps(template_id, sort_order);

CREATE TABLE IF NOT EXISTS reminders (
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

CREATE INDEX IF NOT EXISTS idx_reminders_due
ON reminders(status, remind_at);

CREATE TABLE IF NOT EXISTS task_events (
    id TEXT PRIMARY KEY,

    task_id TEXT NOT NULL,

    event_type TEXT NOT NULL,

    payload TEXT NOT NULL DEFAULT '{}',

    created_at INTEGER NOT NULL,

    FOREIGN KEY(task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_task_events_task_created
ON task_events(task_id, created_at);
