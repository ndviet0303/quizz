//! In-memory sliding-window rate limiter (port of the reference `rate-limit/index.ts`).

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

const MAX_TRACKED_KEYS: usize = 5_000;

#[derive(Debug, PartialEq, Eq)]
pub struct RateLimitResult {
    pub allowed: bool,
    pub retry_after_secs: u64,
}

#[derive(Default)]
pub struct RateLimiter {
    store: Mutex<HashMap<String, Vec<Instant>>>,
}

impl RateLimiter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn check(&self, key: &str, limit: usize, window: Duration) -> RateLimitResult {
        self.check_at(key, limit, window, Instant::now())
    }

    /// `check` with an explicit clock so tests can move time forward.
    pub fn check_at(
        &self,
        key: &str,
        limit: usize,
        window: Duration,
        now: Instant,
    ) -> RateLimitResult {
        if limit == 0 {
            return RateLimitResult {
                allowed: false,
                retry_after_secs: window.as_secs().max(1),
            };
        }
        let mut store = self.store.lock().unwrap_or_else(|e| e.into_inner());

        let recent: Vec<Instant> = store
            .get(key)
            .map(|v| {
                v.iter()
                    .copied()
                    .filter(|t| now.saturating_duration_since(*t) < window)
                    .collect()
            })
            .unwrap_or_default();

        if recent.len() >= limit {
            let oldest = recent[0];
            let retry = (oldest + window).saturating_duration_since(now);
            let secs = retry.as_secs() + u64::from(retry.subsec_nanos() > 0);
            store.insert(key.to_string(), recent);
            return RateLimitResult {
                allowed: false,
                retry_after_secs: secs.max(1),
            };
        }

        if !store.contains_key(key) && store.len() >= MAX_TRACKED_KEYS {
            prune(&mut store, now, window);
        }
        let mut recent = recent;
        recent.push(now);
        store.insert(key.to_string(), recent);
        RateLimitResult {
            allowed: true,
            retry_after_secs: 0,
        }
    }
}

fn prune(store: &mut HashMap<String, Vec<Instant>>, now: Instant, window: Duration) {
    store.retain(|_, v| {
        v.last()
            .is_some_and(|t| now.saturating_duration_since(*t) < window)
    });
    while store.len() >= MAX_TRACKED_KEYS {
        let oldest = store
            .iter()
            .min_by_key(|(_, v)| v.last().copied())
            .map(|(k, _)| k.clone());
        match oldest {
            Some(k) => store.remove(&k),
            None => break,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: Duration = Duration::from_secs(10);

    #[test]
    fn allows_up_to_limit_then_blocks() {
        let rl = RateLimiter::new();
        let t0 = Instant::now();
        for _ in 0..3 {
            assert!(rl.check_at("k", 3, W, t0).allowed);
        }
        let blocked = rl.check_at("k", 3, W, t0);
        assert!(!blocked.allowed);
        assert_eq!(blocked.retry_after_secs, 10);
    }

    #[test]
    fn retry_after_shrinks_as_time_passes() {
        let rl = RateLimiter::new();
        let t0 = Instant::now();
        assert!(rl.check_at("k", 2, W, t0).allowed);
        assert!(rl.check_at("k", 2, W, t0).allowed);
        let later = t0 + Duration::from_millis(3_500);
        let r = rl.check_at("k", 2, W, later);
        assert!(!r.allowed);
        assert_eq!(r.retry_after_secs, 7);
    }

    #[test]
    fn keys_are_independent() {
        let rl = RateLimiter::new();
        let t0 = Instant::now();
        assert!(rl.check_at("a", 1, W, t0).allowed);
        assert!(!rl.check_at("a", 1, W, t0).allowed);
        assert!(rl.check_at("b", 1, W, t0).allowed);
    }

    #[test]
    fn recovers_after_window() {
        let rl = RateLimiter::new();
        let w = Duration::from_secs(5);
        let t0 = Instant::now();
        assert!(rl.check_at("k", 2, w, t0).allowed);
        assert!(rl.check_at("k", 2, w, t0).allowed);
        assert!(!rl.check_at("k", 2, w, t0).allowed);
        assert!(
            !rl.check_at("k", 2, w, t0 + w - Duration::from_millis(1))
                .allowed
        );
        assert!(rl.check_at("k", 2, w, t0 + w).allowed);
        assert!(rl.check_at("k", 2, w, t0 + w).allowed);
        assert!(!rl.check_at("k", 2, w, t0 + w).allowed);
    }

    #[test]
    fn store_stays_bounded() {
        let rl = RateLimiter::new();
        let t0 = Instant::now();
        for i in 0..(MAX_TRACKED_KEYS + 50) {
            rl.check_at(&format!("k{i}"), 1, W, t0);
        }
        assert!(rl.store.lock().unwrap().len() <= MAX_TRACKED_KEYS);
    }
}
