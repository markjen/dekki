//! Rolling counters for failed invite guesses. Callers persist both buckets
//! together in a transaction and pass the clock sampled for that attempt.

use std::collections::VecDeque;

/// Rolling measurement window and lockout duration in milliseconds.
pub const HOUR_MS: u64 = 60 * 60 * 1_000;
/// Accepted failed guesses in one rolling hour for a normalized code.
pub const CODE_FAILURE_LIMIT: usize = 10;
/// Accepted failed guesses across all codes for one client IP.
pub const IP_FAILURE_LIMIT: usize = 50;

/// One bounded, durable counter bucket.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FailureWindow {
    failures: VecDeque<u64>,
    locked_until: u64,
    last_observed: u64,
}

/// Result of charging one failed guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureOutcome {
    /// Both buckets accepted the failed guess.
    Counted,
    /// At least one bucket refused. No failed guess was charged.
    RateLimited {
        /// Emit a code-lockout alert once if this flag is set.
        new_code_lock: bool,
        /// Emit an IP-lockout alert once if this flag is set.
        new_ip_lock: bool,
    },
}

impl FailureWindow {
    /// Check the committed lockout without extending its deadline.
    #[must_use]
    pub fn is_locked(&self, now_ms: u64) -> bool {
        now_ms.max(self.last_observed) < self.locked_until
    }

    fn refresh(&mut self, now_ms: u64) {
        self.last_observed = self.last_observed.max(now_ms);
        while self
            .failures
            .front()
            .is_some_and(|first| self.last_observed - first >= HOUR_MS)
        {
            self.failures.pop_front();
        }
    }

    fn lock_if_full(&mut self, limit: usize) -> bool {
        if self.is_locked(self.last_observed) || self.failures.len() < limit {
            return false;
        }
        self.locked_until = self.last_observed.saturating_add(HOUR_MS);
        true
    }
}

/// Check and update both live buckets as one decision. Use the returned
/// alert flags only after the associated write commits. An older sampled
/// timestamp cannot move either bucket's clock backwards.
pub fn record_failure(
    code: &mut FailureWindow,
    ip: &mut FailureWindow,
    now_ms: u64,
) -> FailureOutcome {
    let clock = now_ms.max(code.last_observed).max(ip.last_observed);
    code.refresh(clock);
    ip.refresh(clock);
    let new_code_lock = code.lock_if_full(CODE_FAILURE_LIMIT);
    let new_ip_lock = ip.lock_if_full(IP_FAILURE_LIMIT);
    if code.is_locked(clock) || ip.is_locked(clock) || new_code_lock || new_ip_lock {
        return FailureOutcome::RateLimited {
            new_code_lock,
            new_ip_lock,
        };
    }
    code.failures.push_back(clock);
    ip.failures.push_back(clock);
    FailureOutcome::Counted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn competing_final_failures_recheck_both_buckets() {
        // StaleCount alternative: two drafts independently see one opening.
        // Only the first commit may fill it.
        let (mut code, mut ip) = (FailureWindow::default(), FailureWindow::default());
        for _ in 0..CODE_FAILURE_LIMIT - 1 {
            assert_eq!(
                record_failure(&mut code, &mut ip, 1),
                FailureOutcome::Counted
            );
        }
        assert_eq!(
            record_failure(&mut code, &mut ip, 2),
            FailureOutcome::Counted
        );
        assert_eq!(
            record_failure(&mut code, &mut ip, 2),
            FailureOutcome::RateLimited {
                new_code_lock: true,
                new_ip_lock: false,
            }
        );
        assert_eq!(ip.failures.len(), CODE_FAILURE_LIMIT);
        assert_eq!(
            record_failure(&mut code, &mut ip, 1),
            FailureOutcome::RateLimited {
                new_code_lock: false,
                new_ip_lock: false,
            }
        );
        assert!(code.is_locked(HOUR_MS + 1));
        assert_eq!(
            record_failure(&mut code, &mut ip, HOUR_MS + 2),
            FailureOutcome::Counted
        );
    }

    #[test]
    fn ip_limit_spans_codes_and_window_rolls_at_the_exact_boundary() {
        let mut ip = FailureWindow::default();
        for _ in 0..IP_FAILURE_LIMIT {
            let mut other_code = FailureWindow::default();
            assert_eq!(
                record_failure(&mut other_code, &mut ip, 0),
                FailureOutcome::Counted
            );
        }
        let mut code = FailureWindow::default();
        assert_eq!(
            record_failure(&mut code, &mut ip, 1),
            FailureOutcome::RateLimited {
                new_code_lock: false,
                new_ip_lock: true,
            }
        );
        assert!(code.failures.is_empty());
        assert!(ip.is_locked(HOUR_MS));
        assert_eq!(
            record_failure(&mut code, &mut ip, HOUR_MS + 1),
            FailureOutcome::Counted
        );
    }

    #[test]
    fn oldest_failure_expires_even_when_the_bucket_was_full() {
        let (mut code, mut ip) = (FailureWindow::default(), FailureWindow::default());
        assert_eq!(
            record_failure(&mut code, &mut ip, 0),
            FailureOutcome::Counted
        );
        for _ in 1..CODE_FAILURE_LIMIT {
            assert_eq!(
                record_failure(&mut code, &mut ip, 1),
                FailureOutcome::Counted
            );
        }
        assert_eq!(
            record_failure(&mut code, &mut ip, HOUR_MS),
            FailureOutcome::Counted
        );
        assert_eq!(code.failures.len(), CODE_FAILURE_LIMIT);
    }
}
