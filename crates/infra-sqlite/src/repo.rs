//! MistakeRepo 的 SQLite 实现：所有多语句写操作都在单事务内完成。

use std::{path::Path, str::FromStr, sync::Mutex};

use chrono::{DateTime, Datelike, Duration, TimeZone, Utc};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use uuid::Uuid;

use mistaka_core::{
    model::{
        Attachment, KnowledgePoint, KnowledgePointInput, KnowledgePointStat, Mistake,
        MistakeFilter, ReviewState,
    },
    ocr::{OcrBlock, OcrEngineKind, OcrRun},
    ports::StatsRaw,
    AppError, Result,
};

use crate::db::{db_err, open_connection, parse_dt};

pub struct SqliteRepo {
    conn: Mutex<Connection>,
    /// 当前账号 / 学期作用域；所有错题查询都自动带这两个条件。
    scope: Mutex<(String, String)>,
}

impl SqliteRepo {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = open_connection(path)?;
        let scope = Self::read_scope(&conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
            scope: Mutex::new(scope),
        })
    }

    fn read_scope(conn: &Connection) -> Result<(String, String)> {
        let read = |key: &str| -> Result<String> {
            conn.query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| {
                r.get::<_, String>(0)
            })
            .map_err(db_err)
        };
        Ok((read("active_account_id")?, read("active_term_id")?))
    }

    pub(crate) fn set_scope(&self, account_id: Uuid, term_id: Uuid) -> Result<()> {
        let mut scope = self
            .scope
            .lock()
            .map_err(|_| AppError::Database("作用域锁中毒".into()))?;
        *scope = (account_id.to_string(), term_id.to_string());
        Ok(())
    }

    pub(crate) fn scope(&self) -> Result<(String, String)> {
        self.scope
            .lock()
            .map(|s| s.clone())
            .map_err(|_| AppError::Database("作用域锁中毒".into()))
    }

    pub(crate) fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>> {
        self.conn
            .lock()
            .map_err(|_| AppError::Database("SQLite 连接锁中毒".into()))
    }

    /// 备份为独立文件：目标已存在则拒绝，避免覆盖用户的历史备份。
    pub fn backup_to(&self, target: &Path) -> Result<()> {
        if target.exists() {
            return Err(AppError::Io(format!(
                "备份文件已存在: {}",
                target.display()
            )));
        }
        let conn = self.lock()?;
        conn.backup(
            rusqlite::MAIN_DB,
            target,
            None::<fn(rusqlite::backup::Progress)>,
        )
        .map_err(db_err)
    }
}

fn parse_uuid(s: &str) -> Result<Uuid> {
    Uuid::parse_str(s).map_err(|e| AppError::Database(format!("非法 UUID {s}: {e}")))
}

/// 先从 SQLite 取原始行，再在闭包外做领域转换，避免混淆两种 Result 的错误类型。
struct MistakeRow {
    id: String,
    subject: String,
    title: String,
    stem: String,
    my_answer: String,
    correct_answer: String,
    analysis: String,
    error_kind: String,
    difficulty: i64,
    starred: i64,
    created_at: String,
    updated_at: String,
}

type ReviewStateRow = (
    String,
    String,
    f64,
    i64,
    i64,
    i64,
    String,
    Option<String>,
    f64,
    f64,
    f64,
    i64,
    i64,
    i64,
);

impl TryFrom<MistakeRow> for Mistake {
    type Error = AppError;
    fn try_from(r: MistakeRow) -> Result<Self> {
        Ok(Self {
            id: parse_uuid(&r.id)?,
            subject: r.subject.parse()?,
            title: r.title,
            stem: r.stem,
            my_answer: r.my_answer,
            correct_answer: r.correct_answer,
            analysis: r.analysis,
            error_kind: r.error_kind.parse()?,
            difficulty: r.difficulty as u8,
            tags: vec![],
            knowledge_point_ids: vec![],
            attachments: vec![],
            starred: r.starred != 0,
            created_at: parse_dt(&r.created_at)?,
            updated_at: parse_dt(&r.updated_at)?,
        })
    }
}

fn load_mistake(
    conn: &Connection,
    mistake_id: &str,
    scope: &(String, String),
) -> Result<Option<Mistake>> {
    let raw: Option<MistakeRow> = conn
        .query_row(
            "SELECT id, subject, title, stem, my_answer, correct_answer, analysis,
                    error_kind, difficulty, starred, created_at, updated_at
             FROM mistakes WHERE id = ?1 AND account_id = ?2 AND term_id = ?3",
            params![mistake_id, scope.0, scope.1],
            |r| {
                Ok(MistakeRow {
                    id: r.get(0)?,
                    subject: r.get(1)?,
                    title: r.get(2)?,
                    stem: r.get(3)?,
                    my_answer: r.get(4)?,
                    correct_answer: r.get(5)?,
                    analysis: r.get(6)?,
                    error_kind: r.get(7)?,
                    difficulty: r.get(8)?,
                    starred: r.get(9)?,
                    created_at: r.get(10)?,
                    updated_at: r.get(11)?,
                })
            },
        )
        .optional()
        .map_err(db_err)?;
    let Some(raw) = raw else { return Ok(None) };
    let mut m = Mistake::try_from(raw)?;

    let mut stmt = conn
        .prepare("SELECT tag FROM tags WHERE mistake_id = ?1 ORDER BY tag")
        .map_err(db_err)?;
    for row in stmt
        .query_map(params![mistake_id], |r| r.get::<_, String>(0))
        .map_err(db_err)?
    {
        m.tags.push(row.map_err(db_err)?);
    }
    drop(stmt);

    let mut stmt = conn
        .prepare(
            "SELECT point_id FROM mistake_knowledge_points WHERE mistake_id = ?1 ORDER BY point_id",
        )
        .map_err(db_err)?;
    for row in stmt
        .query_map(params![mistake_id], |r| r.get::<_, String>(0))
        .map_err(db_err)?
    {
        m.knowledge_point_ids
            .push(parse_uuid(&row.map_err(db_err)?)?);
    }
    drop(stmt);

    let mut stmt = conn
        .prepare("SELECT id, rel_path, mime FROM attachments WHERE mistake_id = ?1 ORDER BY id")
        .map_err(db_err)?;
    for row in stmt
        .query_map(params![mistake_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(db_err)?
    {
        let (a_id, rel_path, mime) = row.map_err(db_err)?;
        m.attachments.push(Attachment {
            id: parse_uuid(&a_id)?,
            rel_path,
            mime,
        });
    }
    Ok(Some(m))
}

impl mistaka_core::ports::MistakeRepo for SqliteRepo {
    fn create(&self, m: &Mistake, state: &ReviewState) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        let mid = m.id.to_string();
        tx.execute(
            "INSERT INTO mistakes (id, account_id, term_id, subject, title, stem, my_answer,
                                   correct_answer, analysis, error_kind, difficulty, starred,
                                   created_at, updated_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            params![
                mid,
                scope.0,
                scope.1,
                m.subject.as_str(),
                m.title,
                m.stem,
                m.my_answer,
                m.correct_answer,
                m.analysis,
                m.error_kind.as_str(),
                m.difficulty as i64,
                m.starred as i32,
                m.created_at.to_rfc3339(),
                m.updated_at.to_rfc3339()
            ],
        )
        .map_err(db_err)?;
        let mut stmt = tx
            .prepare("INSERT INTO tags (mistake_id, tag) VALUES (?1, ?2)")
            .map_err(db_err)?;
        for tag in &m.tags {
            stmt.execute(params![mid, tag]).map_err(db_err)?;
        }
        drop(stmt);
        sync_tag_points(&tx, &mid, &scope)?;
        let mut stmt = tx
            .prepare("INSERT OR IGNORE INTO mistake_knowledge_points (mistake_id, point_id) VALUES (?1, ?2)")
            .map_err(db_err)?;
        for pid in &m.knowledge_point_ids {
            stmt.execute(params![mid, pid.to_string()])
                .map_err(db_err)?;
        }
        drop(stmt);
        let mut stmt = tx
            .prepare(
                "INSERT INTO attachments (id, mistake_id, rel_path, mime) VALUES (?1,?2,?3,?4)",
            )
            .map_err(db_err)?;
        for a in &m.attachments {
            stmt.execute(params![a.id.to_string(), mid, a.rel_path, a.mime])
                .map_err(db_err)?;
        }
        drop(stmt);
        tx.execute(
            "INSERT INTO review_state (mistake_id, phase, ease_factor, interval_days,
                                       repetitions, lapses, due_at, last_reviewed_at,
                                       fsrs_stability, fsrs_difficulty, fsrs_retrievability,
                                       fsrs_interval_days, fsrs_repetitions, fsrs_lapses)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
            params![
                mid,
                state.phase.as_str(),
                state.ease_factor as f64,
                state.interval_days as i64,
                state.repetitions as i64,
                state.lapses as i64,
                state.due_at.to_rfc3339(),
                state.last_reviewed_at.map(|d| d.to_rfc3339()),
                state.fsrs_stability,
                state.fsrs_difficulty,
                state.fsrs_retrievability,
                state.fsrs_interval_days as i64,
                state.fsrs_repetitions as i64,
                state.fsrs_lapses as i64
            ],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)
    }

    fn get(&self, mistake_id: Uuid) -> Result<Option<Mistake>> {
        let conn = self.lock()?;
        load_mistake(&conn, &mistake_id.to_string(), &self.scope()?)
    }

    fn list(&self, filter: &MistakeFilter) -> Result<Vec<Mistake>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mut sql =
            String::from("SELECT id FROM mistakes WHERE account_id = ?1 AND term_id = ?2");
        let mut values: Vec<String> = vec![scope.0.clone(), scope.1.clone()];
        let mut next = 3;
        if let Some(s) = filter.subject {
            // 全部用显式编号：SQLite 混用 ?1 与匿名 ? 时会重新从 1 编号。
            sql.push_str(&format!(" AND subject = ?{next}"));
            values.push(s.as_str().to_string());
            next += 1;
        }
        if filter.starred_only {
            sql.push_str(" AND starred = 1");
        }
        if let Some(tag) = &filter.tag {
            sql.push_str(&format!(
                " AND EXISTS (SELECT 1 FROM tags t WHERE t.mistake_id = mistakes.id AND t.tag = ?{next})"
            ));
            values.push(tag.clone());
            next += 1;
        }
        if let Some(point_id) = filter.knowledge_point_id {
            sql.push_str(&format!(
                " AND EXISTS (SELECT 1 FROM mistake_knowledge_points mkp WHERE mkp.mistake_id = mistakes.id AND mkp.point_id = ?{next})"
            ));
            values.push(point_id.to_string());
            next += 1;
        }
        if let Some(kw) = &filter.keyword {
            sql.push_str(&format!(
                " AND (title LIKE ?{next} OR stem LIKE ?{} OR analysis LIKE ?{})",
                next + 1,
                next + 2
            ));
            for _ in 0..3 {
                values.push(format!("%{}%", kw));
            }
        }
        sql.push_str(" ORDER BY updated_at DESC");
        let mut stmt = conn.prepare(&sql).map_err(db_err)?;
        let ids: Vec<String> = stmt
            .query_map(params_from_iter(values.iter()), |r| r.get::<_, String>(0))
            .map_err(db_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(db_err)?;
        drop(stmt);
        ids.iter()
            .map(|mid| load_mistake(&conn, mid, &scope).and_then(|m| m.ok_or(AppError::NotFound)))
            .collect()
    }

    fn find_due_before(&self, at: DateTime<Utc>) -> Result<Vec<Mistake>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mut stmt = conn
            .prepare(
                "SELECT m.id FROM mistakes m JOIN review_state s ON s.mistake_id = m.id
                 WHERE s.due_at <= ?1 AND m.account_id = ?2 AND m.term_id = ?3
                 ORDER BY s.due_at, m.id",
            )
            .map_err(db_err)?;
        let ids: Vec<String> = stmt
            .query_map(params![at.to_rfc3339(), scope.0, scope.1], |r| {
                r.get::<_, String>(0)
            })
            .map_err(db_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(db_err)?;
        drop(stmt);
        ids.iter()
            .map(|mid| load_mistake(&conn, mid, &scope).and_then(|m| m.ok_or(AppError::NotFound)))
            .collect()
    }

    fn count_due_before(&self, at: DateTime<Utc>) -> Result<u64> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        conn.query_row(
            "SELECT COUNT(*) FROM review_state s JOIN mistakes m ON m.id = s.mistake_id
             WHERE s.due_at <= ?1 AND m.account_id = ?2 AND m.term_id = ?3",
            params![at.to_rfc3339(), scope.0, scope.1],
            |r| r.get::<_, i64>(0),
        )
        .map(|n| n as u64)
        .map_err(db_err)
    }

    fn update(&self, m: &Mistake) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        let mid = m.id.to_string();
        tx.execute(
            "UPDATE mistakes SET subject=?2, title=?3, stem=?4, my_answer=?5,
                    correct_answer=?6, analysis=?7, error_kind=?8, difficulty=?9,
                    starred=?10, updated_at=?11
             WHERE id=?1 AND account_id=?12 AND term_id=?13",
            params![
                mid,
                m.subject.as_str(),
                m.title,
                m.stem,
                m.my_answer,
                m.correct_answer,
                m.analysis,
                m.error_kind.as_str(),
                m.difficulty as i64,
                m.starred as i32,
                m.updated_at.to_rfc3339(),
                scope.0,
                scope.1
            ],
        )
        .map_err(db_err)?;
        tx.execute("DELETE FROM tags WHERE mistake_id = ?1", params![mid])
            .map_err(db_err)?;
        let mut stmt = tx
            .prepare("INSERT INTO tags (mistake_id, tag) VALUES (?1, ?2)")
            .map_err(db_err)?;
        for tag in &m.tags {
            stmt.execute(params![mid, tag]).map_err(db_err)?;
        }
        drop(stmt);
        tx.execute(
            "DELETE FROM mistake_knowledge_points WHERE mistake_id = ?1",
            params![mid],
        )
        .map_err(db_err)?;
        sync_tag_points(&tx, &mid, &scope)?;
        let mut stmt = tx
            .prepare("INSERT OR IGNORE INTO mistake_knowledge_points (mistake_id, point_id) VALUES (?1, ?2)")
            .map_err(db_err)?;
        for pid in &m.knowledge_point_ids {
            stmt.execute(params![mid, pid.to_string()])
                .map_err(db_err)?;
        }
        drop(stmt);
        tx.commit().map_err(db_err)
    }

    fn delete(&self, mistake_id: Uuid) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let affected = conn
            .execute(
                "DELETE FROM mistakes WHERE id = ?1 AND account_id = ?2 AND term_id = ?3",
                params![mistake_id.to_string(), scope.0, scope.1],
            )
            .map_err(db_err)?;
        if affected == 0 {
            Err(AppError::NotFound)
        } else {
            Ok(())
        }
    }

    fn set_starred(&self, mistake_id: Uuid, starred: bool, now: DateTime<Utc>) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        conn.execute(
            "UPDATE mistakes SET starred = ?2, updated_at = ?3
             WHERE id = ?1 AND account_id = ?4 AND term_id = ?5",
            params![
                mistake_id.to_string(),
                starred as i32,
                now.to_rfc3339(),
                scope.0,
                scope.1
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    fn get_state(&self, mistake_id: Uuid) -> Result<Option<ReviewState>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let raw: Option<ReviewStateRow> = conn
            .query_row(
                "SELECT s.mistake_id, s.phase, s.ease_factor, s.interval_days, s.repetitions,
                        s.lapses, s.due_at, s.last_reviewed_at,
                        s.fsrs_stability, s.fsrs_difficulty, s.fsrs_retrievability,
                        s.fsrs_interval_days, s.fsrs_repetitions, s.fsrs_lapses
                 FROM review_state s JOIN mistakes m ON m.id = s.mistake_id
                 WHERE s.mistake_id = ?1 AND m.account_id = ?2 AND m.term_id = ?3",
                params![mistake_id.to_string(), scope.0, scope.1],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                        r.get(6)?,
                        r.get(7)?,
                        r.get(8)?,
                        r.get(9)?,
                        r.get(10)?,
                        r.get(11)?,
                        r.get(12)?,
                        r.get(13)?,
                    ))
                },
            )
            .optional()
            .map_err(db_err)?;
        let Some((
            mid,
            phase,
            ease,
            interval,
            reps,
            lapses,
            due,
            last,
            fsrs_stability,
            fsrs_difficulty,
            fsrs_r,
            fsrs_interval,
            fsrs_reps,
            fsrs_lapses,
        )) = raw
        else {
            return Ok(None);
        };
        Ok(Some(ReviewState {
            mistake_id: parse_uuid(&mid)?,
            phase: mistaka_core::model::Phase::from_str(&phase)?,
            ease_factor: ease as f32,
            interval_days: interval as u32,
            repetitions: reps as u32,
            lapses: lapses as u32,
            due_at: parse_dt(&due)?,
            last_reviewed_at: last.map(|s| parse_dt(&s)).transpose()?,
            fsrs_stability,
            fsrs_difficulty,
            fsrs_retrievability: fsrs_r,
            fsrs_interval_days: fsrs_interval as u32,
            fsrs_repetitions: fsrs_reps as u32,
            fsrs_lapses: fsrs_lapses as u32,
        }))
    }

    fn logs_for(&self, mistake_id: Uuid) -> Result<Vec<mistaka_core::model::ReviewLog>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mut stmt = conn
            .prepare(
                "SELECT l.id, l.mistake_id, l.graded_at, l.grade, l.correct, l.elapsed_ms, l.grade_source
                 FROM review_logs l JOIN mistakes m ON m.id = l.mistake_id
                 WHERE l.mistake_id = ?1 AND m.account_id = ?2 AND m.term_id = ?3
                 ORDER BY l.graded_at DESC",
            )
            .map_err(db_err)?;
        let rows: Vec<(String, String, String, String, i64, i64, String)> = stmt
            .query_map(params![mistake_id.to_string(), scope.0, scope.1], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })
            .map_err(db_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(db_err)?;
        rows.into_iter()
            .map(|(id, mid, graded, grade, correct, ms, source)| {
                Ok(mistaka_core::model::ReviewLog {
                    id: parse_uuid(&id)?,
                    mistake_id: parse_uuid(&mid)?,
                    graded_at: parse_dt(&graded)?,
                    grade: grade.parse()?,
                    correct: correct != 0,
                    elapsed_ms: ms as u32,
                    grade_source: source.parse().unwrap_or_default(),
                })
            })
            .collect()
    }

    fn all_review_logs(&self) -> Result<Vec<mistaka_core::model::ReviewLog>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mut stmt = conn
            .prepare(
                "SELECT l.id, l.mistake_id, l.graded_at, l.grade, l.correct, l.elapsed_ms, l.grade_source
                 FROM review_logs l JOIN mistakes m ON m.id = l.mistake_id
                 WHERE m.account_id = ?1 AND m.term_id = ?2
                 ORDER BY l.mistake_id, l.graded_at, l.id",
            )
            .map_err(db_err)?;
        let rows: Vec<(String, String, String, String, i64, i64, String)> = stmt
            .query_map(params![scope.0, scope.1], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            })
            .map_err(db_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(db_err)?;
        rows.into_iter()
            .map(|(id, mid, graded, grade, correct, ms, source)| {
                Ok(mistaka_core::model::ReviewLog {
                    id: parse_uuid(&id)?,
                    mistake_id: parse_uuid(&mid)?,
                    graded_at: parse_dt(&graded)?,
                    grade: grade.parse()?,
                    correct: correct != 0,
                    elapsed_ms: ms as u32,
                    grade_source: source.parse().unwrap_or_default(),
                })
            })
            .collect()
    }

    fn append_review(
        &self,
        state: &ReviewState,
        log: &mistaka_core::model::ReviewLog,
    ) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let belongs = conn
            .query_row(
                "SELECT COUNT(*) FROM mistakes WHERE id=?1 AND account_id=?2 AND term_id=?3",
                params![state.mistake_id.to_string(), scope.0, scope.1],
                |r| r.get::<_, i64>(0),
            )
            .map_err(db_err)?;
        if belongs == 0 {
            return Err(AppError::NotFound);
        }
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        tx.execute(
            "INSERT INTO review_logs (id, mistake_id, graded_at, grade, correct, elapsed_ms, grade_source)
             VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![
                log.id.to_string(),
                log.mistake_id.to_string(),
                log.graded_at.to_rfc3339(),
                log.grade.as_str(),
                log.correct as i32,
                log.elapsed_ms as i64,
                log.grade_source.as_str()
            ],
        )
        .map_err(db_err)?;
        tx.execute(
            "UPDATE review_state SET phase=?2, ease_factor=?3, interval_days=?4,
                    repetitions=?5, lapses=?6, due_at=?7, last_reviewed_at=?8,
                    fsrs_stability=?9, fsrs_difficulty=?10, fsrs_retrievability=?11,
                    fsrs_interval_days=?12, fsrs_repetitions=?13, fsrs_lapses=?14
             WHERE mistake_id=?1",
            params![
                state.mistake_id.to_string(),
                state.phase.as_str(),
                state.ease_factor as f64,
                state.interval_days as i64,
                state.repetitions as i64,
                state.lapses as i64,
                state.due_at.to_rfc3339(),
                state.last_reviewed_at.map(|d| d.to_rfc3339()),
                state.fsrs_stability,
                state.fsrs_difficulty,
                state.fsrs_retrievability,
                state.fsrs_interval_days as i64,
                state.fsrs_repetitions as i64,
                state.fsrs_lapses as i64
            ],
        )
        .map_err(db_err)?;
        tx.commit().map_err(db_err)
    }

    fn add_attachment(&self, mistake_id: Uuid, a: &Attachment) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let belongs = conn
            .query_row(
                "SELECT COUNT(*) FROM mistakes WHERE id=?1 AND account_id=?2 AND term_id=?3",
                params![mistake_id.to_string(), scope.0, scope.1],
                |r| r.get::<_, i64>(0),
            )
            .map_err(db_err)?;
        if belongs == 0 {
            return Err(AppError::NotFound);
        }
        conn.execute(
            "INSERT INTO attachments (id, mistake_id, rel_path, mime) VALUES (?1,?2,?3,?4)",
            params![a.id.to_string(), mistake_id.to_string(), a.rel_path, a.mime],
        )
        .map_err(db_err)?;
        Ok(())
    }

    fn get_attachment(&self, attachment_id: Uuid) -> Result<Option<Attachment>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let raw: Option<(String, String)> = conn
            .query_row(
                "SELECT a.rel_path, a.mime FROM attachments a
                 JOIN mistakes m ON m.id = a.mistake_id
                 WHERE a.id=?1 AND m.account_id=?2 AND m.term_id=?3",
                params![attachment_id.to_string(), scope.0, scope.1],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        Ok(raw.map(|(rel_path, mime)| Attachment {
            id: attachment_id,
            rel_path,
            mime,
        }))
    }

    fn remove_attachment(&self, mistake_id: Uuid, attachment_id: Uuid) -> Result<Attachment> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let raw: Option<(String, String)> = conn
            .query_row(
                "SELECT a.rel_path, a.mime FROM attachments a
                 JOIN mistakes m ON m.id = a.mistake_id
                 WHERE a.mistake_id=?1 AND a.id=?2 AND m.account_id=?3 AND m.term_id=?4",
                params![
                    mistake_id.to_string(),
                    attachment_id.to_string(),
                    scope.0,
                    scope.1
                ],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(db_err)?;
        let (rel_path, mime) = raw.ok_or(AppError::NotFound)?;
        conn.execute(
            "DELETE FROM attachments WHERE id = ?1",
            params![attachment_id.to_string()],
        )
        .map_err(db_err)?;
        Ok(Attachment {
            id: attachment_id,
            rel_path,
            mime,
        })
    }

    fn stats_raw(&self, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<StatsRaw> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let scalar = |sql: &str| -> Result<u64> {
            conn.query_row(sql, params![scope.0, scope.1], |r| r.get::<_, i64>(0))
                .map(|n| n as u64)
                .map_err(db_err)
        };
        let pairs = |sql: &str| -> Result<Vec<(String, u64)>> {
            let mut stmt = conn.prepare(sql).map_err(db_err)?;
            let rows = stmt
                .query_map(params![scope.0, scope.1], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))
                })
                .map_err(db_err)?;
            rows.collect::<std::result::Result<_, _>>().map_err(db_err)
        };

        let mut stmt = conn
            .prepare(
                "SELECT l.graded_at, l.correct FROM review_logs l
                 JOIN mistakes m ON m.id = l.mistake_id
                 WHERE l.graded_at >= ?1 AND l.graded_at <= ?2
                   AND m.account_id = ?3 AND m.term_id = ?4",
            )
            .map_err(db_err)?;
        let logs: Vec<(String, i64)> = stmt
            .query_map(
                params![from.to_rfc3339(), to.to_rfc3339(), scope.0, scope.1],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)),
            )
            .map_err(db_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(db_err)?;

        let mut weeks: std::collections::BTreeMap<String, (u64, u64)> = Default::default();
        for (graded, correct) in logs {
            let dt = parse_dt(&graded)?;
            let monday =
                dt.date_naive() - Duration::days(dt.weekday().num_days_from_monday() as i64);
            let entry = weeks
                .entry(monday.format("%Y-%m-%dT00:00:00Z").to_string())
                .or_default();
            entry.0 += 1;
            if correct != 0 {
                entry.1 += 1;
            }
        }

        Ok(StatsRaw {
            total: scalar("SELECT COUNT(*) FROM mistakes WHERE account_id=?1 AND term_id=?2")?,
            mastered: scalar(
                "SELECT COUNT(*) FROM review_state s JOIN mistakes m ON m.id = s.mistake_id
                 WHERE s.phase = 'mastered' AND m.account_id=?1 AND m.term_id=?2",
            )?,
            by_subject: pairs(
                "SELECT subject, COUNT(*) FROM mistakes
                 WHERE account_id=?1 AND term_id=?2 GROUP BY subject",
            )?,
            by_error_kind: pairs(
                "SELECT error_kind, COUNT(*) FROM mistakes
                 WHERE account_id=?1 AND term_id=?2 GROUP BY error_kind",
            )?,
            tag_counts: pairs(
                "SELECT t.tag, COUNT(*) FROM tags t JOIN mistakes m ON m.id = t.mistake_id
                 WHERE m.account_id=?1 AND m.term_id=?2 GROUP BY t.tag",
            )?,
            tag_mastered: pairs(
                "SELECT t.tag, COUNT(*) FROM tags t
                 JOIN mistakes m ON m.id = t.mistake_id
                 JOIN review_state s ON s.mistake_id = t.mistake_id
                 WHERE s.phase = 'mastered' AND m.account_id=?1 AND m.term_id=?2 GROUP BY t.tag",
            )?,
            weekly: weeks.into_iter().map(|(k, (r, c))| (k, r, c)).collect(),
        })
    }

    fn export_all(&self) -> Result<Vec<Mistake>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let ids: Vec<String> = conn
            .prepare("SELECT id FROM mistakes WHERE account_id=?1 AND term_id=?2 ORDER BY created_at, id")
            .map_err(db_err)?
            .query_map(params![scope.0, scope.1], |r| r.get::<_, String>(0))
            .map_err(db_err)?
            .collect::<std::result::Result<_, _>>()
            .map_err(db_err)?;
        ids.iter()
            .map(|mid| load_mistake(&conn, mid, &scope).and_then(|m| m.ok_or(AppError::NotFound)))
            .collect()
    }

    fn list_knowledge_points(&self) -> Result<Vec<KnowledgePoint>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, parent_id, sort_order FROM knowledge_points
                 WHERE account_id=?1 AND term_id=?2 ORDER BY sort_order, name, id",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![scope.0, scope.1], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, i32>(3)?,
                ))
            })
            .map_err(db_err)?;
        rows.map(|row| {
            let (id, name, parent_id, sort_order) = row.map_err(db_err)?;
            Ok(KnowledgePoint {
                id: parse_uuid(&id)?,
                name,
                parent_id: parent_id.map(|s| parse_uuid(&s)).transpose()?,
                sort_order,
            })
        })
        .collect()
    }

    fn create_knowledge_point(&self, input: &KnowledgePointInput) -> Result<KnowledgePoint> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let parent_id = self.check_parent(&conn, &scope, input.parent_id, None)?;
        let id = Uuid::new_v4();
        conn.execute(
            "INSERT INTO knowledge_points (id, account_id, term_id, name, parent_id, sort_order)
             VALUES (?1,?2,?3,?4,?5,?6)",
            params![
                id.to_string(),
                scope.0,
                scope.1,
                input.name,
                parent_id.as_ref().map(|p| p.to_string()),
                input.sort_order
            ],
        )
        .map_err(db_err)?;
        Ok(KnowledgePoint {
            id,
            name: input.name.clone(),
            parent_id,
            sort_order: input.sort_order,
        })
    }

    fn update_knowledge_point(
        &self,
        id: Uuid,
        input: &KnowledgePointInput,
    ) -> Result<KnowledgePoint> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let id_str = id.to_string();
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM knowledge_points WHERE id=?1 AND account_id=?2 AND term_id=?3",
                params![id_str, scope.0, scope.1],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if exists == 0 {
            return Err(AppError::NotFound);
        }
        let parent_id = self.check_parent(&conn, &scope, input.parent_id, Some(id))?;
        conn.execute(
            "UPDATE knowledge_points SET name=?1, parent_id=?2, sort_order=?3
             WHERE id=?4 AND account_id=?5 AND term_id=?6",
            params![
                input.name,
                parent_id.as_ref().map(|p| p.to_string()),
                input.sort_order,
                id_str,
                scope.0,
                scope.1
            ],
        )
        .map_err(db_err)?;
        Ok(KnowledgePoint {
            id,
            name: input.name.clone(),
            parent_id,
            sort_order: input.sort_order,
        })
    }

    fn delete_knowledge_point(&self, id: Uuid) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let affected = conn
            .execute(
                "DELETE FROM knowledge_points WHERE id=?1 AND account_id=?2 AND term_id=?3",
                params![id.to_string(), scope.0, scope.1],
            )
            .map_err(db_err)?;
        if affected == 0 {
            return Err(AppError::NotFound);
        }
        Ok(())
    }

    fn set_mistake_knowledge_points(&self, mistake_id: Uuid, point_ids: &[Uuid]) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mid = mistake_id.to_string();
        let belongs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM mistakes WHERE id=?1 AND account_id=?2 AND term_id=?3",
                params![mid, scope.0, scope.1],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if belongs == 0 {
            return Err(AppError::NotFound);
        }
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        tx.execute(
            "DELETE FROM mistake_knowledge_points WHERE mistake_id=?1",
            params![mid],
        )
        .map_err(db_err)?;
        let mut stmt = tx
            .prepare("INSERT OR IGNORE INTO mistake_knowledge_points (mistake_id, point_id) VALUES (?1, ?2)")
            .map_err(db_err)?;
        for pid in point_ids {
            stmt.execute(params![mid, pid.to_string()])
                .map_err(db_err)?;
        }
        drop(stmt);
        tx.commit().map_err(db_err)
    }

    fn knowledge_point_stats(&self) -> Result<Vec<KnowledgePointStat>> {
        let points = self.list_knowledge_points()?;
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mut stmt = conn
            .prepare(
                "SELECT mkp.point_id, COUNT(*),
                        SUM(CASE WHEN s.phase = 'mastered' THEN 1 ELSE 0 END)
                 FROM mistake_knowledge_points mkp
                 JOIN mistakes m ON m.id = mkp.mistake_id
                 LEFT JOIN review_state s ON s.mistake_id = m.id
                 WHERE m.account_id=?1 AND m.term_id=?2
                 GROUP BY mkp.point_id",
            )
            .map_err(db_err)?;
        let mut rows = stmt
            .query_map(params![scope.0, scope.1], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                ))
            })
            .map_err(db_err)?;
        let mut counts = std::collections::HashMap::new();
        for row in rows.by_ref() {
            let (pid, count, mastered) = row.map_err(db_err)?;
            counts.insert(pid, (count as u64, mastered.unwrap_or(0) as u64));
        }
        drop(rows);
        drop(stmt);

        let mut out = Vec::new();
        for point in points {
            let (count, mastered) = counts.get(&point.id.to_string()).copied().unwrap_or((0, 0));
            let rate = if count == 0 {
                0.0
            } else {
                ((mastered as f64 / count as f64) * 10000.0).round() / 100.0
            };
            out.push(KnowledgePointStat {
                point,
                count,
                mastered,
                rate,
            });
        }
        out.sort_by(|a, b| {
            a.rate
                .total_cmp(&b.rate)
                .then_with(|| b.count.cmp(&a.count))
                .then_with(|| a.point.name.cmp(&b.point.name))
        });
        Ok(out)
    }
}

impl SqliteRepo {
    fn check_parent(
        &self,
        conn: &Connection,
        scope: &(String, String),
        parent_id: Option<Uuid>,
        self_id: Option<Uuid>,
    ) -> Result<Option<Uuid>> {
        let Some(pid) = parent_id else {
            return Ok(None);
        };
        if Some(pid) == self_id {
            return Err(AppError::Validation("知识点不能把自己设为父节点".into()));
        }
        let mut current = Some(pid);
        let mut seen = std::collections::HashSet::new();
        while let Some(cur) = current {
            if Some(cur) == self_id {
                return Err(AppError::Validation("知识点父子关系存在循环".into()));
            }
            if !seen.insert(cur) {
                return Err(AppError::Validation("知识点父子关系存在循环".into()));
            }
            let parent: Option<String> = conn
                .query_row(
                    "SELECT parent_id FROM knowledge_points WHERE id=?1 AND account_id=?2 AND term_id=?3",
                    params![cur.to_string(), scope.0, scope.1],
                    |r| r.get(0),
                )
                .optional()
                .map_err(db_err)?
                .ok_or_else(|| AppError::Validation("父知识点不存在或不属于当前学期".into()))?;
            current = parent.map(|s| parse_uuid(&s)).transpose()?;
        }
        Ok(Some(pid))
    }
}

/// 错题写入时同步 tag → 根知识点，确保新库与旧库迁移口径一致。
fn sync_tag_points(
    tx: &rusqlite::Transaction<'_>,
    mid: &str,
    scope: &(String, String),
) -> Result<()> {
    tx.execute_batch(&format!(
        "INSERT OR IGNORE INTO knowledge_points (id, account_id, term_id, name, parent_id, sort_order)
         SELECT
           lower(printf('%s-%s-%s-%s-%s',
                  substr(hex(randomblob(16)), 1, 8),
                  substr(hex(randomblob(16)), 9, 4),
                  substr(hex(randomblob(16)), 13, 4),
                  substr(hex(randomblob(16)), 17, 4),
                  substr(hex(randomblob(16)), 21, 12))),
           '{}', '{}', t.tag, NULL, 0
         FROM tags t WHERE t.mistake_id = '{}' AND trim(t.tag) <> '' AND length(t.tag) <= 64;
         INSERT OR IGNORE INTO mistake_knowledge_points (mistake_id, point_id)
         SELECT m.id, kp.id FROM tags t
         JOIN mistakes m ON m.id = t.mistake_id
         JOIN knowledge_points kp
           ON kp.account_id = m.account_id AND kp.term_id = m.term_id
          AND kp.name = t.tag AND kp.parent_id IS NULL
         WHERE t.mistake_id = '{}';",
        scope.0.replace('\'', "''"),
        scope.1.replace('\'', "''"),
        mid.replace('\'', "''"),
        mid.replace('\'', "''")
    ))
    .map_err(db_err)
}

fn engine_from_str(s: &str) -> Result<OcrEngineKind> {
    match s {
        "ocrs" => Ok(OcrEngineKind::Ocrs),
        "mlkit" => Ok(OcrEngineKind::MlKit),
        "mock" => Ok(OcrEngineKind::Mock),
        other => Err(AppError::Database(format!("未知 OCR 引擎: {other}"))),
    }
}

fn engine_str(kind: OcrEngineKind) -> &'static str {
    match kind {
        OcrEngineKind::Ocrs => "ocrs",
        OcrEngineKind::MlKit => "mlkit",
        OcrEngineKind::Mock => "mock",
    }
}

fn load_run(row: &rusqlite::Row<'_>) -> std::result::Result<OcrRun, rusqlite::Error> {
    let blocks_json: String = row.get("blocks_json")?;
    let blocks: Vec<OcrBlock> = serde_json::from_str(&blocks_json).unwrap_or_default();
    Ok(OcrRun {
        id: Uuid::parse_str(&row.get::<_, String>("id")?).unwrap_or_else(|_| Uuid::nil()),
        attachment_id: Uuid::parse_str(&row.get::<_, String>("attachment_id")?)
            .unwrap_or_else(|_| Uuid::nil()),
        engine: engine_from_str(&row.get::<_, String>("engine")?).unwrap_or(OcrEngineKind::Mock),
        lang: row.get("lang")?,
        raw_text: row.get("raw_text")?,
        blocks,
        confidence: row.get("confidence")?,
        draft_json: row.get("draft_json")?,
        created_at: parse_dt(&row.get::<_, String>("created_at")?)
            .unwrap_or_else(|_| Utc.timestamp_opt(0, 0).unwrap()),
    })
}

impl mistaka_core::ports::OcrRunRepo for SqliteRepo {
    fn append(&self, run: &OcrRun) -> Result<()> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let belongs: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM attachments a
                 JOIN mistakes m ON m.id = a.mistake_id
                 WHERE a.id=?1 AND m.account_id=?2 AND m.term_id=?3",
                params![run.attachment_id.to_string(), scope.0, scope.1],
                |r| r.get(0),
            )
            .map_err(db_err)?;
        if belongs == 0 {
            return Err(AppError::NotFound);
        }
        conn.execute(
            "INSERT INTO ocr_runs
               (id, attachment_id, engine, lang, raw_text, blocks_json, confidence, draft_json, created_at)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![
                run.id.to_string(),
                run.attachment_id.to_string(),
                engine_str(run.engine),
                run.lang,
                run.raw_text,
                serde_json::to_string(&run.blocks)
                    .map_err(|e| AppError::Validation(format!("blocks 序列化失败: {e}")))?,
                run.confidence,
                run.draft_json,
                run.created_at.to_rfc3339(),
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    fn list_for_attachment(&self, attachment_id: Uuid) -> Result<Vec<OcrRun>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mut stmt = conn
            .prepare(
                "SELECT o.id, o.attachment_id, o.engine, o.lang, o.raw_text,
                        o.blocks_json, o.confidence, o.draft_json, o.created_at
                 FROM ocr_runs o
                 JOIN attachments a ON a.id = o.attachment_id
                 JOIN mistakes m ON m.id = a.mistake_id
                 WHERE o.attachment_id=?1 AND m.account_id=?2 AND m.term_id=?3
                 ORDER BY o.created_at, o.id",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(
                params![attachment_id.to_string(), scope.0, scope.1],
                load_run,
            )
            .map_err(db_err)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(db_err)
    }

    fn export_all(&self) -> Result<Vec<OcrRun>> {
        let conn = self.lock()?;
        let scope = self.scope()?;
        let mut stmt = conn
            .prepare(
                "SELECT o.id, o.attachment_id, o.engine, o.lang, o.raw_text,
                        o.blocks_json, o.confidence, o.draft_json, o.created_at
                 FROM ocr_runs o
                 JOIN attachments a ON a.id = o.attachment_id
                 JOIN mistakes m ON m.id = a.mistake_id
                 WHERE m.account_id=?1 AND m.term_id=?2
                 ORDER BY o.created_at, o.id",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![scope.0, scope.1], load_run)
            .map_err(db_err)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(db_err)
    }
}
