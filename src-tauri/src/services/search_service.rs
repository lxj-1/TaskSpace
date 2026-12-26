use std::sync::Arc;

use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::database::repositories::{note_repository, step_repository, task_repository};
use crate::database::WorkspaceDb;
use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchStatus {
    Pending,
    Completed,
    Cancelled,
    OnHold,
    Superseded,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SearchFields {
    Title,
    Notes,
    All,
}

fn default_status() -> SearchStatus {
    SearchStatus::All
}

fn default_fields() -> SearchFields {
    SearchFields::All
}

fn default_limit() -> u32 {
    50
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchQuery {
    pub workspace_id: String,
    pub keyword: String,
    #[serde(default = "default_status")]
    pub status: SearchStatus,
    #[serde(default = "default_fields")]
    pub fields: SearchFields,
    #[serde(default = "default_limit")]
    pub limit: u32,
    #[serde(default)]
    pub offset: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchResult {
    pub task_id: String,
    pub title: String,
    pub status: i64,
    pub priority: i64,
    pub created_at: i64,
    pub completed_at: Option<i64>,
    pub due_at: Option<i64>,
    /// 命中字段：title / description / notes / completion_note / steps
    pub matched_field: String,
    /// 命中位置附近的上下文片段
    pub snippet: String,
}

/// 为指定任务重建全文搜索文档。必须在业务修改所在事务中调用。
///
/// - 任务不存在或已软删除时仅删除索引，不写入文档。
/// - 索引包含标题、基础说明、全部过程说明、完成说明、全部步骤标题。
pub fn reindex_task(conn: &Connection, task_id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM task_fts WHERE task_id = ?1", params![task_id])?;
    let task = match task_repository::find_by_id(conn, task_id)? {
        Some(task) if task.deleted_at.is_none() => task,
        _ => return Ok(()),
    };
    let notes = note_repository::joined_contents(conn, task_id)?;
    let steps = step_repository::joined_titles(conn, task_id)?;
    conn.execute(
        "INSERT INTO task_fts (task_id, title, description, notes, completion_note, steps)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            task.id,
            task.title,
            task.description,
            notes,
            task.completion_note,
            steps
        ],
    )?;
    Ok(())
}

/// 重建当前工作空间全部任务的搜索索引（用于索引修复 / 维护）。
pub fn rebuild_all(conn: &Connection) -> AppResult<()> {
    conn.execute("DELETE FROM task_fts", [])?;
    let mut stmt = conn.prepare("SELECT id FROM tasks WHERE deleted_at IS NULL")?;
    let ids = stmt
        .query_map([], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);
    for id in ids {
        reindex_task(conn, &id)?;
    }
    Ok(())
}

pub struct SearchService {
    db: Arc<WorkspaceDb>,
}

impl SearchService {
    pub fn new(db: Arc<WorkspaceDb>) -> Self {
        Self { db }
    }

    pub fn search(&self, query: SearchQuery) -> AppResult<Vec<SearchResult>> {
        self.db.with_conn(|conn| search_in_conn(conn, &query))
    }
}

struct SearchDoc {
    task_id: String,
    title: String,
    description: String,
    notes: String,
    completion_note: String,
    steps: String,
    status: i64,
    priority: i64,
    created_at: i64,
    completed_at: Option<i64>,
    due_at: Option<i64>,
}

const DOC_SELECT: &str = "SELECT task_fts.task_id, task_fts.title, task_fts.description, \
                          task_fts.notes, task_fts.completion_note, task_fts.steps, \
                          t.status, t.priority, t.created_at, t.completed_at, t.due_at \
                          FROM task_fts JOIN tasks t ON t.id = task_fts.task_id ";

fn map_doc(row: &rusqlite::Row<'_>) -> rusqlite::Result<SearchDoc> {
    Ok(SearchDoc {
        task_id: row.get(0)?,
        title: row.get(1)?,
        description: row.get(2)?,
        notes: row.get(3)?,
        completion_note: row.get(4)?,
        steps: row.get(5)?,
        status: row.get(6)?,
        priority: row.get(7)?,
        created_at: row.get(8)?,
        completed_at: row.get(9)?,
        due_at: row.get(10)?,
    })
}

pub fn search_in_conn(conn: &Connection, query: &SearchQuery) -> AppResult<Vec<SearchResult>> {
    let keyword = query.keyword.trim();
    if keyword.is_empty() {
        return Ok(Vec::new());
    }
    let limit = query.limit.clamp(1, 200) as i64;
    let offset = query.offset as i64;
    let tokens: Vec<&str> = keyword.split_whitespace().collect();
    if tokens.is_empty() {
        return Ok(Vec::new());
    }

    let status_clause = match query.status {
        SearchStatus::All => "",
        SearchStatus::Pending => " AND t.status = 0",
        SearchStatus::Completed => " AND t.status = 1",
        SearchStatus::Cancelled => " AND t.status = 2",
        SearchStatus::OnHold => " AND t.status = 3",
        SearchStatus::Superseded => " AND t.status = 4",
    };

    // 含中日韩字符或纯符号的查询使用 LIKE 子串匹配（unicode61 无法切分连续中文），
    // 其余使用 FTS5 MATCH 前缀查询。
    let use_fts = !contains_cjk(keyword) && tokens.iter().all(|t| has_ascii_alnum(t));

    let docs: Vec<SearchDoc> = if use_fts {
        let col_filter = match query.fields {
            SearchFields::Title => "{title} : ",
            SearchFields::Notes => "{description notes completion_note} : ",
            SearchFields::All => "",
        };
        let phrases = tokens
            .iter()
            .map(|t| format!("\"{}\"*", t.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" AND ");
        let expr = if col_filter.is_empty() {
            format!("({phrases})")
        } else {
            format!("{col_filter}({phrases})")
        };
        let sql = format!(
            "{DOC_SELECT}
             WHERE task_fts MATCH ?1 AND t.deleted_at IS NULL{status_clause}
             ORDER BY bm25(task_fts), t.updated_at DESC
             LIMIT ?2 OFFSET ?3"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| AppError::SearchError(e.to_string()))?;
        let rows = stmt
            .query_map(params![expr, limit, offset], map_doc)
            .map_err(|e| AppError::SearchError(e.to_string()))?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| AppError::SearchError(e.to_string()))?;
        rows
    } else {
        let like_pattern = format!("%{}%", escape_like(keyword));
        let columns: &[&str] = match query.fields {
            SearchFields::Title => &["task_fts.title"],
            SearchFields::Notes => &[
                "task_fts.description",
                "task_fts.notes",
                "task_fts.completion_note",
            ],
            SearchFields::All => &[
                "task_fts.title",
                "task_fts.description",
                "task_fts.notes",
                "task_fts.completion_note",
                "task_fts.steps",
            ],
        };
        let condition = columns
            .iter()
            .map(|c| format!("{c} LIKE ?1 ESCAPE '\\'"))
            .collect::<Vec<_>>()
            .join(" OR ");
        let sql = format!(
            "{DOC_SELECT}
             WHERE t.deleted_at IS NULL AND ({condition}){status_clause}
             ORDER BY t.updated_at DESC
             LIMIT ?2 OFFSET ?3"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| AppError::SearchError(e.to_string()))?;
        let rows = stmt
            .query_map(params![like_pattern, limit, offset], map_doc)
            .map_err(|e| AppError::SearchError(e.to_string()))?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| AppError::SearchError(e.to_string()))?;
        rows
    };

    let needles: Vec<String> = if use_fts {
        tokens.iter().map(|t| t.to_string()).collect()
    } else {
        vec![keyword.to_string()]
    };

    Ok(docs
        .into_iter()
        .map(|doc| build_result(doc, &needles, query.fields))
        .collect())
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| {
        matches!(
            c as u32,
            0x4E00..=0x9FFF
                | 0x3400..=0x4DBF
                | 0x3040..=0x30FF
                | 0xAC00..=0xD7AF
                | 0xF900..=0xFAFF
                | 0x20000..=0x2A6DF
        )
    })
}

fn has_ascii_alnum(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_alphanumeric())
}

fn escape_like(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 4);
    for ch in text.chars() {
        match ch {
            '\\' | '%' | '_' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

fn field_values(doc: &SearchDoc, fields: SearchFields) -> Vec<(&'static str, &str)> {
    match fields {
        SearchFields::Title => vec![("title", doc.title.as_str())],
        SearchFields::Notes => vec![
            ("description", doc.description.as_str()),
            ("notes", doc.notes.as_str()),
            ("completion_note", doc.completion_note.as_str()),
        ],
        SearchFields::All => vec![
            ("title", doc.title.as_str()),
            ("description", doc.description.as_str()),
            ("notes", doc.notes.as_str()),
            ("completion_note", doc.completion_note.as_str()),
            ("steps", doc.steps.as_str()),
        ],
    }
}

fn build_result(doc: SearchDoc, needles: &[String], fields: SearchFields) -> SearchResult {
    let candidates = field_values(&doc, fields);
    let mut matched: Option<(&'static str, String)> = None;

    'outer: for (field, value) in &candidates {
        if value.trim().is_empty() {
            continue;
        }
        let collapsed = collapse_whitespace(value);
        let lower = collapsed.to_lowercase();
        for needle in needles {
            let needle_lower = needle.to_lowercase();
            if needle_lower.is_empty() {
                continue;
            }
            if let Some(byte_pos) = lower.find(&needle_lower) {
                let char_pos = lower[..byte_pos].chars().count();
                let snippet = make_snippet(&collapsed, char_pos, needle_lower.chars().count());
                matched = Some((field, snippet));
                break 'outer;
            }
        }
    }

    let (matched_field, snippet) = match matched {
        Some(pair) => pair,
        None => {
            // 极端情况（分词器折叠等）未定位到原文时，退回第一个非空字段的开头。
            let fallback = candidates
                .iter()
                .find(|(_, v)| !v.trim().is_empty())
                .map(|(f, v)| (*f, make_snippet(&collapse_whitespace(v), 0, 0)))
                .unwrap_or(("title", String::new()));
            fallback
        }
    };

    SearchResult {
        task_id: doc.task_id,
        title: doc.title,
        status: doc.status,
        priority: doc.priority,
        created_at: doc.created_at,
        completed_at: doc.completed_at,
        due_at: doc.due_at,
        matched_field: matched_field.to_string(),
        snippet,
    }
}

fn collapse_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_space = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out.trim().to_string()
}

/// 以命中位置为中心截取上下文片段。
fn make_snippet(text: &str, match_char_pos: usize, match_len: usize) -> String {
    const BEFORE: usize = 24;
    const AFTER: usize = 56;
    let chars: Vec<char> = text.chars().collect();
    if chars.is_empty() {
        return String::new();
    }
    let pos = match_char_pos.min(chars.len());
    let start = pos.saturating_sub(BEFORE);
    let end = (pos + match_len + AFTER).min(chars.len());
    let mut snippet = String::new();
    if start > 0 {
        snippet.push('…');
    }
    snippet.extend(chars[start..end].iter());
    if end < chars.len() {
        snippet.push('…');
    }
    snippet
}
