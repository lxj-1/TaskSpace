use std::collections::HashMap;
use std::sync::Arc;

use chrono::{DateTime, Days, Local, NaiveDate, TimeZone, Utc};

use crate::database::repositories::task_repository;
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::calendar::{
    CalendarDaySummary, CalendarRangeQuery, CalendarRangeResult, CalendarTaskItem,
};
use crate::models::task::{TaskSummary, STATUS_COMPLETED, STATUS_PENDING};
use crate::utils::{now_ms, validate_date_str};

/// 单次日历范围查询允许的最大天数（覆盖 6 周月视图及合理范围）。
const MAX_RANGE_DAYS: i64 = 366;

fn parse_date(value: &str) -> AppResult<NaiveDate> {
    let normalized = validate_date_str(value)?;
    NaiveDate::parse_from_str(&normalized, "%Y-%m-%d")
        .map_err(|_| AppError::InvalidInput("日期无效，请使用 YYYY-MM-DD 格式".into()))
}

/// 在指定时区中把自然日转换为 [当日 00:00, 次日 00:00) 的 UTC 毫秒边界。
///
/// 通过时区本地午夜转换计算边界，而非固定加 24 小时，因此夏令时切换日
/// （23 小时 / 25 小时）也能得到正确边界。
pub(crate) fn day_bounds_in_tz<Tz: TimeZone>(tz: &Tz, date: NaiveDate) -> (i64, i64) {
    let next = date.succ_opt().unwrap_or(date);
    (
        local_midnight_in_tz(tz, date),
        local_midnight_in_tz(tz, next),
    )
}

fn local_midnight_in_tz<Tz: TimeZone>(tz: &Tz, date: NaiveDate) -> i64 {
    let naive = date
        .and_hms_opt(0, 0, 0)
        .expect("00:00:00 始终是合法时间");
    tz.from_local_datetime(&naive)
        .earliest()
        .or_else(|| tz.from_local_datetime(&naive).latest())
        .map(|dt| dt.timestamp_millis())
        .unwrap_or_else(|| naive.and_utc().timestamp_millis())
}

/// 本地时区下某自然日的 UTC 毫秒起止边界 `[start, end)`。
pub(crate) fn local_day_bounds(date: NaiveDate) -> (i64, i64) {
    day_bounds_in_tz(&Local, date)
}

/// UTC 毫秒时间戳对应的本地自然日字符串 `YYYY-MM-DD`。
pub(crate) fn local_date_string(ms: i64) -> Option<String> {
    DateTime::<Utc>::from_timestamp_millis(ms)
        .map(|utc| utc.with_timezone(&Local).date_naive().format("%Y-%m-%d").to_string())
}

struct DayBuilder {
    date: String,
    tasks: Vec<CalendarTaskItem>,
    index: HashMap<String, usize>,
}

impl DayBuilder {
    fn new(date: String) -> Self {
        Self {
            date,
            tasks: Vec::new(),
            index: HashMap::new(),
        }
    }
}

fn add_item(
    day: &mut DayBuilder,
    summary: TaskSummary,
    include_scheduled: bool,
    include_due: bool,
    include_completed: bool,
    now: i64,
) {
    let date = day.date.as_str();
    let due_date = summary.due_at.and_then(local_date_string);
    let completed_date = summary.completed_at.and_then(local_date_string);

    let is_scheduled = include_scheduled
        && summary.status == STATUS_PENDING
        && summary.scheduled_date.as_deref() == Some(date);
    let is_due_on_date = include_due
        && summary.status == STATUS_PENDING
        && due_date.as_deref() == Some(date);
    let is_completed_on_date = include_completed
        && summary.status == STATUS_COMPLETED
        && completed_date.as_deref() == Some(date);
    let is_overdue = summary.status == STATUS_PENDING
        && summary.due_at.map(|due| due < now).unwrap_or(false);

    let scheduled_date = summary.scheduled_date.clone();
    let due_at = summary.due_at;
    let completed_at = summary.completed_at;

    if let Some(&idx) = day.index.get(&summary.id) {
        // 同一任务在同一天既有计划又有截止（或实际完成）时合并为同一条目。
        let item = &mut day.tasks[idx];
        item.is_scheduled |= is_scheduled;
        item.is_due_on_date |= is_due_on_date;
        item.is_completed_on_date |= is_completed_on_date;
        item.is_overdue = is_overdue;
        item.scheduled_date = scheduled_date;
        item.due_at = due_at;
        item.completed_at = completed_at;
    } else {
        day.index.insert(summary.id.clone(), day.tasks.len());
        day.tasks.push(CalendarTaskItem {
            task: summary,
            scheduled_date,
            due_at,
            completed_at,
            is_scheduled,
            is_due_on_date,
            is_overdue,
            is_completed_on_date,
        });
    }
}

fn standalone_item(summary: TaskSummary, now: i64) -> CalendarTaskItem {
    let scheduled_date = summary.scheduled_date.clone();
    let due_at = summary.due_at;
    let completed_at = summary.completed_at;
    let is_overdue = summary.status == STATUS_PENDING
        && due_at.map(|due| due < now).unwrap_or(false);
    CalendarTaskItem {
        task: summary,
        scheduled_date,
        due_at,
        completed_at,
        is_scheduled: false,
        is_due_on_date: false,
        is_overdue,
        is_completed_on_date: false,
    }
}

fn sort_day_tasks(tasks: &mut [CalendarTaskItem]) {
    tasks.sort_by(|a, b| {
        let a_done = a.task.status == STATUS_COMPLETED;
        let b_done = b.task.status == STATUS_COMPLETED;
        a_done
            .cmp(&b_done)
            .then_with(|| {
                if a_done {
                    b.task.completed_at.cmp(&a.task.completed_at)
                } else {
                    b.task.priority.cmp(&a.task.priority)
                }
            })
            .then_with(|| match (a.task.due_at, b.task.due_at) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => std::cmp::Ordering::Equal,
            })
            .then_with(|| b.task.created_at.cmp(&a.task.created_at))
    });
}

pub struct CalendarService {
    db: Arc<WorkspaceDb>,
}

impl CalendarService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    /// 查询指定自然日范围内的日历摘要。
    ///
    /// - 计划任务按 `scheduled_date` 归属自然日。
    /// - 截止任务按 `due_at` 转换到本地时区后的自然日归属。
    /// - 已完成任务按 `completed_at` 本地自然日归属，且不再进入未完成计划/截止。
    /// - 同一任务同一天只返回一个条目，用 `is_scheduled` / `is_due_on_date` 表达属性。
    pub fn get_range(&self, query: CalendarRangeQuery) -> AppResult<CalendarRangeResult> {
        let start = parse_date(&query.start_date)?;
        let end = parse_date(&query.end_date)?;
        if end < start {
            return Err(AppError::InvalidInput(
                "结束日期不能早于开始日期".into(),
            ));
        }
        let day_count = (end - start).num_days() + 1;
        if day_count > MAX_RANGE_DAYS {
            return Err(AppError::InvalidInput(format!(
                "日期范围不能超过 {MAX_RANGE_DAYS} 天"
            )));
        }
        let start_str = start.format("%Y-%m-%d").to_string();
        let end_str = end.format("%Y-%m-%d").to_string();
        let start_ms = local_day_bounds(start).0;
        let end_next = end.succ_opt().ok_or_else(|| {
            AppError::InvalidInput("日期超出支持范围".into())
        })?;
        let end_ms = local_day_bounds(end_next).0;
        let now = now_ms();

        self.db.with_conn(|conn| {
            let mut builders: Vec<DayBuilder> = Vec::with_capacity(day_count as usize);
            let mut by_date: HashMap<String, usize> = HashMap::new();
            for offset in 0..day_count {
                let date = start + Days::new(offset as u64);
                let key = date.format("%Y-%m-%d").to_string();
                by_date.insert(key.clone(), builders.len());
                builders.push(DayBuilder::new(key));
            }

            if query.include_scheduled {
                let rows = task_repository::list_pending_scheduled_between(
                    conn, &start_str, &end_str,
                )?;
                for summary in rows {
                    if let Some(date) = summary.scheduled_date.clone() {
                        if let Some(&idx) = by_date.get(&date) {
                            add_item(
                                &mut builders[idx],
                                summary,
                                query.include_scheduled,
                                query.include_due,
                                query.include_completed,
                                now,
                            );
                        }
                    }
                }
            }

            if query.include_due {
                let rows = task_repository::list_pending_due_between(conn, start_ms, end_ms)?;
                for summary in rows {
                    if let Some(date) = summary.due_at.and_then(local_date_string) {
                        if let Some(&idx) = by_date.get(&date) {
                            add_item(
                                &mut builders[idx],
                                summary,
                                query.include_scheduled,
                                query.include_due,
                                query.include_completed,
                                now,
                            );
                        }
                    }
                }
            }

            if query.include_completed {
                let rows = task_repository::list_completed_between(conn, start_ms, end_ms)?;
                for summary in rows {
                    if let Some(date) = summary.completed_at.and_then(local_date_string) {
                        if let Some(&idx) = by_date.get(&date) {
                            add_item(
                                &mut builders[idx],
                                summary,
                                query.include_scheduled,
                                query.include_due,
                                query.include_completed,
                                now,
                            );
                        }
                    }
                }
            }

            let mut days = Vec::with_capacity(builders.len());
            for mut builder in builders {
                sort_day_tasks(&mut builder.tasks);
                let completed_count = builder
                    .tasks
                    .iter()
                    .filter(|item| item.is_completed_on_date)
                    .count() as u32;
                let scheduled_count = builder
                    .tasks
                    .iter()
                    .filter(|item| item.is_scheduled)
                    .count() as u32;
                let due_count = builder
                    .tasks
                    .iter()
                    .filter(|item| item.is_due_on_date)
                    .count() as u32;
                let overdue_count = builder
                    .tasks
                    .iter()
                    .filter(|item| item.is_overdue)
                    .count() as u32;
                days.push(CalendarDaySummary {
                    date: builder.date,
                    completed_count,
                    scheduled_count,
                    due_count,
                    overdue_count,
                    tasks: builder.tasks,
                });
            }

            let overdue_tasks = if query.include_due {
                task_repository::list_overdue(conn, now)?
                    .into_iter()
                    .map(|summary| standalone_item(summary, now))
                    .collect()
            } else {
                Vec::new()
            };

            let past_unfinished = if query.include_scheduled {
                task_repository::list_pending_scheduled_before(conn, &start_str)?
                    .into_iter()
                    .map(|summary| standalone_item(summary, now))
                    .collect()
            } else {
                Vec::new()
            };

            Ok(CalendarRangeResult {
                days,
                overdue_tasks,
                past_unfinished,
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    #[test]
    fn day_bounds_use_timezone_midnight_not_fixed_24h() {
        // UTC+8 的 2026-03-15 00:00 对应 UTC 2026-03-14 16:00
        let tz = FixedOffset::east_opt(8 * 3600).unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
        let (start, end) = day_bounds_in_tz(&tz, date);
        // UTC+8 的 2026-03-15 00:00 对应 UTC 2026-03-14 16:00
        let start_utc = DateTime::<Utc>::from_timestamp_millis(start).unwrap();
        assert_eq!(
            start_utc.naive_utc(),
            chrono::NaiveDate::from_ymd_opt(2026, 3, 14)
                .unwrap()
                .and_hms_opt(16, 0, 0)
                .unwrap()
        );
        // 用日期计算校验起止点分别落在本地 00:00
        let start_local = DateTime::<Utc>::from_timestamp_millis(start)
            .unwrap()
            .with_timezone(&tz);
        let end_local = DateTime::<Utc>::from_timestamp_millis(end)
            .unwrap()
            .with_timezone(&tz);
        assert_eq!(start_local.date_naive(), date);
        assert_eq!(start_local.time(), chrono::NaiveTime::from_hms_opt(0, 0, 0).unwrap());
        assert_eq!(end_local.date_naive(), date.succ_opt().unwrap());
        assert_eq!(end - start, 86_400_000);

        // UTC-5：本地午夜同样按目标时区换算
        let tz_west = FixedOffset::west_opt(5 * 3600).unwrap();
        let (w_start, w_end) = day_bounds_in_tz(&tz_west, date);
        let w_midnight = DateTime::<Utc>::from_timestamp_millis(w_start)
            .unwrap()
            .with_timezone(&tz_west);
        assert_eq!(w_midnight.date_naive(), date);
        assert_eq!(
            w_midnight.time(),
            chrono::NaiveTime::from_hms_opt(0, 0, 0).unwrap()
        );
        assert_eq!(w_end - w_start, 86_400_000);
    }

    #[test]
    fn day_bounds_in_shanghai_are_correct() {
        let tz = FixedOffset::east_opt(8 * 3600).unwrap();
        let date = NaiveDate::from_ymd_opt(2026, 12, 25).unwrap();
        let (start, _) = day_bounds_in_tz(&tz, date);
        // 2026-12-25 00:00 +08:00 = 2026-12-24 16:00 UTC
        let utc = DateTime::<Utc>::from_timestamp_millis(start).unwrap();
        assert_eq!(
            utc.naive_utc(),
            chrono::NaiveDate::from_ymd_opt(2026, 12, 24)
                .unwrap()
                .and_hms_opt(16, 0, 0)
                .unwrap()
        );
    }
}
