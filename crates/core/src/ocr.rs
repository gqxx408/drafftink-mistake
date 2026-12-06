//! OCR 增量契约：平台只回传纯文本与版面坐标，字段切分口径留在 core。
//! 本模块是纯函数：无 IO、无时钟、无 OCR 依赖，可被 Tauri 与 UniFFI 共用。

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{AppError, Result};

/// 平台 OCR 引擎输出，跨 IPC / FFI 的唯一载体。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OcrPayload {
    pub attachment_id: Uuid,
    pub engine: OcrEngineKind,
    pub lang: String,
    pub raw_text: String,
    #[serde(default)]
    pub blocks: Vec<OcrBlock>,
    #[serde(default)]
    pub confidence: f32,
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OcrEngineKind {
    /// 纯 Rust ocrs-cjk + RTen/ONNX。
    Ocrs,
    /// Android ML Kit（bundled 中文模型）。
    MlKit,
    Mock,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OcrBlock {
    pub text: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    #[serde(default)]
    pub confidence: f32,
    #[serde(default)]
    pub line_order: u32,
}

/// 一次识别的持久化记录；raw_text 可能含隐私，禁止写日志。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OcrRun {
    pub id: Uuid,
    pub attachment_id: Uuid,
    pub engine: OcrEngineKind,
    pub lang: String,
    pub raw_text: String,
    #[serde(default)]
    pub blocks: Vec<OcrBlock>,
    #[serde(default)]
    pub confidence: f32,
    #[serde(default)]
    pub draft_json: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DraftField {
    pub value: String,
    pub source: FieldSource,
    pub confidence: f32,
    pub needs_review: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FieldSource {
    Ocr,
    User,
    Empty,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MistakeDraft {
    pub attachment_id: Uuid,
    pub title: DraftField,
    pub stem: DraftField,
    /// 永远留空：OCR 不得猜学生答案或标准答案。
    pub my_answer: DraftField,
    pub correct_answer: DraftField,
    pub analysis: DraftField,
    pub subject_hint: Option<String>,
    pub tag_hints: Vec<String>,
    pub formula_slots: Vec<FormulaSlot>,
    pub overall_confidence: f32,
    pub warnings: Vec<OcrWarning>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FormulaSlot {
    pub block_index: u32,
    pub snippet: String,
    pub placeholder: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OcrWarning {
    LowConfidence,
    EmptyResult,
    FormulaDetected,
    MultiQuestionSuspected,
    HandwritingSuspected,
}

fn empty_field() -> DraftField {
    DraftField {
        value: String::new(),
        source: FieldSource::Empty,
        confidence: 0.0,
        needs_review: true,
    }
}

fn ocr_field(value: String, confidence: f32) -> DraftField {
    DraftField {
        needs_review: confidence < 0.8,
        value,
        source: FieldSource::Ocr,
        confidence,
    }
}

/// 全角空格 / NBSP / CRLF / 连续空白统一化，软换行按行合并。
fn normalize(raw: &str) -> String {
    let replaced = raw
        .replace(['\u{3000}', '\u{00a0}'], " ")
        .replace("\r\n", "\n")
        .replace('\r', "\n");
    let mut out = String::with_capacity(replaced.len());
    let mut last_space = false;
    for ch in replaced.chars() {
        if ch == '\n' {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push('\n');
            last_space = false;
        } else if ch.is_whitespace() {
            if !last_space {
                out.push(' ');
            }
            last_space = true;
        } else {
            out.push(ch);
            last_space = false;
        }
    }
    out.trim().to_string()
}

/// 去掉题号、页码前缀；不会改动正文中的数字。
fn strip_prefix(line: &str) -> String {
    let mut s = line.trim();
    // 「第3题」「第 3 题」「第3题：」
    if s.starts_with('第') {
        let rest = s[3..].trim_start(); // 跳过 "第" 的多字节 3 字节
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            let after = rest[digits.len()..].trim_start();
            if let Some(stripped) = after.strip_prefix('题') {
                s = stripped.trim_start_matches(['：', ':', '.', '、', ' ']);
            }
        }
    }
    // 「1.」「1、」「(1)」「（1）」「1)」
    let bytes = s.as_bytes();
    if bytes.first().is_some_and(|b| b.is_ascii_digit()) {
        let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        let after = &s[digits.len()..];
        if let Some(mark) = after.chars().next() {
            if matches!(mark, '.' | '、' | '．' | ')' | '）' | '：' | ':') {
                // 全角标点占多个字节：按字符长度切，不能写死 [1..]。
                s = after[mark.len_utf8()..].trim_start();
            }
        }
    } else if s.starts_with('（') || s.starts_with('(') {
        let wide = s.starts_with('（');
        let close = if wide { '）' } else { ')' };
        let rest = &s[if wide { 3 } else { 1 }..];
        if let Some(pos) = rest.find(close) {
            let inside = &rest[..pos];
            if !inside.is_empty() && inside.chars().all(|c| c.is_ascii_digit()) {
                s = rest[pos + close.len_utf8()..].trim_start();
            }
        }
    }
    s.trim().to_string()
}

fn is_page_number(line: &str) -> bool {
    let t = line.trim();
    if t.is_empty() || t.len() > 6 {
        return false;
    }
    t.chars()
        .all(|c| c.is_ascii_digit() || c == '-' || c == '—' || c == ' ')
        && t.chars().any(|c| c.is_ascii_digit())
}

fn count_number_prefixes(lines: &[String]) -> usize {
    lines
        .iter()
        .filter(|line| {
            let t = line.trim();
            t.starts_with('（')
                || t.starts_with('(')
                || t.chars().next().is_some_and(|c| c.is_ascii_digit()) && t.contains('.')
        })
        .count()
}

fn looks_like_formula(line: &str) -> bool {
    let signs = ['√', '∫', '∑', '^', '_', '½', '²', '³'];
    if line.chars().any(|c| signs.contains(&c)) {
        return true;
    }
    // 简分数：3/4、(2x+1)/3；分数线常被 OCR 读成 / 或散落横杠。
    let chars: Vec<char> = line.chars().collect();
    for i in 0..chars.len() {
        if chars[i] == '/'
            && i > 0
            && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit()
            && chars[i + 1].is_ascii_digit()
        {
            return true;
        }
    }
    false
}

fn lines_from_payload(p: &OcrPayload) -> Vec<String> {
    let raw = normalize(&p.raw_text);
    if !raw.is_empty() {
        return raw
            .split('\n')
            .map(strip_prefix)
            .filter(|line| !line.is_empty() && !is_page_number(line))
            .collect();
    }
    // 无 raw_text 时回退到 blocks：按 line_order / y / x 排序后聚合成行。
    let mut blocks = p.blocks.clone();
    blocks.sort_by_key(|b| (b.line_order, b.y, b.x));
    let mut lines: Vec<String> = Vec::new();
    let mut current_key = (u32::MAX, i32::MAX);
    for block in blocks {
        let key = (block.line_order, block.y / 8);
        if key != current_key {
            lines.push(String::new());
            current_key = key;
        }
        let text = strip_prefix(&block.text);
        if text.is_empty() {
            continue;
        }
        if let Some(last) = lines.last_mut() {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(&text);
        }
    }
    lines.into_iter().filter(|l| !l.is_empty()).collect()
}

fn subject_hint(lines: &[String]) -> Option<String> {
    let text = lines.join(" ");
    let rules: [(&str, &str); 12] = [
        ("方程", "math"),
        ("函数", "math"),
        ("求导", "math"),
        ("几何", "math"),
        ("不等式", "math"),
        ("过去完成时", "english"),
        ("定语从句", "english"),
        ("单词", "english"),
        ("物理", "physics"),
        ("化学", "chemistry"),
        ("细胞", "biology"),
        ("古诗", "chinese"),
    ];
    rules
        .iter()
        .find(|(keyword, _)| text.contains(keyword))
        .map(|(_, subject)| (*subject).to_string())
        .or_else(|| {
            if text.contains('=') && text.chars().any(|c| matches!(c, 'x' | 'y' | 'z')) {
                Some("math".to_string())
            } else {
                None
            }
        })
}

fn tag_hints(lines: &[String]) -> Vec<String> {
    let text = lines.join(" ");
    let candidates = [
        "一元一次方程",
        "方程",
        "函数",
        "几何",
        "代数",
        "语法",
        "阅读",
        "力学",
        "有机化学",
        "古诗文",
    ];
    let mut hits: Vec<String> = candidates
        .iter()
        .filter(|tag| text.contains(**tag))
        .take(3)
        .map(|tag| (*tag).to_string())
        .collect();
    hits.dedup();
    hits
}

/// 把平台 OCR 输出解析为可校对草稿。全程无 IO、无时钟依赖。
pub fn parse_to_draft(p: OcrPayload) -> Result<MistakeDraft> {
    if p.attachment_id.is_nil() {
        return Err(AppError::Validation("attachment_id 不能为空".into()));
    }
    // 题号检测必须在 strip_prefix 之前做，否则前缀已被抹掉。
    let raw_lines: Vec<String> = p.raw_text.lines().map(|l| l.to_string()).collect();
    let raw_prefixes = count_number_prefixes(&raw_lines);
    let lines = lines_from_payload(&p);
    let mut warnings = Vec::new();
    if p.raw_text.trim().is_empty() && p.blocks.is_empty() {
        warnings.push(OcrWarning::EmptyResult);
    }
    if raw_prefixes > 1 {
        warnings.push(OcrWarning::MultiQuestionSuspected);
    }

    let mut stem_lines: Vec<String> = Vec::new();
    let mut analysis_lines: Vec<String> = Vec::new();
    let mut in_analysis = false;
    for line in lines.iter().cloned() {
        let t = line.trim_start();
        if t.starts_with("解析")
            || t.starts_with("解：")
            || t.starts_with("解:")
            || t.starts_with("反思")
        {
            in_analysis = true;
            let rest = t
                .trim_start_matches(['解', '析', '：', ':', '反', '思'])
                .trim();
            if !rest.is_empty() {
                analysis_lines.push(rest.to_string());
            }
            continue;
        }
        if in_analysis {
            analysis_lines.push(line);
        } else {
            stem_lines.push(line);
        }
    }

    let mut formula_slots = Vec::new();
    for (idx, line) in stem_lines.iter_mut().enumerate() {
        if looks_like_formula(line) {
            let snippet = line.clone();
            line.push_str(" $$?$$");
            formula_slots.push(FormulaSlot {
                block_index: idx as u32,
                snippet,
                placeholder: "$$?$$".into(),
            });
        }
    }
    if !formula_slots.is_empty() {
        warnings.push(OcrWarning::FormulaDetected);
    }

    let overall = if p.confidence > 0.0 {
        p.confidence.clamp(0.0, 1.0)
    } else if !p.blocks.is_empty() {
        let sum: f32 = p.blocks.iter().map(|b| b.confidence).sum();
        (sum / p.blocks.len() as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if overall < 0.6 {
        warnings.push(OcrWarning::LowConfidence);
    }

    let stem = stem_lines.join("\n");
    let title = stem_lines
        .iter()
        .find(|line| {
            ["求", "证明", "解方程", "填空", "计算"]
                .iter()
                .any(|k| line.contains(k))
        })
        .cloned()
        .or_else(|| stem_lines.first().cloned())
        .unwrap_or_default();
    let title = title.chars().take(24).collect::<String>();
    let analysis = analysis_lines.join("\n");

    // 低于 0.60 时不预填任何字段，只保留原文供 UI 展示。
    let fill = overall >= 0.6;
    Ok(MistakeDraft {
        attachment_id: p.attachment_id,
        title: if fill {
            ocr_field(title, overall * 0.95)
        } else {
            empty_field()
        },
        stem: if fill {
            ocr_field(stem, overall)
        } else {
            empty_field()
        },
        my_answer: empty_field(),
        correct_answer: empty_field(),
        analysis: if fill && !analysis.is_empty() {
            ocr_field(analysis, overall)
        } else {
            empty_field()
        },
        subject_hint: subject_hint(&lines),
        tag_hints: tag_hints(&lines),
        formula_slots,
        overall_confidence: overall,
        warnings,
    })
}

/// 解析 JSON 字符串，供 Tauri / UniFFI 两个桥接层共用。
pub fn parse_json(payload_json: &str) -> Result<String> {
    let payload: OcrPayload = serde_json::from_str(payload_json)
        .map_err(|e| AppError::Validation(format!("OCR payload 解析失败: {e}")))?;
    serde_json::to_string(&parse_to_draft(payload)?)
        .map_err(|e| AppError::Io(format!("草稿序列化失败: {e}")))
}

/// 校验并序列化一条 OCR 运行记录；写库由 infra 完成。
pub fn parse_run_json(run_json: &str) -> Result<OcrRun> {
    serde_json::from_str(run_json)
        .map_err(|e| AppError::Validation(format!("OCR 运行记录解析失败: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    fn payload(text: &str, confidence: f32) -> OcrPayload {
        OcrPayload {
            attachment_id: Uuid::nil(),
            engine: OcrEngineKind::Mock,
            lang: "chi_sim+eng".into(),
            raw_text: text.into(),
            blocks: vec![],
            confidence,
            captured_at: Utc.with_ymd_and_hms(2026, 11, 28, 0, 0, 0).unwrap(),
        }
    }

    #[test]
    fn rejects_empty_attachment_id() {
        assert!(parse_to_draft(payload("题目", 0.9)).is_err());
    }

    #[test]
    fn strips_number_prefix_and_merges_soft_wrap() {
        let mut p = payload("1. 已知 x\t满足 2x+1=5\n求 x 的值\n解析：移项即可", 0.92);
        p.attachment_id = Uuid::new_v4();
        let d = parse_to_draft(p).unwrap();
        assert_eq!(d.stem.value, "已知 x 满足 2x+1=5\n求 x 的值");
        assert_eq!(d.analysis.value, "移项即可");
        assert_eq!(d.subject_hint.as_deref(), Some("math"));
        assert!(!d.stem.needs_review);
    }

    #[test]
    fn answers_are_always_empty() {
        let mut p = payload("求 x: 2x+1=5 答案 x=2", 0.99);
        p.attachment_id = Uuid::new_v4();
        let d = parse_to_draft(p).unwrap();
        assert_eq!(d.my_answer.source, FieldSource::Empty);
        assert_eq!(d.correct_answer.source, FieldSource::Empty);
        assert!(d.my_answer.value.is_empty());
        assert!(d.correct_answer.value.is_empty());
    }

    #[test]
    fn low_confidence_does_not_prefill() {
        let mut p = payload("1. 求 x: 2x+1=5", 0.45);
        p.attachment_id = Uuid::new_v4();
        let d = parse_to_draft(p).unwrap();
        assert!(d.stem.value.is_empty());
        assert!(d.title.value.is_empty());
        assert!(d.warnings.contains(&OcrWarning::LowConfidence));
    }

    #[test]
    fn formula_gets_placeholder() {
        let mut p = payload("计算 3/4 + 1/2", 0.86);
        p.attachment_id = Uuid::new_v4();
        let d = parse_to_draft(p).unwrap();
        assert_eq!(d.formula_slots.len(), 1);
        assert!(d.stem.value.contains("$$?$$"));
        assert!(d.warnings.contains(&OcrWarning::FormulaDetected));
    }

    #[test]
    fn multi_question_and_empty_result_warnings() {
        let mut p = payload("（1）求 x\n（2）求 y", 0.93);
        p.attachment_id = Uuid::new_v4();
        let d = parse_to_draft(p).unwrap();
        assert!(d.warnings.contains(&OcrWarning::MultiQuestionSuspected));

        let mut empty = payload("   ", 0.0);
        empty.attachment_id = Uuid::new_v4();
        let d = parse_to_draft(empty).unwrap();
        assert!(d.warnings.contains(&OcrWarning::EmptyResult));
    }

    #[test]
    fn fullwidth_number_prefix_does_not_panic() {
        // 中文 OCR 最常见的题号格式：数字 + 全角标点，均是多字节字符。
        // 早期实现用 after[1..] 切字节，会在字符中间切分导致 panic。
        for text in ["1、已知 x 的值", "2．求 y", "3）计算 3/4", "4：证明"] {
            let mut p = payload(text, 0.9);
            p.attachment_id = Uuid::new_v4();
            let d = parse_to_draft(p).unwrap();
            assert!(!d.stem.value.is_empty(), "题号被误删: {text}");
        }
    }
}
