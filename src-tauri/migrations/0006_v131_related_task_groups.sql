-- 0006_v131_related_task_groups.sql
-- V1.3.1：关联任务创建时自动创建未命名事项（task_groups.is_unnamed），
--         以及关联任务创建请求幂等表（related_task_requests）。
-- 历史数据：已有事项 is_unnamed = 0（视为已命名）；历史未归类任务保持 group_id = NULL；
--           历史任务关系不变；不自动为历史任务创建事项。

-- 1. 事项增加“未命名”显式状态；未命名事项 name = '' 且 is_unnamed = 1
ALTER TABLE task_groups ADD COLUMN is_unnamed INTEGER NOT NULL DEFAULT 0;

-- 2. 关联任务创建请求幂等记录：同一请求键重复提交时返回已创建的任务，避免重复事项 / 任务 / 关系
CREATE TABLE IF NOT EXISTS related_task_requests (
    request_key TEXT PRIMARY KEY,
    task_id TEXT NOT NULL,
    created_at INTEGER NOT NULL,

    FOREIGN KEY(task_id)
        REFERENCES tasks(id)
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_related_task_requests_created
ON related_task_requests(created_at);
