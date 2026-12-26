-- 0003_task_schedule.sql
-- V1.1 任务计划完成日期（自然日 YYYY-MM-DD，可空）。
-- 不回填历史任务：旧任务 scheduled_date 保持 NULL，不根据 created_at / due_at 猜测。

ALTER TABLE tasks ADD COLUMN scheduled_date TEXT NULL;

CREATE INDEX IF NOT EXISTS idx_tasks_scheduled_date
ON tasks(scheduled_date)
WHERE status = 0 AND deleted_at IS NULL;
