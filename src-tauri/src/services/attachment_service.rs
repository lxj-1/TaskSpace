use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use rusqlite::Connection;
use serde_json::json;

use sha2::{Digest, Sha256};

use crate::database::repositories::{attachment_repository, event_repository, note_repository};
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};
use crate::models::attachment::{
    Attachment, AttachmentCheckResult, AttachmentPreview,
};
use crate::services::task_service::find_active_task;
use crate::utils::{base64_encode, new_id, now_ms};

/// 单个附件文件大小上限（100 MB）。
pub const MAX_ATTACHMENT_SIZE: u64 = 100 * 1024 * 1024;
/// 单次最多添加的附件数量。
pub const MAX_ATTACHMENTS_PER_REQUEST: usize = 50;
/// 图片预览数据 URL 的大小上限（15 MB，避免 base64 过大拖慢界面）。
pub const MAX_PREVIEW_SIZE: u64 = 15 * 1024 * 1024;
/// 工作空间内附件根目录名。
pub const ATTACHMENTS_DIR: &str = "attachments";
const TEMP_DIR: &str = ".tmp";

/// 工作空间根目录（数据库文件所在目录）。
/// 内存数据库（测试用 `WorkspaceDb::from_connection`）没有目录，返回 `None`。
pub fn workspace_dir_of(db: &WorkspaceDb) -> Option<PathBuf> {
    db.path().and_then(|p| p.parent().map(|d| d.to_path_buf()))
}

pub fn attachments_root(workspace_dir: &Path) -> PathBuf {
    workspace_dir.join(ATTACHMENTS_DIR)
}

/// 把工作空间内的相对路径解析为绝对路径，并严格限制在 `attachments/` 目录下。
/// 拒绝绝对路径、`..`、反斜杠与符号链接穿越。
pub fn resolve_attachment_path(workspace_dir: &Path, relative_path: &str) -> AppResult<PathBuf> {
    let rel = Path::new(relative_path);
    if relative_path.is_empty()
        || relative_path.contains('\\')
        || relative_path.contains(':')
        || !relative_path.starts_with(&format!("{ATTACHMENTS_DIR}/"))
    {
        return Err(AppError::InvalidInput("附件路径无效".into()));
    }
    for comp in rel.components() {
        match comp {
            Component::Normal(_) => {}
            _ => return Err(AppError::InvalidInput("附件路径无效".into())),
        }
    }
    let root = attachments_root(workspace_dir);
    let full = workspace_dir.join(rel);
    if root.exists() && full.exists() {
        let canon_root = root.canonicalize()?;
        let canon_full = full.canonicalize()?;
        if !canon_full.starts_with(&canon_root) {
            return Err(AppError::InvalidInput("附件路径超出工作空间范围".into()));
        }
    }
    Ok(full)
}

fn sha256_file(path: &Path) -> std::io::Result<(String, u64)> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
        total += read as u64;
    }
    Ok((hex::encode(hasher.finalize()), total))
}

/// 根据扩展名推断 MIME 类型；未知类型按普通二进制文件处理。
pub fn mime_type_for(file_name: &str) -> &'static str {
    let ext = Path::new(file_name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "xml" => "application/xml",
        "json" => "application/json",
        "doc" => "application/msword",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xls" => "application/vnd.ms-excel",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "ppt" => "application/vnd.ms-powerpoint",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "c" | "h" => "text/x-c",
        "cpp" | "hpp" | "cc" => "text/x-c++",
        "py" => "text/x-python",
        "js" | "mjs" => "text/javascript",
        "ts" => "text/x-typescript",
        "rs" => "text/x-rust",
        "toml" => "text/x-toml",
        "yaml" | "yml" => "text/yaml",
        _ => "application/octet-stream",
    }
}

pub fn is_image_mime(mime: &str) -> bool {
    mime.starts_with("image/")
}

fn sanitize_extension(original_name: &str) -> String {
    let raw = Path::new(original_name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    if raw.is_empty() || raw.len() > 12 {
        return String::new();
    }
    if raw.chars().all(|c| c.is_ascii_alphanumeric()) {
        raw
    } else {
        String::new()
    }
}

/// 原始文件名只保留最后一段，去掉路径分隔符与控制字符，用于展示。
fn normalize_original_name(path: &Path) -> String {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() { '_' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "file".to_string()
    } else {
        trimmed.chars().take(255).collect()
    }
}

/// 处理待清理队列：删除物理文件成功后移除队列记录，失败则保留等待下次重试。
/// 不读取/写入任何业务表，可安全在打开工作空间时调用。
pub fn process_pending_cleanup(conn: &Connection, workspace_dir: &Path) -> AppResult<()> {
    let rows = match attachment_repository::list_cleanup(conn) {
        Ok(rows) => rows,
        Err(_) => return Ok(()),
    };
    for (id, relative_path) in rows {
        let path = match resolve_attachment_path(workspace_dir, &relative_path) {
            Ok(path) => path,
            Err(_) => {
                // 非法路径记录直接移除，避免无限重试
                let _ = attachment_repository::remove_cleanup(conn, &id);
                continue;
            }
        };
        let removed = match fs::remove_file(&path) {
            Ok(_) => true,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => true,
            Err(_) => false,
        };
        if removed {
            let _ = attachment_repository::remove_cleanup(conn, &id);
            // 顺带清理空的上级分桶目录（忽略失败）
            if let Some(parent) = path.parent() {
                if parent != attachments_root(workspace_dir) {
                    let _ = fs::remove_dir(parent);
                }
            }
        }
    }
    Ok(())
}

struct PreparedFile {
    id: String,
    original_name: String,
    stored_name: String,
    relative_path: String,
    mime_type: String,
    file_size: i64,
    sha256: String,
    temp_path: PathBuf,
}

pub struct AttachmentService {
    db: Arc<WorkspaceDb>,
}

impl AttachmentService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    fn require_workspace_dir(&self) -> AppResult<PathBuf> {
        workspace_dir_of(&self.db)
            .ok_or_else(|| AppError::Internal("当前工作空间没有可用的附件存储目录".into()))
    }

    /// 为过程记录添加一个或多个附件（原子批处理）：
    /// 1. 校验记录与任务归属、文件是否存在与大小限制；
    /// 2. 复制到临时文件并计算 SHA-256 与大小；
    /// 3. 事务内移动到正式目录、写入元数据与事件；
    /// 4. 任一步失败清理临时文件和已移动文件，不在数据库留下记录。
    pub fn add_attachments(
        &self,
        note_id: &str,
        source_paths: Vec<String>,
    ) -> AppResult<Vec<Attachment>> {
        if source_paths.is_empty() {
            return Err(AppError::InvalidInput("请选择要添加的文件".into()));
        }
        if source_paths.len() > MAX_ATTACHMENTS_PER_REQUEST {
            return Err(AppError::InvalidInput(format!(
                "单次最多添加 {MAX_ATTACHMENTS_PER_REQUEST} 个附件"
            )));
        }
        let workspace_dir = self.require_workspace_dir()?;
        // 先处理可能遗留的待清理文件（尽力而为，不影响本次操作）。
        let _ = self
            .db
            .with_conn(|conn| process_pending_cleanup(conn, &workspace_dir));

        // 校验记录与任务存在（只读检查，随后在事务中再次校验）。
        self.db.with_conn(|conn| {
            let note = note_repository::find_by_id(conn, note_id)?.ok_or(AppError::NoteNotFound)?;
            find_active_task(conn, &note.task_id)?;
            Ok(())
        })?;

        let temp_dir = attachments_root(&workspace_dir).join(TEMP_DIR);
        fs::create_dir_all(&temp_dir)?;

        let mut prepared: Vec<PreparedFile> = Vec::with_capacity(source_paths.len());
        let prepare_result = (|| -> AppResult<()> {
            for raw in &source_paths {
                let source = PathBuf::from(raw);
                let meta = fs::metadata(&source).map_err(|_| {
                    AppError::InvalidInput(format!("文件不存在或无法读取：{}", raw))
                })?;
                if !meta.is_file() {
                    return Err(AppError::InvalidInput(format!(
                        "只能添加普通文件：{}",
                        raw
                    )));
                }
                if meta.len() > MAX_ATTACHMENT_SIZE {
                    return Err(AppError::InvalidInput(format!(
                        "文件超过 {} MB 上限：{}",
                        MAX_ATTACHMENT_SIZE / 1024 / 1024,
                        normalize_original_name(&source)
                    )));
                }
                let temp_path = temp_dir.join(format!("{}.part", new_id()));
                let (sha256, copied_size) = copy_with_hash(&source, &temp_path)?;
                if copied_size != meta.len() {
                    let _ = fs::remove_file(&temp_path);
                    return Err(AppError::InvalidInput(format!(
                        "文件复制不完整，可能已被其他程序修改：{}",
                        normalize_original_name(&source)
                    )));
                }
                let id = new_id();
                let ext = sanitize_extension(&source.to_string_lossy());
                let stored_name = if ext.is_empty() {
                    id.clone()
                } else {
                    format!("{id}.{ext}")
                };
                let prefix: String = id.chars().take(2).collect();
                let relative_path = format!("{ATTACHMENTS_DIR}/{prefix}/{stored_name}");
                prepared.push(PreparedFile {
                    original_name: normalize_original_name(&source),
                    mime_type: mime_type_for(&stored_name).to_string(),
                    file_size: copied_size as i64,
                    sha256,
                    id,
                    stored_name,
                    relative_path,
                    temp_path,
                });
            }
            Ok(())
        })();

        if let Err(err) = prepare_result {
            for p in &prepared {
                let _ = fs::remove_file(&p.temp_path);
            }
            return Err(err);
        }

        // 事务内移动文件并写入元数据；若失败，回滚并清理已移动的正式文件。
        let tx_result = self.db.with_tx(|tx| {
            let note = note_repository::find_by_id(tx, note_id)?.ok_or(AppError::NoteNotFound)?;
            let task = find_active_task(tx, &note.task_id)?;
            let now = now_ms();
            let mut inserted: Vec<Attachment> = Vec::with_capacity(prepared.len());
            for p in &prepared {
                let final_path = workspace_dir.join(&p.relative_path);
                if let Some(parent) = final_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::rename(&p.temp_path, &final_path)?;
                let attachment = Attachment {
                    id: p.id.clone(),
                    note_id: note_id.to_string(),
                    original_name: p.original_name.clone(),
                    stored_name: p.stored_name.clone(),
                    relative_path: p.relative_path.clone(),
                    mime_type: p.mime_type.clone(),
                    file_size: p.file_size,
                    sha256: p.sha256.clone(),
                    created_at: now,
                    file_exists: true,
                };
                attachment_repository::insert(tx, &attachment)?;
                event_repository::insert(
                    tx,
                    &task.id,
                    "ATTACHMENT_ADDED",
                    &json!({
                        "attachment_id": attachment.id,
                        "note_id": attachment.note_id,
                        "original_name": attachment.original_name,
                        "mime_type": attachment.mime_type,
                        "file_size": attachment.file_size,
                    }),
                    now,
                )?;
                inserted.push(attachment);
            }
            Ok(inserted)
        });

        match tx_result {
            Ok(list) => Ok(list),
            Err(err) => {
                // 清理临时文件与已经移动到正式目录的文件，避免产生孤儿文件。
                for p in &prepared {
                    let _ = fs::remove_file(&p.temp_path);
                    let final_path = workspace_dir.join(&p.relative_path);
                    if final_path.exists() {
                        let _ = fs::remove_file(&final_path);
                    }
                }
                Err(err)
            }
        }
    }

    /// 删除附件：事务内删除元数据、写入待清理队列与事件，提交后删除物理文件。
    /// 物理文件删除失败时保留队列记录，下次打开工作空间或附件操作时重试。
    pub fn delete_attachment(&self, id: &str) -> AppResult<()> {
        let workspace_dir = self.require_workspace_dir()?;
        self.db.with_tx(|tx| {
            let attachment =
                attachment_repository::find_by_id(tx, id)?.ok_or(AppError::AttachmentNotFound)?;
            let note = note_repository::find_by_id(tx, &attachment.note_id)?
                .ok_or(AppError::NoteNotFound)?;
            let now = now_ms();
            attachment_repository::delete(tx, id)?;
            attachment_repository::enqueue_cleanup(tx, &attachment.relative_path, now)?;
            event_repository::insert(
                tx,
                &note.task_id,
                "ATTACHMENT_DELETED",
                &json!({
                    "attachment_id": attachment.id,
                    "note_id": attachment.note_id,
                    "original_name": attachment.original_name,
                    "mime_type": attachment.mime_type,
                    "file_size": attachment.file_size,
                }),
                now,
            )?;
            Ok(())
        })?;
        let _ = self
            .db
            .with_conn(|conn| process_pending_cleanup(conn, &workspace_dir));
        Ok(())
    }

    pub fn list_by_note(&self, note_id: &str) -> AppResult<Vec<Attachment>> {
        let workspace_dir = workspace_dir_of(&self.db);
        self.db.with_conn(|conn| {
            note_repository::find_by_id(conn, note_id)?.ok_or(AppError::NoteNotFound)?;
            let mut list = attachment_repository::list_by_note(conn, note_id)?;
            for att in &mut list {
                att.file_exists = attachment_file_exists(workspace_dir.as_deref(), &att.relative_path);
            }
            Ok(list)
        })
    }

    /// 读取图片附件的预览 data URL。非图片或超出预览大小限制时返回 `INVALID_INPUT`。
    pub fn preview(&self, id: &str) -> AppResult<AttachmentPreview> {
        let workspace_dir = self.require_workspace_dir()?;
        let attachment = self
            .db
            .with_conn(|conn| attachment_repository::find_by_id(conn, id))?
            .ok_or(AppError::AttachmentNotFound)?;
        if !is_image_mime(&attachment.mime_type) {
            return Err(AppError::InvalidInput("仅图片附件支持预览".into()));
        }
        if attachment.file_size > MAX_PREVIEW_SIZE as i64 {
            return Err(AppError::InvalidInput(
                "图片过大，无法预览，请直接打开原文件".into(),
            ));
        }
        let path = resolve_attachment_path(&workspace_dir, &attachment.relative_path)?;
        let bytes = fs::read(&path).map_err(|_| AppError::InvalidInput("附件文件不存在或无法读取".into()))?;
        if bytes.len() as u64 > MAX_PREVIEW_SIZE {
            return Err(AppError::InvalidInput(
                "图片过大，无法预览，请直接打开原文件".into(),
            ));
        }
        let data_url = format!(
            "data:{};base64,{}",
            attachment.mime_type,
            base64_encode(&bytes)
        );
        Ok(AttachmentPreview {
            id: attachment.id,
            mime_type: attachment.mime_type,
            data_url,
        })
    }

    fn attachment_path_for_action(&self, id: &str) -> AppResult<(Attachment, PathBuf)> {
        let workspace_dir = self.require_workspace_dir()?;
        let attachment = self
            .db
            .with_conn(|conn| attachment_repository::find_by_id(conn, id))?
            .ok_or(AppError::AttachmentNotFound)?;
        let path = resolve_attachment_path(&workspace_dir, &attachment.relative_path)?;
        if !path.is_file() {
            return Err(AppError::InvalidInput("附件文件不存在".into()));
        }
        Ok((attachment, path))
    }

    /// 使用系统默认程序打开附件原始文件（不可执行，仅交给系统打开）。
    pub fn open(&self, id: &str) -> AppResult<()> {
        let (_attachment, path) = self.attachment_path_for_action(id)?;
        open_with_os(&path)
    }

    /// 在系统文件管理器中定位附件文件。
    pub fn reveal(&self, id: &str) -> AppResult<()> {
        let (_attachment, path) = self.attachment_path_for_action(id)?;
        reveal_in_file_manager(&path)
    }

    /// 完整性检查：检测缺失文件与内容校验不一致（SHA-256）的附件。
    pub fn check_integrity(&self) -> AppResult<AttachmentCheckResult> {
        let workspace_dir = workspace_dir_of(&self.db);
        self.db.with_conn(|conn| {
            let list = attachment_repository::list_all(conn)?;
            let total = list.len() as i64;
            let mut missing = Vec::new();
            let mut corrupted = Vec::new();
            for mut att in list {
                let exists = attachment_file_exists(workspace_dir.as_deref(), &att.relative_path);
                att.file_exists = exists;
                if !exists {
                    missing.push(att);
                    continue;
                }
                if let Some(dir) = workspace_dir.as_deref() {
                    if let Ok(path) = resolve_attachment_path(dir, &att.relative_path) {
                        match sha256_file(&path) {
                            Ok((hash, size)) => {
                                let hash_mismatch =
                                    !att.sha256.is_empty() && hash != att.sha256;
                                let size_mismatch = att.file_size > 0 && size != att.file_size as u64;
                                if hash_mismatch || size_mismatch {
                                    corrupted.push(att);
                                }
                            }
                            Err(_) => corrupted.push(att),
                        }
                    } else {
                        corrupted.push(att);
                    }
                }
            }
            Ok(AttachmentCheckResult {
                total,
                missing,
                corrupted,
            })
        })
    }
}

fn attachment_file_exists(workspace_dir: Option<&Path>, relative_path: &str) -> bool {
    let Some(dir) = workspace_dir else {
        return false;
    };
    resolve_attachment_path(dir, relative_path)
        .map(|path| path.is_file())
        .unwrap_or(false)
}

fn copy_with_hash(source: &Path, dest: &Path) -> AppResult<(String, u64)> {
    let mut input = fs::File::open(source)?;
    let mut output = fs::File::create(dest)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let read = input.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
        output.write_all(&buf[..read])?;
        total += read as u64;
    }
    output.sync_all()?;
    Ok((hex::encode(hasher.finalize()), total))
}

/// 供测试与其他服务使用：计算文件 SHA-256 与大小。
pub fn file_sha256(path: &Path) -> AppResult<(String, u64)> {
    sha256_file(path).map_err(AppError::Io)
}

#[cfg(target_os = "windows")]
fn open_with_os(path: &Path) -> AppResult<()> {
    use std::process::Command;
    Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(AppError::Io)
}

#[cfg(target_os = "macos")]
fn open_with_os(path: &Path) -> AppResult<()> {
    use std::process::Command;
    Command::new("open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(AppError::Io)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_with_os(path: &Path) -> AppResult<()> {
    use std::process::Command;
    Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(AppError::Io)
}

#[cfg(target_os = "windows")]
fn reveal_in_file_manager(path: &Path) -> AppResult<()> {
    use std::process::Command;
    let arg = format!("/select,{}", path.display());
    Command::new("explorer")
        .arg(arg)
        .spawn()
        .map(|_| ())
        .map_err(AppError::Io)
}

#[cfg(target_os = "macos")]
fn reveal_in_file_manager(path: &Path) -> AppResult<()> {
    use std::process::Command;
    Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(AppError::Io)
}

#[cfg(all(unix, not(target_os = "macos")))]
fn reveal_in_file_manager(path: &Path) -> AppResult<()> {
    use std::process::Command;
    let dir = path.parent().unwrap_or(path);
    Command::new("xdg-open")
        .arg(dir)
        .spawn()
        .map(|_| ())
        .map_err(AppError::Io)
}
