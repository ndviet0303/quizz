//! SM-2 scheduling (port of the reference `srs/sm2.ts`).

use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;

const RELEARN_DELAY: Duration = Duration::minutes(10);
const DEFAULT_EASE: f64 = 2.5;
const MIN_EASE: f64 = 1.3;
const MAX_INTERVAL_DAYS: i32 = 36_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rating {
    Again,
    Hard,
    Good,
    Easy,
}

impl Rating {
    fn quality(self) -> i32 {
        match self {
            Self::Again => 0,
            Self::Hard => 3,
            Self::Good => 4,
            Self::Easy => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub ease_factor: f64,
    pub interval_days: i32,
    pub repetitions: i32,
    pub lapses: i32,
    pub next_review_at: DateTime<Utc>,
    pub last_reviewed_at: Option<DateTime<Utc>>,
}

impl Progress {
    /// State of a card that has never been reviewed.
    pub fn initial(now: DateTime<Utc>) -> Self {
        Self {
            ease_factor: DEFAULT_EASE,
            interval_days: 0,
            repetitions: 0,
            lapses: 0,
            next_review_at: now,
            last_reviewed_at: None,
        }
    }
}

pub fn next_review(prev: Option<&Progress>, rating: Rating, now: DateTime<Utc>) -> Progress {
    let base = prev.cloned().unwrap_or_else(|| Progress::initial(now));
    let quality = rating.quality();

    if quality < 3 {
        return Progress {
            ease_factor: (base.ease_factor - 0.2).max(MIN_EASE),
            interval_days: 0,
            repetitions: 0,
            lapses: base.lapses.saturating_add(1),
            next_review_at: now + RELEARN_DELAY,
            last_reviewed_at: Some(now),
        };
    }

    let diff = f64::from(5 - quality);
    let ease_factor = (base.ease_factor + (0.1 - diff * (0.08 + diff * 0.02))).max(MIN_EASE);
    let base_interval = match base.repetitions {
        0 => 1,
        1 => 6,
        _ => (f64::from(base.interval_days) * ease_factor).round() as i32,
    };
    let interval_days = match rating {
        Rating::Hard => ((f64::from(base_interval) * 0.8).round() as i32).max(1),
        Rating::Easy => ((f64::from(base_interval) * 1.3).round() as i32).max(1),
        _ => base_interval,
    };
    let interval_days = interval_days.min(MAX_INTERVAL_DAYS);
    Progress {
        ease_factor,
        interval_days,
        repetitions: base.repetitions.saturating_add(1),
        lapses: base.lapses,
        next_review_at: now
            .checked_add_signed(Duration::days(i64::from(interval_days)))
            .unwrap_or(now),
        last_reviewed_at: Some(now),
    }
}

/// Unseen cards and cards at or past their review time are due.
pub fn is_due(progress: Option<&Progress>, now: DateTime<Utc>) -> bool {
    progress.is_none_or(|p| p.next_review_at <= now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> DateTime<Utc> {
        DateTime::from_timestamp(1_700_000_000, 0).unwrap()
    }
    fn day(n: i64) -> Duration {
        Duration::days(n)
    }
    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn repeated_easy_never_panics_and_caps_interval() {
        let mut p = next_review(None, Rating::Easy, t0());
        for _ in 0..25 {
            p = next_review(Some(&p), Rating::Easy, t0());
        }
        assert_eq!(p.interval_days, MAX_INTERVAL_DAYS);
    }

    #[test]
    fn initial_progress() {
        let p = Progress::initial(t0());
        assert_eq!(
            (p.ease_factor, p.interval_days, p.repetitions, p.lapses),
            (2.5, 0, 0, 0)
        );
        assert_eq!(p.next_review_at, t0());
        assert_eq!(p.last_reviewed_at, None);
    }

    #[test]
    fn good_chain_goes_1_6_scaled() {
        let now = t0();
        let first = next_review(None, Rating::Good, now);
        assert_eq!(
            (first.repetitions, first.interval_days, first.lapses),
            (1, 1, 0)
        );
        close(first.ease_factor, 2.5);
        assert_eq!(first.next_review_at, now + day(1));
        assert_eq!(first.last_reviewed_at, Some(now));

        let second = next_review(Some(&first), Rating::Good, now + day(1));
        assert_eq!((second.repetitions, second.interval_days), (2, 6));
        assert_eq!(second.next_review_at, now + day(7));

        let third = next_review(Some(&second), Rating::Good, now + day(7));
        assert_eq!((third.repetitions, third.interval_days), (3, 15));
        close(third.ease_factor, 2.5);
    }

    #[test]
    fn again_resets_and_schedules_relearn() {
        let now = t0();
        let prev = Progress {
            ease_factor: 2.5,
            interval_days: 6,
            repetitions: 2,
            lapses: 1,
            next_review_at: now,
            last_reviewed_at: None,
        };
        let next = next_review(Some(&prev), Rating::Again, now);
        assert_eq!(
            (next.repetitions, next.interval_days, next.lapses),
            (0, 0, 2)
        );
        close(next.ease_factor, 2.3);
        assert_eq!(next.next_review_at, now + Duration::minutes(10));
    }

    #[test]
    fn again_after_progress_matches_spec() {
        let now = t0();
        let prev = Progress {
            ease_factor: 2.6,
            interval_days: 15,
            repetitions: 3,
            lapses: 0,
            next_review_at: now,
            last_reviewed_at: None,
        };
        let next = next_review(Some(&prev), Rating::Again, now);
        close(next.ease_factor, 2.4);
        assert_eq!(
            (next.repetitions, next.interval_days, next.lapses),
            (0, 0, 1)
        );
    }

    #[test]
    fn ease_never_drops_below_the_floor() {
        let now = t0();
        let mut s = Progress {
            ease_factor: 1.35,
            ..Progress::initial(now)
        };
        s = next_review(Some(&s), Rating::Again, now);
        assert_eq!(s.ease_factor, 1.3);
        s = next_review(Some(&s), Rating::Again, now);
        assert_eq!(s.ease_factor, 1.3);
        s = next_review(Some(&s), Rating::Hard, now);
        assert_eq!(s.ease_factor, 1.3);
    }

    #[test]
    fn hard_scales_down() {
        let now = t0();
        let first = next_review(None, Rating::Hard, now);
        assert_eq!((first.repetitions, first.interval_days), (1, 1));
        close(first.ease_factor, 2.36);
        let second = next_review(Some(&first), Rating::Hard, now + day(1));
        assert_eq!((second.repetitions, second.interval_days), (2, 5));
        close(second.ease_factor, 2.22);
        assert_eq!(second.next_review_at, now + day(6));
    }

    #[test]
    fn easy_scales_up() {
        let now = t0();
        let first = next_review(None, Rating::Easy, now);
        assert_eq!(first.interval_days, 1);
        close(first.ease_factor, 2.6);
        let second = next_review(Some(&first), Rating::Easy, now + day(1));
        assert_eq!(second.interval_days, 8);
        close(second.ease_factor, 2.7);
        let third = next_review(Some(&second), Rating::Easy, now + day(9));
        assert_eq!((third.repetitions, third.interval_days), (3, 29));
        close(third.ease_factor, 2.8);
    }

    #[test]
    fn second_review_easy_from_spec() {
        let prev = Progress {
            ease_factor: 2.5,
            interval_days: 1,
            repetitions: 1,
            ..Progress::initial(t0())
        };
        let next = next_review(Some(&prev), Rating::Easy, t0());
        assert_eq!(next.interval_days, 8);
        close(next.ease_factor, 2.6);
    }

    #[test]
    fn due_rules() {
        let now = t0();
        assert!(is_due(None, now));
        assert!(is_due(Some(&Progress::initial(now)), now));
        assert!(is_due(
            Some(&Progress::initial(now - Duration::seconds(5))),
            now
        ));
        assert!(!is_due(
            Some(&Progress::initial(now + Duration::seconds(5))),
            now
        ));
    }
}
