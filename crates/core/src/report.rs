//! 纯个人学期报告：聚合口径在 core，前端只渲染，不做跨用户比较。

use chrono::{DateTime, Utc};

use crate::model::{CountItem, KnowledgePointStat, MasteryPoint, PersonalReport};

pub struct PersonalReportInput {
    pub account_name: String,
    pub term_name: String,
    pub generated_at: DateTime<Utc>,
    pub total_mistakes: u64,
    pub new_mistakes: u64,
    pub mastered: u64,
    pub due_today: u64,
    pub by_subject: Vec<CountItem>,
    pub by_error_kind: Vec<CountItem>,
    pub weak_knowledge_points: Vec<KnowledgePointStat>,
    pub weekly: Vec<MasteryPoint>,
}

fn rate(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        ((part as f64 / whole as f64) * 10000.0).round() / 100.0
    }
}

pub fn build(input: PersonalReportInput) -> PersonalReport {
    let review_count = input.weekly.iter().map(|p| p.reviews).sum();
    let correct_count = input.weekly.iter().map(|p| p.correct).sum();
    let accuracy = rate(correct_count, review_count);

    let mut suggestions = Vec::new();
    if input.due_today > 0 {
        suggestions.push(format!(
            "今日还有 {} 道题待复习，建议先完成到期任务。",
            input.due_today
        ));
    }
    if let Some(weak) = input
        .weak_knowledge_points
        .iter()
        .find(|s| s.count >= 2 && s.rate < 60.0)
    {
        suggestions.push(format!(
            "知识点「{}」掌握率 {:.0}%（{}/{}），建议针对该节点做专题练习。",
            weak.point.name, weak.rate, weak.mastered, weak.count
        ));
    }
    if let Some(kind) = input.by_error_kind.first().filter(|c| c.count >= 2) {
        suggestions.push(format!(
            "错因中「{}」最多（{} 次），重做时先检查同类失误。",
            kind.label, kind.count
        ));
    }
    if input.new_mistakes > 0 {
        suggestions.push(format!(
            "本学期还有 {} 道新题未进入复习循环，建议尽快首轮复习。",
            input.new_mistakes
        ));
    }
    if suggestions.is_empty() {
        suggestions.push("当前复习节奏稳定，继续保持每日到期清零。".to_string());
    }

    PersonalReport {
        account_name: input.account_name,
        term_name: input.term_name,
        generated_at: input.generated_at,
        total_mistakes: input.total_mistakes,
        new_mistakes: input.new_mistakes,
        mastered: input.mastered,
        due_today: input.due_today,
        review_count,
        correct_count,
        accuracy,
        by_subject: input.by_subject,
        by_error_kind: input.by_error_kind,
        weak_knowledge_points: input.weak_knowledge_points,
        weekly: input.weekly,
        suggestions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_is_personal_only_and_computes_accuracy() {
        let now = Utc::now();
        let report = build(PersonalReportInput {
            account_name: "小明".into(),
            term_name: "2026 秋季".into(),
            generated_at: now,
            total_mistakes: 3,
            new_mistakes: 1,
            mastered: 1,
            due_today: 2,
            by_subject: vec![],
            by_error_kind: vec![],
            weak_knowledge_points: vec![],
            weekly: vec![MasteryPoint {
                week: "2026-12-21T00:00:00Z".into(),
                reviews: 4,
                correct: 3,
                rate: 75.0,
            }],
        });
        assert_eq!(report.accuracy, 75.0);
        assert_eq!(report.review_count, 4);
        assert!(report
            .suggestions
            .iter()
            .any(|s| s.contains("今日还有 2 道")));
        assert!(report.suggestions.iter().any(|s| s.contains("新题")));
    }
}
