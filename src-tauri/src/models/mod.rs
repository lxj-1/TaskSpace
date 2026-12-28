pub mod attachment;
pub mod calendar;
pub mod group;
pub mod note;
pub mod reminder;
pub mod step;
pub mod task;
pub mod template;
pub mod workspace;

use serde::{Deserialize, Deserializer};

/// 区分「字段未提供」与「字段显式清空」：
/// - JSON 中缺少该字段 → `None`
/// - JSON 中值为 `null` → `Some(None)`
/// - JSON 中值为具体值 → `Some(Some(value))`
pub fn deserialize_double_option<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(Some(Option::<T>::deserialize(deserializer)?))
}
