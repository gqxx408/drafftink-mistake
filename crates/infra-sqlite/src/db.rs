//! SQLite 连接与迁移：版本号存 PRAGMA user_version，两端共用同一套脚本。

use std::path::Path;

use chrono::{DateTime, Utc};
use rusqlite::Connection;

use mistaka_core::{AppError, Result};

/// 新增迁移只允许向后追加，不可修改已发布的脚本。
const MIGRATIONS: &[&str] = &[
    include_str!("../migrations/001_init.sql"),
    include_str!("../migrations/002_accounts_terms.sql"),
    include_str!("../migrations/003_ocr.sql"),
    include_str!("../migrations/004_answer_judge.sql"),
    include_str!("../migrations/005_knowledge_points.sql"),
    include_str!("../migrations/006_fsrs_shadow.sql"),
];

pub(crate) fn db_err(e: rusqlite::Error) -> AppError {
    AppError::Database(e.to_string())
}

pub(crate) fn parse_dt(s: &str) -> Result<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .map(|d| d.with_timezone(&Utc))
        .map_err(|e| AppError::Database(format!("时间格式错误 {s}: {e}")))
}

pub fn open_connection(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path).map_err(db_err)?;
    configure(&conn)?;
    migrate(&conn)?;
    Ok(conn)
}

fn configure(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         PRAGMA journal_mode = WAL;
         PRAGMA busy_timeout = 5000;",
    )
    .map_err(db_err)
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(db_err)?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(1))
        .map_err(db_err)?;
    for row in rows {
        if row.map_err(db_err)? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 幂等：重复调用只补差距版本；每张表用 IF NOT EXISTS 保证脚本可重放。
/// 004 的 ADD COLUMN 增加列存在性检查，避免旧库 user_version 与列状态不同步时启动失败。
pub fn migrate(conn: &Connection) -> Result<()> {
    let tx = conn.unchecked_transaction().map_err(db_err)?;
    let mut version: u32 = tx
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(db_err)?;
    for (idx, sql) in MIGRATIONS.iter().enumerate() {
        let target = (idx + 1) as u32;
        if version < target {
            tracing::info!(from = version, to = target, "applying migration");
            let column_already_present = (target == 4
                && has_column(&tx, "review_logs", "grade_source")?)
                || (target == 6 && has_column(&tx, "review_state", "fsrs_stability")?);
            if !column_already_present {
                tx.execute_batch(sql).map_err(db_err)?;
            }
            tx.pragma_update(None, "user_version", target)
                .map_err(db_err)?;
            version = target;
        }
    }
    tx.commit().map_err(db_err)
}
