//! 导入与去重：纯函数 + 预览/应用 DTO。
//! 业务口径在 core 内统一，桌面/Android 只负责选文件和展示结果。

use std::{collections::HashSet, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::{
    error::{AppError, Result},
    model::{ErrorKind, Mistake, MistakeInput, Subject},
};

pub const IMPORT_SCHEMA_VERSION: u32 = 1;

/// 冲突策略：跳过、合并空字段、用导入内容替换。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ImportPolicy {
    #[default]
    Skip,
    Merge,
    Replace,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DuplicateKind {
    Exact,
    Likely,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DuplicateCandidate {
    pub existing_id: String,
    pub existing_title: String,
    pub incoming_title: String,
    pub kind: DuplicateKind,
    pub similarity: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImportPreview {
    pub total: u32,
    pub new_count: u32,
    pub duplicate_count: u32,
    pub exact_count: u32,
    pub likely_count: u32,
    pub candidates: Vec<DuplicateCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ImportResult {
    pub inserted: u32,
    pub updated: u32,
    pub skipped: u32,
    pub knowledge_points_added: u32,
    pub duplicates: Vec<DuplicateCandidate>,
}

/// 标题+题干归一化键：数学片段走 `norm_latex`，普通文本去空白/标点。
pub fn dedupe_key(title: &str, stem: &str) -> String {
    let raw = format!("{title}\n{stem}");
    if raw.contains('$') || raw.contains('\\') {
        drafftink_contracts::norm_latex(&raw)
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect()
    } else {
        normalize_plain(&raw)
    }
}

fn normalize_plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let c = match c {
            '\u{3000}' => ' ',
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(c as u32 - 0xFEE0).unwrap_or(c),
            _ => c,
        };
        if c.is_alphanumeric() || c.is_whitespace() {
            out.push(if c.is_ascii() {
                c.to_ascii_lowercase()
            } else {
                c
            });
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn bigrams(s: &str) -> HashSet<(char, char)> {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 2 {
        return chars.into_iter().map(|c| (c, '\0')).collect();
    }
    chars.windows(2).map(|w| (w[0], w[1])).collect()
}

/// 字符二元组 Jaccard 相似度；对中文题干重排/轻微错字稳健。
pub fn similarity(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let x = bigrams(a);
    let y = bigrams(b);
    let inter = x.intersection(&y).count();
    let union = x.union(&y).count();
    if union == 0 {
        0.0
    } else {
        inter as f64 / union as f64
    }
}

pub fn duplicate_kind(existing: &Mistake, incoming: &MistakeInput) -> Option<(DuplicateKind, f64)> {
    let e = dedupe_key(&existing.title, &existing.stem);
    let i = dedupe_key(&incoming.title, &incoming.stem);
    if !e.is_empty() && e == i {
        return Some((DuplicateKind::Exact, 1.0));
    }
    let sim = similarity(&e, &i);
    if sim >= 0.80 {
        Some((DuplicateKind::Likely, sim))
    } else {
        None
    }
}

pub fn build_preview(existing: &[Mistake], incoming: &[MistakeInput]) -> ImportPreview {
    let mut candidates = Vec::new();
    let mut exact = 0;
    let mut likely = 0;
    for item in incoming {
        let mut best: Option<(DuplicateKind, f64, &Mistake)> = None;
        for old in existing {
            if let Some((kind, sim)) = duplicate_kind(old, item) {
                let better = best.is_none_or(|(bk, bs, _)| {
                    (kind == DuplicateKind::Exact && bk != DuplicateKind::Exact) || sim > bs
                });
                if better {
                    best = Some((kind, sim, old));
                }
            }
        }
        if let Some((kind, sim, old)) = best {
            if kind == DuplicateKind::Exact {
                exact += 1;
            } else {
                likely += 1;
            }
            candidates.push(DuplicateCandidate {
                existing_id: old.id.to_string(),
                existing_title: old.title.clone(),
                incoming_title: item.title.clone(),
                kind,
                similarity: (sim * 10000.0).round() / 10000.0,
            });
        }
    }
    let duplicate_count = candidates.len() as u32;
    ImportPreview {
        total: incoming.len() as u32,
        new_count: incoming.len() as u32 - duplicate_count,
        duplicate_count,
        exact_count: exact,
        likely_count: likely,
        candidates,
    }
}

/// 解析版本化 JSON 快照；无 schema_version 的历史导出按 v1 处理。
pub fn parse_json_snapshot(content: &str) -> Result<Vec<MistakeInput>> {
    let value: serde_json::Value = serde_json::from_str(content)
        .map_err(|e| AppError::Validation(format!("JSON 解析失败: {e}")))?;
    let version = value
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(1);
    if version > IMPORT_SCHEMA_VERSION as u64 {
        return Err(AppError::Validation(format!(
            "不支持的快照版本 {version}，当前最高支持 {IMPORT_SCHEMA_VERSION}"
        )));
    }
    let arr = value
        .get("mistakes")
        .and_then(|v| v.as_array())
        .ok_or_else(|| AppError::Validation("JSON 缺少 mistakes 数组".into()))?;
    arr.iter().map(parse_mistake_value).collect()
}

/// 解析导出的 CSV（含 BOM、Excel 公式中和前缀）。
pub fn parse_csv(content: &str) -> Result<Vec<MistakeInput>> {
    let content = content.trim_start_matches('\u{feff}');
    let mut lines = content.lines().filter(|l| !l.trim().is_empty());
    let header = lines
        .next()
        .ok_or_else(|| AppError::Validation("CSV 为空".into()))?;
    let cols = split_csv_line(header);
    let idx = |name: &str| cols.iter().position(|c| c == name);
    if idx("title").is_none() {
        return Err(AppError::Validation("CSV 缺少 title 列".into()));
    }
    if idx("stem").is_none() {
        return Err(AppError::Validation("CSV 缺少 stem 列".into()));
    }
    let get = |row: &[String], name: &str| -> String {
        idx(name)
            .and_then(|i| row.get(i))
            .cloned()
            .unwrap_or_default()
            .trim_start_matches('\'')
            .to_string()
    };

    let mut out = Vec::new();
    for line in lines {
        let row = split_csv_line(line);
        let subject = get(&row, "subject");
        let error_kind = get(&row, "error_kind");
        let subject = if subject.is_empty() {
            Subject::Math
        } else {
            Subject::from_str(&subject).or(match subject.as_str() {
                "数学" => Ok(Subject::Math),
                "语文" => Ok(Subject::Chinese),
                "英语" => Ok(Subject::English),
                "物理" => Ok(Subject::Physics),
                "化学" => Ok(Subject::Chemistry),
                "生物" => Ok(Subject::Biology),
                _ => Ok(Subject::Other),
            })?
        };
        let error_kind = if error_kind.is_empty() {
            ErrorKind::Unknown
        } else {
            ErrorKind::from_str(&error_kind).or(match error_kind.as_str() {
                "粗心" => Ok(ErrorKind::Careless),
                "概念不清" => Ok(ErrorKind::ConceptGap),
                "计算错误" => Ok(ErrorKind::Calculation),
                "审题失误" => Ok(ErrorKind::Misread),
                _ => Ok(ErrorKind::Unknown),
            })?
        };
        let difficulty = get(&row, "difficulty")
            .parse::<u8>()
            .unwrap_or(3)
            .clamp(1, 5);
        let tags = get(&row, "tags")
            .split('|')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        out.push(MistakeInput {
            subject,
            title: get(&row, "title"),
            stem: get(&row, "stem"),
            my_answer: get(&row, "my_answer"),
            correct_answer: get(&row, "correct_answer"),
            analysis: get(&row, "analysis"),
            error_kind,
            difficulty,
            tags,
            knowledge_point_ids: vec![],
        });
    }
    Ok(out)
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    cur.push('"');
                    chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out
}

fn parse_mistake_value(v: &serde_json::Value) -> Result<MistakeInput> {
    let str_of = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let subject_str = str_of("subject");
    let subject = Subject::from_str(&subject_str).unwrap_or(Subject::Other);
    let error_kind = ErrorKind::from_str(&str_of("error_kind")).unwrap_or(ErrorKind::Unknown);
    let difficulty = v
        .get("difficulty")
        .and_then(|x| x.as_u64())
        .unwrap_or(3)
        .clamp(1, 5) as u8;
    let tags = v
        .get("tags")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|t| t.as_str())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    let knowledge_point_ids = v
        .get("knowledge_point_ids")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|s| s.as_str().and_then(|id| uuid::Uuid::parse_str(id).ok()))
                .collect()
        })
        .unwrap_or_default();
    Ok(MistakeInput {
        subject,
        title: str_of("title"),
        stem: str_of("stem"),
        my_answer: str_of("my_answer"),
        correct_answer: str_of("correct_answer"),
        analysis: str_of("analysis"),
        error_kind,
        difficulty,
        tags,
        knowledge_point_ids,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    fn sample(title: &str, stem: &str) -> MistakeInput {
        MistakeInput {
            subject: Subject::Math,
            title: title.into(),
            stem: stem.into(),
            my_answer: "".into(),
            correct_answer: "".into(),
            analysis: "".into(),
            error_kind: ErrorKind::Calculation,
            difficulty: 3,
            tags: vec![],
            knowledge_point_ids: vec![],
        }
    }

    fn existing(title: &str, stem: &str) -> Mistake {
        Mistake {
            id: Uuid::new_v4(),
            subject: Subject::Math,
            title: title.into(),
            stem: stem.into(),
            my_answer: "".into(),
            correct_answer: "".into(),
            analysis: "".into(),
            error_kind: ErrorKind::Calculation,
            difficulty: 3,
            tags: vec![],
            knowledge_point_ids: vec![],
            attachments: vec![],
            starred: false,
            created_at: Utc.with_ymd_and_hms(2026, 11, 27, 8, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 11, 27, 8, 0, 0).unwrap(),
        }
    }

    #[test]
    fn exact_duplicate_ignores_spaces_and_latex_wrapper() {
        let a = existing("解方程", r"$x+1=2$");
        let b = sample("解方程", r"$x + 1 = 2$");
        assert_eq!(duplicate_kind(&a, &b).unwrap().0, DuplicateKind::Exact);
    }

    #[test]
    fn likely_duplicate_on_minor_edit() {
        let a = existing("求一元一次方程", "已知 2x+1=5，求 x 的值并写出移项过程");
        let b = sample("求一元一次方程", "已知 2x+1=5，求 x 的值并写出移项步骤");
        assert_eq!(duplicate_kind(&a, &b).unwrap().0, DuplicateKind::Likely);
    }

    #[test]
    fn preview_counts_new_and_duplicates() {
        let old = vec![existing("甲", "1+1=2")];
        let incoming = vec![sample("甲", "1+1=2"), sample("乙", "3+4=7")];
        let p = build_preview(&old, &incoming);
        assert_eq!(p.total, 2);
        assert_eq!(p.duplicate_count, 1);
        assert_eq!(p.new_count, 1);
    }

    #[test]
    fn csv_roundtrip_and_formula_neutralization() {
        let csv = "\u{feff}id,subject,title,stem,my_answer,correct_answer,analysis,error_kind,difficulty,tags,starred,created_at,updated_at\n1,数学,\"=1+1\",\"2x+1=5\",,,\"粗心, 需要检查\",计算错误,3,代数|方程,0,2026-11-27T08:00:00Z,2026-11-27T08:00:00Z\n";
        let rows = parse_csv(csv).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "=1+1");
        assert_eq!(rows[0].tags, vec!["代数", "方程"]);
        assert_eq!(rows[0].error_kind, ErrorKind::Calculation);
    }
}
