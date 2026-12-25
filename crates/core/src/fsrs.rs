//! FSRS-like 影子调度：只维护稳定性/难度/可提取概率，不替换默认 SM-2 排期。
//! 纯函数，无 IO；待历史日志回放证明优于 SM-2 后再考虑切换默认。

use chrono::{DateTime, Duration, Utc};

use crate::{
    model::{Grade, ReviewState},
    ports::Clock,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FsrsConfig {
    pub target_retention: f64,
    pub max_interval_days: u32,
}

impl Default for FsrsConfig {
    fn default() -> Self {
        Self {
            target_retention: 0.9,
            max_interval_days: 365,
        }
    }
}

impl FsrsConfig {
    pub fn validate(&self) -> crate::Result<()> {
        if !(0.7..=0.99).contains(&self.target_retention) {
            return Err(crate::AppError::Validation(
                "目标保留率需在 0.70~0.99 之间".into(),
            ));
        }
        if self.max_interval_days < 1 || self.max_interval_days > 3650 {
            return Err(crate::AppError::Validation(
                "最大间隔需在 1~3650 天之间".into(),
            ));
        }
        Ok(())
    }
}

/// 初始稳定性：让首次 Good 在目标保留率下约等于 1 天。
pub fn initial_stability(config: &FsrsConfig) -> f64 {
    1.0 / (-config.target_retention.ln())
}

/// 指数遗忘曲线：R = exp(-elapsed / stability)。
pub fn retrievability(stability_days: f64, elapsed_days: f64) -> f64 {
    if stability_days <= 0.0 || elapsed_days < 0.0 {
        return 0.0;
    }
    (-elapsed_days / stability_days).exp().clamp(0.0, 1.0)
}

fn rating(g: Grade) -> f64 {
    match g {
        Grade::Again => 1.0,
        Grade::Hard => 2.0,
        Grade::Good => 3.0,
        Grade::Easy => 4.0,
    }
}

fn clamp(v: f64, lo: f64, hi: f64) -> f64 {
    v.max(lo).min(hi)
}

/// 影子更新：仅更新 fsrs_* 字段，SM-2 的 due_at / phase / ease_factor 全部保持不变。
pub fn schedule_shadow(
    mut s: ReviewState,
    grade: Grade,
    clock: &(impl Clock + ?Sized),
    config: &FsrsConfig,
) -> ReviewState {
    let now = clock.now();
    let elapsed_days = s
        .last_reviewed_at
        .map(|last| (now - last).num_seconds().max(0) as f64 / 86400.0)
        .unwrap_or(0.0);

    let stability = if s.fsrs_stability > 0.0 {
        s.fsrs_stability
    } else {
        initial_stability(config)
    };
    let predicted_r = if s.fsrs_repetitions == 0 {
        0.0
    } else {
        retrievability(stability, elapsed_days)
    };
    let difficulty = clamp(s.fsrs_difficulty + 0.35 * (3.0 - rating(grade)), 1.0, 10.0);

    let next_stability = if matches!(grade, Grade::Again) {
        clamp(0.45 * (11.0 - difficulty) / 8.0, 0.3, 30.0)
    } else {
        let mult = 1.0 + 0.28 * (rating(grade) - 1.5) * (11.0 - difficulty) / 8.0;
        let overdue_bonus = 1.0 + (1.0 - predicted_r).max(0.0) * 0.35;
        clamp(stability * mult * overdue_bonus, 0.5, 3650.0)
    };

    let interval = ((-next_stability * config.target_retention.ln()).round() as u32)
        .clamp(1, config.max_interval_days);

    s.fsrs_stability = next_stability;
    s.fsrs_difficulty = difficulty;
    s.fsrs_retrievability = predicted_r;
    s.fsrs_interval_days = interval;
    s.fsrs_repetitions = s.fsrs_repetitions.saturating_add(1);
    if matches!(grade, Grade::Again) {
        s.fsrs_lapses = s.fsrs_lapses.saturating_add(1);
    }
    // 注意：绝不修改 s.due_at / s.phase / s.ease_factor，保持 SM-2 为默认排期。
    s
}

/// 影子排期建议的下次复习时间（只读计算，不写入默认 due_at）。
pub fn shadow_due_at(s: &ReviewState, now: DateTime<Utc>) -> DateTime<Utc> {
    now + Duration::days(s.fsrs_interval_days.max(1) as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::FakeClock;
    use chrono::TimeZone;
    use uuid::Uuid;

    fn at(d: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 1, 8, 0, 0).unwrap() + Duration::days(d as i64)
    }

    #[test]
    fn retrievability_decays_with_stability() {
        assert_eq!(retrievability(10.0, 0.0), 1.0);
        assert!((retrievability(10.0, 10.0) - std::f64::consts::E.powi(-1)).abs() < 1e-6);
        assert_eq!(retrievability(0.0, 10.0), 0.0);
    }

    #[test]
    fn shadow_keeps_sm2_schedule_untouched() {
        let config = FsrsConfig::default();
        let s = ReviewState::new(Uuid::nil(), at(0));
        let sm2 = crate::srs::schedule(s.clone(), Grade::Good, &FakeClock { fixed: at(0) });
        let shadow = schedule_shadow(s.clone(), Grade::Good, &FakeClock { fixed: at(0) }, &config);
        // 影子算法绝不修改 SM-2 字段，只更新 fsrs_*。
        assert_eq!(shadow.due_at, s.due_at);
        assert_eq!(shadow.phase, s.phase);
        assert_eq!(shadow.ease_factor, s.ease_factor);
        assert_eq!(shadow.interval_days, s.interval_days);
        assert_eq!(
            shadow.due_at,
            sm2.due_at - Duration::days(sm2.interval_days as i64)
        );
        assert!(shadow.fsrs_stability > 0.0);
        assert!(shadow.fsrs_interval_days >= 1);
    }

    #[test]
    fn lapse_reduces_stability_and_increases_difficulty() {
        let config = FsrsConfig::default();
        let mut s = ReviewState::new(Uuid::nil(), at(0));
        for d in [0, 1, 3, 8] {
            s = schedule_shadow(s, Grade::Good, &FakeClock { fixed: at(d) }, &config);
        }
        let stable = s.fsrs_stability;
        let hard = s.fsrs_difficulty;
        s = schedule_shadow(s, Grade::Again, &FakeClock { fixed: at(16) }, &config);
        assert!(s.fsrs_stability < stable);
        assert!(s.fsrs_difficulty > hard);
        assert_eq!(s.fsrs_lapses, 1);
    }
}
