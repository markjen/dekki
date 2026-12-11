//! Presence timeouts (#75, `spec/Presence.tla`): a member is shown Away
//! after [`AWAY_THRESHOLD_MS`] with no authenticated activity (owner
//! decision, Dec 7 2026), and any authenticated activity clears it.
//! Away also drives lifecycle presence (#87, `spec/PresenceLeadership.tla`):
//! a delivered Away sweep disconnects the member for leadership and the
//! seating connected-rail check, and activity reconnects them. Away
//! still never retires, seats or unseats anyone, and never skips a turn.
//!
//! A sweep snapshots idle candidates and delivers the marking later, so
//! delivery rechecks last-seen at delivery time: a member who acted
//! between the snapshot and the delivery is not marked Away (the model's
//! `Recheck`; `spec/alternatives/PresenceNoRecheck.cfg` breaks
//! `AwayOnlyIfIdle` without it).

use std::collections::{BTreeMap, BTreeSet};

use crate::lifecycle::MemberId;

/// Idle time after which a member is shown Away: 60 seconds.
pub const AWAY_THRESHOLD_MS: u64 = 60_000;

/// Last authenticated activity per member, plus the delivered Away marks.
///
/// The service records activity on every authenticated request and runs
/// [`PresenceTracker::begin_sweep`] / [`PresenceTracker::deliver_sweep`]
/// on its presence cadence; views read [`PresenceTracker::is_away`].
/// Times are Unix milliseconds from the caller's clock. A member with no
/// recorded activity is never Away: they have not been seen yet, which
/// join/connect handling owns, not the timeout.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceTracker {
    last_seen_ms: BTreeMap<MemberId, u64>,
    away: BTreeSet<MemberId>,
}

impl PresenceTracker {
    /// An empty tracker: nobody seen, nobody Away.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record authenticated activity (`Activity` in the model): refreshes
    /// last-seen and clears any Away mark at once. Out-of-order deliveries
    /// never move last-seen backwards.
    pub fn record_activity(&mut self, member: MemberId, now_ms: u64) {
        let seen = self.last_seen_ms.entry(member).or_insert(now_ms);
        *seen = (*seen).max(now_ms);
        self.away.remove(&member);
    }

    /// Whether the member is currently marked Away. The mark only changes
    /// on activity or sweep delivery, matching the model.
    #[must_use]
    pub fn is_away(&self, member: MemberId) -> bool {
        self.away.contains(&member)
    }

    /// Every member currently marked Away, in member order.
    pub fn away_members(&self) -> impl Iterator<Item = MemberId> + '_ {
        self.away.iter().copied()
    }

    /// Snapshot the members idle at `now_ms` (`BeginSweep`). The snapshot
    /// is only a candidate list; [`Self::deliver_sweep`] rechecks it.
    #[must_use]
    pub fn begin_sweep(&self, now_ms: u64) -> Vec<MemberId> {
        self.last_seen_ms
            .iter()
            .filter(|(_, seen)| now_ms.saturating_sub(**seen) >= AWAY_THRESHOLD_MS)
            .map(|(member, _)| *member)
            .collect()
    }

    /// Deliver a sweep snapshot (`DeliverSweep` with the recheck): marks
    /// exactly the candidates still idle at `now_ms`, clearing marks for
    /// everyone else. Returns the newly marked members.
    pub fn deliver_sweep(&mut self, candidates: &[MemberId], now_ms: u64) -> Vec<MemberId> {
        let marked: BTreeSet<MemberId> = candidates
            .iter()
            .copied()
            .filter(|member| {
                self.last_seen_ms
                    .get(member)
                    .is_some_and(|seen| now_ms.saturating_sub(*seen) >= AWAY_THRESHOLD_MS)
            })
            .collect();
        let newly: Vec<MemberId> = marked.difference(&self.away).copied().collect();
        self.away = marked;
        newly
    }

    /// Every member with recorded activity, in member order. The
    /// service uses this to forget members the lifecycle retired.
    pub fn seen_members(&self) -> impl Iterator<Item = MemberId> + '_ {
        self.last_seen_ms.keys().copied()
    }

    /// Forget a member entirely (retirement): drops last-seen and any
    /// Away mark so a later member reusing the ID starts unseen.
    pub fn forget(&mut self, member: MemberId) {
        self.last_seen_ms.remove(&member);
        self.away.remove(&member);
    }

    /// The tracker's current evidence, for the lifecycle presence sync
    /// (#87): who has been seen, and who is Away with the last-seen
    /// time that started this Away episode. The caller records the
    /// actor's activity and delivers a sweep first, so the actor is
    /// seen and never Away in their own snapshot.
    #[must_use]
    pub fn snapshot(&self) -> PresenceSnapshot {
        PresenceSnapshot {
            seen: self.last_seen_ms.keys().copied().collect(),
            away: self
                .away
                .iter()
                .filter_map(|member| self.last_seen_ms.get(member).map(|seen| (*member, *seen)))
                .collect(),
        }
    }
}

/// One presence snapshot: the evidence a lifecycle sync may act on
/// (`spec/PresenceLeadership.tla`). Only evidence moves anyone — Away
/// disconnects, seen-and-not-Away connects, and a member in neither
/// set (never seen by this process) keeps their durable presence
/// status, so a restart does not resurrect an Away owner as leader.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PresenceSnapshot {
    /// Members with recorded authenticated activity.
    pub seen: BTreeSet<MemberId>,
    /// Away members, with the last-seen time (Unix milliseconds) that
    /// started the current Away episode. The episode start is stable
    /// while the member stays Away, so a leader pick derived from it
    /// agrees between the view projection and the commit re-check and
    /// re-draws on a later episode.
    pub away: BTreeMap<MemberId, u64>,
}

impl PresenceSnapshot {
    /// The Away members, without their episode starts.
    #[must_use]
    pub fn away_members(&self) -> BTreeSet<MemberId> {
        self.away.keys().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{AWAY_THRESHOLD_MS, PresenceTracker};
    use crate::lifecycle::MemberId;

    const ALICE: MemberId = MemberId(1);
    const BOB: MemberId = MemberId(2);

    #[test]
    fn away_after_sixty_seconds_idle_not_before() {
        let mut tracker = PresenceTracker::new();
        tracker.record_activity(ALICE, 1_000);
        let just_before = tracker.begin_sweep(1_000 + AWAY_THRESHOLD_MS - 1);
        assert!(just_before.is_empty());
        let candidates = tracker.begin_sweep(1_000 + AWAY_THRESHOLD_MS);
        assert_eq!(candidates, vec![ALICE]);
        let newly = tracker.deliver_sweep(&candidates, 1_000 + AWAY_THRESHOLD_MS);
        assert_eq!(newly, vec![ALICE]);
        assert!(tracker.is_away(ALICE));
        assert!(!tracker.is_away(BOB), "never-seen members are not Away");
    }

    #[test]
    fn activity_clears_away_at_once() {
        let mut tracker = PresenceTracker::new();
        tracker.record_activity(ALICE, 0);
        let candidates = tracker.begin_sweep(AWAY_THRESHOLD_MS);
        tracker.deliver_sweep(&candidates, AWAY_THRESHOLD_MS);
        assert!(tracker.is_away(ALICE));
        tracker.record_activity(ALICE, AWAY_THRESHOLD_MS + 1);
        assert!(!tracker.is_away(ALICE));
    }

    /// Counterexample replay for `PresenceNoRecheck`: the sweep snapshots
    /// Alice idle, she acts, then the stale snapshot is delivered. Without
    /// the delivery recheck she would be marked Away while recently
    /// active, breaking `AwayOnlyIfIdle`.
    #[test]
    fn stale_sweep_delivery_rechecks_last_seen() {
        let mut tracker = PresenceTracker::new();
        tracker.record_activity(ALICE, 0);
        tracker.record_activity(BOB, 0);
        let candidates = tracker.begin_sweep(AWAY_THRESHOLD_MS);
        assert_eq!(candidates, vec![ALICE, BOB]);
        // Alice acts between the snapshot and the delivery.
        tracker.record_activity(ALICE, AWAY_THRESHOLD_MS + 5_000);
        let newly = tracker.deliver_sweep(&candidates, AWAY_THRESHOLD_MS + 6_000);
        assert_eq!(newly, vec![BOB]);
        assert!(!tracker.is_away(ALICE), "recently active, never Away");
        assert!(tracker.is_away(BOB));
    }

    #[test]
    fn duplicate_delivery_is_idempotent() {
        let mut tracker = PresenceTracker::new();
        tracker.record_activity(ALICE, 0);
        let candidates = tracker.begin_sweep(AWAY_THRESHOLD_MS);
        assert_eq!(
            tracker.deliver_sweep(&candidates, AWAY_THRESHOLD_MS),
            vec![ALICE]
        );
        assert!(
            tracker
                .deliver_sweep(&candidates, AWAY_THRESHOLD_MS + 1)
                .is_empty(),
            "second delivery marks nobody new"
        );
        assert!(tracker.is_away(ALICE));
    }

    #[test]
    fn out_of_order_activity_never_moves_last_seen_backwards() {
        let mut tracker = PresenceTracker::new();
        tracker.record_activity(ALICE, 100_000);
        tracker.record_activity(ALICE, 50_000);
        assert!(
            tracker
                .begin_sweep(100_000 + AWAY_THRESHOLD_MS - 1)
                .is_empty()
        );
    }

    /// Seeded random walk over activity / sweep / time steps, checking
    /// `AwayOnlyIfIdle` after every step (the model's invariant).
    #[test]
    fn random_walk_keeps_away_only_if_idle() {
        let members = [ALICE, BOB, MemberId(3)];
        let mut tracker = PresenceTracker::new();
        let mut now_ms = 0_u64;
        let mut pending: Option<Vec<MemberId>> = None;
        // xorshift64*, fixed seed: deterministic across runs.
        let mut state = 0x9E37_79B9_7F4A_7C15_u64;
        let mut next = move || {
            state ^= state >> 12;
            state ^= state << 25;
            state ^= state >> 27;
            state.wrapping_mul(0x2545_F491_4F6C_DD1D)
        };
        for _ in 0..2_000 {
            match next() % 4 {
                0 => now_ms += next() % 30_000,
                1 => {
                    let member = members[(next() % 3) as usize];
                    tracker.record_activity(member, now_ms);
                }
                2 => pending = Some(tracker.begin_sweep(now_ms)),
                _ => {
                    if let Some(candidates) = pending.take() {
                        tracker.deliver_sweep(&candidates, now_ms);
                    }
                }
            }
            for member in tracker.away_members() {
                assert!(
                    tracker.begin_sweep(now_ms).contains(&member),
                    "member {member:?} Away but not idle at {now_ms}"
                );
            }
        }
    }
}
