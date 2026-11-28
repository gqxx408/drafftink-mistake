//! 统计口径：infra 只做 SQL 投影，排序 / 百分比 / TopN 都在这里定。

use std::str::FromStr;

use crate::{
    model::{CountItem, ErrorKind, MasteryPoint, StatsDto, Subject, TagStat},
    ports::StatsRaw,
};

fn rate(part: u64, whole: u64) -> f64 {
    if whole == 0 {
        0.0
    } else {
        (part as f64 / whole as f64 * 10000.0).round() / 100.0
    }
}

fn counts(items: Vec<(String, u64)>, label_of: impl Fn(&str) -> String) -> Vec<CountItem> {
    let mut items = items;
    items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    items
        .into_iter()
        .map(|(key, count)| CountItem {
            label: label_of(&key),
            key,
            count,
        })
        .collect()
}

/// 将 infra 的原始投影加工成跨端一致的 StatsDto。
pub fn aggregate(raw: StatsRaw, due_today: u64) -> StatsDto {
    let by_subject = counts(raw.by_subject, |key| {
        Subject::from_str(key)
            .map(|s| s.label().to_string())
            .unwrap_or_else(|_| key.to_string())
    });
    let by_error_kind = counts(raw.by_error_kind, |key| {
        ErrorKind::from_str(key)
            .map(|s| s.label().to_string())
            .unwrap_or_else(|_| key.to_string())
    });

    let mut tag_counts = raw.tag_counts;
    tag_counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let weak_tags_top10 = tag_counts
        .into_iter()
        .take(10)
        .map(|(tag, count)| {
            let mastered = raw
                .tag_mastered
                .iter()
                .find(|(t, _)| t == &tag)
                .map(|(_, n)| *n)
                .unwrap_or(0);
            TagStat {
                mastered,
                rate: rate(mastered, count),
                tag,
                count,
            }
        })
        .collect();

    let mastery_series = raw
        .weekly
        .into_iter()
        .map(|(week, reviews, correct)| MasteryPoint {
            rate: rate(correct, reviews),
            week,
            reviews,
            correct,
        })
        .collect();

    StatsDto {
        total: raw.total,
        due_today,
        mastered: raw.mastered,
        by_subject,
        by_error_kind,
        weak_tags_top10,
        mastery_series,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_and_computes_rates() {
        let raw = StatsRaw {
            total: 3,
            mastered: 1,
            by_subject: vec![("math".into(), 2), ("english".into(), 1)],
            by_error_kind: vec![("careless".into(), 3)],
            tag_counts: vec![("方程".into(), 2), ("几何".into(), 1)],
            tag_mastered: vec![("方程".into(), 1)],
            weekly: vec![("2026-11-23T00:00:00Z".into(), 4, 3)],
        };
        let dto = aggregate(raw, 1);
        assert_eq!(dto.by_subject[0].label, "数学");
        assert_eq!(dto.by_error_kind[0].label, "粗心");
        assert_eq!(dto.weak_tags_top10[0].rate, 50.0);
        assert_eq!(dto.weak_tags_top10[1].rate, 0.0);
        assert_eq!(dto.mastery_series[0].rate, 75.0);
        assert_eq!(dto.due_today, 1);
    }
}
