use std::time::{SystemTime, UNIX_EPOCH};

/// 当前 UTC Unix 毫秒时间戳。所有持久化时间统一使用该格式。
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// 校验非空文本并去除首尾空白，可选最大长度。
pub fn require_text(value: &str, field: &str, max_len: usize) -> crate::errors::AppResult<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(crate::errors::AppError::InvalidInput(format!(
            "{field}不能为空"
        )));
    }
    if trimmed.chars().count() > max_len {
        return Err(crate::errors::AppError::InvalidInput(format!(
            "{field}不能超过 {max_len} 个字符"
        )));
    }
    Ok(trimmed.to_string())
}

/// 校验计划日期为严格的 `YYYY-MM-DD` 自然日字符串。
///
/// 拒绝不存在的日期（如 2026-02-30）与非零填充格式（如 2026-1-5）。
pub fn validate_date_str(value: &str) -> crate::errors::AppResult<String> {
    use crate::errors::AppError;
    let trimmed = value.trim();
    if trimmed.len() != 10 {
        return Err(AppError::InvalidInput(
            "日期格式必须为 YYYY-MM-DD".into(),
        ));
    }
    let date = chrono::NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map_err(|_| AppError::InvalidInput("日期无效，请使用 YYYY-MM-DD 格式".into()))?;
    if date.format("%Y-%m-%d").to_string() != trimmed {
        return Err(AppError::InvalidInput(
            "日期格式必须为 YYYY-MM-DD".into(),
        ));
    }
    Ok(trimmed.to_string())
}

/// 标准 Base64 编码（RFC 4648，带填充），用于将图片附件转为 data URL 预览。
pub fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut chunks = data.chunks_exact(3);
    for chunk in &mut chunks {
        let n = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | chunk[2] as u32;
        out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
        out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
        out.push(TABLE[(n & 0x3F) as usize] as char);
    }
    let rem = chunks.remainder();
    match rem.len() {
        1 => {
            let n = (rem[0] as u32) << 16;
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let n = ((rem[0] as u32) << 16) | ((rem[1] as u32) << 8);
            out.push(TABLE[((n >> 18) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 12) & 0x3F) as usize] as char);
            out.push(TABLE[((n >> 6) & 0x3F) as usize] as char);
            out.push('=');
        }
        _ => {}
    }
    out
}

/// 校验可为空的文本（说明等），超过最大长度时报错。
pub fn optional_text(
    value: &str,
    field: &str,
    max_len: usize,
) -> crate::errors::AppResult<String> {
    if value.chars().count() > max_len {
        return Err(crate::errors::AppError::InvalidInput(format!(
            "{field}不能超过 {max_len} 个字符"
        )));
    }
    Ok(value.to_string())
}
