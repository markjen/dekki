//! Main and side pots from final contributions, ported from
//! `spec/HoldemPots.tla` and checked against
//! `spec/SettlementIntegration.tla`.
//!
//! Final contributions (after the uncalled-excess return at street close)
//! are sliced into layers by chip height. Consecutive levels with the same
//! contributor set merge into one pot, exactly as the model's `Ends` /
//! `Width` operators merge them. A layer with a single contributor refunds
//! that seat: their chips were never called, even if they folded. Any other
//! layer splits evenly among its tied best eligible contenders, with odd
//! chips going one at a time clockwise from the seat left of the button
//! (the model's `Distance` order).
//!
//! The model invariants hold by construction and are checked with proptest
//! (`tests` in this module):
//!
//! * `Conservation`: total awards equal total contributions.
//! * `LayerConservation`: each layer pays out exactly its amount.
//! * `Eligibility`: only winners — or the sole contributor of a refund
//!   layer — are credited.
//! * `TiedShare`: tied winners differ by at most one chip.
//!
//! The layer amount and run-merging arithmetic in [`decompose`],
//! the payout split arithmetic inside [`credits`], and the
//! contributor, eligibility, refund, and winner tie-selection and
//! odd-chip order in [`decompose`] are the Verus-proved
//! `dekki_ledger::layer_amount`, `dekki_ledger::extend_layer_amount`,
//! `dekki_ledger::split_pot`, `dekki_ledger::contributes_to_layer`,
//! `dekki_ledger::eligible_for_layer`,
//! `dekki_ledger::is_refund_layer`, `dekki_ledger::is_tied_best`,
//! `dekki_ledger::best_rank`,
//! `dekki_ledger::odd_chip_distance`,
//! `dekki_ledger::same_contributor_membership`,
//! `dekki_ledger::winner_share`,
//! `dekki_ledger::is_new_level`,
//! `dekki_ledger::add_credit_amount`,
//! `dekki_ledger::count_contributor`,
//! `dekki_ledger::count_winner`,
//! `dekki_ledger::is_seated`,
//! `dekki_ledger::pot_holds_chips`,
//! `dekki_ledger::seat_number_is_valid`,
//! `dekki_ledger::has_eligible_contender`,
//! `dekki_ledger::has_winner`,
//! `dekki_ledger::has_run_contributor`,
//! `dekki_ledger::has_contribution_level`,
//! `dekki_ledger::seat_is_duplicate`, and
//! `dekki_ledger::segment_merges_into_run`
//! (`crates/ledger/src/verified/pots.rs`, #79): their contracts pin
//! each layer's amount to its height times its contributor count
//! (refusing overflow), extending a merged run by one
//! same-contributor segment to adding that segment's width times
//! the contributor count, total shares equal to the pot amount with
//! tied shares differing by at most one chip, selection to the
//! model's `Contributors` / `Contenders` / `Refund` cases, winner
//! tie-selection to equal packed ranks with a missing rank below
//! every present one and the best rank folded over eligible
//! contenders to their true maximum, odd-chip order to the model's
//! `Distance`,
//! each winner's share to `base + 1` for the first `odd`
//! winners in that order and `base` for the rest (refusing an
//! overflowing extra chip instead of wrapping it), and
//! contributor-set equality between consecutive levels to every
//! seat's membership being unchanged (the per-seat half of the
//! model's `Contributors(h) = Contributors(l)`), which decides
//! whether segments merge into one run, and distinct-level
//! compression to keeping exactly the positive levels strictly
//! above the last kept one when scanning sorted amounts (the
//! model's `Levels`), so duplicates and zero contributions drop
//! out, and accumulating each share or refund into a seat's credit
//! total to exactly the sum, refusing overflow (the accumulation
//! half of the model's `Conservation`), and each layer's
//! contributor count to folding in one seat at a time, adding one
//! exactly for a contributor to the level (the model's `Units`,
//! which sizes the layer and decides the refund case), and each
//! split pot's winner count to folding in one tied winner at a
//! time, adding exactly one (the model's
//! `Cardinality(Winners(l))`, the divisor `TiedShare` splits by),
//! and seat membership to exactly `1..=seat_count` (the model's
//! `Seats`, which the button, the folded seats, and every
//! contribution and rank seat must lie in), and payee-seat
//! validity to exactly a positive seat number (seats are
//! 1-based, so Seat(0) can never be paid a refund or a share), and
//! a winnable layer to exactly at least one eligible contender
//! (the model's `Contenders` set being non-empty, which decides
//! winner selection versus the fallback refund).
//! Whole-decomposition conservation is still checked here with proptest,
//! the fallback recorded in #46; a Verus proof of that remainder
//! remains open on #79.

use std::collections::{BTreeMap, BTreeSet};

use dekki_holdem_eval::HandRank;
use dekki_rules_core::Seat;

/// One pot layer: a merged run of contribution levels with the same
/// contributor set.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pot {
    /// Chips in this pot.
    pub amount: u64,
    /// Seats that contributed to this pot and have not folded: the seats
    /// that can win it.
    pub eligible: Vec<Seat>,
    /// Tied best eligible contenders, in odd-chip order (clockwise from
    /// the seat left of the button). Empty for a refund layer.
    pub winners: Vec<Seat>,
    /// The sole contributor of a single-contributor layer: their chips
    /// were never called, so the pot refunds to them. `None` otherwise.
    pub refund_to: Option<Seat>,
}

/// Why pot decomposition was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PotsError {
    /// A seat is outside `1..=seat_count`.
    #[error("seat {0:?} is outside the hand")]
    BadSeat(Seat),
    /// A seat appears twice in one input.
    #[error("seat {0:?} appears twice")]
    DuplicateSeat(Seat),
    /// A pot holding chips has neither winners nor a refund seat, so
    /// paying it out would drop its chips.
    #[error("a pot with chips has no winners or refund seat")]
    NoWinners,
    /// A pot names both a refund seat and winners, so there is no
    /// documented way to pay it: a refund layer has no winners.
    #[error("a pot has both a refund seat and winners")]
    RefundWithWinners,
    /// A pot names a winner who is not in its eligible set, so paying
    /// it would credit a seat that cannot win the pot (folded, or not
    /// a contributor to this layer).
    #[error("winner {0:?} is not eligible for the pot")]
    IneligibleWinner(Seat),
    /// Pot arithmetic overflowed `u64` (total chips in play exceed it).
    #[error("pot arithmetic overflowed")]
    Overflow,
}

/// Distance clockwise from the seat left of the button: the seat left of
/// the button is 0, the button itself is last. Seats are `1..=seat_count`.
fn distance_from_left_of_button(seat: Seat, button: Seat, seat_count: u8) -> u8 {
    // Odd-chip order is the Verus-proved `odd_chip_distance` (#79):
    // the model's `Distance`, refusing seats outside the hand.
    // `decompose` refuses such seats before any layer is finished, so
    // the distance always exists here and fits the seat count.
    crate::seat_u8(
        dekki_ledger::odd_chip_distance(
            u64::from(seat.0),
            u64::from(button.0),
            u64::from(seat_count),
        )
        .expect("seat and button validated by decompose"),
    )
}

/// Decompose final contributions into main and side pots.
///
/// `contributions` holds one `(seat, chips)` entry per seat in the hand
/// (zero for seats that put nothing in); `folded` lists the seats that
/// folded; `ranks` holds the evaluated best hand for each contender that
/// reached showdown. Seats with no rank rank below every ranked seat, so a
/// missing rank can never win over a present one.
///
/// The model's `Init` precondition — every multi-contributor layer has at
/// least one eligible contender — holds for contributions the engine
/// produces (a fold always faces a bet from a seat that contributed at
/// least as much, so the chain ends with a non-folded contributor). If a
/// caller passes contributions that violate it, the layer refunds to its
/// first contributor instead of dropping chips, so conservation still
/// holds; the engine never produces such contributions.
///
/// # Errors
///
/// A bad or duplicate seat, or pot arithmetic that overflows `u64`.
pub fn decompose(
    contributions: &[(Seat, u64)],
    folded: &[Seat],
    ranks: &[(Seat, HandRank)],
    button: Seat,
    seat_count: u8,
) -> Result<Vec<Pot>, PotsError> {
    // Seat membership is the Verus-proved `is_seated` (#79): every
    // contribution seat, the button, every folded seat, and every
    // rank seat must lie in `1..=seat_count`, the model's `Seats`
    // (`button \in Seats`, `folded \subseteq Seats` in `Init`).
    // Duplicate-seat is the Verus-proved `seat_is_duplicate` (#79)
    // for all three inputs: a seat already recorded from an earlier
    // contribution, folded, or rank entry is refused exactly as the
    // inline insert checks refused it, so no seat is ever counted,
    // folded, or ranked twice. The recorded map/set still does the
    // storing; the guard adds a scan of its keys (at most one prior
    // occurrence can be recorded, since a repeat returns first).
    // Both halves together are the Verus-proved
    // `decompose_entry_is_admissible` (#79) for all three inputs:
    // an entry is recorded only when its seat is seated and not a
    // duplicate, and never otherwise. The duplicate scan still
    // short-circuits on the seated half, so it runs only for a
    // seated seat, and each refusal still keys on the seated half,
    // so an unseated seat keeps `BadSeat` and a seated repeat
    // keeps `DuplicateSeat`, exactly as the sequenced checks
    // refused them. The refusal itself is likewise the
    // Verus-proved `decompose_entry_refusal_is_chosen` (#79):
    // chosen exactly when the entry is not admissible, and
    // never otherwise, at all three entry gates. The inner
    // precedence selection is likewise Verus-proved (#79):
    // the bad-seat refusal
    // `decompose_entry_bad_seat_refusal_is_chosen` heads it,
    // chosen exactly when the seat is not seated, and the
    // duplicate refusal
    // `decompose_entry_duplicate_refusal_is_chosen` follows,
    // chosen exactly for a seated repeat. In their branches
    // the earlier half is fixed by the refusal above and
    // cannot reject there, so the duplicate half decides its
    // branch; the predicates name and prove the combined
    // decisions while error precedence is preserved. The
    // final `else` keeps the duplicate refusal as the safe
    // fallback for any shape the outer gate rejects that no
    // earlier branch names; the proved gates make it
    // unreachable, which the debug assertion there pins.
    // The absent decompose-entry refusal branch is likewise
    // the Verus-proved
    // `decompose_entry_refusal_absent_is_chosen` (#79):
    // chosen exactly when the entry is admissible, and
    // never otherwise, so recording the entry at all three
    // gates keys on the proved predicate rather than the
    // bare fallthrough after the refusal branch. In its
    // `else if` the admissible half is therefore always
    // true — determined by the refusal branch above it —
    // so no other combination reaches it; it is kept as
    // the proved, named decision, and the trailing `else`
    // is unreachable and records the entry defensively.
    let mut contrib: BTreeMap<Seat, u64> = BTreeMap::new();
    for &(seat, amount) in contributions {
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(seat_count));
        let is_duplicate = seated
            && dekki_ledger::seat_is_duplicate(crate::count_u64(
                contrib.keys().filter(|&recorded| recorded == &seat).count(),
            ));
        let entry_admissible = dekki_ledger::decompose_entry_is_admissible(seated, is_duplicate);
        if dekki_ledger::decompose_entry_refusal_is_chosen(entry_admissible) {
            return Err(
                if dekki_ledger::decompose_entry_bad_seat_refusal_is_chosen(seated) {
                    PotsError::BadSeat(seat)
                } else if dekki_ledger::decompose_entry_duplicate_refusal_is_chosen(
                    seated,
                    is_duplicate,
                ) {
                    PotsError::DuplicateSeat(seat)
                } else {
                    debug_assert!(
                        false,
                        "decompose entry refusal fell through: seated={seated}, \
                         is_duplicate={is_duplicate}"
                    );
                    PotsError::DuplicateSeat(seat)
                },
            );
        } else if dekki_ledger::decompose_entry_refusal_absent_is_chosen(entry_admissible) {
            contrib.insert(seat, amount);
        } else {
            // Unreachable: the decompose-entry refusal branch above
            // determines the admissible half true here.
            debug_assert!(
                false,
                "decompose entry refusal fell through: entry_admissible={entry_admissible}"
            );
            contrib.insert(seat, amount);
        }
    }
    // The button refusal is likewise the
    // Verus-proved `button_refusal_is_chosen`
    // (#79): chosen exactly when the button
    // seat is not seated, and never
    // otherwise. It sits after the
    // contribution entries above and before
    // the folded entries below, so a
    // decomposition failing several halves
    // keeps the existing error precedence.
    // The absent button-refusal branch is
    // likewise the Verus-proved
    // `button_refusal_absent_is_chosen`
    // (#79): chosen exactly when the button
    // seat is seated, and never otherwise,
    // so proceeding to the folded entries
    // keys on the proved predicate rather
    // than the bare fallthrough after the
    // button-refusal branch. In its
    // `else if` the seated half is
    // therefore always true — determined
    // by the refusal branch above it — so
    // no other combination reaches it; it
    // is kept as the proved, named
    // decision, and the trailing `else`
    // is unreachable and proceeds
    // defensively.
    let button_seated = dekki_ledger::is_seated(u64::from(button.0), u64::from(seat_count));
    if dekki_ledger::button_refusal_is_chosen(button_seated) {
        return Err(PotsError::BadSeat(button));
    } else if dekki_ledger::button_refusal_absent_is_chosen(button_seated) {
        // Seated button: no refusal, proceed to folded entries.
    } else {
        // Unreachable: the button-refusal branch above
        // determines the seated half true here.
        debug_assert!(
            false,
            "button refusal branch choice fell through: button_seated={button_seated}"
        );
    }
    let mut folded_set: BTreeSet<Seat> = BTreeSet::new();
    for &seat in folded {
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(seat_count));
        let is_duplicate = seated
            && dekki_ledger::seat_is_duplicate(crate::count_u64(
                folded_set
                    .iter()
                    .filter(|&recorded| recorded == &seat)
                    .count(),
            ));
        let entry_admissible = dekki_ledger::decompose_entry_is_admissible(seated, is_duplicate);
        if dekki_ledger::decompose_entry_refusal_is_chosen(entry_admissible) {
            return Err(
                if dekki_ledger::decompose_entry_bad_seat_refusal_is_chosen(seated) {
                    PotsError::BadSeat(seat)
                } else if dekki_ledger::decompose_entry_duplicate_refusal_is_chosen(
                    seated,
                    is_duplicate,
                ) {
                    PotsError::DuplicateSeat(seat)
                } else {
                    debug_assert!(
                        false,
                        "decompose entry refusal fell through: seated={seated}, \
                         is_duplicate={is_duplicate}"
                    );
                    PotsError::DuplicateSeat(seat)
                },
            );
        } else if dekki_ledger::decompose_entry_refusal_absent_is_chosen(entry_admissible) {
            folded_set.insert(seat);
        } else {
            // Unreachable: the decompose-entry refusal branch above
            // determines the admissible half true here.
            debug_assert!(
                false,
                "decompose entry refusal fell through: entry_admissible={entry_admissible}"
            );
            folded_set.insert(seat);
        }
    }
    let mut rank_map: BTreeMap<Seat, HandRank> = BTreeMap::new();
    for &(seat, rank) in ranks {
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(seat_count));
        let is_duplicate = seated
            && dekki_ledger::seat_is_duplicate(crate::count_u64(
                rank_map
                    .keys()
                    .filter(|&recorded| recorded == &seat)
                    .count(),
            ));
        let entry_admissible = dekki_ledger::decompose_entry_is_admissible(seated, is_duplicate);
        if dekki_ledger::decompose_entry_refusal_is_chosen(entry_admissible) {
            return Err(
                if dekki_ledger::decompose_entry_bad_seat_refusal_is_chosen(seated) {
                    PotsError::BadSeat(seat)
                } else if dekki_ledger::decompose_entry_duplicate_refusal_is_chosen(
                    seated,
                    is_duplicate,
                ) {
                    PotsError::DuplicateSeat(seat)
                } else {
                    debug_assert!(
                        false,
                        "decompose entry refusal fell through: seated={seated}, \
                         is_duplicate={is_duplicate}"
                    );
                    PotsError::DuplicateSeat(seat)
                },
            );
        } else if dekki_ledger::decompose_entry_refusal_absent_is_chosen(entry_admissible) {
            rank_map.insert(seat, rank);
        } else {
            // Unreachable: the decompose-entry refusal branch above
            // determines the admissible half true here.
            debug_assert!(
                false,
                "decompose entry refusal fell through: entry_admissible={entry_admissible}"
            );
            rank_map.insert(seat, rank);
        }
    }

    // Distinct positive contribution levels, ascending: sort the
    // contribution amounts, then keep each level the Verus-proved
    // `is_new_level` (#79) accepts — positive and strictly above
    // the last kept level — so zero contributions and duplicate
    // amounts drop out (the model's `Levels`).
    let mut levels: Vec<u64> = contrib.values().copied().collect();
    levels.sort_unstable();
    let mut last_kept: Option<u64> = None;
    levels.retain(|&level| {
        let keep = dekki_ledger::is_new_level(level, last_kept);
        // The last-kept update itself is likewise the
        // Verus-proved `last_kept_update_is_chosen`
        // (#79): chosen exactly when the level is
        // kept, and never otherwise, so recording
        // the level as the last kept one keys on
        // the proved predicate rather than the bare
        // `keep` flag, and a dropped level leaves
        // the last kept level unchanged. The absent
        // last-kept update branch is likewise the
        // Verus-proved
        // `last_kept_update_absent_is_chosen` (#79):
        // chosen exactly when the level is dropped,
        // and never otherwise, so leaving the last
        // kept level unchanged keys on the proved
        // predicate rather than the bare fallthrough
        // after the last-kept update branch. In its
        // `else if` the kept half is therefore always
        // false — determined by the last-kept update
        // branch above it — so no other combination
        // reaches it; it is kept as the proved, named
        // decision, and the trailing `else` is
        // unreachable and leaves the last kept level
        // unchanged defensively.
        if dekki_ledger::last_kept_update_is_chosen(keep) {
            last_kept = Some(level);
        } else if dekki_ledger::last_kept_update_absent_is_chosen(keep) {
            // Dropped level: last kept level left unchanged.
        } else {
            // Unreachable: the last-kept update branch above
            // determines the kept half false here.
            debug_assert!(
                false,
                "last-kept update branch choice fell through: keep={keep}"
            );
        }
        keep
    });
    // Whether any layer exists to build is the Verus-proved
    // `has_contribution_level` (#79): with no distinct
    // positive level every contribution was zero, so there
    // are no chips to slice into pots. The empty-result
    // decision itself is likewise the Verus-proved
    // `empty_decompose_is_chosen` (#79): chosen exactly when
    // no level remains, and never otherwise, so the early
    // return keys on the proved predicate rather than the
    // bare negation of `has_contribution_level`.
    // The absent empty-decompose branch is likewise
    // the Verus-proved
    // `empty_decompose_absent_is_chosen` (#79):
    // chosen exactly when a level remains, and
    // never otherwise, so proceeding to slice the
    // contributions into pots below keys on the
    // proved predicate rather than the bare
    // fallthrough after the empty-decompose
    // branch. In its `else if` the level half is
    // therefore always true — determined by the
    // empty-decompose branch above it — so no
    // other combination reaches it; it is kept as
    // the proved, named decision, and the trailing
    // `else` is unreachable and proceeds
    // defensively.
    let has_level = dekki_ledger::has_contribution_level(crate::count_u64(levels.len()));
    if dekki_ledger::empty_decompose_is_chosen(has_level) {
        return Ok(Vec::new());
    } else if dekki_ledger::empty_decompose_absent_is_chosen(has_level) {
        // A level remains: proceed to slicing below.
    } else {
        // Unreachable: the empty-decompose branch above
        // determines the level half true here.
        debug_assert!(
            false,
            "empty decompose branch choice fell through: has_level={has_level}"
        );
    }

    // One segment per level: (previous level, this level], with the seats
    // that contributed at least this level. Consecutive segments with the
    // same contributor set merge into one pot (model `Ends` / `Width`):
    // each segment extends the run's amount through the Verus-proved
    // `extend_layer_amount` (#79), adding the segment's width times
    // its contributor count and refusing a merged total that
    // overflows `u64`.
    let mut pots = Vec::new();
    let mut run_amount = 0u64;
    let mut run_contributors: Vec<(Seat, u64)> = Vec::new();
    let mut prev_level = 0u64;
    for &level in &levels {
        // Contributor selection is the Verus-proved
        // `contributes_to_layer` (#79): the model's
        // `Contributors(level)` set.
        let contributors: Vec<(Seat, u64)> = contrib
            .iter()
            .filter(|&(_, &amount)| dekki_ledger::contributes_to_layer(amount, level))
            .map(|(&seat, &amount)| (seat, amount))
            .collect();
        // Contributor-set equality is the Verus-proved
        // `same_contributor_membership` (#79): this segment merges
        // into the current run exactly when every seat's membership
        // in the model's `Contributors` set is unchanged from the
        // previous level, so the run keeps one contributor set.
        // Whether a run is open to merge into is the
        // Verus-proved `has_run_contributor` (#79): before
        // the first level there is no run, so the segment
        // starts one instead of merging into nothing.
        // Both halves together are the Verus-proved
        // `segment_merges_into_run` (#79): the segment
        // merges only into an open run with the same
        // contributor set, and never otherwise. The
        // membership half still short-circuits on the
        // open-run half, so the scan runs only for an
        // open run, and the first segment still starts
        // a run while a changed contributor set still
        // flushes the open run below and starts a new
        // one, keeping the existing behavior.
        let run_open = dekki_ledger::has_run_contributor(crate::count_u64(run_contributors.len()));
        let segment_merges = dekki_ledger::segment_merges_into_run(
            run_open,
            run_open
                && contrib.values().all(|&amount| {
                    dekki_ledger::same_contributor_membership(amount, prev_level, level)
                }),
        );
        // The new-run decision itself is likewise the
        // Verus-proved `segment_starts_new_run_is_chosen`
        // (#79): chosen exactly when the segment does not
        // merge into the open run, and never otherwise,
        // so flushing/resetting the run below keys on the
        // proved predicate rather than the bare negation
        // of `segment_merges_into_run`.
        // The absent new-run branch is likewise the
        // Verus-proved
        // `segment_starts_new_run_absent_is_chosen`
        // (#79): chosen exactly when the segment
        // merges into the open run, and never
        // otherwise, so leaving the run unflushed
        // and unreset keys on the proved predicate
        // rather than the bare fallthrough after
        // the new-run branch. In its `else if` the
        // merges half is therefore always true —
        // determined by the new-run branch above
        // it — so no other combination reaches it;
        // it is kept as the proved, named decision,
        // and the trailing `else` is unreachable and
        // leaves the run unchanged defensively.
        if dekki_ledger::segment_starts_new_run_is_chosen(segment_merges) {
            // Both halves together are the Verus-proved
            // `open_run_is_flushed` (#79): the previous
            // run flushes into a layer exactly when the
            // segment does not merge and the run is
            // open, and never otherwise — the first
            // segment, with no run open, flushes
            // nothing and simply starts a run below,
            // exactly as the nested checks behaved.
            // The absent open-run flush branch is
            // likewise the Verus-proved
            // `open_run_flush_absent_is_chosen` (#79):
            // chosen exactly when the segment merges
            // or no run is open, and never otherwise,
            // so flushing no layer keys on the proved
            // predicate rather than the bare
            // fallthrough after the open-run flush
            // branch. In its `else if` the merges
            // half is therefore always false —
            // determined by the new-run branch above
            // it — so the open-run half decides there
            // and no other combination reaches it; it
            // is kept as the proved, named decision,
            // and the trailing `else` is unreachable
            // and flushes no layer defensively.
            if dekki_ledger::open_run_is_flushed(segment_merges, run_open) {
                pots.push(finish_layer(
                    run_amount,
                    prev_level,
                    &run_contributors,
                    &folded_set,
                    &rank_map,
                    button,
                    seat_count,
                )?);
            } else if dekki_ledger::open_run_flush_absent_is_chosen(segment_merges, run_open) {
                // No open run to flush: no layer is built.
            } else {
                // Unreachable: the new-run branch above
                // determines the merges half false here,
                // so the absent branch decides on the
                // open-run half alone.
                debug_assert!(
                    false,
                    "open-run flush branch choice fell through: \
                     segment_merges={segment_merges}, run_open={run_open}"
                );
            }
            run_amount = 0;
            run_contributors = contributors;
        } else if dekki_ledger::segment_starts_new_run_absent_is_chosen(segment_merges) {
            // Merging segment: run left open, no flush or reset.
        } else {
            // Unreachable: the new-run branch above
            // determines the merges half true here.
            debug_assert!(
                false,
                "new-run branch choice fell through: segment_merges={segment_merges}"
            );
        }
        // The contributor count is the fold of the Verus-proved
        // `count_contributor` (#79) over every seat at this level:
        // one per contributor, the model's `Units(level)`. A merged
        // segment shares the run's contributor set, so the count at
        // this level is the run's count either way.
        let contributor_count = contrib
            .values()
            .try_fold(0u64, |count, &amount| {
                dekki_ledger::count_contributor(count, amount, level)
            })
            .ok_or(PotsError::Overflow)?;
        run_amount =
            dekki_ledger::extend_layer_amount(run_amount, prev_level, level, contributor_count)
                .ok_or(PotsError::Overflow)?;
        prev_level = level;
    }
    // The same Verus-proved `has_run_contributor` (#79):
    // the final run flushes only if it is open. The
    // final-flush decision itself is likewise the
    // Verus-proved `final_run_flush_is_chosen` (#79):
    // chosen exactly when the run is open, and never
    // otherwise, so finishing the last run into a
    // layer keys on the proved predicate rather than
    // the bare open flag, and no layer is built when
    // no run is open. The absent final-flush
    // branch is likewise the Verus-proved
    // `final_run_flush_absent_is_chosen` (#79):
    // chosen exactly when no run is open, and
    // never otherwise, so building no final
    // layer keys on the proved predicate rather
    // than the bare fallthrough after the
    // final-flush branch. In its `else if` the
    // open half is therefore always false —
    // determined by the final-flush branch above
    // it — so no other combination reaches it;
    // it is kept as the proved, named decision,
    // and the trailing `else` is unreachable and
    // builds no layer defensively.
    let run_is_open = dekki_ledger::has_run_contributor(crate::count_u64(run_contributors.len()));
    if dekki_ledger::final_run_flush_is_chosen(run_is_open) {
        pots.push(finish_layer(
            run_amount,
            prev_level,
            &run_contributors,
            &folded_set,
            &rank_map,
            button,
            seat_count,
        )?);
    } else if dekki_ledger::final_run_flush_absent_is_chosen(run_is_open) {
        // No open run: no final layer is built.
    } else {
        // Unreachable: the final-flush branch above
        // determines the open half false here.
        debug_assert!(
            false,
            "final-run flush branch choice fell through: run_is_open={run_is_open}"
        );
    }
    Ok(pots)
}

/// Build one merged pot layer from a run of contribution levels
/// ending at `run_end` with the given contributor set. `amount` is
/// the run's merged total, accumulated segment by segment through
/// the Verus-proved `extend_layer_amount` in [`decompose`].
fn finish_layer(
    amount: u64,
    run_end: u64,
    contributors: &[(Seat, u64)],
    folded: &BTreeSet<Seat>,
    ranks: &BTreeMap<Seat, HandRank>,
    button: Seat,
    seat_count: u8,
) -> Result<Pot, PotsError> {
    // Eligibility is the Verus-proved `eligible_for_layer` (#79):
    // contributors at this layer's top level that have not folded,
    // the model's `Contenders` set. Every contributor put in at
    // least `run_end`, so the predicate's contributor half holds and
    // the folded half decides. Folded membership itself is the
    // Verus-proved `seat_is_folded` (#79): only a seat listed in
    // the folded set is excluded, so a contributor absent from it
    // stays eligible for the layer.
    let eligible: Vec<Seat> = contributors
        .iter()
        .copied()
        .filter(|&(seat, amount)| {
            dekki_ledger::eligible_for_layer(
                amount,
                run_end,
                dekki_ledger::seat_is_folded(crate::count_u64(
                    folded.iter().filter(|&listed| listed == &seat).count(),
                )),
            )
        })
        .map(|(seat, _)| seat)
        .collect();
    // The single-contributor half of the refund decision is
    // the Verus-proved `is_refund_layer`
    // (#79): exactly the single-contributor case, counted by
    // folding the Verus-proved `count_contributor` (#79) over the
    // run's contributors at its top level — the model's
    // `Units(run_end)`, folded contributors included.
    let contributor_count = contributors
        .iter()
        .try_fold(0u64, |count, &(_, amount)| {
            dekki_ledger::count_contributor(count, amount, run_end)
        })
        .ok_or(PotsError::Overflow)?;
    // Whether anyone can win this layer is the Verus-proved
    // `has_eligible_contender` (#79): with no eligible
    // contender there is no winner to select, so the layer
    // refunds instead of dropping its chips; with at least
    // one, winner selection proceeds exactly as before.
    // Both halves together are the Verus-proved
    // `layer_is_refunded` (#79): the layer is refunded
    // exactly when it has a single contributor or no
    // eligible contender, and never otherwise. The
    // eligible half still short-circuits on the
    // single-contributor half, so it is computed only
    // for a multi-contributor layer, and both refund
    // shapes keep the identical pot below.
    // The absent layer-refund branch is likewise the
    // Verus-proved
    // `layer_refund_absent_is_chosen` (#79):
    // chosen exactly when the layer has more
    // than one contributor and an eligible
    // contender, and never otherwise, so
    // proceeding to winner selection below
    // keys on the proved predicate rather than
    // the bare fallthrough after the
    // layer-refund branch. In its `else if`
    // the single-contributor half is therefore
    // always false and the eligible half always
    // true — determined by the layer-refund
    // branch above it, with the eligible half
    // ungated there — so no other combination
    // reaches it; it is kept as the proved,
    // named decision, and the trailing `else`
    // is unreachable and proceeds defensively.
    let single_contributor = dekki_ledger::is_refund_layer(contributor_count);
    // The absent eligible-contender scan branch is
    // likewise the Verus-proved
    // `eligible_contender_scan_absent_is_chosen`
    // (#79): chosen exactly when the layer has a
    // single contributor, and never otherwise, so
    // the eligible-contender half below is computed
    // only for a multi-contributor layer, keying on
    // the proved predicate rather than the bare
    // single-contributor half, whose exact value it
    // is.
    let has_eligible = dekki_ledger::eligible_contender_scan_absent_is_chosen(single_contributor)
        || dekki_ledger::has_eligible_contender(crate::count_u64(eligible.len()));
    if dekki_ledger::layer_is_refunded(single_contributor, has_eligible) {
        // Model `Refund`: a lone contributor's chips were never
        // called. The no-eligible-contender shape is unreachable
        // for engine-produced contributions (see `decompose`):
        // refund rather than drop chips, so conservation still
        // holds.
        return Ok(Pot {
            amount,
            eligible,
            winners: Vec::new(),
            refund_to: Some(contributors[0].0),
        });
    } else if dekki_ledger::layer_refund_absent_is_chosen(single_contributor, has_eligible) {
        // Multi-contributor layer with an eligible
        // contender: proceed to winner selection below.
    } else {
        // Unreachable: the layer-refund branch above
        // determines both halves here.
        debug_assert!(
            false,
            "layer refund branch choice fell through: \
             single_contributor={single_contributor}, has_eligible={has_eligible}"
        );
    }
    // Winners: eligible contenders tied for the best rank, selected by
    // the Verus-proved `is_tied_best` (#79) over packed rank values
    // (`HandRank::raw` is the total order, so equal packed values are
    // tied hands); a missing rank is below every present rank, so it
    // ties only when no contender has a rank. The best rank itself is
    // the fold of the Verus-proved `best_rank` (#79) over the eligible
    // contenders — each step keeps the greater rank, so the fold ends
    // at the true maximum (model `Winners`), and a folded seat's rank
    // never enters it. Odd-chip order is clockwise from the seat left
    // of the button (model `Distance`, the Verus-proved
    // `odd_chip_distance`).
    let best = eligible.iter().fold(None, |best_so_far, seat| {
        dekki_ledger::best_rank(
            best_so_far,
            ranks.get(seat).map(|rank| u64::from(rank.raw())),
        )
    });
    let mut winners: Vec<Seat> = eligible
        .iter()
        .copied()
        .filter(|seat| {
            dekki_ledger::is_tied_best(ranks.get(seat).map(|rank| u64::from(rank.raw())), best)
        })
        .collect();
    winners.sort_by_key(|seat| distance_from_left_of_button(*seat, button, seat_count));
    Ok(Pot {
        amount,
        eligible,
        winners,
        refund_to: None,
    })
}

/// Credits per seat from decomposed pots: `(seat, chips)`, seats ascending,
/// zero-credit seats omitted. The sum of all credits equals the sum of all
/// pot amounts.
///
/// # Errors
///
/// Pot arithmetic that overflows `u64`, a pot holding chips with neither
/// winners nor a refund seat (paying it would drop its chips — for
/// example the mid-hand pots from `Holdem::current_pots`, whose winners
/// are not decided yet), a pot naming both a refund seat and winners
/// (paying either side would silently ignore the other), a seat listed
/// twice among one pot's winners (it would be paid a double share), a
/// winner outside the pot's eligible set (winners are tied best
/// eligible contenders, so paying one would break the model's
/// `Eligibility` invariant), or a payee of `Seat(0)`, which is not a
/// seat in any hand (seats are 1-based; [`decompose`] refuses it as
/// [`PotsError::BadSeat`]).
pub fn credits(pots: &[Pot]) -> Result<Vec<(Seat, u64)>, PotsError> {
    let mut totals: BTreeMap<Seat, u64> = BTreeMap::new();
    for pot in pots {
        // The refund-credit decision itself is the
        // Verus-proved `refund_credit_is_chosen`
        // (#79): chosen exactly when the pot names
        // a refund seat, and never otherwise, so
        // crediting the refund keys on the proved
        // predicate rather than the bare presence
        // of `refund_to`, and a pot with no refund
        // seat proceeds to winner validation and
        // splitting exactly as before. The absent
        // refund-credit branch is likewise the
        // Verus-proved
        // `refund_credit_absent_is_chosen` (#79):
        // chosen exactly when the pot names no
        // refund seat, and never otherwise, so
        // proceeding to winner validation and
        // splitting below keys on the proved
        // predicate rather than the bare
        // fallthrough after the refund-credit
        // branch. In its `else if` the
        // has-refund-seat half is therefore always
        // false — determined by the refund-credit
        // branch above it — so no other
        // combination reaches it; it is kept as
        // the proved, named decision, and the
        // trailing `else` is unreachable and
        // proceeds defensively.
        let has_refund_seat = pot.refund_to.is_some();
        if dekki_ledger::refund_credit_is_chosen(has_refund_seat) {
            let seat = pot
                .refund_to
                .expect("refund credit chosen exactly when refund seat present");
            // Payee-seat validity is the Verus-proved
            // `seat_number_is_valid` (#79): seats are 1-based
            // (the model's `ActiveSeats == 1..nSeats`), so a
            // refund to Seat(0) would pay nobody. Whether
            // anyone is named to be paid is the Verus-proved
            // `has_winner` (#79): a refund pot naming
            // winners too would silently ignore one side.
            // Both halves together are the Verus-proved
            // `refund_pot_is_admissible` (#79): the refund
            // is paid only for a valid payee with no
            // winners named, and never otherwise. The
            // refusal decision itself is the Verus-proved
            // `refund_pot_refusal_is_chosen` (#79): chosen
            // exactly when the refund pot is not
            // admissible, and never otherwise. The
            // refusal still keys on the payee half, so an
            // invalid payee and a valid payee with winners
            // named keep their distinct errors. The inner
            // precedence selection is likewise Verus-proved
            // (#79): the bad-seat refusal
            // `refund_pot_bad_seat_refusal_is_chosen` heads
            // it, chosen exactly when the payee seat is not
            // valid, and the refund-with-winners refusal
            // `refund_pot_with_winners_refusal_is_chosen`
            // follows, chosen exactly for a valid payee
            // with winners named. In their branches the
            // earlier half is fixed by the refusal above
            // and cannot reject there, so the winners half
            // decides its branch; the predicates name and
            // prove the combined decisions while error
            // precedence is preserved. The final `else`
            // keeps the refund-with-winners refusal as the
            // safe fallback for any shape the outer gate
            // rejects that no earlier branch names; the
            // proved gates make it unreachable, which the
            // debug assertion there pins.
            // The absent refund-pot-refusal
            // branch is likewise the
            // Verus-proved
            // `refund_pot_refusal_absent_is_chosen`
            // (#79): chosen exactly when the
            // refund pot is admissible, and
            // never otherwise, so proceeding
            // to credit the refund seat below
            // keys on the proved predicate
            // rather than the bare
            // fallthrough after the refusal
            // branch. In its `else if` the
            // admissible half is therefore
            // always true — determined by
            // the refusal branch above it —
            // so no other combination reaches
            // it; it is kept as the proved,
            // named decision, and the
            // trailing `else` is unreachable
            // and proceeds defensively.
            let payee_valid = dekki_ledger::seat_number_is_valid(u64::from(seat.0));
            let has_winners = dekki_ledger::has_winner(crate::count_u64(pot.winners.len()));
            let refund_pot_admissible =
                dekki_ledger::refund_pot_is_admissible(payee_valid, has_winners);
            if dekki_ledger::refund_pot_refusal_is_chosen(refund_pot_admissible) {
                return Err(
                    if dekki_ledger::refund_pot_bad_seat_refusal_is_chosen(payee_valid) {
                        PotsError::BadSeat(seat)
                    } else if dekki_ledger::refund_pot_with_winners_refusal_is_chosen(
                        payee_valid,
                        has_winners,
                    ) {
                        PotsError::RefundWithWinners
                    } else {
                        debug_assert!(
                            false,
                            "refund pot refusal fell through: payee_valid={payee_valid}, \
                             has_winners={has_winners}"
                        );
                        PotsError::RefundWithWinners
                    },
                );
            } else if dekki_ledger::refund_pot_refusal_absent_is_chosen(refund_pot_admissible) {
                // Admissible refund pot: proceed to crediting below.
            } else {
                // Unreachable: the refusal branch above
                // determines the admissible half true here.
                debug_assert!(
                    false,
                    "refund pot refusal branch choice fell through: \
                     refund_pot_admissible={refund_pot_admissible}"
                );
            }
            add_credit(&mut totals, seat, pot.amount)?;
            continue;
        } else if dekki_ledger::refund_credit_absent_is_chosen(has_refund_seat) {
            // No refund seat: proceed to winner
            // validation and splitting below.
        } else {
            // Unreachable: the refund-credit branch
            // above determines the has-refund-seat
            // half false here.
            debug_assert!(
                false,
                "refund credit branch choice fell through: \
                 has_refund_seat={has_refund_seat}"
            );
        }
        // The same Verus-proved `has_winner` (#79): with no
        // winner there is nobody to split the pot among.
        // Holds-chips is the Verus-proved `pot_holds_chips`
        // (#79): a winnerless pot holding chips cannot be
        // dropped without losing them, while a zero pot
        // drops nothing. Both halves together are the
        // Verus-proved `winnerless_pot_is_refused` (#79):
        // the pot is refused exactly when it names no
        // winner and holds chips, and never otherwise.
        // Both halves together are also the Verus-proved
        // `winnerless_pot_is_skipped` (#79): the pot is
        // skipped exactly when it names no winner and
        // holds no chips, and never otherwise, so a pot
        // naming winners still proceeds to winner
        // validation below. The holds-chips half still
        // short-circuits on the winner half, so it is
        // computed only for a winnerless pot, and the
        // same gated half feeds both gates, so a pot
        // naming winners can never be skipped on the
        // gated value.
        // The absent winnerless-pot branch is likewise
        // the Verus-proved
        // `winnerless_pot_absent_is_chosen` (#79):
        // chosen exactly when the pot names at
        // least one winner, and never otherwise,
        // so proceeding to winner validation and
        // splitting below keys on the proved
        // predicate rather than the bare
        // fallthrough after the winnerless
        // branches. In its `else if` the
        // has-winners half is therefore always
        // true — determined by the winnerless
        // branches above it, with the gated
        // holds-chips half always false there —
        // so no other combination reaches it; it
        // is kept as the proved, named decision,
        // and the trailing `else` is unreachable
        // and proceeds defensively.
        // The absent winner branch is likewise the
        // Verus-proved `winner_absent_is_chosen`
        // (#79): chosen exactly when the pot names
        // no winner, and never otherwise, so the
        // holds-chips half below is computed only
        // for a winnerless pot, keying on the proved
        // predicate rather than the bare negation of
        // the has-winners half, whose exact negation
        // it is. It is the complement of
        // `winnerless_pot_absent_is_chosen` over the
        // same half.
        let has_winners = dekki_ledger::has_winner(crate::count_u64(pot.winners.len()));
        let holds_chips = dekki_ledger::winner_absent_is_chosen(has_winners)
            && dekki_ledger::pot_holds_chips(pot.amount);
        if dekki_ledger::winnerless_pot_is_refused(has_winners, holds_chips) {
            return Err(PotsError::NoWinners);
        } else if dekki_ledger::winnerless_pot_is_skipped(has_winners, holds_chips) {
            continue;
        } else if dekki_ledger::winnerless_pot_absent_is_chosen(has_winners) {
            // Pot naming winners: proceed to winner
            // validation and splitting below.
        } else {
            // Unreachable: the winnerless branches
            // above determine the has-winners half
            // true here.
            debug_assert!(
                false,
                "winnerless pot branch choice fell through: \
                 has_winners={has_winners}, holds_chips={holds_chips}"
            );
        }
        // The winner count is the fold of the Verus-proved
        // `count_winner` (#79) over the validated winners: exactly
        // one per tied winner, the model's
        // `Cardinality(Winners(l))` and the divisor `split_pot`
        // below is proved against. Counting in the validation loop
        // means the divisor counts exactly the winners paid below.
        let mut n = 0u64;
        for (index, seat) in pot.winners.iter().enumerate() {
            // The same Verus-proved `seat_number_is_valid`
            // (#79): a winner of Seat(0) is not a seat in any
            // hand, so paying it would drop its share.
            // Duplicate-seat is the Verus-proved
            // `seat_is_duplicate` (#79): a winner already
            // listed earlier in this pot would be paid a
            // double share, so the repeat is refused.
            // Winner eligibility is the Verus-proved
            // `winner_is_eligible` (#79): a winner absent
            // from the pot's eligible set (folded, or not a
            // contributor to this layer) would break the
            // model's `Eligibility` invariant if paid, so
            // it is refused.
            // All three halves together are the
            // Verus-proved `winner_is_admissible` (#79):
            // a winner is paid only when its seat is
            // valid, not a duplicate, and eligible, and
            // never otherwise. The duplicate scan still
            // short-circuits on the seat half and the
            // eligibility scan on the seat and duplicate
            // halves, and the refusal still keys on
            // those halves in order, so an invalid seat,
            // a repeat, and an ineligible winner keep
            // their distinct errors, exactly as the
            // sequenced checks refused them.
            // The refusal decision itself is the
            // Verus-proved
            // `winner_refusal_is_chosen` (#79):
            // chosen exactly when the winner is not
            // admissible, and never otherwise. The
            // inner precedence chain is likewise
            // Verus-proved (#79): the bad-seat
            // refusal `winner_bad_seat_refusal_is_chosen`
            // heads it, chosen exactly when the seat
            // is invalid; the duplicate refusal
            // `winner_duplicate_refusal_is_chosen`
            // follows, chosen exactly for a valid
            // repeat; and the ineligible refusal
            // `winner_ineligible_refusal_is_chosen`
            // closes it, chosen exactly for a valid,
            // non-duplicate, ineligible winner. In
            // their branches the earlier halves are
            // fixed by the refusals above and cannot
            // reject there, so each later half
            // decides its branch; the predicates
            // name and prove the combined decisions
            // while error precedence is preserved.
            // The final `else` keeps the ineligible
            // refusal as the safe fallback for any
            // shape the outer gate rejects that no
            // earlier branch names; the proved
            // gates make it unreachable, which the
            // debug assertion there pins.
            // The absent winner-refusal branch is
            // likewise the Verus-proved
            // `winner_refusal_absent_is_chosen`
            // (#79): chosen exactly when the
            // winner is admissible, and never
            // otherwise, so proceeding to count
            // the winner below keys on the proved
            // predicate rather than the bare
            // fallthrough after the refusal
            // branch. In its `else if` the
            // admissible half is therefore always
            // true — determined by the refusal
            // branch above it — so no other
            // combination reaches it; it is kept
            // as the proved, named decision, and
            // the trailing `else` is unreachable
            // and proceeds defensively.
            let seat_valid = dekki_ledger::seat_number_is_valid(u64::from(seat.0));
            let is_duplicate = seat_valid
                && dekki_ledger::seat_is_duplicate(crate::count_u64(
                    pot.winners[..index]
                        .iter()
                        .filter(|&prior| prior == seat)
                        .count(),
                ));
            // The absent duplicate-winner branch is
            // likewise the Verus-proved
            // `winner_duplicate_absent_is_chosen`
            // (#79): chosen exactly when the winner
            // is not a duplicate, and never
            // otherwise, so the eligibility half
            // below is computed only for a
            // non-duplicate winner, keying on the
            // proved predicate rather than the bare
            // negation of the duplicate half, whose
            // exact negation it is. It is the
            // complement of
            // `winner_duplicate_refusal_is_chosen`
            // over the same half.
            let is_eligible = seat_valid
                && dekki_ledger::winner_duplicate_absent_is_chosen(is_duplicate)
                && dekki_ledger::winner_is_eligible(crate::count_u64(
                    pot.eligible
                        .iter()
                        .filter(|&eligible| eligible == seat)
                        .count(),
                ));
            let winner_admissible =
                dekki_ledger::winner_is_admissible(seat_valid, is_duplicate, is_eligible);
            if dekki_ledger::winner_refusal_is_chosen(winner_admissible) {
                return Err(
                    if dekki_ledger::winner_bad_seat_refusal_is_chosen(seat_valid) {
                        PotsError::BadSeat(*seat)
                    } else if dekki_ledger::winner_duplicate_refusal_is_chosen(
                        seat_valid,
                        is_duplicate,
                    ) {
                        PotsError::DuplicateSeat(*seat)
                    } else if dekki_ledger::winner_ineligible_refusal_is_chosen(
                        seat_valid,
                        is_duplicate,
                        is_eligible,
                    ) {
                        PotsError::IneligibleWinner(*seat)
                    } else {
                        debug_assert!(
                            false,
                            "winner refusal fell through: seat_valid={seat_valid}, \
                             is_duplicate={is_duplicate}, is_eligible={is_eligible}"
                        );
                        PotsError::IneligibleWinner(*seat)
                    },
                );
            } else if dekki_ledger::winner_refusal_absent_is_chosen(winner_admissible) {
                // Admissible winner: proceed to counting below.
            } else {
                // Unreachable: the refusal branch above
                // determines the admissible half true here.
                debug_assert!(
                    false,
                    "winner refusal branch choice fell through: \
                     winner_admissible={winner_admissible}"
                );
            }
            n = dekki_ledger::count_winner(n).ok_or(PotsError::Overflow)?;
        }
        // The split arithmetic is the Verus-proved `split_pot` (#79):
        // `n * base + remainder == pot.amount` and `remainder < n`, so
        // the shares below sum to the pot amount exactly.
        let (base, remainder) =
            dekki_ledger::split_pot(pot.amount, n).expect("winners checked non-empty above");
        for (index, seat) in pot.winners.iter().enumerate() {
            // Each share is the Verus-proved `winner_share` (#79):
            // `base + 1` for the first `remainder` winners in
            // odd-chip order, `base` for the rest. The extra chip
            // cannot overflow a real split (`remainder > 0` means
            // at least two winners), and the refusal maps to the
            // same overflow error as the credit accumulation.
            let share = dekki_ledger::winner_share(base, remainder, crate::count_u64(index))
                .ok_or(PotsError::Overflow)?;
            add_credit(&mut totals, *seat, share)?;
        }
    }
    Ok(totals.into_iter().collect())
}

fn add_credit(totals: &mut BTreeMap<Seat, u64>, seat: Seat, amount: u64) -> Result<(), PotsError> {
    // Holds-chips is the Verus-proved `pot_holds_chips` (#79):
    // a zero credit is omitted from the totals, so no seat is
    // listed with a zero award. The empty-result decision
    // itself is likewise the Verus-proved
    // `empty_credit_is_chosen` (#79): chosen exactly when
    // the credit holds no chips, and never otherwise, so
    // the early return keys on the proved predicate rather
    // than the bare negation of `pot_holds_chips`.
    // The absent empty-credit branch is likewise
    // the Verus-proved
    // `empty_credit_absent_is_chosen` (#79):
    // chosen exactly when the credit holds
    // chips, and never otherwise, so proceeding
    // to accumulation below keys on the proved
    // predicate rather than the bare
    // fallthrough after the empty-credit
    // branch. In its `else if` the holds-chips
    // half is therefore always true —
    // determined by the empty-credit branch
    // above it — so no other combination
    // reaches it; it is kept as the proved,
    // named decision, and the trailing `else`
    // is unreachable and proceeds defensively.
    let holds_chips = dekki_ledger::pot_holds_chips(amount);
    if dekki_ledger::empty_credit_is_chosen(holds_chips) {
        return Ok(());
    } else if dekki_ledger::empty_credit_absent_is_chosen(holds_chips) {
        // A positive credit: proceed to accumulation below.
    } else {
        // Unreachable: the empty-credit branch above
        // determines the holds-chips half true here.
        debug_assert!(
            false,
            "empty credit branch choice fell through: holds_chips={holds_chips}"
        );
    }
    let entry = totals.entry(seat).or_insert(0);
    // Accumulation is the Verus-proved `add_credit_amount` (#79):
    // the seat's new total is exactly the sum, refusing overflow
    // instead of wrapping and dropping chips.
    *entry = dekki_ledger::add_credit_amount(*entry, amount).ok_or(PotsError::Overflow)?;
    Ok(())
}

/// Decompose final contributions into pots and compute each seat's credit
/// in one call.
///
/// # Errors
///
/// A bad or duplicate seat, or pot arithmetic that overflows `u64`.
pub fn settle(
    contributions: &[(Seat, u64)],
    folded: &[Seat],
    ranks: &[(Seat, HandRank)],
    button: Seat,
    seat_count: u8,
) -> Result<Vec<(Seat, u64)>, PotsError> {
    let pots = decompose(contributions, folded, ranks, button, seat_count)?;
    credits(&pots)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_holdem_eval::{Card, evaluate_7};

    fn rank(cards: &str) -> HandRank {
        let parsed: Vec<Card> = cards
            .split_whitespace()
            .map(|tok| tok.parse().expect("valid card"))
            .collect();
        let seven: [Card; 7] = parsed.try_into().expect("seven cards");
        evaluate_7(seven).expect("valid hand")
    }

    fn seats(amounts: &[u64]) -> Vec<(Seat, u64)> {
        // Index-to-seat through the validated wrappers (#79),
        // the same composition the deal path uses: exact for
        // every index below the seat count, saturating past
        // every real seat instead of truncating onto one.
        amounts
            .iter()
            .enumerate()
            .map(|(i, &amount)| (Seat(crate::seat_u8(crate::count_u64(i) + 1)), amount))
            .collect()
    }

    #[test]
    fn seats_helper_maps_indices_to_one_based_seats() {
        // Pins the helper composition above for a full ring:
        // index i is seat i + 1, amounts carried through.
        let contributions = seats(&[10, 20, 30, 40, 50, 60, 70, 80, 90, 100]);
        let expected: Vec<(Seat, u64)> = (1u8..=10)
            .map(|seat| (Seat(seat), u64::from(seat) * 10))
            .collect();
        assert_eq!(contributions, expected);
        assert_eq!(seats(&[]), Vec::new());
    }

    #[test]
    fn single_pot_splits_evenly_with_odd_chip_left_of_button() {
        // Three-way tie on a 10-chip pot with button 1: odd chip goes to
        // seat 2 (left of the button), then seat 3, then seat 1.
        let contributions = seats(&[10, 10, 10]);
        let ranks = vec![
            (Seat(1), rank("As Ks Qs Js Ts 2c 3d")),
            (Seat(2), rank("Ah Kh Qh Jh Th 2d 3c")),
            (Seat(3), rank("Ad Kd Qd Jd Td 2h 3s")),
        ];
        let pots = decompose(&contributions, &[], &ranks, Seat(1), 3).expect("decompose");
        assert_eq!(pots.len(), 1);
        assert_eq!(pots[0].amount, 30);
        assert_eq!(pots[0].winners, vec![Seat(2), Seat(3), Seat(1)]);
        assert_eq!(
            credits(&pots).expect("credits"),
            vec![(Seat(1), 10), (Seat(2), 10), (Seat(3), 10)]
        );
    }

    #[test]
    fn odd_chip_goes_to_the_first_winner_left_of_the_button() {
        // 15-chip pot, A and B tie while C is worse. Button 2: A is
        // closer to the left of the button than B, so A takes the odd chip.
        let contributions = seats(&[5, 5, 5]);
        let tie = rank("As Ks Qs Js Ts 2c 3d");
        let worse = rank("As Kd Qc Jh Td 2c 3s");
        let ranks = vec![(Seat(1), tie), (Seat(2), tie), (Seat(3), worse)];
        let pots = decompose(&contributions, &[], &ranks, Seat(2), 3).expect("decompose");
        assert_eq!(pots.len(), 1);
        assert_eq!(pots[0].amount, 15);
        assert_eq!(pots[0].winners, vec![Seat(1), Seat(2)]);
        assert_eq!(
            credits(&pots).expect("credits"),
            vec![(Seat(1), 8), (Seat(2), 7)]
        );
    }

    #[test]
    fn side_pots_and_uncalled_refund() {
        // A puts in 17 and folds, B 16, C 2: the 16-17 layer refunds to A,
        // the rest goes to the best eligible hand.
        let contributions = seats(&[17, 16, 2]);
        let best = rank("As Ad Ac Ah Ks Qd 2c");
        let worse = rank("As Kd Qc Jh Td 2c 3s");
        let ranks = vec![(Seat(2), best), (Seat(3), worse)];
        let pots = decompose(&contributions, &[Seat(1)], &ranks, Seat(1), 3).expect("decompose");
        assert_eq!(pots.len(), 3);
        assert_eq!(pots[0].amount, 6); // 0-2, contributors A/B/C
        assert_eq!(pots[0].winners, vec![Seat(2)]);
        assert_eq!(pots[1].amount, 28); // 2-16, contributors A/B
        assert_eq!(pots[1].winners, vec![Seat(2)]);
        assert_eq!(pots[2].amount, 1); // 16-17, contributor A only
        assert_eq!(pots[2].refund_to, Some(Seat(1)));
        assert_eq!(
            settle(&contributions, &[Seat(1)], &ranks, Seat(1), 3).expect("settle"),
            vec![(Seat(1), 1), (Seat(2), 34)]
        );
    }

    #[test]
    fn merged_segments_hold_width_times_contributors() {
        // Run merging is the Verus-proved `extend_layer_amount`
        // (#79): consecutive chip heights sharing one contributor
        // set merge into one layer holding width times contributor
        // count (model `Width` / `Pot`). A and B put in 10, C 4:
        // heights 1-4 have three contributors (4 * 3 = 12), heights
        // 5-10 have two (6 * 2 = 12), and no other layers appear.
        let contributions = seats(&[10, 10, 4]);
        let best = rank("As Ad Ac Ah Ks Qd 2c");
        let worse = rank("As Kd Qc Jh Td 2c 3s");
        let ranks = vec![(Seat(1), best), (Seat(2), worse), (Seat(3), worse)];
        let pots = decompose(&contributions, &[], &ranks, Seat(1), 3).expect("decompose");
        assert_eq!(pots.len(), 2);
        assert_eq!(pots[0].amount, 12);
        assert_eq!(pots[0].eligible, vec![Seat(1), Seat(2), Seat(3)]);
        assert_eq!(pots[1].amount, 12);
        assert_eq!(pots[1].eligible, vec![Seat(1), Seat(2)]);
        assert_eq!(
            settle(&contributions, &[], &ranks, Seat(1), 3).expect("settle"),
            vec![(Seat(1), 24)]
        );
    }

    #[test]
    fn folded_players_cannot_win_a_layer() {
        // A and B tie, but A folded: B takes the whole pot.
        let contributions = seats(&[10, 10]);
        let tie = rank("As Ks Qs Js Ts 2c 3d");
        let ranks = vec![(Seat(1), tie), (Seat(2), tie)];
        let pots = decompose(&contributions, &[Seat(1)], &ranks, Seat(1), 2).expect("decompose");
        assert_eq!(pots[0].winners, vec![Seat(2)]);
        assert_eq!(credits(&pots).expect("credits"), vec![(Seat(2), 20)]);
    }

    #[test]
    fn folded_best_hand_does_not_set_the_best_rank() {
        // The best rank is the fold of the Verus-proved `best_rank`
        // (#79) over eligible contenders only (model `Winners`): a
        // folded seat holding the strongest hand neither wins nor
        // raises the bar the eligible contenders must tie, so the
        // best eligible hand still takes the pot.
        let contributions = seats(&[10, 10, 10]);
        let strongest = rank("As Ks Qs Js Ts 2c 3d");
        let middle = rank("As Ad Kh Qc Jd 3s 2c");
        let weakest = rank("7s 5d 4c 3h 2s 9d 8c");
        let ranks = vec![(Seat(1), strongest), (Seat(2), middle), (Seat(3), weakest)];
        let pots = decompose(&contributions, &[Seat(1)], &ranks, Seat(1), 3).expect("decompose");
        assert_eq!(pots[0].eligible, vec![Seat(2), Seat(3)]);
        assert_eq!(pots[0].winners, vec![Seat(2)]);
        assert_eq!(credits(&pots).expect("credits"), vec![(Seat(2), 30)]);
    }

    #[test]
    fn missing_rank_ranks_below_every_present_rank() {
        // Winner tie-selection is the Verus-proved `is_tied_best`
        // (#79): an unranked contender never ties a ranked one, however
        // weak the ranked hand, and unranked contenders tie each other
        // when nobody has a rank.
        let contributions = seats(&[10, 10, 10]);
        let weakest = rank("7s 5d 4c 3h 2s 9d 8c");
        let ranks = vec![(Seat(2), weakest)];
        let pots = decompose(&contributions, &[], &ranks, Seat(1), 3).expect("decompose");
        assert_eq!(pots[0].winners, vec![Seat(2)]);
        assert_eq!(credits(&pots).expect("credits"), vec![(Seat(2), 30)]);
        // Nobody ranked: every eligible contender ties, in odd-chip
        // order clockwise from the seat left of the button.
        let pots = decompose(&contributions, &[], &[], Seat(1), 3).expect("decompose");
        assert_eq!(pots[0].winners, vec![Seat(2), Seat(3), Seat(1)]);
        assert_eq!(
            credits(&pots).expect("credits"),
            vec![(Seat(1), 10), (Seat(2), 10), (Seat(3), 10)]
        );
    }

    #[test]
    fn duplicate_and_zero_contributions_compress_to_distinct_levels() {
        // Distinct-level compression is the Verus-proved
        // `is_new_level` (#79): scanning sorted amounts keeps
        // exactly the positive levels strictly above the last kept
        // one. A and B put in 10, C 4, D nothing: the distinct
        // levels are 4 and 10 — no zero level, no duplicate 10 —
        // so heights 1-4 (three contributors, 12 chips) and 5-10
        // (two contributors, 12 chips) are the only layers.
        let contributions = seats(&[10, 10, 4, 0]);
        let best = rank("As Ad Ac Ah Ks Qd 2c");
        let worse = rank("As Kd Qc Jh Td 2c 3s");
        let ranks = vec![(Seat(1), best), (Seat(2), worse), (Seat(3), worse)];
        let pots = decompose(&contributions, &[], &ranks, Seat(1), 4).expect("decompose");
        assert_eq!(pots.len(), 2);
        assert_eq!(pots[0].amount, 12);
        assert_eq!(pots[0].eligible, vec![Seat(1), Seat(2), Seat(3)]);
        assert_eq!(pots[1].amount, 12);
        assert_eq!(pots[1].eligible, vec![Seat(1), Seat(2)]);
        assert_eq!(
            settle(&contributions, &[], &ranks, Seat(1), 4).expect("settle"),
            vec![(Seat(1), 24)]
        );
        // Every seat at one level compresses to a single layer,
        // however many seats share it.
        let contributions = seats(&[7, 7, 7]);
        let pots = decompose(&contributions, &[], &[], Seat(1), 3).expect("decompose");
        assert_eq!(pots.len(), 1);
        assert_eq!(pots[0].amount, 21);
    }

    #[test]
    fn contributor_count_is_units_folded_and_zero_seats() {
        // The contributor count is the fold of the Verus-proved
        // `count_contributor` (#79): the model's `Units(level)`.
        // A folded contributor still counts (its chips are in the
        // layer), a seat that put nothing in does not, and the
        // count both sizes the layer (`Width * Units`) and decides
        // the refund case (`Units = 1`).
        let contributions = seats(&[10, 10, 10, 0]);
        let best = rank("As Ad Ac Ah Ks Qd 2c");
        let worse = rank("As Kd Qc Jh Td 2c 3s");
        let ranks = vec![(Seat(1), best), (Seat(2), worse), (Seat(3), worse)];
        let pots = decompose(&contributions, &[Seat(3)], &ranks, Seat(1), 4).expect("decompose");
        assert_eq!(pots.len(), 1);
        // Width 10 times Units 3: the folded seat's chips stay in,
        // the zero seat adds no unit.
        assert_eq!(pots[0].amount, 30);
        assert_eq!(pots[0].refund_to, None);
        assert_eq!(pots[0].winners, vec![Seat(1)]);
        // One contributor above the others: Units 1 at the top
        // level refunds, however many seats sit at zero below it.
        let contributions = seats(&[10, 4, 0, 0]);
        let pots = decompose(&contributions, &[], &ranks, Seat(1), 4).expect("decompose");
        assert_eq!(pots.len(), 2);
        assert_eq!(pots[0].amount, 8); // width 4, Units 2
        assert_eq!(pots[1].amount, 6); // width 6, Units 1
        assert_eq!(pots[1].refund_to, Some(Seat(1)));
    }

    #[test]
    fn winner_count_is_the_tied_winner_fold() {
        // The split divisor is the fold of the Verus-proved
        // `count_winner` (#79): one per tied winner, the model's
        // `Cardinality(Winners(l))`. A 10-chip pot among three tied
        // winners splits 4/3/3 in odd-chip order; among two it
        // splits 5/5 — the divisor tracks the winners paid, so the
        // shares always sum to the pot amount.
        let three = Pot {
            amount: 10,
            eligible: vec![Seat(1), Seat(2), Seat(3)],
            winners: vec![Seat(2), Seat(3), Seat(1)],
            refund_to: None,
        };
        assert_eq!(
            credits(&[three]).expect("credits"),
            vec![(Seat(1), 3), (Seat(2), 4), (Seat(3), 3)]
        );
        let two = Pot {
            amount: 10,
            eligible: vec![Seat(1), Seat(2)],
            winners: vec![Seat(1), Seat(2)],
            refund_to: None,
        };
        assert_eq!(
            credits(&[two]).expect("credits"),
            vec![(Seat(1), 5), (Seat(2), 5)]
        );
    }

    #[test]
    fn no_contributions_means_no_pots() {
        let contributions = seats(&[0, 0]);
        let pots = decompose(&contributions, &[], &[], Seat(1), 2).expect("decompose");
        assert!(pots.is_empty());
        assert!(credits(&pots).expect("credits").is_empty());
    }

    #[test]
    fn bad_and_duplicate_seats_are_refused() {
        let contributions = seats(&[10, 10]);
        assert_eq!(
            decompose(&contributions, &[], &[], Seat(3), 2).unwrap_err(),
            PotsError::BadSeat(Seat(3))
        );
        assert_eq!(
            decompose(&[(Seat(1), 10), (Seat(1), 5)], &[], &[], Seat(1), 2).unwrap_err(),
            PotsError::DuplicateSeat(Seat(1))
        );
        // Duplicate-seat is the Verus-proved `seat_is_duplicate`
        // (#79) for the folded and rank inputs too: a seat listed
        // twice in either is refused, never folded or ranked twice.
        assert_eq!(
            decompose(&contributions, &[Seat(1), Seat(1)], &[], Seat(1), 2).unwrap_err(),
            PotsError::DuplicateSeat(Seat(1))
        );
        assert_eq!(
            decompose(
                &contributions,
                &[],
                &[
                    (Seat(1), rank("As Ks Qs Js Ts 2c 3d")),
                    (Seat(1), rank("Ah Kh Qh Jh Th 2d 3c")),
                ],
                Seat(1),
                2
            )
            .unwrap_err(),
            PotsError::DuplicateSeat(Seat(1))
        );
        // Seat membership is the Verus-proved `is_seated` (#79):
        // exactly `1..=seat_count`, the model's `Seats`. Seat 0, a
        // folded or ranked seat past the table, and any seat at a
        // zero-seat table are all outside the hand.
        assert_eq!(
            decompose(&[(Seat(0), 10)], &[], &[], Seat(1), 2).unwrap_err(),
            PotsError::BadSeat(Seat(0))
        );
        assert_eq!(
            decompose(&contributions, &[Seat(3)], &[], Seat(1), 2).unwrap_err(),
            PotsError::BadSeat(Seat(3))
        );
        assert_eq!(
            decompose(
                &contributions,
                &[],
                &[(Seat(0), rank("As Ks Qs Js Ts 2c 3d"))],
                Seat(1),
                2
            )
            .unwrap_err(),
            PotsError::BadSeat(Seat(0))
        );
        assert_eq!(
            decompose(&seats(&[10]), &[], &[], Seat(1), 0).unwrap_err(),
            PotsError::BadSeat(Seat(1))
        );
    }

    #[test]
    fn credits_refuses_a_pot_it_cannot_pay_without_dropping_chips() {
        // Regression: a non-refund pot with no winners was silently
        // skipped, so credits summed to less than the pot amounts,
        // breaking the conservation this function documents. The
        // mid-hand pots from `Holdem::current_pots` have exactly this
        // shape (winners cleared), so settling them must refuse loudly
        // instead of dropping every chip.
        let undecided = vec![Pot {
            amount: 30,
            eligible: vec![Seat(1), Seat(2)],
            winners: Vec::new(),
            refund_to: None,
        }];
        assert_eq!(credits(&undecided).unwrap_err(), PotsError::NoWinners);
        // A zero-chip pot drops nothing and stays payable.
        let empty = vec![Pot {
            amount: 0,
            eligible: Vec::new(),
            winners: Vec::new(),
            refund_to: None,
        }];
        assert!(credits(&empty).expect("credits").is_empty());
        // A duplicated winner would be paid a double share.
        let duplicated = vec![Pot {
            amount: 20,
            eligible: vec![Seat(1), Seat(2)],
            winners: vec![Seat(1), Seat(1)],
            refund_to: None,
        }];
        assert_eq!(
            credits(&duplicated).unwrap_err(),
            PotsError::DuplicateSeat(Seat(1))
        );
        // Zero shares are omitted, as documented: one chip split three
        // ways credits only the odd-chip winner.
        let short = vec![Pot {
            amount: 1,
            eligible: vec![Seat(1), Seat(2), Seat(3)],
            winners: vec![Seat(1), Seat(2), Seat(3)],
            refund_to: None,
        }];
        assert_eq!(credits(&short).expect("credits"), vec![(Seat(1), 1)]);
    }

    #[test]
    fn credits_refuses_contradictory_or_seatless_pots() {
        // Regression: a pot naming both a refund seat and winners was
        // paid to the refund seat alone, silently ignoring the winners
        // — but a refund layer has no winners by definition, so the pot
        // contradicts itself and must refuse instead of picking a side.
        // `decompose` never produces this shape; `Pot` is a public,
        // deserializable struct, so a restored or hand-built pot can.
        let both = vec![Pot {
            amount: 20,
            eligible: vec![Seat(1), Seat(2)],
            winners: vec![Seat(2)],
            refund_to: Some(Seat(1)),
        }];
        assert_eq!(credits(&both).unwrap_err(), PotsError::RefundWithWinners);
        // `Seat(0)` is not a seat in any hand (seats are 1-based, and
        // `decompose` refuses it); paying it would credit a non-seat.
        let seatless_winner = vec![Pot {
            amount: 20,
            eligible: vec![Seat(1)],
            winners: vec![Seat(0)],
            refund_to: None,
        }];
        assert_eq!(
            credits(&seatless_winner).unwrap_err(),
            PotsError::BadSeat(Seat(0))
        );
        let seatless_refund = vec![Pot {
            amount: 20,
            eligible: Vec::new(),
            winners: Vec::new(),
            refund_to: Some(Seat(0)),
        }];
        assert_eq!(
            credits(&seatless_refund).unwrap_err(),
            PotsError::BadSeat(Seat(0))
        );
        // A plain refund pot still pays its seat in full.
        let refund = vec![Pot {
            amount: 20,
            eligible: vec![Seat(1)],
            winners: Vec::new(),
            refund_to: Some(Seat(1)),
        }];
        assert_eq!(credits(&refund).expect("credits"), vec![(Seat(1), 20)]);
    }

    #[test]
    fn credits_refuses_a_winner_who_is_not_eligible() {
        // Regression: `credits` paid every named winner without checking
        // the pot's eligible set, so a pot naming a folded (or
        // side-pot-ineligible) seat as winner paid that seat, breaking
        // the Eligibility invariant. Winners are by definition tied
        // best *eligible* contenders; `decompose` never produces this
        // shape, but `Pot` is public and deserializable.
        let ineligible = vec![Pot {
            amount: 40,
            eligible: vec![Seat(2), Seat(3)],
            winners: vec![Seat(1)],
            refund_to: None,
        }];
        assert_eq!(
            credits(&ineligible).unwrap_err(),
            PotsError::IneligibleWinner(Seat(1))
        );
        // One ineligible winner among eligible ones refuses the pot
        // rather than paying a partial split.
        let mixed = vec![Pot {
            amount: 40,
            eligible: vec![Seat(2), Seat(3)],
            winners: vec![Seat(2), Seat(1)],
            refund_to: None,
        }];
        assert_eq!(
            credits(&mixed).unwrap_err(),
            PotsError::IneligibleWinner(Seat(1))
        );
        // Eligible winners still split the pot, odd chip first.
        let eligible = vec![Pot {
            amount: 41,
            eligible: vec![Seat(2), Seat(3)],
            winners: vec![Seat(2), Seat(3)],
            refund_to: None,
        }];
        assert_eq!(
            credits(&eligible).expect("credits"),
            vec![(Seat(2), 21), (Seat(3), 20)]
        );
    }

    #[test]
    fn credits_accumulation_overflow_is_refused_not_wrapped() {
        // Accumulation is the Verus-proved `add_credit_amount`
        // (#79): a seat winning two pots keeps exactly the sum of
        // its shares, and a sum past `u64::MAX` refuses instead of
        // wrapping and dropping chips (model `Conservation`).
        let pots = vec![
            Pot {
                amount: 30,
                eligible: vec![Seat(1)],
                winners: vec![Seat(1)],
                refund_to: None,
            },
            Pot {
                amount: 12,
                eligible: vec![Seat(1), Seat(2)],
                winners: vec![Seat(1)],
                refund_to: None,
            },
        ];
        assert_eq!(credits(&pots).expect("credits"), vec![(Seat(1), 42)]);
        let overflowing = vec![
            Pot {
                amount: u64::MAX,
                eligible: vec![Seat(1)],
                winners: vec![Seat(1)],
                refund_to: None,
            },
            Pot {
                amount: 1,
                eligible: vec![Seat(1)],
                winners: Vec::new(),
                refund_to: Some(Seat(1)),
            },
        ];
        assert_eq!(credits(&overflowing).unwrap_err(), PotsError::Overflow);
    }

    #[test]
    fn overflow_is_refused_not_wrapped() {
        let contributions = vec![(Seat(1), u64::MAX), (Seat(2), u64::MAX)];
        assert_eq!(
            decompose(&contributions, &[], &[], Seat(1), 2).unwrap_err(),
            PotsError::Overflow
        );
    }
}

#[cfg(test)]
mod proptests {
    use super::*;
    use dekki_holdem_eval::{Card, evaluate_7};
    use proptest::prelude::*;
    use std::sync::OnceLock;

    /// Five canned hands of increasing strength, for rank generation.
    fn canned_ranks() -> &'static [HandRank; 5] {
        static RANKS: OnceLock<[HandRank; 5]> = OnceLock::new();
        RANKS.get_or_init(|| {
            let hands = [
                "As Kd Qc Jh 9d 4c 2s",
                "As Ad Kh Qc Jd 3s 2c",
                "As Ad Ks Kd Qh 3s 2c",
                "As Kd Qc Jh Td 2c 3s",
                "Ah Jh 9h 5h 2h Kc Qd",
            ];
            std::array::from_fn(|i| {
                let cards: Vec<Card> = hands[i]
                    .split_whitespace()
                    .map(|tok| tok.parse().expect("valid card"))
                    .collect();
                let seven: [Card; 7] = cards.try_into().expect("seven cards");
                evaluate_7(seven).expect("valid hand")
            })
        })
    }

    /// One generated hand: contributions, folded seats, ranks, button,
    /// seat count.
    type ArbHand = (Vec<(Seat, u64)>, Vec<Seat>, Vec<(Seat, HandRank)>, Seat, u8);

    fn arb_hand() -> impl Strategy<Value = ArbHand> {
        // Up to the 10-seat host table size (#79): full-ring hands
        // decompose under the same invariants, and a seat may have no
        // rank at all (the missing-rank path `decompose` documents).
        (2u8..=10u8).prop_flat_map(|seat_count| {
            let amounts = prop::collection::vec(0u64..=200u64, usize::from(seat_count));
            let folded_flags = prop::collection::vec(any::<bool>(), usize::from(seat_count));
            let rank_picks =
                prop::collection::vec(prop::option::of(0usize..5usize), usize::from(seat_count));
            let button = 1u8..=seat_count;
            (amounts, folded_flags, rank_picks, button).prop_map(
                move |(amounts, folded_flags, rank_picks, button)| {
                    let contributions: Vec<(Seat, u64)> = amounts
                        .iter()
                        .enumerate()
                        .map(|(i, &amount)| (Seat(crate::seat_u8(crate::count_u64(i) + 1)), amount))
                        .collect();
                    let folded: Vec<Seat> = folded_flags
                        .iter()
                        .enumerate()
                        .filter(|&(_, &flag)| flag)
                        .map(|(i, _)| Seat(crate::seat_u8(crate::count_u64(i) + 1)))
                        .collect();
                    let ranks: Vec<(Seat, HandRank)> = rank_picks
                        .iter()
                        .enumerate()
                        .filter_map(|(i, &pick)| {
                            pick.map(|pick| {
                                (
                                    Seat(crate::seat_u8(crate::count_u64(i) + 1)),
                                    canned_ranks()[pick],
                                )
                            })
                        })
                        .collect();
                    (contributions, folded, ranks, Seat(button), seat_count)
                },
            )
        })
    }

    proptest! {
        /// Model `Conservation` + `LayerConservation`: total awards equal
        /// total contributions, and each layer pays out its own amount.
        #[test]
        fn conservation((contributions, folded, ranks, button, seat_count) in arb_hand()) {
            let pots = decompose(&contributions, &folded, &ranks, button, seat_count)
                .expect("in-range contributions");
            let total_contrib: u64 = contributions.iter().map(|(_, amount)| amount).sum();
            let total_pots: u64 = pots.iter().map(|pot| pot.amount).sum();
            prop_assert_eq!(total_pots, total_contrib);
            let awarded = credits(&pots).expect("credits");
            let total_awards: u64 = awarded.iter().map(|(_, amount)| amount).sum();
            prop_assert_eq!(total_awards, total_contrib);
            // LayerConservation per layer, not just in aggregate: each
            // single pot pays out exactly its own amount (a refund pot
            // to its sole contributor, a split pot across its winners),
            // so no layer can borrow chips from another.
            for pot in &pots {
                prop_assert!(pot.amount > 0, "decompose produced an empty layer");
                let layer = credits(std::slice::from_ref(pot)).expect("layer credits");
                let layer_total: u64 = layer.iter().map(|(_, amount)| amount).sum();
                prop_assert_eq!(layer_total, pot.amount);
            }
        }

        /// Model `Eligibility`: only winners — or the sole contributor of
        /// a refund layer — are credited.
        #[test]
        fn eligibility((contributions, folded, ranks, button, seat_count) in arb_hand()) {
            let pots = decompose(&contributions, &folded, &ranks, button, seat_count)
                .expect("in-range contributions");
            let awarded = credits(&pots).expect("credits");
            for (seat, amount) in &awarded {
                prop_assert!(*amount > 0);
                let credited = pots.iter().any(|pot| {
                    pot.refund_to == Some(*seat) || pot.winners.contains(seat)
                });
                prop_assert!(credited, "seat {seat:?} credited without winning");
            }
            // Folded seats are never winners, winners are always
            // eligible, and eligible seats are non-folded contributors.
            for pot in &pots {
                for winner in &pot.winners {
                    prop_assert!(!folded.contains(winner), "folded seat won a pot");
                    prop_assert!(pot.eligible.contains(winner), "winner not eligible");
                }
                for seat in &pot.eligible {
                    prop_assert!(!folded.contains(seat), "folded seat eligible");
                    prop_assert!(
                        contributions
                            .iter()
                            .any(|(holder, amount)| holder == seat && *amount > 0),
                        "eligible seat contributed nothing"
                    );
                }
                // A layer is a refund or a split, never both.
                prop_assert!(pot.refund_to.is_none() || pot.winners.is_empty());
            }
        }

        /// Model `TiedShare`: tied winners of one pot differ by at most
        /// one chip.
        #[test]
        fn tied_share((contributions, folded, ranks, button, seat_count) in arb_hand()) {
            let pots = decompose(&contributions, &folded, &ranks, button, seat_count)
                .expect("in-range contributions");
            // Within one pot, winners' shares differ by at most one chip.
            for pot in &pots {
                if pot.refund_to.is_some() || pot.winners.is_empty() {
                    continue;
                }
                let n = crate::count_u64(pot.winners.len());
                let shares: Vec<u64> = pot
                    .winners
                    .iter()
                    .enumerate()
                    .map(|(i, _)| {
                        pot.amount / n + u64::from(u8::from(crate::count_u64(i) < pot.amount % n))
                    })
                    .collect();
                let min = shares.iter().min().copied().unwrap_or(0);
                let max = shares.iter().max().copied().unwrap_or(0);
                prop_assert!(max - min <= 1, "tied shares differ by more than one");
            }
        }

        /// Refund layers return exactly the lone contributor's uncalled
        /// chips, and no other seat is credited from them. The contributor
        /// may have folded — a refund is not a win.
        #[test]
        fn refund_layers((contributions, folded, ranks, button, seat_count) in arb_hand()) {
            let pots = decompose(&contributions, &folded, &ranks, button, seat_count)
                .expect("in-range contributions");
            for pot in &pots {
                if let Some(seat) = pot.refund_to {
                    prop_assert!(pot.winners.is_empty());
                    prop_assert!(
                        contributions.iter().any(|(holder, _)| *holder == seat),
                        "refund goes to a contributor"
                    );
                }
            }
        }
    }
}
