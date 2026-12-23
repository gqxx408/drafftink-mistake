//! 导出格式：JSON 为完整快照，CSV 为表格视图（含 BOM，Excel 直接打开不乱码）。

use serde::Serialize;

use crate::{
    error::{AppError, Result},
    model::{KnowledgePoint, Mistake},
    ocr::OcrRun,
};

pub const EXPORT_SCHEMA_VERSION: u32 = 1;

/// 完整快照：OCR 文本与 blobs/ 一起备份，恢复后才能重跑识别。
#[derive(Debug, Serialize)]
pub struct ExportSnapshot<'a> {
    pub schema_version: u32,
    pub mistakes: &'a [Mistake],
    pub ocr_runs: &'a [OcrRun],
    pub knowledge_points: &'a [KnowledgePoint],
}

pub fn to_json(
    mistakes: &[Mistake],
    ocr_runs: &[OcrRun],
    knowledge_points: &[KnowledgePoint],
) -> Result<String> {
    serde_json::to_string_pretty(&ExportSnapshot {
        schema_version: EXPORT_SCHEMA_VERSION,
        mistakes,
        ocr_runs,
        knowledge_points,
    })
    .map_err(|e| AppError::Io(format!("JSON 序列化失败: {e}")))
}

fn csv_cell(s: &str) -> String {
    // 防止 CSV/Excel 公式注入：题干等字段是用户输入，以 = + - @ 开头会被
    // 表格软件当作公式执行。前置单引号使其按文本处理。
    let neutralized = if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{s}")
    } else {
        s.to_string()
    };
    if neutralized.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", neutralized.replace('"', "\"\""))
    } else {
        neutralized
    }
}

pub fn to_csv(mistakes: &[Mistake]) -> String {
    let mut out = String::from("\u{feff}");
    out.push_str("id,subject,title,stem,my_answer,correct_answer,analysis,error_kind,difficulty,tags,starred,created_at,updated_at\n");
    for m in mistakes {
        let row = [
            m.id.to_string(),
            m.subject.label().to_string(),
            m.title.clone(),
            m.stem.clone(),
            m.my_answer.clone(),
            m.correct_answer.clone(),
            m.analysis.clone(),
            m.error_kind.label().to_string(),
            m.difficulty.to_string(),
            m.tags.join("|"),
            (m.starred as u8).to_string(),
            m.created_at.to_rfc3339(),
            m.updated_at.to_rfc3339(),
        ];
        out.push_str(
            &row.iter()
                .map(|s| csv_cell(s))
                .collect::<Vec<_>>()
                .join(","),
        );
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    fn sample() -> Mistake {
        Mistake {
            id: Uuid::nil(),
            subject: Subject::Math,
            title: "一次方程".into(),
            stem: "解 x,\"y\"".into(),
            my_answer: "1".into(),
            correct_answer: "2".into(),
            analysis: "".into(),
            error_kind: ErrorKind::Calculation,
            difficulty: 3,
            tags: vec!["方程".into(), "代数".into()],
            knowledge_point_ids: vec![],
            attachments: vec![],
            starred: true,
            created_at: Utc.with_ymd_and_hms(2026, 11, 27, 8, 0, 0).unwrap(),
            updated_at: Utc.with_ymd_and_hms(2026, 11, 27, 8, 0, 0).unwrap(),
        }
    }

    #[test]
    fn csv_quotes_commas_and_quotes() {
        let csv = to_csv(&[sample()]);
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("\"解 x,\"\"y\"\"\""));
        assert!(csv.lines().count() == 2);
    }

    #[test]
    fn csv_neutralizes_formula_injection() {
        let mut m = sample();
        m.title = "=1+1".into();
        m.stem = "@SUM(A1:A9)".into();
        m.my_answer = "-2+3".into();
        let csv = to_csv(&[m]);
        assert!(csv.contains("'=1+1"), "未在公式前加单引号: {csv}");
        assert!(csv.contains("'@SUM(A1:A9)"), "未在公式前加单引号: {csv}");
        assert!(csv.contains("'-2+3"), "未在公式前加单引号: {csv}");
    }

    #[test]
    fn json_roundtrip() {
        let json = to_json(&[sample()], &[], &[]).unwrap();
        assert!(json.contains("\"schema_version\": 1"));
        let back: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(back["ocr_runs"].as_array().unwrap().is_empty());
        let mistakes: Vec<Mistake> = serde_json::from_value(back["mistakes"].clone()).unwrap();
        assert_eq!(mistakes[0].tags, vec!["方程", "代数"]);
    }
}
