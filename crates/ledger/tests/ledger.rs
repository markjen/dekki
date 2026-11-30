//! Tests derived from `spec/ChipLedger.tla` and `spec/LedgerCore.tla`.
//!
//! * `reference` restates the model's ledger actions over fixed arrays for
//!   members 0..3, with i128 arithmetic so it cannot overflow.
//! * Transition tests cover each operation and its refusals.
//! * `random_walk` applies seeded operations to the ledger and the
//!   reference together and checks, after every step: the same stacks,
//!   escrow, issued total and phase; `ChipConservation`; no negative or
//!   over-maximum stack; `ReceiptCorrect` (one commit entry per request in
//!   the hand, and a retry replays it); the entries are append-only and
//!   replay to the stacks; and a refused operation changes nothing.

use std::collections::BTreeMap;

use dekki_ledger::{AdjustKind, Entry, Ledger, LedgerError as E, Limits, Reason, RequestId};
use proptest::prelude::*;

const N: usize = 3;
const SESSION: u32 = 77;
const LIMITS: Limits = Limits {
    table_maximum: 12,
    ceiling: 20,
};

mod reference {
    use super::{LIMITS, N};

    #[derive(Clone, Debug, Default)]
    pub struct Ref {
        pub stack: [i128; N],
        pub known: [bool; N],
        pub in_pot: [i128; N],
        pub issued: i128,
        pub playing: bool,
        /// (member, request) -> amount, for the current hand.
        pub receipts: Vec<(usize, u64, i128)>,
    }

    fn max() -> i128 {
        i128::from(LIMITS.table_maximum)
    }

    impl Ref {
        pub fn adjust(&mut self, m: usize, delta: i128, sign_ok: bool, has_note: bool) -> bool {
            let s = self.stack[m] + delta;
            let i = self.issued + delta;
            let ok = !self.playing
                && has_note
                && delta != 0
                && sign_ok
                && s >= 0
                && (delta < 0 || s <= max())
                && (0..=i128::from(LIMITS.ceiling)).contains(&i);
            if ok {
                self.stack[m] = s;
                self.issued = i;
                self.known[m] = true;
            }
            ok
        }

        pub fn begin(&mut self) -> bool {
            let ok = !self.playing;
            if ok {
                self.playing = true;
                self.receipts.clear();
            }
            ok
        }

        /// `Some(true)` applied, `Some(false)` replayed a receipt, `None` refused.
        pub fn commit(&mut self, m: usize, amount: i128, req: u64) -> Option<bool> {
            if !self.playing {
                return None;
            }
            if let Some(&(_, _, a)) = self
                .receipts
                .iter()
                .find(|(rm, rr, _)| *rm == m && *rr == req)
            {
                return (a == amount).then_some(false);
            }
            if amount == 0 || !self.known[m] || amount > self.stack[m] {
                return None;
            }
            self.stack[m] -= amount;
            self.in_pot[m] += amount;
            self.receipts.push((m, req, amount));
            Some(true)
        }

        pub fn refund(&mut self, m: usize, amount: i128) -> bool {
            let ok = self.playing && amount != 0 && amount <= self.in_pot[m];
            if ok {
                self.in_pot[m] -= amount;
                self.stack[m] += amount;
            }
            ok
        }

        pub fn settle(&mut self, awards: &[i128; N]) -> bool {
            let pot: i128 = self.in_pot.iter().sum();
            let ok = self.playing
                && awards.iter().sum::<i128>() == pot
                && (0..N).all(|m| awards[m] == 0 || self.known[m]);
            if ok {
                for m in 0..N {
                    self.stack[m] += awards[m];
                }
                self.in_pot = [0; N];
                self.playing = false;
            }
            ok
        }
    }
}

fn ledger() -> Ledger<u32, usize> {
    Ledger::new(SESSION, LIMITS).unwrap()
}

fn funded() -> Ledger<u32, usize> {
    let mut l = ledger();
    l.adjust(0, 0, AdjustKind::Grant, 10, "buy-in").unwrap();
    l.adjust(1, 1, AdjustKind::Grant, 10, "buy-in").unwrap();
    l
}

#[test]
fn grants_corrections_and_removals_between_hands() {
    let mut l = ledger();
    let e = l
        .adjust(1, 0, AdjustKind::Grant, 8, "starting stack")
        .unwrap();
    assert_eq!((e.seq, e.amount, e.balance, e.hand), (1, 8, 8, None));
    assert_eq!(e.member, 0, "the entry is about the target member");
    assert_eq!(e.actor, Some(1), "the entry records the acting leader");
    assert_eq!(e.reason, Reason::Grant("starting stack".into()));
    l.adjust(0, 0, AdjustKind::Correction, -3, "typo").unwrap();
    l.adjust(0, 0, AdjustKind::Removal, -5, "left").unwrap();
    assert_eq!((l.stack(0), l.issued()), (0, 0));
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Removal, -1, "x"),
        Err(E::InsufficientChips)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 0, "x"),
        Err(E::ZeroAmount)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 1, "  "),
        Err(E::MissingReason)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, -1, "x"),
        Err(E::WrongSign)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Removal, 1, "x"),
        Err(E::WrongSign)
    );
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 13, "x"),
        Err(E::ExceedsTableMaximum)
    );
    l.adjust(0, 0, AdjustKind::Grant, 12, "x").unwrap();
    assert_eq!(
        l.adjust(1, 1, AdjustKind::Grant, 9, "x"),
        Err(E::ExceedsCeiling)
    );
    assert!(l.is_conserved());
}

#[test]
fn adjustments_wait_for_the_hand_to_end() {
    let mut l = funded();
    assert_eq!(l.begin_hand(), Ok(1));
    assert_eq!(l.begin_hand(), Err(E::HandInProgress));
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 1, "x"),
        Err(E::HandInProgress)
    );
}

#[test]
fn commits_escrow_chips_and_retries_replay_the_receipt() {
    let mut l = funded();
    assert_eq!(l.commit(0, 2, RequestId(1)), Err(E::NoHandInProgress));
    l.begin_hand().unwrap();
    let first = l.commit(0, 2, RequestId(1)).unwrap();
    assert_eq!((first.amount, first.balance, first.hand), (-2, 8, Some(1)));
    let entries = l.entries().len();
    assert_eq!(
        l.commit(0, 2, RequestId(1)),
        Ok(first),
        "a retry replays the receipt"
    );
    assert_eq!(l.entries().len(), entries, "and appends nothing");
    assert_eq!(l.commit(0, 3, RequestId(1)), Err(E::RequestReused));
    assert_eq!(l.commit(0, 9, RequestId(2)), Err(E::InsufficientChips));
    assert_eq!(l.commit(2, 1, RequestId(3)), Err(E::UnknownMember));
    assert_eq!(l.commit(0, 0, RequestId(4)), Err(E::ZeroAmount));
    assert_eq!((l.escrow(0), l.pot()), (2, Ok(2)));
    assert!(l.is_conserved());
}

#[test]
fn refunds_return_uncalled_excess() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 6, RequestId(1)).unwrap();
    let r = l.refund(0, 4).unwrap();
    assert_eq!((r.reason, r.amount, r.balance), (Reason::Refund, 4, 8));
    assert_eq!(l.refund(0, 3), Err(E::InsufficientChips));
    assert_eq!(l.refund(1, 1), Err(E::InsufficientChips));
    assert!(l.is_conserved());
}

#[test]
fn settlement_pays_exactly_the_pot_and_closes_the_hand() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 2, RequestId(1)).unwrap();
    l.commit(1, 2, RequestId(1)).unwrap();
    let short = BTreeMap::from([(0, 3)]);
    assert_eq!(
        l.settle(&short),
        Err(E::SettleMismatch { awards: 3, pot: 4 })
    );
    let stranger = BTreeMap::from([(0, 2), (2, 2)]);
    assert_eq!(l.settle(&stranger), Err(E::UnknownMember));
    let split = BTreeMap::from([(0, 4), (1, 0)]);
    let awards = l.settle(&split).unwrap();
    assert_eq!(awards.len(), 1, "zero awards write no entry");
    assert_eq!((awards[0].member, awards[0].balance), (0, 12));
    assert_eq!(
        (l.stack(0), l.stack(1), l.pot(), l.hand()),
        (12, 8, Ok(0), None)
    );
    assert_eq!(
        l.settle(&split),
        Err(E::NoHandInProgress),
        "no double settlement"
    );
    assert!(l.is_conserved());
}

/// #149: with a table maximum below the ceiling, a legal winner-takes-pot
/// award above the table maximum still settles; only host adjustments are capped.
#[test]
fn a_legal_pot_settles_even_above_the_table_maximum() {
    let limits = Limits {
        table_maximum: 100,
        ceiling: 200,
    };
    let mut l: Ledger<u32, usize> = Ledger::new(SESSION, limits).unwrap();
    l.adjust(0, 0, AdjustKind::Grant, 100, "buy-in").unwrap();
    l.adjust(1, 1, AdjustKind::Grant, 100, "buy-in").unwrap();
    l.begin_hand().unwrap();
    l.commit(0, 100, RequestId(1)).unwrap();
    l.commit(1, 100, RequestId(1)).unwrap();
    let paid = l.settle(&BTreeMap::from([(0, 200)])).unwrap();
    assert_eq!((paid[0].balance, l.stack(0), l.hand()), (200, 200, None));
    assert!(l.is_conserved());
    assert_eq!(
        l.adjust(0, 0, AdjustKind::Grant, 1, "more"),
        Err(E::ExceedsTableMaximum),
        "a host grant cannot push a stack further above the table maximum"
    );
    assert_eq!(
        l.adjust(1, 1, AdjustKind::Grant, 101, "top-up"),
        Err(E::ExceedsTableMaximum),
        "host adjustments stay capped"
    );
    let cut = l
        .adjust(0, 0, AdjustKind::Removal, -50, "settle a side bet")
        .unwrap();
    assert_eq!(
        cut.balance, 150,
        "a stack above the maximum can still be reduced"
    );
}

#[test]
fn a_wrong_award_total_reports_the_settle_guard_first() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 2, RequestId(1)).unwrap();
    // Paying an unknown member would also fail; the guard is checked first.
    let bad = BTreeMap::from([(2, 9)]);
    assert_eq!(l.settle(&bad), Err(E::SettleMismatch { awards: 9, pot: 2 }));
}

#[test]
fn every_entry_carries_the_session() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 1, RequestId(1)).unwrap();
    assert_eq!(l.session(), SESSION);
    assert!(l.entries().iter().all(|e| e.session == SESSION));
}

#[test]
fn a_new_hand_clears_the_receipts() {
    let mut l = funded();
    l.begin_hand().unwrap();
    l.commit(0, 1, RequestId(7)).unwrap();
    l.settle(&BTreeMap::from([(0, 1)])).unwrap();
    l.begin_hand().unwrap();
    let again = l.commit(0, 1, RequestId(7)).unwrap();
    assert_eq!(
        again.hand,
        Some(2),
        "the same ID in a new hand is a new request"
    );
}

#[derive(Clone, Debug)]
enum Step {
    Adjust(usize, AdjustKind, i64, bool),
    Begin,
    Commit(usize, u64, u64),
    Refund(usize, u64),
    /// Weights; `exact` splits the pot by weight so the guard passes.
    Settle([u64; N], bool),
}

fn kind() -> impl Strategy<Value = AdjustKind> {
    prop_oneof![
        Just(AdjustKind::Grant),
        Just(AdjustKind::Correction),
        Just(AdjustKind::Removal)
    ]
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => (0..N, kind(), -8i64..9, prop::bool::weighted(0.9)).prop_map(|(m, k, a, n)| Step::Adjust(m, k, a, n)),
        2 => Just(Step::Begin),
        4 => (0..N, 0u64..6, 0u64..4).prop_map(|(m, a, r)| Step::Commit(m, a, r)),
        1 => (0..N, 0u64..4).prop_map(|(m, a)| Step::Refund(m, a)),
        2 => (prop::array::uniform3(0u64..4), prop::bool::weighted(0.8)).prop_map(|(w, e)| Step::Settle(w, e)),
    ]
}

fn awards_for(weights: [u64; N], pot: u64, exact: bool) -> [u64; N] {
    if !exact {
        return weights;
    }
    let total: u64 = weights.iter().sum();
    if total == 0 {
        return [pot, 0, 0];
    }
    let mut out = weights.map(|w| pot * w / total);
    let paid: u64 = out.iter().sum();
    let first = weights.iter().position(|w| *w > 0).unwrap();
    out[first] += pot - paid;
    out
}

fn same(l: &Ledger<u32, usize>, r: &reference::Ref) -> bool {
    (0..N).all(|m| i128::from(l.stack(m)) == r.stack[m] && i128::from(l.escrow(m)) == r.in_pot[m])
        && i128::from(l.issued()) == r.issued
        && l.hand().is_some() == r.playing
}

/// The entries replay to the current stacks, and each balance follows from the last.
fn replays(entries: &[Entry<u32, usize>], l: &Ledger<u32, usize>) -> bool {
    let mut stacks = [0i128; N];
    for (i, e) in entries.iter().enumerate() {
        stacks[e.member] += i128::from(e.amount);
        if e.seq != i as u64 + 1
            || e.session != SESSION
            || stacks[e.member] != i128::from(e.balance)
        {
            return false;
        }
    }
    (0..N).all(|m| stacks[m] == i128::from(l.stack(m)))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn random_walk(steps in prop::collection::vec(step(), 0..80)) {
        let mut l = ledger();
        let mut r = reference::Ref::default();
        for (i, s) in steps.into_iter().enumerate() {
            let before = l.clone();
            let applied = match s {
                Step::Adjust(m, k, a, note) => {
                    let sign_ok = !(k == AdjustKind::Grant && a < 0) && !(k == AdjustKind::Removal && a > 0);
                    let got = l.adjust(m, m, k, a, if note { "note" } else { "" });
                    let want = r.adjust(m, i128::from(a), sign_ok, note);
                    prop_assert_eq!(got.is_ok(), want, "step {} {:?}: {:?}", i, s, got);
                    want
                }
                Step::Begin => {
                    let got = l.begin_hand();
                    prop_assert_eq!(got.is_ok(), r.begin(), "step {} begin: {:?}", i, got);
                    got.is_ok()
                }
                Step::Commit(m, a, req) => {
                    let got = l.commit(m, a, RequestId(req));
                    let want = r.commit(m, i128::from(a), req);
                    prop_assert_eq!(got.is_ok(), want.is_some(), "step {} {:?}: {:?}", i, s, got);
                    if want == Some(false) {
                        prop_assert_eq!(&l, &before, "a retry changes nothing");
                    }
                    want == Some(true)
                }
                Step::Refund(m, a) => {
                    let got = l.refund(m, a);
                    prop_assert_eq!(got.is_ok(), r.refund(m, i128::from(a)), "step {} {:?}: {:?}", i, s, got);
                    got.is_ok()
                }
                Step::Settle(w, exact) => {
                    let pot = l.pot().unwrap();
                    let awards = awards_for(w, pot, exact);
                    let map: BTreeMap<usize, u64> = (0..N).filter(|m| awards[*m] > 0).map(|m| (m, awards[m])).collect();
                    let got = l.settle(&map);
                    prop_assert_eq!(got.is_ok(), r.settle(&awards.map(i128::from)), "step {} {:?} awards {:?}: {:?}", i, s, awards, got);
                    got.is_ok()
                }
            };
            if !applied && !matches!(s, Step::Commit(..)) {
                prop_assert_eq!(&l, &before, "step {}: a refusal changed the ledger", i);
            }
            prop_assert!(same(&l, &r), "step {}: ledger and reference diverged", i);
            prop_assert!(l.is_conserved(), "ChipConservation after step {}", i);
            prop_assert!(l.members().all(|m| l.stack(m) <= LIMITS.ceiling), "every stack within the ceiling");
            prop_assert!(l.issued() <= LIMITS.ceiling, "ceiling");
            prop_assert!(l.entries().starts_with(before.entries()), "entries are append-only");
            prop_assert!(replays(l.entries(), &l), "entries replay to the stacks");
            // ReceiptCorrect: each request in this hand has exactly one commit entry, by its member.
            if let Some(hand) = l.hand() {
                let commits: Vec<(usize, RequestId)> = l.entries().iter()
                    .filter(|e| e.hand == Some(hand))
                    .filter_map(|e| match e.reason { Reason::Commit(req) => Some((e.member, req)), _ => None })
                    .collect();
                let mut unique = commits.clone();
                unique.sort();
                unique.dedup();
                prop_assert_eq!(unique.len(), commits.len(), "one commit entry per request");
            }
        }
    }
}
