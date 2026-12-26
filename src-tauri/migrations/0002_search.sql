-- 0002_search.sql
-- 待办全文搜索索引（SQLite FTS5，unicode61 分词器）。
-- 索引由 SearchService 在业务事务内统一维护，不使用触发器。

CREATE VIRTUAL TABLE IF NOT EXISTS task_fts USING fts5(
    task_id UNINDEXED,
    title,
    description,
    notes,
    completion_note,
    steps,
    tokenize = 'unicode61'
);
