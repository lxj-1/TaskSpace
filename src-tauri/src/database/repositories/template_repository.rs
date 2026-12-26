use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::errors::AppResult;
use crate::models::template::{TaskTemplate, TemplateStep};

const TEMPLATE_COLUMNS: &str = "id, name, description, created_at, updated_at";
const TEMPLATE_STEP_COLUMNS: &str = "id, template_id, title, sort_order";

fn map_template(row: &Row<'_>) -> rusqlite::Result<TaskTemplate> {
    Ok(TaskTemplate {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        created_at: row.get(3)?,
        updated_at: row.get(4)?,
        steps: Vec::new(),
    })
}

fn map_step(row: &Row<'_>) -> rusqlite::Result<TemplateStep> {
    Ok(TemplateStep {
        id: row.get(0)?,
        template_id: row.get(1)?,
        title: row.get(2)?,
        sort_order: row.get(3)?,
    })
}

pub fn insert_template(conn: &Connection, template: &TaskTemplate) -> AppResult<()> {
    conn.execute(
        "INSERT INTO templates (id, name, description, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            template.id,
            template.name,
            template.description,
            template.created_at,
            template.updated_at
        ],
    )?;
    Ok(())
}

pub fn update_template(conn: &Connection, template: &TaskTemplate) -> AppResult<()> {
    conn.execute(
        "UPDATE templates SET name = ?2, description = ?3, updated_at = ?4
         WHERE id = ?1 AND deleted_at IS NULL",
        params![
            template.id,
            template.name,
            template.description,
            template.updated_at
        ],
    )?;
    Ok(())
}

pub fn soft_delete_template(conn: &Connection, id: &str, deleted_at: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE templates SET deleted_at = ?2, updated_at = ?2
         WHERE id = ?1 AND deleted_at IS NULL",
        params![id, deleted_at],
    )?;
    Ok(())
}

pub fn find_template(conn: &Connection, id: &str) -> AppResult<Option<TaskTemplate>> {
    let sql = format!(
        "SELECT {TEMPLATE_COLUMNS} FROM templates WHERE id = ?1 AND deleted_at IS NULL"
    );
    let template = conn.query_row(&sql, params![id], map_template).optional()?;
    Ok(template)
}

pub fn list_templates(conn: &Connection) -> AppResult<Vec<TaskTemplate>> {
    let sql = format!(
        "SELECT {TEMPLATE_COLUMNS} FROM templates
         WHERE deleted_at IS NULL
         ORDER BY updated_at DESC, created_at DESC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map([], map_template)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

pub fn insert_step(conn: &Connection, step: &TemplateStep) -> AppResult<()> {
    conn.execute(
        "INSERT INTO template_steps (id, template_id, title, sort_order)
         VALUES (?1, ?2, ?3, ?4)",
        params![step.id, step.template_id, step.title, step.sort_order],
    )?;
    Ok(())
}

pub fn update_step(conn: &Connection, id: &str, title: &str, sort_order: i64) -> AppResult<()> {
    conn.execute(
        "UPDATE template_steps SET title = ?2, sort_order = ?3 WHERE id = ?1",
        params![id, title, sort_order],
    )?;
    Ok(())
}

pub fn delete_step(conn: &Connection, id: &str) -> AppResult<()> {
    conn.execute("DELETE FROM template_steps WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn list_steps(conn: &Connection, template_id: &str) -> AppResult<Vec<TemplateStep>> {
    let sql = format!(
        "SELECT {TEMPLATE_STEP_COLUMNS} FROM template_steps
         WHERE template_id = ?1
         ORDER BY sort_order ASC, rowid ASC"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![template_id], map_step)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
