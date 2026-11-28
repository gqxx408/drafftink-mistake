//! AccountRepo 的 SQLite 实现：账号 / 学期 CRUD 与当前作用域切换。

use chrono::{DateTime, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use mistaka_core::{
    model::{Account, Term, TermInput},
    ports::AccountRepo,
    AppError, Result,
};

use crate::{
    db::{db_err, parse_dt},
    repo::SqliteRepo,
};

fn parse_uuid(s: &str) -> Result<Uuid> {
    Uuid::parse_str(s).map_err(|e| AppError::Database(format!("非法 UUID {s}: {e}")))
}

fn load_account(conn: &Connection, id: &str) -> Result<Option<Account>> {
    let raw: Option<(String, String, String)> = conn
        .query_row(
            "SELECT id, display_name, created_at FROM accounts WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(db_err)?;
    raw.map(|(id, display_name, created_at)| {
        Ok(Account {
            id: parse_uuid(&id)?,
            display_name,
            created_at: parse_dt(&created_at)?,
        })
    })
    .transpose()
}

fn load_term(conn: &Connection, id: &str) -> Result<Option<Term>> {
    let raw: Option<(String, String, String, String, String, String)> = conn
        .query_row(
            "SELECT id, account_id, name, start_date, end_date, created_at FROM terms WHERE id = ?1",
            params![id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .optional()
        .map_err(db_err)?;
    raw.map(|(id, account, name, start, end, created)| {
        Ok(Term {
            id: parse_uuid(&id)?,
            account_id: parse_uuid(&account)?,
            name,
            start_date: start,
            end_date: end,
            created_at: parse_dt(&created)?,
        })
    })
    .transpose()
}

/// 删除一个作用域下的错题：返回需要清理的附件相对路径。
fn delete_scope(conn: &Connection, account_id: &str, term_id: Option<&str>) -> Result<Vec<String>> {
    let sql = match term_id {
        Some(_) => {
            "SELECT rel_path FROM attachments a JOIN mistakes m ON m.id = a.mistake_id
                    WHERE m.account_id=?1 AND m.term_id=?2"
        }
        None => {
            "SELECT rel_path FROM attachments a JOIN mistakes m ON m.id = a.mistake_id
                 WHERE m.account_id=?1"
        }
    };
    let paths: Vec<String> = {
        let mut stmt = conn.prepare(sql).map_err(db_err)?;
        let params: Vec<String> = match term_id {
            Some(t) => vec![account_id.to_string(), t.to_string()],
            None => vec![account_id.to_string()],
        };
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params.iter()), |r| {
                r.get::<_, String>(0)
            })
            .map_err(db_err)?;
        rows.collect::<std::result::Result<_, _>>()
            .map_err(db_err)?
    };
    match term_id {
        Some(t) => {
            conn.execute(
                "DELETE FROM mistakes WHERE account_id=?1 AND term_id=?2",
                params![account_id, t],
            )
            .map_err(db_err)?;
        }
        None => {
            conn.execute(
                "DELETE FROM mistakes WHERE account_id=?1",
                params![account_id],
            )
            .map_err(db_err)?;
        }
    }
    Ok(paths)
}

impl AccountRepo for SqliteRepo {
    fn list_accounts(&self) -> Result<Vec<Account>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare("SELECT id, display_name, created_at FROM accounts ORDER BY created_at, id")
            .map_err(db_err)?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(db_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(db_err)?;
        rows.into_iter()
            .map(|(id, display_name, created_at)| {
                Ok(Account {
                    id: parse_uuid(&id)?,
                    display_name,
                    created_at: parse_dt(&created_at)?,
                })
            })
            .collect()
    }

    fn create_account(&self, display_name: &str, now: DateTime<Utc>) -> Result<Account> {
        let conn = self.lock()?;
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        let id = Uuid::new_v4();
        let term_id = Uuid::new_v4();
        tx.execute(
            "INSERT INTO accounts (id, display_name, created_at) VALUES (?1,?2,?3)",
            params![id.to_string(), display_name, now.to_rfc3339()],
        )
        .map_err(db_err)?;
        // 新账号自动带一个默认学期，避免出现没有学期可用的空档。
        tx.execute(
            "INSERT INTO terms (id, account_id, name, start_date, end_date, created_at)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                term_id.to_string(),
                id.to_string(),
                "默认学期",
                now.format("%Y-%m-%d").to_string(),
                (now + chrono::Duration::days(120))
                    .format("%Y-%m-%d")
                    .to_string(),
                now.to_rfc3339()
            ],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        Ok(Account {
            id,
            display_name: display_name.to_string(),
            created_at: now,
        })
    }

    fn rename_account(&self, id: Uuid, display_name: &str) -> Result<()> {
        let conn = self.lock()?;
        let affected = conn
            .execute(
                "UPDATE accounts SET display_name = ?2 WHERE id = ?1",
                params![id.to_string(), display_name],
            )
            .map_err(db_err)?;
        if affected == 0 {
            Err(AppError::NotFound)
        } else {
            Ok(())
        }
    }

    fn delete_account(&self, id: Uuid) -> Result<Vec<String>> {
        let conn = self.lock()?;
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        if load_account(&tx, &id.to_string())?.is_none() {
            return Err(AppError::NotFound);
        }
        let paths = delete_scope(&tx, &id.to_string(), None)?;
        tx.execute(
            "DELETE FROM accounts WHERE id = ?1",
            params![id.to_string()],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        Ok(paths)
    }

    fn list_terms(&self, account_id: Uuid) -> Result<Vec<Term>> {
        let conn = self.lock()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, account_id, name, start_date, end_date, created_at
                      FROM terms WHERE account_id=?1 ORDER BY start_date, id",
            )
            .map_err(db_err)?;
        let rows: Vec<(String, String, String, String, String, String)> = stmt
            .query_map(params![account_id.to_string()], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            })
            .map_err(db_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(db_err)?;
        rows.into_iter()
            .map(|(id, account, name, start, end, created)| {
                Ok(Term {
                    id: parse_uuid(&id)?,
                    account_id: parse_uuid(&account)?,
                    name,
                    start_date: start,
                    end_date: end,
                    created_at: parse_dt(&created)?,
                })
            })
            .collect()
    }

    fn create_term(&self, account_id: Uuid, input: &TermInput, now: DateTime<Utc>) -> Result<Term> {
        let conn = self.lock()?;
        let id = Uuid::new_v4();
        conn.execute(
            "INSERT INTO terms (id, account_id, name, start_date, end_date, created_at)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                id.to_string(),
                account_id.to_string(),
                input.name,
                input.start_date,
                input.end_date,
                now.to_rfc3339()
            ],
        )
        .map_err(db_err)?;
        Ok(Term {
            id,
            account_id,
            name: input.name.clone(),
            start_date: input.start_date.clone(),
            end_date: input.end_date.clone(),
            created_at: now,
        })
    }

    fn update_term(&self, term: &Term) -> Result<()> {
        let conn = self.lock()?;
        conn.execute(
            "UPDATE terms SET name=?2, start_date=?3, end_date=?4 WHERE id=?1 AND account_id=?5",
            params![
                term.id.to_string(),
                term.name,
                term.start_date,
                term.end_date,
                term.account_id.to_string()
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    fn delete_term(&self, id: Uuid) -> Result<Vec<String>> {
        let conn = self.lock()?;
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        let Some(term) = load_term(&tx, &id.to_string())? else {
            return Err(AppError::NotFound);
        };
        let paths = delete_scope(&tx, &term.account_id.to_string(), Some(&id.to_string()))?;
        tx.execute("DELETE FROM terms WHERE id = ?1", params![id.to_string()])
            .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        Ok(paths)
    }

    fn set_active(&self, account_id: Uuid, term_id: Uuid) -> Result<()> {
        let conn = self.lock()?;
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        tx.execute(
            "UPDATE meta SET value=?1 WHERE key='active_account_id'",
            params![account_id.to_string()],
        )
        .map_err(db_err)?;
        tx.execute(
            "UPDATE meta SET value=?1 WHERE key='active_term_id'",
            params![term_id.to_string()],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        self.set_scope(account_id, term_id)
    }

    fn active_ids(&self) -> Result<(Uuid, Uuid)> {
        let (a, t) = self.scope()?;
        Ok((parse_uuid(&a)?, parse_uuid(&t)?))
    }
}
