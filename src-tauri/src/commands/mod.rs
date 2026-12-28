pub mod app;
pub mod attachment;
pub mod backup;
pub mod calendar;
pub mod group;
pub mod note;
pub mod quick_add;
pub mod reminder;
pub mod search;
pub mod settings;
pub mod step;
pub mod task;
pub mod template;
pub mod workspace;

use crate::errors::{ApiError, AppResult};

/// 在阻塞线程池执行数据库操作，避免同步 SQLite 调用阻塞 Tauri 异步运行时。
pub(crate) async fn run_blocking<T, F>(f: F) -> Result<T, ApiError>
where
    T: Send + 'static,
    F: FnOnce() -> AppResult<T> + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(result) => result.map_err(ApiError::from),
        Err(err) => Err(ApiError::internal(format!("后台任务执行失败：{err}"))),
    }
}
