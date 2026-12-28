use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};

use crate::database::connection::backup_connection_to;
use crate::errors::{AppError, AppResult};
use crate::utils::now_ms;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    pub sql: &'static str,
}

/// 全部数据库迁移脚本，按版本号严格递增。
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "initial",
        sql: include_str!("../../migrations/0001_initial.sql"),
    },
    Migration {
        version: 2,
        name: "search",
        sql: include_str!("../../migrations/0002_search.sql"),
    },
    Migration {
        version: 3,
        name: "task_schedule",
        sql: include_str!("../../migrations/0003_task_schedule.sql"),
    },
    Migration {
        version: 4,
        name: "task_lifecycle",
        sql: include_str!("../../migrations/0004_task_lifecycle.sql"),
    },
    Migration {
        version: 5,
        name: "v13_groups_actions_attachments",
        sql: include_str!("../../migrations/0005_v13_groups_actions_attachments.sql"),
    },
    Migration {
        version: 6,
        name: "v131_related_task_groups",
        sql: include_str!("../../migrations/0006_v131_related_task_groups.sql"),
    },
];

pub fn latest_version() -> i64 {
    MIGRATIONS.iter().map(|m| m.version).max().unwrap_or(0)
}

/// 检测当前 SQLite 构建是否支持 FTS5。
pub fn fts5_available(conn: &Connection) -> bool {
    let created = conn.execute_batch("CREATE VIRTUAL TABLE temp.__fts5_probe USING fts5(x)");
    match created {
        Ok(_) => {
            let _ = conn.execute_batch("DROP TABLE temp.__fts5_probe");
            true
        }
        Err(_) => false,
    }
}

fn migration_backup_path(db_path: &Path) -> PathBuf {
    let stamp = chrono::Local::now().format("%Y%m%d%H%M%S");
    let file_name = db_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "workspace.db".to_string());
    db_path.with_file_name(format!("{file_name}.pre-migration-{stamp}.bak"))
}

/// 按版本迁移数据库。
///
/// - 通过 `schema_migrations` 记录已应用版本，禁止无版本判断的重复建表。
/// - 版本高于当前应用支持的数据库会拒绝打开，避免降级破坏数据。
/// - 迁移已有数据库前使用 SQLite Backup API 生成备份。
/// - 每个迁移在独立事务中执行，失败自动回滚。
pub fn migrate(conn: &mut Connection, db_path: Option<&Path>) -> AppResult<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at INTEGER NOT NULL
        );",
    )?;

    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |row| row.get(0),
    )?;

    let latest = latest_version();
    if current > latest {
        return Err(AppError::MigrationFailed(format!(
            "数据库版本 {current} 高于当前应用支持的版本 {latest}，请升级 TaskSpace"
        )));
    }

    let pending: Vec<&Migration> = MIGRATIONS.iter().filter(|m| m.version > current).collect();
    if pending.is_empty() {
        return Ok(());
    }

    if pending.iter().any(|m| m.sql.contains("USING fts5")) && !fts5_available(conn) {
        return Err(AppError::MigrationFailed(
            "当前 SQLite 构建不支持 FTS5 全文搜索，无法完成数据库迁移".into(),
        ));
    }

    // 已有数据的数据库在升级前先备份，避免迁移失败造成数据丢失。
    if current > 0 {
        if let Some(path) = db_path {
            if path.exists() {
                let backup_path = migration_backup_path(path);
                backup_connection_to(conn, &backup_path)?;
            }
        }
    }

    // 关闭外键约束以便需要重建表的迁移（如扩展 tasks 状态约束）可以安全替换父表，
    // 避免 DROP TABLE 触发级联删除。外键在迁移事务之外关闭，结束后恢复并做完整性校验。
    let fk_enabled: i64 = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .unwrap_or(0);
    if fk_enabled != 0 {
        conn.execute_batch("PRAGMA foreign_keys = OFF;")?;
    }

    let migration_result = (|| -> AppResult<()> {
        for migration in pending {
            let tx = conn.transaction()?;
            tx.execute_batch(migration.sql).map_err(|e| {
                AppError::MigrationFailed(format!(
                    "迁移 {} ({}) 执行失败：{}",
                    migration.version, migration.name, e
                ))
            })?;
            tx.execute(
                "INSERT INTO schema_migrations(version, name, applied_at) VALUES (?1, ?2, ?3)",
                params![migration.version, migration.name, now_ms()],
            )?;
            tx.commit()?;
        }

        let mut stmt = conn.prepare("PRAGMA foreign_key_check")?;
        let violations: Vec<String> = stmt
            .query_map([], |row| {
                let table: String = row.get(0)?;
                let rowid: Option<i64> = row.get(1)?;
                let parent: String = row.get(2)?;
                Ok(format!("{table}#{:?} -> {parent}", rowid))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);
        if !violations.is_empty() {
            return Err(AppError::MigrationFailed(format!(
                "迁移后外键完整性校验失败：{}",
                violations.join(", ")
            )));
        }
        Ok(())
    })();

    if fk_enabled != 0 {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    }
    migration_result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::database::connection::open_memory_connection;

    #[test]
    fn migrate_applies_all_versions_once() {
        let mut conn = open_memory_connection().unwrap();
        migrate(&mut conn, None).unwrap();
        let version: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, latest_version());
        // 再次迁移是幂等的
        migrate(&mut conn, None).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, MIGRATIONS.len() as i64);
    }

    #[test]
    fn fts5_is_available_in_current_build() {
        let conn = open_memory_connection().unwrap();
        assert!(fts5_available(&conn), "SQLite 构建必须包含 FTS5");
    }

    #[test]
    fn rejects_newer_schema_version() {
        let mut conn = open_memory_connection().unwrap();
        migrate(&mut conn, None).unwrap();
        conn.execute(
            "INSERT INTO schema_migrations(version, name, applied_at) VALUES (999, 'future', 0)",
            [],
        )
        .unwrap();
        let err = migrate(&mut conn, None).unwrap_err();
        assert!(matches!(err, AppError::MigrationFailed(_)));
    }

    #[test]
    fn foreign_keys_are_enabled() {
        let conn = open_memory_connection().unwrap();
        let fk: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);
    }

    #[test]
    fn upgrade_from_v3_preserves_data_and_adds_lifecycle_model() {
        let mut conn = open_memory_connection().unwrap();
        conn.execute_batch(
            "CREATE TABLE schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at INTEGER NOT NULL
            );",
        )
        .unwrap();
        // 应用 V1.0 / V1.1 的三个迁移
        for migration in &MIGRATIONS[..3] {
            conn.execute_batch(migration.sql).unwrap();
            conn.execute(
                "INSERT INTO schema_migrations(version, name, applied_at) VALUES (?1, ?2, 0)",
                params![migration.version, migration.name],
            )
            .unwrap();
        }
        conn.execute_batch(
            "INSERT INTO tasks (id, title, description, status, priority, created_at, updated_at,
                                due_at, completed_at, completion_note, template_id, deleted_at,
                                scheduled_date)
             VALUES ('todo1', '待办任务', '说明', 0, 1, 100, 100, 500, NULL, '', NULL, NULL, '2026-12-30');
             INSERT INTO tasks (id, title, description, status, priority, created_at, updated_at,
                                due_at, completed_at, completion_note, template_id, deleted_at,
                                scheduled_date)
             VALUES ('done1', '已完成任务', '', 1, 0, 100, 200, NULL, 250, '完成说明', 'tpl1', NULL, NULL);
             INSERT INTO task_notes (id, task_id, content, created_at, updated_at)
             VALUES ('n1', 'todo1', '旧记录', 100, 100);
             INSERT INTO task_steps (id, task_id, title, sort_order, is_completed, completed_at)
             VALUES ('s1', 'todo1', '旧步骤', 0, 0, NULL);
             INSERT INTO task_events (id, task_id, event_type, payload, created_at)
             VALUES ('e1', 'todo1', 'TASK_CREATED', '{}', 100);
             INSERT INTO reminders (id, task_id, remind_at, status, notified_at, created_at, updated_at)
             VALUES ('r1', 'todo1', 900, 0, NULL, 100, 100);",
        )
        .unwrap();

        migrate(&mut conn, None).unwrap();

        // schema 版本与任务数据保留
        let version: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, latest_version());
        let sched: Option<String> = conn
            .query_row("SELECT scheduled_date FROM tasks WHERE id = 'todo1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(sched.as_deref(), Some("2026-12-30"));
        // 子表数据未被表重建级联删除
        for table in ["task_notes", "task_steps", "task_events", "reminders"] {
            let count: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 1, "table {table} preserved");
        }
        // 状态与原因字段
        let (todo_status, todo_reason, todo_changed): (i64, String, Option<i64>) = conn
            .query_row(
                "SELECT status, status_reason, status_changed_at FROM tasks WHERE id = 'todo1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((todo_status, todo_reason.as_str(), todo_changed), (0, "", None));
        let (done_status, done_reason, done_changed): (i64, String, Option<i64>) = conn
            .query_row(
                "SELECT status, status_reason, status_changed_at FROM tasks WHERE id = 'done1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!((done_status, done_reason.as_str(), done_changed), (1, "", Some(250)));

        // 新状态允许写入，约束拒绝非法状态
        conn.execute(
            "INSERT INTO tasks (id, title, status, created_at, updated_at)
             VALUES ('hold1', '搁置', 3, 1, 1)",
            [],
        )
        .unwrap();
        assert!(conn
            .execute(
                "INSERT INTO tasks (id, title, status, created_at, updated_at)
                 VALUES ('bad1', '非法', 5, 1, 1)",
                [],
            )
            .is_err());
        assert!(conn
            .execute(
                "INSERT INTO tasks (id, title, status, completed_at, created_at, updated_at)
                 VALUES ('bad2', '非法完成', 0, 1, 1, 1)",
                [],
            )
            .is_err());

        // task_relations 表与约束
        conn.execute(
            "INSERT INTO task_relations (id, source_task_id, target_task_id, relation_type, note, created_at)
             VALUES ('rel1', 'hold1', 'todo1', 'SUPERSEDES', '', 1)",
            [],
        )
        .unwrap();
        assert!(conn
            .execute(
                "INSERT INTO task_relations (id, source_task_id, target_task_id, relation_type, note, created_at)
                 VALUES ('rel2', 'hold1', 'todo1', 'SUPERSEDES', '', 2)",
                [],
            )
            .is_err());
        assert!(conn
            .execute(
                "INSERT INTO task_relations (id, source_task_id, target_task_id, relation_type, note, created_at)
                 VALUES ('rel3', 'todo1', 'todo1', 'DERIVED_FROM', '', 2)",
                [],
            )
            .is_err());
        assert!(conn
            .execute(
                "INSERT INTO task_relations (id, source_task_id, target_task_id, relation_type, note, created_at)
                 VALUES ('rel4', 'hold1', 'todo1', 'UNKNOWN', '', 2)",
                [],
            )
            .is_err());

        // 外键约束仍然启用
        let fk: i64 = conn
            .query_row("PRAGMA foreign_keys", [], |r| r.get(0))
            .unwrap();
        assert_eq!(fk, 1);
        assert!(conn
            .execute(
                "INSERT INTO task_relations (id, source_task_id, target_task_id, relation_type, note, created_at)
                 VALUES ('rel5', 'hold1', 'missing', 'DERIVED_FROM', '', 2)",
                [],
            )
            .is_err());

        // V1.3（v5）：旧任务保留并新增默认列，任务关系支持 FOLLOWS，新表已创建
        let (group_id, current_action): (Option<String>, String) = conn
            .query_row(
                "SELECT group_id, current_action FROM tasks WHERE id = 'todo1'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert!(group_id.is_none());
        assert_eq!(current_action, "");
        conn.execute(
            "INSERT INTO task_relations (id, source_task_id, target_task_id, relation_type, note, created_at)
             VALUES ('rel_follow', 'hold1', 'todo1', 'FOLLOWS', '', 3)",
            [],
        )
        .unwrap();
        for table in [
            "task_groups",
            "task_group_events",
            "attachments",
            "attachment_cleanup",
            "related_task_requests",
        ] {
            let count: i64 = conn
                .query_row(
                    &format!("SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = '{table}'"),
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "缺少表 {table}");
        }

        // V1.3.1（v6）：事项新增 is_unnamed（历史事项默认视为已命名），幂等请求表存在
        conn.execute(
            "INSERT INTO task_groups (id, name, description, created_at, updated_at)
             VALUES ('g_legacy', '历史事项', '', 1, 1)",
            [],
        )
        .unwrap();
        let is_unnamed: i64 = conn
            .query_row(
                "SELECT is_unnamed FROM task_groups WHERE id = 'g_legacy'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(is_unnamed, 0);
        conn.execute(
            "INSERT INTO related_task_requests (request_key, task_id, created_at)
             VALUES ('k1', 'todo1', 1)",
            [],
        )
        .unwrap();
        // 外键约束：请求指向不存在的任务被拒绝
        assert!(conn
            .execute(
                "INSERT INTO related_task_requests (request_key, task_id, created_at)
                 VALUES ('k2', 'missing', 1)",
                [],
            )
            .is_err());

        // 再次迁移幂等
        migrate(&mut conn, None).unwrap();
    }

    #[test]
    fn upgrade_from_v2_preserves_data_and_adds_schedule_column() {
        let mut conn = open_memory_connection().unwrap();
        conn.execute_batch(
            "CREATE TABLE schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at INTEGER NOT NULL
            );",
        )
        .unwrap();
        // 仅应用 V1.0 的两个迁移
        for migration in &MIGRATIONS[..2] {
            conn.execute_batch(migration.sql).unwrap();
            conn.execute(
                "INSERT INTO schema_migrations(version, name, applied_at) VALUES (?1, ?2, 0)",
                params![migration.version, migration.name],
            )
            .unwrap();
        }
        // 写入 V1.0 数据：任务、说明、步骤、模板、提醒、事件
        conn.execute_batch(
            "INSERT INTO tasks (id, title, description, status, priority, created_at, updated_at,
                                due_at, completed_at, completion_note, template_id, deleted_at)
             VALUES ('t1', '旧任务', '旧说明', 0, 1, 100, 100, 500, NULL, '', 'tpl1', NULL);
             INSERT INTO task_notes (id, task_id, content, created_at, updated_at)
             VALUES ('n1', 't1', '旧记录', 100, 100);
             INSERT INTO task_steps (id, task_id, title, sort_order, is_completed, completed_at)
             VALUES ('s1', 't1', '旧步骤', 0, 0, NULL);
             INSERT INTO templates (id, name, description, created_at, updated_at, deleted_at)
             VALUES ('tpl1', '旧模板', '', 100, 100, NULL);
             INSERT INTO template_steps (id, template_id, title, sort_order)
             VALUES ('ts1', 'tpl1', '模板步骤', 0);
             INSERT INTO reminders (id, task_id, remind_at, status, notified_at, created_at, updated_at)
             VALUES ('r1', 't1', 900, 0, NULL, 100, 100);
             INSERT INTO task_events (id, task_id, event_type, payload, created_at)
             VALUES ('e1', 't1', 'TASK_CREATED', '{}', 100);",
        )
        .unwrap();

        migrate(&mut conn, None).unwrap();

        let version: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, latest_version());
        for table in [
            "tasks",
            "task_notes",
            "task_steps",
            "templates",
            "template_steps",
            "reminders",
            "task_events",
        ] {
            let count: i64 = conn
                .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap();
            assert_eq!(count, 1, "table {table} data preserved");
        }
        // 旧任务计划日期为 NULL
        let scheduled: Option<String> = conn
            .query_row(
                "SELECT scheduled_date FROM tasks WHERE id = 't1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(scheduled.is_none());

        // 新索引存在
        let index_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name = 'idx_tasks_scheduled_date'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(index_count, 1);

        // 重复启动不重复迁移
        migrate(&mut conn, None).unwrap();
        let rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, MIGRATIONS.len() as i64);
    }
}
