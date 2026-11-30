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

/// Durable encoding, version 1, all integers little-endian:
///
/// `[version: u8][locked_until: u64][last_observed: u64][count: u32][count * failure: u64]`
///
/// The encoding carries no integrity tag: a store that can rewrite it can
/// already rewrite the head it commits with, so a tampered bucket only
/// ever weakens rate limiting for the tamperer. Decoding rejects a bad
/// version, a length mismatch, an oversized bucket, or timestamps that do
/// not run in order.
const ENCODED_VERSION: u8 = 1;
/// Largest bucket a decode accepts: far above either limit, and a bound
/// against a corrupt length field allocating without end.
const MAX_STORED_FAILURES: usize = 1_024;

impl FailureWindow {
    /// Check the committed lockout without extending its deadline.
    #[must_use]
    pub fn is_locked(&self, now_ms: u64) -> bool {
        now_ms.max(self.last_observed) < self.locked_until
    }

    /// Encode this bucket for durable storage. Callers persist the bytes
    /// with the head commit that decided on them (see `index::persist_ops`).
    #[must_use]
    pub fn encode(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(21 + 8 * self.failures.len());
        bytes.push(ENCODED_VERSION);
        bytes.extend_from_slice(&self.locked_until.to_le_bytes());
        bytes.extend_from_slice(&self.last_observed.to_le_bytes());
        bytes.extend_from_slice(
            &u32::try_from(self.failures.len())
                .unwrap_or(u32::MAX)
                .to_le_bytes(),
        );
        for failure in &self.failures {
            bytes.extend_from_slice(&failure.to_le_bytes());
        }
        bytes
    }

    /// Decode a bucket written by [`FailureWindow::encode`]. Returns
    /// [`None`] for a bad version, a truncated or overlong encoding, an
    /// oversized bucket, or timestamps that do not run in order.
    #[must_use]
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (version, rest) = bytes.split_first()?;
        if *version != ENCODED_VERSION || rest.len() < 20 {
            return None;
        }
        let locked_until = u64::from_le_bytes(rest[0..8].try_into().ok()?);
        let last_observed = u64::from_le_bytes(rest[8..16].try_into().ok()?);
        let count = u32::from_le_bytes(rest[16..20].try_into().ok()?) as usize;
        if count > MAX_STORED_FAILURES || rest.len() != 20 + 8 * count {
            return None;
        }
        let mut failures = VecDeque::with_capacity(count);
        let mut previous = 0;
        for chunk in rest[20..].as_chunks::<8>().0 {
            let failure = u64::from_le_bytes(*chunk);
            if failure < previous {
                return None;
            }
            previous = failure;
            failures.push_back(failure);
        }
        Some(Self {
            failures,
            locked_until,
            last_observed,
        })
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

    #[test]
    fn buckets_round_trip_through_the_durable_encoding() {
        let (mut code, mut ip) = (FailureWindow::default(), FailureWindow::default());
        for _ in 0..CODE_FAILURE_LIMIT {
            assert_eq!(
                record_failure(&mut code, &mut ip, 7),
                FailureOutcome::Counted
            );
        }
        assert_eq!(
            record_failure(&mut code, &mut ip, 8),
            FailureOutcome::RateLimited {
                new_code_lock: true,
                new_ip_lock: false,
            }
        );
        for window in [&code, &ip] {
            let encoded = window.encode();
            let decoded = FailureWindow::decode(&encoded).expect("a window decodes");
            assert_eq!(&decoded, window);
        }
        assert_eq!(
            FailureWindow::decode(&FailureWindow::default().encode()),
            Some(FailureWindow::default())
        );
        assert!(code.is_locked(HOUR_MS));
        assert_eq!(
            FailureWindow::decode(&code.encode()).expect("locked decodes"),
            code
        );
    }

    #[test]
    fn decode_rejects_bad_versions_lengths_and_order() {
        let (mut code, mut ip) = (FailureWindow::default(), FailureWindow::default());
        assert_eq!(
            record_failure(&mut code, &mut ip, 5),
            FailureOutcome::Counted
        );
        let mut encoded = code.encode();
        assert!(FailureWindow::decode(&[]).is_none());
        assert!(FailureWindow::decode(&encoded[..10]).is_none());
        encoded.push(0);
        assert!(FailureWindow::decode(&encoded).is_none());
        let mut encoded = code.encode();
        encoded[0] = 2;
        assert!(FailureWindow::decode(&encoded).is_none());
        let mut encoded = code.encode();
        encoded[17..21].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(FailureWindow::decode(&encoded).is_none());
        let mut out_of_order = FailureWindow::default();
        out_of_order.failures.push_back(9);
        out_of_order.failures.push_back(3);
        out_of_order.last_observed = 9;
        assert!(FailureWindow::decode(&out_of_order.encode()).is_none());
    }
}
