//! SM-2 简化变体：纯函数，无 I/O；两端调用同一份实现。

use chrono::{DateTime, Duration, Utc};

use crate::{
    model::{Grade, Phase, ReviewState},
    ports::Clock,
};

pub use crate::ports::{FakeClock, SystemClock};

/// 重做判分。给定同一份 state / grade / now，PC 与 Android 得到逐字节相同的 due_at。
pub fn schedule(mut s: ReviewState, g: Grade, clock: &(impl Clock + ?Sized)) -> ReviewState {
    let now = clock.now();

    let due_at: DateTime<Utc> = match g {
        Grade::Again => {
            s.lapses += 1;
            s.repetitions = 0;
            s.interval_days = 0;
            s.ease_factor = (s.ease_factor - 0.20).max(1.3);
            s.phase = Phase::Lapsed;
            now + Duration::minutes(10)
        }
        Grade::Hard => {
            s.ease_factor = (s.ease_factor - 0.15).max(1.3);
            s.interval_days = ((s.interval_days as f32 * 1.2).round() as u32).max(1);
            s.repetitions += 1;
            s.phase = Phase::Reviewing;
            now + Duration::days(s.interval_days as i64)
        }
        Grade::Good | Grade::Easy => {
            let bonus = if matches!(g, Grade::Easy) { 0.15 } else { 0.0 };
            s.ease_factor = (s.ease_factor + bonus).min(3.0);
            s.interval_days = match s.repetitions {
                0 => 1,
                1 => 3,
                n => ((s.interval_days as f32 * s.ease_factor).round() as u32).max(n + 1),
            };
            s.repetitions += 1;
            s.phase = if s.interval_days >= 30 && s.repetitions >= 5 {
                Phase::Mastered
            } else {
                Phase::Reviewing
            };
            now + Duration::days(s.interval_days as i64)
        }
    };

    s.due_at = due_at;
    s.last_reviewed_at = Some(now);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ReviewLog;
    use chrono::TimeZone;
    use uuid::Uuid;

    fn state() -> ReviewState {
        ReviewState::new(
            Uuid::nil(),
            Utc.with_ymd_and_hms(2026, 11, 27, 8, 0, 0).unwrap(),
        )
    }

    fn at(y: i32, m: u32, d: u32, h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, 0, 0).unwrap()
    }

    #[test]
    fn good_first_review_due_next_day() {
        let clock = FakeClock {
            fixed: at(2026, 11, 27, 8),
        };
        let out = schedule(state(), Grade::Good, &clock);
        assert_eq!(out.phase, Phase::Reviewing);
        assert_eq!(out.interval_days, 1);
        assert_eq!(out.repetitions, 1);
        assert_eq!(out.due_at, at(2026, 11, 28, 8));
        assert_eq!(out.last_reviewed_at, Some(clock.fixed));
    }

    #[test]
    fn good_second_review_uses_three_day_ladder() {
        let clock = FakeClock {
            fixed: at(2026, 11, 28, 8),
        };
        let mut s = state();
        s.repetitions = 1;
        s.phase = Phase::Reviewing;
        let out = schedule(s, Grade::Good, &clock);
        assert_eq!(out.interval_days, 3);
        assert_eq!(out.due_at, at(2026, 12, 1, 8));
    }

    #[test]
    fn again_resets_and_due_in_ten_minutes() {
        let clock = FakeClock {
            fixed: at(2026, 11, 27, 8),
        };
        let mut s = state();
        s.phase = Phase::Mastered;
        s.repetitions = 7;
        s.interval_days = 60;
        let out = schedule(s, Grade::Again, &clock);
        assert_eq!(out.phase, Phase::Lapsed);
        assert_eq!(out.repetitions, 0);
        assert_eq!(out.interval_days, 0);
        assert_eq!(out.lapses, 1);
        assert!((out.ease_factor - 2.3).abs() < 1e-5);
        assert_eq!(out.due_at, clock.fixed + Duration::minutes(10));
    }

    #[test]
    fn easy_adds_bonus_and_hard_shrinks_ease() {
        let clock = FakeClock {
            fixed: at(2026, 11, 27, 8),
        };
        let easy = schedule(state(), Grade::Easy, &clock);
        assert!((easy.ease_factor - 2.65).abs() < 1e-5);
        let mut s = state();
        s.interval_days = 10;
        let hard = schedule(s, Grade::Hard, &clock);
        assert_eq!(hard.interval_days, 12);
        assert!((hard.ease_factor - 2.35).abs() < 1e-5);
    }

    #[test]
    fn ease_factor_never_goes_below_1_3() {
        let clock = FakeClock {
            fixed: at(2026, 11, 27, 8),
        };
        let mut s = state();
        s.ease_factor = 1.3;
        let out = schedule(s, Grade::Again, &clock);
        assert!((out.ease_factor - 1.3).abs() < 1e-5);
    }

    #[test]
    fn stable_schedule_enters_mastered() {
        let clock = FakeClock {
            fixed: at(2026, 11, 27, 8),
        };
        let mut s = state();
        s.repetitions = 4;
        s.interval_days = 25;
        let out = schedule(s, Grade::Good, &clock);
        assert_eq!(out.phase, Phase::Mastered);
        assert!(out.interval_days >= 30);
        // ReviewLog 的 correct 口径与 grade 保持一致。
        assert!(
            ReviewLog {
                id: Uuid::nil(),
                mistake_id: Uuid::nil(),
                graded_at: clock.now(),
                grade: Grade::Good,
                correct: Grade::Good.is_correct(),
                elapsed_ms: 0,
                grade_source: Default::default(),
            }
            .correct
        );
    }
}
