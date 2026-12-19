//! The pot layer amount and payout split built by Cargo and proved by
//! Verus (#79).
//!
//! A merged pot layer holds its height times its contributor count,
//! and a layer that splits among tied winners pays every winner the
//! same base share, with the odd chips going one at a time to the
//! first winners in odd-chip order (`spec/HoldemPots.tla`, `Width`
//! and `TiedShare`). These functions are that arithmetic: the
//! Hold'em module calls [`layer_amount`] for every layer instead of
//! multiplying inline, and `pots::credits` calls [`split_pot`] for
//! every split pot instead of dividing inline. The solver does not
//! unfold `u64` div/mod into the contract's identity on its own, so
//! the split proof needs the fundamental div/mod lemmas — and proof
//! code cannot live in a `verus_spec` body, which is plain Rust. The
//! definitions therefore appear twice below, once for Cargo and once
//! inside `verus!` with the contracts; the executable bodies are
//! identical apart from the proof block, and the ledger tests pin
//! both at the public API.
//!
//! The contracts are the arithmetic and selection halves of #79's Verus acceptance
//! criteria. [`layer_amount`] pins a merged layer's amount to its
//! height times its contributor count — the decomposition step that
//! turns contribution levels into pot amounts (`spec/HoldemPots.tla`,
//! `Width`) — refusing an inverted range or a product that overflows
//! `u64` instead of wrapping. [`split_pot`] pins the payout: with
//! `odd` winners receiving one extra chip, total awards are
//! `winners * base + odd`, equal to the pot amount, and every share
//! is `base` or `base + 1`, so tied shares differ by at most one
//! chip and no share is negative (`u64`). Contributor, eligibility, and
//! refund selection are proved the same way below
//! ([`contributes_to_layer`], [`eligible_for_layer`],
//! [`is_refund_layer`]: the model's `Contributors`, `Contenders`, and
//! `Refund` cases), as is contributor-set equality between levels
//! ([`same_contributor_membership`]: the per-seat half of the
//! model's `Contributors(h) = Contributors(l)` in `Width`), as are
//! winner tie-selection and odd-chip order
//! ([`is_tied_best`], [`best_rank`], [`odd_chip_distance`]: the
//! tied-best and maximum halves of the model's `Winners` and its
//! `Distance`), as is the run-merging
//! step ([`extend_layer_amount`]: extending a merged run by one
//! same-contributor segment adds that segment's width times the
//! contributor count, the model's `Width`/`Pot` merging), and
//! distinct-level compression ([`is_new_level`]: scanning amounts in
//! ascending order keeps exactly the positive levels strictly above
//! the last kept one, the model's `Levels`), and credit accumulation
//! ([`add_credit_amount`]: adding one share or refund to a seat's
//! credit total yields exactly the sum, refusing overflow, the
//! accumulation half of the model's `Conservation`), and
//! contributor counting ([`count_contributor`]: folding one seat
//! into a layer's contributor count adds one exactly when the seat
//! contributes to the level, the model's `Units`), and winner
//! counting ([`count_winner`]: folding one tied winner into the
//! winner count adds exactly one, the divisor in the model's
//! `TiedShare`), and seat membership
//! ([`is_seated`]: a seat is in the hand exactly when it lies in
//! `1..=seat_count`, the model's `Seats`), and the clockwise seat
//! successor ([`next_clockwise_seat`]: a seated seat advances by one
//! and the last seat wraps to seat 1, the model's `NextCW`), and the
//! exact call amount ([`call_payment`]: a call pays the lesser of
//! the stack behind and what is owed, the model's
//! `Min(stack[p], owed)` in `Call(p)`, `spec/HoldemBetting.tla`),
//! and the minimum full wager target ([`min_full_wager_target`]:
//! the current bet plus the last full raise size, saturating
//! instead of wrapping, the model's `minFullTarget` in
//! `WagerTo(p, target)`), and the action-reopening predicate
//! ([`may_raise_after`]: a seat may raise again exactly when it
//! has not acted this street or the bet has risen by at least the
//! last full raise since it acted, the model's `MayRaise`), and
//! the uncalled-excess amount ([`uncalled_excess_amount`]: a unique
//! positive top street bet returns exactly its excess over the
//! second-highest bet, the model's `UncalledInfo`), and the legal
//! wager range ([`wager_range`]: the offered minimum-to-all-in
//! target range, the model's `minFullTarget`/`maxTarget` in
//! `WagerTo`), the posted blind ([`blind_payment`]: the lesser of
//! stack and blind, the model's `Min(initStack, blind)` at the
//! deal), and the opening current bet
//! ([`opening_current_bet`]: the larger posted blind, the model's
//! `MaxOf` over street bets in `Init`), and the per-seat
//! needs-action predicate ([`seat_needs_action`]: a contender with
//! chips still to act, the model's `NeedsAction`), the
//! street-close predicate ([`street_ready_to_close`]: at most one
//! contender remains or nobody needs to act, the model's
//! `StreetReadyToClose`), the per-seat can-act predicate
//! ([`seat_can_act`]: a contender that still holds chips, the
//! model's `CanAct`), and the per-seat contender predicate
//! ([`seat_is_contender`]: a seat that has not folded, the model's
//! `Contenders`), and the free-check predicate
//! ([`check_is_free`]: the seat has already matched the current
//! bet, the model's `streetBet[p] = currentBet` in `Check(p)`), and
//! the owes-chips predicate ([`seat_owes_chips`]: the seat is below
//! the current bet, the model's `streetBet[p] < currentBet` guard
//! shared by `Call(p)` and `Fold(p)`), and the wager-target
//! legality predicate ([`wager_target_is_legal`]: the target guards
//! of the model's `WagerTo(p, target)` — above the current bet, at
//! most the all-in total, and full or all-in), and the full-raise
//! classification predicate ([`wager_is_full`]: the target reaches
//! the minimum full target, the model's `isFull` in
//! `WagerTo(p, target)`), and the last-full-raise update
//! ([`next_last_full_raise`]: a full wager resizes `lastFullRaise`
//! to its raise size over the current bet and a short all-in
//! leaves it unchanged, the model's `newFullRaise` in
//! `WagerTo(p, target)`), and the wager additional-chips amount
//! ([`wager_additional_chips`]: the gap between a cumulative
//! target and the street bet, the model's `delta` in
//! `WagerTo(p, target)`), and the all-in total
//! ([`max_wager_target`]: the street bet plus the whole stack
//! behind, refusing overflow, the model's `maxTarget` in
//! `WagerTo(p, target)`), and the offered all-in total
//! ([`offered_all_in_total`]: that total offered exactly when
//! chips remain behind and it is legal as a call not exceeding
//! the current bet or as a wager, the model's `Call(p)` and
//! `WagerTo(p, maxTarget)` cases), and the wager-offer guard
//! ([`wager_may_be_offered`]: a bet or raise may be offered
//! exactly when action has reopened for the seat and another
//! contender still holds chips, the `MayRaise` and other-`CanAct`
//! guards of the model's `WagerTo(p, target)`), the last-acted
//! marker consistency predicate
//! ([`last_acted_marker_consistent`]: a present marker equals
//! the street bet and a missing marker only preflop or with
//! nothing wagered, the model's `lastActedBet` invariant), and
//! the contribution consistency predicate
//! ([`contribution_consistent`]: the cumulative contribution
//! covers the street bet and equals it preflop, the model's
//! `contribution`/`streetBet` invariant), and the seat-count
//! validity predicate ([`seat_count_is_valid`]: a table seats
//! 2..=10, the engine's `MAX_SEATS` bound), and the
//! enough-players predicate ([`has_enough_players`]: at least
//! two seats hold chips, so a hand can be dealt), and the
//! heads-up predicate ([`is_heads_up`]: exactly two seats hold
//! chips, so the button is the small blind and acts first
//! preflop), the stacks/seats match predicate
//! ([`stacks_match_seats`]: one stack entry per seat, so every
//! seat's chips are accounted for at the deal), and the
//! all-in predicate ([`seat_is_all_in`]: no chips remain
//! behind, so the seat can take no further betting action), and
//! the eligible-seat predicate ([`seat_is_eligible`]: the seat
//! holds chips, so it is dealt in and can hold the button), and
//! the turn-ownership predicate ([`seat_holds_turn`]: the
//! recorded turn names this seat, the model's `p = turn` guard
//! shared by every betting action), and the pot-holds-chips
//! predicate ([`pot_holds_chips`]: a positive amount must be
//! paid out and a zero amount credits nobody, the payout half
//! of the model's `LayerConservation`), and the
//! all-in-is-call predicate ([`all_in_is_call`]: an all-in
//! target not exceeding the current bet is a call, the model's
//! `Call(p)` case at `target = maxTarget`, while a target above
//! it is a wager), and the other-seat predicate
//! ([`seat_is_other`]: a seat distinct from the acting seat,
//! the `q # p` half of the model's other-`CanAct` guard
//! `\E q \in CanAct(folded, stack) : q # p` in
//! `WagerTo(p, target)`), the payee-seat validity
//! predicate ([`seat_number_is_valid`]: seats are 1-based, the
//! model's `ActiveSeats == 1..nSeats`, so seat 0 is not a seat
//! in any hand and can never be paid), the uncalled-excess
//! scan step ([`uncalled_scan_step`]: folding one seat's street
//! bet into the running top/second/tied triple, the scan half
//! of the model's `UncalledInfo`), and the capped seat count
//! ([`capped_seat_count`]: the effective seat count never
//! exceeds the per-seat array capacity, so a restored or
//! hand-built state cannot index past the arrays), and the
//! contribution after the uncalled-excess return
//! ([`contribution_after_excess_return`]: virtually returning
//! the excess from a seat's contribution for the mid-hand pot
//! view never takes it below zero), and the stack after moving
//! chips into the pot ([`stack_after_moving_to_pot`]: debiting
//! a seat's stack by the amount escrowed is exact, and an
//! amount above the stack is refused instead of wrapping), and
//! the street bet after moving chips into the pot
//! ([`street_bet_after_moving_to_pot`]: crediting a seat's
//! street bet by the amount escrowed is exact, and a sum above
//! `u64::MAX` is refused instead of wrapping), and the
//! contribution after moving chips into the pot
//! ([`contribution_after_moving_to_pot`]: crediting a seat's
//! hand contribution by the amount escrowed is exact, and a sum
//! above `u64::MAX` is refused instead of wrapping), and the
//! stack after the uncalled-excess return
//! ([`stack_after_excess_return`]: crediting the owner's stack
//! by the excess returned at street close is exact, and a sum
//! above `u64::MAX` is refused instead of wrapping), and the
//! contribution after the uncalled-excess debit
//! ([`contribution_after_excess_debit`]: debiting the owner's
//! contribution by the excess returned at street close is
//! exact, and an excess above the contribution is refused
//! instead of wrapping), and the stack after a fold win
//! ([`stack_after_fold_win`]: crediting the sole contender's
//! stack by the whole pot is exact, and a sum above
//! `u64::MAX` is refused instead of wrapping).
//! The Hold'em module calls them instead of comparing or
//! multiplying inline. Whole-decomposition conservation stays in the
//! Hold'em module under proptest.

// The standalone verifier enables this cfg without a Cargo dependency on
// vstd; the cfg is declared in the workspace Cargo.toml so a typo still warns.

#[cfg(dekki_verus)]
use vstd::prelude::*;

/// Split `amount` chips among `winners` tied winners.
///
/// Returns `(base, odd)`: every winner receives `base` chips and the
/// first `odd` winners in odd-chip order receive one extra chip, so
/// total awards equal `amount` exactly. `None` when there are no
/// winners to split among.
#[cfg(not(dekki_verus))]
pub fn split_pot(amount: u64, winners: u64) -> Option<(u64, u64)> {
    if winners == 0 {
        return None;
    }
    Some((amount / winners, amount % winners))
}

// The verified definition: same executable body as above, plus the
// contract and the div/mod lemmas the solver needs to discharge it.
#[cfg(dekki_verus)]
verus! {
    pub fn split_pot(amount: u64, winners: u64) -> (result: Option<(u64, u64)>)
        ensures
            match result {
                None => winners == 0,
                Some((base, odd)) => winners > 0
                    && (odd as int) < (winners as int)
                    && (amount as int)
                        == (base as int) * (winners as int) + (odd as int),
            },
    {
        if winners == 0 {
            return None;
        }
        let base = amount / winners;
        let odd = amount % winners;
        proof {
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
                amount as int,
                winners as int,
            );
            vstd::arithmetic::div_mod::lemma_mod_bound(amount as int, winners as int);
            // The fundamental lemma states the identity with the
            // factors the other way round; commutativity is the
            // nonlinear step the solver will not take unprompted.
            assert((base as int) * (winners as int)
                == (winners as int) * (base as int))
                by (nonlinear_arith);
        }
        Some((base, odd))
    }
}

/// Chips in one merged pot layer: the layer spans contribution
/// levels `(run_start, run_end]` and every one of its `contributors`
/// seats put in the full height, so the layer holds
/// `(run_end - run_start) * contributors` chips.
///
/// `None` when the range is inverted (`run_end < run_start`) or the
/// product overflows `u64` — the caller refuses the decomposition
/// rather than wrapping the amount.
#[cfg(not(dekki_verus))]
pub fn layer_amount(run_start: u64, run_end: u64, contributors: u64) -> Option<u64> {
    run_end.checked_sub(run_start)?.checked_mul(contributors)
}

// The verified definition: same executable body as above, plus the
// contract pinning the amount to height times contributor count and
// the refusal to exactly the inverted-range and overflow cases.
#[cfg(dekki_verus)]
verus! {
    pub fn layer_amount(run_start: u64, run_end: u64, contributors: u64)
        -> (result: Option<u64>)
        ensures
            match result {
                None => run_end < run_start
                    || ((run_end as int) - (run_start as int))
                        * (contributors as int)
                        > u64::MAX as int,
                Some(amount) => run_start <= run_end
                    && (amount as int)
                        == ((run_end as int) - (run_start as int))
                            * (contributors as int),
            },
    {
        run_end.checked_sub(run_start)?.checked_mul(contributors)
    }
}

/// Chips in a merged pot layer after extending the run by one more
/// segment: the run already holds `amount_so_far` chips from its
/// earlier segments, and the new segment spans contribution levels
/// `(segment_start, segment_end]` with the same `contributors` seats,
/// so merging it in adds `(segment_end - segment_start) *
/// contributors` chips — the model's run merging, where `Width`
/// counts the consecutive chip heights sharing one contributor set
/// and `Pot == Width * Units` (`spec/HoldemPots.tla`).
///
/// `None` when the segment is inverted (`segment_end <
/// segment_start`) or the merged total overflows `u64` — the caller
/// refuses the decomposition rather than wrapping the amount.
#[cfg(not(dekki_verus))]
pub fn extend_layer_amount(
    amount_so_far: u64,
    segment_start: u64,
    segment_end: u64,
    contributors: u64,
) -> Option<u64> {
    amount_so_far.checked_add(layer_amount(segment_start, segment_end, contributors)?)
}

// The verified definition: same executable body as above, plus the
// contract pinning the merged total to the amount so far plus the
// segment's width times its contributor count, and the refusal to
// exactly the inverted-segment and overflow cases. The body calls
// the verified `layer_amount`, so its contract discharges the
// segment half.
#[cfg(dekki_verus)]
verus! {
    pub fn extend_layer_amount(
        amount_so_far: u64,
        segment_start: u64,
        segment_end: u64,
        contributors: u64,
    ) -> (result: Option<u64>)
        ensures
            match result {
                None => segment_end < segment_start
                    || (amount_so_far as int)
                        + ((segment_end as int) - (segment_start as int))
                            * (contributors as int)
                        > u64::MAX as int,
                Some(total) => segment_start <= segment_end
                    && (total as int)
                        == (amount_so_far as int)
                            + ((segment_end as int) - (segment_start as int))
                                * (contributors as int),
            },
    {
        amount_so_far.checked_add(layer_amount(segment_start, segment_end, contributors)?)
    }
}

/// Whether `level` is kept when compressing contribution amounts
/// scanned in ascending order into the distinct positive levels:
/// kept exactly when it is a positive level (the model's
/// `Levels == 1..MaxContribution`, `spec/HoldemPots.tla` — zero is
/// not a layer) and strictly above `previous_kept`, the last level
/// kept so far. Duplicate amounts and zero contributions drop out,
/// so the kept levels are the distinct positive contribution
/// levels in strictly ascending order, and every segment between
/// consecutive kept levels has one contributor set.
#[cfg(not(dekki_verus))]
pub fn is_new_level(level: u64, previous_kept: Option<u64>) -> bool {
    level > 0
        && match previous_kept {
            None => true,
            Some(previous) => previous < level,
        }
}

// The verified definition: same executable body as above, plus the
// contract pinning the keep decision to exactly a positive level
// strictly above the last kept one.
#[cfg(dekki_verus)]
verus! {
    pub fn is_new_level(level: u64, previous_kept: Option<u64>) -> (result: bool)
        ensures
            result == (level > 0
                && match previous_kept {
                    None => true,
                    Some(previous) => previous < level,
                }),
    {
        level > 0
            && match previous_kept {
                None => true,
                Some(previous) => previous < level,
            }
    }
}

/// Whether a seat that contributed `contribution` chips in total is a
/// contributor to the pot layer at height `level`: the model's
/// `Contributors(l) == {i : contribution[i] >= l}` over positive
/// levels (`spec/HoldemPots.tla`). Level zero is not a layer, so no
/// seat contributes to it however much it put in.
#[cfg(not(dekki_verus))]
pub fn contributes_to_layer(contribution: u64, level: u64) -> bool {
    level > 0 && contribution >= level
}

// The verified definition: same executable body as above, plus the
// contract pinning contributor selection to exactly the model's
// `Contributors` set at a positive level.
#[cfg(dekki_verus)]
verus! {
    pub fn contributes_to_layer(contribution: u64, level: u64) -> (result: bool)
        ensures
            result == (level > 0 && contribution >= level),
    {
        level > 0 && contribution >= level
    }
}

/// Whether a seat that contributed `contribution` chips in total has
/// the same contributor membership at levels `level_a` and
/// `level_b`: it contributes to both layers or to neither — the
/// per-seat half of the model's contributor-set equality
/// `Contributors(h) = Contributors(l)` (`spec/HoldemPots.tla`,
/// `Width`), so two levels share one contributor set, and their
/// segments merge into one run, exactly when every seat's
/// membership is unchanged between them.
#[cfg(not(dekki_verus))]
pub fn same_contributor_membership(contribution: u64, level_a: u64, level_b: u64) -> bool {
    contributes_to_layer(contribution, level_a) == contributes_to_layer(contribution, level_b)
}

// The verified definition: same executable body as above, plus the
// contract pinning membership equality to contributing to both
// levels or neither. The body calls the verified
// `contributes_to_layer`, so its contract discharges each half.
#[cfg(dekki_verus)]
verus! {
    pub fn same_contributor_membership(contribution: u64, level_a: u64, level_b: u64)
        -> (result: bool)
        ensures
            result == ((level_a > 0 && contribution >= level_a)
                == (level_b > 0 && contribution >= level_b)),
    {
        contributes_to_layer(contribution, level_a)
            == contributes_to_layer(contribution, level_b)
    }
}

/// Whether a seat can win the pot layer at height `level`: a
/// contributor that has not folded — the model's
/// `Contenders(l) == Contributors(l) \ folded`
/// (`spec/HoldemPots.tla`). A folded contributor's chips stay in the
/// layer but the seat cannot win it.
#[cfg(not(dekki_verus))]
pub fn eligible_for_layer(contribution: u64, level: u64, folded: bool) -> bool {
    contributes_to_layer(contribution, level) && !folded
}

// The verified definition: same executable body as above, plus the
// contract pinning eligibility to exactly the model's `Contenders`
// set. The body calls the verified `contributes_to_layer`, so its
// contract discharges the contributor half.
#[cfg(dekki_verus)]
verus! {
    pub fn eligible_for_layer(contribution: u64, level: u64, folded: bool)
        -> (result: bool)
        ensures
            result == (level > 0 && contribution >= level && !folded),
    {
        contributes_to_layer(contribution, level) && !folded
    }
}

/// Whether a pot layer with `contributors` contributor seats refunds
/// instead of splitting: the model's `Refund` case, a sole
/// contributor whose chips were never called (`Units(l) = 1`,
/// `spec/HoldemPots.tla`). The refund goes to that one contributor
/// even if it folded; every multi-contributor layer splits among its
/// eligible contenders.
#[cfg(not(dekki_verus))]
pub fn is_refund_layer(contributors: u64) -> bool {
    contributors == 1
}

// The verified definition: same executable body as above, plus the
// contract pinning the refund decision to exactly the
// single-contributor case.
#[cfg(dekki_verus)]
verus! {
    pub fn is_refund_layer(contributors: u64) -> (result: bool)
        ensures
            result == (contributors == 1),
    {
        contributors == 1
    }
}

/// Whether a contender whose packed hand rank is `rank` is tied for
/// the best rank `best` among the layer's eligible contenders: the
/// tied-best half of the model's
/// `Winners(l) == {i \in Contenders(l) : \A j \in Contenders(l) :
/// rank[i] >= rank[j]}` (`spec/HoldemPots.tla`), once the caller has
/// taken `best` as the maximum. A missing rank (`None`) ranks below
/// every present rank, so an unranked contender ties only when no
/// contender has a rank, and a ranked contender never ties with a
/// missing best.
#[cfg(not(dekki_verus))]
pub fn is_tied_best(rank: Option<u64>, best: Option<u64>) -> bool {
    match (rank, best) {
        (Some(rank), Some(best)) => rank == best,
        (None, None) => true,
        _ => false,
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning tie-selection to exactly equal packed ranks, with
// a missing rank tied only against a missing best.
#[cfg(dekki_verus)]
verus! {
    pub fn is_tied_best(rank: Option<u64>, best: Option<u64>) -> (result: bool)
        ensures
            match (rank, best) {
                (Some(rank), Some(best)) => result == (rank == best),
                (None, None) => result,
                _ => !result,
            },
    {
        match (rank, best) {
            (Some(rank), Some(best)) => rank == best,
            (None, None) => true,
            _ => false,
        }
    }
}

/// The best packed hand rank so far after folding in one more
/// contender's rank: the greater of the two, with a missing rank
/// below every present rank — the maximum half of the model's
/// `Winners(l) == {i \in Contenders(l) : \A j \in Contenders(l) :
/// rank[i] >= rank[j]}` (`spec/HoldemPots.tla`). Folding every
/// eligible contender's rank through this step ends at the true
/// maximum, which is the `best` [`is_tied_best`] is proved against;
/// the result is missing only when no contender folded in so far
/// has a rank. The Hold'em module also folds each revealed hand
/// through this step in the showdown reveal loop, so the bar a
/// later contender must beat or tie is the best hand shown so
/// far, not the first or last shown.
#[cfg(not(dekki_verus))]
pub fn best_rank(best_so_far: Option<u64>, rank: Option<u64>) -> Option<u64> {
    match (best_so_far, rank) {
        (Some(best), Some(rank)) => Some(best.max(rank)),
        (Some(best), None) => Some(best),
        (None, rank) => rank,
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the result to one of the two ranks, at least
// each present rank, and missing exactly when both are missing.
#[cfg(dekki_verus)]
verus! {
    pub fn best_rank(best_so_far: Option<u64>, rank: Option<u64>) -> (result: Option<u64>)
        ensures
            (result is None) == (best_so_far is None && rank is None),
            match result {
                None => true,
                Some(best) => (best_so_far == Some(best) || rank == Some(best))
                    && (match best_so_far {
                        None => true,
                        Some(previous) => best >= previous,
                    })
                    && (match rank {
                        None => true,
                        Some(candidate) => best >= candidate,
                    }),
            },
    {
        match (best_so_far, rank) {
            (Some(best), Some(rank)) => Some(best.max(rank)),
            (Some(best), None) => Some(best),
            (None, rank) => rank,
        }
    }
}

/// Odd-chip order distance: how far clockwise `seat` sits from the
/// seat left of the button, so the seat left of the button is 0 and
/// the button itself is last — the model's
/// `Distance(i) == (i - button - 1) % Cardinality(Seats)`
/// (`spec/HoldemPots.tla`). Seats are `1..=seat_count`.
///
/// `None` when the seat or the button is outside the hand, rather
/// than wrapping the modular arithmetic onto a seat that is not
/// there.
#[cfg(not(dekki_verus))]
pub fn odd_chip_distance(seat: u64, button: u64, seat_count: u64) -> Option<u64> {
    if seat_count == 0 || seat == 0 || seat > seat_count || button == 0 || button > seat_count {
        return None;
    }
    // `(seat - button - 1) mod seat_count`, split at the button so no
    // intermediate sum can overflow: clockwise of the button the
    // distance is the plain gap, at or behind it the gap wraps past
    // the last seat.
    Some(if seat > button {
        seat - button - 1
    } else {
        seat_count - (button - seat) - 1
    })
}

// The verified definition: same executable body as above, plus the
// contract pinning the distance to the model's `Distance`: below
// `seat_count`, and stepping `distance + 1` seats clockwise from the
// button lands on the seat, wrapping past the last seat at most
// once. The refusal is exactly the out-of-hand cases.
#[cfg(dekki_verus)]
verus! {
    pub fn odd_chip_distance(seat: u64, button: u64, seat_count: u64)
        -> (result: Option<u64>)
        ensures
            match result {
                None => seat_count == 0
                    || seat == 0
                    || seat > seat_count
                    || button == 0
                    || button > seat_count,
                Some(distance) => 1 <= seat
                    && seat <= seat_count
                    && 1 <= button
                    && button <= seat_count
                    && distance < seat_count
                    && ((distance as int) + (button as int) + 1 == seat as int
                        || (distance as int) + (button as int) + 1
                            == (seat as int) + (seat_count as int)),
            },
    {
        if seat_count == 0 || seat == 0 || seat > seat_count || button == 0 || button > seat_count
        {
            return None;
        }
        Some(if seat > button {
            seat - button - 1
        } else {
            seat_count - (button - seat) - 1
        })
    }
}

/// One tied winner's share of a split pot: the winner at position
/// `index` in odd-chip order receives `base + 1` chips when it is
/// among the first `odd` winners (the odd chips from
/// [`split_pot`]) and `base` otherwise — the per-winner half of
/// the model's `TiedShare`, so every share is `base` or
/// `base + 1` and tied shares differ by at most one chip
/// (`spec/HoldemPots.tla`).
///
/// `None` only when the extra chip would overflow `u64` — the
/// caller refuses the payout rather than wrapping the share.
/// A split from [`split_pot`] never reaches it (`odd > 0` means at
/// least two winners, so `base` is at most half the pot).
#[cfg(not(dekki_verus))]
pub fn winner_share(base: u64, odd: u64, index: u64) -> Option<u64> {
    if index < odd {
        base.checked_add(1)
    } else {
        Some(base)
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the share to `base + 1` exactly for the first
// `odd` positions and `base` for the rest, with refusal exactly
// the overflowing extra chip.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_share(base: u64, odd: u64, index: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => index < odd && base == u64::MAX,
                Some(share) => (index < odd
                        && (share as int) == (base as int) + 1)
                    || (index >= odd && share == base),
            },
    {
        if index < odd {
            base.checked_add(1)
        } else {
            Some(base)
        }
    }
}

/// A seat's credit total after adding one more share or refund:
/// `total_so_far + amount` exactly, so accumulating every pot's
/// payout through this step preserves the sum of the payouts — the
/// accumulation half of the model's `Conservation` and
/// `LayerConservation` (`spec/HoldemPots.tla`), where total awards
/// equal total contributions and each layer pays out its amount.
///
/// `None` only when the total would overflow `u64` — the caller
/// refuses the payout rather than wrapping the total and silently
/// dropping chips.
#[cfg(not(dekki_verus))]
pub fn add_credit_amount(total_so_far: u64, amount: u64) -> Option<u64> {
    total_so_far.checked_add(amount)
}

// The verified definition: same executable body as above, plus the
// contract pinning the new total to exactly the sum of the total so
// far and the added amount, with refusal exactly the overflowing
// sum.
#[cfg(dekki_verus)]
verus! {
    pub fn add_credit_amount(total_so_far: u64, amount: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (total_so_far as int) + (amount as int) > u64::MAX as int,
                Some(total) => (total as int)
                    == (total_so_far as int) + (amount as int),
            },
    {
        total_so_far.checked_add(amount)
    }
}

/// A pot layer's contributor count after folding in one more seat:
/// one more exactly when the seat contributed at least `level`
/// chips — the counting step of the model's
/// `Units(l) == Cardinality(Contributors(l))`
/// (`spec/HoldemPots.tla`), which both `Pot(l) == Width(l) *
/// Units(l)` and the `Refund` case `Units(l) = 1` are stated
/// against. Folding every seat through this step ends at
/// `Units(level)`; a folded contributor still counts, because its
/// chips are in the layer even though it cannot win it.
///
/// `None` only when the count would overflow `u64` — the caller
/// refuses the decomposition rather than wrapping the count and
/// sizing the layer (or deciding the refund) from a wrapped value.
#[cfg(not(dekki_verus))]
pub fn count_contributor(count_so_far: u64, contribution: u64, level: u64) -> Option<u64> {
    if contributes_to_layer(contribution, level) {
        count_so_far.checked_add(1)
    } else {
        Some(count_so_far)
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the new count to the count so far plus one
// exactly for a contributor to the level, with refusal exactly the
// overflowing increment. The body calls the verified
// `contributes_to_layer`, so its contract discharges the selection
// half.
#[cfg(dekki_verus)]
verus! {
    pub fn count_contributor(count_so_far: u64, contribution: u64, level: u64)
        -> (result: Option<u64>)
        ensures
            match result {
                None => level > 0
                    && contribution >= level
                    && count_so_far == u64::MAX,
                Some(count) => (count as int)
                    == (count_so_far as int)
                        + (if level > 0 && contribution >= level {
                            1int
                        } else {
                            0int
                        }),
            },
    {
        if contributes_to_layer(contribution, level) {
            count_so_far.checked_add(1)
        } else {
            Some(count_so_far)
        }
    }
}

/// A split pot's winner count after folding in one more tied
/// winner: exactly one more — the counting step of the model's
/// `Cardinality(Winners(l))` (`spec/HoldemPots.tla`), the divisor
/// `TiedShare` splits the layer amount by and the count
/// [`split_pot`] is proved against. Folding every tied winner
/// through this step ends at that cardinality, so the divisor the
/// caller hands `split_pot` is the number of winners it then pays
/// a [`winner_share`] to, one per fold step.
///
/// `None` only when the count would overflow `u64` — the caller
/// refuses the payout rather than wrapping the count and splitting
/// by a wrapped divisor.
#[cfg(not(dekki_verus))]
pub fn count_winner(count_so_far: u64) -> Option<u64> {
    count_so_far.checked_add(1)
}

// The verified definition: same executable body as above, plus the
// contract pinning the new count to exactly the count so far plus
// one, with refusal exactly the overflowing increment.
#[cfg(dekki_verus)]
verus! {
    pub fn count_winner(count_so_far: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => count_so_far == u64::MAX,
                Some(count) => (count as int) == (count_so_far as int) + 1,
            },
    {
        count_so_far.checked_add(1)
    }
}

/// Whether `seat` is a seat in a hand of `seat_count` seats: seats
/// are `1..=seat_count`, so membership is exactly that range — the
/// model's `Seats` (`spec/HoldemPots.tla`), which `Init` states as
/// `button \in Seats`, `folded \subseteq Seats`, and the domains
/// of `contribution` and `rank`. Seat 0 is never in the hand, a
/// seat past the table is not either, and a zero seat count seats
/// nobody, so the caller refuses such seats instead of decomposing
/// pots for a seat that is not there.
#[cfg(not(dekki_verus))]
pub fn is_seated(seat: u64, seat_count: u64) -> bool {
    seat >= 1 && seat <= seat_count
}

// The verified definition: same executable body as above, plus the
// contract pinning membership to exactly the `1..=seat_count`
// range, with seat 0 and seats past the table outside it.
#[cfg(dekki_verus)]
verus! {
    pub fn is_seated(seat: u64, seat_count: u64) -> (result: bool)
        ensures
            result == (1 <= seat && seat <= seat_count),
    {
        seat >= 1 && seat <= seat_count
    }
}

/// The next seat clockwise from `seat` in a hand of `seat_count`
/// seats: a seated seat advances by one and the last seat wraps to
/// seat 1 — the model's `NextCW(p, n) == (p % n) + 1`
/// (`spec/HoldemBetting.tla`), which anchors the blind seats, the
/// preflop and postflop first actors, turn advance, and show order.
/// A seat at or past the count also wraps to seat 1, preserving the
/// Hold'em helpers' existing degenerate-input wrap, and seat 0
/// advances to seat 1.
#[cfg(not(dekki_verus))]
pub fn next_clockwise_seat(seat: u64, seat_count: u64) -> u64 {
    if seat >= seat_count { 1 } else { seat + 1 }
}

// The verified definition: same executable body as above, plus the
// contract pinning a seated seat's successor to the model's
// `NextCW` — one clockwise, wrapping from the last seat to seat 1
// and staying seated — with the degenerate wrap preserved.
#[cfg(dekki_verus)]
verus! {
    pub fn next_clockwise_seat(seat: u64, seat_count: u64) -> (result: u64)
        ensures
            seat < seat_count ==> result == seat + 1,
            seat >= seat_count ==> result == 1,
            (1 <= seat && seat <= seat_count) ==> (1 <= result && result <= seat_count),
    {
        if seat >= seat_count {
            1
        } else {
            seat + 1
        }
    }
}

/// The exact chips a call pays: a seat that has committed
/// `street_bet` on this street against a `current_bet` owes the
/// difference, and pays it in full when its `stack` covers it, or
/// its whole stack when short — an all-in call for less. That is
/// the model's `paid == Min(stack[p], owed)` with
/// `owed == currentBet - streetBet[p]` in `Call(p)`
/// (`spec/HoldemBetting.tla`), the server-computed exact call
/// amount the view carries (`CallOption`). The payment never
/// exceeds the stack behind or the amount owed, so a call cannot
/// overpay into the pot or commit chips the seat does not hold.
///
/// `None` when nothing is owed (`street_bet >= current_bet`): the
/// seat has matched (or, in a restored state, over-matched) the
/// bet, so there is no call to make and the caller offers check or
/// refuses the action instead.
#[cfg(not(dekki_verus))]
pub fn call_payment(stack: u64, current_bet: u64, street_bet: u64) -> Option<u64> {
    if street_bet >= current_bet {
        None
    } else if stack < current_bet - street_bet {
        Some(stack)
    } else {
        Some(current_bet - street_bet)
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the payment to the model's `Min(stack, owed)` —
// refusal exactly when nothing is owed, the whole stack exactly
// when short, and exactly what is owed when the stack covers it.
#[cfg(dekki_verus)]
verus! {
    pub fn call_payment(stack: u64, current_bet: u64, street_bet: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => street_bet >= current_bet,
                Some(paid) =>
                    street_bet < current_bet
                    && paid <= stack
                    && paid <= current_bet - street_bet
                    && (stack < current_bet - street_bet ==> paid == stack)
                    && (stack >= current_bet - street_bet ==> paid == current_bet - street_bet),
            },
    {
        if street_bet >= current_bet {
            None
        } else if stack < current_bet - street_bet {
            Some(stack)
        } else {
            Some(current_bet - street_bet)
        }
    }
}

/// The minimum cumulative street total for a full bet or raise:
/// `current_bet + last_full_raise`, the model's
/// `minFullTarget == currentBet + lastFullRaise` in
/// `WagerTo(p, target)` (`spec/HoldemBetting.tla`) — the lower end
/// of the legal raise range the view carries (`WagerOption`, capped
/// there at the all-in total when only a short all-in raise is
/// possible) and the threshold that classifies a wager as a full
/// raise. The sum saturates at `u64::MAX` instead of wrapping, so
/// the minimum full target never falls below the current bet: a
/// restored state with extreme values cannot make a short wager
/// count as a full raise by overflow. Engine states cannot reach
/// the saturation: the deal-time stack sum is checked.
#[cfg(not(dekki_verus))]
pub fn min_full_wager_target(current_bet: u64, last_full_raise: u64) -> u64 {
    current_bet.saturating_add(last_full_raise)
}

// The verified definition: same executable body as above, plus the
// contract pinning the target to the model's `minFullTarget` —
// exactly `currentBet + lastFullRaise` when that sum fits, the
// `u64` ceiling when it would overflow, and never below the
// current bet either way.
#[cfg(dekki_verus)]
verus! {
    pub fn min_full_wager_target(current_bet: u64, last_full_raise: u64) -> (result: u64)
        ensures
            result >= current_bet,
            (current_bet as int) + (last_full_raise as int) <= (u64::MAX as int)
                ==> (result as int)
                    == (current_bet as int) + (last_full_raise as int),
            (current_bet as int) + (last_full_raise as int) > (u64::MAX as int)
                ==> result == u64::MAX,
    {
        current_bet.saturating_add(last_full_raise)
    }
}

/// Whether a seat may bet or raise again on this street: it has not
/// yet voluntarily acted (`last_acted_bet` is `None`, the model's
/// `lab[p] = -1`), or the current bet has risen by at least the
/// last full raise size since it last acted — the model's
/// `MayRaise(p, lab, cur, lfr) == lab[p] = -1 \/ (cur - lab[p]) >=
/// lfr` (`spec/HoldemBetting.tla`), the standard TDA per-player
/// reopening rule, so a short all-in raise that lifts the bet by
/// less than a full raise does not reopen raising for a seat that
/// already acted. The subtraction saturates, so a marker above the
/// current bet (never in engine states, where the marker is the
/// seat's own street bet) counts as no rise instead of underflowing
/// into a reopening.
#[cfg(not(dekki_verus))]
pub fn may_raise_after(
    last_acted_bet: Option<u64>,
    current_bet: u64,
    last_full_raise: u64,
) -> bool {
    match last_acted_bet {
        None => true,
        Some(last) => current_bet.saturating_sub(last) >= last_full_raise,
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning reopening to exactly the model's `MayRaise` —
// not yet acted, or a rise of at least `last_full_raise` since the
// seat last acted, with the saturating subtraction counting a
// marker above the current bet as no rise.
#[cfg(dekki_verus)]
verus! {
    pub fn may_raise_after(
        last_acted_bet: Option<u64>,
        current_bet: u64,
        last_full_raise: u64,
    ) -> (result: bool)
        ensures
            match last_acted_bet {
                None => result,
                Some(last) => result
                    == (current_bet.saturating_sub(last) >= last_full_raise),
            },
    {
        match last_acted_bet {
            None => true,
            Some(last) => current_bet.saturating_sub(last) >= last_full_raise,
        }
    }
}

/// The uncalled excess a street close returns to its owner: when
/// one seat's street bet `top` is positive, untied (`tied_top` is
/// false), and above the second-highest street bet `second`, the
/// excess is exactly `top - second` — the model's
/// `UncalledInfo(ActiveSeats, streetBet)` in `CloseStreet`
/// (`spec/HoldemBetting.tla`): `hasExcess` exactly when the top
/// seat is unique and `top > 0`, with `excess == top - second`.
/// Returning it leaves the owner matched at the second-highest
/// bet, so no chip nobody called stays in the pot. `None` when
/// the top is tied, zero, or not above the second-highest bet
/// (the last never in engine states, where `second` is the
/// maximum over the other seats): there is nothing to return.
#[cfg(not(dekki_verus))]
pub fn uncalled_excess_amount(top: u64, second: u64, tied_top: bool) -> Option<u64> {
    if tied_top || top <= second {
        None
    } else {
        Some(top - second)
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the return to exactly the model's
// `UncalledInfo` — some positive excess exactly when the top is
// untied and above the second-highest bet, and returning it
// leaves the owner matched at that second-highest bet.
#[cfg(dekki_verus)]
verus! {
    pub fn uncalled_excess_amount(top: u64, second: u64, tied_top: bool) -> (result: Option<u64>)
        ensures
            match result {
                None => tied_top || top <= second,
                Some(excess) =>
                    !tied_top
                    && top > second
                    && excess > 0
                    && excess == top - second
                    && second + excess == top,
            },
    {
        if tied_top || top <= second {
            None
        } else {
            Some(top - second)
        }
    }
}

/// The legal wager range a seat may wager to on this street: the
/// cumulative street totals from the minimum offered target to the
/// all-in total. The all-in total is the model's
/// `maxTarget == streetBet[p] + stack[p]` and the minimum full
/// bet/raise target is `minFullTarget == currentBet +
/// lastFullRaise` in `WagerTo(p, target)`
/// (`spec/HoldemBetting.tla`), where a legal target exceeds
/// `currentBet`, does not exceed `maxTarget`, and is either full
/// or all-in. The offered range is therefore
/// `(min(minFullTarget, maxTarget), maxTarget)`: capped at the
/// all-in total when only a short all-in raise is possible, so
/// the range is never inverted and its top is exactly the all-in
/// total. The minimum full target saturates (see
/// [`min_full_wager_target`]), so an extreme restored state cannot
/// wrap it below the current bet.
///
/// `None` when the all-in total overflows `u64` (a restored state;
/// engine states cannot overflow, as the deal-time stack sum is
/// checked) or does not exceed `current_bet`: the seat can at most
/// call, so there is no bet or raise to offer. The caller still
/// applies the model's other `WagerTo` guards (reopening and
/// another contender with chips).
#[cfg(not(dekki_verus))]
pub fn wager_range(
    street_bet: u64,
    stack: u64,
    current_bet: u64,
    last_full_raise: u64,
) -> Option<(u64, u64)> {
    let max_target = street_bet.checked_add(stack)?;
    if max_target <= current_bet {
        None
    } else {
        let min_full = min_full_wager_target(current_bet, last_full_raise);
        Some((
            if min_full < max_target {
                min_full
            } else {
                max_target
            },
            max_target,
        ))
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the range to exactly the model's
// `minFullTarget`/`maxTarget` — refusal exactly on overflow or an
// all-in total that does not exceed the current bet, and otherwise
// a non-inverted range topping out at the all-in total whose
// minimum is the full-raise target, capped at that total when only
// a short all-in raise is possible. The body calls the verified
// `min_full_wager_target`, so its contract discharges the
// saturation half.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_range(
        street_bet: u64,
        stack: u64,
        current_bet: u64,
        last_full_raise: u64,
    ) -> (result: Option<(u64, u64)>)
        ensures
            match result {
                None => (street_bet as int) + (stack as int) > u64::MAX as int
                    || (street_bet as int) + (stack as int)
                        <= (current_bet as int),
                Some((min_target, max_target)) =>
                    (max_target as int)
                        == (street_bet as int) + (stack as int)
                    && max_target > current_bet
                    && min_target >= current_bet
                    && min_target <= max_target
                    && ((current_bet as int) + (last_full_raise as int)
                            <= (max_target as int)
                        ==> (min_target as int)
                            == (current_bet as int)
                                + (last_full_raise as int))
                    && ((current_bet as int) + (last_full_raise as int)
                            > (max_target as int)
                        ==> min_target == max_target),
            },
    {
        let max_target = street_bet.checked_add(stack)?;
        if max_target <= current_bet {
            None
        } else {
            let min_full = min_full_wager_target(current_bet, last_full_raise);
            Some((
                if min_full < max_target {
                    min_full
                } else {
                    max_target
                },
                max_target,
            ))
        }
    }
}

/// The blind a seat posts at the deal: the full blind when its
/// `stack` covers it, or its whole stack when short — a short-stack
/// blind all-in. That is the model's `sbAmt == Min(initStack[sbS],
/// SmallBlind)` and `bbAmt == Min(initStack[bbS], BigBlind)` in the
/// deal action (`spec/HoldemBetting.tla`), so the opening
/// `currentBet` is the larger posted blind and a seat never posts
/// chips it does not hold. A zero stack posts nothing (the seat
/// sits out, folded, in the engine) and a zero blind posts
/// nothing.
#[cfg(not(dekki_verus))]
pub fn blind_payment(stack: u64, blind: u64) -> u64 {
    if stack < blind { stack } else { blind }
}

// The verified definition: same executable body as above, plus the
// contract pinning the payment to exactly the model's
// `Min(initStack, blind)` — never above the stack or the blind,
// the whole stack exactly when short, and the full blind exactly
// when the stack covers it.
#[cfg(dekki_verus)]
verus! {
    pub fn blind_payment(stack: u64, blind: u64) -> (result: u64)
        ensures
            result <= stack,
            result <= blind,
            stack < blind ==> result == stack,
            stack >= blind ==> result == blind,
    {
        if stack < blind {
            stack
        } else {
            blind
        }
    }
}

/// The opening `current_bet` at the deal: the larger of the two
/// posted blinds. That is the model's `cur == MaxOf(1..nSeats, sb)`
/// with `currentBet = cur` in `Init` (`spec/HoldemBetting.tla`),
/// where the only nonzero street bets are the posted blinds
/// `sbAmt` and `bbAmt` (see [`blind_payment`]) on two distinct
/// seats, so the maximum over every seat is the maximum of the
/// two postings. When the big-blind seat is short and posts less
/// than the small blind, the small blind is the bet to match; when
/// both post nothing, the opening bet is zero.
#[cfg(not(dekki_verus))]
pub fn opening_current_bet(small_posted: u64, big_posted: u64) -> u64 {
    if small_posted < big_posted {
        big_posted
    } else {
        small_posted
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the opening bet to exactly the model's `MaxOf`
// over the two posted blinds — never below either posting, the
// big posting exactly when it is the larger, and the small
// posting otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn opening_current_bet(small_posted: u64, big_posted: u64) -> (result: u64)
        ensures
            result >= small_posted,
            result >= big_posted,
            small_posted < big_posted ==> result == big_posted,
            small_posted >= big_posted ==> result == small_posted,
    {
        if small_posted < big_posted {
            big_posted
        } else {
            small_posted
        }
    }
}

/// Whether one seat still needs to act on the current street: the
/// per-seat half of the model's `NeedsAction`
/// (`spec/HoldemBetting.tla`). Only a contender with chips behind
/// can act (`CanAct == {p \in Contenders : stack[p] > 0}`, so a
/// folded or all-in seat never needs action). When at most one
/// contender holds chips (`can_act_count <= 1`), that seat needs
/// action only while it still owes chips to match `current_bet` —
/// nobody is left to bet against, so a matched seat does not act
/// again just because it has not voluntarily acted. Otherwise a
/// contender with chips needs action exactly when it has not yet
/// voluntarily acted this street (`last_acted_bet` is `None`, the
/// model's `lab[p] = -1`; posting a blind does not count) or it
/// still owes chips. Filtering every seat through this predicate
/// gives the model's `NeedsAction` set, which drives turn advance
/// and `StreetReadyToClose`.
#[cfg(not(dekki_verus))]
pub fn seat_needs_action(
    folded: bool,
    stack: u64,
    street_bet: u64,
    current_bet: u64,
    last_acted_bet: Option<u64>,
    can_act_count: u64,
) -> bool {
    !folded
        && stack > 0
        && if can_act_count <= 1 {
            street_bet < current_bet
        } else {
            match last_acted_bet {
                None => true,
                Some(_) => street_bet < current_bet,
            }
        }
}

// The verified definition: same executable body as above, plus the
// contract pinning the decision to exactly the model's
// `NeedsAction` membership — a contender with chips, owing chips
// when at most one contender can act, and not yet acted or owing
// chips otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_needs_action(
        folded: bool,
        stack: u64,
        street_bet: u64,
        current_bet: u64,
        last_acted_bet: Option<u64>,
        can_act_count: u64,
    ) -> (result: bool)
        ensures
            result == (!folded
                && stack > 0
                && if can_act_count <= 1 {
                    street_bet < current_bet
                } else {
                    match last_acted_bet {
                        None => true,
                        Some(_) => street_bet < current_bet,
                    }
                }),
    {
        !folded
            && stack > 0
            && if can_act_count <= 1 {
                street_bet < current_bet
            } else {
                match last_acted_bet {
                    None => true,
                    Some(_) => street_bet < current_bet,
                }
            }
    }
}

/// Whether the current street is ready to close: the model's
/// `StreetReadyToClose` (`spec/HoldemBetting.tla`) reduced to the
/// two cardinalities it compares — `Cardinality(Contenders(f)) <= 1`
/// (a fold win: at most one seat has not folded, so no further
/// action can change the outcome) or `NeedsAction(...) = {}` (no
/// seat still needs to act, per [`seat_needs_action`]). Either
/// condition alone closes the street; with two or more contenders
/// and anyone still to act, betting continues.
#[cfg(not(dekki_verus))]
pub fn street_ready_to_close(contender_count: u64, needs_action_count: u64) -> bool {
    contender_count <= 1 || needs_action_count == 0
}

// The verified definition: same executable body as above, plus the
// contract pinning the decision to exactly the model's
// `StreetReadyToClose` disjunction over the contender and
// needs-action cardinalities.
#[cfg(dekki_verus)]
verus! {
    pub fn street_ready_to_close(
        contender_count: u64,
        needs_action_count: u64,
    ) -> (result: bool)
        ensures
            result == (contender_count <= 1 || needs_action_count == 0),
    {
        contender_count <= 1 || needs_action_count == 0
    }
}

/// Whether one seat can still act: the per-seat half of the
/// model's `CanAct(f, st) == {p \in Contenders(f) : st[p] > 0}`
/// (`spec/HoldemBetting.tla`), where `Contenders(f)` is the seats
/// that have not folded. A folded seat never acts again this hand,
/// and a contender with no chips behind is all-in, so neither can
/// act; a contender holding any chips can. Filtering every seat
/// through this predicate gives the model's `CanAct` set, whose
/// cardinality drives [`seat_needs_action`]'s at-most-one case and
/// the other-contender guard on wagers.
#[cfg(not(dekki_verus))]
pub fn seat_can_act(folded: bool, stack: u64) -> bool {
    !folded && stack > 0
}

// The verified definition: same executable body as above, plus the
// contract pinning the decision to exactly the model's `CanAct`
// membership — not folded and holding chips.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_can_act(folded: bool, stack: u64) -> (result: bool)
        ensures
            result == (!folded && stack > 0),
    {
        !folded && stack > 0
    }
}

/// Whether one seat is still a contender: the per-seat half of the
/// model's `Contenders(f) == ActiveSeats \ f`
/// (`spec/HoldemBetting.tla`). A seat that has not folded remains a
/// contender whatever chips it still holds behind — an all-in seat
/// is still in the hand and eligible for the pots it contributed
/// to — while a folded seat is out of the hand entirely. Filtering
/// every seated seat through this predicate gives the model's
/// `Contenders` set, whose cardinality drives
/// [`street_ready_to_close`]'s fold-win case and which
/// [`seat_can_act`] and [`seat_needs_action`] narrow further.
/// Its negation likewise builds the folded-seat lists pot
/// decomposition consumes (mid-hand and at settlement), and
/// the predicate itself gates rule-authorized reveal, so a
/// folded seat is never eligible for a pot or shown.
#[cfg(not(dekki_verus))]
pub fn seat_is_contender(folded: bool) -> bool {
    !folded
}

// The verified definition: same executable body as above, plus the
// contract pinning the decision to exactly the model's
// `Contenders` membership — not folded.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_contender(folded: bool) -> (result: bool)
        ensures
            result == !folded,
    {
        !folded
    }
}

/// Whether one seat may check for free: the bet-matching half of
/// the model's `Check(p)` (`spec/HoldemBetting.tla`), whose guard
/// is `streetBet[p] = currentBet`. A seat that has already matched
/// the current bet — including the opening seat on a street where
/// nobody has bet, both at zero — owes nothing and may check;
/// below the current bet it owes chips and must call, fold, or
/// raise instead, and above it (a restored state no engine street
/// produces, since a wager raises `current_bet` with the bet) the
/// guard likewise refuses a check. The remaining `Check(p)`
/// conditions — the seat is the turn and the street is not ready
/// to close — stay with the Hold'em module, which calls this for
/// both the offered option and the applied action so they agree.
#[cfg(not(dekki_verus))]
pub fn check_is_free(street_bet: u64, current_bet: u64) -> bool {
    street_bet == current_bet
}

// The verified definition: same executable body as above, plus the
// contract pinning the decision to exactly the model's
// `Check(p)` bet-matching guard — street bet equals current bet.
#[cfg(dekki_verus)]
verus! {
    pub fn check_is_free(street_bet: u64, current_bet: u64) -> (result: bool)
        ensures
            result == (street_bet == current_bet),
    {
        street_bet == current_bet
    }
}

/// Whether one seat still owes chips to match the current bet: the
/// guard the model's `Call(p)` and `Fold(p)` share
/// (`spec/HoldemBetting.tla`), `streetBet[p] < currentBet`. A seat
/// below the current bet must call, fold, or raise — it cannot
/// check — while a seat that has matched the bet (including a
/// fresh street at zero) owes nothing, and a seat above it (a
/// restored state no engine street produces, since a wager raises
/// `current_bet` with the bet) likewise owes nothing, so neither
/// call nor fold is offered or applied. This is the exact
/// complement of the matched case in [`check_is_free`] together
/// with the above-the-bet refusal there, and [`call_payment`]
/// returns `Some` exactly when this holds. The remaining
/// `Call(p)`/`Fold(p)` conditions — the seat is the turn and the
/// street is not ready to close — stay with the Hold'em module,
/// which calls this for the offered fold option and the applied
/// fold and short all-in call guards so they agree.
#[cfg(not(dekki_verus))]
pub fn seat_owes_chips(street_bet: u64, current_bet: u64) -> bool {
    street_bet < current_bet
}

// The verified definition: same executable body as above, plus the
// contract pinning the decision to exactly the model's
// `Call(p)`/`Fold(p)` guard — street bet below current bet.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_owes_chips(street_bet: u64, current_bet: u64) -> (result: bool)
        ensures
            result == (street_bet < current_bet),
    {
        street_bet < current_bet
    }
}

/// Whether a cumulative street total `target` is a legal wager
/// target: the target guards of the model's `WagerTo(p, target)`
/// (`spec/HoldemBetting.tla`) — `target > currentBet`,
/// `target <= maxTarget` (the all-in total,
/// `streetBet[p] + stack[p]`), and `isFull \/ isAllIn`, where
/// `isFull == target >= minFullTarget`
/// ([`min_full_wager_target`]) and `isAllIn == target = maxTarget`.
/// So a short raise below the minimum full target is legal only
/// when it puts the seat all-in, and no target above the all-in
/// total or at or below the current bet is legal. The extra
/// `target > street_bet` floor is the applied guard for restored
/// states, whose street bet may sit above `current_bet`: a target
/// between them would underflow the additional-chips subtraction.
/// Engine states have `street_bet <= current_bet`, where the floor
/// adds nothing. The remaining `WagerTo` conditions — reopening
/// ([`may_raise_after`]), another contender with chips, the turn,
/// and the street not ready to close — stay with the Hold'em
/// module, which calls this for the applied wager guard so it
/// agrees with the offered [`wager_range`].
#[cfg(not(dekki_verus))]
pub fn wager_target_is_legal(
    target: u64,
    current_bet: u64,
    street_bet: u64,
    max_target: u64,
    min_full_target: u64,
) -> bool {
    target > current_bet
        && target > street_bet
        && target <= max_target
        && (target >= min_full_target || target == max_target)
}

// The verified definition: same executable body as above, plus the
// contract pinning the decision to exactly the model's
// `WagerTo(p, target)` target guards — above the current bet and
// the seat's street bet, at most the all-in total, and full or
// all-in.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_target_is_legal(
        target: u64,
        current_bet: u64,
        street_bet: u64,
        max_target: u64,
        min_full_target: u64,
    ) -> (result: bool)
        ensures
            result == (target > current_bet
                && target > street_bet
                && target <= max_target
                && (target >= min_full_target || target == max_target)),
    {
        target > current_bet
            && target > street_bet
            && target <= max_target
            && (target >= min_full_target || target == max_target)
    }
}

/// Whether a wager to cumulative street total `target` is a full
/// bet or raise: the model's `isFull == target >= minFullTarget`
/// in `WagerTo(p, target)` (`spec/HoldemBetting.tla`), where
/// `minFullTarget` is [`min_full_wager_target`] — the current bet
/// plus the last full raise size. Reaching the minimum exactly
/// is full, and so is any larger target; below it, a legal wager
/// is only a short all-in ([`wager_target_is_legal`]), which does
/// not reopen the action for seats that have acted and does not
/// resize `lastFullRaise`. The Hold'em module calls this for the
/// classification `check_wager` returns, so the applied wager's
/// full/short decision is the same proved predicate the model's
/// `isFull` names rather than an inline comparison.
#[cfg(not(dekki_verus))]
pub fn wager_is_full(target: u64, min_full_target: u64) -> bool {
    target >= min_full_target
}

// The verified definition: same executable body as above, plus the
// contract pinning the decision to exactly the model's `isFull`
// in `WagerTo(p, target)` — target at or above the minimum full
// target.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_is_full(target: u64, min_full_target: u64) -> (result: bool)
        ensures
            result == (target >= min_full_target),
    {
        target >= min_full_target
    }
}

/// The `lastFullRaise` a wager to cumulative street total
/// `target` leaves behind: the model's
/// `newFullRaise == IF isFull THEN target - currentBet ELSE
/// lastFullRaise` in `WagerTo(p, target)`
/// (`spec/HoldemBetting.tla`), where `isFull` is
/// [`wager_is_full`]. A full bet or raise resizes the last full
/// raise to its own size over the current bet — the amount the
/// next full raise must at least match, measured from the new
/// current bet — while a short all-in below the minimum full
/// target leaves it unchanged, so it neither reopens the action
/// nor shrinks the next minimum raise. The subtraction saturates,
/// so a target at or below the current bet (never a legal wager:
/// [`wager_target_is_legal`] requires `target > currentBet`)
/// counts as a zero-size raise instead of underflowing. The
/// Hold'em module calls this when applying a wager, so the
/// recorded raise size is the same proved update the model's
/// `newFullRaise` names rather than an inline conditional
/// subtraction.
#[cfg(not(dekki_verus))]
pub fn next_last_full_raise(
    is_full: bool,
    target: u64,
    current_bet: u64,
    last_full_raise: u64,
) -> u64 {
    if is_full {
        target.saturating_sub(current_bet)
    } else {
        last_full_raise
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the update to exactly the model's
// `newFullRaise` in `WagerTo(p, target)` — a full wager leaves
// `target - currentBet` (saturating at zero for a target at or
// below the current bet, which no legal wager reaches), and a
// short all-in leaves `lastFullRaise` unchanged.
#[cfg(dekki_verus)]
verus! {
    pub fn next_last_full_raise(
        is_full: bool,
        target: u64,
        current_bet: u64,
        last_full_raise: u64,
    ) -> (result: u64)
        ensures
            !is_full ==> result == last_full_raise,
            is_full && target >= current_bet
                ==> result == target - current_bet
                    && current_bet + result == target,
            is_full && target < current_bet ==> result == 0,
    {
        if is_full {
            target.saturating_sub(current_bet)
        } else {
            last_full_raise
        }
    }
}

/// The additional chips a wager to cumulative street total
/// `target` moves from the seat's stack into the pot: the model's
/// `delta == target - streetBet[p]` in `WagerTo(p, target)`
/// (`spec/HoldemBetting.tla`), where `street_bet` is what the seat
/// has already committed on this street. The seat's street bet
/// rises by exactly this amount to reach `target`, and its stack
/// falls by the same amount, so no chips are created or lost in
/// the move. An opening bet on a fresh street (`street_bet` zero)
/// moves the whole target; a raise over chips already committed
/// moves only the gap.
///
/// `None` when the target does not exceed the street bet: no
/// legal wager reaches that case, since
/// [`wager_target_is_legal`] floors the target above the street
/// bet, and a target at or below it would move zero or negative
/// chips. The Hold'em module calls this for the amount
/// `check_wager` returns, so the chips an applied wager moves are
/// the same proved amount the model's `delta` names rather than
/// an inline subtraction.
#[cfg(not(dekki_verus))]
pub fn wager_additional_chips(target: u64, street_bet: u64) -> Option<u64> {
    if target > street_bet {
        Some(target - street_bet)
    } else {
        None
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the amount to exactly the model's `delta` in
// `WagerTo(p, target)` — refusal exactly when the target does not
// exceed the street bet, and otherwise the gap that raises the
// street bet to the target.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_additional_chips(target: u64, street_bet: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => target <= street_bet,
                Some(delta) =>
                    target > street_bet
                    && delta == target - street_bet
                    && street_bet + delta == target,
            },
    {
        if target > street_bet {
            Some(target - street_bet)
        } else {
            None
        }
    }
}

/// The all-in total a seat reaches by committing its whole
/// remaining `stack` on top of what it has already committed this
/// street: the model's `maxTarget == streetBet[p] + stack[p]` in
/// `WagerTo(p, target)` (`spec/HoldemBetting.tla`). No legal wager
/// target exceeds it (`target <= maxTarget`), a target equal to it
/// is the all-in (`isAllIn == target = maxTarget`), and the gap
/// between it and the street bet is exactly the stack behind, so
/// wagering to it moves every remaining chip and leaves the seat
/// with nothing behind. On a fresh street (`street_bet` zero) the
/// all-in total is the whole stack; over chips already committed
/// it is their sum.
///
/// `None` exactly when that total overflows `u64`: only a restored
/// state can carry a street bet and stack that large together,
/// since engine states cannot overflow (the deal-time stack sum
/// is checked), and no all-in total is representable then. The
/// Hold'em module calls this wherever it needs the all-in total —
/// the total `legal_options` offers, the ceiling `check_wager`
/// checks a target against, and the target an applied `AllIn`
/// wagers to — so all three are the same proved amount the
/// model's `maxTarget` names rather than an inline checked
/// addition. ([`wager_range`] computes the same total internally
/// under its own contract.)
#[cfg(not(dekki_verus))]
pub fn max_wager_target(street_bet: u64, stack: u64) -> Option<u64> {
    street_bet.checked_add(stack)
}

// The verified definition: same executable body as above, plus the
// contract pinning the total to exactly the model's `maxTarget`
// in `WagerTo(p, target)` — refusal exactly on overflow, and
// otherwise the street bet plus the whole stack behind, at least
// each of them.
#[cfg(dekki_verus)]
verus! {
    pub fn max_wager_target(street_bet: u64, stack: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (street_bet as int) + (stack as int) > u64::MAX as int,
                Some(max_target) =>
                    (max_target as int)
                        == (street_bet as int) + (stack as int)
                    && max_target >= street_bet
                    && max_target >= stack,
            },
    {
        street_bet.checked_add(stack)
    }
}

/// The all-in total offered to a seat that still holds `stack`
/// chips behind, whose all-in total is `max_target`
/// ([`max_wager_target`]: the model's
/// `maxTarget == streetBet[p] + stack[p]` in
/// `WagerTo(p, target)`, `spec/HoldemBetting.tla`): offered
/// exactly when chips remain behind, the total is representable,
/// and committing them all is a legal action — either as a call
/// that does not exceed `current_bet` while the seat still owes
/// chips (`owes_chips`, [`seat_owes_chips`]: the model's
/// `streetBet[p] < currentBet` guard in `Call(p)`, where the
/// call pays the whole stack, possibly short), or as a bet or
/// raise when a wager range is offered (`wager_offered`,
/// [`wager_range`] present: the model's `WagerTo(p, maxTarget)`
/// with `isAllIn == target = maxTarget`). A seat with nothing
/// behind is already all-in and is offered no all-in action, an
/// unrepresentable total (only a restored state) offers none,
/// and a total above the current bet with no wager offered —
/// action not reopened, or no other contender with chips — is
/// not offered either. The Hold'em module calls this for the
/// all-in total `legal_options` offers, so the offered decision
/// is the same proved predicate rather than an inline match
/// guard.
#[cfg(not(dekki_verus))]
pub fn offered_all_in_total(
    stack: u64,
    max_target: Option<u64>,
    current_bet: u64,
    owes_chips: bool,
    wager_offered: bool,
) -> Option<u64> {
    match max_target {
        Some(max_target)
            if stack > 0 && ((owes_chips && max_target <= current_bet) || wager_offered) =>
        {
            Some(max_target)
        }
        _ => None,
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the offered total to exactly the representable
// all-in total when chips remain behind and it is legal as a
// call not exceeding the current bet or as an offered wager.
#[cfg(dekki_verus)]
verus! {
    pub fn offered_all_in_total(
        stack: u64,
        max_target: Option<u64>,
        current_bet: u64,
        owes_chips: bool,
        wager_offered: bool,
    ) -> (result: Option<u64>)
        ensures
            match result {
                None => stack == 0
                    || max_target is None
                    || !((owes_chips
                        && max_target.unwrap() <= current_bet)
                        || wager_offered),
                Some(total) => stack > 0
                    && max_target == Some(total)
                    && ((owes_chips && total <= current_bet)
                        || wager_offered),
            },
    {
        match max_target {
            Some(max_target)
                if stack > 0
                    && ((owes_chips && max_target <= current_bet)
                        || wager_offered) =>
            {
                Some(max_target)
            }
            _ => None,
        }
    }
}

/// Whether a bet or raise may be offered to a seat at all:
/// exactly when action has reopened for it (`may_raise`,
/// [`may_raise_after`]: the model's
/// `MayRaise(p, lastActedBet, currentBet, lastFullRaise)` in
/// `WagerTo(p, target)`, `spec/HoldemBetting.tla`) and another
/// contender still holds chips (`other_can_act`: the model's
/// `\E q \in CanAct(folded, stack) : q # p`, per-seat
/// [`seat_can_act`]). With action not reopened — the seat
/// already acted and the bet has not risen by a full raise
/// since — or with no other contender holding chips to call
/// it, no wager target is legal however large the stack
/// behind; the remaining `WagerTo` guards on the target
/// itself are [`wager_target_is_legal`]. The Hold'em module
/// calls this both for the wager range `legal_options`
/// offers and for the refusal guard in `check_wager`, so the
/// offered and applied decisions are the same proved
/// predicate rather than inline conjunctions.
#[cfg(not(dekki_verus))]
pub fn wager_may_be_offered(may_raise: bool, other_can_act: bool) -> bool {
    may_raise && other_can_act
}

// The verified definition: same executable body as above, plus the
// contract pinning the offer decision to exactly the model's
// `MayRaise` and other-`CanAct` guards in `WagerTo(p, target)`.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_may_be_offered(may_raise: bool, other_can_act: bool) -> (result: bool)
        ensures
            result == (may_raise && other_can_act),
    {
        may_raise && other_can_act
    }
}

/// Whether a seat's last-acted marker is consistent with its
/// street bet: exactly when a present marker equals `street_bet`
/// and a missing marker is explainable — the seat is preflop
/// (`preflop`, where blinds sit markerless until their seat
/// acts) or has wagered nothing this street. The marker is the
/// model's `lastActedBet[p]` in `spec/HoldemBetting.tla`,
/// recording `streetBet[p]` when the seat last acted: every
/// action writer sets it to the seat's street total at action
/// time, and `streetBet[p]` only grows through that seat's own
/// wager — which rewrites the marker — until both reset
/// together at street close, so a present marker always equals
/// the street bet. Postflop every chip wagered moves through an
/// action writer that sets the marker, so a positive street bet
/// with no marker is a contributor the needs-action computation
/// would wrongly count as still to act. The Hold'em module
/// calls this for every seated seat in its live-turn guard, so
/// a restored state carrying a marker no action sequence
/// produces admits no action by the same proved predicate
/// rather than an inline conjunction.
#[cfg(not(dekki_verus))]
pub fn last_acted_marker_consistent(marker: Option<u64>, street_bet: u64, preflop: bool) -> bool {
    match marker {
        Some(marker) => marker == street_bet,
        None => preflop || street_bet == 0,
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning consistency to exactly the model's
// `lastActedBet` invariant — a present marker equals the street
// bet, and a missing marker only preflop or with nothing wagered.
#[cfg(dekki_verus)]
verus! {
    pub fn last_acted_marker_consistent(
        marker: Option<u64>,
        street_bet: u64,
        preflop: bool,
    ) -> (result: bool)
        ensures
            result == match marker {
                Some(marker) => marker == street_bet,
                None => preflop || street_bet == 0,
            },
    {
        match marker {
            Some(marker) => marker == street_bet,
            None => preflop || street_bet == 0,
        }
    }
}

/// Whether a seat's cumulative contribution is consistent with
/// its street bet: exactly when `contribution` covers
/// `street_bet` and, preflop (`preflop`), equals it. These are
/// the model's `contribution[p]` and `streetBet[p]` in
/// `spec/HoldemBetting.tla`: `Init` sets both to the posted
/// blinds, `Call(p)` and `WagerTo(p, target)` add the same
/// `paid`/`delta` to both, and `CloseStreet` resets
/// `streetBet[p]` to zero while `contribution[p]` carries the
/// earlier streets (less any uncalled excess returned), so on
/// any street the contribution is at least the street bet and
/// preflop — with no earlier street whose escrow could explain
/// a difference — the two are equal. A contribution below the
/// street bet, or phantom preflop escrow above it, is one no
/// action sequence produces; settlement sums contribution, so
/// the phantom would pay the winner chips nobody wagered. The
/// Hold'em module calls this for every seated seat in its
/// live-turn guard, so a restored state carrying such a
/// contribution admits no action by the same proved predicate
/// rather than an inline conjunction.
#[cfg(not(dekki_verus))]
pub fn contribution_consistent(contribution: u64, street_bet: u64, preflop: bool) -> bool {
    contribution >= street_bet && (!preflop || contribution == street_bet)
}

// The verified definition: same executable body as above, plus the
// contract pinning consistency to exactly the model's
// `contribution`/`streetBet` invariant — the contribution covers
// the street bet, and preflop the two are equal.
#[cfg(dekki_verus)]
verus! {
    pub fn contribution_consistent(
        contribution: u64,
        street_bet: u64,
        preflop: bool,
    ) -> (result: bool)
        ensures
            result == (contribution >= street_bet
                && (!preflop || contribution == street_bet)),
    {
        contribution >= street_bet && (!preflop || contribution == street_bet)
    }
}

/// Whether the pinned blinds and the last-full-raise size are
/// consistent with a hand the engine can deal: exactly when the
/// blinds satisfy `0 < small_blind <= big_blind` and
/// `last_full_raise` sits between the big blind and
/// `max(big_blind, current_bet)`. These are the model's
/// `SmallBlind`, `BigBlind`, `lastFullRaise`, and `currentBet`
/// in `spec/HoldemBetting.tla`: `TypeOK` has
/// `lastFullRaise >= BigBlind`, `Init` and `CloseStreet` set it
/// to the big blind, and a full `WagerTo(p, target)` sets it to
/// `target - currentBet` while `currentBet` becomes `target`,
/// so it never exceeds the larger of the big blind (covering a
/// short all-in big blind and a fresh street, where it sits
/// above `current_bet`) and `current_bet`; a short all-in
/// leaves it unchanged. The deal accepts only
/// `0 < small_blind <= big_blind`, so zero or inverted blinds
/// are ones no deal pinned — and a zero big blind would let
/// the next street close collapse the minimum bet/raise to
/// zero. An inflated `last_full_raise` would raise the minimum
/// wager above the legal full raise and make reopening compute
/// against a raise nobody made. The Hold'em module calls this
/// in its live-turn guard, so a restored state carrying such
/// blinds or raise size admits no action by the same proved
/// predicate rather than an inline conjunction.
#[cfg(not(dekki_verus))]
pub fn blind_raise_consistent(
    small_blind: u64,
    big_blind: u64,
    last_full_raise: u64,
    current_bet: u64,
) -> bool {
    small_blind > 0
        && small_blind <= big_blind
        && last_full_raise >= big_blind
        && last_full_raise <= big_blind.max(current_bet)
}

// The verified definition: same executable body as above, plus the
// contract pinning consistency to exactly the model's blind and
// `lastFullRaise` invariant — positive ordered blinds, and the
// last full raise between the big blind and the larger of the
// big blind and the current bet.
#[cfg(dekki_verus)]
verus! {
    pub fn blind_raise_consistent(
        small_blind: u64,
        big_blind: u64,
        last_full_raise: u64,
        current_bet: u64,
    ) -> (result: bool)
        ensures
            result == (small_blind > 0
                && small_blind <= big_blind
                && last_full_raise >= big_blind
                && (last_full_raise <= big_blind
                    || last_full_raise <= current_bet)),
    {
        small_blind > 0
            && small_blind <= big_blind
            && last_full_raise >= big_blind
            && last_full_raise <= big_blind.max(current_bet)
    }
}

/// Whether the river aggressor is consistent with the street
/// being bet: exactly when, on the river (`river`), it equals
/// the last aggressor, and before the river it is absent. The
/// Hold'em engine's `apply_wager` is the only writer of either
/// aggressor, setting both to the wagering seat on a river
/// wager and only the last aggressor on earlier streets, while
/// the deal resets both, every street close resets the last
/// aggressor, and the river aggressor is cleared before any
/// later street starts (it survives the river close only into
/// showdown, where an outcome already bars action) — so during
/// betting a river aggressor exists only as the seat that made
/// the last river bet or raise, and no earlier street carries
/// one. A bogus river aggressor would start showdown order —
/// hence which hole cards are shown or mucked — at a seat that
/// never bet on the river. The Hold'em module calls this in
/// its live-turn guard, so a restored state naming such an
/// aggressor admits no action by the same proved predicate
/// rather than an inline conditional.
#[cfg(not(dekki_verus))]
pub fn river_aggressor_consistent(
    river: bool,
    river_aggressor: Option<u64>,
    last_aggressor: Option<u64>,
) -> bool {
    if river {
        river_aggressor == last_aggressor
    } else {
        river_aggressor.is_none()
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning consistency to exactly the engine's aggressor
// invariant — the river aggressor equals the last aggressor on
// the river and is absent before it.
#[cfg(dekki_verus)]
verus! {
    pub fn river_aggressor_consistent(
        river: bool,
        river_aggressor: Option<u64>,
        last_aggressor: Option<u64>,
    ) -> (result: bool)
        ensures
            result == ((river && river_aggressor == last_aggressor)
                || (!river && river_aggressor is None)),
    {
        if river {
            river_aggressor == last_aggressor
        } else {
            river_aggressor.is_none()
        }
    }
}

/// Whether a seat past the hand's seat count is empty:
/// exactly when its `stack`, `street_bet`, and `contribution`
/// are all zero. The Hold'em deal zeroes every per-seat array
/// past the seat count and every action writer touches only
/// seated seats, so no action sequence parks chips there.
/// Chips on an unseated seat are not harmless padding:
/// conservation sums the whole arrays, so they pass it with a
/// matching inflated `issued` total, while fold-win
/// settlement sums all contribution — the winner would
/// collect escrow no seated player posted — and showdown
/// decomposes only seated contributions before zeroing the
/// rest, burning unseated escrow and stranding an unseated
/// stack. The Hold'em module calls this for every seat past
/// the count in its live-turn guard, so a restored state
/// carrying such chips admits no action by the same proved
/// predicate rather than an inline disjunction.
#[cfg(not(dekki_verus))]
pub fn unseated_seat_is_empty(stack: u64, street_bet: u64, contribution: u64) -> bool {
    stack == 0 && street_bet == 0 && contribution == 0
}

// The verified definition: same executable body as above, plus the
// contract pinning emptiness to exactly the engine's unseated-seat
// invariant — no stack, street bet, or contribution past the seat
// count.
#[cfg(dekki_verus)]
verus! {
    pub fn unseated_seat_is_empty(
        stack: u64,
        street_bet: u64,
        contribution: u64,
    ) -> (result: bool)
        ensures
            result == (stack == 0 && street_bet == 0 && contribution == 0),
    {
        stack == 0 && street_bet == 0 && contribution == 0
    }
}

/// Whether the last aggressor is consistent with the betting:
/// a named aggressor is a seated, non-folded seat matched at a
/// positive `current_bet` — its `aggressor_street_bet` and
/// `aggressor_marker` both at `current_bet` — and, when that
/// bet is below the big blind, it holds no `aggressor_stack`
/// behind; an absent aggressor is consistent only preflop
/// (blinds posted, nobody has wagered) or at a zero
/// `current_bet`. The Hold'em engine's `apply_wager` is the
/// only writer of the last aggressor, setting it to the
/// wagering seat with its street bet and marker at the new
/// `current_bet`, while the deal and every street close reset
/// it — so a named aggressor cannot have folded since (folding
/// needs a higher bet, and the raise that made it would have
/// replaced the aggressor), and a sub-big-blind aggressor
/// wagered its whole stack, since `check_wager` admits a
/// wager below the minimum full size only as an all-in.
/// Acting against a bet no wager produced would settle a bet
/// size and a showdown order the engine cannot produce. The
/// Hold'em module calls this in its live-turn guard, so a
/// restored state naming such an aggressor admits no action
/// by the same proved predicate rather than an inline match.
/// The per-seat arguments describe the named aggressor's
/// seat; they are ignored when no aggressor is named or the
/// named seat is off the table.
#[cfg(not(dekki_verus))]
#[allow(clippy::too_many_arguments)]
pub fn aggressor_consistent(
    preflop: bool,
    aggressor: Option<u64>,
    seats: u64,
    aggressor_folded: bool,
    current_bet: u64,
    aggressor_street_bet: u64,
    aggressor_marker: Option<u64>,
    big_blind: u64,
    aggressor_stack: u64,
) -> bool {
    match aggressor {
        Some(seat) => {
            seat >= 1
                && seat <= seats
                && !aggressor_folded
                && current_bet > 0
                && aggressor_street_bet == current_bet
                && aggressor_marker == Some(current_bet)
                && (current_bet >= big_blind || aggressor_stack == 0)
        }
        None => preflop || current_bet == 0,
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning consistency to exactly the engine's aggressor
// invariant — a named aggressor is seated, non-folded, and matched
// at a positive current bet (all-in when below the big blind), and
// an absent aggressor only preflop or at a zero current bet.
#[cfg(dekki_verus)]
verus! {
    #[allow(clippy::too_many_arguments)]
    pub fn aggressor_consistent(
        preflop: bool,
        aggressor: Option<u64>,
        seats: u64,
        aggressor_folded: bool,
        current_bet: u64,
        aggressor_street_bet: u64,
        aggressor_marker: Option<u64>,
        big_blind: u64,
        aggressor_stack: u64,
    ) -> (result: bool)
        ensures
            result == ((aggressor is Some ==> (aggressor->0 >= 1
                && aggressor->0 <= seats
                && !aggressor_folded
                && current_bet > 0
                && aggressor_street_bet == current_bet
                && aggressor_marker == Some(current_bet)
                && (current_bet >= big_blind || aggressor_stack == 0)))
                && (aggressor is None ==> (preflop || current_bet == 0))),
    {
        match aggressor {
            Some(seat) => {
                seat >= 1
                    && seat <= seats
                    && !aggressor_folded
                    && current_bet > 0
                    && aggressor_street_bet == current_bet
                    && aggressor_marker == Some(current_bet)
                    && (current_bet >= big_blind || aggressor_stack == 0)
            }
            None => preflop || current_bet == 0,
        }
    }
}

/// Whether the current bet is consistent with the street bets:
/// exactly when `current_bet` equals `highest_street_bet`, the
/// largest seated seat's street bet. These are the model's
/// `currentBet` and `streetBet` in `spec/HoldemBetting.tla`,
/// where `currentBet` is the highest `streetBet` on the current
/// street: `Init` sets it from the posted blinds, a full or
/// short `WagerTo(p, target)` sets it to the target that
/// becomes the wagering seat's street bet (calls, checks, and
/// folds never raise a street bet past it), and `CloseStreet`
/// resets it to zero together with every street bet. A
/// `current_bet` below the highest street bet would let the
/// turn seat check against chips already wagered above it, and
/// one above every street bet would have seats call chips
/// nobody wagered. The Hold'em module calls this in its
/// live-turn guard, so a restored state carrying such a bet
/// admits no action by the same proved predicate rather than
/// an inline inequality.
#[cfg(not(dekki_verus))]
pub fn current_bet_consistent(current_bet: u64, highest_street_bet: u64) -> bool {
    current_bet == highest_street_bet
}

// The verified definition: same executable body as above, plus the
// contract pinning consistency to exactly the model's
// `currentBet` invariant — the current bet is the highest street
// bet on the street.
#[cfg(dekki_verus)]
verus! {
    pub fn current_bet_consistent(
        current_bet: u64,
        highest_street_bet: u64,
    ) -> (result: bool)
        ensures
            result == (current_bet == highest_street_bet),
    {
        current_bet == highest_street_bet
    }
}

/// Whether the chips in a hand are conserved: exactly when
/// `checked_total` — the checked sum of every stack and
/// contribution — is `Some(issued)`, the total chips the deal
/// issued. This is the model's `LC!Conserved`
/// (`spec/LedgerCore.tla`: stacks plus pots equal issued),
/// invoked as the `ChipConservation` invariant in
/// `spec/HoldemBetting.tla`, where `issued` is the initial sum
/// of stacks and every action only moves chips between a stack
/// and that seat's contribution. A total below `issued` has
/// burned chips and one above it has minted chips nobody was
/// issued; a `None` total means the restored stacks and
/// contributions overflow `u64` when summed, so no issued
/// total — not even `u64::MAX` — can account for them. The
/// Hold'em module calls this in its live-turn guard, so a
/// restored state breaking conservation admits no action by
/// the same proved predicate rather than an inline equality.
#[cfg(not(dekki_verus))]
pub fn chips_conserved(checked_total: Option<u64>, issued: u64) -> bool {
    checked_total == Some(issued)
}

// The verified definition: same executable body as above, plus the
// contract pinning conservation to exactly the model's
// `LC!Conserved` invariant — the checked stack-plus-contribution
// total equals the issued total, with an overflowing sum never
// conserved.
#[cfg(dekki_verus)]
verus! {
    pub fn chips_conserved(
        checked_total: Option<u64>,
        issued: u64,
    ) -> (result: bool)
        ensures
            result == (checked_total == Some(issued)),
    {
        checked_total == Some(issued)
    }
}

/// Whether betting is still live: exactly when no outcome has
/// been recorded (`outcome_present` is false) and at least two
/// contenders remain. These are the model's `outcome` and
/// `Contenders` in `spec/HoldemBetting.tla`, where betting
/// actions run only while `outcome = "active"`: a fold win is
/// exactly one contender and a showdown needs at least two, so
/// a recorded outcome or a contender count below two means the
/// hand is already decided. A restored state carrying an
/// outcome while still betting would continue — and eventually
/// re-settle — a hand already recorded as settled, and one
/// naming a sole contender as the turn would let that seat act
/// again on a street already ready to close. The Hold'em
/// module calls this in its live-turn guard, so such a state
/// admits no action by the same proved predicate rather than
/// an inline disjunction.
#[cfg(not(dekki_verus))]
pub fn betting_is_live(outcome_present: bool, contender_count: u64) -> bool {
    !outcome_present && contender_count >= 2
}

// The verified definition: same executable body as above, plus the
// contract pinning live betting to exactly the model's active
// outcome with at least two contenders (`spec/HoldemBetting.tla`).
#[cfg(dekki_verus)]
verus! {
    pub fn betting_is_live(
        outcome_present: bool,
        contender_count: u64,
    ) -> (result: bool)
        ensures
            result == (!outcome_present && contender_count >= 2),
    {
        !outcome_present && contender_count >= 2
    }
}

/// Whether a contender's hole cards must be revealed at
/// showdown: exactly when the showdown is all-in, when no hand
/// has been shown yet (the first shower), or when `rank` beats
/// or ties `best_shown`, the best packed hand rank shown so
/// far. This is the mucking rule in `docs/rules/holdem.md` §5:
/// an all-in showdown reveals every contender (no mucking,
/// preventing collusion), while in a non-all-in showdown each
/// later contender reveals only on beating or tying the best
/// hand shown so far and a strictly worse hand is mucked, kept
/// hidden in live views and replays. Revealing a strictly
/// worse hand would leak hidden cards the rules keep secret,
/// and mucking a tying hand would hide a contender the pot
/// decomposition may pay. The Hold'em module calls this for
/// each contender in show order, so the reveal decision is
/// the same proved predicate rather than an inline
/// disjunction.
#[cfg(not(dekki_verus))]
pub fn hand_must_reveal(all_in: bool, rank: u64, best_shown: Option<u64>) -> bool {
    all_in
        || match best_shown {
            None => true,
            Some(best) => rank >= best,
        }
}

// The verified definition: same executable body as above, plus the
// contract pinning reveal to exactly the mucking rule
// (`docs/rules/holdem.md` §5).
#[cfg(dekki_verus)]
verus! {
    pub fn hand_must_reveal(
        all_in: bool,
        rank: u64,
        best_shown: Option<u64>,
    ) -> (result: bool)
        ensures
            result == (all_in || best_shown is None
                || rank >= best_shown.unwrap()),
    {
        all_in
            || match best_shown {
                None => true,
                Some(best) => rank >= best,
            }
    }
}

/// Whether a closing street ends the hand as a fold win:
/// exactly when one contender remains. This is the model's
/// `isFoldWin == Cardinality(Contenders(folded)) = 1` in
/// `CloseStreet` (`spec/HoldemBetting.tla`): the sole
/// remaining contender takes the whole pot with no reveal,
/// while zero contenders cannot close a street and two or
/// more continue to the next street or showdown. It
/// complements [`betting_is_live`], which needs at least two
/// contenders. The Hold'em module calls this when a street
/// closes, so the fold-win decision is the same proved
/// predicate rather than an inline count comparison.
#[cfg(not(dekki_verus))]
pub fn is_fold_win(contender_count: u64) -> bool {
    contender_count == 1
}

// The verified definition: same executable body as above, plus the
// contract pinning a fold win to exactly one contender
// (`spec/HoldemBetting.tla`, `CloseStreet`).
#[cfg(dekki_verus)]
verus! {
    pub fn is_fold_win(contender_count: u64) -> (result: bool)
        ensures
            result == (contender_count == 1),
    {
        contender_count == 1
    }
}

/// Whether betting resumes on the next street after a street
/// closes: exactly when at least two contenders still hold
/// chips (`can_act_count >= 2`). This is the model's
/// `CloseStreet` next-street decision (`spec/HoldemBetting.tla`):
/// the fresh street's `NeedsAction` set — zero street bets, a
/// zero current bet, and no seat yet acted — is exactly the
/// `CanAct` seats when at least two contenders hold chips, and
/// empty otherwise, which is the model's `isRunout` case where
/// the remaining streets deal out with no betting. Resuming
/// with fewer than two seats holding chips would wait for
/// action nobody can take, and running out with two or more
/// would skip a betting street the contenders are entitled
/// to. The Hold'em module calls this when a street closes, so
/// the resume-versus-runout decision is the same proved
/// predicate rather than an inline count comparison.
#[cfg(not(dekki_verus))]
pub fn betting_resumes(can_act_count: u64) -> bool {
    can_act_count >= 2
}

// The verified definition: same executable body as above, plus the
// contract pinning resumed betting to exactly at least two
// contenders holding chips (`spec/HoldemBetting.tla`,
// `CloseStreet`/`NeedsAction`).
#[cfg(dekki_verus)]
verus! {
    pub fn betting_resumes(can_act_count: u64) -> (result: bool)
        ensures
            result == (can_act_count >= 2),
    {
        can_act_count >= 2
    }
}

/// Whether a showdown is all-in: exactly when no contender
/// still holds chips (`can_act_count == 0`), the model's
/// `CanAct` set (`spec/HoldemBetting.tla`) being empty. This
/// is the all-in showdown of `docs/rules/holdem.md` section
/// 5, where every remaining contender reveals and no hand
/// may be mucked; a single contender holding chips behind
/// makes it a non-all-in showdown, where a strictly worse
/// hand is mucked. Folded seats holding chips do not count:
/// they are not contenders and cannot act. The Hold'em
/// module calls this at showdown to decide the `all_in`
/// input to [`hand_must_reveal`], so that decision is the
/// same proved predicate rather than an inline scan of the
/// contenders' stacks.
#[cfg(not(dekki_verus))]
pub fn showdown_is_all_in(can_act_count: u64) -> bool {
    can_act_count == 0
}

// The verified definition: same executable body as above, plus the
// contract pinning an all-in showdown to exactly no contender
// holding chips (`docs/rules/holdem.md` section 5, model `CanAct`).
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_is_all_in(can_act_count: u64) -> (result: bool)
        ensures
            result == (can_act_count == 0),
    {
        can_act_count == 0
    }
}

/// Whether a table seat count is valid: exactly `2..=10`.
/// Fewer than two seats cannot deal a hand (no opponent to
/// contest the pot), and more than ten exceeds the engine's
/// per-seat state arrays (`MAX_SEATS` in the Hold'em module),
/// so the deal entry points refuse it as
/// `Error::WrongSeatCount` before indexing any per-seat
/// state. The Hold'em module calls this at every deal entry
/// point, so the seat-count decision is the same proved
/// predicate rather than an inline range check.
#[cfg(not(dekki_verus))]
// The comparison spelling is kept identical to the verified
// body below (the pattern for every predicate in this file),
// so clippy's range-contains suggestion is declined here.
#[allow(clippy::manual_range_contains)]
pub fn seat_count_is_valid(seat_count: u64) -> bool {
    2 <= seat_count && seat_count <= 10
}

// The verified definition: same executable body as above, plus the
// contract pinning a valid seat count to exactly 2..=10.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_count_is_valid(seat_count: u64) -> (result: bool)
        ensures
            result == (2 <= seat_count && seat_count <= 10),
    {
        2 <= seat_count && seat_count <= 10
    }
}

/// Whether enough seats hold chips to deal a hand: exactly
/// when at least two seats are eligible
/// (`eligible_count >= 2`). Fewer than two seats holding
/// chips leaves no opponent to contest the pot and no pair
/// to post the blinds, so the deal entry points refuse it
/// as `Error::TooFewPlayers`, and the blind-seat selection
/// requires it as a precondition. The Hold'em module calls
/// this at every deal entry point and in the blind-seat
/// precondition, so the enough-players decision is the same
/// proved predicate rather than an inline count comparison.
#[cfg(not(dekki_verus))]
pub fn has_enough_players(eligible_count: u64) -> bool {
    eligible_count >= 2
}

// The verified definition: same executable body as above, plus the
// contract pinning enough players to exactly at least two
// eligible seats.
#[cfg(dekki_verus)]
verus! {
    pub fn has_enough_players(eligible_count: u64) -> (result: bool)
        ensures
            result == (eligible_count >= 2),
    {
        eligible_count >= 2
    }
}

/// Whether the hand is heads-up: exactly when two seats are
/// eligible (`eligible_count == 2`). Heads-up is the one
/// player count where the usual clockwise order inverts at
/// the deal: the button posts the small blind (the other
/// seat the big blind) and acts first preflop, instead of
/// the seats after the button posting and the seat after
/// the big blind opening. The Hold'em module calls this in
/// the blind-seat selection and for the preflop first
/// actor, so both decisions key on the same proved
/// predicate rather than an inline count comparison.
#[cfg(not(dekki_verus))]
pub fn is_heads_up(eligible_count: u64) -> bool {
    eligible_count == 2
}

// The verified definition: same executable body as above, plus the
// contract pinning heads-up to exactly two eligible seats.
#[cfg(dekki_verus)]
verus! {
    pub fn is_heads_up(eligible_count: u64) -> (result: bool)
        ensures
            result == (eligible_count == 2),
    {
        eligible_count == 2
    }
}

/// Whether the supplied stacks match the table: exactly when
/// there is one stack entry per seat
/// (`stack_count == seat_count`). The deal entry points index
/// stacks by seat, so a short list would leave a seat's chips
/// unaccounted for and a long one would carry chips for a
/// seat that does not exist; both refuse as `BadStacks`
/// before any per-seat state is read. The Hold'em module
/// calls this at both deal entries, so both decisions key
/// on the same proved predicate rather than an inline length
/// comparison.
#[cfg(not(dekki_verus))]
pub fn stacks_match_seats(stack_count: u64, seat_count: u64) -> bool {
    stack_count == seat_count
}

// The verified definition: same executable body as above, plus the
// contract pinning a stacks/seats match to exactly one stack
// entry per seat.
#[cfg(dekki_verus)]
verus! {
    pub fn stacks_match_seats(stack_count: u64, seat_count: u64) -> (result: bool)
        ensures
            result == (stack_count == seat_count),
    {
        stack_count == seat_count
    }
}

/// Whether a seat is all-in: exactly when no chips remain
/// behind (`stack == 0`). After a call or wager moves chips
/// to the pot, an empty stack means the seat committed
/// everything it had — for a wager, the model's
/// `isAllIn == target = maxTarget` in `WagerTo(p, target)`
/// (`spec/HoldemBetting.tla`), since the delta moved is
/// `target - streetBet[p]` and `maxTarget` is
/// `streetBet[p] + stack[p]`; for a call, the whole stack
/// went in short of (or exactly covering) what was owed.
/// The Hold'em module calls this for the `all_in` flag on
/// its `Called` and `Wagered` events, so both decisions key
/// on the same proved predicate rather than an inline
/// zero comparison.
#[cfg(not(dekki_verus))]
pub fn seat_is_all_in(stack: u64) -> bool {
    stack == 0
}

// The verified definition: same executable body as above, plus the
// contract pinning all-in to exactly an empty stack behind.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_all_in(stack: u64) -> (result: bool)
        ensures
            result == (stack == 0),
    {
        stack == 0
    }
}

/// Whether a seat is eligible to be dealt into a hand:
/// exactly when it holds chips (`stack > 0`). The rules
/// define an eligible seat by its stack (`docs/rules/holdem.md`:
/// the big blind advances to the next eligible seat clockwise,
/// `stack > 0`); a seat holding no chips sits out, holds no
/// cards, and cannot hold the button. The Hold'em module
/// calls this for both eligible-seat selections at the deal
/// entries and the button-holds-chips check, so every
/// eligibility decision keys on the same proved predicate
/// rather than inline zero comparisons; the sit-out marking
/// of a chipless seat keys on its exact negation,
/// [`eligible_seat_absent_is_chosen`]. It is the complement
/// of [`seat_is_all_in`] on the same stack value, at the
/// deal rather than after a wager.
#[cfg(not(dekki_verus))]
pub fn seat_is_eligible(stack: u64) -> bool {
    stack > 0
}

// The verified definition: same executable body as above, plus the
// contract pinning eligibility to exactly a stack holding chips.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_eligible(stack: u64) -> (result: bool)
        ensures
            result == (stack > 0),
    {
        stack > 0
    }
}

/// Whether `seat` holds the turn: exactly when the recorded
/// turn names it (`turn == Some(seat)`). Every betting action
/// in the model is guarded by `p = turn`
/// (`spec/HoldemBetting.tla`: `Check(p)`, `Call(p)`,
/// `Fold(p)`, and `WagerTo(p, target)`), and a missing turn
/// (`None`: the street is closing, running out, or the hand
/// is complete, the model's `turn = 0`) belongs to no seat,
/// so no seat may act or be offered legal options. The
/// Hold'em module calls this in `legal_options` and at the
/// action entry, so both turn decisions key on the same
/// proved predicate rather than inline comparisons.
#[cfg(not(dekki_verus))]
pub fn seat_holds_turn(turn: Option<u64>, seat: u64) -> bool {
    turn == Some(seat)
}

// The verified definition: same executable body as above, plus the
// contract pinning turn ownership to exactly the recorded turn
// naming the seat (the model's `p = turn` guard).
#[cfg(dekki_verus)]
verus! {
    pub fn seat_holds_turn(turn: Option<u64>, seat: u64) -> (result: bool)
        ensures
            result == (turn == Some(seat)),
    {
        turn == Some(seat)
    }
}

/// Whether a pot (or a single credit from one) holds chips:
/// exactly when its amount is positive (`amount > 0`). A pot
/// holding chips must be paid to its winners or refund seat —
/// dropping it would break the model's `LayerConservation`
/// (`spec/HoldemPots.tla`: each layer's credits total its
/// `Pot(l)`), so a winnerless pot is refused exactly in this
/// case, while a zero pot drops nothing and is skipped. The
/// same decision omits a zero credit from the payout totals,
/// so no seat is listed with a zero award. The Hold'em module
/// calls this in `pots::credits` for both decisions, so they
/// key on the same proved predicate rather than inline zero
/// comparisons.
#[cfg(not(dekki_verus))]
pub fn pot_holds_chips(amount: u64) -> bool {
    amount > 0
}

// The verified definition: same executable body as above, plus the
// contract pinning holds-chips to exactly a positive amount.
#[cfg(dekki_verus)]
verus! {
    pub fn pot_holds_chips(amount: u64) -> (result: bool)
        ensures
            result == (amount > 0),
    {
        amount > 0
    }
}

/// Whether an all-in is a call rather than a wager: exactly
/// when the all-in target (the street bet plus the whole stack
/// behind, the model's `maxTarget` in `WagerTo(p, target)`,
/// `spec/HoldemBetting.tla`) does not exceed the current bet
/// (`all_in_target <= current_bet`). At or below the current
/// bet the seat is matching what is owed — possibly short, when
/// the stack does not cover it — which is the model's `Call(p)`
/// case (including the all-in call for less); above it the seat
/// is raising, the `WagerTo(p, maxTarget)` case, and the wager
/// legality rules decide whether it stands. The Hold'em module
/// calls this in its `Action::AllIn` path to classify the
/// all-in, so the call/wager split keys on the proved
/// predicate rather than an inline comparison.
#[cfg(not(dekki_verus))]
pub fn all_in_is_call(all_in_target: u64, current_bet: u64) -> bool {
    all_in_target <= current_bet
}

// The verified definition: same executable body as above, plus the
// contract pinning all-in-is-call to exactly a target not exceeding
// the current bet.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_is_call(all_in_target: u64, current_bet: u64) -> (result: bool)
        ensures
            result == (all_in_target <= current_bet),
    {
        all_in_target <= current_bet
    }
}

/// Whether `other` is a seat distinct from `seat`: exactly
/// when the two seat numbers differ (`other != seat`). A wager
/// may be offered only while another contender can still act —
/// the model's other-`CanAct` guard in `WagerTo(p, target)`
/// (`spec/HoldemBetting.tla`: `\E q \in CanAct(folded, stack) :
/// q # p`) — so the acting seat itself never counts as the
/// opponent who could call the raise, however many chips it
/// holds behind. The same distinctness picks the heads-up big
/// blind: with exactly two eligible seats, the big blind is
/// the eligible seat that is not the button. The Hold'em
/// module calls this for both decisions, so they key on the
/// proved predicate rather than inline seat comparisons.
#[cfg(not(dekki_verus))]
pub fn seat_is_other(other: u64, seat: u64) -> bool {
    other != seat
}

// The verified definition: same executable body as above, plus the
// contract pinning other-seat to exactly distinct seat numbers.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_other(other: u64, seat: u64) -> (result: bool)
        ensures
            result == (other != seat),
    {
        other != seat
    }
}

/// Whether `seat` is a seat number that can exist: exactly
/// when it is positive (`seat > 0`). Seats are 1-based — the
/// model's `ActiveSeats == 1..nSeats`
/// (`spec/HoldemBetting.tla`) — so seat 0 is not a seat in any
/// hand and can never be paid a refund or a winner's share;
/// crediting it would send chips to nobody and break
/// conservation. `credits` in the Hold'em module has no seat
/// count, so this lower bound is the half of seat membership
/// it can check (the upper bound is the proved `is_seated`
/// where a count is known). The Hold'em module calls this for
/// both payee refusals, so they key on the proved predicate
/// rather than inline seat comparisons.
#[cfg(not(dekki_verus))]
pub fn seat_number_is_valid(seat: u64) -> bool {
    seat > 0
}

// The verified definition: same executable body as above, plus the
// contract pinning payee-seat validity to exactly a positive seat
// number.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_number_is_valid(seat: u64) -> (result: bool)
        ensures
            result == (seat > 0),
    {
        seat > 0
    }
}

/// One step of the uncalled-excess scan: fold one seat's street
/// bet `bet` into the running `(top, second, tied_top)` triple
/// over the seats scanned so far, returning the updated triple
/// plus whether this seat is the new sole owner of the top.
/// This is the scan half of the model's
/// `UncalledInfo(ActiveSeats, streetBet)`
/// (`spec/HoldemBetting.tla`), whose `top` is the maximum street
/// bet, whose excess exists exactly when one seat holds that top
/// (`Cardinality(topSeats) = 1`), and whose `second` is the
/// maximum over the other seats: a bet above the running top
/// takes the top outright (the old top becomes the
/// second-highest and any tie clears), a bet matching the top
/// ties it (so no excess can be returned), and a bet below the
/// top only raises the second-highest. Folding every seat
/// through this step therefore leaves exactly the triple
/// [`uncalled_excess_amount`] decides the return from. The
/// Hold'em module calls this for its scan, so the triple keys
/// on the proved step rather than inline comparisons.
#[cfg(not(dekki_verus))]
pub fn uncalled_scan_step(
    top: u64,
    second: u64,
    tied_top: bool,
    bet: u64,
) -> (u64, u64, bool, bool) {
    if bet > top {
        (bet, top, false, true)
    } else if bet == top {
        (top, second, true, false)
    } else if bet > second {
        (top, bet, tied_top, false)
    } else {
        (top, second, tied_top, false)
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning each case of the scan step to exactly the
// model's `UncalledInfo` update — a new top demotes the old top
// to second and clears the tie, a matching bet ties the top, and
// a bet below the top only raises the second-highest — with the
// new-owner flag set exactly when the bet exceeds the running
// top.
#[cfg(dekki_verus)]
verus! {
    pub fn uncalled_scan_step(top: u64, second: u64, tied_top: bool, bet: u64)
        -> (result: (u64, u64, bool, bool))
        ensures
            result.3 == (bet > top),
            bet > top ==> result.0 == bet && result.1 == top && !result.2,
            bet == top ==> result.0 == top && result.1 == second && result.2,
            bet < top && bet > second
                ==> result.0 == top && result.1 == bet && result.2 == tied_top,
            bet < top && bet <= second
                ==> result.0 == top && result.1 == second && result.2 == tied_top,
    {
        if bet > top {
            (bet, top, false, true)
        } else if bet == top {
            (top, second, true, false)
        } else if bet > second {
            (top, bet, tied_top, false)
        } else {
            (top, second, tied_top, false)
        }
    }
}

/// The effective seat count for indexing the per-seat arrays:
/// the lesser of the recorded `seat_count` and the array
/// capacity `max_seats`. The engine only deals seat counts
/// within capacity, but the Hold'em state is public and
/// deserializable, so a restored or hand-built state may carry
/// a larger count; capping keeps every helper inside the
/// fixed-size arrays (and keeps a seat past capacity from
/// becoming a blind seat) instead of panicking past them,
/// while a count within capacity passes through unchanged.
/// The Hold'em module calls this for both caps, so they key
/// on the proved bound rather than inline comparisons.
#[cfg(not(dekki_verus))]
pub fn capped_seat_count(seat_count: u64, max_seats: u64) -> u64 {
    if seat_count <= max_seats {
        seat_count
    } else {
        max_seats
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the cap to exactly the lesser of the recorded
// count and the capacity — never above either, and equal to the
// recorded count exactly when that count fits.
#[cfg(dekki_verus)]
verus! {
    pub fn capped_seat_count(seat_count: u64, max_seats: u64) -> (result: u64)
        ensures
            result <= seat_count,
            result <= max_seats,
            seat_count <= max_seats ==> result == seat_count,
            seat_count > max_seats ==> result == max_seats,
    {
        if seat_count <= max_seats {
            seat_count
        } else {
            max_seats
        }
    }
}

/// A seat's contribution after virtually returning the
/// uncalled `excess` from it, for the mid-hand pot view: the
/// model decomposes final contributions, so the uncalled top
/// chips are not in any pot yet. Engine states always have
/// the contribution covering the street bet the excess came
/// from, so the return is an exact subtraction; a restored
/// state may carry a street bet above the seat's
/// contribution, making the excess larger than the
/// contribution it is returned from, and then the result
/// floors at zero instead of wrapping or panicking. The
/// Hold'em module calls this for that virtual return, so it
/// keys on the proved floor rather than inline saturating
/// arithmetic.
#[cfg(not(dekki_verus))]
pub fn contribution_after_excess_return(contribution: u64, excess: u64) -> u64 {
    contribution.saturating_sub(excess)
}

// The verified definition: same executable body as above, plus the
// contract pinning the returned contribution to exactly the
// contribution minus the excess when the excess fits — so the
// returned chips plus the remainder are the whole contribution —
// and to zero when a restored state's excess exceeds it. The
// result never exceeds the contribution, so the virtual return
// cannot create chips for the pot view.
#[cfg(dekki_verus)]
verus! {
    pub fn contribution_after_excess_return(contribution: u64, excess: u64) -> (result: u64)
        ensures
            result <= contribution,
            excess <= contribution ==> result + excess == contribution,
            excess > contribution ==> result == 0,
    {
        contribution.saturating_sub(excess)
    }
}

/// A seat's stack after moving `amount` chips from it into the
/// hand escrow: every blind, call, and wager debits the stack
/// by exactly the chips it adds to the street bet and the
/// contribution, so the debit half of that move must neither
/// create nor destroy chips. Engine states always move at
/// most the stack behind — blinds and calls pay the lesser of
/// stack and amount owed, and a wager target is capped at the
/// street bet plus the stack — so the debit is an exact
/// subtraction; a restored state that asks to move more than
/// the stack holds is refused (`None`) instead of wrapping
/// or panicking. The Hold'em module calls this for the stack
/// debit in its escrow move, so it keys on the proved debit
/// rather than inline checked arithmetic.
#[cfg(not(dekki_verus))]
pub fn stack_after_moving_to_pot(stack: u64, amount: u64) -> Option<u64> {
    stack.checked_sub(amount)
}

// The verified definition: same executable body as above, plus the
// contract pinning the remaining stack to exactly the stack minus
// the amount moved when the amount fits — so the chips left behind
// plus the chips escrowed are the whole stack — and to refusal
// exactly when the amount exceeds the stack, so the debit can
// neither wrap nor invent chips for the pot.
#[cfg(dekki_verus)]
verus! {
    pub fn stack_after_moving_to_pot(stack: u64, amount: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => amount > stack,
                Some(remaining) => remaining + amount == stack,
            },
    {
        stack.checked_sub(amount)
    }
}

/// A seat's street bet after moving `amount` chips from its
/// stack into the hand escrow: every blind, call, and wager
/// credits the street bet by exactly the chips it debits from
/// the stack, so the credit half of that move must neither
/// create nor destroy chips. Engine states keep the street
/// bet plus the amount moved within the chips issued at the
/// deal, so the credit is an exact addition; a restored state
/// whose street bet plus the amount moved overflows `u64` is
/// refused (`None`) instead of wrapping or panicking. The
/// Hold'em module calls this for the street-bet credit in its
/// escrow move, so it keys on the proved credit rather than
/// inline checked arithmetic.
#[cfg(not(dekki_verus))]
pub fn street_bet_after_moving_to_pot(street_bet: u64, amount: u64) -> Option<u64> {
    street_bet.checked_add(amount)
}

// The verified definition: same executable body as above, plus the
// contract pinning the new street bet to exactly the old street
// bet plus the amount moved when that sum fits — so the credit
// adds precisely the chips the stack debit escrowed — and to
// refusal exactly when the sum overflows `u64`, so the credit can
// neither wrap nor invent chips for the pot.
#[cfg(dekki_verus)]
verus! {
    pub fn street_bet_after_moving_to_pot(street_bet: u64, amount: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (street_bet as int) + (amount as int) > u64::MAX as int,
                Some(total) =>
                    (total as int) == (street_bet as int) + (amount as int)
                    && total >= street_bet
                    && total >= amount,
            },
    {
        street_bet.checked_add(amount)
    }
}

/// A seat's hand contribution after moving `amount` chips from
/// its stack into the hand escrow: every blind, call, and wager
/// credits the contribution by exactly the chips it debits from
/// the stack, so this third leg of that move — beside the stack
/// debit and the street-bet credit — must neither create nor
/// destroy chips, since the contribution is what the pot
/// decomposition later splits. Engine states keep the
/// contribution plus the amount moved within the chips issued
/// at the deal, so the credit is an exact addition; a restored
/// state whose contribution plus the amount moved overflows
/// `u64` is refused (`None`) instead of wrapping or panicking.
/// The Hold'em module calls this for the contribution credit in
/// its escrow move, so it keys on the proved credit rather than
/// inline checked arithmetic.
#[cfg(not(dekki_verus))]
pub fn contribution_after_moving_to_pot(contribution: u64, amount: u64) -> Option<u64> {
    contribution.checked_add(amount)
}

// The verified definition: same executable body as above, plus the
// contract pinning the new contribution to exactly the old
// contribution plus the amount moved when that sum fits — so the
// credit adds precisely the chips the stack debit escrowed — and
// to refusal exactly when the sum overflows `u64`, so the credit
// can neither wrap nor invent chips for the pot decomposition.
#[cfg(dekki_verus)]
verus! {
    pub fn contribution_after_moving_to_pot(contribution: u64, amount: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (contribution as int) + (amount as int) > u64::MAX as int,
                Some(total) =>
                    (total as int) == (contribution as int) + (amount as int)
                    && total >= contribution
                    && total >= amount,
            },
    {
        contribution.checked_add(amount)
    }
}

/// A seat's stack after the uncalled excess returns to it at
/// street close: the excess was escrowed from that same stack
/// earlier on the street and no other seat matched it, so
/// crediting it back must neither create nor destroy chips —
/// it is the return leg beside the contribution debit, and
/// the returned chips are exactly the ones the pot never
/// held. Engine states keep the stack plus the excess within
/// the chips issued at the deal, so the credit is an exact
/// addition; a restored state whose stack plus the excess
/// overflows `u64` is refused (`None`) instead of wrapping
/// or panicking. The Hold'em module calls this for the stack
/// credit in its street close, so it keys on the proved
/// credit rather than inline checked arithmetic.
#[cfg(not(dekki_verus))]
pub fn stack_after_excess_return(stack: u64, excess: u64) -> Option<u64> {
    stack.checked_add(excess)
}

// The verified definition: same executable body as above, plus the
// contract pinning the new stack to exactly the old stack plus the
// excess returned when that sum fits — so the credit returns
// precisely the chips the excess debit removes from the
// contribution — and to refusal exactly when the sum overflows
// `u64`, so the return can neither wrap nor invent chips.
#[cfg(dekki_verus)]
verus! {
    pub fn stack_after_excess_return(stack: u64, excess: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (stack as int) + (excess as int) > u64::MAX as int,
                Some(total) =>
                    (total as int) == (stack as int) + (excess as int)
                    && total >= stack
                    && total >= excess,
            },
    {
        stack.checked_add(excess)
    }
}

/// A seat's hand contribution after the uncalled excess is
/// debited from it at street close: the excess was escrowed
/// from that same seat earlier on the street and no other
/// seat matched it, so removing it from the contribution
/// must neither create nor destroy chips — it is the debit
/// leg beside the stack credit, and the chips removed are
/// exactly the ones the stack credit returns and the pot
/// never held. Engine states keep the excess within the
/// contribution it came from, so the debit is an exact
/// subtraction; a restored state whose excess exceeds the
/// contribution is refused (`None`) instead of wrapping or
/// panicking. This is the exact street-close debit, unlike
/// the saturating virtual return
/// ([`contribution_after_excess_return`]) used for the
/// mid-hand pot view. The Hold'em module calls this for the
/// contribution debit in its street close, so it keys on the
/// proved debit rather than inline checked arithmetic.
#[cfg(not(dekki_verus))]
pub fn contribution_after_excess_debit(contribution: u64, excess: u64) -> Option<u64> {
    contribution.checked_sub(excess)
}

// The verified definition: same executable body as above, plus the
// contract pinning the new contribution to exactly the old
// contribution minus the excess returned when the excess fits —
// so the debit removes precisely the chips the stack credit
// returns — and to refusal exactly when the excess exceeds the
// contribution, so the return can neither wrap nor destroy
// chips the pot decomposition still counts.
#[cfg(dekki_verus)]
verus! {
    pub fn contribution_after_excess_debit(contribution: u64, excess: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => excess > contribution,
                Some(remaining) => remaining + excess == contribution,
            },
    {
        contribution.checked_sub(excess)
    }
}

/// The sole contender's stack after a fold win pays it the
/// whole pot: every other contender folded, so the pot —
/// the sum of all hand contributions, folded seats'
/// included — goes to that one stack, and crediting it must
/// neither create nor destroy chips. Engine states keep the
/// stack plus the pot within the chips issued at the deal
/// (the pot is part of that total and the winner's stack is
/// the rest of its share), so the credit is an exact
/// addition; a restored state whose stack plus the pot
/// overflows `u64` is refused (`None`) instead of wrapping
/// or panicking. The Hold'em module calls this for the
/// stack credit in its fold-win settlement, so it keys on
/// the proved credit rather than inline checked arithmetic.
#[cfg(not(dekki_verus))]
pub fn stack_after_fold_win(stack: u64, pot: u64) -> Option<u64> {
    stack.checked_add(pot)
}

// The verified definition: same executable body as above, plus the
// contract pinning the new stack to exactly the old stack plus the
// whole pot when that sum fits — so the credit pays precisely the
// chips the contributions held — and to refusal exactly when the
// sum overflows `u64`, so the payout can neither wrap nor invent
// chips.
#[cfg(dekki_verus)]
verus! {
    pub fn stack_after_fold_win(stack: u64, pot: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (stack as int) + (pot as int) > u64::MAX as int,
                Some(total) =>
                    (total as int) == (stack as int) + (pot as int)
                    && total >= stack
                    && total >= pot,
            },
    {
        stack.checked_add(pot)
    }
}

/// A winner's stack after a showdown award is credited to
/// it: the award is that seat's share of the decomposed
/// pots (main and side pots, odd chips included), so
/// crediting it must neither create nor destroy chips —
/// the awards sum to the pot total the contributions held.
/// Engine states keep the stack plus the award within the
/// chips issued at the deal (the award is part of that
/// total and the winner's stack is the rest of its share),
/// so the credit is an exact addition; a restored state
/// whose stack plus the award overflows `u64` is refused
/// (`None`) instead of wrapping or panicking. The Hold'em
/// module calls this for each award credit in its showdown
/// settlement — the showdown sibling of the fold-win credit
/// ([`stack_after_fold_win`]) — so it keys on the proved
/// credit rather than inline checked arithmetic.
#[cfg(not(dekki_verus))]
pub fn stack_after_showdown_award(stack: u64, award: u64) -> Option<u64> {
    stack.checked_add(award)
}

// The verified definition: same executable body as above, plus the
// contract pinning the new stack to exactly the old stack plus the
// award when that sum fits — so the credit pays precisely the
// seat's share of the pots — and to refusal exactly when the sum
// overflows `u64`, so the payout can neither wrap nor invent
// chips.
#[cfg(dekki_verus)]
verus! {
    pub fn stack_after_showdown_award(stack: u64, award: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (stack as int) + (award as int) > u64::MAX as int,
                Some(total) =>
                    (total as int) == (stack as int) + (award as int)
                    && total >= stack
                    && total >= award,
            },
    {
        stack.checked_add(award)
    }
}

/// The fold-win pot total after adding one seat's hand
/// contribution: when every other contender folds, the sole
/// contender takes the whole pot, so the amount paid is the
/// sum of all hand contributions, folded seats' included,
/// accumulated seat by seat. Each step must add exactly that
/// seat's contribution — neither dropping escrowed chips nor
/// inventing any — because the total is what the proved
/// fold-win credit ([`stack_after_fold_win`]) pays out.
/// Engine states keep the running total within the chips
/// issued at the deal, so each step is an exact addition; a
/// restored state whose contributions sum past `u64` is
/// refused (`None`) instead of wrapping or panicking. The
/// Hold'em module calls this for each step of the
/// contribution sum in its fold-win settlement, so it keys
/// on the proved accumulation rather than inline checked
/// arithmetic.
#[cfg(not(dekki_verus))]
pub fn fold_win_pot_after_contribution(total_so_far: u64, contribution: u64) -> Option<u64> {
    total_so_far.checked_add(contribution)
}

// The verified definition: same executable body as above, plus the
// contract pinning the running pot total to exactly the previous
// total plus this seat's contribution when that sum fits — so the
// accumulated pot holds precisely the chips the contributions
// escrowed — and to refusal exactly when the sum overflows `u64`,
// so the fold-win payout total can neither wrap nor invent chips.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_pot_after_contribution(total_so_far: u64, contribution: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (total_so_far as int) + (contribution as int) > u64::MAX as int,
                Some(total) =>
                    (total as int) == (total_so_far as int) + (contribution as int)
                    && total >= total_so_far
                    && total >= contribution,
            },
    {
        total_so_far.checked_add(contribution)
    }
}

/// The conserved chip total after adding one stack or
/// contribution amount: chip conservation compares the sum of
/// every stack and contribution against the chips issued at
/// the deal ([`chips_conserved`]), accumulated amount by
/// amount. Each step must add exactly that amount — neither
/// dropping chips nor inventing any — because a wrapped or
/// short total could make a state that burned or minted chips
/// look conserved. Engine states keep the running total
/// within the chips issued at the deal, so each step is an
/// exact addition; a restored state whose stacks and
/// contributions sum past `u64` is refused (`None`) instead
/// of wrapping, and
/// [`chips_conserved`] then reports it as not conserved. The
/// Hold'em module calls this for each step of the
/// stack-plus-contribution sum in its live-turn guard, so it
/// keys on the proved accumulation rather than inline checked
/// arithmetic.
#[cfg(not(dekki_verus))]
pub fn conserved_total_after_chips(total_so_far: u64, chips: u64) -> Option<u64> {
    total_so_far.checked_add(chips)
}

// The verified definition: same executable body as above, plus the
// contract pinning the running conserved total to exactly the
// previous total plus this stack or contribution amount when that
// sum fits — so the accumulated total holds precisely the chips
// the stacks and contributions hold — and to refusal exactly when
// the sum overflows `u64`, so a non-conserved restored state can
// never wrap into looking conserved.
#[cfg(dekki_verus)]
verus! {
    pub fn conserved_total_after_chips(total_so_far: u64, chips: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (total_so_far as int) + (chips as int) > u64::MAX as int,
                Some(total) =>
                    (total as int) == (total_so_far as int) + (chips as int)
                    && total >= total_so_far
                    && total >= chips,
            },
    {
        total_so_far.checked_add(chips)
    }
}

/// The issued chip total after adding one starting stack: the
/// deal sums every seat's starting stack into the issued total
/// that chip conservation later checks the stacks and
/// contributions against ([`chips_conserved`]), accumulated
/// stack by stack. Each step must add exactly that stack —
/// neither dropping chips nor inventing any — because a
/// wrapped or short issued total would make a conserved hand
/// look non-conserved (or, wrapped the other way, let chips
/// no one was issued pass conservation). A deal whose
/// starting stacks sum past `u64` is refused (`None`) instead
/// of wrapping, and the Hold'em module refuses such a deal.
/// The Hold'em module calls this for each step of the
/// starting-stack sum in `deal_with_button`, so it keys on
/// the proved accumulation rather than inline checked
/// arithmetic.
#[cfg(not(dekki_verus))]
pub fn issued_total_after_stack(total_so_far: u64, stack: u64) -> Option<u64> {
    total_so_far.checked_add(stack)
}

// The verified definition: same executable body as above, plus the
// contract pinning the running issued total to exactly the
// previous total plus this starting stack when that sum fits —
// so the accumulated total holds precisely the chips the deal
// issued — and to refusal exactly when the sum overflows `u64`,
// so an over-issued deal can never wrap into a smaller issued
// total.
#[cfg(dekki_verus)]
verus! {
    pub fn issued_total_after_stack(total_so_far: u64, stack: u64) -> (result: Option<u64>)
        ensures
            match result {
                None => (total_so_far as int) + (stack as int) > u64::MAX as int,
                Some(total) =>
                    (total as int) == (total_so_far as int) + (stack as int)
                    && total >= total_so_far
                    && total >= stack,
            },
    {
        total_so_far.checked_add(stack)
    }
}

/// The number of community cards dealt for a street: three on
/// the flop, one on the turn and one on the river, so the
/// board reaches five cards by showdown (`docs/rules/holdem.md`
/// section 3). Dealing any other count would leave the board
/// short of the five cards showdown evaluation reads, or deal
/// past them and burn cards the deck accounting expects in
/// the stock. The Hold'em module calls this in `deal_board`
/// for the street it just advanced to, so it keys on the
/// proved count rather than an inline match. Preflop deals no
/// board cards through this path — `deal_board` runs only
/// after advancing to the flop, turn, or river — so a
/// non-flop street is exactly the one-card turn or river.
#[cfg(not(dekki_verus))]
pub fn board_card_count(is_flop: bool) -> u64 {
    if is_flop { 3 } else { 1 }
}

// The verified definition: same executable body as above, plus the
// contract pinning the count to exactly three on the flop and
// exactly one on any other street, so the board always totals
// five cards across the three board streets.
#[cfg(dekki_verus)]
verus! {
    pub fn board_card_count(is_flop: bool) -> (result: u64)
        ensures
            is_flop ==> result == 3,
            !is_flop ==> result == 1,
    {
        if is_flop { 3 } else { 1 }
    }
}

/// The number of private hole cards dealt to each active seat:
/// exactly two, dealt one at a time clockwise starting left of
/// the button (`docs/rules/holdem.md` section 3). Dealing any
/// other count would leave showdown evaluation without the
/// two-card hand it reads beside the five board cards, or deal
/// past it and burn cards the deck accounting expects in the
/// stock. The Hold'em module calls this in `deal_with_button`
/// for the number of dealing rounds, so it keys on the proved
/// count rather than an inline literal.
#[cfg(not(dekki_verus))]
pub fn hole_card_count() -> u64 {
    2
}

// The verified definition: same executable body as above, plus the
// contract pinning the count to exactly two hole cards per active
// seat, so every dealt hand holds precisely the two-card hand
// showdown evaluation reads.
#[cfg(dekki_verus)]
verus! {
    pub fn hole_card_count() -> (result: u64)
        ensures
            result == 2,
    {
        2
    }
}

/// The number of burn cards dealt before the board cards on
/// each board street: exactly one, before the flop, the turn,
/// and the river (`docs/rules/holdem.md` section 3), so three
/// burn cards leave the stock across a hand that reaches the
/// river. Burning any other count would shift every later
/// board card away from the deck order the hand was dealt
/// from, or leave a card the deck accounting expects in the
/// burn zone in the stock. The Hold'em module calls this in
/// `deal_board` for the burn draws before the board cards, so
/// it keys on the proved count rather than an inline single
/// draw. Preflop burns no card through this path —
/// `deal_board` runs only after advancing to the flop, turn,
/// or river.
#[cfg(not(dekki_verus))]
pub fn burn_card_count() -> u64 {
    1
}

// The verified definition: same executable body as above, plus the
// contract pinning the count to exactly one burn card per board
// street, so the three board streets burn exactly three cards
// before the five board cards are dealt.
#[cfg(dekki_verus)]
verus! {
    pub fn burn_card_count() -> (result: u64)
        ensures
            result == 1,
    {
        1
    }
}

/// Whether the board is complete for showdown: exactly when
/// it holds five community cards — the flop's three plus one
/// each on the turn and river (`docs/rules/holdem.md`
/// section 3). A short board means a board street was never
/// dealt and showdown evaluation would read cards that are
/// not there; a long board means cards were dealt past the
/// river and the deck accounting no longer matches the
/// zones. The Hold'em module calls this in `showdown` on the
/// board zone's card count before evaluating, so the
/// completeness decision keys on the proved predicate rather
/// than the array conversion alone.
#[cfg(not(dekki_verus))]
pub fn board_is_complete(board_card_total: u64) -> bool {
    board_card_total == 5
}

// The verified definition: same executable body as above, plus the
// contract pinning completeness to exactly five board cards, so
// no short or over-dealt board can pass as complete.
#[cfg(dekki_verus)]
verus! {
    pub fn board_is_complete(board_card_total: u64) -> (result: bool)
        ensures
            result == (board_card_total == 5),
    {
        board_card_total == 5
    }
}

/// Whether a contender's hole hand is complete for showdown:
/// exactly when it holds two hole cards — the pair dealt to
/// every active seat (`docs/rules/holdem.md` section 3). A
/// short hand means a hole card was never dealt or left the
/// hand zone, and showdown evaluation would read a card that
/// is not there; a long hand means extra cards reached the
/// zone and the deck accounting no longer matches the zones.
/// The Hold'em module calls this in `showdown` on each
/// contender's hand zone card count before evaluating, so the
/// completeness decision keys on the proved predicate rather
/// than the array conversion alone — the hole-card sibling of
/// [`board_is_complete`].
#[cfg(not(dekki_verus))]
pub fn hole_hand_is_complete(hole_card_total: u64) -> bool {
    hole_card_total == 2
}

// The verified definition: same executable body as above, plus the
// contract pinning completeness to exactly two hole cards, so
// no short or over-dealt hand can pass as complete.
#[cfg(dekki_verus)]
verus! {
    pub fn hole_hand_is_complete(hole_card_total: u64) -> (result: bool)
        ensures
            result == (hole_card_total == 2),
    {
        hole_card_total == 2
    }
}

/// Whether the showdown show order is complete: exactly when
/// the clockwise order built from the first shower holds
/// every contender (`docs/rules/holdem.md` section 5: the
/// first shower, then each remaining contender clockwise).
/// A short order would leave a contender unranked in show
/// order and never asked to reveal or muck; a long order
/// would ask a seat to show twice. The Hold'em module calls
/// this in `show_order` on the ordered and contender counts
/// to decide when the clockwise scan has collected everyone,
/// so the completeness decision keys on the proved predicate
/// rather than an inline count comparison — the show-order
/// sibling of [`board_is_complete`] and
/// [`hole_hand_is_complete`].
#[cfg(not(dekki_verus))]
pub fn show_order_is_complete(ordered_count: u64, contender_count: u64) -> bool {
    ordered_count == contender_count
}

// The verified definition: same executable body as above, plus the
// contract pinning completeness to exactly one ordered seat per
// contender, so no short or over-long show order can pass as
// complete.
#[cfg(dekki_verus)]
verus! {
    pub fn show_order_is_complete(ordered_count: u64, contender_count: u64) -> (result: bool)
        ensures
            result == (ordered_count == contender_count),
    {
        ordered_count == contender_count
    }
}

/// Whether a showdown has anyone to rank: exactly when at
/// least one contender survived the seated, duplicate, and
/// hole-card filtering (`ranked_count >= 1`). With nobody
/// ranked there is no hand to order, reveal, or award, so
/// `evaluate_showdown` returns the empty result instead of
/// searching clockwise for a first shower who does not
/// exist. The Hold'em module calls this on the ranked count
/// for that early return, so the empty-showdown decision
/// keys on the proved predicate rather than an inline
/// emptiness check — the showdown sibling of
/// [`has_enough_players`] and [`show_order_is_complete`].
#[cfg(not(dekki_verus))]
pub fn has_ranked_contender(ranked_count: u64) -> bool {
    ranked_count >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning a rankable showdown to exactly at least one
// ranked contender, so an empty field can never pass as rankable.
#[cfg(dekki_verus)]
verus! {
    pub fn has_ranked_contender(ranked_count: u64) -> (result: bool)
        ensures
            result == (ranked_count >= 1),
    {
        ranked_count >= 1
    }
}

/// Whether a pot layer has anyone who can win it: exactly
/// when at least one eligible contender remains after the
/// contributor and folded filtering (`eligible_count >= 1`).
/// With nobody eligible there is no winner to select, so
/// `finish_layer` refunds the layer to its first contributor
/// instead of dropping its chips. The Hold'em module calls
/// this on the eligible count for that fallback, so the
/// no-eligible decision keys on the proved predicate rather
/// than an inline emptiness check — the pot-layer sibling of
/// [`has_ranked_contender`] and [`eligible_for_layer`].
#[cfg(not(dekki_verus))]
pub fn has_eligible_contender(eligible_count: u64) -> bool {
    eligible_count >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning a winnable layer to exactly at least one
// eligible contender, so a layer nobody can win can never pass
// as winnable.
#[cfg(dekki_verus)]
verus! {
    pub fn has_eligible_contender(eligible_count: u64) -> (result: bool)
        ensures
            result == (eligible_count >= 1),
    {
        eligible_count >= 1
    }
}

/// Whether a pot has anyone to pay: exactly when at least
/// one tied winner remains (`winner_count >= 1`). With no
/// winner there is nobody to split the pot among, so
/// `credits` refuses a chip-holding winnerless pot instead
/// of dropping its chips, and refuses a pot naming both a
/// refund seat and winners instead of silently ignoring
/// either side. The Hold'em module calls this on the winner
/// count for both decisions, so they key on the proved
/// predicate rather than inline emptiness checks — the
/// payout sibling of [`has_eligible_contender`] and
/// [`count_winner`].
#[cfg(not(dekki_verus))]
pub fn has_winner(winner_count: u64) -> bool {
    winner_count >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning a payable pot to exactly at least one tied
// winner, so a winnerless pot can never pass as payable.
#[cfg(dekki_verus)]
verus! {
    pub fn has_winner(winner_count: u64) -> (result: bool)
        ensures
            result == (winner_count >= 1),
    {
        winner_count >= 1
    }
}

/// Whether a merged pot run is open: exactly when at least
/// one contributor is recorded for it
/// (`run_contributor_count >= 1`). Before the first level
/// there is no run to merge into or flush, so `decompose`
/// starts a fresh run instead of merging, and flushes a run
/// into a finished layer only once it holds contributors —
/// an empty run would finish as a layer nobody contributed
/// to. The Hold'em module calls this on the run contributor
/// count for the merge guard and both flush decisions, so
/// they key on the proved predicate rather than inline
/// emptiness checks — the decomposition sibling of
/// [`has_winner`] and [`same_contributor_membership`].
#[cfg(not(dekki_verus))]
pub fn has_run_contributor(run_contributor_count: u64) -> bool {
    run_contributor_count >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning an open run to exactly at least one recorded
// contributor, so an empty run can never pass as open.
#[cfg(dekki_verus)]
verus! {
    pub fn has_run_contributor(run_contributor_count: u64) -> (result: bool)
        ensures
            result == (run_contributor_count >= 1),
    {
        run_contributor_count >= 1
    }
}

/// Whether pot decomposition has any layer to build: exactly
/// when at least one distinct positive contribution level
/// remains after compression (`level_count >= 1`). With no
/// level every contribution was zero, so there are no chips
/// to slice into main or side pots and `decompose` returns
/// no pots instead of entering the run-merging loop. The
/// Hold'em module calls this on the compressed level count
/// for that early return, so the empty-decomposition
/// decision keys on the proved predicate rather than an
/// inline emptiness check — the decomposition sibling of
/// [`has_run_contributor`] and [`is_new_level`].
#[cfg(not(dekki_verus))]
pub fn has_contribution_level(level_count: u64) -> bool {
    level_count >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning a non-empty decomposition to exactly at least
// one distinct positive contribution level, so an all-zero
// contribution set can never pass as having a layer to build.
#[cfg(dekki_verus)]
verus! {
    pub fn has_contribution_level(level_count: u64) -> (result: bool)
        ensures
            result == (level_count >= 1),
    {
        level_count >= 1
    }
}

/// Whether the host-set blinds can be dealt: exactly when
/// `0 < small_blind <= big_blind`. These are the model's
/// `SmallBlind` and `BigBlind` in `spec/HoldemBetting.tla`,
/// posted at the deal as `Min(initStack[sbS], SmallBlind)`
/// and `Min(initStack[bbS], BigBlind)`; the fixed host-set
/// structure itself is the confirmed #161 decision and is
/// unchanged here. A zero small blind would let the first
/// street open with nothing committed, and inverted blinds
/// would make the small blind the bet to match instead of
/// the big blind. The Hold'em module calls this in
/// `Config::validate` for the deal-time refusal, so it keys
/// on the proved predicate rather than an inline
/// conjunction — the deal-side half of
/// [`blind_raise_consistent`], which assumes exactly this
/// ordering for a hand already dealt. The Cargo definition
/// is `const` so `Config::validate` stays `const`; the
/// Verus definition is plain, as the verifier compiles
/// this module standalone and never sees the Hold'em
/// caller.
#[cfg(not(dekki_verus))]
pub const fn blinds_are_valid(small_blind: u64, big_blind: u64) -> bool {
    small_blind > 0 && small_blind <= big_blind
}

// The verified definition: same executable body as above, plus the
// contract pinning dealable blinds to exactly a positive small
// blind no larger than the big blind, so zero or inverted blinds
// can never pass as dealable.
#[cfg(dekki_verus)]
verus! {
    pub fn blinds_are_valid(small_blind: u64, big_blind: u64) -> (result: bool)
        ensures
            result == (small_blind > 0 && small_blind <= big_blind),
    {
        small_blind > 0 && small_blind <= big_blind
    }
}

/// Whether the per-seat starting stack can be dealt:
/// exactly when `starting_stack >= 1`. The model's
/// `initStack` draws each seat's stack from
/// `StackChoices` in `spec/HoldemBetting.tla`, and
/// `issued` totals them; a zero starting stack would deal
/// every seat in with no chips, so nobody could post a
/// blind or act and the hand could never start. The
/// Hold'em module calls this in `Config::validate` for
/// the deal-time refusal, so it keys on the proved
/// predicate rather than an inline zero check — the
/// starting-stack sibling of [`blinds_are_valid`] and
/// [`issued_total_after_stack`]. The Cargo definition is
/// `const` so `Config::validate` stays `const`; the
/// Verus definition is plain, as the verifier compiles
/// this module standalone and never sees the Hold'em
/// caller.
#[cfg(not(dekki_verus))]
pub const fn starting_stack_is_valid(starting_stack: u64) -> bool {
    starting_stack >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning a dealable starting stack to exactly at least
// one chip, so a zero stack can never pass as dealable.
#[cfg(dekki_verus)]
verus! {
    pub fn starting_stack_is_valid(starting_stack: u64) -> (result: bool)
        ensures
            result == (starting_stack >= 1),
    {
        starting_stack >= 1
    }
}

/// Whether a seat occurrence is a duplicate: exactly when
/// the seat already occurred at least once earlier in the
/// same list (`prior_occurrences >= 1`). Every Hold'em list
/// of seats is a set in the models — `Seats` and its subsets
/// in `spec/HoldemPots.tla`, the eligible seats the blinds
/// are picked from, and the contenders ranked at showdown —
/// so a second occurrence of one seat is never a second
/// player: in `credits` it would be paid a double share of
/// one pot, in `blind_seats` one seat could be picked for
/// both blinds, at showdown one contender would be
/// ranked and asked to reveal twice, and in `decompose` a
/// seat recorded twice among the contribution, folded, or
/// rank inputs would be counted, folded, or ranked twice.
/// The Hold'em module calls this on the count of prior
/// occurrences for those duplicate checks, so they key on
/// the proved predicate rather than inline membership
/// checks — the seat-set sibling of [`seat_is_other`] and
/// [`seat_number_is_valid`].
#[cfg(not(dekki_verus))]
pub fn seat_is_duplicate(prior_occurrences: u64) -> bool {
    prior_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning a duplicate to exactly at least one prior
// occurrence, so a first occurrence can never pass as a duplicate
// and a repeat can never pass as a first occurrence.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_duplicate(prior_occurrences: u64) -> (result: bool)
        ensures
            result == (prior_occurrences >= 1),
    {
        prior_occurrences >= 1
    }
}

/// Whether a seat sits clockwise after the button in seat
/// order: exactly when its seat number is greater than the
/// button's (`seat > button`). Hole cards are dealt one at
/// a time clockwise starting left of the button, so the
/// deal order starts at the first eligible seat after the
/// button and wraps to the first eligible seat when none
/// follows it. The Hold'em module calls this for that
/// deal-order rotation start, so it keys on the proved
/// predicate rather than an inline seat comparison — the
/// clockwise-order sibling of [`seat_is_other`] and
/// [`next_clockwise_seat`]. The button itself is never
/// after itself, so it can never be dealt to first.
#[cfg(not(dekki_verus))]
pub fn seat_is_after_button(seat: u64, button: u64) -> bool {
    seat > button
}

// The verified definition: same executable body as above, plus the
// contract pinning after-the-button to exactly a greater seat
// number, so the button and every seat before it can never pass
// as the first seat clockwise from the button.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_after_button(seat: u64, button: u64) -> (result: bool)
        ensures
            result == (seat > button),
    {
        seat > button
    }
}

/// Whether a named winner of a pot may be paid from it:
/// exactly when the seat occurs at least once in the pot's
/// eligible set (`eligible_occurrences >= 1`). Winners are
/// the tied best eligible contenders — contributors to the
/// layer that have not folded, the model's `Winners(l)`
/// subset of `Contenders(l)` in `spec/HoldemPots.tla` — so
/// paying a winner outside the eligible set would break
/// the model's `Eligibility` invariant, crediting a folded
/// seat or a non-contributor. The Hold'em module calls
/// this on the count of the winner's occurrences in the
/// pot's eligible list for that refusal in `credits`, so
/// it keys on the proved predicate rather than an inline
/// membership check — the payout-eligibility sibling of
/// [`eligible_for_layer`] and [`seat_is_duplicate`].
#[cfg(not(dekki_verus))]
pub fn winner_is_eligible(eligible_occurrences: u64) -> bool {
    eligible_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning winner eligibility to exactly at least one
// occurrence in the eligible set, so a seat absent from it can
// never pass as payable and a listed eligible seat can never be
// refused as ineligible.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_is_eligible(eligible_occurrences: u64) -> (result: bool)
        ensures
            result == (eligible_occurrences >= 1),
    {
        eligible_occurrences >= 1
    }
}

/// Whether a seat is one of the listed contenders at
/// showdown: exactly when the seat occurs at least once
/// in the contender list (`contender_occurrences >= 1`).
/// The contenders are the non-folded seats ranked for
/// showdown — the model's `Contenders` set in
/// `spec/HoldemPots.tla` — so only a listed contender
/// may enter the show order, show first as the river
/// aggressor, or be picked as the first contender
/// clockwise from the button; a folded or unranked seat
/// asked to reveal would break the hidden-hand rule.
/// The Hold'em module calls this on the count of the
/// seat's occurrences in the contender list for those
/// three membership checks in showdown, so they key on
/// the proved predicate rather than inline membership
/// checks — the listed-membership sibling of
/// [`seat_is_contender`] (the not-folded half) and
/// [`winner_is_eligible`].
#[cfg(not(dekki_verus))]
pub fn seat_is_listed_contender(contender_occurrences: u64) -> bool {
    contender_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning listed-contender membership to exactly at least
// one occurrence in the contender list, so a seat absent from it
// can never pass as a contender and a listed contender can never
// be skipped as absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_listed_contender(contender_occurrences: u64) -> (result: bool)
        ensures
            result == (contender_occurrences >= 1),
    {
        contender_occurrences >= 1
    }
}

/// Whether a seat is one of the candidate seats for the
/// next turn: exactly when the seat occurs at least once
/// in the candidate list (`candidate_occurrences >= 1`).
/// The candidates are the seats that still need to act —
/// the model's `NeedsAction` set in
/// `spec/HoldemBetting.tla` — so the clockwise search
/// for the next turn stops only at a listed candidate;
/// a seat that has folded, is all-in, or has already
/// matched the bet must never be given the turn. The
/// Hold'em module calls this on the count of the seat's
/// occurrences in the candidate list for that search,
/// so it keys on the proved predicate rather than an
/// inline membership check — the turn-selection sibling
/// of [`seat_is_listed_contender`] (showdown membership)
/// and [`seat_needs_action`] (the per-seat half).
#[cfg(not(dekki_verus))]
pub fn seat_is_candidate(candidate_occurrences: u64) -> bool {
    candidate_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning candidate membership to exactly at least one
// occurrence in the candidate list, so a seat absent from it can
// never take the turn and a listed candidate can never be skipped
// as absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_candidate(candidate_occurrences: u64) -> (result: bool)
        ensures
            result == (candidate_occurrences >= 1),
    {
        candidate_occurrences >= 1
    }
}

/// Whether a seat's hole cards are shown at showdown:
/// exactly when the seat occurs at least once in the
/// shown list (`shown_occurrences >= 1`). The shown
/// seats are the rule-authorized reveal of
/// `spec/Visibility.tla` — the first shower and each
/// contender that beats or ties the best hand shown so
/// far (every contender when all-in) — so only a listed
/// seat's hole cards may become visible to everyone; a
/// mucked or folded hand absent from the list must stay
/// hidden from other players in live views and replays.
/// The Hold'em module calls this on the count of the
/// owner's occurrences in the showdown shown list for
/// that reveal check, so it keys on the proved
/// predicate rather than an inline membership check —
/// the reveal-membership sibling of
/// [`seat_is_listed_contender`] (showdown membership)
/// and [`hand_must_reveal`] (the per-hand half).
#[cfg(not(dekki_verus))]
pub fn seat_is_shown(shown_occurrences: u64) -> bool {
    shown_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning shown membership to exactly at least one
// occurrence in the shown list, so a seat absent from it can never
// have its hole cards revealed and a shown seat can never be
// skipped as absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_shown(shown_occurrences: u64) -> (result: bool)
        ensures
            result == (shown_occurrences >= 1),
    {
        shown_occurrences >= 1
    }
}

/// Whether a seat's hole cards are mucked at showdown:
/// exactly when the seat occurs at least once in the
/// mucked list (`mucked_occurrences >= 1`). The mucked
/// seats are the contenders whose hands stay hidden
/// under the reveal rule of `spec/Visibility.tla` —
/// a strictly worse hand that neither beats nor ties
/// the best hand shown so far — so a listed seat's
/// hole cards must never become visible to everyone,
/// even in a restored or hand-built state that also
/// lists the seat among the shown seats. The Hold'em
/// module calls this on the count of the owner's
/// occurrences in the showdown mucked list as a
/// negative gate on that reveal check, so it keys on
/// the proved predicate rather than an inline
/// membership check — the hidden-membership sibling
/// of [`seat_is_shown`] (the reveal half) and
/// [`hand_must_reveal`] (the per-hand half).
#[cfg(not(dekki_verus))]
pub fn seat_is_mucked(mucked_occurrences: u64) -> bool {
    mucked_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning mucked membership to exactly at least one
// occurrence in the mucked list, so a seat absent from it can never
// be treated as mucked and a mucked seat can never be skipped as
// absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_mucked(mucked_occurrences: u64) -> (result: bool)
        ensures
            result == (mucked_occurrences >= 1),
    {
        mucked_occurrences >= 1
    }
}

/// Whether a seat has folded for pot decomposition:
/// exactly when the seat occurs at least once in the
/// folded set (`folded_occurrences >= 1`). The folded
/// seats are excluded from the model's `Contenders`
/// set in `spec/HoldemPots.tla`, so a listed seat can
/// never be eligible to win a pot layer its chips
/// contributed to, while a seat absent from the set
/// keeps its eligibility however many layers it
/// contributed to. The Hold'em module calls this on
/// the count of the contributor's occurrences in the
/// folded set for the eligibility filter in
/// `finish_layer`, so it keys on the proved
/// predicate rather than an inline membership check —
/// the folded-membership sibling of
/// [`eligible_for_layer`] (the per-layer half) and
/// [`seat_is_contender`] (the per-seat half).
#[cfg(not(dekki_verus))]
pub fn seat_is_folded(folded_occurrences: u64) -> bool {
    folded_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning folded membership to exactly at least one
// occurrence in the folded set, so a seat absent from it can never
// be treated as folded and a folded seat can never be skipped as
// absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_folded(folded_occurrences: u64) -> (result: bool)
        ensures
            result == (folded_occurrences >= 1),
    {
        folded_occurrences >= 1
    }
}

/// Whether a seat is one of the listed eligible seats
/// for a hand: exactly when the seat occurs at least
/// once in the eligible list (`eligible_occurrences
/// >= 1`). The eligible seats are the seats holding
/// chips, dealt in and able to hold the button — the
/// listed-membership half of [`seat_is_eligible`]
/// (the holds-chips half) — so only a listed seat may
/// be picked as the next eligible seat clockwise or
/// accepted as the button; a seat absent from the
/// list holds no chips in this hand and must never
/// post a blind or hold the button. The Hold'em
/// module calls this on the count of the seat's
/// occurrences in the eligible list for those two
/// membership checks, so they key on the proved
/// predicate rather than inline membership checks —
/// the eligible-membership sibling of
/// [`seat_is_listed_contender`] (showdown membership)
/// and [`seat_is_folded`] (folded membership).
#[cfg(not(dekki_verus))]
pub fn seat_is_listed_eligible(eligible_occurrences: u64) -> bool {
    eligible_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning listed-eligible membership to exactly at least
// one occurrence in the eligible list, so a seat absent from it can
// never pass as eligible and a listed eligible seat can never be
// skipped as absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_listed_eligible(eligible_occurrences: u64) -> (result: bool)
        ensures
            result == (eligible_occurrences >= 1),
    {
        eligible_occurrences >= 1
    }
}

/// Whether a seat has hole cards recorded for a
/// showdown: exactly when the seat occurs at least
/// once among the hole-card entries
/// (`hole_occurrences >= 1`). Only a contender with
/// recorded hole cards can be ranked — a contender
/// with no entry has no hand to evaluate and must
/// be dropped before show order, never ranked on
/// absent cards. The Hold'em module calls this on
/// the count of the seat's occurrences among the
/// hole-card entries for that drop check, so it
/// keys on the proved predicate rather than an
/// inline lookup miss — the hole-card sibling of
/// [`seat_is_listed_contender`] (contender
/// membership) and [`hole_hand_is_complete`] (the
/// two-card completeness half).
#[cfg(not(dekki_verus))]
pub fn seat_has_hole_cards(hole_occurrences: u64) -> bool {
    hole_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning hole-card presence to exactly at least one
// occurrence among the hole-card entries, so a contender with no
// recorded hole cards can never pass as ranked and a contender
// with recorded hole cards can never be dropped as absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_has_hole_cards(hole_occurrences: u64) -> (result: bool)
        ensures
            result == (hole_occurrences >= 1),
    {
        hole_occurrences >= 1
    }
}

/// Whether a seat is ranked for a showdown: exactly
/// when the seat occurs at least once among the
/// ranked entries (`ranked_occurrences >= 1`). Only
/// a ranked seat has a hand rank to compare for the
/// reveal decision — a seat in show order with no
/// ranked entry has nothing to reveal or muck and
/// must be dropped before that decision, never
/// revealed on an absent rank, and likewise has no
/// rank to list when the ranked entries are
/// reordered into show order. The Hold'em module
/// calls this on the count of the seat's occurrences
/// among the ranked entries for those drop checks, so
/// it keys on the proved predicate rather than an
/// inline lookup miss — the ranked-membership
/// sibling of [`seat_is_listed_contender`]
/// (contender membership) and
/// [`has_ranked_contender`] (the any-ranked half).
#[cfg(not(dekki_verus))]
pub fn seat_is_ranked(ranked_occurrences: u64) -> bool {
    ranked_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning ranked membership to exactly at least one
// occurrence among the ranked entries, so a seat with no ranked
// entry can never pass as ranked and a ranked seat can never be
// dropped as absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_ranked(ranked_occurrences: u64) -> (result: bool)
        ensures
            result == (ranked_occurrences >= 1),
    {
        ranked_occurrences >= 1
    }
}

/// Whether a seat is a contributor: exactly when
/// the seat occurs at least once among the
/// contribution entries
/// (`contributor_occurrences >= 1`). Only a
/// contributor has a recorded contribution to
/// adjust — a seat with no contribution entry has
/// nothing to debit the uncalled excess from and
/// must be skipped before that adjustment, never
/// credited or debited on an absent entry. The
/// Hold'em module calls this on the count of the
/// seat's occurrences among the contribution
/// entries for that lookup check in
/// `current_pots`, so it keys on the proved
/// predicate rather than an inline lookup miss —
/// the contributor-membership sibling of
/// [`seat_is_ranked`] (ranked membership) and
/// [`has_run_contributor`] (the any-contributor
/// half).
#[cfg(not(dekki_verus))]
pub fn seat_is_contributor(contributor_occurrences: u64) -> bool {
    contributor_occurrences >= 1
}

// The verified definition: same executable body as above, plus the
// contract pinning contributor membership to exactly at least one
// occurrence among the contribution entries, so a seat with no
// contribution entry can never pass as a contributor and a
// contributor can never be skipped as absent.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_is_contributor(contributor_occurrences: u64) -> (result: bool)
        ensures
            result == (contributor_occurrences >= 1),
    {
        contributor_occurrences >= 1
    }
}

/// The one-based seat number for a zero-based `index` into
/// the per-seat arrays (or a zero-based drawn offset): seats
/// are numbered from one (the model's `Seats`,
/// `spec/HoldemPots.tla`), so index `i` is seat `i + 1`.
/// The engine only passes indices below the validated seat
/// count, where this is exact; an index at the `u64` ceiling
/// saturates there instead of wrapping onto seat zero or
/// panicking, staying past every real seat. The Hold'em
/// module calls this for its deal-path seat constructions,
/// so they key on the proved offset rather than inline
/// arithmetic.
#[cfg(not(dekki_verus))]
pub fn seat_number_from_index(index: u64) -> u64 {
    if index < u64::MAX {
        index + 1
    } else {
        u64::MAX
    }
}

// The verified definition: same executable body as above, plus the
// contract pinning the seat number to exactly one past the index
// below the ceiling — never seat zero — and saturating at the
// ceiling instead of wrapping.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_number_from_index(index: u64) -> (result: u64)
        ensures
            result >= 1,
            index < u64::MAX ==> result == index + 1,
            index == u64::MAX ==> result == u64::MAX,
    {
        if index < u64::MAX {
            index + 1
        } else {
            u64::MAX
        }
    }
}

/// The zero-based per-seat array index for a one-based
/// seat number: seats are numbered from one (the model's
/// `Seats`, `spec/HoldemPots.tla`), so seat `n` sits at
/// index `n - 1` — the inverse of
/// [`seat_number_from_index`]. The engine only passes
/// seats within the validated seat count, where this is
/// exact; seat zero is not a seat in any hand and maps to
/// the `u64` ceiling instead of wrapping onto a real
/// seat's index, staying past every per-seat array. The
/// Hold'em module calls this for its per-seat array
/// indexing, so it keys on the proved offset rather than
/// inline arithmetic.
#[cfg(not(dekki_verus))]
pub fn seat_index_from_number(seat: u64) -> u64 {
    if seat >= 1 { seat - 1 } else { u64::MAX }
}

// The verified definition: same executable body as above, plus the
// contract pinning the index to exactly one below the seat number
// for every real seat — the inverse of seat_number_from_index
// there — and seat zero to the ceiling instead of wrapping.
#[cfg(dekki_verus)]
verus! {
    pub fn seat_index_from_number(seat: u64) -> (result: u64)
        ensures
            seat >= 1 ==> result == seat - 1,
            seat == 0 ==> result == u64::MAX,
    {
        if seat >= 1 {
            seat - 1
        } else {
            u64::MAX
        }
    }
}

/// A seat number, seat count, or seat distance capped at
/// the `u8` ceiling seats are stored in: the value itself
/// when it fits in a `u8`, and 255 when it does not. The
/// proved seat helpers and the deal paths only produce
/// values within the validated seat count, where this is
/// exact; an oversized value saturates at the ceiling
/// instead of truncating or wrapping onto a real seat,
/// staying past every seat at the table. The Hold'em
/// module calls this for its `u8` seat conversion, so it
/// keys on the proved cap rather than inline conversion
/// fallback.
#[cfg(not(dekki_verus))]
pub fn capped_seat_value(value: u64) -> u64 {
    if value <= 255 { value } else { 255 }
}

// The verified definition: same executable body as above, plus the
// contract pinning the cap to exactly the value at or below the u8
// ceiling — so every real seat passes through unchanged — and to
// the ceiling above it, never wrapping onto a real seat.
#[cfg(dekki_verus)]
verus! {
    pub fn capped_seat_value(value: u64) -> (result: u64)
        ensures
            result <= 255,
            value <= 255 ==> result == value,
            value > 255 ==> result == 255,
    {
        if value <= 255 {
            value
        } else {
            255
        }
    }
}

/// A drawn zero-based offset, or the first offset when the
/// draw produced none: the entropy draw below the seat (or
/// eligible-seat) count passes through exactly, so the
/// button lands on the drawn seat, and a missing draw
/// falls back to offset zero — the first seat — instead of
/// past the table. The Hold'em module calls this for both
/// of its entropy-drawn button picks, so they key on the
/// proved fallback rather than inline fallback.
#[cfg(not(dekki_verus))]
pub fn drawn_offset_or_first(drawn: Option<u64>) -> u64 {
    drawn.unwrap_or_default()
}

// The verified definition: the same fallback spelled as a match
// for the prover, plus the contract pinning a present draw to
// exactly that offset and a missing draw to offset zero, the
// first seat.
#[cfg(dekki_verus)]
verus! {
    pub fn drawn_offset_or_first(drawn: Option<u64>) -> (result: u64)
        ensures
            match drawn {
                Some(offset) => result == offset,
                None => result == 0,
            },
    {
        match drawn {
            Some(offset) => offset,
            None => 0,
        }
    }
}

/// Whether a hand is complete — settled by fold win or
/// showdown — rather than still in a betting street. The
/// Hold'em module's phase has exactly these two states, so
/// a complete hand admits no legal options and no further
/// action, reports complete to the run layer, and is the
/// only phase whose showdown reveal may expose hole cards;
/// a hand still betting does none of those. The module
/// calls this for every production phase check, so they
/// key on the proved predicate rather than inline phase
/// comparisons that could drift apart.
#[cfg(not(dekki_verus))]
pub fn hand_is_complete(complete: bool) -> bool {
    complete
}

// The verified definition: same executable body as above,
// plus the contract pinning completeness to exactly the
// complete phase — never complete while betting, and
// always complete once settled.
#[cfg(dekki_verus)]
verus! {
    pub fn hand_is_complete(complete: bool) -> (result: bool)
        ensures
            result == complete,
    {
        complete
    }
}

/// Whether the current street is the river — the last
/// betting street, after which a closed street goes to
/// showdown instead of advancing. The Hold'em module's
/// street has exactly four states (preflop, flop, turn,
/// river), so only a river wager records the river
/// aggressor who orders the showdown reveal, and only a
/// river close settles at showdown; every earlier street
/// does neither. The module calls this for both
/// production river-street checks, so they key on the
/// proved predicate rather than inline street comparisons
/// that could drift apart.
#[cfg(not(dekki_verus))]
pub fn street_is_river(river: bool) -> bool {
    river
}

// The verified definition: same executable body as above,
// plus the contract pinning river-ness to exactly the
// river street — never the river on an earlier street,
// and always the river once the last board card is out.
#[cfg(dekki_verus)]
verus! {
    pub fn street_is_river(river: bool) -> (result: bool)
        ensures
            result == river,
    {
        river
    }
}

/// Whether the current street is preflop — the first
/// betting street, where the blinds are posted and no
/// board cards are out. The Hold'em module's street has
/// exactly four states (preflop, flop, turn, river), so
/// only preflop does a seat's contribution equal its
/// street bet, only preflop may a last-acted marker be
/// missing for the blinds, and only preflop may the last
/// aggressor be absent at a positive bet; every later
/// street is none of those. The module calls this for
/// all three production preflop-street checks, so they
/// key on the proved predicate rather than inline street
/// comparisons that could drift apart.
#[cfg(not(dekki_verus))]
pub fn street_is_preflop(preflop: bool) -> bool {
    preflop
}

// The verified definition: same executable body as above,
// plus the contract pinning preflop-ness to exactly the
// preflop street — never preflop once board cards are
// out, and always preflop on the first betting street.
#[cfg(dekki_verus)]
verus! {
    pub fn street_is_preflop(preflop: bool) -> (result: bool)
        ensures
            result == preflop,
    {
        preflop
    }
}

/// Whether the current street is the flop — the second
/// betting street, where the first three board cards are
/// dealt. The Hold'em module's street has exactly four
/// states (preflop, flop, turn, river), so only the flop
/// deals three board cards; the turn and river deal one
/// each and preflop deals none. The module calls this for
/// its production flop-street check (the board-card count
/// when dealing a board street), so it keys on the proved
/// predicate rather than an inline street comparison.
#[cfg(not(dekki_verus))]
pub fn street_is_flop(flop: bool) -> bool {
    flop
}

// The verified definition: same executable body as above,
// plus the contract pinning flop-ness to exactly the flop
// street — never the flop on any other street, and always
// the flop when the first three board cards are dealt.
#[cfg(dekki_verus)]
verus! {
    pub fn street_is_flop(flop: bool) -> (result: bool)
        ensures
            result == flop,
    {
        flop
    }
}

/// Whether no seat holds the turn: exactly when the recorded
/// turn is absent (`turn is None`). In the model the turn is
/// a seat or `0` for none (`spec/HoldemBetting.tla`), and
/// every betting action is guarded by `p = turn`, so an
/// absent turn admits no action: at the deal it means every
/// eligible seat is all-in from the blinds and the hand runs
/// out at once instead of waiting for action nobody can
/// take. The Hold'em module calls this for that production
/// deal runout check, so it keys on the proved predicate
/// rather than an inline absence check. It complements
/// [`seat_holds_turn`], which names the one seat that may
/// act when a turn is present.
#[cfg(not(dekki_verus))]
pub fn turn_is_absent(turn: Option<u64>) -> bool {
    turn.is_none()
}

// The verified definition: same executable body as above,
// plus the contract pinning an absent turn to exactly no
// recorded turn seat — never absent while a seat holds the
// turn, and always absent when none does.
#[cfg(dekki_verus)]
verus! {
    pub fn turn_is_absent(turn: Option<u64>) -> (result: bool)
        ensures
            result == (turn is None),
    {
        turn.is_none()
    }
}

/// Whether a call is offered to the seat holding the turn:
/// exactly when [`call_payment`] returned an amount
/// (`call_amount is Some`). In the model `Call(p)` is
/// guarded by `streetBet[p] < currentBet`
/// (`spec/HoldemBetting.tla`) — the seat still owes chips —
/// which is exactly when `call_payment` yields the amount
/// the call would pay, and `None` when nothing is owed.
/// The Hold'em module calls this for its production
/// offered-call check when listing the legal actions, so
/// it keys on the proved predicate rather than an inline
/// presence check. It complements [`seat_owes_chips`],
/// which names the same guard from the seat's street bet
/// and the current bet, and [`call_payment`], which prices
/// the call this predicate offers.
#[cfg(not(dekki_verus))]
pub fn call_is_offered(call_amount: Option<u64>) -> bool {
    call_amount.is_some()
}

// The verified definition: same executable body as above,
// plus the contract pinning an offered call to exactly a
// present call amount — never offered when `call_payment`
// returned no amount, and always offered when it did.
#[cfg(dekki_verus)]
verus! {
    pub fn call_is_offered(call_amount: Option<u64>) -> (result: bool)
        ensures
            result == (call_amount is Some),
    {
        call_amount.is_some()
    }
}

/// Whether an all-in is offered to the seat holding the
/// turn: exactly when [`offered_all_in_total`] returned a
/// total (`all_in_total is Some`). In the model the all-in
/// is `Call(p)` paying the whole stack when the target does
/// not exceed `currentBet`, or `WagerTo(p, maxTarget)` with
/// `isAllIn == target = maxTarget` (`spec/HoldemBetting.tla`)
/// — which is exactly when `offered_all_in_total` yields
/// the total the all-in would commit, and `None` when no
/// legal all-in exists. The Hold'em module calls this for
/// its production offered-all-in check when listing the
/// legal actions, so it keys on the proved predicate
/// rather than an inline presence check. It complements
/// [`offered_all_in_total`], which prices the all-in this
/// predicate offers, and [`call_is_offered`], the same
/// presence pattern for the offered call.
#[cfg(not(dekki_verus))]
pub fn all_in_is_offered(all_in_total: Option<u64>) -> bool {
    all_in_total.is_some()
}

// The verified definition: same executable body as above,
// plus the contract pinning an offered all-in to exactly a
// present all-in total — never offered when
// `offered_all_in_total` returned no total, and always
// offered when it did.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_is_offered(all_in_total: Option<u64>) -> (result: bool)
        ensures
            result == (all_in_total is Some),
    {
        all_in_total.is_some()
    }
}

/// Whether a wager is offered to the seat holding the
/// turn: exactly when [`wager_range`] returned a range
/// (`wager is Some`), gated by [`wager_may_be_offered`]
/// in the Hold'em module. In the model `WagerTo(p,
/// target)` requires a legal target above `currentBet`
/// up to `maxTarget` (`spec/HoldemBetting.tla`) — which
/// is exactly when `wager_range` yields the
/// minimum-to-all-in target range the wager would use,
/// and `None` when no legal wager exists. The Hold'em
/// module calls this for its production offered-wager
/// check when listing the legal actions, so it keys on
/// the proved predicate rather than an inline presence
/// check. It complements [`wager_range`], which prices
/// the wager this predicate offers, and
/// [`call_is_offered`] / [`all_in_is_offered`], the same
/// presence pattern for the offered call and all-in.
#[cfg(not(dekki_verus))]
pub fn wager_is_offered(wager: Option<(u64, u64)>) -> bool {
    wager.is_some()
}

// The verified definition: same executable body as above,
// plus the contract pinning an offered wager to exactly a
// present wager range — never offered when `wager_range`
// returned no range, and always offered when it did.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_is_offered(wager: Option<(u64, u64)>) -> (result: bool)
        ensures
            result == (wager is Some),
    {
        wager.is_some()
    }
}

/// Whether a check is offered to the seat holding the
/// turn: exactly when the seat has already matched the
/// current bet, as computed by [`check_is_free`] in the
/// Hold'em module (`check` in `LegalOptions`). In the
/// model `Check(p)` requires `streetBet[p] = currentBet`
/// (`spec/HoldemBetting.tla`) — which is exactly when
/// `check_is_free` holds, and a seat below the current
/// bet must call, wager, or fold instead. The Hold'em
/// module calls this for its production offered-check
/// when listing the legal actions, so it keys on the
/// proved predicate rather than an inline flag check.
/// It complements [`check_is_free`], which decides the
/// free check this predicate offers, and
/// [`call_is_offered`] / [`all_in_is_offered`] /
/// [`wager_is_offered`], the same offered-action pattern
/// for the offered call, all-in, and wager.
#[cfg(not(dekki_verus))]
pub fn check_is_offered(check: bool) -> bool {
    check
}

// The verified definition: same executable body as above,
// plus the contract pinning an offered check to exactly a
// free check — never offered when the seat still owes
// chips, and always offered when it has matched the bet.
#[cfg(dekki_verus)]
verus! {
    pub fn check_is_offered(check: bool) -> (result: bool)
        ensures
            result == check,
    {
        check
    }
}

/// Whether a fold is offered to the seat holding the
/// turn: exactly when the seat owes chips, as computed
/// for `fold` in the Hold'em module's `LegalOptions`.
/// In the model `Fold(p)` requires
/// `streetBet[p] < currentBet` (`spec/HoldemBetting.tla`)
/// — a seat that has matched the current bet checks
/// instead of folding. The Hold'em module calls this
/// for its production offered-fold check when listing
/// the legal actions, so it keys on the proved
/// predicate rather than an inline flag check. It
/// complements [`check_is_offered`] /
/// [`call_is_offered`] / [`wager_is_offered`] /
/// [`all_in_is_offered`], the same offered-action
/// pattern for the offered check, call, wager, and
/// all-in, completing the offered-action set.
#[cfg(not(dekki_verus))]
pub fn fold_is_offered(fold: bool) -> bool {
    fold
}

// The verified definition: same executable body as above,
// plus the contract pinning an offered fold to exactly a
// seat that owes chips — never offered when the seat has
// matched the bet, and always offered when it has not.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_is_offered(fold: bool) -> (result: bool)
        ensures
            result == fold,
    {
        fold
    }
}

/// Whether the pinned automatic fallback folds: exactly
/// when no check is offered and a fold is offered, as
/// computed for `check` / `fold` in the Hold'em module's
/// `LegalOptions`. The fallback is check if free, else
/// fold (rules §4.4) — a seat that has matched the
/// current bet checks rather than folding, and a seat
/// with neither option has no automatic action. The
/// Hold'em module calls this for its production
/// automatic-action fallback, so the priority keys on
/// the proved predicate rather than an inline flag
/// combination. It complements [`check_is_offered`] /
/// [`fold_is_offered`], which offer the two actions
/// this predicate prioritises.
#[cfg(not(dekki_verus))]
pub fn automatic_fold_is_chosen(check: bool, fold: bool) -> bool {
    !check && fold
}

// The verified definition: same executable body as above,
// plus the contract pinning an automatic fold to exactly
// no offered check with an offered fold — never chosen
// when a check is free or no fold is offered, and always
// chosen otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn automatic_fold_is_chosen(check: bool, fold: bool) -> (result: bool)
        ensures
            result == (!check && fold),
    {
        !check && fold
    }
}

/// Whether the pinned automatic fallback checks: exactly
/// when a check is offered, as computed for `check` /
/// `fold` in the Hold'em module's `LegalOptions`,
/// regardless of whether a fold is also offered. The
/// fallback is check if free, else fold (rules §4.4) — a
/// seat that has matched the current bet checks rather
/// than folding, so an offered check always wins the
/// priority, and a seat with no offered check never
/// checks automatically. The Hold'em module calls this
/// for its production automatic-action fallback, so the
/// priority keys on the proved predicate rather than an
/// inline flag check. It complements
/// [`automatic_fold_is_chosen`], the other half of the
/// fallback priority, and [`check_is_offered`] /
/// [`fold_is_offered`], which offer the two actions
/// these predicates prioritise.
#[cfg(not(dekki_verus))]
pub fn automatic_check_is_chosen(check: bool, _fold: bool) -> bool {
    check
}

// The verified definition: same executable body as above,
// plus the contract pinning an automatic check to exactly
// an offered check — always chosen when a check is free,
// whatever the fold option, and never chosen otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn automatic_check_is_chosen(check: bool, _fold: bool) -> (result: bool)
        ensures
            result == check,
    {
        check
    }
}

/// Whether the pinned automatic fallback has any action
/// to take: exactly when a check or a fold is offered, as
/// computed for `check` / `fold` in the Hold'em module's
/// `LegalOptions`. The fallback is check if free, else
/// fold (rules §4.4), so an automatic action exists
/// exactly when at least one of those two options is
/// offered, and a seat offered neither has no automatic
/// action. The Hold'em module calls this for its
/// production automatic-action fallback, so the
/// no-action case keys on the proved predicate rather
/// than falling through the priority checks. It
/// complements [`automatic_check_is_chosen`] /
/// [`automatic_fold_is_chosen`], which pick between the
/// two actions this predicate says exist, and
/// [`check_is_offered`] / [`fold_is_offered`], which
/// offer them.
#[cfg(not(dekki_verus))]
pub fn automatic_action_is_available(check: bool, fold: bool) -> bool {
    check || fold
}

// The verified definition: same executable body as above,
// plus the contract pinning an available automatic
// action to exactly an offered check or an offered
// fold — available whenever either option is offered,
// and never when neither is.
#[cfg(dekki_verus)]
verus! {
    pub fn automatic_action_is_available(check: bool, fold: bool) -> (result: bool)
        ensures
            result == (check || fold),
    {
        check || fold
    }
}

/// Whether the pinned automatic fallback has no action
/// to take: exactly when neither a check nor a fold is
/// offered, as computed for `check` / `fold` in the
/// Hold'em module's `LegalOptions`. The fallback is
/// check if free, else fold (rules §4.4), so a seat
/// offered neither option has no automatic action,
/// while a seat offered either one does. The Hold'em
/// module calls this for its production
/// automatic-action fallback, so the no-action case
/// keys on the proved predicate directly rather than
/// negating [`automatic_action_is_available`] at the
/// call site. It is the exact complement of
/// [`automatic_action_is_available`] and complements
/// [`automatic_check_is_chosen`] /
/// [`automatic_fold_is_chosen`], which pick between
/// the two actions whose absence this predicate pins.
#[cfg(not(dekki_verus))]
pub fn automatic_action_is_unavailable(check: bool, fold: bool) -> bool {
    !check && !fold
}

// The verified definition: same executable body as above,
// plus the contract pinning an unavailable automatic
// action to exactly neither an offered check nor an
// offered fold — unavailable only when both options are
// absent, and never when either is offered.
#[cfg(dekki_verus)]
verus! {
    pub fn automatic_action_is_unavailable(check: bool, fold: bool) -> (result: bool)
        ensures
            result == (!check && !fold),
    {
        !check && !fold
    }
}

/// Whether both aggressor invariants hold together:
/// exactly when the river-aggressor check
/// ([`river_aggressor_consistent`]) and the
/// last-aggressor check ([`aggressor_consistent`]) both
/// pass, as computed for a restored Hold'em state. The
/// live-turn guard refuses the state when either
/// aggressor is inconsistent, so the pair is consistent
/// only with both checks passing, and never when either
/// one fails. The Hold'em module calls this for its
/// production live-turn guard, so the combined refusal
/// keys on the proved predicate directly rather than
/// negating each check at the call site. It complements
/// [`river_aggressor_consistent`] /
/// [`aggressor_consistent`], which pin each aggressor
/// invariant this predicate combines.
#[cfg(not(dekki_verus))]
pub fn aggressors_are_consistent(river_aggressor_ok: bool, aggressor_ok: bool) -> bool {
    river_aggressor_ok && aggressor_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning consistent aggressors to
// exactly both aggressor checks passing — consistent
// only when the river-aggressor and last-aggressor
// invariants both hold, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn aggressors_are_consistent(river_aggressor_ok: bool, aggressor_ok: bool) -> (result: bool)
        ensures
            result == (river_aggressor_ok && aggressor_ok),
    {
        river_aggressor_ok && aggressor_ok
    }
}

/// Whether legal options are blocked for a seat:
/// exactly when the hand is complete
/// ([`hand_is_complete`]) or the seat does not hold the
/// turn ([`seat_holds_turn`]), as computed for the
/// Hold'em module's legal-options listing. A complete
/// hand offers no seat legal options, and neither does
/// a seat without the turn (including a missing turn);
/// only an incomplete hand with the seat holding the
/// turn proceeds to list options. The Hold'em module
/// calls this for its production legal-options guard,
/// so the combined refusal keys on the proved predicate
/// directly rather than combining the phase and turn
/// checks at the call site. It complements
/// [`hand_is_complete`] / [`seat_holds_turn`], which pin
/// each guard this predicate combines.
#[cfg(not(dekki_verus))]
pub fn legal_options_are_blocked(hand_complete: bool, holds_turn: bool) -> bool {
    hand_complete || !holds_turn
}

// The verified definition: same executable body as above,
// plus the contract pinning blocked legal options to
// exactly a complete hand or a seat without the turn —
// blocked whenever either guard fails, and never for an
// incomplete hand whose seat holds the turn.
#[cfg(dekki_verus)]
verus! {
    pub fn legal_options_are_blocked(hand_complete: bool, holds_turn: bool) -> (result: bool)
        ensures
            result == (hand_complete || !holds_turn),
    {
        hand_complete || !holds_turn
    }
}

/// Whether the blind seats are ready to be picked:
/// exactly when enough players are eligible
/// ([`has_enough_players`]) and the button is listed
/// among the eligible seats
/// ([`seat_is_listed_eligible`]), as computed for the
/// Hold'em module's blind-seat selection. The blinds
/// need a pair to post them and a button holding
/// chips, so the selection proceeds only with both
/// checks passing, and never when either one fails.
/// The Hold'em module calls this for its production
/// blind-seats assertion, so the combined readiness
/// keys on the proved predicate directly rather than
/// conjoining the player-count and button-listing
/// checks at the call site. It complements
/// [`has_enough_players`] / [`seat_is_listed_eligible`],
/// which pin each check this predicate combines.
#[cfg(not(dekki_verus))]
pub fn blind_seats_are_ready(enough_players: bool, button_listed: bool) -> bool {
    enough_players && button_listed
}

// The verified definition: same executable body as above,
// plus the contract pinning ready blind seats to exactly
// both checks passing — ready only when enough players
// are eligible and the button is listed among them, and
// never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn blind_seats_are_ready(enough_players: bool, button_listed: bool) -> (result: bool)
        ensures
            result == (enough_players && button_listed),
    {
        enough_players && button_listed
    }
}

/// Whether the eligible seats are valid for blind-seat
/// selection: exactly when every eligible seat is seated
/// ([`is_seated`]) and none is duplicated
/// ([`seat_is_duplicate`]), as computed for the Hold'em
/// module's blind-seat selection. An eligible seat
/// outside the table or listed twice could be picked
/// for a blind it cannot post (or for both blinds), so
/// the selection proceeds only with both checks
/// passing, and never when either one fails. The
/// Hold'em module calls this for its production
/// blind-seats assertion, so the combined validity keys
/// on the proved predicate directly rather than
/// conjoining the seated and duplicate checks at the
/// call site. It complements [`is_seated`] /
/// [`seat_is_duplicate`], which pin each check this
/// predicate combines.
#[cfg(not(dekki_verus))]
pub fn eligible_seats_are_valid(all_seated: bool, has_duplicate: bool) -> bool {
    all_seated && !has_duplicate
}

// The verified definition: same executable body as above,
// plus the contract pinning valid eligible seats to
// exactly every eligible seat seated with none
// duplicated — valid only when both checks pass, and
// never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn eligible_seats_are_valid(all_seated: bool, has_duplicate: bool) -> (result: bool)
        ensures
            result == (all_seated && !has_duplicate),
    {
        all_seated && !has_duplicate
    }
}

/// Whether the blind seats are selectable: exactly
/// when the selection is ready
/// ([`blind_seats_are_ready`]: enough eligible players
/// with the button listed among them) and the eligible
/// seats are valid ([`eligible_seats_are_valid`]:
/// every eligible seat seated with none duplicated),
/// as computed for the Hold'em module's blind-seat
/// selection. Selecting blinds without enough listed
/// players, or from an eligible set holding an
/// unseated or duplicated seat, could pick a blind
/// seat that cannot post (or one seat for both
/// blinds), so the selection proceeds only with both
/// halves passing, and never when either one fails.
/// The Hold'em module calls this for its production
/// blind-seats assertion, so the combined guard keys
/// on the proved predicate directly rather than
/// conjoining the ready and valid halves at the call
/// site. It complements [`blind_seats_are_ready`] /
/// [`eligible_seats_are_valid`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn blind_seats_are_selectable(ready: bool, valid: bool) -> bool {
    ready && valid
}

// The verified definition: same executable body as above,
// plus the contract pinning selectable blind seats to
// exactly the ready and valid halves both passing —
// selectable only when both pass, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn blind_seats_are_selectable(ready: bool, valid: bool) -> (result: bool)
        ensures
            result == (ready && valid),
    {
        ready && valid
    }
}

/// Whether a betting turn is live: exactly when
/// betting is live ([`betting_is_live`]: no recorded
/// outcome with at least two contenders) and the turn
/// seat can act ([`seat_can_act`]: not folded and
/// holding chips), as computed for the Hold'em
/// module's live-turn guard. A decided hand admits no
/// action, and neither does a folded or all-in turn
/// seat, so the turn proceeds only with both halves
/// passing, and never when either one fails. The
/// Hold'em module calls this for its production
/// live-turn guard, so the combined refusal keys on
/// the proved predicate directly rather than negating
/// each half at the call site. It complements
/// [`betting_is_live`] / [`seat_can_act`], which pin
/// each half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn betting_turn_is_live(betting_live: bool, can_act: bool) -> bool {
    betting_live && can_act
}

// The verified definition: same executable body as above,
// plus the contract pinning a live betting turn to exactly
// both halves passing — live only when betting is live and
// the turn seat can act, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn betting_turn_is_live(betting_live: bool, can_act: bool) -> (result: bool)
        ensures
            result == (betting_live && can_act),
    {
        betting_live && can_act
    }
}

/// Whether a live turn is admissible: exactly when
/// the betting turn is live ([`betting_turn_is_live`]:
/// betting live and the turn seat can act) and the
/// button is seated ([`is_seated`] on the button, the
/// model's `button \in Seats`), as computed for the
/// Hold'em module's live-turn guard. A decided hand, a
/// folded or all-in turn seat, or an off-table button
/// each admit no action, so the turn proceeds only
/// with both halves passing, and never when either
/// one fails. The Hold'em module calls this for its
/// production live-turn guard, so the combined
/// refusal keys on the proved predicate directly
/// rather than negating each half at the call site.
/// It complements [`betting_turn_is_live`] /
/// [`is_seated`], which pin each half this predicate
/// combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_is_admissible(turn_live: bool, button_seated: bool) -> bool {
    turn_live && button_seated
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible live turn to
// exactly both halves passing — admissible only when the
// betting turn is live and the button is seated, and
// never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_is_admissible(turn_live: bool, button_seated: bool) -> (result: bool)
        ensures
            result == (turn_live && button_seated),
    {
        turn_live && button_seated
    }
}

/// Whether a live turn is consistent: exactly when
/// the turn is admissible ([`live_turn_is_admissible`]:
/// the betting turn live and the button seated) and
/// the blinds and raise size are consistent
/// ([`blind_raise_consistent`]: positive ordered
/// blinds, and the last full raise between the big
/// blind and `max(big_blind, current_bet)`), as
/// computed for the Hold'em module's live-turn guard.
/// A decided hand, a folded or all-in turn seat, an
/// off-table button, or pinned blinds / a raise size
/// no wager produced each admit no action, so the
/// turn proceeds only with both halves passing, and
/// never when either one fails. The Hold'em module
/// calls this for its production live-turn guard, so
/// the combined refusal keys on the proved predicate
/// directly rather than negating each half at the
/// call site. It complements
/// [`live_turn_is_admissible`] /
/// [`blind_raise_consistent`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_is_consistent(turn_admissible: bool, blind_raise_ok: bool) -> bool {
    turn_admissible && blind_raise_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a consistent live turn to
// exactly both halves passing — consistent only when the
// turn is admissible and the blinds and raise size are
// consistent, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_is_consistent(turn_admissible: bool, blind_raise_ok: bool) -> (result: bool)
        ensures
            result == (turn_admissible && blind_raise_ok),
    {
        turn_admissible && blind_raise_ok
    }
}

/// Whether a live turn's bet is consistent: exactly
/// when the turn is consistent
/// ([`live_turn_is_consistent`]: the turn admissible
/// and the blinds and raise size consistent) and the
/// current bet is consistent
/// ([`current_bet_consistent`]: the current bet is
/// the highest street bet on the street), as computed
/// for the Hold'em module's live-turn guard. A decided
/// hand, a folded or all-in turn seat, an off-table
/// button, pinned blinds / a raise size no wager
/// produced, or a current bet no street bet matches
/// each admit no action, so the turn proceeds only
/// with both halves passing, and never when either
/// one fails. The Hold'em module calls this for its
/// production live-turn guard, so the combined
/// refusal keys on the proved predicate directly
/// rather than negating each half at the call site.
/// It complements [`live_turn_is_consistent`] /
/// [`current_bet_consistent`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_bet_is_consistent(turn_consistent: bool, current_bet_ok: bool) -> bool {
    turn_consistent && current_bet_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a bet-consistent live turn to
// exactly both halves passing — bet-consistent only when
// the turn is consistent and the current bet is
// consistent, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_bet_is_consistent(turn_consistent: bool, current_bet_ok: bool) -> (result: bool)
        ensures
            result == (turn_consistent && current_bet_ok),
    {
        turn_consistent && current_bet_ok
    }
}

/// Whether a live turn's contributions are consistent:
/// exactly when the turn's bet is consistent
/// ([`live_turn_bet_is_consistent`]: the turn
/// consistent and the current bet consistent) and
/// every seat's contribution is consistent
/// ([`contribution_consistent`] per seat: the
/// contribution covers the street bet, and preflop
/// the two are equal), as computed for the Hold'em
/// module's live-turn guard. A decided hand, a folded
/// or all-in turn seat, an off-table button, pinned
/// blinds / a raise size no wager produced, a current
/// bet no street bet matches, or a contribution no
/// street bet accounts for each admit no action, so
/// the turn proceeds only with both halves passing,
/// and never when either one fails. The Hold'em
/// module calls this for its production live-turn
/// guard, so the combined refusal keys on the proved
/// predicate directly rather than negating each half
/// at the call site. It complements
/// [`live_turn_bet_is_consistent`] /
/// [`contribution_consistent`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_contributions_are_consistent(
    turn_bet_consistent: bool,
    contributions_ok: bool,
) -> bool {
    turn_bet_consistent && contributions_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a contribution-consistent live
// turn to exactly both halves passing —
// contribution-consistent only when the turn's bet is
// consistent and every seat's contribution is consistent,
// and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_contributions_are_consistent(
        turn_bet_consistent: bool,
        contributions_ok: bool,
    ) -> (result: bool)
        ensures
            result == (turn_bet_consistent && contributions_ok),
    {
        turn_bet_consistent && contributions_ok
    }
}

/// Whether a live turn's markers are consistent:
/// exactly when the turn's contributions are consistent
/// ([`live_turn_contributions_are_consistent`]: the
/// turn's bet consistent and every seat's contribution
/// consistent) and every seat's last-acted marker is
/// consistent ([`last_acted_marker_consistent`] per
/// seat: a present marker equals the seat's street bet,
/// and a missing marker only preflop or with nothing
/// wagered this street), as computed for the Hold'em
/// module's live-turn guard. A decided hand, a folded
/// or all-in turn seat, an off-table button, pinned
/// blinds / a raise size no wager produced, a current
/// bet no street bet matches, a contribution no street
/// bet accounts for, or a marker no street bet accounts
/// for each admit no action, so the turn proceeds only
/// with both halves passing, and never when either one
/// fails. The Hold'em module calls this for its
/// production live-turn guard, so the combined refusal
/// keys on the proved predicate directly rather than
/// negating each half at the call site. It complements
/// [`live_turn_contributions_are_consistent`] /
/// [`last_acted_marker_consistent`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_markers_are_consistent(
    turn_contributions_consistent: bool,
    markers_ok: bool,
) -> bool {
    turn_contributions_consistent && markers_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a marker-consistent live turn
// to exactly both halves passing — marker-consistent only
// when the turn's contributions are consistent and every
// seat's last-acted marker is consistent, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_markers_are_consistent(
        turn_contributions_consistent: bool,
        markers_ok: bool,
    ) -> (result: bool)
        ensures
            result == (turn_contributions_consistent && markers_ok),
    {
        turn_contributions_consistent && markers_ok
    }
}

/// Whether a live turn's unseated seats are consistent:
/// exactly when the turn's markers are consistent
/// ([`live_turn_markers_are_consistent`]: the turn's
/// contributions consistent and every seat's last-acted
/// marker consistent) and every seat past the seat count
/// is empty ([`unseated_seat_is_empty`] per seat: no
/// stack, street bet, or contribution), as computed for
/// the Hold'em module's live-turn guard. A decided hand,
/// a folded or all-in turn seat, an off-table button,
/// pinned blinds / a raise size no wager produced, a
/// current bet no street bet matches, a contribution or
/// marker no street bet accounts for, or chips parked
/// past the seat count each admit no action, so the turn
/// proceeds only with both halves passing, and never
/// when either one fails. The Hold'em module calls this
/// for its production live-turn guard, so the combined
/// refusal keys on the proved predicate directly rather
/// than negating each half at the call site. It
/// complements [`live_turn_markers_are_consistent`] /
/// [`unseated_seat_is_empty`], which pin each half this
/// predicate combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_unseated_are_consistent(turn_markers_consistent: bool, unseated_ok: bool) -> bool {
    turn_markers_consistent && unseated_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning an unseated-consistent live
// turn to exactly both halves passing —
// unseated-consistent only when the turn's markers are
// consistent and every seat past the seat count is empty,
// and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_unseated_are_consistent(
        turn_markers_consistent: bool,
        unseated_ok: bool,
    ) -> (result: bool)
        ensures
            result == (turn_markers_consistent && unseated_ok),
    {
        turn_markers_consistent && unseated_ok
    }
}

/// Whether a live turn's aggressors are consistent:
/// exactly when the turn's unseated seats are consistent
/// ([`live_turn_unseated_are_consistent`]: the turn's
/// markers consistent and every seat past the seat count
/// empty) and both aggressor invariants hold
/// ([`aggressors_are_consistent`]: the river aggressor
/// agreeing with the last aggressor on the river and
/// absent before it, and a named last aggressor seated,
/// non-folded, and matched at a positive bet), as
/// computed for the Hold'em module's live-turn guard. A
/// decided hand, a folded or all-in turn seat, an
/// off-table button, pinned blinds / a raise size no
/// wager produced, a current bet no street bet matches,
/// a contribution or marker no street bet accounts for,
/// chips parked past the seat count, or an aggressor no
/// wager produced each admit no action, so the turn
/// proceeds only with both halves passing, and never
/// when either one fails. The Hold'em module calls this
/// for its production live-turn guard, so the combined
/// refusal keys on the proved predicate directly rather
/// than negating each half at the call site. It
/// complements [`live_turn_unseated_are_consistent`] /
/// [`aggressors_are_consistent`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_aggressors_are_consistent(
    turn_unseated_consistent: bool,
    aggressors_ok: bool,
) -> bool {
    turn_unseated_consistent && aggressors_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning an aggressor-consistent live
// turn to exactly both halves passing —
// aggressor-consistent only when the turn's unseated
// seats are consistent and both aggressor invariants
// hold, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_aggressors_are_consistent(
        turn_unseated_consistent: bool,
        aggressors_ok: bool,
    ) -> (result: bool)
        ensures
            result == (turn_unseated_consistent && aggressors_ok),
    {
        turn_unseated_consistent && aggressors_ok
    }
}

/// Whether a live turn's chips are consistent:
/// exactly when the turn's aggressors are consistent
/// ([`live_turn_aggressors_are_consistent`]: the turn's
/// unseated seats consistent and both aggressor
/// invariants holding) and chip conservation holds
/// ([`chips_conserved`]: the checked sum of stacks and
/// contributions equals the issued total, and an
/// overflowing sum is never conserved), as computed
/// for the Hold'em module's live-turn guard. A decided
/// hand, a folded or all-in turn seat, an off-table
/// button, pinned blinds / a raise size no wager
/// produced, a current bet no street bet matches, a
/// contribution or marker no street bet accounts for,
/// chips parked past the seat count, an aggressor no
/// wager produced, or chips created, destroyed, or
/// summing past `u64` each admit no action, so the
/// turn proceeds only with both halves passing, and
/// never when either one fails. The Hold'em module
/// calls this for its production live-turn guard, so
/// the combined refusal keys on the proved predicate
/// directly rather than negating each half at the
/// call site. It complements
/// [`live_turn_aggressors_are_consistent`] /
/// [`chips_conserved`], which pin each half this
/// predicate combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_chips_are_consistent(
    turn_aggressors_consistent: bool,
    chips_conserved_ok: bool,
) -> bool {
    turn_aggressors_consistent && chips_conserved_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a chip-consistent live turn
// to exactly both halves passing — chip-consistent only
// when the turn's aggressors are consistent and chip
// conservation holds, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_chips_are_consistent(
        turn_aggressors_consistent: bool,
        chips_conserved_ok: bool,
    ) -> (result: bool)
        ensures
            result == (turn_aggressors_consistent && chips_conserved_ok),
    {
        turn_aggressors_consistent && chips_conserved_ok
    }
}

/// Whether a live turn's action is consistent:
/// exactly when the turn's chips are consistent
/// ([`live_turn_chips_are_consistent`]: the turn's
/// aggressors consistent and chip conservation
/// holding) and the turn seat needs action
/// ([`seat_needs_action`]: the model's `NeedsAction`
/// membership for a seat that can act), as computed
/// for the Hold'em module's live-turn guard. A decided
/// hand, a folded or all-in turn seat, an off-table
/// button, pinned blinds / a raise size no wager
/// produced, a current bet no street bet matches, a
/// contribution or marker no street bet accounts for,
/// chips parked past the seat count, an aggressor no
/// wager produced, chips created, destroyed, or
/// summing past `u64`, or a turn seat that needs no
/// action each admit no action, so the turn proceeds
/// only with both halves passing, and never when
/// either one fails. The Hold'em module calls this
/// for its production live-turn guard, so the
/// combined refusal keys on the proved predicate
/// directly rather than negating each half at the
/// call site. It complements
/// [`live_turn_chips_are_consistent`] /
/// [`seat_needs_action`], which pin each half this
/// predicate combines.
#[cfg(not(dekki_verus))]
pub fn live_turn_action_is_consistent(turn_chips_consistent: bool, needs_action_ok: bool) -> bool {
    turn_chips_consistent && needs_action_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning an action-consistent live
// turn to exactly both halves passing —
// action-consistent only when the turn's chips are
// consistent and the turn seat needs action, and never
// when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_turn_action_is_consistent(
        turn_chips_consistent: bool,
        needs_action_ok: bool,
    ) -> (result: bool)
        ensures
            result == (turn_chips_consistent && needs_action_ok),
    {
        turn_chips_consistent && needs_action_ok
    }
}

/// Whether a showdown reveal is consistent: exactly
/// when the seat is shown ([`seat_is_shown`]: listed
/// among the shown seats) and not mucked
/// ([`seat_is_mucked`]: absent from the mucked list),
/// as computed for the Hold'em module's showdown
/// reveal check in `card_visible`. A seat absent from
/// the shown list has no rule-authorized reveal, and
/// a mucked seat keeps its hole cards hidden even in
/// a restored or hand-built state that also lists it
/// among the shown seats, so the reveal proceeds only
/// with the shown half passing and the mucked half
/// failing, and never otherwise. Engine states keep
/// shown and mucked disjoint, so the mucked half
/// never fires there. The Hold'em module calls this
/// for its production reveal check, so the combined
/// refusal keys on the proved predicate directly
/// rather than negating the mucked half at the call
/// site. It complements [`seat_is_shown`] /
/// [`seat_is_mucked`], which pin each half this
/// predicate combines.
#[cfg(not(dekki_verus))]
pub fn showdown_reveal_is_consistent(shown_ok: bool, mucked_ok: bool) -> bool {
    shown_ok && !mucked_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a consistent showdown reveal
// to exactly the shown half passing and the mucked half
// failing — reveal-consistent only when the seat is shown
// and not mucked, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_reveal_is_consistent(
        shown_ok: bool,
        mucked_ok: bool,
    ) -> (result: bool)
        ensures
            result == (shown_ok && !mucked_ok),
    {
        shown_ok && !mucked_ok
    }
}

/// Whether a showdown contender reveal is
/// consistent: exactly when the seat is a contender
/// ([`seat_is_contender`]: not folded) and its
/// showdown reveal is consistent
/// ([`showdown_reveal_is_consistent`]: listed among
/// the shown seats and absent from the mucked list),
/// as computed for the Hold'em module's showdown
/// reveal check in `card_visible`. A folded seat
/// keeps its hole cards hidden even in a restored
/// or hand-built state that lists it among the
/// shown seats, and a contender absent from the
/// shown list or listed among the mucked seats has
/// no rule-authorized reveal, so the reveal
/// proceeds only with both halves passing, and
/// never otherwise. Engine states list only
/// non-folded contenders in `shown`, so the
/// contender half never fires there. The Hold'em
/// module calls this for its production reveal
/// check, so the combined refusal keys on the
/// proved predicate directly rather than joining
/// the halves at the call site. It complements
/// [`seat_is_contender`] /
/// [`showdown_reveal_is_consistent`], which pin
/// each half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn showdown_contender_reveal_is_consistent(contender_ok: bool, reveal_ok: bool) -> bool {
    contender_ok && reveal_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a consistent showdown
// contender reveal to exactly both halves passing —
// contender-reveal-consistent only when the seat is a
// contender and its showdown reveal is consistent, and
// never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_contender_reveal_is_consistent(
        contender_ok: bool,
        reveal_ok: bool,
    ) -> (result: bool)
        ensures
            result == (contender_ok && reveal_ok),
    {
        contender_ok && reveal_ok
    }
}

/// Whether a showdown complete-contender reveal is
/// consistent: exactly when the hand is complete
/// ([`hand_is_complete`]: the complete phase, never
/// a betting street) and the seat's showdown
/// contender reveal is consistent
/// ([`showdown_contender_reveal_is_consistent`]:
/// a non-folded contender listed among the shown
/// seats and absent from the mucked list), as
/// computed for the Hold'em module's showdown
/// reveal check in `card_visible`. A showdown
/// outcome stored on a betting state in a restored
/// or hand-built state exposes nothing, and a
/// complete hand still reveals only a contender
/// with a consistent reveal, so the reveal
/// proceeds only with both halves passing, and
/// never otherwise. Engine states set a showdown
/// outcome only on a complete hand, so the
/// complete half never fires there. The Hold'em
/// module calls this for its production reveal
/// check, so the combined refusal keys on the
/// proved predicate directly rather than joining
/// the halves at the call site. It complements
/// [`hand_is_complete`] /
/// [`showdown_contender_reveal_is_consistent`],
/// which pin each half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn showdown_complete_contender_reveal_is_consistent(
    complete_ok: bool,
    contender_reveal_ok: bool,
) -> bool {
    complete_ok && contender_reveal_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a consistent showdown
// complete-contender reveal to exactly both halves
// passing — complete-contender-reveal-consistent only
// when the hand is complete and the seat's showdown
// contender reveal is consistent, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_complete_contender_reveal_is_consistent(
        complete_ok: bool,
        contender_reveal_ok: bool,
    ) -> (result: bool)
        ensures
            result == (complete_ok && contender_reveal_ok),
    {
        complete_ok && contender_reveal_ok
    }
}

/// Whether the viewer is the owner of a hand zone:
/// exactly when the viewer's seat names the owner
/// (`viewer == Some(owner)`). A rail viewer (no seat,
/// `None`) owns no hand, and another seat's viewer
/// never matches, so outside the rule-authorized
/// showdown reveal a hand zone's hole cards are
/// visible only to their owner and folded or mucked
/// hands stay hidden from everyone else, as computed
/// for the Hold'em module's default hand-zone check
/// in `card_visible`. The Hold'em module calls this
/// for its production visibility check, so the
/// owner-only decision keys on the proved predicate
/// directly rather than an inline viewer comparison.
/// It complements the showdown reveal predicates
/// above, which govern the one case where a hand is
/// visible to viewers other than its owner.
#[cfg(not(dekki_verus))]
pub fn viewer_is_hand_owner(viewer: Option<u64>, owner: u64) -> bool {
    viewer == Some(owner)
}

// The verified definition: same executable body as above,
// plus the contract pinning hand ownership to exactly the
// viewer's seat naming the owner — a rail viewer and
// another seat never match.
#[cfg(dekki_verus)]
verus! {
    pub fn viewer_is_hand_owner(viewer: Option<u64>, owner: u64) -> (result: bool)
        ensures
            result == (viewer == Some(owner)),
    {
        viewer == Some(owner)
    }
}

/// Whether a non-hand zone is publicly visible:
/// exactly when the card sits on the board, in the
/// trick, or in the public zone
/// (`is_board || is_trick || is_public`). The stock,
/// burn, kitty, and discard zones — and a card in no
/// zone at all — pass none of the three flags and
/// stay hidden from every viewer, as computed for
/// the Hold'em module's default non-hand-zone check
/// in `card_visible`. The Hold'em module calls this
/// for its production visibility check, so the
/// public-zone decision keys on the proved
/// predicate directly rather than an inline zone
/// match. It complements [`viewer_is_hand_owner`]
/// above, which governs the hand zone this predicate
/// never sees.
#[cfg(not(dekki_verus))]
pub fn zone_is_publicly_visible(is_board: bool, is_trick: bool, is_public: bool) -> bool {
    is_board || is_trick || is_public
}

// The verified definition: same executable body as above,
// plus the contract pinning public visibility to exactly
// one of the board, trick, or public flags passing — a
// hidden zone and no zone never match.
#[cfg(dekki_verus)]
verus! {
    pub fn zone_is_publicly_visible(
        is_board: bool,
        is_trick: bool,
        is_public: bool,
    ) -> (result: bool)
        ensures
            result == (is_board || is_trick || is_public),
    {
        is_board || is_trick || is_public
    }
}

/// Whether a card is visible under the default
/// (non-reveal) rule: exactly when a hand-zone card's
/// viewer is its owner ([`viewer_is_hand_owner`]), or
/// a card in any other zone is publicly visible
/// ([`zone_is_publicly_visible`]: board, trick, or
/// public). A hand-zone card never becomes visible
/// through the public half — hole cards stay hidden
/// from the rail and other seats outside the
/// rule-authorized showdown reveal — and a non-hand
/// card never becomes visible through the owner
/// half, so the stock, burn, kitty, and discard
/// zones and a card in no zone stay hidden from
/// every viewer, as computed for the Hold'em
/// module's default visibility check in
/// `card_visible`. The Hold'em module calls this for
/// its production visibility check, so the
/// hand-vs-public dispatch keys on the proved
/// predicate directly rather than an inline match.
/// It complements [`viewer_is_hand_owner`] /
/// [`zone_is_publicly_visible`], which pin each half
/// this predicate selects between.
#[cfg(not(dekki_verus))]
pub fn default_card_is_visible(
    is_hand_zone: bool,
    viewer_is_owner: bool,
    zone_publicly_visible: bool,
) -> bool {
    if is_hand_zone {
        viewer_is_owner
    } else {
        zone_publicly_visible
    }
}

// The verified definition: same executable body as above,
// plus the contract pinning default visibility to exactly
// the owner half for a hand zone and exactly the public
// half for any other zone — neither half can make the
// other zone kind visible.
#[cfg(dekki_verus)]
verus! {
    pub fn default_card_is_visible(
        is_hand_zone: bool,
        viewer_is_owner: bool,
        zone_publicly_visible: bool,
    ) -> (result: bool)
        ensures
            result == ((is_hand_zone && viewer_is_owner)
                || (!is_hand_zone && zone_publicly_visible)),
    {
        if is_hand_zone {
            viewer_is_owner
        } else {
            zone_publicly_visible
        }
    }
}

/// Whether a card is visible overall: exactly when
/// the rule-authorized showdown reveal applies, or
/// the card is visible under the default rule
/// ([`default_card_is_visible`]: a hand-zone card to
/// its owner, a publicly visible zone to everyone).
/// Neither half is needed when the other holds — a
/// shown contender's hole cards are visible to every
/// viewer at a complete hand's showdown even though
/// the default rule would hide them from non-owners,
/// and an owner's hole cards and the board stay
/// visible with no reveal at all — and with neither
/// half a card stays hidden, so a folded or mucked
/// hand, another seat's hole cards, and the stock,
/// burn, kitty, and discard zones never become
/// visible, as computed for the Hold'em module's
/// overall visibility check in `card_visible`. The
/// Hold'em module calls this for its production
/// visibility check, so the reveal-vs-default
/// dispatch keys on the proved predicate directly
/// rather than an inline early return. It
/// complements
/// [`showdown_complete_contender_reveal_is_consistent`]
/// and [`default_card_is_visible`], which pin each
/// half this predicate joins.
#[cfg(not(dekki_verus))]
pub fn card_is_visible_by_reveal_or_default(
    showdown_reveal_authorized: bool,
    default_visible: bool,
) -> bool {
    showdown_reveal_authorized || default_visible
}

// The verified definition: same executable body as above,
// plus the contract pinning overall visibility to exactly
// the showdown-reveal half or the default half — with
// neither half a card stays hidden.
#[cfg(dekki_verus)]
verus! {
    pub fn card_is_visible_by_reveal_or_default(
        showdown_reveal_authorized: bool,
        default_visible: bool,
    ) -> (result: bool)
        ensures
            result == (showdown_reveal_authorized || default_visible),
    {
        showdown_reveal_authorized || default_visible
    }
}

/// Whether a showdown seated complete-contender
/// reveal is consistent: exactly when the hand
/// owner is seated ([`is_seated`]: a seat in
/// `1..=seat_count`) and the seat's showdown
/// complete-contender reveal is consistent
/// ([`showdown_complete_contender_reveal_is_consistent`]:
/// a complete hand, a non-folded contender listed
/// among the shown seats and absent from the
/// mucked list), as computed for the Hold'em
/// module's showdown reveal check in
/// `card_visible`. A restored or hand-built state
/// naming an unseated owner in `shown` exposes
/// nothing, and a seated owner still reveals only
/// with a consistent complete-contender reveal,
/// so the reveal proceeds only with both halves
/// passing, and never otherwise. Engine states
/// only ever name seated owners, so the seated
/// half never fires there. The Hold'em module
/// calls this for its production reveal check, so
/// the combined refusal keys on the proved
/// predicate directly rather than joining the
/// halves at the call site; the call site still
/// short-circuits on the seated half before
/// reading the folded array, so an unseated owner
/// never indexes past the table. It complements
/// [`is_seated`] /
/// [`showdown_complete_contender_reveal_is_consistent`],
/// which pin each half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn showdown_seated_complete_contender_reveal_is_consistent(
    seated_ok: bool,
    complete_contender_reveal_ok: bool,
) -> bool {
    seated_ok && complete_contender_reveal_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a consistent showdown
// seated complete-contender reveal to exactly both
// halves passing — seated-complete-contender-reveal-
// consistent only when the owner is seated and the
// complete-contender reveal is consistent, and never
// when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_seated_complete_contender_reveal_is_consistent(
        seated_ok: bool,
        complete_contender_reveal_ok: bool,
    ) -> (result: bool)
        ensures
            result == (seated_ok && complete_contender_reveal_ok),
    {
        seated_ok && complete_contender_reveal_ok
    }
}

/// Whether a button is dealable: exactly when the
/// button seat is seated ([`is_seated`]: a seat in
/// `1..=seat_count`) and eligible
/// ([`seat_is_eligible`]: it holds chips, so it is
/// dealt in and can hold the button), as computed
/// for the Hold'em module's dead-button refusal in
/// `deal_with_button`. An off-table button and a
/// seated but chipless button are both refused
/// rather than dealt around — the proper
/// dead-button advance is not guessed — so the
/// deal proceeds only with both halves passing,
/// and never otherwise. The Hold'em module calls
/// this for its production refusal check, so the
/// combined refusal keys on the proved predicate
/// directly rather than joining the halves at the
/// call site; the call site still short-circuits
/// on the seated half before reading the stacks,
/// so an off-table button never indexes past the
/// table. It complements [`is_seated`] /
/// [`seat_is_eligible`], which pin each half this
/// predicate combines.
#[cfg(not(dekki_verus))]
pub fn button_is_dealable(seated_ok: bool, eligible_ok: bool) -> bool {
    seated_ok && eligible_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a dealable button to exactly
// both halves passing — dealable only when the button is
// seated and eligible, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn button_is_dealable(seated_ok: bool, eligible_ok: bool) -> (result: bool)
        ensures
            result == (seated_ok && eligible_ok),
    {
        seated_ok && eligible_ok
    }
}

/// Whether a Hold'em config is valid: exactly when
/// the blinds are valid ([`blinds_are_valid`]:
/// `0 < small_blind <= big_blind`) and the starting
/// stack is valid ([`starting_stack_is_valid`]: at
/// least one chip per seat), as computed for the
/// Hold'em module's `Config::validate`. Invalid
/// blinds and a zero starting stack are both
/// refused before any hand is dealt, so the deal
/// proceeds only with both halves passing, and
/// never otherwise. The Hold'em module calls this
/// for its production validation check, so the
/// combined refusal keys on the proved predicate
/// directly rather than joining the halves at the
/// call site; the call site still reports
/// `InvalidBlinds` before `InvalidStartingStack`,
/// so a config failing both halves keeps the
/// existing error precedence. It complements
/// [`blinds_are_valid`] / [`starting_stack_is_valid`],
/// which pin each half this predicate combines.
#[cfg(not(dekki_verus))]
pub const fn config_is_valid(blinds_ok: bool, starting_stack_ok: bool) -> bool {
    blinds_ok && starting_stack_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a valid config to exactly
// both halves passing — valid only when the blinds are
// valid and the starting stack is valid, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn config_is_valid(blinds_ok: bool, starting_stack_ok: bool) -> (result: bool)
        ensures
            result == (blinds_ok && starting_stack_ok),
    {
        blinds_ok && starting_stack_ok
    }
}

/// Whether a Hold'em table shape is valid: exactly
/// when the seat count is valid
/// ([`seat_count_is_valid`]: `2..=10` seats) and
/// the stacks match the seats
/// ([`stacks_match_seats`]: one stack entry per
/// seat), as computed for the Hold'em module's
/// deal entry points (`deal_with_button` and
/// `deal_with_stacks`). A wrong seat count and a
/// mismatched stack list are both refused before
/// any per-seat state is indexed, so the deal
/// proceeds only with both halves passing, and
/// never otherwise. The Hold'em module calls this
/// for its production table-shape check at both
/// entries, so the combined refusal keys on the
/// proved predicate directly rather than joining
/// the halves at each call site; the call sites
/// still report `WrongSeatCount` before
/// `BadStacks`, so a table failing both halves
/// keeps the existing error precedence. It
/// complements [`seat_count_is_valid`] /
/// [`stacks_match_seats`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn table_shape_is_valid(seat_count_ok: bool, stacks_ok: bool) -> bool {
    seat_count_ok && stacks_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning a valid table shape to exactly
// both halves passing — valid only when the seat count is
// valid and the stacks match the seats, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn table_shape_is_valid(seat_count_ok: bool, stacks_ok: bool) -> (result: bool)
        ensures
            result == (seat_count_ok && stacks_ok),
    {
        seat_count_ok && stacks_ok
    }
}

/// Whether a Hold'em deal is admissible: exactly
/// when the table shape is valid
/// ([`table_shape_is_valid`]: a valid seat count
/// with one stack entry per seat) and enough
/// players hold chips ([`has_enough_players`]: at
/// least two eligible seats), as computed for the
/// Hold'em module's deal entry points
/// (`deal_with_button` and `deal_with_stacks`). A
/// malformed table and a table with too few
/// chip-holding seats are both refused before any
/// cards are dealt, so the deal proceeds only
/// with both halves passing, and never otherwise.
/// The Hold'em module calls this for its
/// production deal-admission check at both
/// entries, so the combined refusal keys on the
/// proved predicate directly rather than joining
/// the halves at each call site; the call sites
/// still report `WrongSeatCount` before
/// `BadStacks` before `TooFewPlayers`, so a table
/// failing several halves keeps the existing
/// error precedence. It complements
/// [`table_shape_is_valid`] / [`has_enough_players`],
/// which pin each half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn deal_is_admissible(table_shape_ok: bool, enough_players_ok: bool) -> bool {
    table_shape_ok && enough_players_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible deal to exactly
// both halves passing — admissible only when the table
// shape is valid and enough players hold chips, and never
// when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_is_admissible(table_shape_ok: bool, enough_players_ok: bool) -> (result: bool)
        ensures
            result == (table_shape_ok && enough_players_ok),
    {
        table_shape_ok && enough_players_ok
    }
}

/// Whether a Hold'em deal with an explicit button
/// is admissible: exactly when the deal itself is
/// admissible ([`deal_is_admissible`]: a valid
/// table shape with enough chip-holding players)
/// and the button is dealable
/// ([`button_is_dealable`]: seated and holding
/// chips), as computed for the Hold'em module's
/// `deal_with_button` entry. A malformed or
/// underpopulated table and an off-table or
/// chipless button are both refused before any
/// cards are dealt, so the deal proceeds only
/// with both halves passing, and never otherwise.
/// The Hold'em module calls this for its
/// production button-deal admission check, so
/// the combined refusal keys on the proved
/// predicate directly rather than joining the
/// halves at the call site; the call site still
/// reports `WrongSeatCount` before `BadStacks`
/// before `TooFewPlayers` before
/// `DeadButtonUnsupported`, so a deal failing
/// several halves keeps the existing error
/// precedence, and it still reads the button's
/// stack only through a bounds-checked lookup,
/// so an off-table button never indexes past
/// the stacks. It complements
/// [`deal_is_admissible`] / [`button_is_dealable`],
/// which pin each half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn button_deal_is_admissible(deal_ok: bool, button_ok: bool) -> bool {
    deal_ok && button_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible button deal to
// exactly both halves passing — admissible only when the
// deal is admissible and the button is dealable, and
// never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn button_deal_is_admissible(deal_ok: bool, button_ok: bool) -> (result: bool)
        ensures
            result == (deal_ok && button_ok),
    {
        deal_ok && button_ok
    }
}

/// Whether a configured Hold'em button deal is
/// admissible: exactly when the config is valid
/// ([`config_is_valid`]: valid blinds with a
/// nonzero starting stack) and the button deal
/// itself is admissible
/// ([`button_deal_is_admissible`]: an admissible
/// deal with a dealable button), as computed for
/// the Hold'em module's `deal_with_button` entry,
/// which every deal path (`deal`,
/// `deal_with_stacks`, `deal_with_dealer`) funnels
/// through. An invalid config and an inadmissible
/// button deal are both refused before any cards
/// are dealt, so the deal proceeds only with both
/// halves passing, and never otherwise. The
/// Hold'em module calls this for its production
/// configured-deal admission check, so the
/// combined refusal keys on the proved predicate
/// directly rather than joining the halves at the
/// call site; the call site still reports
/// `InvalidBlinds` before `InvalidStartingStack`
/// before `WrongSeatCount` before `BadStacks`
/// before `TooFewPlayers` before
/// `DeadButtonUnsupported`, so a deal failing
/// several halves keeps the existing error
/// precedence. It complements [`config_is_valid`]
/// / [`button_deal_is_admissible`], which pin each
/// half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn configured_button_deal_is_admissible(config_ok: bool, button_deal_ok: bool) -> bool {
    config_ok && button_deal_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible configured
// button deal to exactly both halves passing — admissible
// only when the config is valid and the button deal is
// admissible, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn configured_button_deal_is_admissible(config_ok: bool, button_deal_ok: bool) -> (result: bool)
        ensures
            result == (config_ok && button_deal_ok),
    {
        config_ok && button_deal_ok
    }
}

/// Whether a configured Hold'em deal with real
/// starting stacks is admissible: exactly when
/// the config is valid ([`config_is_valid`]:
/// valid blinds with a nonzero starting stack)
/// and the deal itself is admissible
/// ([`deal_is_admissible`]: a valid table shape
/// with enough chip-holding players), as
/// computed for the Hold'em module's
/// `deal_with_stacks` entry, which draws the
/// button among the chip-holding seats before
/// funneling into `deal_with_button`. An invalid
/// config and an inadmissible deal are both
/// refused before any button is drawn or cards
/// are dealt, so the deal proceeds only with
/// both halves passing, and never otherwise. The
/// Hold'em module calls this for its production
/// configured-deal admission check at that
/// entry, so the combined refusal keys on the
/// proved predicate directly rather than joining
/// the halves at the call site; the call site
/// still reports `InvalidBlinds` before
/// `InvalidStartingStack` before
/// `WrongSeatCount` before `BadStacks` before
/// `TooFewPlayers`, so a deal failing several
/// halves keeps the existing error precedence.
/// It complements [`config_is_valid`] /
/// [`deal_is_admissible`], which pin each half
/// this predicate combines, and
/// [`configured_button_deal_is_admissible`],
/// which joins the config to the later
/// button-deal gate.
#[cfg(not(dekki_verus))]
pub fn configured_deal_is_admissible(config_ok: bool, deal_ok: bool) -> bool {
    config_ok && deal_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible configured deal
// to exactly both halves passing — admissible only when
// the config is valid and the deal is admissible, and
// never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn configured_deal_is_admissible(config_ok: bool, deal_ok: bool) -> (result: bool)
        ensures
            result == (config_ok && deal_ok),
    {
        config_ok && deal_ok
    }
}

/// Whether a Hold'em action is admissible at the
/// `apply` entry: exactly when the hand is not
/// complete ([`hand_is_complete`]: a complete hand
/// admits no further action), the acting seat is
/// seated ([`is_seated`]: the model's seat
/// membership), and that seat holds the turn
/// ([`seat_holds_turn`]: the model's `p = turn`
/// guard shared by every betting action in
/// `spec/HoldemBetting.tla`), as computed for the
/// Hold'em module's `apply` entry before the
/// restored-live-turn check, which still needs a
/// seated seat to index per-seat state safely. A
/// complete hand, an unseated seat, and a seat
/// not holding the turn are all refused before
/// any action is applied, so the action proceeds
/// only with all three halves passing, and never
/// otherwise. The Hold'em module calls this for
/// its production action admission check at that
/// entry, so the combined refusal keys on the
/// proved predicate directly rather than joining
/// the halves at the call site; the call site
/// still reports `HandComplete` before
/// `NotSeated` before `NotYourTurn`, so an action
/// failing several halves keeps the existing
/// error precedence. It complements
/// [`hand_is_complete`] / [`is_seated`] /
/// [`seat_holds_turn`], which pin each half this
/// predicate combines.
#[cfg(not(dekki_verus))]
pub fn action_is_admissible(hand_complete: bool, seated: bool, holds_turn: bool) -> bool {
    !hand_complete && seated && holds_turn
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible action to exactly
// an incomplete hand with a seated turn holder — admissible
// only when the hand is not complete, the seat is seated,
// and the seat holds the turn, and never when any fails.
#[cfg(dekki_verus)]
verus! {
    pub fn action_is_admissible(hand_complete: bool, seated: bool, holds_turn: bool) -> (result: bool)
        ensures
            result == (!hand_complete && seated && holds_turn),
    {
        !hand_complete && seated && holds_turn
    }
}

/// Whether legal options may be listed for a seat at
/// the Hold'em module's `legal_options` entry:
/// exactly when the seat is seated ([`is_seated`]:
/// the model's seat membership), the hand is not
/// complete ([`hand_is_complete`]: a complete hand
/// offers no legal options), and that seat holds
/// the turn ([`seat_holds_turn`]: the model's
/// `p = turn` guard shared by every betting action
/// in `spec/HoldemBetting.tla`), as computed before
/// the restored-live-turn check, which still needs
/// a seated seat to index per-seat state safely.
/// An unseated seat, a complete hand, and a seat
/// not holding the turn are all offered no options,
/// so the listing proceeds only with all three
/// halves passing, and never otherwise. The
/// Hold'em module calls this for its production
/// legal-options admission check at that entry, so
/// the combined refusal keys on the proved
/// predicate directly rather than joining the
/// seated check with [`legal_options_are_blocked`]
/// at the call site. It complements
/// [`is_seated`] / [`hand_is_complete`] /
/// [`seat_holds_turn`], which pin each half this
/// predicate combines, [`legal_options_are_blocked`],
/// the phase-and-turn half of the same refusal, and
/// [`action_is_admissible`], the same three halves
/// at the `apply` entry.
#[cfg(not(dekki_verus))]
pub fn legal_options_are_admissible(seated: bool, hand_complete: bool, holds_turn: bool) -> bool {
    seated && !hand_complete && holds_turn
}

// The verified definition: same executable body as above,
// plus the contract pinning admissible legal options to
// exactly a seated turn holder in an incomplete hand —
// admissible only when the seat is seated, the hand is
// not complete, and the seat holds the turn, and never
// when any fails.
#[cfg(dekki_verus)]
verus! {
    pub fn legal_options_are_admissible(seated: bool, hand_complete: bool, holds_turn: bool) -> (result: bool)
        ensures
            result == (seated && !hand_complete && holds_turn),
    {
        seated && !hand_complete && holds_turn
    }
}

/// Whether a seat may bet or raise at the Hold'em
/// module's `State::may_raise` entry: exactly when
/// the seat is seated ([`is_seated`]: the model's
/// seat membership) and action has reopened for it
/// ([`may_raise_after`]: the model's `MayRaise` in
/// `spec/HoldemBetting.tla` — it has not yet
/// voluntarily acted on this street, or
/// `current_bet` has risen by at least
/// `last_full_raise` since it last acted), as
/// computed before the wager-offer checks that
/// consume it. An unseated seat and a seated seat
/// for whom action has not reopened both may not
/// raise, so the raise proceeds only with both
/// halves passing, and never otherwise. The
/// Hold'em module calls this for its production
/// may-raise check at that entry, so the combined
/// refusal keys on the proved predicate directly
/// rather than joining the seated check with the
/// reopening decision at the call site; the
/// reopening half is still computed only for a
/// seated seat, so an unseated seat never indexes
/// per-seat state. It complements [`is_seated`] /
/// [`may_raise_after`], which pin each half this
/// predicate combines, and [`wager_may_be_offered`],
/// which joins this decision with another
/// contender holding chips before a wager is
/// offered.
#[cfg(not(dekki_verus))]
pub fn may_raise_is_admissible(seated: bool, reopened: bool) -> bool {
    seated && reopened
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible raise to exactly
// a seated seat for whom action has reopened — admissible
// only when the seat is seated and action has reopened,
// and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn may_raise_is_admissible(seated: bool, reopened: bool) -> (result: bool)
        ensures
            result == (seated && reopened),
    {
        seated && reopened
    }
}

/// Whether an all-in proceeds as a call at the
/// Hold'em module's `Action::AllIn` branch:
/// exactly when the all-in target does not exceed
/// the current bet ([`all_in_is_call`]: the
/// model's `Call(p)` case at `target = maxTarget`
/// in `spec/HoldemBetting.tla`) and the seat
/// still owes chips ([`seat_owes_chips`]: the
/// model's `streetBet[p] < currentBet` guard in
/// `Call(p)`), as computed before the call moves
/// the remaining stack to the pot. An all-in
/// above the current bet is a wager, and an
/// all-in at or below it from a seat owing
/// nothing is refused, so the call proceeds only
/// with both halves passing, and never
/// otherwise. The Hold'em module calls this for
/// its production all-in-call admission check at
/// that branch, so the combined decision keys on
/// the proved predicate directly rather than
/// nesting the owes-chips refusal inside the
/// call/wager split at the call site; the
/// call-shaped-but-owing-nothing case still
/// refuses with the same error, and the wager
/// case is unchanged. It complements
/// [`all_in_is_call`] / [`seat_owes_chips`],
/// which pin each half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn all_in_call_is_admissible(all_in_is_call: bool, owes_chips: bool) -> bool {
    all_in_is_call && owes_chips
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible all-in call to
// exactly a call-shaped all-in from a seat owing chips —
// admissible only when the all-in is a call and the seat
// owes chips, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_call_is_admissible(all_in_is_call: bool, owes_chips: bool) -> (result: bool)
        ensures
            result == (all_in_is_call && owes_chips),
    {
        all_in_is_call && owes_chips
    }
}

/// Whether legal options are listed for a seat at
/// the Hold'em module's `legal_options` gate:
/// exactly when the listing itself is admissible
/// ([`legal_options_are_admissible`]: a seated
/// turn holder in an incomplete hand, the
/// phase/seat/turn halves of the model's betting
/// guards in `spec/HoldemBetting.tla`) and the
/// turn is live (the module's `is_live_turn`: the
/// seat needs to act, at least two contenders
/// remain, and the restored-state invariants the
/// engine maintains all hold), as computed before
/// any option is offered. A seat failing either
/// half is offered no options, so the listing
/// proceeds only with both halves passing, and
/// never otherwise. The Hold'em module calls
/// this for its production legal-options listing
/// check at that gate, so the combined decision
/// keys on the proved predicate directly rather
/// than sequencing the two refusals at the call
/// site; the live-turn half still short-circuits
/// on the admissible half, so it runs only for a
/// seated turn holder in an incomplete hand, and
/// either failing still offers the same empty
/// options. It complements
/// [`legal_options_are_admissible`], which pins
/// the listing half this predicate combines with
/// the live-turn check.
#[cfg(not(dekki_verus))]
pub fn live_legal_options_are_admissible(options_admissible: bool, live_turn: bool) -> bool {
    options_admissible && live_turn
}

// The verified definition: same executable body as above,
// plus the contract pinning admissible live legal options
// to exactly an admissible listing for a live turn —
// admissible only when the listing is admissible and the
// turn is live, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_legal_options_are_admissible(options_admissible: bool, live_turn: bool)
        -> (result: bool)
        ensures
            result == (options_admissible && live_turn),
    {
        options_admissible && live_turn
    }
}

/// Whether an action is admitted for a seat at
/// the Hold'em module's `apply` gate: exactly
/// when the action itself is admissible
/// ([`action_is_admissible`]: an incomplete hand,
/// a seated seat, and that seat holding the
/// turn, the phase/seat/turn halves of the
/// model's betting guards in
/// `spec/HoldemBetting.tla`) and the turn is
/// live (the module's `is_live_turn`: the seat
/// needs to act, at least two contenders remain,
/// and the restored-state invariants the engine
/// maintains all hold), as computed before the
/// action is applied. A seat failing either
/// half is refused, so the action proceeds only
/// with both halves passing, and never
/// otherwise. The Hold'em module calls this for
/// its production action check at that gate, so
/// the combined decision keys on the proved
/// predicate directly rather than sequencing
/// the two refusals at the call site; the
/// live-turn half still short-circuits on the
/// admissible half, so it runs only for a
/// seated turn holder in an incomplete hand,
/// and the errors still report hand-complete
/// before not-seated before not-your-turn
/// before the illegal-action refusal for a turn
/// that is not live. It complements
/// [`action_is_admissible`], which pins the
/// action half this predicate combines with the
/// live-turn check, and mirrors
/// [`live_legal_options_are_admissible`] at the
/// `legal_options` gate.
#[cfg(not(dekki_verus))]
pub fn live_action_is_admissible(action_admissible: bool, live_turn: bool) -> bool {
    action_admissible && live_turn
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible live action to
// exactly an admissible action on a live turn —
// admissible only when the action is admissible and the
// turn is live, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn live_action_is_admissible(action_admissible: bool, live_turn: bool)
        -> (result: bool)
        ensures
            result == (action_admissible && live_turn),
    {
        action_admissible && live_turn
    }
}

/// Whether a bet or raise is admitted at the
/// Hold'em module's `check_wager` gate: exactly
/// when a wager may be offered to the seat
/// ([`wager_may_be_offered`]: action has
/// reopened for it and another contender still
/// holds chips, the `MayRaise` and other-`CanAct`
/// guards of the model's `WagerTo(p, target)` in
/// `spec/HoldemBetting.tla`) and the target is
/// legal ([`wager_target_is_legal`]: above the
/// current bet and the street bet, at most the
/// all-in total, and full or all-in, the target
/// guards of `WagerTo(p, target)`), as computed
/// before the wager moves any chips. A wager
/// that may not be offered and a wager to an
/// illegal target are both refused, so the wager
/// proceeds only with both halves passing, and
/// never otherwise. The Hold'em module calls
/// this for its production wager check at that
/// gate, so the combined decision keys on the
/// proved predicate directly rather than
/// sequencing the two refusals at the call site;
/// the target half still short-circuits on the
/// offered half, so the all-in ceiling is only
/// computed for a wager that may be offered, and
/// the errors still report the not-offered
/// refusal before the ceiling's overflow refusal
/// before the illegal-target refusal, so a wager
/// failing several halves keeps the existing
/// error precedence. It complements
/// [`wager_may_be_offered`] /
/// [`wager_target_is_legal`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn wager_is_admissible(may_be_offered: bool, target_legal: bool) -> bool {
    may_be_offered && target_legal
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible wager to exactly
// a wager that may be offered to a legal target —
// admissible only when the wager may be offered and the
// target is legal, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_is_admissible(may_be_offered: bool, target_legal: bool)
        -> (result: bool)
        ensures
            result == (may_be_offered && target_legal),
    {
        may_be_offered && target_legal
    }
}

/// Whether an all-in is admitted at the
/// Hold'em module's `apply` AllIn dispatch:
/// exactly when it proceeds as a call
/// ([`all_in_call_is_admissible`]: call-shaped
/// and the seat owes chips, the model's
/// `Call(p)` case at `target = maxTarget` in
/// `spec/HoldemBetting.tla`) or it is
/// wager-shaped (not [`all_in_is_call`]: the
/// target exceeds the current bet, the model's
/// `WagerTo(p, maxTarget)` case, still subject
/// to the wager check downstream), as computed
/// before the all-in moves any chips. The one
/// refused shape is a call-shaped all-in that
/// is not call-admissible — a seat owing
/// nothing — so the all-in proceeds only in
/// the call or wager shape, and never
/// otherwise. The Hold'em module calls this
/// for its production all-in dispatch at that
/// gate, so the combined decision keys on the
/// proved predicate directly rather than
/// sequencing the call branch and the refusal
/// at the call site; the all-in target is
/// still computed first, so the errors still
/// report the target's overflow refusal before
/// the illegal-action refusal, keeping the
/// existing error precedence. It complements
/// [`all_in_call_is_admissible`] /
/// [`all_in_is_call`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn all_in_is_admissible(call_admissible: bool, is_call: bool) -> bool {
    call_admissible || !is_call
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible all-in to exactly
// a call-admissible all-in or a wager-shaped one —
// admissible only in those shapes, and never for a
// call-shaped all-in that is not call-admissible.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_is_admissible(call_admissible: bool, is_call: bool)
        -> (result: bool)
        ensures
            result == (call_admissible || !is_call),
    {
        call_admissible || !is_call
    }
}

/// Whether a contribution-level segment merges
/// into the open pot run in the Hold'em
/// module's `decompose`: exactly when a run is
/// open ([`has_run_contributor`]: an earlier
/// segment started one) and every seat's
/// contributor membership is unchanged from
/// the previous level
/// ([`same_contributor_membership`] over all
/// seats, the per-seat half of the model's
/// `Contributors(h) = Contributors(l)` in
/// `spec/HoldemPots.tla`, whose `Ends` / `Width`
/// operators merge consecutive levels with the
/// same contributor set into one pot), as
/// computed before the segment extends the
/// run's amount. The first segment never merges
/// (there is no run to merge into) and a
/// segment whose contributor set changed never
/// merges (the open run flushes into a layer
/// and the segment starts a new run), so the
/// segment merges only into an open run with
/// the same contributor set, and never
/// otherwise. The Hold'em module calls this
/// for its production run-merging decision at
/// that gate, so the combined decision keys on
/// the proved predicate directly rather than
/// sequencing the open-run check and the
/// membership scan at the call site; the
/// membership half still short-circuits on the
/// open-run half, so the scan runs only for an
/// open run, keeping the existing behavior. It
/// complements [`has_run_contributor`] /
/// [`same_contributor_membership`], which pin
/// each half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn segment_merges_into_run(run_open: bool, same_contributor_set: bool) -> bool {
    run_open && same_contributor_set
}

// The verified definition: same executable body as above,
// plus the contract pinning a merging segment to exactly
// an open run with the same contributor set — merging
// only when both halves hold, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn segment_merges_into_run(run_open: bool, same_contributor_set: bool)
        -> (result: bool)
        ensures
            result == (run_open && same_contributor_set),
    {
        run_open && same_contributor_set
    }
}

/// Whether a showdown contender is admissible
/// for ranking in the Hold'em module's
/// `evaluate_showdown`: exactly when the seat
/// is seated ([`is_seated`]: in the model's
/// `Seats`, `spec/HoldemPots.tla`) and it is
/// not a duplicate of an already-ranked
/// contender ([`seat_is_duplicate`]), as
/// computed before the contender's hand is
/// evaluated. An unseated seat and a repeat
/// contender are both dropped, so a contender
/// is ranked only when seated and not a
/// duplicate, and never otherwise. The
/// Hold'em module calls this for its
/// production degenerate-contender decision
/// at that gate, so the combined decision
/// keys on the proved predicate directly
/// rather than sequencing the two drops at
/// the call site; the duplicate half still
/// short-circuits on the seated half, so its
/// scan runs only for a seated contender,
/// and the hole-card half is unchanged. It
/// complements [`is_seated`] /
/// [`seat_is_duplicate`], which pin each half
/// this predicate combines.
#[cfg(not(dekki_verus))]
pub fn contender_is_admissible(seated: bool, is_duplicate: bool) -> bool {
    seated && !is_duplicate
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible contender to
// exactly a seated, non-duplicate one — admissible only
// when both halves hold, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn contender_is_admissible(seated: bool, is_duplicate: bool)
        -> (result: bool)
        ensures
            result == (seated && !is_duplicate),
    {
        seated && !is_duplicate
    }
}

/// Whether a showdown contender is rankable
/// in the Hold'em module's
/// `evaluate_showdown`: exactly when it is
/// admissible ([`contender_is_admissible`]:
/// seated and not a duplicate of an
/// already-ranked contender) and it has
/// hole cards recorded
/// ([`seat_has_hole_cards`]), as computed
/// before the contender's hand is
/// evaluated. An inadmissible contender and
/// a contender with no hole-card entry are
/// both dropped, so a contender is ranked
/// only when admissible with hole cards,
/// and never otherwise. The Hold'em module
/// calls this for its production
/// degenerate-contender decision at that
/// gate, so the combined decision keys on
/// the proved predicate directly rather
/// than sequencing the admissibility and
/// hole-card drops at the call site; the
/// hole-card half still short-circuits on
/// the admissible half, so its scan runs
/// only for an admissible contender, and
/// the duplicate scan still short-circuits
/// on the seated half inside the admissible
/// computation. It complements
/// [`contender_is_admissible`] /
/// [`seat_has_hole_cards`], which pin each
/// half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn contender_is_rankable(admissible: bool, has_hole_cards: bool) -> bool {
    admissible && has_hole_cards
}

// The verified definition: same executable body as above,
// plus the contract pinning a rankable contender to
// exactly an admissible one with hole cards — rankable
// only when both halves hold, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn contender_is_rankable(admissible: bool, has_hole_cards: bool)
        -> (result: bool)
        ensures
            result == (admissible && has_hole_cards),
    {
        admissible && has_hole_cards
    }
}

/// Whether a pot-decomposition entry is
/// admissible in the Hold'em module's
/// `decompose`: exactly when its seat is
/// seated ([`is_seated`]) and it is not a
/// duplicate of an already-recorded entry
/// ([`seat_is_duplicate`]), as computed
/// before the entry is recorded. An
/// unseated seat and a repeat entry are
/// both refused, so an entry is recorded
/// only when seated and non-duplicate,
/// and never otherwise — for each of the
/// contribution, folded, and rank inputs.
/// The Hold'em module calls this for its
/// production input-validation decision
/// at those gates, so the combined
/// decision keys on the proved predicate
/// directly rather than sequencing the
/// seated and duplicate refusals at each
/// call site; the duplicate half still
/// short-circuits on the seated half, so
/// its scan runs only for a seated seat,
/// and the call site still chooses the
/// refusal from the seated half, so an
/// unseated seat and a seated repeat keep
/// their distinct errors. It complements
/// [`is_seated`] / [`seat_is_duplicate`],
/// which pin each half this predicate
/// combines.
#[cfg(not(dekki_verus))]
pub fn decompose_entry_is_admissible(seated: bool, is_duplicate: bool) -> bool {
    seated && !is_duplicate
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible decomposition
// entry to exactly a seated, non-duplicate one —
// admissible only when both halves hold, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn decompose_entry_is_admissible(seated: bool, is_duplicate: bool)
        -> (result: bool)
        ensures
            result == (seated && !is_duplicate),
    {
        seated && !is_duplicate
    }
}

/// Whether a refund pot is admissible for
/// payment in the Hold'em module's `credits`:
/// exactly when its payee seat is valid
/// ([`seat_number_is_valid`]: seats are
/// 1-based, the model's `ActiveSeats ==
/// 1..nSeats`) and it names no winners
/// ([`has_winner`]), as computed before the
/// refund is credited. A refund to `Seat(0)`
/// would pay nobody, and a refund pot naming
/// winners too would silently ignore one
/// side, so a refund is paid only when the
/// payee is valid with no winners named, and
/// never otherwise. The Hold'em module calls
/// this for its production refund-validation
/// decision at that gate, so the combined
/// decision keys on the proved predicate
/// directly rather than sequencing the
/// payee and winners refusals at the call
/// site; the call site still chooses the
/// refusal from the payee half, so an
/// invalid payee and a valid payee with
/// winners named keep their distinct
/// errors. It complements
/// [`seat_number_is_valid`] / [`has_winner`],
/// which pin each half this predicate
/// combines.
#[cfg(not(dekki_verus))]
pub fn refund_pot_is_admissible(payee_valid: bool, has_winners: bool) -> bool {
    payee_valid && !has_winners
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible refund pot to
// exactly a valid payee with no winners named —
// admissible only when both halves hold, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn refund_pot_is_admissible(payee_valid: bool, has_winners: bool)
        -> (result: bool)
        ensures
            result == (payee_valid && !has_winners),
    {
        payee_valid && !has_winners
    }
}

/// Whether a named pot winner is admissible
/// for payment in the Hold'em module's
/// `credits`: exactly when its seat is valid
/// ([`seat_number_is_valid`]: seats are
/// 1-based, the model's `ActiveSeats ==
/// 1..nSeats`), it is not a duplicate of an
/// earlier winner in the same pot
/// ([`seat_is_duplicate`]), and it is
/// eligible for the pot
/// ([`winner_is_eligible`]: in the pot's
/// eligible set, the model's `Eligibility`
/// invariant), as computed before the pot
/// is split. A winner of `Seat(0)` would
/// drop its share, a repeat would be paid a
/// double share, and an ineligible winner
/// cannot win the layer, so a winner is
/// paid only when all three halves hold,
/// and never otherwise. The Hold'em module
/// calls this for its production
/// winner-validation decision at that gate,
/// so the combined decision keys on the
/// proved predicate directly rather than
/// sequencing the seat, duplicate, and
/// eligibility refusals at the call site;
/// the duplicate and eligibility scans
/// still short-circuit on the earlier
/// halves, and the call site still chooses
/// the refusal from those halves, so an
/// invalid seat, a repeat, and an
/// ineligible winner keep their distinct
/// errors in that precedence. It
/// complements [`seat_number_is_valid`] /
/// [`seat_is_duplicate`] /
/// [`winner_is_eligible`], which pin each
/// half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn winner_is_admissible(seat_valid: bool, is_duplicate: bool, is_eligible: bool) -> bool {
    seat_valid && !is_duplicate && is_eligible
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible pot winner to
// exactly a valid, non-duplicate, eligible one —
// admissible only when all three halves hold, and never
// when any fails.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_is_admissible(seat_valid: bool, is_duplicate: bool, is_eligible: bool)
        -> (result: bool)
        ensures
            result == (seat_valid && !is_duplicate && is_eligible),
    {
        seat_valid && !is_duplicate && is_eligible
    }
}

/// Whether a non-refund pot is refused in the
/// Hold'em module's `credits` for naming no
/// winner: exactly when it names no winner
/// ([`has_winner`]) and it holds chips
/// ([`pot_holds_chips`]: a positive amount
/// must be paid out, never dropped), as
/// computed before the pot is split. A
/// chip-holding winnerless pot has nobody to
/// split among, so paying it would drop its
/// chips and it is refused; a zero winnerless
/// pot drops nothing and is skipped, and a
/// pot naming winners proceeds to winner
/// validation. The Hold'em module calls this
/// for its production winnerless-pot decision
/// at that gate, so the combined decision
/// keys on the proved predicate directly
/// rather than sequencing the winner and
/// holds-chips checks at the call site; the
/// holds-chips half still short-circuits on
/// the winner half, so it is computed only
/// for a winnerless pot. It complements
/// [`has_winner`] / [`pot_holds_chips`],
/// which pin each half this predicate
/// combines.
#[cfg(not(dekki_verus))]
pub fn winnerless_pot_is_refused(has_winners: bool, holds_chips: bool) -> bool {
    !has_winners && holds_chips
}

// The verified definition: same executable body as above,
// plus the contract pinning a refused winnerless pot to
// exactly one naming no winner while holding chips —
// refused only when both halves hold, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn winnerless_pot_is_refused(has_winners: bool, holds_chips: bool)
        -> (result: bool)
        ensures
            result == (!has_winners && holds_chips),
    {
        !has_winners && holds_chips
    }
}

/// Whether a decomposed pot layer is refunded
/// in the Hold'em module's `finish_layer`
/// instead of going to winner selection:
/// exactly when it has a single contributor
/// ([`is_refund_layer`]: a lone contributor's
/// chips were never called, the model's
/// `Refund`) or no eligible contender can win
/// it ([`has_eligible_contender`] failing:
/// with nobody eligible there is no winner to
/// select, so the layer refunds to its first
/// contributor instead of dropping its
/// chips), as computed before winners are
/// selected. A multi-contributor layer with
/// at least one eligible contender proceeds
/// to winner selection. The Hold'em module
/// calls this for its production layer-refund
/// decision at that gate, so the combined
/// decision keys on the proved predicate
/// directly rather than sequencing the
/// single-contributor and eligible-contender
/// checks at the call site; the eligible half
/// still short-circuits on the
/// single-contributor half, so it is computed
/// only for a multi-contributor layer, and
/// both refund shapes keep the identical pot
/// (amount, eligible set, no winners, refund
/// to the first contributor). It complements
/// [`is_refund_layer`] /
/// [`has_eligible_contender`], which pin each
/// half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn layer_is_refunded(single_contributor: bool, has_eligible: bool) -> bool {
    single_contributor || !has_eligible
}

// The verified definition: same executable body as above,
// plus the contract pinning a refunded layer to exactly
// one with a single contributor or no eligible contender
// — refunded when either half holds, and never when
// neither does.
#[cfg(dekki_verus)]
verus! {
    pub fn layer_is_refunded(single_contributor: bool, has_eligible: bool)
        -> (result: bool)
        ensures
            result == (single_contributor || !has_eligible),
    {
        single_contributor || !has_eligible
    }
}

/// Whether the virtual uncalled-excess return
/// in the Hold'em module's `current_pots` is
/// admissible: exactly when an uncalled excess
/// is present and its owner is a contributor
/// ([`seat_is_contributor`]: only a seat with
/// a contribution entry has a contribution to
/// return the excess from), as computed before
/// the contribution entry is debited. With no
/// excess there is nothing to return, and an
/// excess owner with no entry is skipped
/// exactly as the inline lookup miss skipped
/// it. The Hold'em module calls this for its
/// production excess-return decision at that
/// gate, so the combined decision keys on the
/// proved predicate directly rather than
/// sequencing the excess-presence and
/// contributor checks at the call site; the
/// contributor half still short-circuits on
/// the excess half, so its scan is computed
/// only when an excess exists, and the entry
/// lookup below still locates the entry to
/// debit. It complements
/// [`seat_is_contributor`], which pins the
/// contributor half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn excess_return_is_admissible(has_excess: bool, is_contributor: bool) -> bool {
    has_excess && is_contributor
}

// The verified definition: same executable body as above,
// plus the contract pinning an admissible excess return
// to exactly one with an excess present whose owner is a
// contributor — admissible only when both halves hold,
// and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_return_is_admissible(has_excess: bool, is_contributor: bool)
        -> (result: bool)
        ensures
            result == (has_excess && is_contributor),
    {
        has_excess && is_contributor
    }
}

/// Whether the river aggressor shows first in
/// the Hold'em module's `evaluate_showdown`:
/// exactly when a river aggressor is present
/// and it is listed among the ranked
/// contenders ([`seat_is_listed_contender`]:
/// only a listed contender is asked to
/// reveal), as computed before the show
/// order is built. With no aggressor there
/// is nobody to show first, and an aggressor
/// absent from the ranked contenders falls
/// back to the clockwise search from the
/// button exactly as the inline match guard
/// fell back. The Hold'em module calls this
/// for its production first-shower decision
/// at that gate, so the combined decision
/// keys on the proved predicate directly
/// rather than sequencing the
/// aggressor-presence and listed-contender
/// checks at the call site; the listed half
/// still short-circuits on the aggressor
/// half, so its scan is computed only when
/// an aggressor exists, and the clockwise
/// search below still locates the fallback
/// first shower. It complements
/// [`seat_is_listed_contender`], which pins
/// the listed half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn river_aggressor_shows_first(has_river_aggressor: bool, is_listed_contender: bool) -> bool {
    has_river_aggressor && is_listed_contender
}

// The verified definition: same executable body as above,
// plus the contract pinning a river aggressor showing
// first to exactly one that is present and listed among
// the ranked contenders — first only when both halves
// hold, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn river_aggressor_shows_first(has_river_aggressor: bool, is_listed_contender: bool)
        -> (result: bool)
        ensures
            result == (has_river_aggressor && is_listed_contender),
    {
        has_river_aggressor && is_listed_contender
    }
}

/// Whether the open run in the Hold'em
/// module's `decompose` is flushed into a
/// layer before a new segment starts a run:
/// exactly when the segment does not merge
/// into the current run
/// ([`segment_merges_into_run`]: a changed
/// contributor set ends the run) and the
/// run is open ([`has_run_contributor`]:
/// before the first level there is no run
/// to flush), as computed before the
/// segment extends the new run. A merging
/// segment keeps extending the open run,
/// and a non-merging segment with no open
/// run simply starts the first run, exactly
/// as the nested inline checks behaved. The
/// Hold'em module calls this for its
/// production flush decision at that gate,
/// so the combined decision keys on the
/// proved predicate directly rather than
/// sequencing the merge and open-run checks
/// at the call site; every non-merging
/// segment still starts a new run below,
/// flushed or not. It complements
/// [`segment_merges_into_run`] and
/// [`has_run_contributor`], which pin the
/// two halves this predicate combines.
#[cfg(not(dekki_verus))]
pub fn open_run_is_flushed(segment_merges: bool, run_open: bool) -> bool {
    !segment_merges && run_open
}

// The verified definition: same executable body as above,
// plus the contract pinning an open run flushing to
// exactly a non-merging segment over an open run —
// flushed only when both halves hold, and never when
// the segment merges or no run is open.
#[cfg(dekki_verus)]
verus! {
    pub fn open_run_is_flushed(segment_merges: bool, run_open: bool)
        -> (result: bool)
        ensures
            result == (!segment_merges && run_open),
    {
        !segment_merges && run_open
    }
}

/// Whether a non-refund pot is skipped in the
/// Hold'em module's `credits` for naming no
/// winner while holding no chips: exactly
/// when it names no winner ([`has_winner`])
/// and it holds no chips
/// ([`pot_holds_chips`] failing: a zero pot
/// drops nothing when skipped), as computed
/// before the pot is split. A chip-holding
/// winnerless pot is refused instead
/// ([`winnerless_pot_is_refused`]), and a pot
/// naming winners proceeds to winner
/// validation. The Hold'em module calls this
/// for its production winnerless-pot skip
/// decision at that gate, so the combined
/// decision keys on the proved predicate
/// directly rather than sequencing the
/// winner and holds-chips checks at the call
/// site; the holds-chips half still
/// short-circuits on the winner half, so it
/// is computed only for a winnerless pot,
/// and the same gated half feeds the refusal
/// gate above it, so a pot naming winners
/// can never be skipped on the gated value.
/// It complements [`has_winner`] /
/// [`pot_holds_chips`], which pin each half
/// this predicate combines, and
/// [`winnerless_pot_is_refused`], the refusal
/// sibling over the same two halves.
#[cfg(not(dekki_verus))]
pub fn winnerless_pot_is_skipped(has_winners: bool, holds_chips: bool) -> bool {
    !has_winners && !holds_chips
}

// The verified definition: same executable body as above,
// plus the contract pinning a skipped winnerless pot to
// exactly one naming no winner while holding no chips —
// skipped only when both halves hold, and never when
// either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn winnerless_pot_is_skipped(has_winners: bool, holds_chips: bool)
        -> (result: bool)
        ensures
            result == (!has_winners && !holds_chips),
    {
        !has_winners && !holds_chips
    }
}

/// Whether an all-in proceeds as a call in the
/// Hold'em module's all-in branch: exactly when
/// the all-in is admissible
/// ([`all_in_is_admissible`]: a call-admissible
/// call or a wager-shaped all-in, the model's
/// `Call(p)` / `WagerTo(p, maxTarget)` split in
/// `spec/HoldemBetting.tla`) and it is
/// call-admissible ([`all_in_call_is_admissible`]:
/// call-shaped with chips owed), as computed
/// before the branch is taken. An admissible
/// wager-shaped all-in proceeds through wager
/// validation instead, and an inadmissible
/// all-in is refused before either branch, so
/// the call branch is taken only when both
/// halves hold, and never otherwise. The
/// Hold'em module calls this for its production
/// call-versus-wager decision at that gate, so
/// the combined decision keys on the proved
/// predicate directly rather than sequencing
/// the admissibility refusal and the
/// call-admissible branch at the call site; the
/// refusal still precedes the branch choice, so
/// a call-shaped all-in owing nothing keeps its
/// illegal-action refusal and a wager-shaped
/// all-in keeps its wager validation. At that
/// call site the predicate sits in the `else if`
/// after the `!is_admissible` refusal, so its
/// first conjunct is fixed true by that refusal
/// and can never reject there; there is no
/// `is_admissible == false` path into the call,
/// and the second conjunct decides the branch.
/// The predicate still names and proves the
/// combined decision. It
/// complements [`all_in_is_admissible`] /
/// [`all_in_call_is_admissible`], which pin each
/// half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn all_in_call_is_chosen(is_admissible: bool, call_admissible: bool) -> bool {
    is_admissible && call_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning an all-in call being chosen to
// exactly an admissible, call-admissible all-in — chosen
// only when both halves hold, and never when either fails.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_call_is_chosen(is_admissible: bool, call_admissible: bool)
        -> (result: bool)
        ensures
            result == (is_admissible && call_admissible),
    {
        is_admissible && call_admissible
    }
}

/// Whether an all-in proceeds as a wager in
/// the Hold'em module's all-in branch: exactly
/// when the all-in is admissible
/// ([`all_in_is_admissible`]: a call-admissible
/// call or a wager-shaped all-in, the model's
/// `Call(p)` / `WagerTo(p, maxTarget)` split in
/// `spec/HoldemBetting.tla`) and it is not
/// call-admissible
/// ([`all_in_call_is_admissible`]: call-shaped
/// with chips owed), as computed before the
/// branch is taken. An admissible
/// call-admissible all-in proceeds as a call
/// instead, and an inadmissible all-in is
/// refused before either branch, so the wager
/// branch is taken only when the first half
/// holds and the second fails, and never
/// otherwise. The Hold'em module calls this
/// for its production wager decision at that
/// gate, so the combined decision keys on the
/// proved predicate directly rather than
/// leaving the wager path as the bare `else`
/// after the admissibility refusal and the
/// call branch; the refusal and call choice
/// still precede it, so a call-admissible
/// all-in keeps its call path and a
/// wager-shaped all-in keeps its wager
/// validation. At that call site the
/// predicate sits in the `else if` after the
/// `!is_admissible` refusal and the
/// [`all_in_call_is_chosen`] call branch, so
/// `is_admissible` is fixed true and
/// `call_admissible` fixed false there; no
/// other combination reaches the call, and
/// the predicate names and proves the
/// combined decision. It complements
/// [`all_in_is_admissible`] /
/// [`all_in_call_is_admissible`], which pin
/// each half this predicate combines, and
/// [`all_in_call_is_chosen`], the call sibling
/// over the same two halves.
#[cfg(not(dekki_verus))]
pub fn all_in_wager_is_chosen(is_admissible: bool, call_admissible: bool) -> bool {
    is_admissible && !call_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning an all-in wager being chosen
// to exactly an admissible, not call-admissible all-in —
// chosen only when the first half holds and the second
// fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_wager_is_chosen(is_admissible: bool, call_admissible: bool)
        -> (result: bool)
        ensures
            result == (is_admissible && !call_admissible),
    {
        is_admissible && !call_admissible
    }
}

/// Whether an action refusal in the Hold'em
/// module's `apply` is the illegal-action
/// refusal: exactly when the hand is not
/// complete ([`hand_is_complete`] fails), the
/// seat is seated ([`is_seated`]) and holds
/// the turn ([`seat_holds_turn`]) — together
/// [`action_is_admissible`] — but the turn is
/// not live, as computed before the refusal
/// branch is taken. A complete hand, an
/// unseated seat, and a seat not holding the
/// turn each keep their own earlier refusal
/// in the precedence chain, and an admissible
/// action on a live turn proceeds, so the
/// illegal-action refusal is chosen only when
/// the first and last halves fail and the
/// middle two hold, and never otherwise. The
/// Hold'em module calls this for its
/// production refusal decision at that gate,
/// so the combined decision keys on the
/// proved predicate directly rather than
/// leaving the illegal-action refusal as the
/// bare `else` after the hand-complete,
/// not-seated, and not-your-turn refusals;
/// those refusals still precede it, so an
/// action failing several halves keeps the
/// existing error precedence. At that call
/// site the predicate sits in the final
/// `else if` of a chain reached only when
/// [`live_action_is_admissible`] failed, so
/// every half is fixed there — hand
/// incomplete, seat seated and holding the
/// turn, turn not live — and no other
/// combination reaches the call; the
/// predicate names and proves the combined
/// decision. It complements
/// [`action_is_admissible`] /
/// [`live_action_is_admissible`], which pin
/// the halves this predicate combines.
#[cfg(not(dekki_verus))]
pub fn illegal_action_refusal_is_chosen(
    hand_complete: bool,
    seated: bool,
    holds_turn: bool,
    live_turn: bool,
) -> bool {
    !hand_complete && seated && holds_turn && !live_turn
}

// The verified definition: same executable body as above,
// plus the contract pinning the illegal-action refusal
// being chosen to exactly an incomplete hand, a seated
// turn holder, and a turn that is not live — chosen only
// when the first and last halves fail and the middle two
// hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn illegal_action_refusal_is_chosen(
        hand_complete: bool,
        seated: bool,
        holds_turn: bool,
        live_turn: bool,
    )
        -> (result: bool)
        ensures
            result == (!hand_complete && seated && holds_turn && !live_turn),
    {
        !hand_complete && seated && holds_turn && !live_turn
    }
}

/// Whether an action refusal in the Hold'em
/// module's `apply` is the not-seated
/// refusal: exactly when the hand is not
/// complete ([`hand_is_complete`] fails) and
/// the seat is not seated ([`is_seated`]
/// fails). A complete hand keeps its earlier
/// hand-complete refusal in the precedence
/// chain, and a seated seat proceeds to the
/// not-your-turn and illegal-action
/// refusals, so the not-seated refusal is
/// chosen only when both halves fail, and
/// never otherwise. The Hold'em module calls
/// this for its production refusal decision
/// at that gate, so the combined decision
/// keys on the proved predicate directly
/// rather than leaving the not-seated
/// refusal as a bare `else if` after the
/// hand-complete refusal; that refusal still
/// precedes it, so an action failing both
/// halves keeps the existing error
/// precedence. At that call site the
/// predicate sits in the `else if` after the
/// hand-complete refusal, so the first half
/// is fixed there — the hand is incomplete
/// — and cannot reject there; the seated
/// half decides the branch. The predicate
/// names and proves the combined decision.
/// It complements
/// [`illegal_action_refusal_is_chosen`],
/// which pins the final refusal in the same
/// precedence chain.
#[cfg(not(dekki_verus))]
pub fn not_seated_refusal_is_chosen(hand_complete: bool, seated: bool) -> bool {
    !hand_complete && !seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the not-seated refusal being
// chosen to exactly an incomplete hand and an unseated
// seat — chosen only when both halves fail, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn not_seated_refusal_is_chosen(hand_complete: bool, seated: bool)
        -> (result: bool)
        ensures
            result == (!hand_complete && !seated),
    {
        !hand_complete && !seated
    }
}

/// Whether an action refusal in the Hold'em
/// module's `apply` is the not-your-turn
/// refusal: exactly when the hand is not
/// complete ([`hand_is_complete`] fails),
/// the seat is seated ([`is_seated`]), and
/// the seat does not hold the turn
/// ([`seat_holds_turn`] fails). A complete
/// hand and an unseated seat each keep
/// their own earlier refusal in the
/// precedence chain, and a seated turn
/// holder proceeds to the illegal-action
/// refusal, so the not-your-turn refusal is
/// chosen only when the first and last
/// halves fail and the middle half holds,
/// and never otherwise. The Hold'em module
/// calls this for its production refusal
/// decision at that gate, so the combined
/// decision keys on the proved predicate
/// directly rather than leaving the
/// not-your-turn refusal as a bare
/// `else if` on the turn half after the
/// hand-complete and not-seated refusals;
/// those refusals still precede it, so an
/// action failing several halves keeps the
/// existing error precedence. At that call
/// site the predicate sits in the
/// `else if` after those refusals, so the
/// first two halves are fixed there — the
/// hand is incomplete and the seat is
/// seated — and cannot reject there; the
/// turn half decides the branch. The
/// predicate names and proves the combined
/// decision. It complements
/// [`not_seated_refusal_is_chosen`] and
/// [`illegal_action_refusal_is_chosen`],
/// which pin the neighbouring refusals in
/// the same precedence chain.
#[cfg(not(dekki_verus))]
pub fn not_your_turn_refusal_is_chosen(
    hand_complete: bool,
    seated: bool,
    holds_turn: bool,
) -> bool {
    !hand_complete && seated && !holds_turn
}

// The verified definition: same executable body as above,
// plus the contract pinning the not-your-turn refusal
// being chosen to exactly an incomplete hand, a seated
// seat, and a seat not holding the turn — chosen only
// when the first and last halves fail and the middle
// half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn not_your_turn_refusal_is_chosen(
        hand_complete: bool,
        seated: bool,
        holds_turn: bool,
    )
        -> (result: bool)
        ensures
            result == (!hand_complete && seated && !holds_turn),
    {
        !hand_complete && seated && !holds_turn
    }
}

/// Whether a config refusal in the Hold'em
/// module's `Config::validate` is the
/// invalid-starting-stack refusal: exactly
/// when the blinds are valid
/// ([`blinds_are_valid`]) and the starting
/// stack is not valid
/// ([`starting_stack_is_valid`] fails).
/// Invalid blinds keep their earlier
/// invalid-blinds refusal in the precedence
/// chain, and a valid starting stack with
/// valid blinds validates, so the
/// invalid-starting-stack refusal is chosen
/// only when the first half holds and the
/// second fails, and never otherwise. The
/// Hold'em module calls this for its
/// production refusal decision at that
/// gate, so the combined decision keys on
/// the proved predicate directly rather
/// than leaving the invalid-starting-stack
/// refusal as a bare `if` on the blinds
/// half inside the [`config_is_valid`]
/// refusal; that refusal still precedes it,
/// so a config failing both halves keeps
/// the existing error precedence. At that
/// call site the predicate sits inside the
/// outer gate, so a valid config cannot
/// reach it; the blinds half decides
/// between the two refusals there. The
/// predicate names and proves the combined
/// decision. It complements
/// [`config_is_valid`], which pins the
/// outer gate this refusal sits inside.
#[cfg(not(dekki_verus))]
pub const fn invalid_starting_stack_refusal_is_chosen(
    blinds_ok: bool,
    starting_stack_ok: bool,
) -> bool {
    blinds_ok && !starting_stack_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning the invalid-starting-stack
// refusal being chosen to exactly valid blinds and an
// invalid starting stack — chosen only when the first
// half holds and the second fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn invalid_starting_stack_refusal_is_chosen(
        blinds_ok: bool,
        starting_stack_ok: bool,
    )
        -> (result: bool)
        ensures
            result == (blinds_ok && !starting_stack_ok),
    {
        blinds_ok && !starting_stack_ok
    }
}

/// Whether a deal refusal in the Hold'em
/// module's `deal_with_button` is the
/// wrong-seat-count refusal: exactly when
/// the blinds are valid
/// ([`blinds_are_valid`]), the config is
/// valid ([`config_is_valid`], as
/// `Config::validate` reports it), and the
/// seat count is not valid
/// ([`seat_count_is_valid`] fails).
/// Invalid blinds and an invalid config
/// each keep their own earlier refusal in
/// the precedence chain, and a valid seat
/// count proceeds to the stacks,
/// player-count, and dead-button refusals,
/// so the wrong-seat-count refusal is
/// chosen only when the first two halves
/// hold and the last fails, and never
/// otherwise. The Hold'em module calls
/// this for its production refusal
/// decision at that gate, so the combined
/// decision keys on the proved predicate
/// directly rather than leaving the
/// wrong-seat-count refusal as a bare
/// `else if` on the seat-count half after
/// the invalid-blinds and
/// invalid-starting-stack refusals; those
/// refusals still precede it, so a deal
/// failing several halves keeps the
/// existing error precedence. At that call
/// site the predicate sits in the
/// `else if` after those refusals, so the
/// first two halves are fixed there — the
/// blinds and the config are valid — and
/// cannot reject there; the seat-count
/// half decides the branch. The predicate
/// names and proves the combined
/// decision. It complements
/// [`invalid_starting_stack_refusal_is_chosen`],
/// which pins the neighbouring refusal in
/// the same precedence chain, and
/// [`table_shape_is_valid`], which pins
/// the seat-count half this predicate
/// combines.
#[cfg(not(dekki_verus))]
pub fn wrong_seat_count_refusal_is_chosen(
    blinds_ok: bool,
    config_ok: bool,
    seat_count_ok: bool,
) -> bool {
    blinds_ok && config_ok && !seat_count_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning the wrong-seat-count refusal
// being chosen to exactly valid blinds, a valid config,
// and an invalid seat count — chosen only when the first
// two halves hold and the last fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wrong_seat_count_refusal_is_chosen(
        blinds_ok: bool,
        config_ok: bool,
        seat_count_ok: bool,
    )
        -> (result: bool)
        ensures
            result == (blinds_ok && config_ok && !seat_count_ok),
    {
        blinds_ok && config_ok && !seat_count_ok
    }
}

/// Whether a deal refusal in the Hold'em
/// module's `deal_with_button` is the
/// bad-stacks refusal: exactly when the
/// blinds are valid ([`blinds_are_valid`]),
/// the config is valid
/// ([`config_is_valid`], as
/// `Config::validate` reports it), the
/// seat count is valid
/// ([`seat_count_is_valid`]), and the
/// stacks do not match the seats
/// ([`stacks_match_seats`] fails). Invalid
/// blinds, an invalid config, and a wrong
/// seat count each keep their own earlier
/// refusal in the precedence chain, and
/// matching stacks proceed to the
/// player-count and dead-button refusals,
/// so the bad-stacks refusal is chosen
/// only when the first three halves hold
/// and the last fails, and never
/// otherwise. The Hold'em module calls
/// this for its production refusal
/// decision at that gate, so the combined
/// decision keys on the proved predicate
/// directly rather than leaving the
/// bad-stacks refusal as a bare
/// `else if` on the stacks half after the
/// invalid-blinds, invalid-starting-stack,
/// and wrong-seat-count refusals; those
/// refusals still precede it, so a deal
/// failing several halves keeps the
/// existing error precedence. At that call
/// site the predicate sits in the
/// `else if` after those refusals, so the
/// first three halves are fixed there —
/// the blinds, the config, and the seat
/// count are valid — and cannot reject
/// there; the stacks half decides the
/// branch. The predicate names and proves
/// the combined decision. It complements
/// [`wrong_seat_count_refusal_is_chosen`],
/// which pins the neighbouring refusal in
/// the same precedence chain, and
/// [`table_shape_is_valid`], which pins
/// the stacks half this predicate
/// combines.
#[cfg(not(dekki_verus))]
pub fn bad_stacks_refusal_is_chosen(
    blinds_ok: bool,
    config_ok: bool,
    seat_count_ok: bool,
    stacks_ok: bool,
) -> bool {
    blinds_ok && config_ok && seat_count_ok && !stacks_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning the bad-stacks refusal being
// chosen to exactly valid blinds, a valid config, a valid
// seat count, and stacks that do not match the seats —
// chosen only when the first three halves hold and the
// last fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn bad_stacks_refusal_is_chosen(
        blinds_ok: bool,
        config_ok: bool,
        seat_count_ok: bool,
        stacks_ok: bool,
    )
        -> (result: bool)
        ensures
            result == (blinds_ok && config_ok && seat_count_ok && !stacks_ok),
    {
        blinds_ok && config_ok && seat_count_ok && !stacks_ok
    }
}

/// Whether a deal refusal in the Hold'em
/// module's `deal_with_button` is the
/// too-few-players refusal: exactly when
/// the blinds are valid ([`blinds_are_valid`]),
/// the config is valid
/// ([`config_is_valid`], as
/// `Config::validate` reports it), the
/// seat count is valid
/// ([`seat_count_is_valid`]), the stacks
/// match the seats ([`stacks_match_seats`]),
/// and fewer than two seats hold chips
/// ([`has_enough_players`] fails). Invalid
/// blinds, an invalid config, a wrong
/// seat count, and mismatched stacks each
/// keep their own earlier refusal in the
/// precedence chain, and enough players
/// proceed to the dead-button refusal, so
/// the too-few-players refusal is chosen
/// only when the first four halves hold
/// and the last fails, and never
/// otherwise. The Hold'em module calls
/// this for its production refusal
/// decision at that gate, so the combined
/// decision keys on the proved predicate
/// directly rather than leaving the
/// too-few-players refusal as a bare
/// `else if` on the deal half after the
/// invalid-blinds, invalid-starting-stack,
/// wrong-seat-count, and bad-stacks
/// refusals; those refusals still precede
/// it, so a deal failing several halves
/// keeps the existing error precedence.
/// At that call site the predicate sits
/// in the `else if` after those refusals,
/// so the first four halves are fixed
/// there — the blinds, the config, the
/// seat count, and the stacks are valid —
/// and cannot reject there; the
/// player-count half decides the branch.
/// The predicate names and proves the
/// combined decision. It complements
/// [`bad_stacks_refusal_is_chosen`], which
/// pins the neighbouring refusal in the
/// same precedence chain, and
/// [`deal_is_admissible`], which pins the
/// deal half this predicate refines.
#[cfg(not(dekki_verus))]
pub fn too_few_players_refusal_is_chosen(
    blinds_ok: bool,
    config_ok: bool,
    seat_count_ok: bool,
    stacks_ok: bool,
    players_ok: bool,
) -> bool {
    blinds_ok && config_ok && seat_count_ok && stacks_ok && !players_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning the too-few-players refusal
// being chosen to exactly valid blinds, a valid config, a
// valid seat count, stacks that match the seats, and
// fewer than two seats holding chips — chosen only when
// the first four halves hold and the last fails, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn too_few_players_refusal_is_chosen(
        blinds_ok: bool,
        config_ok: bool,
        seat_count_ok: bool,
        stacks_ok: bool,
        players_ok: bool,
    )
        -> (result: bool)
        ensures
            result == (blinds_ok && config_ok && seat_count_ok && stacks_ok && !players_ok),
    {
        blinds_ok && config_ok && seat_count_ok && stacks_ok && !players_ok
    }
}

/// Whether a deal refusal in the Hold'em
/// module's `deal_with_button` is the
/// dead-button refusal: exactly when the
/// blinds are valid ([`blinds_are_valid`]),
/// the config is valid
/// ([`config_is_valid`], as
/// `Config::validate` reports it), the
/// seat count is valid
/// ([`seat_count_is_valid`]), the stacks
/// match the seats ([`stacks_match_seats`]),
/// at least two seats hold chips
/// ([`has_enough_players`]), and the
/// button cannot hold the deal
/// ([`button_is_dealable`] fails: the
/// button seat is off the table or holds
/// no chips). Invalid blinds, an invalid
/// config, a wrong seat count, mismatched
/// stacks, and too few players each keep
/// their own earlier refusal in the
/// precedence chain, and a dealable
/// button proceeds to the deal, so the
/// dead-button refusal is chosen only
/// when the first five halves hold and
/// the last fails, and never otherwise.
/// The Hold'em module calls this for its
/// production refusal decision at that
/// gate, so the combined decision keys on
/// the proved predicate directly rather
/// than leaving the dead-button refusal
/// as the bare final `else` after the
/// invalid-blinds, invalid-starting-stack,
/// wrong-seat-count, bad-stacks, and
/// too-few-players refusals; those
/// refusals still precede it, so a deal
/// failing several halves keeps the
/// existing error precedence. At that
/// call site the predicate sits in the
/// `else if` after those refusals, so
/// the first five halves are fixed there
/// — the blinds, the config, the seat
/// count, the stacks, and the player
/// count are valid — and cannot reject
/// there; the button half decides the
/// branch. The predicate names and proves
/// the combined decision. It complements
/// [`too_few_players_refusal_is_chosen`],
/// which pins the neighbouring refusal in
/// the same precedence chain, and
/// [`button_deal_is_admissible`], which
/// pins the button half this predicate
/// refines.
#[cfg(not(dekki_verus))]
pub fn dead_button_refusal_is_chosen(
    blinds_ok: bool,
    config_ok: bool,
    seat_count_ok: bool,
    stacks_ok: bool,
    players_ok: bool,
    button_ok: bool,
) -> bool {
    blinds_ok && config_ok && seat_count_ok && stacks_ok && players_ok && !button_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning the dead-button refusal being
// chosen to exactly valid blinds, a valid config, a valid
// seat count, stacks that match the seats, at least two
// seats holding chips, and a button that cannot hold the
// deal — chosen only when the first five halves hold and
// the last fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn dead_button_refusal_is_chosen(
        blinds_ok: bool,
        config_ok: bool,
        seat_count_ok: bool,
        stacks_ok: bool,
        players_ok: bool,
        button_ok: bool,
    )
        -> (result: bool)
        ensures
            result == (blinds_ok && config_ok && seat_count_ok && stacks_ok && players_ok && !button_ok),
    {
        blinds_ok && config_ok && seat_count_ok && stacks_ok && players_ok && !button_ok
    }
}

/// Whether a deal refusal in the Hold'em
/// module's `deal_with_button` is the
/// invalid-blinds refusal: exactly when
/// the blinds are invalid
/// ([`blinds_are_valid`] fails). This
/// refusal heads the precedence chain in
/// `deal_with_button`, ahead of the
/// invalid-starting-stack,
/// wrong-seat-count, bad-stacks,
/// too-few-players, and dead-button
/// refusals, so no earlier refusal can
/// pre-empt it and no later half can
/// change it: a deal with invalid blinds
/// takes this refusal whatever the
/// config, seat count, stacks, player
/// count, and button halves do, and a
/// deal with valid blinds never does.
/// The Hold'em module calls this for its
/// production refusal decision at that
/// gate, so the decision keys on the
/// proved predicate directly rather than
/// leaving the invalid-blinds refusal as
/// the bare first branch of the chain;
/// it still precedes every other
/// refusal, so a deal failing several
/// halves keeps the existing error
/// precedence. It complements
/// [`wrong_seat_count_refusal_is_chosen`],
/// [`bad_stacks_refusal_is_chosen`],
/// [`too_few_players_refusal_is_chosen`],
/// and [`dead_button_refusal_is_chosen`],
/// which pin the later refusals in the
/// same precedence chain, and
/// [`blinds_are_valid`], which pins the
/// blinds half this predicate refines.
#[cfg(not(dekki_verus))]
pub fn invalid_blinds_refusal_is_chosen(blinds_ok: bool) -> bool {
    !blinds_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning the invalid-blinds refusal
// being chosen to exactly invalid blinds — chosen when
// the blinds half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn invalid_blinds_refusal_is_chosen(blinds_ok: bool)
        -> (result: bool)
        ensures
            result == !blinds_ok,
    {
        !blinds_ok
    }
}

/// Whether a deal refusal in the Hold'em
/// module's `deal_with_button` is the
/// invalid-starting-stack refusal: exactly
/// when the blinds are valid
/// ([`blinds_are_valid`]) and the config
/// is not valid ([`config_is_valid`], as
/// `Config::validate` reports it, fails).
/// Invalid blinds keep their earlier
/// invalid-blinds refusal in the precedence
/// chain, and a valid config proceeds to
/// the wrong-seat-count, bad-stacks,
/// too-few-players, and dead-button
/// refusals, so the
/// invalid-starting-stack refusal is
/// chosen only when the first half holds
/// and the second fails, and never
/// otherwise. The Hold'em module calls
/// this for its production refusal
/// decision at that gate, so the combined
/// decision keys on the proved predicate
/// directly rather than leaving the
/// invalid-starting-stack refusal as a
/// bare `else if` on the config half after
/// the invalid-blinds refusal; that
/// refusal still precedes it, so a deal
/// failing both halves keeps the existing
/// error precedence. At that call site the
/// predicate sits in the `else if` after
/// the invalid-blinds refusal, so the
/// blinds half is fixed there — the
/// blinds are valid — and cannot reject
/// there; the config half decides the
/// branch. The predicate names and proves
/// the combined decision. It complements
/// [`invalid_blinds_refusal_is_chosen`],
/// which pins the neighbouring refusal in
/// the same precedence chain,
/// [`invalid_starting_stack_refusal_is_chosen`],
/// which pins the same refusal at the
/// `Config::validate` site keyed on the
/// starting-stack half, and
/// [`config_is_valid`], which pins the
/// config half this predicate combines.
#[cfg(not(dekki_verus))]
pub fn deal_invalid_starting_stack_refusal_is_chosen(blinds_ok: bool, config_ok: bool) -> bool {
    blinds_ok && !config_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning the invalid-starting-stack
// refusal being chosen to exactly valid blinds and an
// invalid config — chosen only when the first half holds
// and the second fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_invalid_starting_stack_refusal_is_chosen(
        blinds_ok: bool,
        config_ok: bool,
    )
        -> (result: bool)
        ensures
            result == (blinds_ok && !config_ok),
    {
        blinds_ok && !config_ok
    }
}

/// Whether an action refusal in the
/// Hold'em module's `act` is the
/// hand-complete refusal: exactly when
/// the hand is complete
/// ([`hand_is_complete`] holds). This
/// refusal heads the precedence chain in
/// `act`, ahead of the not-seated,
/// not-your-turn, and illegal-action
/// refusals, so no earlier refusal can
/// pre-empt it and no later half can
/// change it: an action on a complete
/// hand takes this refusal whatever the
/// seated, turn, and live-turn halves
/// do, and an action on an incomplete
/// hand never does. The Hold'em module
/// calls this for its production refusal
/// decision at that gate, so the decision
/// keys on the proved predicate directly
/// rather than leaving the hand-complete
/// refusal as the bare first branch of
/// the chain; it still precedes every
/// other refusal, so an action failing
/// several halves keeps the existing
/// error precedence. It complements
/// [`not_seated_refusal_is_chosen`],
/// [`not_your_turn_refusal_is_chosen`],
/// and [`illegal_action_refusal_is_chosen`],
/// which pin the later refusals in the
/// same precedence chain, and
/// [`hand_is_complete`], which pins the
/// hand-complete half this predicate
/// refines.
#[cfg(not(dekki_verus))]
pub fn hand_complete_refusal_is_chosen(hand_complete: bool) -> bool {
    hand_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the hand-complete refusal
// being chosen to exactly a complete hand — chosen when
// the hand-complete half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn hand_complete_refusal_is_chosen(hand_complete: bool)
        -> (result: bool)
        ensures
            result == hand_complete,
    {
        hand_complete
    }
}

/// Whether a check refusal in the
/// Hold'em module's `act` is chosen:
/// exactly when the check is not free
/// ([`check_is_free`] does not hold —
/// the street bet sits below the
/// current bet, or above it in a
/// restored state no engine street
/// produces). This refusal sits inside
/// the `Check` arm, after the
/// hand-complete, not-seated,
/// not-your-turn, and illegal-action
/// chain has admitted the action, so
/// no earlier refusal can pre-empt it
/// once that chain passes and no later
/// half can change it: an admitted
/// check that is not free takes this
/// refusal, and a free check never
/// does. The Hold'em module calls this
/// for its production refusal decision
/// at that gate, so the decision keys
/// on the proved predicate directly
/// rather than leaving the check
/// refusal as the bare negated branch
/// in the arm; it still follows the
/// admission chain, so an action
/// failing several halves keeps the
/// existing error precedence. It
/// complements [`check_is_free`],
/// which pins the free-check half this
/// predicate refines, and
/// [`seat_owes_chips`], the below-the-
/// bet case inside it.
#[cfg(not(dekki_verus))]
pub fn check_refusal_is_chosen(check_free: bool) -> bool {
    !check_free
}

// The verified definition: same executable body as above,
// plus the contract pinning the check refusal being
// chosen to exactly a check that is not free — chosen
// when the free-check half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn check_refusal_is_chosen(check_free: bool)
        -> (result: bool)
        ensures
            result == !check_free,
    {
        !check_free
    }
}

/// Whether a fold refusal in the
/// Hold'em module's `act` is chosen:
/// exactly when the seat does not owe
/// chips ([`seat_owes_chips`] does not
/// hold — the street bet sits at the
/// current bet, so a check is free, or
/// above it in a restored state no
/// engine street produces). This
/// refusal sits inside the `Fold` arm,
/// after the hand-complete, not-seated,
/// not-your-turn, and illegal-action
/// chain has admitted the action, so
/// no earlier refusal can pre-empt it
/// once that chain passes and no later
/// half can change it: an admitted
/// fold owing nothing takes this
/// refusal, and a fold that owes chips
/// never does. The Hold'em module calls
/// this for its production refusal
/// decision at that gate, so the
/// decision keys on the proved
/// predicate directly rather than
/// leaving the fold refusal as the
/// bare negated branch in the arm; it
/// still follows the admission chain,
/// so an action failing several halves
/// keeps the existing error
/// precedence. It complements
/// [`seat_owes_chips`], which pins the
/// owes-chips half this predicate
/// refines, and [`check_refusal_is_chosen`],
/// its sibling refusal inside the
/// `Check` arm.
#[cfg(not(dekki_verus))]
pub fn fold_refusal_is_chosen(owes_chips: bool) -> bool {
    !owes_chips
}

// The verified definition: same executable body as above,
// plus the contract pinning the fold refusal being
// chosen to exactly a seat that does not owe chips —
// chosen when the owes-chips half does not hold, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_refusal_is_chosen(owes_chips: bool)
        -> (result: bool)
        ensures
            result == !owes_chips,
    {
        !owes_chips
    }
}

/// Whether an all-in refusal in the
/// Hold'em module's `act` is chosen:
/// exactly when the all-in is not
/// admissible ([`all_in_is_admissible`]
/// does not hold — the all-in target
/// does not exceed the current bet, so
/// it is call-shaped, while the seat
/// owes nothing). This refusal sits
/// inside the `AllIn` arm, after the
/// hand-complete, not-seated,
/// not-your-turn, and illegal-action
/// chain has admitted the action and
/// after the max-target overflow
/// refusal, so no earlier refusal can
/// pre-empt it once those pass and no
/// later half can change it: an
/// inadmissible all-in takes this
/// refusal, and an admissible all-in
/// never does, proceeding as a call or
/// through the wager check below. The
/// Hold'em module calls this for its
/// production refusal decision at that
/// gate, so the decision keys on the
/// proved predicate directly rather
/// than leaving the all-in refusal as
/// the bare negated branch in the arm;
/// it still follows the admission
/// chain and the overflow refusal, so
/// an action failing several halves
/// keeps the existing error
/// precedence. It complements
/// [`all_in_is_admissible`], which pins
/// the admissibility half this
/// predicate refines, and
/// [`fold_refusal_is_chosen`], its
/// sibling refusal inside the `Fold`
/// arm.
#[cfg(not(dekki_verus))]
pub fn all_in_refusal_is_chosen(is_admissible: bool) -> bool {
    !is_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the all-in refusal being
// chosen to exactly an inadmissible all-in — chosen
// when the admissibility half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_refusal_is_chosen(is_admissible: bool)
        -> (result: bool)
        ensures
            result == !is_admissible,
    {
        !is_admissible
    }
}

/// Whether a wager refusal in the
/// Hold'em module's `check_wager` is
/// chosen: exactly when the wager is
/// not admissible ([`wager_is_admissible`]
/// does not hold — the wager may not
/// be offered, or its target is not
/// legal). This refusal sits inside
/// `check_wager`, after the
/// max-target overflow refusal, so no
/// earlier refusal can pre-empt it
/// once that passes and no later half
/// can change it: an inadmissible
/// wager takes this refusal, and an
/// admissible wager never does,
/// proceeding to move its additional
/// chips. The Hold'em module calls
/// this for its production refusal
/// decision at that gate, so the
/// decision keys on the proved
/// predicate directly rather than
/// leaving the wager refusal as the
/// bare negated branch in
/// `check_wager`; it still follows the
/// overflow refusal, so a wager
/// failing several halves keeps the
/// existing error precedence. It
/// complements [`wager_is_admissible`],
/// which pins the admissibility half
/// this predicate refines, and
/// [`all_in_refusal_is_chosen`], its
/// sibling refusal inside the `AllIn`
/// arm.
#[cfg(not(dekki_verus))]
pub fn wager_refusal_is_chosen(is_admissible: bool) -> bool {
    !is_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the wager refusal being
// chosen to exactly an inadmissible wager — chosen
// when the admissibility half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_refusal_is_chosen(is_admissible: bool)
        -> (result: bool)
        ensures
            result == !is_admissible,
    {
        !is_admissible
    }
}

/// Whether a call refusal in the
/// Hold'em module's `Call` arm is
/// chosen: exactly when no call
/// payment is present
/// ([`call_payment`] returns no
/// amount — nothing is owed). This
/// refusal sits inside the `Call`
/// arm, after the admission chain,
/// so no earlier refusal can
/// pre-empt it once that passes and
/// no later half can change it: a
/// call with no payment takes this
/// refusal, and a call with a
/// payment never does, proceeding
/// to move that payment to the pot.
/// The Hold'em module calls this
/// for its production refusal
/// decision at that gate, so the
/// decision keys on the proved
/// predicate directly rather than
/// leaving the call refusal as the
/// bare let-else branch in the
/// `Call` arm; it still follows the
/// admission chain, so an action
/// failing several halves keeps the
/// existing error precedence. It
/// complements [`call_payment`],
/// which pins the payment half this
/// predicate refines, and
/// [`check_refusal_is_chosen`] and
/// [`fold_refusal_is_chosen`], its
/// sibling refusals inside the
/// `Check` and `Fold` arms.
#[cfg(not(dekki_verus))]
pub fn call_refusal_is_chosen(payment_present: bool) -> bool {
    !payment_present
}

// The verified definition: same executable body as above,
// plus the contract pinning the call refusal being
// chosen to exactly no call payment being present —
// chosen when the payment half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn call_refusal_is_chosen(payment_present: bool)
        -> (result: bool)
        ensures
            result == !payment_present,
    {
        !payment_present
    }
}

/// Whether a board refusal in the
/// Hold'em module's showdown is
/// chosen: exactly when the board
/// is not complete
/// ([`board_is_complete`] does not
/// hold — not exactly five
/// community cards). This refusal
/// sits at the head of showdown,
/// before the hole-hand checks and
/// evaluation, so no earlier
/// refusal can pre-empt it there
/// and no later half can change
/// it: a short or over-dealt board
/// takes this refusal, and a
/// complete board never does,
/// proceeding to the hole-hand
/// checks. The Hold'em module
/// calls this for its production
/// refusal decision at that gate,
/// so the decision keys on the
/// proved predicate directly
/// rather than leaving the board
/// refusal as the bare negated
/// branch in showdown; it still
/// precedes the hole-hand checks,
/// so a showdown failing several
/// halves keeps the existing error
/// precedence. It complements
/// [`board_is_complete`], which
/// pins the completeness half this
/// predicate refines, and
/// [`call_refusal_is_chosen`], its
/// sibling refusal inside the
/// `Call` arm.
#[cfg(not(dekki_verus))]
pub fn board_refusal_is_chosen(board_complete: bool) -> bool {
    !board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the board refusal being
// chosen to exactly the board not being complete —
// chosen when the completeness half does not hold, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn board_refusal_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == !board_complete,
    {
        !board_complete
    }
}

/// Whether a hole-hand refusal in
/// the Hold'em module's showdown
/// is chosen: exactly when a
/// contender's hole hand is not
/// complete ([`hole_hand_is_complete`]
/// does not hold — not exactly two
/// hole cards). This refusal sits
/// inside the per-contender hole-hand
/// loop, after the board refusal
/// above and before the conversion
/// and evaluation, so a short or
/// over-dealt hand takes this
/// refusal, and a complete hand
/// never does, proceeding to
/// evaluation. The Hold'em module
/// calls this for its production
/// refusal decision at that gate,
/// so the decision keys on the
/// proved predicate directly
/// rather than leaving the hole-hand
/// refusal as the bare negated
/// branch in showdown; it still
/// follows the board check, so a
/// showdown failing several halves
/// keeps the existing error
/// precedence. It complements
/// [`hole_hand_is_complete`], which
/// pins the completeness half this
/// predicate refines, and
/// [`board_refusal_is_chosen`], its
/// sibling refusal at the head of
/// showdown.
#[cfg(not(dekki_verus))]
pub fn hole_hand_refusal_is_chosen(hole_hand_complete: bool) -> bool {
    !hole_hand_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the hole-hand refusal being
// chosen to exactly the hole hand not being complete —
// chosen when the completeness half does not hold, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn hole_hand_refusal_is_chosen(hole_hand_complete: bool)
        -> (result: bool)
        ensures
            result == !hole_hand_complete,
    {
        !hole_hand_complete
    }
}

/// Whether a wrong-seat-count refusal
/// in the Hold'em module's `deal` is
/// chosen: exactly when the seat
/// count is not valid
/// ([`seat_count_is_valid`] does not
/// hold — not 2..=10 seats). This
/// refusal sits inside `deal`, after
/// `config.validate()` and before any
/// per-seat state is indexed, so no
/// earlier refusal can pre-empt it
/// once the config passes and no
/// later half can change it: an
/// invalid seat count takes this
/// refusal, and a valid seat count
/// never does, proceeding to draw
/// the button. The Hold'em module
/// calls this for its production
/// refusal decision at that gate, so
/// the decision keys on the proved
/// predicate directly rather than
/// leaving the seat-count refusal as
/// the bare negated branch in
/// `deal`; it still follows config
/// validation, so a deal failing
/// several halves keeps the existing
/// error precedence. It complements
/// [`seat_count_is_valid`], which
/// pins the validity half this
/// predicate refines, and
/// [`wrong_seat_count_refusal_is_chosen`],
/// its combined sibling inside
/// `deal_with_button`.
#[cfg(not(dekki_verus))]
pub fn deal_wrong_seat_count_refusal_is_chosen(seat_count_valid: bool) -> bool {
    !seat_count_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the deal wrong-seat-count
// refusal being chosen to exactly the seat count not
// being valid — chosen when the validity half does not
// hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_wrong_seat_count_refusal_is_chosen(seat_count_valid: bool)
        -> (result: bool)
        ensures
            result == !seat_count_valid,
    {
        !seat_count_valid
    }
}

/// Whether a configured-deal refusal
/// in the Hold'em module's
/// `deal_with_stacks` is chosen:
/// exactly when the configured deal
/// is not admissible
/// ([`configured_deal_is_admissible`]
/// does not hold — the config is
/// invalid, or the deal itself is
/// not admissible). This refusal is
/// the outer gate in
/// `deal_with_stacks`, before the
/// button draw, so no earlier
/// refusal can pre-empt it and no
/// later half can change it: a
/// configured deal that is not
/// admissible takes this refusal,
/// and an admissible one never
/// does, proceeding to draw the
/// button. The Hold'em module calls
/// this for its production refusal
/// decision at that gate, so the
/// decision keys on the proved
/// predicate directly rather than
/// leaving the configured-deal
/// refusal as the bare negated
/// branch in `deal_with_stacks`; the
/// inner error selection still
/// reports invalid blinds before an
/// invalid starting stack before
/// wrong seat count before bad
/// stacks before too few players,
/// so a deal failing several halves
/// keeps the existing error
/// precedence. It complements
/// [`configured_deal_is_admissible`],
/// which pins the admissibility
/// half this predicate refines, and
/// [`deal_wrong_seat_count_refusal_is_chosen`],
/// its sibling refusal inside
/// `deal`.
#[cfg(not(dekki_verus))]
pub fn configured_deal_refusal_is_chosen(configured_deal_admissible: bool) -> bool {
    !configured_deal_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the configured-deal refusal
// being chosen to exactly the configured deal not being
// admissible — chosen when the admissibility half does
// not hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn configured_deal_refusal_is_chosen(configured_deal_admissible: bool)
        -> (result: bool)
        ensures
            result == !configured_deal_admissible,
    {
        !configured_deal_admissible
    }
}

/// Whether a button refusal in the
/// Hold'em module's pot
/// decomposition (`decompose`) is
/// chosen: exactly when the button
/// seat is not seated
/// ([`is_seated`] does not hold —
/// the button lies outside
/// `1..=seat_count`, the model's
/// `button \in Seats`). This
/// refusal sits after the
/// contribution entries are
/// recorded and before the folded
/// and rank entries are checked,
/// so a decomposition failing
/// several halves keeps the
/// existing error precedence: an
/// unseated button takes this
/// `BadSeat` refusal, and a seated
/// one never does, proceeding to
/// the folded entries. The Hold'em
/// module calls this for its
/// production refusal decision at
/// that gate, so the decision keys
/// on the proved predicate
/// directly rather than leaving
/// the button refusal as the bare
/// negated branch in `decompose`.
/// It complements [`is_seated`],
/// which pins the seated half this
/// predicate refines, and
/// [`configured_deal_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn button_refusal_is_chosen(button_seated: bool) -> bool {
    !button_seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the button refusal being
// chosen to exactly the button seat not being seated —
// chosen when the seated half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn button_refusal_is_chosen(button_seated: bool)
        -> (result: bool)
        ensures
            result == !button_seated,
    {
        !button_seated
    }
}

/// Whether a decompose entry
/// refusal in the Hold'em module's
/// pot decomposition (`decompose`)
/// is chosen: exactly when the
/// entry is not admissible
/// ([`decompose_entry_is_admissible`]
/// does not hold — the seat is
/// unseated or a duplicate of an
/// earlier entry). The same gate
/// guards all three entry lists in
/// order — contributions, then the
/// button, then folded seats, then
/// ranks — so a decomposition
/// failing several halves keeps
/// the existing error precedence,
/// and the refusal still keys on
/// the seated half for its error:
/// an unseated seat takes
/// `BadSeat` and a seated repeat
/// takes `DuplicateSeat`, while an
/// admissible entry never takes
/// this refusal and is recorded.
/// The Hold'em module calls this
/// for its production refusal
/// decision at those gates, so the
/// decision keys on the proved
/// predicate directly rather than
/// leaving the entry refusal as
/// the bare negated branch in
/// `decompose`. It complements
/// [`decompose_entry_is_admissible`],
/// which pins the admissible half
/// this predicate refines, and
/// [`button_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn decompose_entry_refusal_is_chosen(entry_admissible: bool) -> bool {
    !entry_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the decompose entry refusal
// being chosen to exactly the entry not being admissible —
// chosen when the admissible half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn decompose_entry_refusal_is_chosen(entry_admissible: bool)
        -> (result: bool)
        ensures
            result == !entry_admissible,
    {
        !entry_admissible
    }
}

/// Whether a refund-pot refusal
/// in the Hold'em module's pot
/// crediting (`credits`) is
/// chosen: exactly when the
/// refund pot is not admissible
/// ([`refund_pot_is_admissible`]
/// does not hold — the refund
/// payee is not a valid seat or
/// the pot also names winners).
/// The refusal still keys on the
/// payee half for its error: an
/// invalid payee takes `BadSeat`
/// and a valid payee with winners
/// named takes
/// `RefundWithWinners`, while an
/// admissible refund pot never
/// takes this refusal and is
/// credited. The Hold'em module
/// calls this for its production
/// refusal decision at that gate,
/// so the decision keys on the
/// proved predicate directly
/// rather than leaving the refund
/// refusal as the bare negated
/// branch in `credits`. It
/// complements
/// [`refund_pot_is_admissible`],
/// which pins the admissible half
/// this predicate refines, and
/// [`decompose_entry_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn refund_pot_refusal_is_chosen(refund_pot_admissible: bool) -> bool {
    !refund_pot_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the refund-pot refusal being
// chosen to exactly the refund pot not being admissible —
// chosen when the admissible half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn refund_pot_refusal_is_chosen(refund_pot_admissible: bool)
        -> (result: bool)
        ensures
            result == !refund_pot_admissible,
    {
        !refund_pot_admissible
    }
}

/// Whether a winner refusal in
/// the Hold'em module's pot
/// crediting (`credits`) is
/// chosen: exactly when the
/// winner is not admissible
/// ([`winner_is_admissible`] does
/// not hold — the winner seat is
/// not valid, is a duplicate, or
/// is not eligible). The refusal
/// still keys on those halves in
/// order for its error: an
/// invalid seat takes `BadSeat`,
/// a repeat takes
/// `DuplicateSeat`, and an
/// ineligible winner takes
/// `IneligibleWinner`, while an
/// admissible winner never takes
/// this refusal and is counted
/// and paid. The Hold'em module
/// calls this for its production
/// refusal decision at that gate,
/// so the decision keys on the
/// proved predicate directly
/// rather than leaving the winner
/// refusal as the bare negated
/// branch in `credits`. It
/// complements
/// [`winner_is_admissible`],
/// which pins the admissible half
/// this predicate refines, and
/// [`refund_pot_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn winner_refusal_is_chosen(winner_admissible: bool) -> bool {
    !winner_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the winner refusal being
// chosen to exactly the winner not being admissible —
// chosen when the admissible half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_refusal_is_chosen(winner_admissible: bool)
        -> (result: bool)
        ensures
            result == !winner_admissible,
    {
        !winner_admissible
    }
}

/// Whether a configured button
/// deal refusal in the Hold'em
/// module's `deal_with_button`
/// entry is chosen: exactly when
/// the configured button deal is
/// not admissible
/// ([`configured_button_deal_is_admissible`]
/// does not hold — the config is
/// not valid, the deal is not
/// admissible, or the button is
/// not dealable). The refusal
/// still keys on those halves in
/// order for its error:
/// `InvalidBlinds` before
/// `InvalidStartingStack` before
/// `WrongSeatCount` before
/// `BadStacks` before
/// `TooFewPlayers` before
/// `DeadButtonUnsupported`, while
/// an admissible configured
/// button deal never takes this
/// refusal and is dealt. The
/// Hold'em module calls this for
/// its production refusal
/// decision at that outer gate, so
/// the decision keys on the
/// proved predicate directly
/// rather than leaving the
/// configured button deal refusal
/// as the bare negated branch in
/// `deal_with_button`. It
/// complements
/// [`configured_button_deal_is_admissible`],
/// which pins the admissible half
/// this predicate refines, and
/// [`winner_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn configured_button_deal_refusal_is_chosen(configured_button_deal_admissible: bool) -> bool {
    !configured_button_deal_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the configured button deal
// refusal being chosen to exactly the configured button
// deal not being admissible — chosen when the admissible
// half does not hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn configured_button_deal_refusal_is_chosen(
        configured_button_deal_admissible: bool,
    )
        -> (result: bool)
        ensures
            result == !configured_button_deal_admissible,
    {
        !configured_button_deal_admissible
    }
}

/// Whether a config refusal in
/// the Hold'em module's
/// `Config::validate` entry is
/// chosen: exactly when the
/// config is not valid
/// ([`config_is_valid`] does not
/// hold — the blinds are not
/// dealable or the starting
/// stack is not dealable). The
/// refusal still keys on those
/// halves in order for its
/// error: `InvalidStartingStack`
/// when the blinds are valid and
/// the starting stack is not,
/// and `InvalidBlinds` otherwise,
/// while a valid config never
/// takes this refusal and
/// validates. The Hold'em module
/// calls this for its production
/// refusal decision at that
/// outer gate, so the decision
/// keys on the proved predicate
/// directly rather than leaving
/// the config refusal as the
/// bare negated branch in
/// `Config::validate`. It
/// complements [`config_is_valid`],
/// which pins the valid half
/// this predicate refines, and
/// [`configured_button_deal_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub const fn config_refusal_is_chosen(config_valid: bool) -> bool {
    !config_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the config refusal being
// chosen to exactly the config not being valid — chosen
// when the valid half does not hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn config_refusal_is_chosen(config_valid: bool)
        -> (result: bool)
        ensures
            result == !config_valid,
    {
        !config_valid
    }
}

/// Whether a live action refusal
/// in the Hold'em module's
/// `apply` entry is chosen:
/// exactly when the live action
/// is not admissible
/// ([`live_action_is_admissible`]
/// does not hold — the action is
/// not admissible or the turn is
/// not live). The refusal still
/// keys on those halves in order
/// for its error: hand-complete
/// before not-seated before
/// not-your-turn before the
/// illegal-action refusal, while
/// an admissible live action
/// never takes this refusal and
/// proceeds. The Hold'em module
/// calls this for its production
/// refusal decision at that
/// outer gate, so the decision
/// keys on the proved predicate
/// directly rather than leaving
/// the live action refusal as
/// the bare negated branch in
/// `apply`. It complements
/// [`live_action_is_admissible`],
/// which pins the admissible
/// half this predicate refines,
/// and [`config_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn live_action_refusal_is_chosen(live_action_admissible: bool) -> bool {
    !live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the live action refusal being
// chosen to exactly the live action not being admissible —
// chosen when the admissible half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn live_action_refusal_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == !live_action_admissible,
    {
        !live_action_admissible
    }
}

/// Whether the empty-options
/// refusal in the Hold'em
/// module's `legal_options`
/// entry is chosen: exactly
/// when the live legal-options
/// listing is not admissible
/// ([`live_legal_options_are_admissible`]
/// does not hold — the listing
/// is not admissible or the
/// turn is not live). An
/// admissible live listing
/// never takes this refusal
/// and proceeds to list the
/// seat's exact options, while
/// either half failing offers
/// the same empty options. The
/// Hold'em module calls this
/// for its production refusal
/// decision at that gate, so
/// the decision keys on the
/// proved predicate directly
/// rather than leaving the
/// empty-options refusal as
/// the bare negated branch in
/// `legal_options`. It
/// complements
/// [`live_legal_options_are_admissible`],
/// which pins the admissible
/// half this predicate
/// refines, and
/// [`live_action_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn live_legal_options_refusal_is_chosen(live_legal_options_admissible: bool) -> bool {
    !live_legal_options_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the empty-options refusal being
// chosen to exactly the live legal-options listing not being
// admissible — chosen when the admissible half does not
// hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn live_legal_options_refusal_is_chosen(live_legal_options_admissible: bool)
        -> (result: bool)
        ensures
            result == !live_legal_options_admissible,
    {
        !live_legal_options_admissible
    }
}

/// Whether a bad-seat winner
/// refusal in the Hold'em
/// module's `credits` winner
/// validation is chosen:
/// exactly when the winner's
/// seat is not valid. It heads
/// the inner precedence chain
/// inside the outer
/// [`winner_refusal_is_chosen`]
/// gate, so no earlier refusal
/// can pre-empt it and neither
/// later half can change it; a
/// valid seat never takes this
/// refusal and falls through to
/// the duplicate and
/// eligibility refusals. The
/// Hold'em module calls this
/// for its production refusal
/// decision at that gate, so
/// the decision keys on the
/// proved predicate directly
/// rather than leaving the
/// bad-seat refusal as the bare
/// negated branch in
/// `credits`. It complements
/// [`winner_is_admissible`],
/// which pins the admissible
/// halves this predicate
/// refines, and
/// [`winner_refusal_is_chosen`],
/// its outer sibling gate.
#[cfg(not(dekki_verus))]
pub fn winner_bad_seat_refusal_is_chosen(seat_valid: bool) -> bool {
    !seat_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the bad-seat winner refusal
// being chosen to exactly the seat not being valid —
// chosen when the seat half does not hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_bad_seat_refusal_is_chosen(seat_valid: bool)
        -> (result: bool)
        ensures
            result == !seat_valid,
    {
        !seat_valid
    }
}

/// Whether a duplicate-seat
/// winner refusal in the
/// Hold'em module's `credits`
/// winner validation is
/// chosen: exactly when the
/// winner's seat is valid and
/// the winner is a duplicate.
/// It sits inside the outer
/// [`winner_refusal_is_chosen`]
/// gate after the bad-seat
/// refusal, so an invalid seat
/// keeps its distinct error
/// and never takes this
/// refusal, while a valid
/// repeat is refused here and
/// a valid non-duplicate falls
/// through to the eligibility
/// refusal. The Hold'em module
/// calls this for its
/// production refusal decision
/// at that gate, so the
/// decision keys on the proved
/// predicate directly rather
/// than leaving the duplicate
/// refusal as the bare branch
/// in `credits`. It
/// complements
/// [`winner_is_admissible`],
/// which pins the admissible
/// halves this predicate
/// refines, and
/// [`winner_bad_seat_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn winner_duplicate_refusal_is_chosen(seat_valid: bool, is_duplicate: bool) -> bool {
    seat_valid && is_duplicate
}

// The verified definition: same executable body as above,
// plus the contract pinning the duplicate-seat winner
// refusal being chosen to exactly a valid seat that is a
// duplicate — chosen when both halves hold, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_duplicate_refusal_is_chosen(seat_valid: bool, is_duplicate: bool)
        -> (result: bool)
        ensures
            result == (seat_valid && is_duplicate),
    {
        seat_valid && is_duplicate
    }
}

/// Whether an ineligible
/// winner refusal in the
/// Hold'em module's `credits`
/// winner validation is
/// chosen: exactly when the
/// winner's seat is valid, the
/// winner is not a duplicate,
/// and the winner is not
/// eligible. It closes the
/// inner precedence chain
/// inside the outer
/// [`winner_refusal_is_chosen`]
/// gate, so an invalid seat or
/// a repeat keeps its distinct
/// earlier error and never
/// takes this refusal, while a
/// valid, non-duplicate,
/// ineligible winner is
/// refused here and an
/// eligible one is paid. The
/// Hold'em module calls this
/// for its production refusal
/// decision at that gate, so
/// the decision keys on the
/// proved predicate directly
/// rather than leaving the
/// ineligible refusal as the
/// bare fallback branch in
/// `credits`. It complements
/// [`winner_is_admissible`],
/// which pins the admissible
/// halves this predicate
/// refines, and
/// [`winner_duplicate_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn winner_ineligible_refusal_is_chosen(
    seat_valid: bool,
    is_duplicate: bool,
    is_eligible: bool,
) -> bool {
    seat_valid && !is_duplicate && !is_eligible
}

// The verified definition: same executable body as above,
// plus the contract pinning the ineligible winner refusal
// being chosen to exactly a valid, non-duplicate winner
// that is not eligible — chosen when the seat and
// non-duplicate halves hold and the eligibility half
// does not, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_ineligible_refusal_is_chosen(
        seat_valid: bool,
        is_duplicate: bool,
        is_eligible: bool,
    )
        -> (result: bool)
        ensures
            result == (seat_valid && !is_duplicate && !is_eligible),
    {
        seat_valid && !is_duplicate && !is_eligible
    }
}

/// Whether a bad-seat
/// decompose-entry refusal in
/// the Hold'em module's
/// `decompose` entry validation
/// is chosen: exactly when the
/// entry's seat is not seated.
/// It heads the inner
/// precedence chain inside the
/// outer
/// [`decompose_entry_refusal_is_chosen`]
/// gate at all three entry
/// gates (contribution,
/// folded, and rank), so no
/// earlier refusal can
/// pre-empt it and the
/// duplicate half cannot change
/// it; a seated entry never
/// takes this refusal and falls
/// through to the duplicate
/// refusal. The Hold'em module
/// calls this for its
/// production refusal decision
/// at those gates, so the
/// decision keys on the proved
/// predicate directly rather
/// than leaving the bad-seat
/// refusal as the bare negated
/// branch in `decompose`. It
/// complements
/// [`decompose_entry_is_admissible`],
/// which pins the admissible
/// halves this predicate
/// refines, and
/// [`decompose_entry_refusal_is_chosen`],
/// its outer sibling gate.
#[cfg(not(dekki_verus))]
pub fn decompose_entry_bad_seat_refusal_is_chosen(seated: bool) -> bool {
    !seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the bad-seat decompose-entry
// refusal being chosen to exactly the seat not being
// seated — chosen when the seated half does not hold, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn decompose_entry_bad_seat_refusal_is_chosen(seated: bool)
        -> (result: bool)
        ensures
            result == !seated,
    {
        !seated
    }
}

/// Whether a duplicate-seat
/// decompose-entry refusal in
/// the Hold'em module's
/// `decompose` entry validation
/// is chosen: exactly when the
/// entry's seat is seated and
/// the entry is a duplicate.
/// It sits inside the outer
/// [`decompose_entry_refusal_is_chosen`]
/// gate after the bad-seat
/// refusal at all three entry
/// gates (contribution,
/// folded, and rank), so an
/// unseated entry keeps its
/// distinct error and never
/// takes this refusal, while a
/// seated repeat is refused
/// here and a seated
/// non-duplicate is recorded.
/// The Hold'em module calls
/// this for its production
/// refusal decision at those
/// gates, so the decision keys
/// on the proved predicate
/// directly rather than
/// leaving the duplicate
/// refusal as the bare branch
/// in `decompose`. It
/// complements
/// [`decompose_entry_is_admissible`],
/// which pins the admissible
/// halves this predicate
/// refines, and
/// [`decompose_entry_bad_seat_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn decompose_entry_duplicate_refusal_is_chosen(seated: bool, is_duplicate: bool) -> bool {
    seated && is_duplicate
}

// The verified definition: same executable body as above,
// plus the contract pinning the duplicate-seat
// decompose-entry refusal being chosen to exactly a
// seated entry that is a duplicate — chosen when both
// halves hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn decompose_entry_duplicate_refusal_is_chosen(seated: bool, is_duplicate: bool)
        -> (result: bool)
        ensures
            result == (seated && is_duplicate),
    {
        seated && is_duplicate
    }
}

/// Whether a bad-seat
/// refund-pot refusal in the
/// Hold'em module's `credits`
/// refund-pot validation is
/// chosen: exactly when the
/// refund payee's seat is not
/// valid. It heads the inner
/// precedence chain inside the
/// outer
/// [`refund_pot_refusal_is_chosen`]
/// gate, so no earlier refusal
/// can pre-empt it and the
/// winners half cannot change
/// it; a valid payee never
/// takes this refusal and falls
/// through to the
/// refund-with-winners refusal.
/// The Hold'em module calls
/// this for its production
/// refusal decision at that
/// gate, so the decision keys
/// on the proved predicate
/// directly rather than leaving
/// the bad-seat refusal as the
/// bare negated branch in
/// `credits`. It complements
/// [`refund_pot_is_admissible`],
/// which pins the admissible
/// halves this predicate
/// refines, and
/// [`refund_pot_refusal_is_chosen`],
/// its outer sibling gate.
#[cfg(not(dekki_verus))]
pub fn refund_pot_bad_seat_refusal_is_chosen(payee_valid: bool) -> bool {
    !payee_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the bad-seat refund-pot
// refusal being chosen to exactly the payee seat not
// being valid — chosen when the payee-valid half does
// not hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn refund_pot_bad_seat_refusal_is_chosen(payee_valid: bool)
        -> (result: bool)
        ensures
            result == !payee_valid,
    {
        !payee_valid
    }
}

/// Whether a
/// refund-with-winners refusal
/// in the Hold'em module's
/// `credits` refund-pot
/// validation is chosen:
/// exactly when the refund
/// payee's seat is valid and
/// winners are also named. It
/// sits inside the outer
/// [`refund_pot_refusal_is_chosen`]
/// gate after the bad-seat
/// refusal, so an invalid
/// payee keeps its distinct
/// error and never takes this
/// refusal, while a valid payee
/// with winners named is
/// refused here and a valid
/// payee with no winners is
/// paid. The Hold'em module
/// calls this for its
/// production refusal decision
/// at that gate, so the
/// decision keys on the proved
/// predicate directly rather
/// than leaving the
/// refund-with-winners refusal
/// as the bare branch in
/// `credits`. It complements
/// [`refund_pot_is_admissible`],
/// which pins the admissible
/// halves this predicate
/// refines, and
/// [`refund_pot_bad_seat_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub fn refund_pot_with_winners_refusal_is_chosen(payee_valid: bool, has_winners: bool) -> bool {
    payee_valid && has_winners
}

// The verified definition: same executable body as above,
// plus the contract pinning the refund-with-winners
// refusal being chosen to exactly a valid payee with
// winners named — chosen when both halves hold, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn refund_pot_with_winners_refusal_is_chosen(payee_valid: bool, has_winners: bool)
        -> (result: bool)
        ensures
            result == (payee_valid && has_winners),
    {
        payee_valid && has_winners
    }
}

/// Whether a config refusal in the
/// Hold'em module's
/// `Config::validate` is the
/// invalid-blinds refusal:
/// exactly when the blinds are
/// not valid
/// ([`blinds_are_valid`] fails).
/// It heads the inner precedence
/// chain inside the outer
/// [`config_refusal_is_chosen`]
/// gate, so no earlier refusal
/// can pre-empt it and the
/// starting-stack half cannot
/// change it; valid blinds never
/// take this refusal and fall
/// through to the
/// invalid-starting-stack
/// refusal. The Hold'em module
/// calls this for its production
/// refusal decision at that
/// gate, so the decision keys
/// on the proved predicate
/// directly rather than leaving
/// the invalid-blinds refusal
/// as the bare trailing `else`
/// in `Config::validate`. It
/// complements
/// [`config_is_valid`], which
/// pins the admissible halves
/// this predicate refines, and
/// [`invalid_starting_stack_refusal_is_chosen`],
/// its sibling refusal gate.
#[cfg(not(dekki_verus))]
pub const fn config_invalid_blinds_refusal_is_chosen(blinds_ok: bool) -> bool {
    !blinds_ok
}

// The verified definition: same executable body as above,
// plus the contract pinning the invalid-blinds config
// refusal being chosen to exactly the blinds not being
// valid — chosen when the blinds-valid half does not
// hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn config_invalid_blinds_refusal_is_chosen(blinds_ok: bool)
        -> (result: bool)
        ensures
            result == !blinds_ok,
    {
        !blinds_ok
    }
}

/// Whether a showdown contender is
/// dropped before ranking in the
/// Hold'em module's
/// `evaluate_showdown`: exactly
/// when the contender is not
/// rankable — not admissible
/// ([`contender_is_admissible`]
/// fails: unseated or a duplicate)
/// or without hole cards
/// ([`seat_has_hole_cards`]
/// fails). Only an admissible
/// contender with hole cards is
/// ranked; every other shape is
/// dropped, so a degenerate
/// contender is never evaluated
/// or asked to reveal. The
/// Hold'em module calls this for
/// its production drop decision,
/// so the decision keys on the
/// proved predicate directly
/// rather than the bare negation
/// of [`contender_is_rankable`],
/// whose admissible halves this
/// predicate complements. The
/// hole-card half still
/// short-circuits on the
/// admissible half at the call
/// site, so its scan runs only
/// for an admissible contender.
#[cfg(not(dekki_verus))]
pub const fn contender_drop_is_chosen(admissible: bool, has_hole_cards: bool) -> bool {
    !(admissible && has_hole_cards)
}

// The verified definition: same executable body as above,
// plus the contract pinning the showdown contender drop
// being chosen to exactly the contender not being
// rankable — chosen when either half fails, and never
// when both hold.
#[cfg(dekki_verus)]
verus! {
    pub fn contender_drop_is_chosen(admissible: bool, has_hole_cards: bool)
        -> (result: bool)
        ensures
            result == !(admissible && has_hole_cards),
    {
        !(admissible && has_hole_cards)
    }
}

/// Whether the empty showdown
/// result is chosen in the
/// Hold'em module's
/// `evaluate_showdown`: exactly
/// when no contender was ranked
/// ([`has_ranked_contender`]
/// fails), so there is no first
/// shower to search for
/// clockwise and the result is
/// empty. With at least one
/// ranked contender the empty
/// result is never chosen and
/// show order and reveal proceed
/// exactly as before. The
/// Hold'em module calls this for
/// its production empty-result
/// decision, so the decision
/// keys on the proved predicate
/// directly rather than the bare
/// negation of
/// [`has_ranked_contender`],
/// whose any-ranked half this
/// predicate complements.
#[cfg(not(dekki_verus))]
pub const fn empty_showdown_is_chosen(has_ranked_contender: bool) -> bool {
    !has_ranked_contender
}

// The verified definition: same executable body as above,
// plus the contract pinning the empty showdown result
// being chosen to exactly no contender being ranked —
// chosen when the any-ranked half does not hold, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn empty_showdown_is_chosen(has_ranked_contender: bool)
        -> (result: bool)
        ensures
            result == !has_ranked_contender,
    {
        !has_ranked_contender
    }
}

/// Whether the clockwise
/// first-shower search continues
/// in the Hold'em module's
/// `evaluate_showdown`: exactly
/// when the seat under the scan
/// is not a listed contender
/// ([`seat_is_listed_contender`]
/// fails), so the search steps
/// clockwise to the next seat.
/// At the first listed contender
/// the search is never continued
/// and that seat shows first,
/// exactly as before. The
/// Hold'em module calls this for
/// its production search
/// continuation decision, so the
/// decision keys on the proved
/// predicate directly rather
/// than the bare negation of
/// [`seat_is_listed_contender`],
/// whose listed half this
/// predicate complements.
#[cfg(not(dekki_verus))]
pub const fn first_shower_search_is_chosen(is_listed_contender: bool) -> bool {
    !is_listed_contender
}

// The verified definition: same executable body as above,
// plus the contract pinning the clockwise first-shower
// search continuing to exactly the scanned seat not being
// a listed contender — continued when the listed half
// does not hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn first_shower_search_is_chosen(is_listed_contender: bool)
        -> (result: bool)
        ensures
            result == !is_listed_contender,
    {
        !is_listed_contender
    }
}

/// Whether a seat in show order
/// is dropped from the reveal
/// loop in the Hold'em module's
/// `evaluate_showdown`: exactly
/// when the seat has no ranked
/// entry ([`seat_is_ranked`]
/// fails), so it has no rank to
/// reveal or muck on. A ranked
/// seat is never dropped and
/// goes on to the reveal
/// decision, exactly as before.
/// The Hold'em module calls this
/// for its production show-seat
/// drop decision, so the
/// decision keys on the proved
/// predicate directly rather
/// than the bare negation of
/// [`seat_is_ranked`], whose
/// ranked half this predicate
/// complements.
#[cfg(not(dekki_verus))]
pub const fn show_seat_drop_is_chosen(is_ranked: bool) -> bool {
    !is_ranked
}

// The verified definition: same executable body as above,
// plus the contract pinning the show-seat drop to exactly
// the seat having no ranked entry — dropped when the
// ranked half does not hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn show_seat_drop_is_chosen(is_ranked: bool)
        -> (result: bool)
        ensures
            result == !is_ranked,
    {
        !is_ranked
    }
}

/// Whether a contender's hand is
/// mucked in the reveal loop of
/// the Hold'em module's
/// `evaluate_showdown`: exactly
/// when the hand need not reveal
/// ([`hand_must_reveal`] fails:
/// not all-in, not first to show,
/// and strictly worse than the
/// best hand shown so far), so it
/// stays hidden. A hand that must
/// reveal is never mucked and is
/// shown instead, exactly as
/// before. The Hold'em module
/// calls this for its production
/// muck decision, so the decision
/// keys on the proved predicate
/// directly rather than the bare
/// trailing `else` of
/// `hand_must_reveal`, whose
/// reveal half this predicate
/// complements.
#[cfg(not(dekki_verus))]
pub const fn hand_muck_is_chosen(must_reveal: bool) -> bool {
    !must_reveal
}

// The verified definition: same executable body as above,
// plus the contract pinning the hand muck to exactly the
// hand not having to reveal — mucked when the reveal half
// does not hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn hand_muck_is_chosen(must_reveal: bool)
        -> (result: bool)
        ensures
            result == !must_reveal,
    {
        !must_reveal
    }
}

/// Whether the clockwise
/// show-order scan in the
/// Hold'em module's `show_order`
/// continues: exactly when the
/// show order is not yet
/// complete ([`show_order_is_complete`]
/// fails), so the scan steps
/// clockwise to the next seat.
/// Once every contender is
/// ordered the scan is never
/// continued and the order is
/// final, exactly as before.
/// The Hold'em module calls this
/// for its production show-order
/// scan continuation decision, so
/// the decision keys on the
/// proved predicate directly
/// rather than the bare negation
/// of [`show_order_is_complete`],
/// whose complete half this
/// predicate complements.
#[cfg(not(dekki_verus))]
pub const fn show_order_scan_is_chosen(is_complete: bool) -> bool {
    !is_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the clockwise show-order scan
// continuing to exactly the show order not yet being
// complete — continued when the complete half does not
// hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn show_order_scan_is_chosen(is_complete: bool)
        -> (result: bool)
        ensures
            result == !is_complete,
    {
        !is_complete
    }
}

/// Whether the empty decomposition
/// result is chosen in the
/// Hold'em module's `decompose`:
/// exactly when no distinct
/// positive contribution level
/// remains ([`has_contribution_level`]
/// fails), so every contribution
/// was zero and there are no
/// chips to slice into main or
/// side pots. With at least one
/// level the empty result is
/// never chosen and the
/// run-merging loop proceeds
/// exactly as before. The
/// Hold'em module calls this for
/// its production empty-result
/// decision, so the decision
/// keys on the proved predicate
/// directly rather than the bare
/// negation of
/// [`has_contribution_level`],
/// whose any-level half this
/// predicate complements.
#[cfg(not(dekki_verus))]
pub const fn empty_decompose_is_chosen(has_level: bool) -> bool {
    !has_level
}

// The verified definition: same executable body as above,
// plus the contract pinning the empty decomposition result
// being chosen to exactly no distinct positive contribution
// level remaining — chosen when the any-level half does
// not hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn empty_decompose_is_chosen(has_level: bool)
        -> (result: bool)
        ensures
            result == !has_level,
    {
        !has_level
    }
}

/// Whether the empty credit
/// result is chosen in the
/// Hold'em module's `add_credit`:
/// exactly when the credit holds
/// no chips ([`pot_holds_chips`]
/// fails), so a zero credit is
/// omitted from the totals and
/// no seat is listed with a zero
/// award. With a positive credit
/// the empty result is never
/// chosen and accumulation
/// proceeds exactly as before.
/// The Hold'em module calls this
/// for its production
/// zero-credit omission decision,
/// so the decision keys on the
/// proved predicate directly
/// rather than the bare negation
/// of [`pot_holds_chips`], whose
/// positive-amount half this
/// predicate complements.
#[cfg(not(dekki_verus))]
pub const fn empty_credit_is_chosen(holds_chips: bool) -> bool {
    !holds_chips
}

// The verified definition: same executable body as above,
// plus the contract pinning the empty credit result
// being chosen to exactly the credit holding no chips
// — chosen when the holds-chips half does not
// hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn empty_credit_is_chosen(holds_chips: bool)
        -> (result: bool)
        ensures
            result == !holds_chips,
    {
        !holds_chips
    }
}

/// Whether the new-run branch
/// is chosen in the Hold'em
/// module's `decompose`:
/// exactly when the segment
/// does not merge into the
/// open run
/// ([`segment_merges_into_run`]
/// fails), so the open run is
/// flushed (when open) and
/// reset and the segment
/// starts a new run. When the
/// segment merges, the new-run
/// branch is never chosen and
/// the run continues exactly
/// as before. The Hold'em
/// module calls this for its
/// production flush/reset
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare negation of
/// [`segment_merges_into_run`],
/// whose merging half this
/// predicate complements.
#[cfg(not(dekki_verus))]
pub const fn segment_starts_new_run_is_chosen(segment_merges: bool) -> bool {
    !segment_merges
}

// The verified definition: same executable body as above,
// plus the contract pinning the new-run branch being
// chosen to exactly the segment not merging into the
// open run — chosen when the merges half does not
// hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn segment_starts_new_run_is_chosen(segment_merges: bool)
        -> (result: bool)
        ensures
            result == !segment_merges,
    {
        !segment_merges
    }
}

/// Whether the last-kept-level
/// update is chosen in the
/// Hold'em module's `decompose`:
/// exactly when the level is
/// kept ([`is_new_level`]
/// accepts it), so the level is
/// recorded as the last kept
/// one for the next level's
/// comparison. When the level
/// is dropped, the update is
/// never chosen and the last
/// kept level stays exactly as
/// before. The Hold'em module
/// calls this for its
/// production last-kept update
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare keep flag
/// from [`is_new_level`], whose
/// acceptance this predicate
/// carries through.
#[cfg(not(dekki_verus))]
pub const fn last_kept_update_is_chosen(level_is_kept: bool) -> bool {
    level_is_kept
}

// The verified definition: same executable body as above,
// plus the contract pinning the last-kept update being
// chosen to exactly the level being kept — chosen when
// the kept half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn last_kept_update_is_chosen(level_is_kept: bool)
        -> (result: bool)
        ensures
            result == level_is_kept,
    {
        level_is_kept
    }
}

/// Whether the final run flush
/// is chosen in the Hold'em
/// module's `decompose`:
/// exactly when the run is
/// open ([`has_run_contributor`]
/// accepts it), so the last
/// run of contribution levels
/// is finished into a pot
/// layer after the level loop.
/// When no run is open, the
/// flush is never chosen and
/// no layer is built from
/// nothing. The Hold'em module
/// calls this for its
/// production final-flush
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare open flag
/// from [`has_run_contributor`],
/// whose acceptance this
/// predicate carries through.
#[cfg(not(dekki_verus))]
pub const fn final_run_flush_is_chosen(run_is_open: bool) -> bool {
    run_is_open
}

// The verified definition: same executable body as above,
// plus the contract pinning the final run flush being
// chosen to exactly the run being open — chosen when
// the open half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn final_run_flush_is_chosen(run_is_open: bool)
        -> (result: bool)
        ensures
            result == run_is_open,
    {
        run_is_open
    }
}

/// Whether the hand reveal branch
/// is chosen in the Hold'em
/// module's `evaluate_showdown`:
/// exactly when the hand must
/// reveal ([`hand_must_reveal`]
/// accepts it: all-in, first to
/// show, or beating/tying the
/// best hand shown so far), so
/// the seat is shown and folds
/// into the best shown. When
/// the hand need not reveal,
/// the reveal branch is never
/// chosen and the hand mucks
/// exactly as before. The
/// Hold'em module calls this
/// for its production reveal
/// decision, so the decision
/// keys on the proved predicate
/// directly rather than the bare
/// flag from [`hand_must_reveal`],
/// whose acceptance this
/// predicate carries through and
/// whose muck complement is
/// [`hand_muck_is_chosen`].
#[cfg(not(dekki_verus))]
pub const fn hand_reveal_is_chosen(must_reveal: bool) -> bool {
    must_reveal
}

// The verified definition: same executable body as above,
// plus the contract pinning the hand reveal branch being
// chosen to exactly the hand having to reveal — chosen
// when the must-reveal half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn hand_reveal_is_chosen(must_reveal: bool)
        -> (result: bool)
        ensures
            result == must_reveal,
    {
        must_reveal
    }
}

/// Whether the street-close branch
/// is chosen in the Hold'em
/// module's `apply`: exactly when
/// the street is ready to close
/// ([`street_ready_to_close`]
/// accepts it: one contender
/// left, or nobody needs to
/// act), so the street closes
/// and runs out or settles.
/// When the street is not ready,
/// the close branch is never
/// chosen and the turn advances
/// exactly as before. The
/// Hold'em module calls this
/// for its production
/// street-close decision, so the
/// decision keys on the proved
/// predicate directly rather
/// than the bare flag from
/// `street_ready`, whose
/// acceptance this predicate
/// carries through.
#[cfg(not(dekki_verus))]
pub const fn street_close_is_chosen(street_ready: bool) -> bool {
    street_ready
}

// The verified definition: same executable body as above,
// plus the contract pinning the street-close branch being
// chosen to exactly the street being ready to close —
// chosen when the ready half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn street_close_is_chosen(street_ready: bool)
        -> (result: bool)
        ensures
            result == street_ready,
    {
        street_ready
    }
}

/// Whether the top-seat update
/// branch is chosen in the
/// Hold'em module's
/// `uncalled_excess` scan:
/// exactly when the seat's bet
/// is a new top
/// ([`uncalled_scan_step`]
/// reports it above the running
/// top), so that seat becomes
/// the recorded holder of the
/// top street bet. When the bet
/// is not a new top, the update
/// branch is never chosen and
/// the previously recorded top
/// seat stands exactly as
/// before. The Hold'em module
/// calls this for its production
/// top-seat update decision, so
/// the decision keys on the
/// proved predicate directly
/// rather than the bare flag
/// from `uncalled_scan_step`,
/// whose acceptance this
/// predicate carries through.
#[cfg(not(dekki_verus))]
pub const fn top_seat_update_is_chosen(is_new_top: bool) -> bool {
    is_new_top
}

// The verified definition: same executable body as above,
// plus the contract pinning the top-seat update branch
// being chosen to exactly the bet being a new top —
// chosen when the new-top half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn top_seat_update_is_chosen(is_new_top: bool)
        -> (result: bool)
        ensures
            result == is_new_top,
    {
        is_new_top
    }
}

/// Whether the uncalled-excess
/// return branch is chosen in
/// the Hold'em module's
/// `close_streets`: exactly
/// when the street scan
/// ([`uncalled_excess_amount`]
/// via `uncalled_excess`)
/// reports an excess to
/// return, so that excess is
/// credited back to its owner
/// before anything else at
/// street close. When no
/// excess is reported, the
/// return branch is never
/// chosen and every stack and
/// contribution stands exactly
/// as before. The Hold'em
/// module calls this for its
/// production excess-return
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare presence of
/// the scan result, whose
/// acceptance this predicate
/// carries through.
#[cfg(not(dekki_verus))]
pub const fn excess_return_is_chosen(has_excess: bool) -> bool {
    has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the excess-return branch
// being chosen to exactly an excess being reported —
// chosen when the has-excess half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_return_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == has_excess,
    {
        has_excess
    }
}

/// Whether the refund-credit
/// branch is chosen in the
/// Hold'em module's `credits`:
/// exactly when the pot names
/// a refund seat
/// (`refund_to`), so that seat
/// is credited the whole pot
/// amount instead of the pot
/// being split among winners.
/// When no refund seat is
/// named, the refund branch is
/// never chosen and the pot
/// proceeds to winner
/// validation and splitting
/// exactly as before. The
/// Hold'em module calls this
/// for its production
/// refund-credit decision, so
/// the decision keys on the
/// proved predicate directly
/// rather than the bare
/// presence of `refund_to`,
/// whose acceptance this
/// predicate carries through.
#[cfg(not(dekki_verus))]
pub const fn refund_credit_is_chosen(has_refund_seat: bool) -> bool {
    has_refund_seat
}

// The verified definition: same executable body as above,
// plus the contract pinning the refund-credit branch
// being chosen to exactly a refund seat being named —
// chosen when the has-refund-seat half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn refund_credit_is_chosen(has_refund_seat: bool)
        -> (result: bool)
        ensures
            result == has_refund_seat,
    {
        has_refund_seat
    }
}

/// Whether the hole-card
/// evaluation branch is chosen
/// in the Hold'em module's
/// showdown ranking: exactly
/// when a hole-card entry is
/// present for the contender,
/// so that entry's cards are
/// evaluated and ranked. When
/// no hole-card entry is
/// present, evaluation is
/// never chosen and the
/// contender is passed over
/// exactly as before. The
/// Hold'em module calls this
/// for its production
/// hole-card evaluation
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare presence of
/// the hole-card entry, whose
/// acceptance this predicate
/// carries through.
#[cfg(not(dekki_verus))]
pub const fn hole_card_evaluation_is_chosen(has_hole_entry: bool) -> bool {
    has_hole_entry
}

// The verified definition: same executable body as above,
// plus the contract pinning the hole-card evaluation
// branch being chosen to exactly a hole-card entry being
// present — chosen when the has-hole-entry half holds,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn hole_card_evaluation_is_chosen(has_hole_entry: bool)
        -> (result: bool)
        ensures
            result == has_hole_entry,
    {
        has_hole_entry
    }
}

/// Whether the ranked-entry
/// reveal branch is chosen
/// in the Hold'em module's
/// showdown reveal loop:
/// exactly when a rank entry
/// is present for the seat in
/// show order, so that seat
/// proceeds to the reveal/muck
/// decision. When no rank
/// entry is present, the
/// branch is never chosen and
/// the seat is passed over
/// exactly as before. The
/// Hold'em module calls this
/// for its production
/// ranked-entry reveal
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare presence of
/// the rank entry, whose
/// acceptance this predicate
/// carries through.
#[cfg(not(dekki_verus))]
pub const fn ranked_seat_reveal_is_chosen(has_rank_entry: bool) -> bool {
    has_rank_entry
}

// The verified definition: same executable body as above,
// plus the contract pinning the ranked-entry reveal
// branch being chosen to exactly a rank entry being
// present — chosen when the has-rank-entry half holds,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn ranked_seat_reveal_is_chosen(has_rank_entry: bool)
        -> (result: bool)
        ensures
            result == has_rank_entry,
    {
        has_rank_entry
    }
}

/// Whether the wager-ceiling
/// computation branch is
/// chosen in the Hold'em
/// module's wager check:
/// exactly when a wager may
/// be offered to the seat, so
/// the ceiling is computed
/// (and its overflow refusal
/// can fire) before the
/// target guard. When no
/// wager may be offered, the
/// branch is never chosen and
/// no ceiling is computed
/// exactly as before. The
/// Hold'em module calls this
/// for its production
/// wager-ceiling decision, so
/// the decision keys on the
/// proved predicate directly
/// rather than the bare
/// may-be-offered flag, whose
/// acceptance this predicate
/// carries through.
#[cfg(not(dekki_verus))]
pub const fn wager_ceiling_is_chosen(may_be_offered: bool) -> bool {
    may_be_offered
}

// The verified definition: same executable body as above,
// plus the contract pinning the wager-ceiling computation
// branch being chosen to exactly a wager may be offered —
// chosen when the may-be-offered half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_ceiling_is_chosen(may_be_offered: bool)
        -> (result: bool)
        ensures
            result == may_be_offered,
    {
        may_be_offered
    }
}

/// Whether the wager-range
/// computation branch is
/// chosen in the Hold'em
/// module's legal options:
/// exactly when a wager may
/// be offered to the seat, so
/// the offered range is
/// computed from the street
/// bet, stack, current bet,
/// and last full raise. When
/// no wager may be offered,
/// the branch is never chosen
/// and no range is offered
/// exactly as before. The
/// Hold'em module calls this
/// for its production
/// wager-range decision, so
/// the decision keys on the
/// proved predicate directly
/// rather than the bare
/// may-be-offered flag, whose
/// acceptance this predicate
/// carries through.
#[cfg(not(dekki_verus))]
pub const fn wager_range_is_chosen(may_be_offered: bool) -> bool {
    may_be_offered
}

// The verified definition: same executable body as above,
// plus the contract pinning the wager-range computation
// branch being chosen to exactly a wager may be offered —
// chosen when the may-be-offered half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_range_is_chosen(may_be_offered: bool)
        -> (result: bool)
        ensures
            result == may_be_offered,
    {
        may_be_offered
    }
}

/// Whether the fold-win
/// settlement branch is
/// chosen in the Hold'em
/// module's street close:
/// exactly when the street
/// close is a fold win (one
/// contender left), so the
/// sole contender is settled
/// the whole pot. When more
/// than one contender
/// remains, the branch is
/// never chosen and the
/// street resets or goes to
/// showdown exactly as
/// before. The Hold'em
/// module calls this for its
/// production fold-win
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare is-fold-win
/// flag, whose acceptance
/// this predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn fold_win_is_chosen(is_fold_win: bool) -> bool {
    is_fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the fold-win settlement
// branch being chosen to exactly a fold win — chosen
// when the is-fold-win half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_is_chosen(is_fold_win: bool)
        -> (result: bool)
        ensures
            result == is_fold_win,
    {
        is_fold_win
    }
}

/// Whether the river-close
/// showdown branch is
/// chosen in the Hold'em
/// module's street close:
/// exactly when the closing
/// street is the river, so
/// the hand goes to showdown
/// instead of advancing.
/// When an earlier street
/// closes, the branch is
/// never chosen and the
/// next street is dealt
/// exactly as before. The
/// Hold'em module calls this
/// for its production
/// river-showdown decision,
/// so the decision keys on
/// the proved predicate
/// directly rather than the
/// bare street-is-river flag,
/// whose acceptance this
/// predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn river_showdown_is_chosen(is_river: bool) -> bool {
    is_river
}

// The verified definition: same executable body as above,
// plus the contract pinning the river-close showdown
// branch being chosen to exactly a river close — chosen
// when the street-is-river half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn river_showdown_is_chosen(is_river: bool)
        -> (result: bool)
        ensures
            result == is_river,
    {
        is_river
    }
}

/// Whether the betting
/// resumption branch is
/// chosen in the Hold'em
/// module's street close:
/// exactly when betting
/// resumes on the newly
/// dealt street, so the
/// turn is seated and the
/// hand waits for action
/// instead of running out.
/// When betting does not
/// resume, the branch is
/// never chosen and the
/// all-in runout closes the
/// street at once exactly
/// as before. The Hold'em
/// module calls this for
/// its production
/// betting-resumption
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare betting-resumes
/// flag, whose acceptance
/// this predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn betting_resumption_is_chosen(resumes: bool) -> bool {
    resumes
}

// The verified definition: same executable body as above,
// plus the contract pinning the betting-resumption branch
// being chosen to exactly betting resuming — chosen when
// the betting-resumes half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn betting_resumption_is_chosen(resumes: bool)
        -> (result: bool)
        ensures
            result == resumes,
    {
        resumes
    }
}

/// Whether the river
/// aggressor recording
/// branch is chosen in
/// the Hold'em module's
/// wager application:
/// exactly when the wager
/// is on the river, so
/// the seat is recorded
/// as the river aggressor
/// for the showdown
/// reveal order. When
/// the wager is on an
/// earlier street, the
/// branch is never chosen
/// and the river
/// aggressor stays
/// exactly as before.
/// The Hold'em module
/// calls this for its
/// production
/// river-aggressor
/// recording decision, so
/// the decision keys on
/// the proved predicate
/// directly rather than
/// the bare street-is-river
/// flag, whose acceptance
/// this predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn river_aggressor_record_is_chosen(is_river: bool) -> bool {
    is_river
}

// The verified definition: same executable body as above,
// plus the contract pinning the river-aggressor recording
// branch being chosen to exactly the wager being on the
// river — chosen when the street-is-river half holds, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn river_aggressor_record_is_chosen(is_river: bool)
        -> (result: bool)
        ensures
            result == is_river,
    {
        is_river
    }
}

/// Whether the virtual
/// excess-return branch
/// is chosen in the
/// Hold'em module's
/// mid-hand pot view:
/// exactly when the
/// return is admissible
/// (an uncalled excess
/// is present and its
/// owner is a
/// contributor), so the
/// excess is virtually
/// returned before the
/// pots are decomposed.
/// When the return is
/// not admissible, the
/// branch is never
/// chosen and every
/// contribution stays
/// exactly as before.
/// The Hold'em module
/// calls this for its
/// production virtual
/// excess-return
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare
/// excess-return-is-admissible
/// flag, whose
/// acceptance this
/// predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn excess_virtual_return_is_chosen(admissible: bool) -> bool {
    admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the virtual excess-return
// branch being chosen to exactly the return being
// admissible — chosen when the admissibility half holds,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_virtual_return_is_chosen(admissible: bool)
        -> (result: bool)
        ensures
            result == admissible,
    {
        admissible
    }
}

/// Whether the
/// decomposition branch
/// is chosen in the
/// Hold'em module's
/// mid-hand pot view:
/// exactly when the
/// contributions
/// decomposed, so the
/// decomposed pots are
/// returned with their
/// winners cleared.
/// When the
/// decomposition
/// refused, the branch
/// is never chosen and
/// the view stays empty.
/// The Hold'em module
/// calls this for its
/// production
/// decomposition
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare success of
/// the decomposition,
/// whose acceptance this
/// predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn current_pots_decomposition_is_chosen(decomposed: bool) -> bool {
    decomposed
}

// The verified definition: same executable body as above,
// plus the contract pinning the decomposition branch
// being chosen to exactly the decomposition succeeding —
// chosen when the decomposition half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn current_pots_decomposition_is_chosen(decomposed: bool)
        -> (result: bool)
        ensures
            result == decomposed,
    {
        decomposed
    }
}

/// Whether the
/// heads-up first-actor
/// branch is chosen at
/// the Hold'em deal:
/// exactly when the hand
/// is heads-up, so
/// preflop action starts
/// with the button. When
/// the hand is not
/// heads-up, the branch
/// is never chosen and
/// action starts with
/// the first active seat
/// clockwise from the
/// big blind. The
/// Hold'em module calls
/// this for its
/// production
/// first-actor
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare heads-up
/// flag, whose
/// acceptance this
/// predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn heads_up_first_actor_is_chosen(is_heads_up: bool) -> bool {
    is_heads_up
}

// The verified definition: same executable body as above,
// plus the contract pinning the heads-up first-actor
// branch being chosen to exactly the hand being heads-up —
// chosen when the heads-up half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn heads_up_first_actor_is_chosen(is_heads_up: bool)
        -> (result: bool)
        ensures
            result == is_heads_up,
    {
        is_heads_up
    }
}

/// Whether the heads-up
/// blind-seats branch is
/// chosen at the Hold'em
/// deal: exactly when the
/// hand is heads-up, so
/// the button posts the
/// small blind and the
/// other eligible seat
/// posts the big blind.
/// When the hand is not
/// heads-up, the branch
/// is never chosen and
/// the blinds go to the
/// next two eligible
/// seats clockwise from
/// the button. The
/// Hold'em module calls
/// this for its
/// production blind-seat
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare heads-up
/// flag, whose
/// acceptance this
/// predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn heads_up_blind_seats_is_chosen(is_heads_up: bool) -> bool {
    is_heads_up
}

// The verified definition: same executable body as above,
// plus the contract pinning the heads-up blind-seats
// branch being chosen to exactly the hand being heads-up —
// chosen when the heads-up half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn heads_up_blind_seats_is_chosen(is_heads_up: bool)
        -> (result: bool)
        ensures
            result == is_heads_up,
    {
        is_heads_up
    }
}

/// Whether the absent-turn
/// runout branch is chosen
/// at the Hold'em deal:
/// exactly when the turn is
/// absent, so everyone is
/// all-in from the blinds
/// and the hand runs out at
/// once. When a seat holds
/// the turn, the branch is
/// never chosen and betting
/// proceeds with that seat.
/// The Hold'em module calls
/// this for its production
/// deal-runout decision, so
/// the decision keys on the
/// proved predicate
/// directly rather than the
/// bare absent-turn flag,
/// whose acceptance this
/// predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn absent_turn_runout_is_chosen(is_absent: bool) -> bool {
    is_absent
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent-turn runout branch
// being chosen to exactly the turn being absent — chosen
// when the absent half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn absent_turn_runout_is_chosen(is_absent: bool)
        -> (result: bool)
        ensures
            result == is_absent,
    {
        is_absent
    }
}

/// Whether the candidate-seat
/// return branch is chosen
/// in the Hold'em clockwise
/// turn search: exactly when
/// the seat under inspection
/// is a candidate, so that
/// seat is returned as the
/// next turn. When the seat
/// is not a candidate, the
/// branch is never chosen
/// and the search moves on
/// clockwise. The Hold'em
/// module calls this for its
/// production turn-search
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare candidate
/// flag, whose acceptance
/// this predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn candidate_seat_return_is_chosen(is_candidate: bool) -> bool {
    is_candidate
}

// The verified definition: same executable body as above,
// plus the contract pinning the candidate-seat return
// branch being chosen to exactly the seat being a
// candidate — chosen when the candidate half holds, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn candidate_seat_return_is_chosen(is_candidate: bool)
        -> (result: bool)
        ensures
            result == is_candidate,
    {
        is_candidate
    }
}

/// Whether the listed-eligible
/// seat return branch is chosen
/// in the Hold'em next-eligible
/// clockwise search: exactly
/// when the seat under
/// inspection is listed among
/// the eligible seats, so that
/// seat is returned as the next
/// eligible seat. When the seat
/// is not listed eligible, the
/// branch is never chosen and
/// the search moves on
/// clockwise. The Hold'em
/// module calls this for its
/// production next-eligible
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare listed-eligible
/// flag, whose acceptance
/// this predicate carries
/// through.
#[cfg(not(dekki_verus))]
pub const fn listed_eligible_seat_return_is_chosen(is_listed_eligible: bool) -> bool {
    is_listed_eligible
}

// The verified definition: same executable body as above,
// plus the contract pinning the listed-eligible seat
// return branch being chosen to exactly the seat being
// listed eligible — chosen when the listed-eligible
// half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn listed_eligible_seat_return_is_chosen(is_listed_eligible: bool)
        -> (result: bool)
        ensures
            result == is_listed_eligible,
    {
        is_listed_eligible
    }
}

/// Whether the multiway
/// first-actor branch is
/// chosen at the Hold'em deal:
/// exactly when the hand is
/// not heads-up, so preflop
/// action starts with the
/// first seat clockwise from
/// the big blind. When the
/// hand is heads-up, the
/// branch is never chosen and
/// the button acts first
/// instead. The Hold'em
/// module calls this for its
/// production first-actor
/// decision, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare `else` after
/// the heads-up first-actor
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`heads_up_first_actor_is_chosen`],
/// the sibling over the same
/// heads-up half.
#[cfg(not(dekki_verus))]
pub const fn multiway_first_actor_is_chosen(is_heads_up: bool) -> bool {
    !is_heads_up
}

// The verified definition: same executable body as above,
// plus the contract pinning the multiway first-actor
// branch being chosen to exactly the hand not being
// heads-up — chosen when the heads-up half fails, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn multiway_first_actor_is_chosen(is_heads_up: bool)
        -> (result: bool)
        ensures
            result == !is_heads_up,
    {
        !is_heads_up
    }
}

/// Whether the turn-advance
/// branch is chosen after a
/// Hold'em action: exactly
/// when the street is not
/// ready to close, so the
/// turn advances clockwise to
/// the next seat that needs
/// action. When the street is
/// ready, the branch is never
/// chosen and the street
/// closes instead. The
/// Hold'em module calls this
/// for its production
/// turn-advance decision, so
/// the decision keys on the
/// proved predicate directly
/// rather than the bare
/// `else` after the
/// street-close branch, whose
/// negation this predicate
/// carries through. It
/// complements
/// [`street_close_is_chosen`],
/// the sibling over the same
/// street-ready half.
#[cfg(not(dekki_verus))]
pub const fn turn_advance_is_chosen(is_street_ready: bool) -> bool {
    !is_street_ready
}

// The verified definition: same executable body as above,
// plus the contract pinning the turn-advance branch being
// chosen to exactly the street not being ready to close —
// chosen when the street-ready half fails, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn turn_advance_is_chosen(is_street_ready: bool)
        -> (result: bool)
        ensures
            result == !is_street_ready,
    {
        !is_street_ready
    }
}

/// Whether the all-in
/// runout branch is chosen
/// when a Hold'em street
/// closes onto the next
/// street: exactly when
/// betting does not resume
/// there, so the new street
/// closes at once and the
/// board runs out without
/// further action. When
/// betting resumes, the
/// branch is never chosen
/// and the turn is seated
/// instead. The Hold'em
/// module calls this for
/// its production runout
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the
/// betting-resumption
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`betting_resumption_is_chosen`],
/// the sibling over the
/// same betting-resumes
/// half.
#[cfg(not(dekki_verus))]
pub const fn all_in_runout_is_chosen(resumes: bool) -> bool {
    !resumes
}

// The verified definition: same executable body as above,
// plus the contract pinning the all-in runout branch being
// chosen to exactly betting not resuming — chosen when
// the betting-resumes half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_runout_is_chosen(resumes: bool)
        -> (result: bool)
        ensures
            result == !resumes,
    {
        !resumes
    }
}

/// Whether the multiway
/// blind-seats branch is
/// chosen at the Hold'em
/// deal: exactly when the
/// hand is not heads-up,
/// so the small blind is
/// the first eligible seat
/// clockwise from the
/// button and the big blind
/// the next eligible seat
/// clockwise after it. When
/// the hand is heads-up,
/// the branch is never
/// chosen and the button
/// posts the small blind
/// instead. The Hold'em
/// module calls this for
/// its production
/// blind-seat decision, so
/// the decision keys on the
/// proved predicate
/// directly rather than
/// the bare `else` after
/// the heads-up
/// blind-seats branch,
/// whose negation this
/// predicate carries
/// through. It complements
/// [`heads_up_blind_seats_is_chosen`],
/// the sibling over the
/// same heads-up half.
#[cfg(not(dekki_verus))]
pub const fn multiway_blind_seats_is_chosen(is_heads_up: bool) -> bool {
    !is_heads_up
}

// The verified definition: same executable body as above,
// plus the contract pinning the multiway blind-seats branch
// being chosen to exactly the hand not being heads-up —
// chosen when the heads-up half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn multiway_blind_seats_is_chosen(is_heads_up: bool)
        -> (result: bool)
        ensures
            result == !is_heads_up,
    {
        !is_heads_up
    }
}

/// Whether the empty
/// fallback branch is
/// chosen for the current
/// pots: exactly when the
/// contributions did not
/// decompose, so no pots
/// are returned. When the
/// contributions did
/// decompose, the branch
/// is never chosen and the
/// decomposed pots are
/// returned instead. The
/// Hold'em module calls
/// this for its production
/// current-pots decision,
/// so the decision keys on
/// the proved predicate
/// directly rather than
/// the bare `else` after
/// the decomposition
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`current_pots_decomposition_is_chosen`],
/// the sibling over the
/// same decomposed half.
#[cfg(not(dekki_verus))]
pub const fn current_pots_empty_fallback_is_chosen(decomposed: bool) -> bool {
    !decomposed
}

// The verified definition: same executable body as above,
// plus the contract pinning the empty-fallback branch
// being chosen to exactly the contributions not having
// decomposed — chosen when the decomposed half fails, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn current_pots_empty_fallback_is_chosen(decomposed: bool)
        -> (result: bool)
        ensures
            result == !decomposed,
    {
        !decomposed
    }
}

/// Whether the absent
/// wager-range branch is
/// chosen for the legal
/// options: exactly when
/// no wager may be
/// offered, so no wager
/// range is offered. When
/// a wager may be offered,
/// the branch is never
/// chosen and the offered
/// range is computed
/// instead. The Hold'em
/// module calls this for
/// its production
/// legal-options decision,
/// so the decision keys on
/// the proved predicate
/// directly rather than
/// the bare `else` after
/// the wager-range branch,
/// whose negation this
/// predicate carries
/// through. It complements
/// [`wager_range_is_chosen`],
/// the sibling over the
/// same may-be-offered
/// half.
#[cfg(not(dekki_verus))]
pub const fn wager_range_absent_is_chosen(may_be_offered: bool) -> bool {
    !may_be_offered
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent wager-range branch
// being chosen to exactly no wager may be offered — chosen
// when the may-be-offered half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_range_absent_is_chosen(may_be_offered: bool)
        -> (result: bool)
        ensures
            result == !may_be_offered,
    {
        !may_be_offered
    }
}

/// Whether the absent
/// wager-ceiling branch is
/// chosen for wager
/// handling: exactly when
/// no wager may be
/// offered, so no wager
/// ceiling is computed.
/// When a wager may be
/// offered, the branch is
/// never chosen and the
/// ceiling is computed
/// instead. The Hold'em
/// module calls this for
/// its production wager
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare `else` after
/// the wager-ceiling
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`wager_ceiling_is_chosen`],
/// the sibling over the
/// same may-be-offered
/// half.
#[cfg(not(dekki_verus))]
pub const fn wager_ceiling_absent_is_chosen(may_be_offered: bool) -> bool {
    !may_be_offered
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent wager-ceiling branch
// being chosen to exactly no wager may be offered — chosen
// when the may-be-offered half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_ceiling_absent_is_chosen(may_be_offered: bool)
        -> (result: bool)
        ensures
            result == !may_be_offered,
    {
        !may_be_offered
    }
}

/// Whether the absent
/// river-aggressor record
/// branch is chosen for
/// wager handling: exactly
/// when the wager is not
/// on the river, so no
/// river aggressor is
/// recorded. When the
/// wager is on the river,
/// the branch is never
/// chosen and the river
/// aggressor is recorded
/// instead. The Hold'em
/// module calls this for
/// its production wager
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the
/// river-aggressor record
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`river_aggressor_record_is_chosen`],
/// the sibling over the
/// same street-is-river
/// half.
#[cfg(not(dekki_verus))]
pub const fn river_aggressor_record_absent_is_chosen(is_river: bool) -> bool {
    !is_river
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent river-aggressor
// record branch being chosen to exactly the wager not
// being on the river — chosen when the street-is-river
// half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn river_aggressor_record_absent_is_chosen(is_river: bool)
        -> (result: bool)
        ensures
            result == !is_river,
    {
        !is_river
    }
}

/// Whether the absent
/// excess-return branch
/// is chosen when closing
/// a street: exactly when
/// the uncalled-excess
/// scan reports no
/// excess, so no stack or
/// contribution is
/// touched. When an
/// excess is present, the
/// branch is never chosen
/// and the excess is
/// returned to its owner
/// instead. The Hold'em
/// module calls this for
/// its production
/// street-close decision,
/// so the decision keys
/// on the proved
/// predicate directly
/// rather than the bare
/// fallthrough after the
/// excess-return branch,
/// whose negation this
/// predicate carries
/// through. It
/// complements
/// [`excess_return_is_chosen`],
/// the sibling over the
/// same excess-presence
/// half.
#[cfg(not(dekki_verus))]
pub const fn excess_return_absent_is_chosen(has_excess: bool) -> bool {
    !has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent excess-return
// branch being chosen to exactly no excess being present
// — chosen when the excess-presence half fails, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_return_absent_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == !has_excess,
    {
        !has_excess
    }
}

/// Whether the absent
/// hole-card evaluation
/// branch is chosen when
/// ranking showdown
/// contenders: exactly
/// when no hole-card
/// entry is present for
/// the contender, so the
/// contender is passed
/// over unranked. When an
/// entry is present, the
/// branch is never chosen
/// and the entry is
/// evaluated and ranked
/// instead. The Hold'em
/// module calls this for
/// its production
/// showdown-ranking
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the hole-card
/// evaluation branch,
/// whose negation this
/// predicate carries
/// through. It
/// complements
/// [`hole_card_evaluation_is_chosen`],
/// the sibling over the
/// same hole-entry
/// presence half.
#[cfg(not(dekki_verus))]
pub const fn hole_card_evaluation_absent_is_chosen(has_hole_entry: bool) -> bool {
    !has_hole_entry
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent hole-card
// evaluation branch being chosen to exactly no hole-card
// entry being present — chosen when the hole-entry
// presence half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn hole_card_evaluation_absent_is_chosen(has_hole_entry: bool)
        -> (result: bool)
        ensures
            result == !has_hole_entry,
    {
        !has_hole_entry
    }
}

/// Whether the absent
/// ranked-seat reveal
/// branch is chosen in
/// show order: exactly
/// when no rank entry is
/// present for the seat,
/// so the seat is passed
/// over without a
/// reveal/muck decision.
/// When an entry is
/// present, the branch is
/// never chosen and the
/// reveal/muck decision
/// proceeds instead. The
/// Hold'em module calls
/// this for its
/// production show-order
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the ranked-seat
/// reveal branch, whose
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`ranked_seat_reveal_is_chosen`],
/// the sibling over the
/// same rank-entry
/// presence half.
#[cfg(not(dekki_verus))]
pub const fn ranked_seat_reveal_absent_is_chosen(has_rank_entry: bool) -> bool {
    !has_rank_entry
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent ranked-seat reveal
// branch being chosen to exactly no rank entry being
// present — chosen when the rank-entry presence half
// fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn ranked_seat_reveal_absent_is_chosen(has_rank_entry: bool)
        -> (result: bool)
        ensures
            result == !has_rank_entry,
    {
        !has_rank_entry
    }
}

/// Whether the absent
/// top-seat update
/// branch is chosen in
/// the uncalled-excess
/// scan: exactly when
/// this seat's bet is
/// not a new top, so
/// the recorded top
/// seat is left exactly
/// as before. When the
/// bet is a new top,
/// the branch is never
/// chosen and the top
/// seat is recorded
/// instead. The Hold'em
/// module calls this
/// for its production
/// uncalled-excess scan
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the top-seat
/// update branch, whose
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`top_seat_update_is_chosen`],
/// the sibling over the
/// same new-top half.
#[cfg(not(dekki_verus))]
pub const fn top_seat_update_absent_is_chosen(is_new_top: bool) -> bool {
    !is_new_top
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent top-seat update
// branch being chosen to exactly the bet not being a new
// top — chosen when the new-top half fails, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn top_seat_update_absent_is_chosen(is_new_top: bool)
        -> (result: bool)
        ensures
            result == !is_new_top,
    {
        !is_new_top
    }
}

/// Whether the absent
/// last-kept update
/// branch is chosen in
/// the Hold'em module's
/// `decompose`: exactly
/// when the level is
/// dropped, so the last
/// kept level is left
/// exactly as before.
/// When the level is
/// kept, the branch is
/// never chosen and the
/// level is recorded as
/// the last kept one
/// instead. The Hold'em
/// module calls this
/// for its production
/// last-kept update
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the last-kept
/// update branch, whose
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`last_kept_update_is_chosen`],
/// the sibling over the
/// same kept half.
#[cfg(not(dekki_verus))]
pub const fn last_kept_update_absent_is_chosen(level_is_kept: bool) -> bool {
    !level_is_kept
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent last-kept update
// branch being chosen to exactly the level being dropped
// — chosen when the kept half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn last_kept_update_absent_is_chosen(level_is_kept: bool)
        -> (result: bool)
        ensures
            result == !level_is_kept,
    {
        !level_is_kept
    }
}

/// Whether the absent
/// final-run flush
/// branch is chosen in
/// the Hold'em module's
/// `decompose`: exactly
/// when no run is open,
/// so no final layer is
/// built. When a run is
/// open, the branch is
/// never chosen and the
/// run is finished into
/// a layer instead. The
/// Hold'em module calls
/// this for its
/// production final-run
/// flush decision, so
/// the decision keys on
/// the proved predicate
/// directly rather than
/// the bare fallthrough
/// after the final-run
/// flush branch, whose
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`final_run_flush_is_chosen`],
/// the sibling over the
/// same open half.
#[cfg(not(dekki_verus))]
pub const fn final_run_flush_absent_is_chosen(run_is_open: bool) -> bool {
    !run_is_open
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent final-run flush
// branch being chosen to exactly no run being open
// — chosen when the open half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn final_run_flush_absent_is_chosen(run_is_open: bool)
        -> (result: bool)
        ensures
            result == !run_is_open,
    {
        !run_is_open
    }
}

/// Whether the absent
/// new-run branch is
/// chosen in the Hold'em
/// module's `decompose`:
/// exactly when the
/// segment merges into
/// the open run
/// ([`segment_merges_into_run`]
/// holds), so no flush
/// or reset happens and
/// the run continues.
/// When the segment does
/// not merge, the absent
/// branch is never chosen
/// and the open run is
/// flushed (when open)
/// and reset instead. The
/// Hold'em module calls
/// this for its
/// production
/// merge-into-run
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the new-run
/// branch, whose
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`segment_starts_new_run_is_chosen`],
/// the sibling over the
/// same merges half.
#[cfg(not(dekki_verus))]
pub const fn segment_starts_new_run_absent_is_chosen(segment_merges: bool) -> bool {
    segment_merges
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent new-run branch
// being chosen to exactly the segment merging into the
// open run — chosen when the merges half holds, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn segment_starts_new_run_absent_is_chosen(segment_merges: bool)
        -> (result: bool)
        ensures
            result == segment_merges,
    {
        segment_merges
    }
}

/// Whether the absent
/// open-run flush branch
/// is chosen in the
/// Hold'em module's
/// `decompose`: exactly
/// when the segment
/// merges into the open
/// run
/// ([`segment_merges_into_run`]
/// holds, so the run
/// keeps extending) or
/// no run is open
/// ([`has_run_contributor`]
/// fails, so the first
/// segment simply starts
/// a run), and no layer
/// is flushed. Only a
/// non-merging segment
/// over an open run
/// flushes that run
/// instead. The Hold'em
/// module calls this for
/// its production
/// no-flush decision, so
/// the decision keys on
/// the proved predicate
/// directly rather than
/// the bare fallthrough
/// after the open-run
/// flush branch, whose
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`open_run_is_flushed`],
/// the sibling over the
/// same merges and
/// open-run halves.
#[cfg(not(dekki_verus))]
pub const fn open_run_flush_absent_is_chosen(segment_merges: bool, run_open: bool) -> bool {
    segment_merges || !run_open
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent open-run flush
// branch being chosen to exactly a merging segment or no
// open run — chosen when either half holds, and never
// for a non-merging segment over an open run.
#[cfg(dekki_verus)]
verus! {
    pub fn open_run_flush_absent_is_chosen(segment_merges: bool, run_open: bool)
        -> (result: bool)
        ensures
            result == (segment_merges || !run_open),
    {
        segment_merges || !run_open
    }
}

/// Whether the absent
/// button-refusal branch
/// is chosen in the
/// Hold'em module's
/// `decompose`: exactly
/// when the button seat
/// is seated
/// ([`is_seated`] holds —
/// the button lies in
/// `1..=seat_count`, the
/// model's
/// `button \in Seats`),
/// so no refusal is
/// raised and the folded
/// entries are checked
/// next. Only an
/// unseated button takes
/// the `BadSeat` refusal
/// instead. The Hold'em
/// module calls this for
/// its production
/// no-refusal decision,
/// so the decision keys
/// on the proved
/// predicate directly
/// rather than the bare
/// fallthrough after the
/// button-refusal branch,
/// whose negation this
/// predicate carries
/// through. It
/// complements
/// [`button_refusal_is_chosen`],
/// the sibling over the
/// same seated half.
#[cfg(not(dekki_verus))]
pub const fn button_refusal_absent_is_chosen(button_seated: bool) -> bool {
    button_seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent button-refusal
// branch being chosen to exactly a seated button —
// chosen when the seated half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn button_refusal_absent_is_chosen(button_seated: bool)
        -> (result: bool)
        ensures
            result == button_seated,
    {
        button_seated
    }
}

/// Whether the absent
/// decompose-entry refusal
/// branch is chosen in the
/// Hold'em module's
/// `decompose`: exactly
/// when the entry is
/// admissible
/// ([`decompose_entry_is_admissible`]
/// holds — the seat is
/// seated and not a
/// duplicate), so no
/// refusal is raised and
/// the entry is recorded.
/// Only an inadmissible
/// entry takes the
/// `BadSeat` or
/// `DuplicateSeat` refusal
/// instead. The Hold'em
/// module calls this for
/// its production
/// no-refusal decision at
/// all three entry gates
/// (contribution, folded,
/// and rank), so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the
/// decompose-entry refusal
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`decompose_entry_refusal_is_chosen`],
/// the sibling over the
/// same admissible half.
#[cfg(not(dekki_verus))]
pub const fn decompose_entry_refusal_absent_is_chosen(entry_admissible: bool) -> bool {
    entry_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent decompose-entry
// refusal branch being chosen to exactly an admissible
// entry — chosen when the admissible half holds, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn decompose_entry_refusal_absent_is_chosen(entry_admissible: bool)
        -> (result: bool)
        ensures
            result == entry_admissible,
    {
        entry_admissible
    }
}

/// Whether the absent
/// empty-decompose branch
/// is chosen in the
/// Hold'em module's
/// `decompose`: exactly
/// when a distinct
/// positive contribution
/// level remains
/// ([`has_contribution_level`]
/// holds), so the
/// contributions are
/// sliced into pots. Only
/// with no level remaining
/// does the empty result
/// return instead. The
/// Hold'em module calls
/// this for its production
/// proceed-to-slicing
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the
/// empty-decompose branch,
/// whose negation this
/// predicate carries
/// through. It complements
/// [`empty_decompose_is_chosen`],
/// the sibling over the
/// same level half.
#[cfg(not(dekki_verus))]
pub const fn empty_decompose_absent_is_chosen(has_level: bool) -> bool {
    has_level
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent empty-decompose
// branch being chosen to exactly a remaining level —
// chosen when the level half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn empty_decompose_absent_is_chosen(has_level: bool)
        -> (result: bool)
        ensures
            result == has_level,
    {
        has_level
    }
}

/// Whether the absent
/// empty-credit branch
/// is chosen in the
/// Hold'em module's
/// `add_credit`: exactly
/// when the credit holds
/// chips ([`pot_holds_chips`]
/// holds), so accumulation
/// into the totals proceeds.
/// Only with no chips does
/// the empty result return
/// instead. The Hold'em
/// module calls this for
/// its production
/// proceed-to-accumulation
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the empty-credit
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`empty_credit_is_chosen`],
/// the sibling over the
/// same holds-chips half.
#[cfg(not(dekki_verus))]
pub const fn empty_credit_absent_is_chosen(holds_chips: bool) -> bool {
    holds_chips
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent empty-credit
// branch being chosen to exactly a credit holding chips
// — chosen when the holds-chips half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn empty_credit_absent_is_chosen(holds_chips: bool)
        -> (result: bool)
        ensures
            result == holds_chips,
    {
        holds_chips
    }
}

/// Whether the absent
/// refund-credit branch
/// is chosen in the
/// Hold'em module's
/// `credits`: exactly
/// when the pot names
/// no refund seat
/// (`refund_to` absent),
/// so the pot proceeds
/// to winner validation
/// and splitting. Only
/// with a refund seat
/// named is that seat
/// credited instead. The
/// Hold'em module calls
/// this for its
/// production
/// proceed-to-winners
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refund-credit
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`refund_credit_is_chosen`],
/// the sibling over the
/// same has-refund-seat
/// half.
#[cfg(not(dekki_verus))]
pub const fn refund_credit_absent_is_chosen(has_refund_seat: bool) -> bool {
    !has_refund_seat
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent refund-credit
// branch being chosen to exactly no refund seat being
// named — chosen when the has-refund-seat half does not
// hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn refund_credit_absent_is_chosen(has_refund_seat: bool)
        -> (result: bool)
        ensures
            result == !has_refund_seat,
    {
        !has_refund_seat
    }
}

/// Whether the absent
/// layer-refund branch
/// is chosen in the
/// Hold'em module's
/// `finish_layer`:
/// exactly when the
/// layer has more than
/// one contributor and
/// at least one eligible
/// contender, so it
/// proceeds to winner
/// selection. Only a
/// single-contributor
/// layer, or one with
/// no eligible
/// contender, refunds
/// instead. The Hold'em
/// module calls this for
/// its production
/// proceed-to-winners
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the layer-refund
/// branch, whose negation
/// this predicate carries
/// through. It complements
/// [`layer_is_refunded`],
/// the sibling over the
/// same single-contributor
/// and has-eligible
/// halves.
#[cfg(not(dekki_verus))]
pub const fn layer_refund_absent_is_chosen(single_contributor: bool, has_eligible: bool) -> bool {
    !single_contributor && has_eligible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent layer-refund
// branch being chosen to exactly a multi-contributor
// layer with an eligible contender — chosen when both
// halves hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn layer_refund_absent_is_chosen(single_contributor: bool, has_eligible: bool)
        -> (result: bool)
        ensures
            result == (!single_contributor && has_eligible),
    {
        !single_contributor && has_eligible
    }
}

/// Whether the absent
/// winnerless-pot branch
/// is chosen in the
/// Hold'em module's
/// `credits`: exactly
/// when the pot names
/// at least one winner,
/// so it proceeds to
/// winner validation and
/// splitting. Only a pot
/// naming no winner is
/// refused (holding
/// chips) or skipped
/// (holding none)
/// instead. The Hold'em
/// module calls this for
/// its production
/// proceed-to-validation
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the winnerless
/// branches, whose
/// combined negation
/// this predicate carries
/// through: the
/// holds-chips half is
/// gated on naming no
/// winner there, so it
/// cannot change this
/// branch. It complements
/// [`winnerless_pot_is_refused`]
/// and
/// [`winnerless_pot_is_skipped`],
/// the siblings over the
/// same has-winners half.
#[cfg(not(dekki_verus))]
pub const fn winnerless_pot_absent_is_chosen(has_winners: bool) -> bool {
    has_winners
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent winnerless-pot
// branch being chosen to exactly a pot naming at least
// one winner — chosen when the has-winners half holds,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn winnerless_pot_absent_is_chosen(has_winners: bool)
        -> (result: bool)
        ensures
            result == has_winners,
    {
        has_winners
    }
}

/// Whether the absent
/// winner-refusal branch
/// is chosen in the
/// Hold'em module's
/// `credits`: exactly
/// when the winner is
/// admissible (valid
/// seat, not a duplicate,
/// and eligible), so it
/// proceeds to be counted
/// toward the split. Only
/// an inadmissible winner
/// is refused instead.
/// The Hold'em module
/// calls this for its
/// production
/// proceed-to-counting
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this predicate
/// carries through. It
/// complements
/// [`winner_refusal_is_chosen`],
/// the sibling over the
/// same admissible half.
#[cfg(not(dekki_verus))]
pub const fn winner_refusal_absent_is_chosen(winner_admissible: bool) -> bool {
    winner_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent winner-refusal
// branch being chosen to exactly an admissible winner —
// chosen when the admissible half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_refusal_absent_is_chosen(winner_admissible: bool)
        -> (result: bool)
        ensures
            result == winner_admissible,
    {
        winner_admissible
    }
}

/// Whether the absent
/// refund-pot-refusal
/// branch is chosen in
/// the Hold'em module's
/// `credits`: exactly
/// when the refund pot is
/// admissible (valid
/// payee seat and no
/// winners named), so it
/// proceeds to be
/// credited to the refund
/// seat. Only an
/// inadmissible refund
/// pot is refused
/// instead. The Hold'em
/// module calls this for
/// its production
/// proceed-to-crediting
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this predicate
/// carries through. It
/// complements
/// [`refund_pot_refusal_is_chosen`],
/// the sibling over the
/// same admissible half.
#[cfg(not(dekki_verus))]
pub const fn refund_pot_refusal_absent_is_chosen(refund_pot_admissible: bool) -> bool {
    refund_pot_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent refund-pot-refusal
// branch being chosen to exactly an admissible refund
// pot — chosen when the admissible half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn refund_pot_refusal_absent_is_chosen(refund_pot_admissible: bool)
        -> (result: bool)
        ensures
            result == refund_pot_admissible,
    {
        refund_pot_admissible
    }
}

/// Whether the absent
/// check-refusal branch
/// is chosen in the
/// Hold'em module's
/// `act`: exactly when
/// the check is free
/// ([`check_is_free`]
/// holds — the street
/// bet has matched the
/// current bet), so the
/// check proceeds to be
/// recorded. Only a
/// check that is not
/// free is refused
/// instead. The Hold'em
/// module calls this for
/// its production
/// proceed-to-check
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`check_refusal_is_chosen`],
/// the sibling over the
/// same free-check half.
#[cfg(not(dekki_verus))]
pub const fn check_refusal_absent_is_chosen(check_free: bool) -> bool {
    check_free
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent check-refusal
// branch being chosen to exactly a free check — chosen
// when the free-check half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn check_refusal_absent_is_chosen(check_free: bool)
        -> (result: bool)
        ensures
            result == check_free,
    {
        check_free
    }
}

/// Whether the absent
/// call-refusal branch
/// is chosen in the
/// Hold'em module's
/// `act`: exactly when
/// a call payment is
/// present (the
/// Verus-proved
/// `call_payment`
/// decided an amount
/// owed), so the call
/// proceeds to be paid
/// into the pot. Only
/// a call with no
/// payment present is
/// refused instead.
/// The Hold'em module
/// calls this for its
/// production
/// proceed-to-call
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`call_refusal_is_chosen`],
/// the sibling over the
/// same payment-present
/// half.
#[cfg(not(dekki_verus))]
pub const fn call_refusal_absent_is_chosen(payment_present: bool) -> bool {
    payment_present
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent call-refusal
// branch being chosen to exactly a present call payment
// — chosen when the payment-present half holds, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn call_refusal_absent_is_chosen(payment_present: bool)
        -> (result: bool)
        ensures
            result == payment_present,
    {
        payment_present
    }
}

/// Whether the absent
/// fold-refusal branch
/// is chosen in the
/// Hold'em module's
/// `act`: exactly when
/// the seat owes chips
/// ([`seat_owes_chips`]
/// holds — the street
/// bet is below the
/// current bet), so the
/// fold proceeds to be
/// recorded. Only a
/// fold owing no chips
/// is refused instead.
/// The Hold'em module
/// calls this for its
/// production
/// proceed-to-fold
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`fold_refusal_is_chosen`],
/// the sibling over the
/// same owes-chips half.
#[cfg(not(dekki_verus))]
pub const fn fold_refusal_absent_is_chosen(owes_chips: bool) -> bool {
    owes_chips
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent fold-refusal
// branch being chosen to exactly a seat owing chips
// — chosen when the owes-chips half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_refusal_absent_is_chosen(owes_chips: bool)
        -> (result: bool)
        ensures
            result == owes_chips,
    {
        owes_chips
    }
}

/// Whether the absent
/// wager-refusal branch
/// is chosen in the
/// Hold'em module's
/// `check_wager`:
/// exactly when the
/// wager is admissible
/// ([`wager_is_admissible`]
/// holds — it may be
/// offered to a legal
/// target), so the
/// wager proceeds to
/// its additional-chips
/// computation. Only an
/// inadmissible wager
/// is refused instead.
/// The Hold'em module
/// calls this for its
/// production
/// proceed-to-wager
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`wager_refusal_is_chosen`],
/// the sibling over the
/// same admissibility
/// half.
#[cfg(not(dekki_verus))]
pub const fn wager_refusal_absent_is_chosen(is_admissible: bool) -> bool {
    is_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent wager-refusal
// branch being chosen to exactly an admissible wager
// — chosen when the admissibility half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_refusal_absent_is_chosen(is_admissible: bool)
        -> (result: bool)
        ensures
            result == is_admissible,
    {
        is_admissible
    }
}

/// Whether the absent
/// board-refusal branch
/// is chosen in the
/// Hold'em module's
/// `showdown`: exactly
/// when the board is
/// complete
/// ([`board_is_complete`]
/// holds — exactly five
/// community cards), so
/// the showdown proceeds
/// to convert the board
/// and check the hole
/// hands. Only an
/// incomplete board is
/// refused instead. The
/// Hold'em module calls
/// this for its
/// production
/// proceed-to-showdown
/// decision, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`board_refusal_is_chosen`],
/// the sibling over the
/// same board-complete
/// half.
#[cfg(not(dekki_verus))]
pub const fn board_refusal_absent_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent board-refusal
// branch being chosen to exactly a complete board
// — chosen when the board-complete half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn board_refusal_absent_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the absent
/// hole-hand-refusal branch
/// is chosen in the
/// Hold'em module's
/// `showdown`: exactly
/// when a contender's
/// hole hand is complete
/// ([`hole_hand_is_complete`]
/// holds — exactly two
/// hole cards), so the
/// showdown proceeds to
/// convert that hand and
/// collect it for
/// evaluation. Only an
/// incomplete hole hand is
/// refused instead. The
/// Hold'em module calls
/// this for its
/// production
/// proceed-to-conversion
/// decision inside the
/// per-contender loop, so
/// the decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`hole_hand_refusal_is_chosen`],
/// the sibling over the
/// same hole-hand-complete
/// half, and follows
/// [`board_refusal_absent_is_chosen`],
/// its sibling at the head
/// of `showdown`.
#[cfg(not(dekki_verus))]
pub const fn hole_hand_refusal_absent_is_chosen(hole_hand_complete: bool) -> bool {
    hole_hand_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent hole-hand-refusal
// branch being chosen to exactly a complete hole hand
// — chosen when the hole-hand-complete half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn hole_hand_refusal_absent_is_chosen(hole_hand_complete: bool)
        -> (result: bool)
        ensures
            result == hole_hand_complete,
    {
        hole_hand_complete
    }
}

/// Whether the absent
/// all-in-refusal branch
/// is chosen in the
/// Hold'em module's
/// all-in arm: exactly
/// when the all-in is
/// admissible
/// ([`all_in_is_admissible`]
/// holds — the all-in is
/// call-admissible, or it
/// is not a call and
/// proceeds as a wager),
/// so the arm proceeds to
/// the call/wager branch
/// choice. Only an
/// inadmissible all-in is
/// refused instead. The
/// Hold'em module calls
/// this for its
/// production
/// proceed-to-branch-choice
/// decision inside the
/// all-in arm, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`all_in_refusal_is_chosen`],
/// the sibling over the
/// same admissibility
/// half, and follows
/// [`hole_hand_refusal_absent_is_chosen`],
/// its sibling in
/// `showdown`.
#[cfg(not(dekki_verus))]
pub const fn all_in_refusal_absent_is_chosen(is_admissible: bool) -> bool {
    is_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent all-in-refusal
// branch being chosen to exactly an admissible all-in
// — chosen when the admissibility half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_refusal_absent_is_chosen(is_admissible: bool)
        -> (result: bool)
        ensures
            result == is_admissible,
    {
        is_admissible
    }
}

/// Whether the absent
/// config-refusal branch
/// is chosen at the
/// Hold'em module's
/// `Config::validate`
/// outer gate: exactly
/// when the config is
/// valid
/// ([`config_is_valid`]
/// holds — the blinds and
/// the starting stack are
/// both valid), so
/// validation succeeds.
/// Only an invalid config
/// is refused instead.
/// The Hold'em module
/// calls this for its
/// production
/// validation-succeeds
/// decision inside
/// `Config::validate`, so
/// the decision keys on
/// the proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`config_refusal_is_chosen`],
/// the sibling over the
/// same valid half, and
/// follows
/// [`all_in_refusal_absent_is_chosen`],
/// its sibling in the
/// all-in arm.
#[cfg(not(dekki_verus))]
pub const fn config_refusal_absent_is_chosen(config_valid: bool) -> bool {
    config_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent config-refusal
// branch being chosen to exactly a valid config
// — chosen when the valid half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn config_refusal_absent_is_chosen(config_valid: bool)
        -> (result: bool)
        ensures
            result == config_valid,
    {
        config_valid
    }
}

/// Whether the absent
/// configured-button-deal-refusal
/// branch is chosen at the
/// Hold'em module's
/// `deal_with_button`
/// outer gate: exactly
/// when the configured
/// button deal is
/// admissible
/// ([`configured_button_deal_is_admissible`]
/// holds — the config is
/// valid and the button
/// deal is admissible), so
/// dealing proceeds.
/// Only an inadmissible
/// configured button deal
/// is refused instead.
/// The Hold'em module
/// calls this for its
/// production
/// deal-proceeds
/// decision inside
/// `deal_with_button`, so
/// the decision keys on
/// the proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`configured_button_deal_refusal_is_chosen`],
/// the sibling over the
/// same admissible half,
/// and follows
/// [`config_refusal_absent_is_chosen`],
/// its sibling at the
/// config gate.
#[cfg(not(dekki_verus))]
pub const fn configured_button_deal_refusal_absent_is_chosen(
    configured_button_deal_admissible: bool,
) -> bool {
    configured_button_deal_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// configured-button-deal-refusal branch being chosen to
// exactly an admissible configured button deal
// — chosen when the admissible half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn configured_button_deal_refusal_absent_is_chosen(
        configured_button_deal_admissible: bool,
    )
        -> (result: bool)
        ensures
            result == configured_button_deal_admissible,
    {
        configured_button_deal_admissible
    }
}

/// Whether the absent
/// configured-deal-refusal
/// branch is chosen at the
/// Hold'em module's
/// `deal` outer gate:
/// exactly when the
/// configured deal is
/// admissible
/// ([`configured_deal_is_admissible`]
/// holds — the config is
/// valid and the deal is
/// admissible), so the
/// button draw proceeds.
/// Only an inadmissible
/// configured deal is
/// refused instead. The
/// Hold'em module calls
/// this for its production
/// draw-proceeds decision
/// inside `deal`, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`configured_deal_refusal_is_chosen`],
/// the sibling over the
/// same admissible half,
/// and follows
/// [`configured_button_deal_refusal_absent_is_chosen`],
/// its sibling at the
/// configured-button-deal
/// gate.
#[cfg(not(dekki_verus))]
pub const fn configured_deal_refusal_absent_is_chosen(configured_deal_admissible: bool) -> bool {
    configured_deal_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// configured-deal-refusal branch being chosen to
// exactly an admissible configured deal
// — chosen when the admissible half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn configured_deal_refusal_absent_is_chosen(
        configured_deal_admissible: bool,
    )
        -> (result: bool)
        ensures
            result == configured_deal_admissible,
    {
        configured_deal_admissible
    }
}

/// Whether the absent
/// live-action-refusal
/// branch is chosen at the
/// Hold'em module's
/// `apply` outer gate:
/// exactly when the live
/// action is admissible
/// ([`live_action_is_admissible`]
/// holds — the action is
/// admissible and the turn
/// is live), so the action
/// proceeds. Only an
/// inadmissible live action
/// is refused instead. The
/// Hold'em module calls
/// this for its production
/// action-proceeds decision
/// inside `apply`, so the
/// decision keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`live_action_refusal_is_chosen`],
/// the sibling over the
/// same admissible half,
/// and follows
/// [`configured_deal_refusal_absent_is_chosen`],
/// its sibling at the
/// configured-deal gate.
#[cfg(not(dekki_verus))]
pub const fn live_action_refusal_absent_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// live-action-refusal branch being chosen to
// exactly an admissible live action
// — chosen when the admissible half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn live_action_refusal_absent_is_chosen(
        live_action_admissible: bool,
    )
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the absent
/// live-legal-options-refusal
/// branch is chosen at the
/// Hold'em module's
/// `legal_options` gate:
/// exactly when the live
/// legal-options listing is
/// admissible
/// ([`live_legal_options_are_admissible`]
/// holds — the listing is
/// admissible and the turn
/// is live), so the seat's
/// exact options are listed.
/// Only an inadmissible live
/// listing is refused
/// instead, offering the
/// same empty options. The
/// Hold'em module calls
/// this for its production
/// options-listing decision
/// inside `legal_options`,
/// so the decision keys on
/// the proved predicate
/// directly rather than
/// the bare fallthrough
/// after the refusal
/// branch, whose exact
/// negation this
/// predicate carries
/// through. It
/// complements
/// [`live_legal_options_refusal_is_chosen`],
/// the sibling over the
/// same admissible half,
/// and follows
/// [`live_action_refusal_absent_is_chosen`],
/// its sibling at the
/// live-action gate.
#[cfg(not(dekki_verus))]
pub const fn live_legal_options_refusal_absent_is_chosen(
    live_legal_options_admissible: bool,
) -> bool {
    live_legal_options_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// live-legal-options-refusal branch being chosen to
// exactly an admissible live legal-options listing
// — chosen when the admissible half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn live_legal_options_refusal_absent_is_chosen(
        live_legal_options_admissible: bool,
    )
        -> (result: bool)
        ensures
            result == live_legal_options_admissible,
    {
        live_legal_options_admissible
    }
}

/// Whether the absent
/// deal wrong-seat-count-refusal
/// branch is chosen at the
/// Hold'em module's `deal`
/// gate: exactly when the
/// seat count is valid
/// ([`seat_count_is_valid`]
/// holds — 2..=10 seats), so
/// dealing proceeds to draw
/// the button. Only an
/// invalid seat count is
/// refused instead. The
/// Hold'em module calls
/// this for its production
/// dealing decision inside
/// `deal`, so the decision
/// keys on the proved
/// predicate directly rather
/// than the bare fallthrough
/// after the refusal branch,
/// whose exact negation this
/// predicate carries
/// through; it still follows
/// config validation, so a
/// deal failing several
/// halves keeps the existing
/// error precedence. It
/// complements
/// [`deal_wrong_seat_count_refusal_is_chosen`],
/// the sibling over the
/// same validity half, and
/// follows
/// [`live_legal_options_refusal_absent_is_chosen`],
/// its sibling at the
/// live-legal-options gate.
#[cfg(not(dekki_verus))]
pub const fn deal_wrong_seat_count_refusal_absent_is_chosen(seat_count_valid: bool) -> bool {
    seat_count_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// deal wrong-seat-count-refusal branch being chosen to
// exactly a valid seat count — chosen when the validity
// half holds, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_wrong_seat_count_refusal_absent_is_chosen(seat_count_valid: bool)
        -> (result: bool)
        ensures
            result == seat_count_valid,
    {
        seat_count_valid
    }
}

/// Whether the absent
/// candidate-seat-return
/// branch is chosen in the
/// Hold'em clockwise
/// next-turn search: exactly
/// when the seat under
/// inspection is not a
/// candidate, so the search
/// advances clockwise to the
/// next seat. Only a
/// candidate seat is
/// returned instead. The
/// Hold'em module calls
/// this for its production
/// next-turn decision inside
/// `first_clockwise_from`, so
/// advancing keys on the
/// proved predicate directly
/// rather than the bare
/// fallthrough after the
/// return branch, whose
/// exact negation this
/// predicate carries
/// through. It complements
/// [`candidate_seat_return_is_chosen`],
/// the sibling over the
/// same candidate half, and
/// follows
/// [`deal_wrong_seat_count_refusal_absent_is_chosen`],
/// its sibling at the
/// deal gate.
#[cfg(not(dekki_verus))]
pub const fn candidate_seat_return_absent_is_chosen(is_candidate: bool) -> bool {
    !is_candidate
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// candidate-seat-return branch being chosen to
// exactly a non-candidate seat — chosen when the
// candidate half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn candidate_seat_return_absent_is_chosen(is_candidate: bool)
        -> (result: bool)
        ensures
            result == !is_candidate,
    {
        !is_candidate
    }
}

/// Whether the absent
/// listed-eligible-seat-return
/// branch is chosen in the
/// Hold'em clockwise
/// next-eligible search:
/// exactly when the seat
/// under inspection is not
/// listed eligible, so the
/// search advances clockwise
/// to the next seat. Only a
/// listed-eligible seat is
/// returned instead. The
/// Hold'em module calls
/// this for its production
/// next-eligible decision
/// inside `next_in`, so
/// advancing keys on the
/// proved predicate directly
/// rather than the bare
/// fallthrough after the
/// return branch, whose
/// exact negation this
/// predicate carries
/// through. It complements
/// [`listed_eligible_seat_return_is_chosen`],
/// the sibling over the
/// same listed-eligible
/// half, and follows
/// [`candidate_seat_return_absent_is_chosen`],
/// its sibling in the
/// clockwise next-turn
/// search.
#[cfg(not(dekki_verus))]
pub const fn listed_eligible_seat_return_absent_is_chosen(is_listed_eligible: bool) -> bool {
    !is_listed_eligible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// listed-eligible-seat-return branch being chosen to
// exactly a seat that is not listed eligible — chosen
// when the listed-eligible half fails, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn listed_eligible_seat_return_absent_is_chosen(is_listed_eligible: bool)
        -> (result: bool)
        ensures
            result == !is_listed_eligible,
    {
        !is_listed_eligible
    }
}

/// Whether the absent
/// absent-turn-runout branch
/// is chosen at the Hold'em
/// deal: exactly when the
/// turn is not absent, so a
/// seat holds the turn and
/// betting proceeds with
/// that seat. Only an absent
/// turn runs the hand out at
/// once instead. The Hold'em
/// module calls this for its
/// production deal decision
/// inside `deal_with_button`,
/// so proceeding to betting
/// keys on the proved
/// predicate directly rather
/// than the bare fallthrough
/// after the runout branch,
/// whose exact negation this
/// predicate carries
/// through. It complements
/// [`absent_turn_runout_is_chosen`],
/// the sibling over the same
/// absent half, and follows
/// [`listed_eligible_seat_return_absent_is_chosen`],
/// its sibling in the
/// clockwise next-eligible
/// search.
#[cfg(not(dekki_verus))]
pub const fn absent_turn_runout_absent_is_chosen(is_absent: bool) -> bool {
    !is_absent
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// absent-turn-runout branch being chosen to exactly a
// turn that is not absent — chosen when the absent half
// fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn absent_turn_runout_absent_is_chosen(is_absent: bool)
        -> (result: bool)
        ensures
            result == !is_absent,
    {
        !is_absent
    }
}

/// Whether the absent
/// fold-win branch is chosen
/// at the Hold'em street
/// close: exactly when it is
/// not a fold win, so more
/// than one contender remains
/// and the street reset
/// proceeds. Only a fold win
/// settles the sole contender
/// instead. The Hold'em
/// module calls this for its
/// production street-close
/// decision inside
/// `close_streets`, so
/// proceeding past the
/// fold-win settlement keys
/// on the proved predicate
/// directly rather than the
/// bare fallthrough after the
/// settlement branch, whose
/// exact negation this
/// predicate carries
/// through. It complements
/// [`fold_win_is_chosen`],
/// the sibling over the same
/// fold-win half, and follows
/// [`absent_turn_runout_absent_is_chosen`],
/// its sibling at the deal.
#[cfg(not(dekki_verus))]
pub const fn fold_win_absent_is_chosen(is_fold_win: bool) -> bool {
    !is_fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent fold-win branch
// being chosen to exactly not a fold win — chosen when
// the fold-win half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_absent_is_chosen(is_fold_win: bool)
        -> (result: bool)
        ensures
            result == !is_fold_win,
    {
        !is_fold_win
    }
}

/// Whether the absent
/// river-showdown branch is
/// chosen at the Hold'em
/// street close: exactly
/// when the closing street
/// is not the river, so the
/// hand advances to the next
/// street instead of going
/// to showdown. Only a river
/// close settles at showdown
/// instead. The Hold'em
/// module calls this for its
/// production street-close
/// decision inside
/// `close_streets`, so
/// proceeding past the
/// river-close showdown keys
/// on the proved predicate
/// directly rather than the
/// bare fallthrough after the
/// showdown branch, whose
/// exact negation this
/// predicate carries
/// through. It complements
/// [`river_showdown_is_chosen`],
/// the sibling over the same
/// street-is-river half, and
/// follows
/// [`fold_win_absent_is_chosen`],
/// its sibling at the same
/// street close.
#[cfg(not(dekki_verus))]
pub const fn river_showdown_absent_is_chosen(is_river: bool) -> bool {
    !is_river
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent river-showdown
// branch being chosen to exactly not a river close —
// chosen when the street-is-river half fails, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn river_showdown_absent_is_chosen(is_river: bool)
        -> (result: bool)
        ensures
            result == !is_river,
    {
        !is_river
    }
}

/// Whether the absent
/// virtual excess-return
/// branch is chosen in
/// the Hold'em module's
/// mid-hand pot view:
/// exactly when the
/// return is not
/// admissible (no
/// uncalled excess is
/// present, or its owner
/// is not a contributor),
/// so every contribution
/// stays exactly as
/// before the pots are
/// decomposed. Only an
/// admissible return
/// virtually returns the
/// excess instead. The
/// Hold'em module calls
/// this for its
/// production virtual
/// excess-return decision
/// inside `current_pots`,
/// so leaving the
/// contributions unchanged
/// keys on the proved
/// predicate directly
/// rather than the bare
/// fallthrough after the
/// virtual-return branch,
/// whose exact negation
/// this predicate carries
/// through. It complements
/// [`excess_virtual_return_is_chosen`],
/// the sibling over the
/// same admissibility
/// half, and follows
/// [`river_showdown_absent_is_chosen`],
/// its sibling at the
/// street close.
#[cfg(not(dekki_verus))]
pub const fn excess_virtual_return_absent_is_chosen(admissible: bool) -> bool {
    !admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent virtual
// excess-return branch being chosen to exactly the return
// not being admissible — chosen when the admissibility
// half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_virtual_return_absent_is_chosen(admissible: bool)
        -> (result: bool)
        ensures
            result == !admissible,
    {
        !admissible
    }
}

/// Whether the absent
/// check-offer branch is
/// chosen in the Hold'em
/// module's legal-action
/// listing: exactly when
/// the check is not free
/// (the seat still owes
/// chips), so no Check
/// action is listed. Only
/// a free check lists the
/// Check action instead.
/// The Hold'em module
/// calls this for its
/// production check-offer
/// decision inside
/// `legal_actions`, so
/// listing no Check action
/// keys on the proved
/// predicate directly
/// rather than the bare
/// fallthrough after the
/// offered-check branch,
/// whose exact negation
/// this predicate carries
/// through. It complements
/// [`check_is_offered`],
/// the sibling over the
/// same free-check half,
/// and follows
/// [`excess_virtual_return_absent_is_chosen`],
/// its sibling in the
/// mid-hand pot view.
#[cfg(not(dekki_verus))]
pub const fn check_offer_absent_is_chosen(check: bool) -> bool {
    !check
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent check-offer branch
// being chosen to exactly the check not being free —
// chosen when the free-check half fails, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn check_offer_absent_is_chosen(check: bool)
        -> (result: bool)
        ensures
            result == !check,
    {
        !check
    }
}

/// Whether the absent
/// call-offer branch is
/// chosen in the Hold'em
/// module's legal-action
/// listing: exactly when
/// [`call_payment`] returned
/// no amount
/// (`call_amount is None`),
/// so no Call action is
/// listed. Only a present
/// call amount lists the
/// Call action instead.
/// The Hold'em module
/// calls this for its
/// production call-offer
/// decision inside
/// `legal_actions`, so
/// listing no Call action
/// keys on the proved
/// predicate directly
/// rather than the bare
/// fallthrough after the
/// offered-call branch,
/// whose exact negation
/// this predicate carries
/// through. It complements
/// [`call_is_offered`],
/// the sibling over the
/// same call-amount half,
/// and follows
/// [`check_offer_absent_is_chosen`],
/// its sibling in the
/// legal-action listing.
#[cfg(not(dekki_verus))]
pub fn call_offer_absent_is_chosen(call_amount: Option<u64>) -> bool {
    call_amount.is_none()
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent call-offer branch
// being chosen to exactly no call amount — chosen when
// `call_payment` returned no amount, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn call_offer_absent_is_chosen(call_amount: Option<u64>)
        -> (result: bool)
        ensures
            result == (call_amount is None),
    {
        call_amount.is_none()
    }
}

/// Whether the absent
/// fold-offer branch is
/// chosen in the Hold'em
/// module's legal-action
/// listing: exactly when
/// the seat does not owe
/// chips (it has matched
/// the current bet), so no
/// Fold action is listed.
/// Only an offered fold
/// lists the Fold action
/// instead. The Hold'em
/// module calls this for
/// its production
/// fold-offer decision
/// inside `legal_actions`,
/// so listing no Fold
/// action keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the offered-fold
/// branch, whose exact
/// negation this predicate
/// carries through. It
/// complements
/// [`fold_is_offered`],
/// the sibling over the
/// same owes-chips half,
/// and follows
/// [`call_offer_absent_is_chosen`],
/// its sibling in the
/// legal-action listing.
#[cfg(not(dekki_verus))]
pub const fn fold_offer_absent_is_chosen(fold: bool) -> bool {
    !fold
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent fold-offer branch
// being chosen to exactly the seat not owing chips —
// chosen when the owes-chips half fails, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_offer_absent_is_chosen(fold: bool)
        -> (result: bool)
        ensures
            result == !fold,
    {
        !fold
    }
}

/// Whether the absent
/// wager-offer branch is
/// chosen in the Hold'em
/// module's legal-action
/// listing: exactly when
/// [`wager_range`] returned
/// no range
/// (`wager is None`), so
/// no WagerTo action is
/// listed. Only a present
/// wager range lists the
/// WagerTo action instead.
/// The Hold'em module
/// calls this for its
/// production wager-offer
/// decision inside
/// `legal_actions`, so
/// listing no WagerTo
/// action keys on the
/// proved predicate
/// directly rather than
/// the bare fallthrough
/// after the offered-wager
/// branch, whose exact
/// negation this predicate
/// carries through. It
/// complements
/// [`wager_is_offered`],
/// the sibling over the
/// same wager-range half,
/// and follows
/// [`fold_offer_absent_is_chosen`],
/// its sibling in the
/// legal-action listing.
#[cfg(not(dekki_verus))]
pub fn wager_offer_absent_is_chosen(wager: Option<(u64, u64)>) -> bool {
    wager.is_none()
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent wager-offer branch
// being chosen to exactly no wager range — chosen when
// `wager_range` returned no range, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_offer_absent_is_chosen(wager: Option<(u64, u64)>)
        -> (result: bool)
        ensures
            result == (wager is None),
    {
        wager.is_none()
    }
}

/// Whether the absent
/// all-in-offer branch is
/// chosen in the Hold'em
/// module's legal-action
/// listing: exactly when
/// [`offered_all_in_total`]
/// returned no total
/// (`all_in_total is None`),
/// so no AllIn action is
/// listed. Only a present
/// all-in total lists the
/// AllIn action instead.
/// The Hold'em module
/// calls this for its
/// production all-in-offer
/// decision inside
/// `legal_actions`, so
/// listing no AllIn action
/// keys on the proved
/// predicate directly
/// rather than the bare
/// fallthrough after the
/// offered-all-in branch,
/// whose exact negation
/// this predicate carries
/// through. It complements
/// [`all_in_is_offered`],
/// the sibling over the
/// same all-in-total half,
/// and follows
/// [`wager_offer_absent_is_chosen`],
/// its sibling in the
/// legal-action listing.
#[cfg(not(dekki_verus))]
pub fn all_in_offer_absent_is_chosen(all_in_total: Option<u64>) -> bool {
    all_in_total.is_none()
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent all-in-offer branch
// being chosen to exactly no all-in total — chosen when
// `offered_all_in_total` returned no total, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn all_in_offer_absent_is_chosen(all_in_total: Option<u64>)
        -> (result: bool)
        ensures
            result == (all_in_total is None),
    {
        all_in_total.is_none()
    }
}

/// Whether the absent
/// river-aggressor-shows-first
/// branch is chosen in the
/// Hold'em module's
/// `evaluate_showdown`:
/// exactly when no river
/// aggressor is present, or
/// the aggressor is not
/// listed among the ranked
/// contenders, so the first
/// shower is instead the
/// first contender clockwise
/// from the button. Only a
/// present, listed river
/// aggressor shows first
/// instead. The Hold'em
/// module calls this for its
/// production first-shower
/// decision inside
/// `evaluate_showdown`, so
/// falling back to the
/// clockwise search keys on
/// the proved predicate
/// directly rather than the
/// bare fallthrough after the
/// river-aggressor branch,
/// whose exact negation this
/// predicate carries
/// through. It complements
/// [`river_aggressor_shows_first`],
/// the sibling over the same
/// aggressor-presence and
/// listed-contender halves,
/// and follows
/// [`all_in_offer_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn river_aggressor_shows_first_absent_is_chosen(
    has_river_aggressor: bool,
    is_listed_contender: bool,
) -> bool {
    !(has_river_aggressor && is_listed_contender)
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent
// river-aggressor-shows-first branch being chosen to
// exactly no present, listed river aggressor — chosen
// when either half fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn river_aggressor_shows_first_absent_is_chosen(
        has_river_aggressor: bool,
        is_listed_contender: bool,
    )
        -> (result: bool)
        ensures
            result == !(has_river_aggressor && is_listed_contender),
    {
        !(has_river_aggressor && is_listed_contender)
    }
}

/// Whether the absent
/// contender-drop branch is
/// chosen in the Hold'em
/// module's
/// `evaluate_showdown`:
/// exactly when the contender
/// is admissible and has hole
/// cards, so the contender is
/// rankable and proceeds to
/// hole-card evaluation
/// instead of being dropped.
/// A contender failing either
/// half is dropped instead.
/// The Hold'em module calls
/// this for its production
/// contender-drop decision
/// inside `evaluate_showdown`,
/// so proceeding to evaluate
/// the contender keys on the
/// proved predicate directly
/// rather than the bare
/// fallthrough after the
/// contender-drop branch,
/// whose exact negation this
/// predicate carries through.
/// It complements
/// [`contender_drop_is_chosen`],
/// the sibling over the same
/// admissibility and
/// hole-card halves, and
/// follows
/// [`river_aggressor_shows_first_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn contender_drop_absent_is_chosen(admissible: bool, has_hole_cards: bool) -> bool {
    admissible && has_hole_cards
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent contender-drop
// branch being chosen to exactly a rankable contender —
// chosen when both halves hold, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn contender_drop_absent_is_chosen(admissible: bool, has_hole_cards: bool)
        -> (result: bool)
        ensures
            result == (admissible && has_hole_cards),
    {
        admissible && has_hole_cards
    }
}

/// Whether the absent
/// show-seat-drop branch is
/// chosen in the Hold'em
/// module's
/// `evaluate_showdown`:
/// exactly when the seat in
/// show order is ranked, so
/// it proceeds to the
/// reveal/muck decision
/// instead of being dropped.
/// A seat with no ranked
/// entry is dropped instead.
/// The Hold'em module calls
/// this for its production
/// show-seat-drop decision
/// inside `evaluate_showdown`,
/// so proceeding to the
/// reveal/muck decision keys
/// on the proved predicate
/// directly rather than the
/// bare fallthrough after the
/// show-seat-drop branch,
/// whose exact negation this
/// predicate carries through.
/// It complements
/// [`show_seat_drop_is_chosen`],
/// the sibling over the same
/// ranked half, and follows
/// [`contender_drop_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn show_seat_drop_absent_is_chosen(is_ranked: bool) -> bool {
    is_ranked
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent show-seat-drop
// branch being chosen to exactly a ranked seat in show
// order — chosen when the ranked half holds, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn show_seat_drop_absent_is_chosen(is_ranked: bool)
        -> (result: bool)
        ensures
            result == is_ranked,
    {
        is_ranked
    }
}

/// Whether the absent
/// empty-showdown branch is
/// chosen in the Hold'em
/// module's
/// `evaluate_showdown`:
/// exactly when at least one
/// contender was ranked, so
/// it proceeds to show order
/// and reveal instead of
/// returning the empty
/// result. With no ranked
/// contender the empty
/// result is returned
/// instead. The Hold'em
/// module calls this for its
/// production empty-showdown
/// decision inside
/// `evaluate_showdown`, so
/// proceeding to show order
/// and reveal keys on the
/// proved predicate directly
/// rather than the bare
/// fallthrough after the
/// empty-showdown branch,
/// whose exact negation this
/// predicate carries through.
/// It complements
/// [`empty_showdown_is_chosen`],
/// the sibling over the same
/// ranked half, and follows
/// [`show_seat_drop_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn empty_showdown_absent_is_chosen(has_ranked_contender: bool) -> bool {
    has_ranked_contender
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent empty-showdown
// branch being chosen to exactly at least one contender
// being ranked — chosen when the ranked half holds, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn empty_showdown_absent_is_chosen(has_ranked_contender: bool)
        -> (result: bool)
        ensures
            result == has_ranked_contender,
    {
        has_ranked_contender
    }
}

/// Whether the absent
/// show-order-entry branch
/// is chosen in the Hold'em
/// module's `show_order`:
/// exactly when the scanned
/// seat occurs nowhere
/// among the contenders
/// (`contender_occurrences
/// == 0`), so the seat is
/// skipped while the
/// clockwise scan advances
/// instead of entering the
/// show order. Only a listed
/// contender enters the
/// show order instead. The
/// Hold'em module calls this
/// for its production
/// show-order-entry decision
/// inside `show_order`, so
/// skipping an unlisted seat
/// keys on the proved
/// predicate directly rather
/// than the bare fallthrough
/// after the
/// listed-contender branch,
/// whose exact negation this
/// predicate carries through.
/// It complements
/// [`seat_is_listed_contender`],
/// the sibling over the same
/// occurrences half, and
/// follows
/// [`empty_showdown_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn show_order_entry_absent_is_chosen(contender_occurrences: u64) -> bool {
    contender_occurrences == 0
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent show-order-entry
// branch being chosen to exactly the scanned seat occurring
// nowhere among the contenders — chosen when the
// occurrences half is zero, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn show_order_entry_absent_is_chosen(contender_occurrences: u64)
        -> (result: bool)
        ensures
            result == (contender_occurrences == 0),
    {
        contender_occurrences == 0
    }
}

/// Whether the absent
/// contender-listing branch
/// is chosen in the Hold'em
/// module's folded-seat
/// lists: exactly when the
/// seat has folded
/// (`folded`), so the seat
/// is listed among the
/// folded seats pot
/// decomposition consumes
/// instead of among the
/// contenders. Only a seat
/// that has not folded is a
/// contender instead. The
/// Hold'em module calls this
/// for its production
/// folded-listing decision
/// in `current_pots` and at
/// showdown settlement, so
/// listing a folded seat
/// keys on the proved
/// predicate directly rather
/// than the bare negation of
/// [`seat_is_contender`],
/// whose exact negation over
/// the same folded half this
/// predicate carries through.
/// It complements
/// [`seat_is_contender`], the
/// sibling over the same
/// folded half, and follows
/// [`show_order_entry_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn contender_listing_absent_is_chosen(folded: bool) -> bool {
    folded
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent contender-listing
// branch being chosen to exactly the seat having folded —
// chosen when the folded half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn contender_listing_absent_is_chosen(folded: bool)
        -> (result: bool)
        ensures
            result == folded,
    {
        folded
    }
}

/// Whether the absent
/// eligible-seat branch is
/// chosen at the Hold'em
/// deal: exactly when the
/// seat holds no chips
/// (`stack == 0`), so the
/// seat sits out and is
/// marked folded instead of
/// being dealt in as a
/// contender. Only a seat
/// holding chips is eligible
/// instead. The Hold'em
/// module calls this for its
/// production sit-out marking
/// at the deal, so marking a
/// chipless seat folded keys
/// on the proved predicate
/// directly rather than the
/// bare negation of
/// [`seat_is_eligible`],
/// whose exact negation over
/// the same stack this
/// predicate carries through.
/// It complements
/// [`seat_is_eligible`], the
/// sibling over the same
/// stack, and follows
/// [`contender_listing_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn eligible_seat_absent_is_chosen(stack: u64) -> bool {
    stack == 0
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent eligible-seat
// branch being chosen to exactly the seat holding no
// chips — chosen when the stack is zero, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn eligible_seat_absent_is_chosen(stack: u64)
        -> (result: bool)
        ensures
            result == (stack == 0),
    {
        stack == 0
    }
}

/// Whether the absent
/// winner branch is
/// chosen in the Hold'em
/// module's `credits`:
/// exactly when the pot
/// names no winner
/// (`!has_winners`), so
/// the holds-chips half
/// is computed for the
/// winnerless-pot
/// refusal/skip decision
/// instead of being
/// gated off. Only a pot
/// naming at least one
/// winner proceeds to
/// validation instead.
/// The Hold'em module
/// calls this for its
/// production
/// holds-chips gating
/// decision, so gating
/// that half keys on the
/// proved predicate
/// directly rather than
/// the bare negation of
/// the has-winners half,
/// whose exact negation
/// this predicate carries
/// through. It complements
/// [`winnerless_pot_absent_is_chosen`],
/// the sibling over the
/// same has-winners half,
/// and follows
/// [`eligible_seat_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn winner_absent_is_chosen(has_winners: bool) -> bool {
    !has_winners
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent winner branch
// being chosen to exactly the pot naming no winner —
// chosen when the has-winners half is false, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_absent_is_chosen(has_winners: bool)
        -> (result: bool)
        ensures
            result == !has_winners,
    {
        !has_winners
    }
}

/// Whether the absent
/// duplicate-winner branch
/// is chosen in the
/// Hold'em module's
/// `credits`: exactly when
/// the winner is not a
/// duplicate
/// (`!is_duplicate`), so
/// the eligibility half
/// is computed for the
/// winner-admissibility
/// decision instead of
/// being gated off. Only
/// a repeated winner is
/// refused as a duplicate
/// instead. The Hold'em
/// module calls this for
/// its production
/// eligibility gating
/// decision, so gating
/// that half keys on the
/// proved predicate
/// directly rather than
/// the bare negation of
/// the duplicate half,
/// whose exact negation
/// this predicate carries
/// through. It complements
/// [`winner_duplicate_refusal_is_chosen`],
/// the sibling over the
/// same duplicate half,
/// and follows
/// [`winner_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn winner_duplicate_absent_is_chosen(is_duplicate: bool) -> bool {
    !is_duplicate
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent duplicate-winner
// branch being chosen to exactly the winner not being a
// duplicate — chosen when the duplicate half is false,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn winner_duplicate_absent_is_chosen(is_duplicate: bool)
        -> (result: bool)
        ensures
            result == !is_duplicate,
    {
        !is_duplicate
    }
}

/// Whether the absent
/// eligible-contender scan
/// branch is chosen in the
/// Hold'em module's
/// `finish_layer`: exactly
/// when the layer has a
/// single contributor
/// (`single_contributor`),
/// so the eligible-contender
/// half is gated off and the
/// refund half stands
/// instead of the scan
/// running. Only a
/// multi-contributor layer
/// computes the
/// eligible-contender half
/// for the layer-refund
/// decision instead. The
/// Hold'em module calls this
/// for its production
/// eligible-contender gating
/// decision, so gating that
/// half keys on the proved
/// predicate directly rather
/// than the bare
/// single-contributor half,
/// whose exact value this
/// predicate carries
/// through. It follows
/// [`winner_duplicate_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn eligible_contender_scan_absent_is_chosen(single_contributor: bool) -> bool {
    single_contributor
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent eligible-contender
// scan branch being chosen to exactly the layer having a
// single contributor — chosen when the single-contributor
// half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn eligible_contender_scan_absent_is_chosen(single_contributor: bool)
        -> (result: bool)
        ensures
            result == single_contributor,
    {
        single_contributor
    }
}

/// Whether the reopening
/// scan branch is chosen in
/// the Hold'em module's
/// `State::may_raise`:
/// exactly when the seat is
/// seated (`seated`), so the
/// reopening half
/// (`may_raise_after`) is
/// computed for the
/// may-raise decision. An
/// unseated seat never
/// computes the reopening
/// half, so it never
/// indexes per-seat state;
/// the absent reopening
/// scan is what keeps that
/// indexing unreachable.
/// The Hold'em module calls
/// this for its production
/// reopening gating
/// decision, so gating that
/// half keys on the proved
/// predicate directly
/// rather than the bare
/// seated half, whose exact
/// value this predicate
/// carries through. It
/// follows
/// [`eligible_contender_scan_absent_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn may_raise_reopening_scan_is_chosen(seated: bool) -> bool {
    seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the reopening scan branch
// being chosen to exactly the seat being seated — chosen
// when the seated half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn may_raise_reopening_scan_is_chosen(seated: bool)
        -> (result: bool)
        ensures
            result == seated,
    {
        seated
    }
}

/// Whether the live-turn
/// scan branch is chosen in
/// the Hold'em module's
/// `Holdem::legal_options`:
/// exactly when the listing
/// is admissible
/// (`options_admissible`), so
/// the live-turn half
/// (`State::is_live_turn`) is
/// computed for the
/// live-legal-options
/// decision. An inadmissible
/// listing never computes
/// the live-turn half; the
/// absent live-turn scan is
/// what keeps that check
/// unreachable for an
/// unseated seat, a complete
/// hand, or a seat not
/// holding the turn. The
/// Hold'em module calls this
/// for its production
/// live-turn gating
/// decision, so gating that
/// half keys on the proved
/// predicate directly
/// rather than the bare
/// admissible half, whose
/// exact value this
/// predicate carries
/// through. It follows
/// [`may_raise_reopening_scan_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn live_legal_options_live_turn_scan_is_chosen(options_admissible: bool) -> bool {
    options_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the live-turn scan branch
// being chosen to exactly the listing being admissible —
// chosen when the admissible half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn live_legal_options_live_turn_scan_is_chosen(options_admissible: bool)
        -> (result: bool)
        ensures
            result == options_admissible,
    {
        options_admissible
    }
}

/// Whether the live-turn
/// scan branch is chosen in
/// the Hold'em module's
/// `Holdem::apply`: exactly
/// when the action is
/// admissible
/// (`action_admissible`), so
/// the live-turn half
/// (`State::is_live_turn`) is
/// computed for the
/// live-action decision. An
/// inadmissible action never
/// computes the live-turn
/// half; the absent live-turn
/// scan is what keeps that
/// check unreachable for a
/// complete hand, an unseated
/// seat, or a seat not
/// holding the turn. The
/// Hold'em module calls this
/// for its production
/// live-turn gating
/// decision, so gating that
/// half keys on the proved
/// predicate directly rather
/// than the bare admissible
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`live_legal_options_live_turn_scan_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn live_action_live_turn_scan_is_chosen(action_admissible: bool) -> bool {
    action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the live-turn scan branch
// being chosen to exactly the action being admissible —
// chosen when the admissible half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn live_action_live_turn_scan_is_chosen(action_admissible: bool)
        -> (result: bool)
        ensures
            result == action_admissible,
    {
        action_admissible
    }
}

/// Whether the showdown
/// reveal scan branch is
/// chosen in the Hold'em
/// module's
/// `Holdem::card_visible`:
/// exactly when the hole-card
/// owner is seated
/// (`owner_is_seated`), so the
/// reveal half (the
/// folded-array read and the
/// shown/mucked membership
/// scans) is computed for the
/// showdown reveal decision.
/// An unseated owner never
/// computes the reveal half;
/// the absent reveal scan is
/// what keeps that read
/// unreachable for an owner
/// past the table. The
/// Hold'em module calls this
/// for its production reveal
/// gating decision, so gating
/// that half keys on the
/// proved predicate directly
/// rather than the bare seated
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`live_action_live_turn_scan_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn showdown_reveal_scan_is_chosen(owner_is_seated: bool) -> bool {
    owner_is_seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the reveal scan branch being
// chosen to exactly the owner being seated — chosen when
// the seated half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_reveal_scan_is_chosen(owner_is_seated: bool)
        -> (result: bool)
        ensures
            result == owner_is_seated,
    {
        owner_is_seated
    }
}

/// Whether the excess
/// contributor scan branch is
/// chosen in the Hold'em
/// module's
/// `Holdem::current_pots`:
/// exactly when an uncalled
/// excess is present
/// (`has_excess`), so the
/// contributor half (the
/// contributor-membership scan
/// over the contributions) is
/// computed for the virtual
/// excess-return decision. With
/// no excess the contributor
/// half is never computed; the
/// absent contributor scan is
/// what keeps that scan
/// unreachable when there is
/// nothing to return. The
/// Hold'em module calls this
/// for its production
/// contributor gating decision,
/// so gating that half keys on
/// the proved predicate
/// directly rather than the
/// bare excess half, whose
/// exact value this predicate
/// carries through. It follows
/// [`showdown_reveal_scan_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn excess_contributor_scan_is_chosen(has_excess: bool) -> bool {
    has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the contributor scan branch
// being chosen to exactly an excess being present —
// chosen when the excess half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_contributor_scan_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == has_excess,
    {
        has_excess
    }
}

/// Whether the excess entry
/// lookup scan branch is
/// chosen in the Hold'em
/// module's
/// `Holdem::current_pots`:
/// exactly when an uncalled
/// excess is present
/// (`has_excess`), so the
/// contribution-entry lookup
/// scan (the `find` over the
/// contributions in the
/// virtual excess-return
/// let-chain) is computed for
/// the virtual return. With
/// no excess the entry lookup
/// scan is never computed; the
/// absent entry lookup scan is
/// what keeps that scan
/// unreachable when there is
/// nothing to return. The
/// Hold'em module calls this
/// for its production entry
/// lookup gating decision, so
/// gating that scan keys on
/// the proved predicate
/// directly rather than the
/// bare excess half, whose
/// exact value this predicate
/// carries through. It follows
/// [`excess_contributor_scan_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn excess_entry_lookup_scan_is_chosen(has_excess: bool) -> bool {
    has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the entry lookup scan branch
// being chosen to exactly an excess being present —
// chosen when the excess half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_entry_lookup_scan_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == has_excess,
    {
        has_excess
    }
}

/// Whether the wager
/// minimum-target listing
/// branch is chosen in the
/// Hold'em module's
/// `legal_actions`: exactly
/// when a wager range is
/// present (`has_wager`), so
/// destructuring the range
/// for its minimum target in
/// the offered-wager
/// let-chain is computed for
/// listing the WagerTo
/// action. With no wager
/// range the minimum-target
/// listing is never
/// computed; the absent
/// minimum-target listing is
/// what keeps that
/// destructuring unreachable
/// when no wager is offered.
/// The Hold'em module calls
/// this for its production
/// minimum-target listing
/// gating decision, so
/// gating that listing keys
/// on the proved predicate
/// directly rather than the
/// bare wager-presence half,
/// whose exact value this
/// predicate carries
/// through. It follows
/// [`excess_entry_lookup_scan_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn wager_min_target_listing_is_chosen(has_wager: bool) -> bool {
    has_wager
}

// The verified definition: same executable body as above,
// plus the contract pinning the minimum-target listing
// branch being chosen to exactly a wager range being
// present — chosen when the wager-presence half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn wager_min_target_listing_is_chosen(has_wager: bool)
        -> (result: bool)
        ensures
            result == has_wager,
    {
        has_wager
    }
}

/// Whether the uncalled-excess
/// destructuring branch is
/// chosen in the Hold'em
/// module's
/// `Holdem::current_pots`:
/// exactly when an uncalled
/// excess is present
/// (`has_excess`), so
/// destructuring the excess
/// into its seat and amount
/// in the virtual
/// excess-return let-chain
/// is computed for the
/// virtual return. With no
/// excess the destructuring
/// is never computed; the
/// absent destructuring is
/// what keeps that
/// destructuring unreachable
/// when no excess exists.
/// The Hold'em module calls
/// this for its production
/// destructuring gating
/// decision, so gating that
/// destructuring keys on the
/// proved predicate directly
/// rather than the bare
/// excess-presence half,
/// whose exact value this
/// predicate carries
/// through. It follows
/// [`wager_min_target_listing_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn excess_destructuring_is_chosen(has_excess: bool) -> bool {
    has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the destructuring branch
// being chosen to exactly an excess being present —
// chosen when the excess half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_destructuring_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == has_excess,
    {
        has_excess
    }
}

/// Whether the contribution-entry
/// binding branch is chosen in
/// the Hold'em module's
/// `Holdem::current_pots`:
/// exactly when an uncalled
/// excess is present
/// (`has_excess`), so binding
/// the located contribution
/// entry in the virtual
/// excess-return let-chain is
/// computed for the virtual
/// return. With no excess the
/// binding is never computed;
/// the absent binding is what
/// keeps that binding
/// unreachable when no excess
/// exists. The Hold'em module
/// calls this for its
/// production binding gating
/// decision, so gating that
/// binding keys on the proved
/// predicate directly rather
/// than the bare
/// excess-presence half, whose
/// exact value this predicate
/// carries through. It follows
/// [`excess_destructuring_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn excess_entry_binding_is_chosen(has_excess: bool) -> bool {
    has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the entry-binding branch
// being chosen to exactly an excess being present —
// chosen when the excess half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_entry_binding_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == has_excess,
    {
        has_excess
    }
}

/// Whether the contribution
/// update branch is chosen in
/// the Hold'em module's
/// `Holdem::current_pots`:
/// exactly when an uncalled
/// excess is present
/// (`has_excess`), so updating
/// the located contribution
/// entry with the virtual
/// excess return is computed
/// for the virtual return.
/// With no excess the update
/// is never computed; the
/// absent update is what
/// keeps that update
/// unreachable when no excess
/// exists. The Hold'em module
/// calls this for its
/// production update gating
/// decision, so gating that
/// update keys on the proved
/// predicate directly rather
/// than the bare
/// excess-presence half, whose
/// exact value this predicate
/// carries through. It follows
/// [`excess_entry_binding_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn excess_contribution_update_is_chosen(has_excess: bool) -> bool {
    has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the contribution-update branch
// being chosen to exactly an excess being present —
// chosen when the excess half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_contribution_update_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == has_excess,
    {
        has_excess
    }
}

/// Whether the excess-return
/// computation branch is
/// chosen in the Hold'em
/// module's
/// `Holdem::current_pots`:
/// exactly when an uncalled
/// excess is present
/// (`has_excess`), so
/// computing
/// `contribution_after_excess_return`
/// for the located
/// contribution entry is
/// computed for the virtual
/// return. With no excess
/// the computation is never
/// computed; the absent
/// computation is what keeps
/// that computation
/// unreachable when no excess
/// exists. The Hold'em module
/// calls this for its
/// production computation
/// gating decision, so
/// gating that computation
/// keys on the proved
/// predicate directly rather
/// than the bare
/// excess-presence half, whose
/// exact value this predicate
/// carries through. It follows
/// [`excess_contribution_update_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn excess_return_computation_is_chosen(has_excess: bool) -> bool {
    has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the excess-return computation
// branch being chosen to exactly an excess being present —
// chosen when the excess half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_return_computation_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == has_excess,
    {
        has_excess
    }
}

/// Whether the excess entry
/// assignment branch is
/// chosen in the Hold'em
/// module's
/// `Holdem::current_pots`:
/// exactly when an uncalled
/// excess is present
/// (`has_excess`), so
/// assigning the computed
/// virtual return into the
/// located contribution
/// entry is assigned for
/// the virtual return. With
/// no excess the assignment
/// is never assigned; the
/// absent assignment is what
/// keeps that assignment
/// unreachable when no excess
/// exists. The Hold'em module
/// calls this for its
/// production assignment
/// gating decision, so
/// gating that assignment
/// keys on the proved
/// predicate directly rather
/// than the bare
/// excess-presence half, whose
/// exact value this predicate
/// carries through. It follows
/// [`excess_return_computation_is_chosen`],
/// its sibling among the
/// absent-branch gates.
#[cfg(not(dekki_verus))]
pub const fn excess_entry_assignment_is_chosen(has_excess: bool) -> bool {
    has_excess
}

// The verified definition: same executable body as above,
// plus the contract pinning the excess entry assignment
// branch being chosen to exactly an excess being present —
// chosen when the excess half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn excess_entry_assignment_is_chosen(has_excess: bool)
        -> (result: bool)
        ensures
            result == has_excess,
    {
        has_excess
    }
}

/// Whether the winners-clearing
/// step is chosen in the
/// Hold'em module's
/// `Holdem::current_pots`:
/// exactly when the
/// contributions decomposed
/// (`decomposed`), so the
/// decomposed pots are
/// returned with their winners
/// cleared for the mid-hand
/// view. When the
/// contributions did not
/// decompose there are no
/// decomposed pots whose
/// winners could be cleared,
/// and the clearing is never
/// chosen. The Hold'em module
/// calls this for its
/// production winners-clearing
/// gating decision, so gating
/// that clearing keys on the
/// proved predicate directly
/// rather than the bare
/// decomposed half, whose
/// exact value this predicate
/// carries through. It follows
/// [`excess_entry_assignment_is_chosen`],
/// its sibling among the
/// absent-branch gates, and
/// sits beside
/// [`current_pots_decomposition_is_chosen`]
/// in the decomposition
/// branch it gates within.
#[cfg(not(dekki_verus))]
pub const fn current_pots_winners_clearing_is_chosen(decomposed: bool) -> bool {
    decomposed
}

// The verified definition: same executable body as above,
// plus the contract pinning the winners-clearing step
// being chosen to exactly the contributions having
// decomposed — chosen when the decomposed half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn current_pots_winners_clearing_is_chosen(decomposed: bool)
        -> (result: bool)
        ensures
            result == decomposed,
    {
        decomposed
    }
}

/// Whether the decomposed-pots
/// return step is chosen in
/// the Hold'em module's
/// `Holdem::current_pots`:
/// exactly when the
/// contributions decomposed
/// (`decomposed`), so the
/// decomposed pots are
/// returned for the mid-hand
/// view. When the
/// contributions did not
/// decompose there are no
/// decomposed pots to return,
/// and the return is never
/// chosen. The Hold'em module
/// calls this for its
/// production decomposed-pots
/// return gating decision, so
/// gating that return keys on
/// the proved predicate
/// directly rather than the
/// bare decomposed half, whose
/// exact value this predicate
/// carries through. It follows
/// [`current_pots_winners_clearing_is_chosen`],
/// its sibling among the
/// current-pots gates, and
/// sits beside
/// [`current_pots_decomposition_is_chosen`]
/// in the decomposition
/// branch it gates within.
#[cfg(not(dekki_verus))]
pub const fn current_pots_decomposed_return_is_chosen(decomposed: bool) -> bool {
    decomposed
}

// The verified definition: same executable body as above,
// plus the contract pinning the decomposed-pots return step
// being chosen to exactly the contributions having
// decomposed — chosen when the decomposed half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn current_pots_decomposed_return_is_chosen(decomposed: bool)
        -> (result: bool)
        ensures
            result == decomposed,
    {
        decomposed
    }
}

/// Whether the decomposed-pots
/// extraction step is chosen in
/// the Hold'em module's
/// `Holdem::current_pots`:
/// exactly when the
/// contributions decomposed
/// (`decomposed`), so the
/// decomposed pots are
/// extracted for the mid-hand
/// view. When the
/// contributions did not
/// decompose there are no
/// decomposed pots to extract,
/// and the extraction is never
/// chosen. The Hold'em module
/// calls this for its
/// production decomposed-pots
/// extraction gating decision,
/// so gating that extraction
/// keys on the proved
/// predicate directly rather
/// than the bare decomposed
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`current_pots_decomposed_return_is_chosen`],
/// its sibling among the
/// current-pots gates, and
/// sits beside
/// [`current_pots_decomposition_is_chosen`]
/// in the decomposition
/// branch it gates within.
#[cfg(not(dekki_verus))]
pub const fn current_pots_decomposed_extraction_is_chosen(decomposed: bool) -> bool {
    decomposed
}

// The verified definition: same executable body as above,
// plus the contract pinning the decomposed-pots extraction
// step being chosen to exactly the contributions having
// decomposed — chosen when the decomposed half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn current_pots_decomposed_extraction_is_chosen(decomposed: bool)
        -> (result: bool)
        ensures
            result == decomposed,
    {
        decomposed
    }
}

/// Whether the per-pot
/// winners-clear step is chosen
/// in the Hold'em module's
/// `Holdem::current_pots`:
/// exactly when the
/// contributions decomposed
/// (`decomposed`), so each
/// decomposed pot's winners are
/// cleared for the mid-hand
/// view. When the
/// contributions did not
/// decompose there are no
/// decomposed pots whose
/// winners could be cleared,
/// and the clear is never
/// chosen. The Hold'em module
/// calls this for its
/// production per-pot
/// winners-clear gating
/// decision, so gating that
/// clear keys on the proved
/// predicate directly rather
/// than the bare decomposed
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`current_pots_decomposed_extraction_is_chosen`],
/// its sibling among the
/// current-pots gates, and
/// sits beside
/// [`current_pots_winners_clearing_is_chosen`]
/// in the winners-clearing
/// loop it gates within.
#[cfg(not(dekki_verus))]
pub const fn current_pots_winners_clear_is_chosen(decomposed: bool) -> bool {
    decomposed
}

// The verified definition: same executable body as above,
// plus the contract pinning the per-pot winners-clear step
// being chosen to exactly the contributions having
// decomposed — chosen when the decomposed half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn current_pots_winners_clear_is_chosen(decomposed: bool)
        -> (result: bool)
        ensures
            result == decomposed,
    {
        decomposed
    }
}

/// Whether the winners-clearing
/// iteration step is chosen
/// in the Hold'em module's
/// `Holdem::current_pots`:
/// exactly when the
/// contributions decomposed
/// (`decomposed`), so the
/// per-pot loop over the
/// decomposed pots is entered
/// to clear each pot's
/// winners for the mid-hand
/// view. When the
/// contributions did not
/// decompose there are no
/// decomposed pots to iterate
/// over, and the iteration is
/// never chosen. The Hold'em
/// module calls this for its
/// production winners-clearing
/// iteration gating decision,
/// so gating that iteration
/// keys on the proved
/// predicate directly rather
/// than the bare decomposed
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`current_pots_winners_clear_is_chosen`],
/// its sibling among the
/// current-pots gates, and
/// sits beside
/// [`current_pots_winners_clearing_is_chosen`]
/// in the winners-clearing
/// loop it gates entry into.
#[cfg(not(dekki_verus))]
pub const fn current_pots_winners_clearing_iteration_is_chosen(decomposed: bool) -> bool {
    decomposed
}

// The verified definition: same executable body as above,
// plus the contract pinning the winners-clearing iteration
// step being chosen to exactly the contributions having
// decomposed — chosen when the decomposed half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn current_pots_winners_clearing_iteration_is_chosen(decomposed: bool)
        -> (result: bool)
        ensures
            result == decomposed,
    {
        decomposed
    }
}

/// Whether the street-bet
/// credit step is chosen in
/// the Hold'em module's
/// `Holdem::move_to_pot`:
/// exactly when the stack
/// debit succeeded
/// (`stack_debited`), so the
/// amount moved into the pot
/// is credited to the seat's
/// street bet. When the stack
/// debit was refused there
/// are no moved chips to
/// credit, and the credit is
/// never chosen. The Hold'em
/// module calls this for its
/// production street-bet
/// credit gating decision, so
/// gating that credit keys on
/// the proved predicate
/// directly rather than the
/// bare stack-debited half,
/// whose exact value this
/// predicate carries through.
/// It follows
/// [`current_pots_winners_clearing_iteration_is_chosen`],
/// its sibling among the
/// holdem gates, and sits
/// beside
/// [`street_bet_after_moving_to_pot`]
/// in the move-to-pot step it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn move_to_pot_street_bet_credit_is_chosen(stack_debited: bool) -> bool {
    stack_debited
}

// The verified definition: same executable body as above,
// plus the contract pinning the street-bet credit step
// being chosen to exactly the stack debit having
// succeeded — chosen when the stack-debited half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn move_to_pot_street_bet_credit_is_chosen(stack_debited: bool)
        -> (result: bool)
        ensures
            result == stack_debited,
    {
        stack_debited
    }
}

/// Whether the contribution
/// credit step is chosen in
/// the Hold'em module's
/// `Holdem::move_to_pot`:
/// exactly when the stack
/// debit succeeded
/// (`stack_debited`), so the
/// amount moved into the pot
/// is credited to the seat's
/// contribution. When the
/// stack debit was refused
/// there are no moved chips
/// to credit, and the credit
/// is never chosen. The
/// Hold'em module calls this
/// for its production
/// contribution credit gating
/// decision, so gating that
/// credit keys on the proved
/// predicate directly rather
/// than the bare
/// stack-debited half, whose
/// exact value this predicate
/// carries through. It
/// follows
/// [`move_to_pot_street_bet_credit_is_chosen`],
/// its sibling among the
/// holdem gates, and sits
/// beside
/// [`contribution_after_moving_to_pot`]
/// in the move-to-pot step it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn move_to_pot_contribution_credit_is_chosen(stack_debited: bool) -> bool {
    stack_debited
}

// The verified definition: same executable body as above,
// plus the contract pinning the contribution credit step
// being chosen to exactly the stack debit having
// succeeded — chosen when the stack-debited half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn move_to_pot_contribution_credit_is_chosen(stack_debited: bool)
        -> (result: bool)
        ensures
            result == stack_debited,
    {
        stack_debited
    }
}

/// Whether the stack debit
/// step is chosen in the
/// Hold'em module's
/// `Holdem::move_to_pot`:
/// exactly when the stack
/// debit succeeded
/// (`stack_debited`), so the
/// amount moved into the pot
/// is debited from the seat's
/// stack. When the stack
/// debit was refused the
/// amount does not fit the
/// stack behind, and the
/// debit is never chosen. The
/// Hold'em module calls this
/// for its production stack
/// debit gating decision, so
/// gating that debit keys on
/// the proved predicate
/// directly rather than the
/// bare stack-debited half,
/// whose exact value this
/// predicate carries through.
/// It follows
/// [`move_to_pot_contribution_credit_is_chosen`],
/// its sibling among the
/// holdem gates, and sits
/// beside
/// [`stack_after_moving_to_pot`]
/// in the move-to-pot step it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn move_to_pot_stack_debit_is_chosen(stack_debited: bool) -> bool {
    stack_debited
}

// The verified definition: same executable body as above,
// plus the contract pinning the stack debit step being
// chosen to exactly the stack debit having succeeded —
// chosen when the stack-debited half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn move_to_pot_stack_debit_is_chosen(stack_debited: bool)
        -> (result: bool)
        ensures
            result == stack_debited,
    {
        stack_debited
    }
}

/// Whether the success return
/// step is chosen in the
/// Hold'em module's
/// `Holdem::move_to_pot`:
/// exactly when the stack
/// debit succeeded
/// (`stack_debited`), so the
/// completed move into the
/// pot returns success. When
/// the stack debit was
/// refused the amount does
/// not fit the stack behind,
/// and the success return is
/// never chosen. The Hold'em
/// module calls this for its
/// production success return
/// gating decision, so gating
/// that return keys on the
/// proved predicate directly
/// rather than the bare
/// stack-debited half, whose
/// exact value this predicate
/// carries through. It
/// follows
/// [`move_to_pot_stack_debit_is_chosen`],
/// its sibling among the
/// holdem gates, and sits
/// beside
/// [`stack_after_moving_to_pot`]
/// in the move-to-pot step it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn move_to_pot_success_return_is_chosen(stack_debited: bool) -> bool {
    stack_debited
}

// The verified definition: same executable body as above,
// plus the contract pinning the success return step being
// chosen to exactly the stack debit having succeeded —
// chosen when the stack-debited half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn move_to_pot_success_return_is_chosen(stack_debited: bool)
        -> (result: bool)
        ensures
            result == stack_debited,
    {
        stack_debited
    }
}

/// Whether the additional-chips
/// computation step is chosen
/// in the Hold'em module's
/// `Holdem::check_wager`:
/// exactly when the wager is
/// admissible (`is_admissible`),
/// so the chips the wager
/// moves are computed. When
/// the wager is not admissible
/// it is refused before that
/// step, and the computation
/// is never chosen. The
/// Hold'em module calls this
/// for its production
/// additional-chips gating
/// decision, so gating that
/// computation keys on the
/// proved predicate directly
/// rather than the bare
/// admissible half, whose
/// exact value this predicate
/// carries through. It follows
/// [`move_to_pot_success_return_is_chosen`],
/// its sibling among the
/// holdem gates, and sits
/// beside
/// [`wager_additional_chips`]
/// in the check-wager step it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn check_wager_additional_chips_is_chosen(is_admissible: bool) -> bool {
    is_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the additional-chips
// computation step being chosen to exactly the wager
// being admissible — chosen when the admissible half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn check_wager_additional_chips_is_chosen(is_admissible: bool)
        -> (result: bool)
        ensures
            result == is_admissible,
    {
        is_admissible
    }
}

/// Whether the success return
/// step is chosen in the
/// Hold'em module's
/// `Holdem::check_wager`:
/// exactly when the wager is
/// admissible (`is_admissible`),
/// so the additional chips and
/// full-raise classification
/// are returned. When the
/// wager is not admissible it
/// is refused before that
/// step, and the success
/// return is never chosen. The
/// Hold'em module calls this
/// for its production success
/// return gating decision, so
/// gating that return keys on
/// the proved predicate
/// directly rather than the
/// bare admissible half, whose
/// exact value this predicate
/// carries through. It follows
/// [`check_wager_additional_chips_is_chosen`],
/// its sibling among the
/// holdem gates, and sits
/// beside it in the
/// check-wager step it gates
/// entry into.
#[cfg(not(dekki_verus))]
pub const fn check_wager_success_return_is_chosen(is_admissible: bool) -> bool {
    is_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the success return step being
// chosen to exactly the wager being admissible — chosen
// when the admissible half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn check_wager_success_return_is_chosen(is_admissible: bool)
        -> (result: bool)
        ensures
            result == is_admissible,
    {
        is_admissible
    }
}

/// Whether the full-raise
/// classification step is
/// chosen in the Hold'em
/// module's
/// `Holdem::check_wager`:
/// exactly when the wager is
/// admissible
/// (`is_admissible`), so the
/// wager is classified full
/// or short for the success
/// return. When the wager is
/// not admissible it is
/// refused before that step,
/// and the classification is
/// never chosen. The Hold'em
/// module calls this for its
/// production full-raise
/// classification gating
/// decision, so gating that
/// classification keys on the
/// proved predicate directly
/// rather than the bare
/// admissible half, whose
/// exact value this predicate
/// carries through. It
/// follows
/// [`check_wager_success_return_is_chosen`],
/// its sibling among the
/// holdem gates, and sits
/// beside it in the
/// check-wager step it gates
/// entry into.
#[cfg(not(dekki_verus))]
pub const fn check_wager_full_raise_classification_is_chosen(is_admissible: bool) -> bool {
    is_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the full-raise classification
// step being chosen to exactly the wager being admissible
// — chosen when the admissible half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn check_wager_full_raise_classification_is_chosen(is_admissible: bool)
        -> (result: bool)
        ensures
            result == is_admissible,
    {
        is_admissible
    }
}

/// Whether the
/// last-full-raise resize
/// step is chosen in the
/// Hold'em module's
/// `Holdem::apply_wager`:
/// exactly when the wager
/// is a full raise
/// (`full_raise`), so
/// `last_full_raise` is
/// resized to the wager's
/// size over the current
/// bet. When the wager is
/// a short all-in the
/// resize is never chosen
/// and `last_full_raise`
/// keeps its previous
/// value, exactly what
/// [`next_last_full_raise`]
/// returns for that arm.
/// The Hold'em module
/// calls this for its
/// production
/// last-full-raise resize
/// gating decision, so
/// gating that resize keys
/// on the proved predicate
/// directly rather than
/// the bare full-raise
/// flag, whose exact value
/// this predicate carries
/// through. It follows
/// [`check_wager_full_raise_classification_is_chosen`],
/// its sibling among the
/// holdem gates, and sits
/// beside it in the
/// apply-wager step it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn apply_wager_last_full_raise_resize_is_chosen(full_raise: bool) -> bool {
    full_raise
}

// The verified definition: same executable body as above,
// plus the contract pinning the last-full-raise resize
// step being chosen to exactly the wager being a full
// raise — chosen when the full-raise half is true, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_wager_last_full_raise_resize_is_chosen(full_raise: bool)
        -> (result: bool)
        ensures
            result == full_raise,
    {
        full_raise
    }
}

/// Whether the absent
/// last-full-raise resize
/// branch is chosen in
/// the Hold'em module's
/// `Holdem::apply_wager`:
/// exactly when the wager
/// is not a full raise
/// (`full_raise`), so a
/// short all-in leaves
/// `last_full_raise`
/// unchanged. When the
/// wager is a full raise,
/// the absent branch is
/// never chosen and
/// `last_full_raise` is
/// resized instead. The
/// Hold'em module calls
/// this for its production
/// last-full-raise resize
/// gating decision, so
/// leaving the recorded
/// raise size untouched
/// keys on the proved
/// predicate directly
/// rather than the bare
/// fallthrough after the
/// resize branch, whose
/// negation this predicate
/// carries through. It
/// complements
/// [`apply_wager_last_full_raise_resize_is_chosen`],
/// the sibling over the
/// same full-raise half.
#[cfg(not(dekki_verus))]
pub const fn apply_wager_last_full_raise_resize_absent_is_chosen(full_raise: bool) -> bool {
    !full_raise
}

// The verified definition: same executable body as above,
// plus the contract pinning the absent last-full-raise
// resize branch being chosen to exactly the wager not
// being a full raise — chosen when the full-raise half
// fails, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_wager_last_full_raise_resize_absent_is_chosen(full_raise: bool)
        -> (result: bool)
        ensures
            result == !full_raise,
    {
        !full_raise
    }
}

/// Whether the current-bet
/// update step is chosen in
/// the Hold'em module's
/// `Holdem::apply_wager`:
/// exactly when the wager
/// target sits above the
/// current bet
/// (`target_above_current_bet`),
/// so `current_bet` moves
/// up to the target. When
/// the target does not sit
/// above the current bet
/// the update is never
/// chosen. The Hold'em
/// module calls this for
/// its production
/// current-bet update
/// gating decision, so
/// moving `current_bet` to
/// the target keys on the
/// proved predicate
/// directly rather than
/// the bare
/// target-above-current-bet
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`apply_wager_last_full_raise_resize_absent_is_chosen`],
/// its sibling among the
/// apply-wager gates, in
/// the step after the
/// last-full-raise resize
/// branch it gates entry
/// into.
#[cfg(not(dekki_verus))]
pub const fn apply_wager_current_bet_update_is_chosen(target_above_current_bet: bool) -> bool {
    target_above_current_bet
}

// The verified definition: same executable body as above,
// plus the contract pinning the current-bet update step
// being chosen to exactly the wager target sitting above
// the current bet — chosen when the
// target-above-current-bet half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_wager_current_bet_update_is_chosen(target_above_current_bet: bool)
        -> (result: bool)
        ensures
            result == target_above_current_bet,
    {
        target_above_current_bet
    }
}

/// Whether the street-bet
/// update step is chosen in
/// the Hold'em module's
/// `Holdem::apply_wager`:
/// exactly when the wager
/// target equals the seat's
/// street bet
/// (`target_equals_street_bet`),
/// so this step records
/// `street_bet` at the
/// target. Both
/// `apply_wager` callers
/// call `move_to_pot` first
/// with the delta up to
/// the target, and
/// `move_to_pot` credits
/// `street_bet` by that
/// amount, so `street_bet`
/// already equals the
/// target when this step
/// runs and it confirms
/// that value rather than
/// moving it up. When the
/// target does not equal
/// the street bet the
/// update is never chosen.
/// The Hold'em module calls
/// this for its production
/// street-bet update
/// gating decision, so
/// recording `street_bet`
/// at the target keys on
/// the proved predicate
/// directly rather than
/// the bare
/// target-equals-street-bet
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`apply_wager_current_bet_update_is_chosen`],
/// its sibling among the
/// apply-wager gates, in
/// the step after the
/// current-bet update it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn apply_wager_street_bet_update_is_chosen(target_equals_street_bet: bool) -> bool {
    target_equals_street_bet
}

// The verified definition: same executable body as above,
// plus the contract pinning the street-bet update step
// being chosen to exactly the wager target equaling the
// street bet (which `move_to_pot` has already credited
// up to the target before `apply_wager` runs) — chosen
// when the target-equals-street-bet half is true, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_wager_street_bet_update_is_chosen(target_equals_street_bet: bool)
        -> (result: bool)
        ensures
            result == target_equals_street_bet,
    {
        target_equals_street_bet
    }
}

/// Whether the last-acted-bet
/// update step is chosen in
/// the Hold'em module's
/// `Holdem::apply_wager`:
/// exactly when the wager
/// target equals the seat's
/// street bet
/// (`target_equals_street_bet`),
/// so this step records
/// `last_acted_bet` at the
/// target. The street-bet
/// update step just before
/// it records `street_bet`
/// at the target in both
/// of its arms (and both
/// `apply_wager` callers
/// call `move_to_pot`
/// first, which credits
/// `street_bet` up to the
/// target), so `street_bet`
/// already equals the
/// target when this step
/// runs and the marker it
/// records equals the
/// street bet, as the
/// `last_acted_bet`
/// invariant requires. When
/// the target does not
/// equal the street bet
/// the update is never
/// chosen. The Hold'em
/// module calls this for
/// its production
/// last-acted-bet update
/// gating decision, so
/// recording `last_acted_bet`
/// at the target keys on
/// the proved predicate
/// directly rather than
/// the bare
/// target-equals-street-bet
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`apply_wager_street_bet_update_is_chosen`],
/// its sibling among the
/// apply-wager gates, in
/// the step after the
/// street-bet update it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn apply_wager_last_acted_bet_update_is_chosen(target_equals_street_bet: bool) -> bool {
    target_equals_street_bet
}

// The verified definition: same executable body as above,
// plus the contract pinning the last-acted-bet update step
// being chosen to exactly the wager target equaling the
// street bet (which the street-bet update step just before
// it has recorded at the target, after `move_to_pot`
// credited it up to the target) — chosen when the
// target-equals-street-bet half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_wager_last_acted_bet_update_is_chosen(target_equals_street_bet: bool)
        -> (result: bool)
        ensures
            result == target_equals_street_bet,
    {
        target_equals_street_bet
    }
}

/// Whether the last-aggressor
/// update step is chosen in
/// the Hold'em module's
/// `Holdem::apply_wager`:
/// exactly when the wager
/// target equals the current
/// bet (`target_equals_current_bet`),
/// so this step records
/// `last_aggressor` as the
/// wagering seat. The
/// current-bet update step
/// earlier in `apply_wager`
/// records `current_bet` at
/// the target in both of
/// its arms, so the current
/// bet already equals the
/// target when this step
/// runs and the wagering
/// seat is necessarily the
/// last aggressor. When the
/// target does not equal
/// the current bet the
/// update is never chosen.
/// The Hold'em module calls
/// this for its production
/// last-aggressor update
/// gating decision, so
/// recording `last_aggressor`
/// keys on the proved
/// predicate directly rather
/// than the bare
/// target-equals-current-bet
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`apply_wager_last_acted_bet_update_is_chosen`],
/// its sibling among the
/// apply-wager gates, in
/// the step after the
/// last-acted-bet update it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn apply_wager_last_aggressor_update_is_chosen(target_equals_current_bet: bool) -> bool {
    target_equals_current_bet
}

// The verified definition: same executable body as above,
// plus the contract pinning the last-aggressor update step
// being chosen to exactly the wager target equaling the
// current bet (which the current-bet update step earlier in
// `apply_wager` has recorded at the target) — chosen when
// the target-equals-current-bet half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_wager_last_aggressor_update_is_chosen(target_equals_current_bet: bool)
        -> (result: bool)
        ensures
            result == target_equals_current_bet,
    {
        target_equals_current_bet
    }
}

/// Whether the street-bet
/// reset step is chosen in
/// the Hold'em module's
/// `Holdem::close_streets`:
/// exactly when multiple
/// contenders remain
/// (`multiple_contenders_remain`),
/// so this step clears
/// every seat's `street_bet`
/// as the street reset
/// begins. The fold-win
/// branch earlier in
/// `close_streets` returns
/// when a sole contender
/// remains, so multiple
/// contenders necessarily
/// remain when this step
/// runs and the reset is
/// always chosen. When
/// multiple contenders do
/// not remain the reset is
/// never chosen. The
/// Hold'em module calls
/// this for its production
/// street-bet reset gating
/// decision, so clearing
/// `street_bet` keys on the
/// proved predicate
/// directly rather than the
/// bare
/// multiple-contenders-remain
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`apply_wager_last_aggressor_update_is_chosen`],
/// its sibling among the
/// apply-wager gates, in
/// the street reset after
/// the wagering steps it
/// gates entry into.
#[cfg(not(dekki_verus))]
pub const fn close_streets_street_bet_reset_is_chosen(multiple_contenders_remain: bool) -> bool {
    multiple_contenders_remain
}

// The verified definition: same executable body as above,
// plus the contract pinning the street-bet reset step
// being chosen to exactly multiple contenders remaining
// (which the fold-win branch earlier in `close_streets`
// has established by returning for a sole contender) —
// chosen when the multiple-contenders-remain half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_street_bet_reset_is_chosen(multiple_contenders_remain: bool)
        -> (result: bool)
        ensures
            result == multiple_contenders_remain,
    {
        multiple_contenders_remain
    }
}

/// Whether the current-bet
/// reset step is chosen in
/// the Hold'em module's
/// `Holdem::close_streets`:
/// exactly when multiple
/// contenders remain
/// (`multiple_contenders_remain`),
/// so this step clears
/// `current_bet` as the
/// street reset continues,
/// immediately after the
/// street-bet reset. The
/// fold-win branch earlier
/// in `close_streets`
/// returns when a sole
/// contender remains, so
/// multiple contenders
/// necessarily remain when
/// this step runs and the
/// reset is always chosen.
/// When multiple contenders
/// do not remain the reset
/// is never chosen. The
/// Hold'em module calls
/// this for its production
/// current-bet reset gating
/// decision, so clearing
/// `current_bet` keys on
/// the proved predicate
/// directly rather than the
/// bare
/// multiple-contenders-remain
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`close_streets_street_bet_reset_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the street reset it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_current_bet_reset_is_chosen(multiple_contenders_remain: bool) -> bool {
    multiple_contenders_remain
}

// The verified definition: same executable body as above,
// plus the contract pinning the current-bet reset step
// being chosen to exactly multiple contenders remaining
// (which the fold-win branch earlier in `close_streets`
// has established by returning for a sole contender) —
// chosen when the multiple-contenders-remain half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_current_bet_reset_is_chosen(multiple_contenders_remain: bool)
        -> (result: bool)
        ensures
            result == multiple_contenders_remain,
    {
        multiple_contenders_remain
    }
}

/// Whether the last-full-raise
/// reset step is chosen in
/// the Hold'em module's
/// `Holdem::close_streets`:
/// exactly when multiple
/// contenders remain
/// (`multiple_contenders_remain`),
/// so this step restores
/// `last_full_raise` to the
/// big blind as the street
/// reset continues,
/// immediately after the
/// current-bet reset. The
/// fold-win branch earlier
/// in `close_streets`
/// returns when a sole
/// contender remains, so
/// multiple contenders
/// necessarily remain when
/// this step runs and the
/// reset is always chosen.
/// When multiple contenders
/// do not remain the reset
/// is never chosen. The
/// Hold'em module calls
/// this for its production
/// last-full-raise reset
/// gating decision, so
/// restoring
/// `last_full_raise` keys
/// on the proved predicate
/// directly rather than the
/// bare
/// multiple-contenders-remain
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`close_streets_current_bet_reset_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the street reset it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_last_full_raise_reset_is_chosen(
    multiple_contenders_remain: bool,
) -> bool {
    multiple_contenders_remain
}

// The verified definition: same executable body as above,
// plus the contract pinning the last-full-raise reset step
// being chosen to exactly multiple contenders remaining
// (which the fold-win branch earlier in `close_streets`
// has established by returning for a sole contender) —
// chosen when the multiple-contenders-remain half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_last_full_raise_reset_is_chosen(multiple_contenders_remain: bool)
        -> (result: bool)
        ensures
            result == multiple_contenders_remain,
    {
        multiple_contenders_remain
    }
}

/// Whether the last-acted-bet
/// reset step is chosen in
/// the Hold'em module's
/// `Holdem::close_streets`:
/// exactly when multiple
/// contenders remain
/// (`multiple_contenders_remain`),
/// so this step clears every
/// seat's `last_acted_bet`
/// as the street reset
/// continues, immediately
/// after the last-full-raise
/// reset. The fold-win
/// branch earlier in
/// `close_streets` returns
/// when a sole contender
/// remains, so multiple
/// contenders necessarily
/// remain when this step
/// runs and the reset is
/// always chosen. When
/// multiple contenders do
/// not remain the reset is
/// never chosen. The
/// Hold'em module calls
/// this for its production
/// last-acted-bet reset
/// gating decision, so
/// clearing `last_acted_bet`
/// keys on the proved
/// predicate directly
/// rather than the bare
/// multiple-contenders-remain
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`close_streets_last_full_raise_reset_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the street reset it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_last_acted_bet_reset_is_chosen(
    multiple_contenders_remain: bool,
) -> bool {
    multiple_contenders_remain
}

// The verified definition: same executable body as above,
// plus the contract pinning the last-acted-bet reset step
// being chosen to exactly multiple contenders remaining
// (which the fold-win branch earlier in `close_streets`
// has established by returning for a sole contender) —
// chosen when the multiple-contenders-remain half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_last_acted_bet_reset_is_chosen(multiple_contenders_remain: bool)
        -> (result: bool)
        ensures
            result == multiple_contenders_remain,
    {
        multiple_contenders_remain
    }
}

/// Whether the last-aggressor
/// reset step is chosen in
/// the Hold'em module's
/// `Holdem::close_streets`:
/// exactly when multiple
/// contenders remain
/// (`multiple_contenders_remain`),
/// so this step clears
/// `last_aggressor` as the
/// street reset continues,
/// immediately after the
/// last-acted-bet reset. The
/// fold-win branch earlier in
/// `close_streets` returns
/// when a sole contender
/// remains, so multiple
/// contenders necessarily
/// remain when this step
/// runs and the reset is
/// always chosen. When
/// multiple contenders do
/// not remain the reset is
/// never chosen. The
/// Hold'em module calls
/// this for its production
/// last-aggressor reset
/// gating decision, so
/// clearing `last_aggressor`
/// keys on the proved
/// predicate directly
/// rather than the bare
/// multiple-contenders-remain
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`close_streets_last_acted_bet_reset_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the street reset it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_last_aggressor_reset_is_chosen(
    multiple_contenders_remain: bool,
) -> bool {
    multiple_contenders_remain
}

// The verified definition: same executable body as above,
// plus the contract pinning the last-aggressor reset step
// being chosen to exactly multiple contenders remaining
// (which the fold-win branch earlier in `close_streets`
// has established by returning for a sole contender) —
// chosen when the multiple-contenders-remain half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_last_aggressor_reset_is_chosen(multiple_contenders_remain: bool)
        -> (result: bool)
        ensures
            result == multiple_contenders_remain,
    {
        multiple_contenders_remain
    }
}

/// Whether the river-aggressor
/// reset step is chosen in
/// the Hold'em module's
/// `Holdem::close_streets`:
/// exactly when the closing
/// street is not the river
/// (`street_is_not_river`), so
/// this step clears
/// `river_aggressor` as the
/// next street starts,
/// immediately after the
/// river-showdown branch. The
/// river branch earlier in
/// `close_streets` returns to
/// showdown when the closing
/// street is the river, so it
/// is necessarily not the
/// river when this step runs
/// and the reset is always
/// chosen. When the closing
/// street is the river the
/// reset is never chosen, so
/// `river_aggressor` survives
/// to order the showdown
/// reveal. The Hold'em module
/// calls this for its
/// production river-aggressor
/// reset gating decision, so
/// clearing `river_aggressor`
/// keys on the proved
/// predicate directly rather
/// than the bare
/// street-is-not-river half,
/// whose exact value this
/// predicate carries through.
/// It follows
/// [`close_streets_last_aggressor_reset_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the street reset it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_river_aggressor_reset_is_chosen(street_is_not_river: bool) -> bool {
    street_is_not_river
}

// The verified definition: same executable body as above,
// plus the contract pinning the river-aggressor reset step
// being chosen to exactly the closing street not being
// the river (which the river-showdown branch earlier in
// `close_streets` has established by returning to
// showdown for a river close) — chosen when the
// street-is-not-river half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_river_aggressor_reset_is_chosen(street_is_not_river: bool)
        -> (result: bool)
        ensures
            result == street_is_not_river,
    {
        street_is_not_river
    }
}

/// Whether the street-advance
/// step is chosen in the
/// Hold'em module's
/// `Holdem::close_streets`:
/// exactly when the closing
/// street is not the river
/// (`street_is_not_river`), so
/// this step advances
/// `street` to the next
/// street (preflop to flop,
/// flop to turn, turn to
/// river), immediately after
/// the river-aggressor reset.
/// The river branch earlier in
/// `close_streets` returns to
/// showdown when the closing
/// street is the river, so it
/// is necessarily not the
/// river when this step runs
/// and the advance is always
/// chosen. When the closing
/// street is the river the
/// advance is never chosen, so
/// `street` stays on the
/// river for showdown. The
/// Hold'em module calls this
/// for its production
/// street-advance gating
/// decision, so advancing
/// `street` keys on the
/// proved predicate directly
/// rather than the bare
/// street-is-not-river half,
/// whose exact value this
/// predicate carries through.
/// It follows
/// [`close_streets_river_aggressor_reset_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the street advance it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_street_advance_is_chosen(street_is_not_river: bool) -> bool {
    street_is_not_river
}

// The verified definition: same executable body as above,
// plus the contract pinning the street-advance step
// being chosen to exactly the closing street not being
// the river (which the river-showdown branch earlier in
// `close_streets` has established by returning to
// showdown for a river close) — chosen when the
// street-is-not-river half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_street_advance_is_chosen(street_is_not_river: bool)
        -> (result: bool)
        ensures
            result == street_is_not_river,
    {
        street_is_not_river
    }
}

/// Whether the board-deal
/// step is chosen in the
/// Hold'em module's
/// `Holdem::close_streets`:
/// exactly when the closing
/// street is not the river
/// (`street_is_not_river`), so
/// this step deals the board
/// cards for the newly
/// advanced street,
/// immediately after the
/// street advance. The river
/// branch earlier in
/// `close_streets` returns to
/// showdown when the closing
/// street is the river, so it
/// is necessarily not the
/// river when this step runs
/// and the board deal is
/// always chosen. When the
/// closing street is the
/// river the board deal is
/// never chosen, so no
/// further board cards are
/// dealt past the river. The
/// Hold'em module calls this
/// for its production
/// board-deal gating
/// decision, so dealing the
/// board keys on the proved
/// predicate directly rather
/// than the bare
/// street-is-not-river half,
/// whose exact value this
/// predicate carries through.
/// It follows
/// [`close_streets_street_advance_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the board deal it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_board_deal_is_chosen(street_is_not_river: bool) -> bool {
    street_is_not_river
}

// The verified definition: same executable body as above,
// plus the contract pinning the board-deal step being
// chosen to exactly the closing street not being the
// river (which the river-showdown branch earlier in
// `close_streets` has established by returning to
// showdown for a river close) — chosen when the
// street-is-not-river half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_board_deal_is_chosen(street_is_not_river: bool)
        -> (result: bool)
        ensures
            result == street_is_not_river,
    {
        street_is_not_river
    }
}

/// Whether the BoardDealt
/// event step is chosen in
/// the Hold'em module's
/// `Holdem::close_streets`:
/// exactly when the closing
/// street is not the river
/// (`street_is_not_river`), so
/// this step records the
/// `BoardDealt` event for the
/// newly advanced street,
/// immediately after the
/// board deal. The river
/// branch earlier in
/// `close_streets` returns to
/// showdown when the closing
/// street is the river, so it
/// is necessarily not the
/// river when this step runs
/// and the BoardDealt event
/// is always chosen. When the
/// closing street is the
/// river the BoardDealt event
/// is never chosen, so no
/// board-dealt event is
/// recorded past the river.
/// The Hold'em module calls
/// this for its production
/// BoardDealt-event gating
/// decision, so recording the
/// event keys on the proved
/// predicate directly rather
/// than the bare
/// street-is-not-river half,
/// whose exact value this
/// predicate carries through.
/// It follows
/// [`close_streets_board_deal_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the board deal it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_board_dealt_event_is_chosen(street_is_not_river: bool) -> bool {
    street_is_not_river
}

// The verified definition: same executable body as above,
// plus the contract pinning the BoardDealt event step
// being chosen to exactly the closing street not being
// the river (which the river-showdown branch earlier in
// `close_streets` has established by returning to
// showdown for a river close) — chosen when the
// street-is-not-river half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_board_dealt_event_is_chosen(street_is_not_river: bool)
        -> (result: bool)
        ensures
            result == street_is_not_river,
    {
        street_is_not_river
    }
}

/// Whether the turn-seating
/// step is chosen in the
/// Hold'em module's
/// `Holdem::close_streets`:
/// exactly when betting
/// resumes on the newly
/// advanced street
/// (`betting_resumes`), so
/// this step seats the turn
/// at the first seat needing
/// action clockwise from the
/// button, immediately after
/// the BoardDealt event. The
/// betting-resumption branch
/// around this step is only
/// entered when betting
/// resumes, so it is
/// necessarily resumed when
/// this step runs and the
/// turn seating is always
/// chosen. When betting does
/// not resume the turn
/// seating is never chosen,
/// so no turn is seated
/// before the all-in runout.
/// The Hold'em module calls
/// this for its production
/// turn-seating gating
/// decision, so seating the
/// turn keys on the proved
/// predicate directly rather
/// than the bare
/// betting-resumes half,
/// whose exact value this
/// predicate carries through.
/// It follows
/// [`close_streets_board_dealt_event_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the BoardDealt event it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_turn_seating_is_chosen(betting_resumes: bool) -> bool {
    betting_resumes
}

// The verified definition: same executable body as above,
// plus the contract pinning the turn-seating step being
// chosen to exactly betting resuming on the newly
// advanced street (which the betting-resumption branch
// around this step in `close_streets` has established by
// only being entered when betting resumes) — chosen when
// the betting-resumes half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_turn_seating_is_chosen(betting_resumes: bool)
        -> (result: bool)
        ensures
            result == betting_resumes,
    {
        betting_resumes
    }
}

/// Whether the resumption-return
/// step is chosen in the
/// Hold'em module's
/// `Holdem::close_streets`:
/// exactly when betting
/// resumes on the newly
/// advanced street
/// (`betting_resumes`), so
/// this step returns success
/// after seating the turn,
/// ending the street close
/// with betting live on the
/// new street. The
/// betting-resumption branch
/// around this step is only
/// entered when betting
/// resumes, so it is
/// necessarily resumed when
/// this step runs and the
/// resumption return is
/// always chosen. When
/// betting does not resume
/// the resumption return is
/// never chosen, so the
/// all-in runout loops to
/// close the next street
/// instead. The Hold'em
/// module calls this for its
/// production
/// resumption-return gating
/// decision, so returning
/// after seating the turn
/// keys on the proved
/// predicate directly rather
/// than the bare
/// betting-resumes half,
/// whose exact value this
/// predicate carries through.
/// It follows
/// [`close_streets_turn_seating_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the turn seating it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn close_streets_resumption_return_is_chosen(betting_resumes: bool) -> bool {
    betting_resumes
}

// The verified definition: same executable body as above,
// plus the contract pinning the resumption-return step
// being chosen to exactly betting resuming on the newly
// advanced street (which the betting-resumption branch
// around this step in `close_streets` has established by
// only being entered when betting resumes) — chosen when
// the betting-resumes half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_resumption_return_is_chosen(betting_resumes: bool)
        -> (result: bool)
        ensures
            result == betting_resumes,
    {
        betting_resumes
    }
}

/// Whether the runout-continuation
/// step is chosen in the
/// Hold'em module's
/// `Holdem::close_streets`:
/// exactly when betting does
/// not resume on the newly
/// advanced street
/// (`betting_does_not_resume`),
/// so this step falls through
/// to the next loop iteration,
/// closing the new street at
/// once in the all-in runout.
/// The all-in runout branch
/// around this step is only
/// entered when betting does
/// not resume, so it is
/// necessarily not resumed
/// when this step runs and
/// the runout continuation is
/// always chosen. When
/// betting resumes the runout
/// continuation is never
/// chosen, so the resumption
/// return ends the street
/// close instead. The Hold'em
/// module calls this for its
/// production
/// runout-continuation gating
/// decision, so looping to
/// close the next street keys
/// on the proved predicate
/// directly rather than the
/// bare betting-does-not-resume
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`close_streets_resumption_return_is_chosen`],
/// its sibling among the
/// close-streets gates, in
/// the resumption return it
/// complements.
#[cfg(not(dekki_verus))]
pub const fn close_streets_runout_continuation_is_chosen(betting_does_not_resume: bool) -> bool {
    betting_does_not_resume
}

// The verified definition: same executable body as above,
// plus the contract pinning the runout-continuation step
// being chosen to exactly betting not resuming on the
// newly advanced street (which the all-in runout branch
// around this step in `close_streets` has established by
// only being entered when betting does not resume) —
// chosen when the betting-does-not-resume half is true,
// and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn close_streets_runout_continuation_is_chosen(betting_does_not_resume: bool)
        -> (result: bool)
        ensures
            result == betting_does_not_resume,
    {
        betting_does_not_resume
    }
}

/// Whether the
/// contribution-clearing step
/// is chosen in the Hold'em
/// module's
/// `Holdem::fold_win`:
/// exactly when it is a fold
/// win (`fold_win`), so this
/// step clears every seat's
/// contribution after the
/// whole-pot credit settles
/// the sole contender. This
/// settlement is only called
/// from the fold-win branch
/// in `close_streets` when a
/// sole contender remains, so
/// it is necessarily a fold
/// win when this step runs
/// and the contribution
/// clearing is always chosen.
/// When multiple contenders
/// remain the contribution
/// clearing is never chosen,
/// so the street reset in
/// `close_streets` proceeds
/// instead. The Hold'em
/// module calls this for its
/// production
/// contribution-clearing
/// gating decision, so
/// clearing the contributions
/// keys on the proved
/// predicate directly rather
/// than the bare fold-win
/// half, whose exact value
/// this predicate carries
/// through. It follows
/// [`close_streets_runout_continuation_is_chosen`],
/// the last of the
/// close-streets gates, as
/// the fold-win settlement
/// clearing begins.
#[cfg(not(dekki_verus))]
pub const fn fold_win_contribution_clear_is_chosen(fold_win: bool) -> bool {
    fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the contribution-clearing step
// being chosen to exactly a fold win (which the fold-win
// branch in `close_streets` has established by only
// calling this settlement when a sole contender remains)
// — chosen when the fold-win half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_contribution_clear_is_chosen(fold_win: bool)
        -> (result: bool)
        ensures
            result == fold_win,
    {
        fold_win
    }
}

/// Whether the
/// street-bet-clearing step
/// is chosen in the Hold'em
/// module's
/// `Holdem::fold_win`:
/// exactly when it is a fold
/// win (`fold_win`), so this
/// step clears every seat's
/// street bet after the
/// contribution clearing
/// settles the sole
/// contender. This
/// settlement is only called
/// from the fold-win branch
/// in `close_streets` when a
/// sole contender remains, so
/// it is necessarily a fold
/// win when this step runs
/// and the street-bet
/// clearing is always
/// chosen. When multiple
/// contenders remain the
/// street-bet clearing is
/// never chosen, so the
/// street reset in
/// `close_streets` proceeds
/// instead. The Hold'em
/// module calls this for its
/// production
/// street-bet-clearing gating
/// decision, so clearing the
/// street bets keys on the
/// proved predicate directly
/// rather than the bare
/// fold-win half, whose exact
/// value this predicate
/// carries through. It
/// follows
/// [`fold_win_contribution_clear_is_chosen`],
/// its sibling among the
/// fold-win gates, in the
/// contribution clearing it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn fold_win_street_bet_clear_is_chosen(fold_win: bool) -> bool {
    fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the street-bet-clearing step
// being chosen to exactly a fold win (which the fold-win
// branch in `close_streets` has established by only
// calling this settlement when a sole contender remains)
// — chosen when the fold-win half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_street_bet_clear_is_chosen(fold_win: bool)
        -> (result: bool)
        ensures
            result == fold_win,
    {
        fold_win
    }
}

/// Whether the
/// current-bet-clearing step
/// is chosen in the Hold'em
/// module's
/// `Holdem::fold_win`:
/// exactly when it is a fold
/// win (`fold_win`), so this
/// step clears the current
/// bet after the street-bet
/// clearing settles the sole
/// contender. This
/// settlement is only called
/// from the fold-win branch
/// in `close_streets` when a
/// sole contender remains, so
/// it is necessarily a fold
/// win when this step runs
/// and the current-bet
/// clearing is always
/// chosen. When multiple
/// contenders remain the
/// current-bet clearing is
/// never chosen, so the
/// street reset in
/// `close_streets` proceeds
/// instead. The Hold'em
/// module calls this for its
/// production
/// current-bet-clearing gating
/// decision, so clearing the
/// current bet keys on the
/// proved predicate directly
/// rather than the bare
/// fold-win half, whose exact
/// value this predicate
/// carries through. It
/// follows
/// [`fold_win_street_bet_clear_is_chosen`],
/// its sibling among the
/// fold-win gates, in the
/// street-bet clearing it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn fold_win_current_bet_clear_is_chosen(fold_win: bool) -> bool {
    fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the current-bet-clearing step
// being chosen to exactly a fold win (which the fold-win
// branch in `close_streets` has established by only
// calling this settlement when a sole contender remains)
// — chosen when the fold-win half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_current_bet_clear_is_chosen(fold_win: bool)
        -> (result: bool)
        ensures
            result == fold_win,
    {
        fold_win
    }
}

/// Whether the
/// turn-clearing step
/// is chosen in the Hold'em
/// module's
/// `Holdem::fold_win`:
/// exactly when it is a fold
/// win (`fold_win`), so this
/// step clears the turn
/// after the current-bet
/// clearing settles the sole
/// contender. This
/// settlement is only called
/// from the fold-win branch
/// in `close_streets` when a
/// sole contender remains, so
/// it is necessarily a fold
/// win when this step runs
/// and the turn
/// clearing is always
/// chosen. When multiple
/// contenders remain the
/// turn clearing is
/// never chosen, so the
/// street reset in
/// `close_streets` proceeds
/// instead. The Hold'em
/// module calls this for its
/// production
/// turn-clearing gating
/// decision, so clearing the
/// turn keys on the
/// proved predicate directly
/// rather than the bare
/// fold-win half, whose exact
/// value this predicate
/// carries through. It
/// follows
/// [`fold_win_current_bet_clear_is_chosen`],
/// its sibling among the
/// fold-win gates, in the
/// current-bet clearing it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn fold_win_turn_clear_is_chosen(fold_win: bool) -> bool {
    fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the turn-clearing step
// being chosen to exactly a fold win (which the fold-win
// branch in `close_streets` has established by only
// calling this settlement when a sole contender remains)
// — chosen when the fold-win half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_turn_clear_is_chosen(fold_win: bool)
        -> (result: bool)
        ensures
            result == fold_win,
    {
        fold_win
    }
}

/// Whether the
/// phase-completing step
/// is chosen in the Hold'em
/// module's
/// `Holdem::fold_win`:
/// exactly when it is a fold
/// win (`fold_win`), so this
/// step completes the phase
/// after the turn
/// clearing settles the sole
/// contender. This
/// settlement is only called
/// from the fold-win branch
/// in `close_streets` when a
/// sole contender remains, so
/// it is necessarily a fold
/// win when this step runs
/// and the phase
/// completing is always
/// chosen. When multiple
/// contenders remain the
/// phase completing is
/// never chosen, so the
/// street reset in
/// `close_streets` proceeds
/// instead. The Hold'em
/// module calls this for its
/// production
/// phase-completing gating
/// decision, so completing
/// the phase keys on the
/// proved predicate directly
/// rather than the bare
/// fold-win half, whose exact
/// value this predicate
/// carries through. It
/// follows
/// [`fold_win_turn_clear_is_chosen`],
/// its sibling among the
/// fold-win gates, in the
/// turn clearing it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn fold_win_phase_complete_is_chosen(fold_win: bool) -> bool {
    fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the phase-completing step
// being chosen to exactly a fold win (which the fold-win
// branch in `close_streets` has established by only
// calling this settlement when a sole contender remains)
// — chosen when the fold-win half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_phase_complete_is_chosen(fold_win: bool)
        -> (result: bool)
        ensures
            result == fold_win,
    {
        fold_win
    }
}

/// Whether the
/// outcome-recording step
/// is chosen in the Hold'em
/// module's
/// `Holdem::fold_win`:
/// exactly when it is a fold
/// win (`fold_win`), so this
/// step records the outcome
/// after the phase
/// completing settles the sole
/// contender. This
/// settlement is only called
/// from the fold-win branch
/// in `close_streets` when a
/// sole contender remains, so
/// it is necessarily a fold
/// win when this step runs
/// and the outcome
/// recording is always
/// chosen. When multiple
/// contenders remain the
/// outcome recording is
/// never chosen, so the
/// street reset in
/// `close_streets` proceeds
/// instead. The Hold'em
/// module calls this for its
/// production
/// outcome-recording gating
/// decision, so recording
/// the outcome keys on the
/// proved predicate directly
/// rather than the bare
/// fold-win half, whose exact
/// value this predicate
/// carries through. It
/// follows
/// [`fold_win_phase_complete_is_chosen`],
/// its sibling among the
/// fold-win gates, in the
/// phase completing it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn fold_win_outcome_record_is_chosen(fold_win: bool) -> bool {
    fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the outcome-recording step
// being chosen to exactly a fold win (which the fold-win
// branch in `close_streets` has established by only
// calling this settlement when a sole contender remains)
// — chosen when the fold-win half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_outcome_record_is_chosen(fold_win: bool)
        -> (result: bool)
        ensures
            result == fold_win,
    {
        fold_win
    }
}

/// Whether the
/// event-recording step
/// is chosen in the Hold'em
/// module's
/// `Holdem::fold_win`:
/// exactly when it is a fold
/// win (`fold_win`), so this
/// step records the fold-win
/// event after the outcome
/// recording settles the sole
/// contender. This
/// settlement is only called
/// from the fold-win branch
/// in `close_streets` when a
/// sole contender remains, so
/// it is necessarily a fold
/// win when this step runs
/// and the event
/// recording is always
/// chosen. When multiple
/// contenders remain the
/// event recording is
/// never chosen, so the
/// street reset in
/// `close_streets` proceeds
/// instead. The Hold'em
/// module calls this for its
/// production
/// event-recording gating
/// decision, so recording
/// the event keys on the
/// proved predicate directly
/// rather than the bare
/// fold-win half, whose exact
/// value this predicate
/// carries through. It
/// follows
/// [`fold_win_outcome_record_is_chosen`],
/// its sibling among the
/// fold-win gates, in the
/// outcome recording it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn fold_win_event_record_is_chosen(fold_win: bool) -> bool {
    fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the event-recording step
// being chosen to exactly a fold win (which the fold-win
// branch in `close_streets` has established by only
// calling this settlement when a sole contender remains)
// — chosen when the fold-win half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_event_record_is_chosen(fold_win: bool)
        -> (result: bool)
        ensures
            result == fold_win,
    {
        fold_win
    }
}

/// Whether the
/// success-return step
/// is chosen in the Hold'em
/// module's
/// `Holdem::fold_win`:
/// exactly when it is a fold
/// win (`fold_win`), so this
/// step returns success after
/// the event recording
/// settles the sole
/// contender. This
/// settlement is only called
/// from the fold-win branch
/// in `close_streets` when a
/// sole contender remains, so
/// it is necessarily a fold
/// win when this step runs
/// and the success
/// return is always
/// chosen. When multiple
/// contenders remain the
/// success return is
/// never chosen, so the
/// street reset in
/// `close_streets` proceeds
/// instead. The Hold'em
/// module calls this for its
/// production
/// success-return gating
/// decision, so returning
/// success keys on the
/// proved predicate directly
/// rather than the bare
/// fold-win half, whose exact
/// value this predicate
/// carries through. It
/// follows
/// [`fold_win_event_record_is_chosen`],
/// its sibling among the
/// fold-win gates, in the
/// event recording it
/// continues.
#[cfg(not(dekki_verus))]
pub const fn fold_win_success_return_is_chosen(fold_win: bool) -> bool {
    fold_win
}

// The verified definition: same executable body as above,
// plus the contract pinning the success-return step
// being chosen to exactly a fold win (which the fold-win
// branch in `close_streets` has established by only
// calling this settlement when a sole contender remains)
// — chosen when the fold-win half is true, and never
// otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn fold_win_success_return_is_chosen(fold_win: bool)
        -> (result: bool)
        ensures
            result == fold_win,
    {
        fold_win
    }
}

/// Whether the board-conversion step is chosen in the
/// Hold'em module's `Holdem::showdown`: exactly when the
/// board is complete (`board_complete`), so the five
/// community cards convert to the fixed board array
/// showdown evaluation reads. The board-refusal branch
/// above this step returns when the board is not
/// complete, so it is necessarily complete when this
/// step runs and the conversion is always chosen. When
/// the board is incomplete the conversion is never
/// chosen, so showdown refuses instead. The Hold'em
/// module calls this for its production
/// board-conversion gating decision, so converting the
/// board keys on the proved predicate directly rather
/// than the bare board-complete half, whose exact value
/// this predicate carries through. It follows
/// [`board_refusal_absent_is_chosen`], its sibling among
/// the showdown board gates, in the complete-board
/// proceed decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_board_conversion_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the board-conversion step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is incomplete)
// — chosen when the board-complete half is true, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_board_conversion_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the hole-hand conversion step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly when
/// the contender's hole hand is complete
/// (`hole_hand_complete`), so the two hole cards convert
/// to the fixed pair array showdown evaluation reads.
/// The hole-hand-refusal branch above this step returns
/// when the hand is not complete, so it is necessarily
/// complete when this step runs and the conversion is
/// always chosen. When the hand is incomplete the
/// conversion is never chosen, so showdown refuses
/// instead. The Hold'em module calls this for its
/// production hole-hand-conversion gating decision, so
/// converting the hand keys on the proved predicate
/// directly rather than the bare hole-hand-complete
/// half, whose exact value this predicate carries
/// through. It follows
/// [`hole_hand_refusal_absent_is_chosen`], its sibling
/// among the showdown hole-hand gates, in the
/// complete-hand proceed decision it continues, and
/// [`showdown_board_conversion_is_chosen`], the
/// board-conversion gate before it in `Holdem::showdown`.
#[cfg(not(dekki_verus))]
pub const fn showdown_hole_hand_conversion_is_chosen(hole_hand_complete: bool) -> bool {
    hole_hand_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the hole-hand conversion
// step being chosen to exactly a complete hole hand
// (which the hole-hand-refusal branch in
// `Holdem::showdown` has established by returning when
// the hand is incomplete) — chosen when the
// hole-hand-complete half is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_hole_hand_conversion_is_chosen(hole_hand_complete: bool)
        -> (result: bool)
        ensures
            result == hole_hand_complete,
    {
        hole_hand_complete
    }
}

/// Whether the hole-hand record step is chosen in the
/// Hold'em module's `Holdem::showdown`: exactly when the
/// contender's hole hand is complete
/// (`hole_hand_complete`), so the converted pair is
/// recorded among the hole hands showdown evaluation
/// reads. The hole-hand-refusal branch above this step
/// returns when the hand is not complete, so it is
/// necessarily complete when this step runs and the
/// record is always chosen. When the hand is incomplete
/// the record is never chosen, so showdown refuses
/// instead. The Hold'em module calls this for its
/// production hole-hand-record gating decision, so
/// recording the pair keys on the proved predicate
/// directly rather than the bare hole-hand-complete
/// half, whose exact value this predicate carries
/// through. It follows
/// [`showdown_hole_hand_conversion_is_chosen`], the
/// hole-hand-conversion gate before it in
/// `Holdem::showdown`, in the complete-hand proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_hole_hand_record_is_chosen(hole_hand_complete: bool) -> bool {
    hole_hand_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the hole-hand record step
// being chosen to exactly a complete hole hand (which
// the hole-hand-refusal branch in `Holdem::showdown`
// has established by returning when the hand is
// incomplete) — chosen when the hole-hand-complete half
// is true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_hole_hand_record_is_chosen(hole_hand_complete: bool)
        -> (result: bool)
        ensures
            result == hole_hand_complete,
    {
        hole_hand_complete
    }
}

/// Whether the showdown evaluation step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// the contenders' recorded hole hands are evaluated
/// against the five community cards. The board-refusal
/// branch above this step returns when the board is
/// not complete, so it is necessarily complete when
/// this step runs and evaluation is always chosen.
/// When the board is incomplete evaluation is never
/// chosen, so showdown refuses instead. The Hold'em
/// module calls this for its production
/// showdown-evaluation gating decision, so evaluating
/// keys on the proved predicate directly rather than
/// the bare board-complete half, whose exact value
/// this predicate carries through. It follows
/// [`showdown_hole_hand_record_is_chosen`], the
/// hole-hand-record gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_evaluation_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the showdown evaluation step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_evaluation_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the contributions-listing step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// each seat's contribution is listed for pot
/// decomposition after evaluation. The board-refusal
/// branch above this step returns when the board is
/// not complete, so it is necessarily complete when
/// this step runs and the listing is always chosen.
/// When the board is incomplete the listing is never
/// chosen, so showdown refuses instead. The Hold'em
/// module calls this for its production
/// contributions-listing gating decision, so listing
/// the contributions keys on the proved predicate
/// directly rather than the bare board-complete half,
/// whose exact value this predicate carries through.
/// It follows [`showdown_evaluation_is_chosen`], the
/// evaluation gate before it in `Holdem::showdown`, in
/// the complete-board proceed decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_contributions_listing_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the contributions-listing
// step being chosen to exactly a complete board (which
// the board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_contributions_listing_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the pot-decomposition step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// the listed contributions are decomposed into main
/// and side pots after evaluation. The board-refusal
/// branch above this step returns when the board is
/// not complete, so it is necessarily complete when
/// this step runs and the decomposition is always
/// chosen. When the board is incomplete the
/// decomposition is never chosen, so showdown refuses
/// instead. The Hold'em module calls this for its
/// production pot-decomposition gating decision, so
/// decomposing the pots keys on the proved predicate
/// directly rather than the bare board-complete half,
/// whose exact value this predicate carries through.
/// It follows
/// [`showdown_contributions_listing_is_chosen`], the
/// contributions-listing gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_pot_decomposition_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the pot-decomposition step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_pot_decomposition_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the awards-credits step is chosen in the
/// Hold'em module's `Holdem::showdown`: exactly when
/// the board is complete (`board_complete`), so the
/// decomposed pots are credited as awards after pot
/// decomposition. The board-refusal branch above this
/// step returns when the board is not complete, so it
/// is necessarily complete when this step runs and the
/// awards-credits step is always chosen. When the
/// board is incomplete the awards-credits step is
/// never chosen, so showdown refuses instead. The
/// Hold'em module calls this for its production
/// awards-credits gating decision, so crediting the
/// awards keys on the proved predicate directly rather
/// than the bare board-complete half, whose exact
/// value this predicate carries through. It follows
/// [`showdown_pot_decomposition_is_chosen`], the
/// pot-decomposition gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_awards_credits_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the awards-credits step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_awards_credits_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the awards-application step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// each credited award is applied to its seat's stack
/// after the awards-credits step. The board-refusal
/// branch above this step returns when the board is
/// not complete, so it is necessarily complete when
/// this step runs and the awards-application step is
/// always chosen. When the board is incomplete the
/// awards-application step is never chosen, so
/// showdown refuses instead. The Hold'em module calls
/// this for its production awards-application gating
/// decision, so applying the awards keys on the proved
/// predicate directly rather than the bare
/// board-complete half, whose exact value this
/// predicate carries through. It follows
/// [`showdown_awards_credits_is_chosen`], the
/// awards-credits gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_awards_application_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the awards-application step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_awards_application_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the contribution-clear step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// every seat's `contribution` is cleared after the
/// credited awards are applied to their stacks. The
/// board-refusal branch above this step returns when
/// the board is not complete, so it is necessarily
/// complete when this step runs and the
/// contribution-clear step is always chosen. When the
/// board is incomplete the contribution-clear step is
/// never chosen, so showdown refuses instead. The
/// Hold'em module calls this for its production
/// contribution-clear gating decision, so clearing
/// the contributions keys on the proved predicate
/// directly rather than the bare board-complete half,
/// whose exact value this predicate carries through.
/// It follows
/// [`showdown_awards_application_is_chosen`], the
/// awards-application gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_contribution_clear_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the contribution-clear step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_contribution_clear_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the street-bet-clear step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// every seat's `street_bet` is cleared after the
/// contributions are cleared. The board-refusal
/// branch above this step returns when the board is
/// not complete, so it is necessarily complete when
/// this step runs and the street-bet-clear step is
/// always chosen. When the board is incomplete the
/// street-bet-clear step is never chosen, so showdown
/// refuses instead. The Hold'em module calls this
/// for its production street-bet-clear gating
/// decision, so clearing the street bets keys on the
/// proved predicate directly rather than the bare
/// board-complete half, whose exact value this
/// predicate carries through. It follows
/// [`showdown_contribution_clear_is_chosen`], the
/// contribution-clear gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_street_bet_clear_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the street-bet-clear step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_street_bet_clear_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the current-bet-clear step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// `current_bet` is cleared after the street bets are
/// cleared. The board-refusal branch above this step
/// returns when the board is not complete, so it is
/// necessarily complete when this step runs and the
/// current-bet-clear step is always chosen. When the
/// board is incomplete the current-bet-clear step is
/// never chosen, so showdown refuses instead. The
/// Hold'em module calls this for its production
/// current-bet-clear gating decision, so clearing the
/// current bet keys on the proved predicate directly
/// rather than the bare board-complete half, whose
/// exact value this predicate carries through. It
/// follows [`showdown_street_bet_clear_is_chosen`],
/// the street-bet-clear gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_current_bet_clear_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the current-bet-clear step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_current_bet_clear_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the turn-clear step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// `turn` is cleared after the current bet is
/// cleared. The board-refusal branch above this step
/// returns when the board is not complete, so it is
/// necessarily complete when this step runs and the
/// turn-clear step is always chosen. When the
/// board is incomplete the turn-clear step is
/// never chosen, so showdown refuses instead. The
/// Hold'em module calls this for its production
/// turn-clear gating decision, so clearing the
/// turn keys on the proved predicate directly
/// rather than the bare board-complete half, whose
/// exact value this predicate carries through. It
/// follows [`showdown_current_bet_clear_is_chosen`],
/// the current-bet-clear gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_turn_clear_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the turn-clear step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_turn_clear_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the phase-complete step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// `phase` is completed after the turn is
/// cleared. The board-refusal branch above this step
/// returns when the board is not complete, so it is
/// necessarily complete when this step runs and the
/// phase-complete step is always chosen. When the
/// board is incomplete the phase-complete step is
/// never chosen, so showdown refuses instead. The
/// Hold'em module calls this for its production
/// phase-complete gating decision, so completing
/// the phase keys on the proved predicate directly
/// rather than the bare board-complete half, whose
/// exact value this predicate carries through. It
/// follows [`showdown_turn_clear_is_chosen`],
/// the turn-clear gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_phase_complete_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the phase-complete step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_phase_complete_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the outcome-record step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// the showdown `outcome` is recorded after the phase
/// is completed. The board-refusal branch above this step
/// returns when the board is not complete, so it is
/// necessarily complete when this step runs and the
/// outcome-record step is always chosen. When the
/// board is incomplete the outcome-record step is
/// never chosen, so showdown refuses instead. The
/// Hold'em module calls this for its production
/// outcome-record gating decision, so recording
/// the outcome keys on the proved predicate directly
/// rather than the bare board-complete half, whose
/// exact value this predicate carries through. It
/// follows [`showdown_phase_complete_is_chosen`],
/// the phase-complete gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_outcome_record_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the outcome-record step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_outcome_record_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the event-push step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// the showdown event is pushed after the outcome
/// is recorded. The board-refusal branch above this step
/// returns when the board is not complete, so it is
/// necessarily complete when this step runs and the
/// event-push step is always chosen. When the
/// board is incomplete the event-push step is
/// never chosen, so showdown refuses instead. The
/// Hold'em module calls this for its production
/// event-push gating decision, so pushing
/// the event keys on the proved predicate directly
/// rather than the bare board-complete half, whose
/// exact value this predicate carries through. It
/// follows [`showdown_outcome_record_is_chosen`],
/// the outcome-record gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_event_push_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the event-push step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_event_push_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the success-return step is chosen in
/// the Hold'em module's `Holdem::showdown`: exactly
/// when the board is complete (`board_complete`), so
/// this step returns success after the showdown
/// event is pushed. The board-refusal branch above this step
/// returns when the board is not complete, so it is
/// necessarily complete when this step runs and the
/// success-return step is always chosen. When the
/// board is incomplete the success-return step is
/// never chosen, so showdown refuses instead. The
/// Hold'em module calls this for its production
/// success-return gating decision, so returning
/// success keys on the proved predicate directly
/// rather than the bare board-complete half, whose
/// exact value this predicate carries through. It
/// follows [`showdown_event_push_is_chosen`],
/// the event-push gate before it in
/// `Holdem::showdown`, in the complete-board proceed
/// decision it continues.
#[cfg(not(dekki_verus))]
pub const fn showdown_success_return_is_chosen(board_complete: bool) -> bool {
    board_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the success-return step
// being chosen to exactly a complete board (which the
// board-refusal branch in `Holdem::showdown` has
// established by returning when the board is
// incomplete) — chosen when the board-complete half is
// true, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn showdown_success_return_is_chosen(board_complete: bool)
        -> (result: bool)
        ensures
            result == board_complete,
    {
        board_complete
    }
}

/// Whether the standard-deck step is chosen in
/// the Hold'em module's `GameModule::composition`:
/// exactly when the deck holds the standard
/// 52 cards (`deck_count`), so this step returns
/// that deck as the hand's composition.
/// `Card::standard_deck` builds exactly the
/// 52-card deck, so the count is necessarily 52
/// when this step runs and the standard-deck
/// step is always chosen. A deck of any other
/// size is never chosen as the standard deck.
/// The Hold'em module calls this for its
/// production standard-deck gating decision, so
/// returning the composition keys on the proved
/// predicate directly rather than the bare
/// deck count. It follows
/// [`showdown_success_return_is_chosen`], the
/// success-return gate at the end of
/// `Holdem::showdown`, the function before
/// `composition` in the module.
#[cfg(not(dekki_verus))]
pub const fn composition_standard_deck_is_chosen(deck_count: u64) -> bool {
    deck_count == 52
}

// The verified definition: same executable body as above,
// plus the contract pinning the standard-deck step
// being chosen to exactly a 52-card deck (which
// `Card::standard_deck` in the Hold'em module's
// `composition` has established by building the
// standard deck) — chosen when the deck count is
// 52, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn composition_standard_deck_is_chosen(deck_count: u64)
        -> (result: bool)
        ensures
            result == (deck_count == 52),
    {
        deck_count == 52
    }
}

/// Whether the equal-stacks step is chosen in
/// the Hold'em module's `GameModule::deal`:
/// exactly when the seat count is valid
/// (`seat_count_valid`), so this step builds
/// one starting stack per seat for the hand.
/// The wrong-seat-count refusal branch above
/// it in `deal` returns for an invalid seat
/// count, so that half is necessarily true
/// when this step runs and the equal-stacks
/// step is always chosen. An invalid seat
/// count never builds the equal stacks. The
/// Hold'em module calls this for its
/// production equal-stacks gating decision,
/// so building the stacks keys on the proved
/// predicate directly rather than the bare
/// seat-count-valid half. It follows
/// [`composition_standard_deck_is_chosen`],
/// the standard-deck gate in `composition`,
/// the function before `deal` in the module;
/// within `deal` the config validation and
/// the wrong-seat-count refusal and its
/// absent branch above this step are already
/// gated, so this is the first ungated step.
#[cfg(not(dekki_verus))]
pub const fn deal_equal_stacks_is_chosen(seat_count_valid: bool) -> bool {
    seat_count_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the equal-stacks step
// being chosen to exactly a valid seat count (which
// the wrong-seat-count refusal branch above it in
// the Hold'em module's `deal` has established by
// returning for an invalid seat count) — chosen
// when the seat count is valid, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_equal_stacks_is_chosen(seat_count_valid: bool)
        -> (result: bool)
        ensures
            result == seat_count_valid,
    {
        seat_count_valid
    }
}

/// Whether the button-draw step is chosen in
/// the Hold'em module's `GameModule::deal`:
/// exactly when the seat count is valid
/// (`seat_count_valid`), so this step draws
/// the button seat for the hand. The
/// wrong-seat-count refusal branch above it
/// in `deal` returns for an invalid seat
/// count, so that half is necessarily true
/// when this step runs and the button-draw
/// step is always chosen. An invalid seat
/// count never draws the button. The
/// Hold'em module calls this for its
/// production button-draw gating decision,
/// so drawing the button keys on the proved
/// predicate directly rather than the bare
/// seat-count-valid half. It follows
/// [`deal_equal_stacks_is_chosen`], the
/// equal-stacks gate immediately above this
/// step in `deal`; within `deal` the config
/// validation, the wrong-seat-count refusal
/// and its absent branch, and the
/// equal-stacks step above this step are
/// already gated, so this is the first
/// ungated step.
#[cfg(not(dekki_verus))]
pub const fn deal_button_draw_is_chosen(seat_count_valid: bool) -> bool {
    seat_count_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the button-draw step
// being chosen to exactly a valid seat count (which
// the wrong-seat-count refusal branch above it in
// the Hold'em module's `deal` has established by
// returning for an invalid seat count) — chosen
// when the seat count is valid, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_button_draw_is_chosen(seat_count_valid: bool)
        -> (result: bool)
        ensures
            result == seat_count_valid,
    {
        seat_count_valid
    }
}

/// Whether the deal-with-button handoff step
/// is chosen in the Hold'em module's
/// `GameModule::deal`: exactly when the seat
/// count is valid (`seat_count_valid`), so
/// this step hands the drawn button, the
/// equal stacks, and the entropy to
/// `deal_with_button` and returns its
/// result. The wrong-seat-count refusal
/// branch above it in `deal` returns for an
/// invalid seat count, so that half is
/// necessarily true when this step runs and
/// the handoff step is always chosen. An
/// invalid seat count never hands off to
/// `deal_with_button`. The Hold'em module
/// calls this for its production handoff
/// gating decision, so handing off keys on
/// the proved predicate directly rather
/// than the bare seat-count-valid half. It
/// follows [`deal_button_draw_is_chosen`],
/// the button-draw gate immediately above
/// this step in `deal`; within `deal` the
/// config validation, the wrong-seat-count
/// refusal and its absent branch, the
/// equal-stacks step, and the button-draw
/// step above this step are already gated,
/// so this final handoff is the first
/// ungated step.
#[cfg(not(dekki_verus))]
pub const fn deal_with_button_handoff_is_chosen(seat_count_valid: bool) -> bool {
    seat_count_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the deal-with-button
// handoff step being chosen to exactly a valid seat
// count (which the wrong-seat-count refusal branch
// above it in the Hold'em module's `deal` has
// established by returning for an invalid seat
// count) — chosen when the seat count is valid, and
// never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_with_button_handoff_is_chosen(seat_count_valid: bool)
        -> (result: bool)
        ensures
            result == seat_count_valid,
    {
        seat_count_valid
    }
}

/// Whether the button-draw step is chosen
/// in the Hold'em module's
/// `GameModule::deal_with_stacks`: exactly
/// when the configured deal is admissible
/// (`configured_deal_admissible`), so this
/// step draws the button seat among the
/// eligible seats that hold chips. The
/// configured-deal refusal branch above it
/// in `deal_with_stacks` returns for an
/// inadmissible configured deal, so that
/// half is necessarily true when this step
/// runs and the button-draw step is always
/// chosen. An inadmissible configured deal
/// never draws a button. The Hold'em
/// module calls this for its production
/// button-draw gating decision, so drawing
/// keys on the proved predicate directly
/// rather than the bare
/// configured-deal-admissible half. It
/// follows [`deal_with_button_handoff_is_chosen`],
/// the final handoff gate in `deal`, the
/// function immediately above
/// `deal_with_stacks`; within
/// `deal_with_stacks` the config, seat
/// count, stacks, eligibility, player
/// count, admissibility, and refusal steps
/// above this step are already gated, so
/// this button draw is the first ungated
/// step.
#[cfg(not(dekki_verus))]
pub const fn deal_with_stacks_button_draw_is_chosen(configured_deal_admissible: bool) -> bool {
    configured_deal_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the deal-with-stacks
// button-draw step being chosen to exactly an
// admissible configured deal (which the
// configured-deal refusal branch above it in the
// Hold'em module's `deal_with_stacks` has
// established by returning for an inadmissible
// configured deal) — chosen when the configured
// deal is admissible, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_with_stacks_button_draw_is_chosen(configured_deal_admissible: bool)
        -> (result: bool)
        ensures
            result == configured_deal_admissible,
    {
        configured_deal_admissible
    }
}

/// Whether the handoff step is chosen in
/// the Hold'em module's
/// `GameModule::deal_with_stacks`: exactly
/// when the configured deal is admissible
/// (`configured_deal_admissible`), so this
/// step hands the drawn button, the real
/// stacks, and the entropy to
/// `deal_with_button` and returns its
/// result. The configured-deal refusal
/// branch above it in `deal_with_stacks`
/// returns for an inadmissible configured
/// deal, so that half is necessarily true
/// when this step runs and the handoff
/// step is always chosen. An inadmissible
/// configured deal never hands off to
/// `deal_with_button`. The Hold'em module
/// calls this for its production handoff
/// gating decision, so handing off keys on
/// the proved predicate directly rather
/// than the bare
/// configured-deal-admissible half. It
/// follows
/// [`deal_with_stacks_button_draw_is_chosen`],
/// the button-draw gate immediately above
/// this step in `deal_with_stacks`; within
/// `deal_with_stacks` the config, seat
/// count, stacks, eligibility, player
/// count, admissibility, refusal, and
/// button-draw steps above this step are
/// already gated, so this final handoff is
/// the first ungated step.
#[cfg(not(dekki_verus))]
pub const fn deal_with_stacks_handoff_is_chosen(configured_deal_admissible: bool) -> bool {
    configured_deal_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the deal-with-stacks
// handoff step being chosen to exactly an
// admissible configured deal (which the
// configured-deal refusal branch above it in the
// Hold'em module's `deal_with_stacks` has
// established by returning for an inadmissible
// configured deal) — chosen when the configured
// deal is admissible, and never otherwise.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_with_stacks_handoff_is_chosen(configured_deal_admissible: bool)
        -> (result: bool)
        ensures
            result == configured_deal_admissible,
    {
        configured_deal_admissible
    }
}

/// Whether the handoff step is chosen in
/// the Hold'em module's
/// `GameModule::deal_with_dealer`: exactly
/// when the seat count is valid
/// (`seat_count_valid`), so this step hands
/// the run's dealer seat, the real stacks,
/// and the entropy to `deal_with_button`
/// and returns its result. Unlike `deal`
/// and `deal_with_stacks`, this function
/// has no refusal branch above the
/// handoff, so an invalid seat count can
/// reach this step; the gate is then not
/// chosen and the call site hands off
/// defensively, so `deal_with_button`
/// keeps its existing error precedence.
/// The Hold'em module calls this for its
/// production handoff gating decision, so
/// handing off keys on the proved
/// predicate directly rather than the
/// bare seat-count-valid half. It follows
/// [`deal_with_stacks_handoff_is_chosen`],
/// the final handoff gate in
/// `deal_with_stacks`, the function
/// immediately above `deal_with_dealer`;
/// within `deal_with_dealer` this handoff
/// is the only, and therefore first
/// ungated, step.
#[cfg(not(dekki_verus))]
pub const fn deal_with_dealer_handoff_is_chosen(seat_count_valid: bool) -> bool {
    seat_count_valid
}

// The verified definition: same executable body as above,
// plus the contract pinning the deal-with-dealer
// handoff step being chosen to exactly a valid seat
// count — chosen when the seat count is valid, and
// never otherwise. The call site's not-chosen arm
// still hands off defensively so `deal_with_button`
// keeps its existing error precedence.
#[cfg(dekki_verus)]
verus! {
    pub fn deal_with_dealer_handoff_is_chosen(seat_count_valid: bool)
        -> (result: bool)
        ensures
            result == seat_count_valid,
    {
        seat_count_valid
    }
}

/// Whether the options-lookup step is
/// chosen in the Hold'em module's
/// `GameModule::legal_actions`: exactly
/// when the seat is seated (`seated`), so
/// this step looks up the seat's exact
/// options through `legal_options` before
/// listing the offered actions. Unlike the
/// offer branches below it, this function
/// has no refusal branch above the lookup,
/// so an unseated seat can reach this
/// step; the gate is then not chosen and
/// the call site looks up defensively, so
/// `legal_options` keeps its existing
/// empty-options refusal. The Hold'em
/// module calls this for its production
/// options-lookup gating decision, so
/// looking up keys on the proved
/// predicate directly rather than the
/// bare seated half. It follows
/// [`deal_with_dealer_handoff_is_chosen`],
/// the handoff gate in `deal_with_dealer`,
/// the function immediately above
/// `legal_actions`; within
/// `legal_actions` this lookup is the
/// first ungated step.
#[cfg(not(dekki_verus))]
pub const fn legal_actions_options_lookup_is_chosen(seated: bool) -> bool {
    seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the legal-actions
// options-lookup step being chosen to exactly a seated
// seat — chosen when the seat is seated, and never
// otherwise. The call site's not-chosen arm still
// looks up defensively so `legal_options` keeps its
// existing empty-options refusal.
#[cfg(dekki_verus)]
verus! {
    pub fn legal_actions_options_lookup_is_chosen(seated: bool)
        -> (result: bool)
        ensures
            result == seated,
    {
        seated
    }
}

/// Whether the actions-list creation step
/// is chosen in the Hold'em module's
/// `GameModule::legal_actions`: exactly
/// when the seat is seated (`seated`), so
/// this step creates the empty actions
/// list that the offered check, call,
/// fold, and wager branches then fill.
/// It follows
/// [`legal_actions_options_lookup_is_chosen`],
/// the options-lookup gate immediately
/// above it in `legal_actions`. No
/// refusal branch sits above this step,
/// so an unseated seat can reach it; the
/// gate is then not chosen and the call
/// site creates the list defensively, so
/// the empty options from `legal_options`
/// still yield the same empty action
/// list. The Hold'em module calls this
/// for its production list-creation
/// gating decision, so creating the list
/// keys on the proved predicate directly
/// rather than the bare seated half.
#[cfg(not(dekki_verus))]
pub const fn legal_actions_list_creation_is_chosen(seated: bool) -> bool {
    seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the legal-actions
// list-creation step being chosen to exactly a seated
// seat — chosen when the seat is seated, and never
// otherwise. The call site's not-chosen arm still
// creates the list defensively so the empty options
// yield the same empty action list.
#[cfg(dekki_verus)]
verus! {
    pub fn legal_actions_list_creation_is_chosen(seated: bool)
        -> (result: bool)
        ensures
            result == seated,
    {
        seated
    }
}

/// Whether the actions-list return step
/// is chosen in the Hold'em module's
/// `GameModule::legal_actions`: exactly
/// when the seat is seated (`seated`), so
/// this step returns the filled actions
/// list that the offered check, call,
/// fold, wager, and all-in branches
/// built. It follows
/// [`legal_actions_list_creation_is_chosen`],
/// the list-creation gate at the head of
/// `legal_actions`. No refusal branch
/// sits above this step, so an unseated
/// seat can reach it; the gate is then
/// not chosen and the call site returns
/// the list defensively, so the empty
/// options from `legal_options` still
/// yield the same empty action list.
/// The Hold'em module calls this for its
/// production return gating decision, so
/// returning the list keys on the proved
/// predicate directly rather than the
/// bare seated half.
#[cfg(not(dekki_verus))]
pub const fn legal_actions_return_is_chosen(seated: bool) -> bool {
    seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the legal-actions
// return step being chosen to exactly a seated
// seat — chosen when the seat is seated, and never
// otherwise. The call site's not-chosen arm still
// returns the list defensively so the empty options
// yield the same empty action list.
#[cfg(dekki_verus)]
verus! {
    pub fn legal_actions_return_is_chosen(seated: bool)
        -> (result: bool)
        ensures
            result == seated,
    {
        seated
    }
}

/// Whether the options-lookup step is
/// chosen in the Hold'em module's
/// `GameModule::automatic_action`:
/// exactly when the seat is seated
/// (`seated`), so this step looks up the
/// seat's exact options through
/// `legal_options` for the pinned
/// fallback. It follows
/// [`legal_actions_return_is_chosen`],
/// the return gate at the end of
/// `legal_actions`, the preceding
/// function. No refusal branch sits
/// above this step, so an unseated seat
/// can reach it; the gate is then not
/// chosen and the call site looks up
/// defensively, so `legal_options`
/// keeps its existing empty-options
/// refusal and the same automatic
/// action is returned either way. The
/// Hold'em module calls this for its
/// production lookup gating decision,
/// so looking up the options keys on
/// the proved predicate directly rather
/// than the bare seated half.
#[cfg(not(dekki_verus))]
pub const fn automatic_action_options_lookup_is_chosen(seated: bool) -> bool {
    seated
}

// The verified definition: same executable body as above,
// plus the contract pinning the automatic-action
// options-lookup step being chosen to exactly a seated
// seat — chosen when the seat is seated, and never
// otherwise. The call site's not-chosen arm still
// looks up defensively so `legal_options` keeps its
// existing empty-options refusal.
#[cfg(dekki_verus)]
verus! {
    pub fn automatic_action_options_lookup_is_chosen(seated: bool)
        -> (result: bool)
        ensures
            result == seated,
    {
        seated
    }
}

/// Whether the next-state clone step is
/// chosen in the Hold'em module's
/// `GameModule::apply`: exactly when
/// the live action is admissible
/// (`live_action_admissible`), so this
/// step clones the state to apply the
/// action into. It follows
/// [`automatic_action_options_lookup_is_chosen`],
/// the options-lookup gate in
/// `automatic_action`, the preceding
/// function; the admission chain at the
/// head of `apply` is already gated, so
/// this clone is its first ungated step.
/// The gated refusal branch above it
/// determines the admissible half true
/// at the call site, so the not-chosen
/// arm is unreachable there and clones
/// defensively, producing the same next
/// state either way. The Hold'em module
/// calls this for its production clone
/// gating decision, so cloning the next
/// state keys on the proved predicate
/// directly rather than the bare
/// fallthrough after the admission
/// chain.
#[cfg(not(dekki_verus))]
pub const fn apply_next_state_clone_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply next-state clone
// step being chosen to exactly an admissible live
// action — chosen when the live action is admissible,
// and never otherwise. The call site's not-chosen arm
// still clones defensively so the same next state is
// produced either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_next_state_clone_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the next-cards clone step is
/// chosen in the Hold'em module's
/// `GameModule::apply`: exactly when
/// the live action is admissible
/// (`live_action_admissible`), so this
/// step clones the cards to apply the
/// action into. It follows
/// [`apply_next_state_clone_is_chosen`],
/// the next-state clone gate
/// immediately above it in `apply`, so
/// this clone is the next ungated step.
/// The gated admission chain above it
/// determines the admissible half true
/// at the call site, so the not-chosen
/// arm is unreachable there and clones
/// defensively, producing the same next
/// cards either way. The Hold'em module
/// calls this for its production clone
/// gating decision, so cloning the next
/// cards keys on the proved predicate
/// directly rather than the bare
/// fallthrough after the next-state
/// clone.
#[cfg(not(dekki_verus))]
pub const fn apply_next_cards_clone_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply next-cards clone
// step being chosen to exactly an admissible live
// action — chosen when the live action is admissible,
// and never otherwise. The call site's not-chosen arm
// still clones defensively so the same next cards are
// produced either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_next_cards_clone_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the events-vector creation step
/// is chosen in the Hold'em module's
/// `GameModule::apply`: exactly when
/// the live action is admissible
/// (`live_action_admissible`), so this
/// step creates the empty events vector
/// to collect this action's events into.
/// It follows
/// [`apply_next_cards_clone_is_chosen`],
/// the next-cards clone gate
/// immediately above it in `apply`, so
/// this creation is the next ungated
/// step. The gated admission chain above
/// it determines the admissible half
/// true at the call site, so the
/// not-chosen arm is unreachable there
/// and creates the vector defensively,
/// producing the same empty events
/// vector either way. The Hold'em module
/// calls this for its production
/// creation gating decision, so creating
/// the events vector keys on the proved
/// predicate directly rather than the
/// bare fallthrough after the next-cards
/// clone.
#[cfg(not(dekki_verus))]
pub const fn apply_events_vector_creation_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply events-vector
// creation step being chosen to exactly an admissible
// live action — chosen when the live action is
// admissible, and never otherwise. The call site's
// not-chosen arm still creates the vector defensively
// so the same empty events vector is produced either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_events_vector_creation_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the seat-index lookup step
/// is chosen in the Hold'em module's
/// `GameModule::apply`: exactly when
/// the live action is admissible
/// (`live_action_admissible`), so this
/// step looks up the acting seat's
/// index for the action dispatch
/// below. It follows
/// [`apply_events_vector_creation_is_chosen`],
/// the events-vector creation gate
/// immediately above it in `apply`, so
/// this lookup is the next ungated
/// step. The gated admission chain above
/// it determines the admissible half
/// true at the call site, so the
/// not-chosen arm is unreachable there
/// and looks up the seat index
/// defensively, producing the same
/// seat index either way. The Hold'em
/// module calls this for its production
/// lookup gating decision, so looking
/// up the seat index keys on the proved
/// predicate directly rather than the
/// bare fallthrough after the
/// events-vector creation.
#[cfg(not(dekki_verus))]
pub const fn apply_seat_index_lookup_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply seat-index lookup
// step being chosen to exactly an admissible live
// action — chosen when the live action is admissible,
// and never otherwise. The call site's not-chosen arm
// still looks up the seat index defensively so the
// same seat index is produced either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_seat_index_lookup_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the action dispatch step
/// is chosen in the Hold'em module's
/// `GameModule::apply`: exactly when
/// the live action is admissible
/// (`live_action_admissible`), so this
/// step selects the action reference
/// the dispatch below matches on. It
/// follows
/// [`apply_seat_index_lookup_is_chosen`],
/// the seat-index lookup gate
/// immediately above it in `apply`, so
/// this dispatch is the next ungated
/// step. The gated admission chain above
/// it determines the admissible half
/// true at the call site, so the
/// not-chosen arm is unreachable there
/// and selects the same action
/// reference defensively, dispatching
/// the same action either way. The
/// Hold'em module calls this for its
/// production dispatch gating decision,
/// so dispatching the action keys on
/// the proved predicate directly rather
/// than the bare fallthrough after the
/// seat-index lookup.
#[cfg(not(dekki_verus))]
pub const fn apply_action_dispatch_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply action dispatch
// step being chosen to exactly an admissible live
// action — chosen when the live action is admissible,
// and never otherwise. The call site's not-chosen arm
// still selects the same action reference defensively
// so the same action is dispatched either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_action_dispatch_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the street-ready computation
/// step is chosen in the Hold'em
/// module's `GameModule::apply`:
/// exactly when the live action is
/// admissible
/// (`live_action_admissible`), so this
/// step computes whether the street is
/// ready to close after the dispatch
/// match. It follows
/// [`apply_action_dispatch_is_chosen`],
/// the action dispatch gate above it in
/// `apply`, so this computation is the
/// next ungated step. The gated
/// admission chain above it determines
/// the admissible half true at the call
/// site, so the not-chosen arm is
/// unreachable there and computes the
/// same `street_ready` value
/// defensively, feeding the same value
/// to the street-close decision either
/// way. The Hold'em module calls this
/// for its production computation
/// gating decision, so computing
/// `street_ready` keys on the proved
/// predicate directly rather than the
/// bare fallthrough after the action
/// dispatch.
#[cfg(not(dekki_verus))]
pub const fn apply_street_ready_computation_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply street-ready
// computation step being chosen to exactly an admissible
// live action — chosen when the live action is
// admissible, and never otherwise. The call site's
// not-chosen arm still computes the same `street_ready`
// value defensively so the same value feeds the
// street-close decision either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_street_ready_computation_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the `close_streets` call step
/// is chosen in the Hold'em module's
/// `GameModule::apply`: exactly when
/// the live action is admissible
/// (`live_action_admissible`), so this
/// step closes the street inside the
/// street-close branch. It follows
/// [`apply_street_ready_computation_is_chosen`],
/// the street-ready computation gate
/// above it in `apply`, so this call is
/// the next ungated step. The gated
/// admission chain above it determines
/// the admissible half true at the call
/// site, so the not-chosen arm is
/// unreachable there and calls
/// `close_streets` defensively, closing
/// the street the same way either way.
/// The Hold'em module calls this for
/// its production call gating decision,
/// so calling `close_streets` keys on
/// the proved predicate directly rather
/// than the bare fallthrough inside the
/// street-close branch.
#[cfg(not(dekki_verus))]
pub const fn apply_close_streets_call_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply close-streets call
// step being chosen to exactly an admissible live
// action — chosen when the live action is admissible,
// and never otherwise. The call site's not-chosen arm
// still calls `close_streets` defensively so the street
// closes the same way either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_close_streets_call_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the turn-advance assignment
/// step is chosen in the Hold'em
/// module's `GameModule::apply`:
/// exactly when the live action is
/// admissible
/// (`live_action_admissible`), so this
/// step assigns the next turn inside
/// the turn-advance branch. It follows
/// [`apply_close_streets_call_is_chosen`],
/// the close-streets call gate in the
/// street-close branch above it in
/// `apply`, so this assignment is the
/// next ungated step. The gated
/// admission chain above it determines
/// the admissible half true at the
/// assignment site, so the not-chosen
/// arm is unreachable there and
/// performs the same assignment
/// defensively, advancing the turn the
/// same way either way. The Hold'em
/// module calls this for its
/// production assignment gating
/// decision, so assigning the next
/// turn keys on the proved predicate
/// directly rather than the bare
/// fallthrough inside the turn-advance
/// branch.
#[cfg(not(dekki_verus))]
pub const fn apply_turn_advance_assignment_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply turn-advance
// assignment step being chosen to exactly an admissible
// live action — chosen when the live action is
// admissible, and never otherwise. The assignment
// site's not-chosen arm still performs the same
// assignment defensively so the turn advances the
// same way either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_turn_advance_assignment_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the trailing unreachable
/// else step is chosen in the Hold'em
/// module's `GameModule::apply`:
/// exactly when the live action is
/// admissible
/// (`live_action_admissible`), so this
/// step performs the trailing else's
/// `debug_assert` and turn assignment.
/// It follows
/// [`apply_turn_advance_assignment_is_chosen`],
/// the turn-advance assignment gate in
/// the branch above it in `apply`, so
/// this trailing else is the next
/// ungated step. The gated admission
/// chain above it determines the
/// admissible half true at the
/// trailing-else site, so the
/// not-chosen arm is unreachable there
/// and performs the same
/// `debug_assert` and assignment
/// defensively, advancing the turn the
/// same way either way. The Hold'em
/// module calls this for its
/// production trailing-else gating
/// decision, so that step keys on the
/// proved predicate directly rather
/// than the bare fallthrough into the
/// trailing else.
#[cfg(not(dekki_verus))]
pub const fn apply_trailing_unreachable_else_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply trailing
// unreachable-else step being chosen to exactly an
// admissible live action — chosen when the live action
// is admissible, and never otherwise. The trailing-else
// site's not-chosen arm still performs the same
// debug_assert and assignment defensively so the turn
// advances the same way either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_trailing_unreachable_else_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the `Ok(Transition { ... })`
/// construction step is chosen in the
/// Hold'em module's `GameModule::apply`:
/// exactly when the live action is
/// admissible
/// (`live_action_admissible`), so this
/// step constructs and returns the
/// transition carrying the next state,
/// cards and events. It follows
/// [`apply_trailing_unreachable_else_is_chosen`],
/// the trailing unreachable-else gate
/// above it in `apply`, so this
/// construction is the next ungated
/// step. The gated admission chain
/// above it determines the admissible
/// half true at the construction site,
/// so the not-chosen arm is
/// unreachable there and returns the
/// same `Transition` defensively, so
/// `apply` returns the same way either
/// way. The Hold'em module calls this
/// for its production
/// transition-construction gating
/// decision, so that step keys on the
/// proved predicate directly rather
/// than the bare fallthrough to the
/// end of `apply`.
#[cfg(not(dekki_verus))]
pub const fn apply_ok_transition_construction_is_chosen(live_action_admissible: bool) -> bool {
    live_action_admissible
}

// The verified definition: same executable body as above,
// plus the contract pinning the apply Ok(Transition)
// construction step being chosen to exactly an admissible
// live action — chosen when the live action is admissible,
// and never otherwise. The construction site's not-chosen
// arm still returns the same Transition defensively so
// apply returns the same way either way.
#[cfg(dekki_verus)]
verus! {
    pub fn apply_ok_transition_construction_is_chosen(live_action_admissible: bool)
        -> (result: bool)
        ensures
            result == live_action_admissible,
    {
        live_action_admissible
    }
}

/// Whether the phase-complete check
/// step is chosen in the Hold'em
/// module's `GameModule::is_complete`:
/// exactly when the phase is complete
/// (`phase_is_complete`), so this step
/// computes `state.phase ==
/// Phase::Complete` for the
/// completeness predicate. It follows
/// [`apply_ok_transition_construction_is_chosen`],
/// the final gate of `apply`, so this
/// check in the next function is the
/// next ungated step. The not-chosen
/// arm still computes the same check
/// defensively, so `is_complete`
/// answers the same way either way.
/// The Hold'em module calls this for
/// its production phase-check gating
/// decision, so that step keys on the
/// proved predicate directly rather
/// than the bare phase comparison.
#[cfg(not(dekki_verus))]
pub const fn is_complete_phase_complete_check_is_chosen(phase_is_complete: bool) -> bool {
    phase_is_complete
}

// The verified definition: same executable body as above,
// plus the contract pinning the is_complete phase-complete
// check step being chosen to exactly a complete phase —
// chosen when the phase is complete, and never otherwise.
// The check site's not-chosen arm still computes the same
// check defensively so is_complete answers the same way
// either way.
#[cfg(dekki_verus)]
verus! {
    pub fn is_complete_phase_complete_check_is_chosen(phase_is_complete: bool)
        -> (result: bool)
        ensures
            result == phase_is_complete,
    {
        phase_is_complete
    }
}

/// Whether the showdown-hand match
/// step is chosen in the Hold'em
/// module's `GameModule::card_visible`:
/// exactly when the outcome is a
/// showdown and the card sits in a
/// hand zone (`showdown_hand_match`),
/// so this step enters the match arm
/// that can rule-reveal hole cards.
/// It follows
/// [`is_complete_phase_complete_check_is_chosen`],
/// the final gate of `is_complete`, so
/// this match in the next function is
/// the next ungated step. The
/// not-chosen arm still evaluates the
/// same match defensively, so
/// `card_visible` answers the same
/// way either way. The Hold'em module
/// calls this for its production
/// match gating decision, so that
/// step keys on the proved predicate
/// directly rather than the bare
/// outcome/zone pattern.
#[cfg(not(dekki_verus))]
pub const fn card_visible_showdown_hand_match_is_chosen(showdown_hand_match: bool) -> bool {
    showdown_hand_match
}

// The verified definition: same executable body as above,
// plus the contract pinning the card_visible showdown-hand
// match step being chosen to exactly a showdown outcome
// with the card in a hand zone — chosen then, and never
// otherwise. The match site's not-chosen arm still
// evaluates the same match defensively so card_visible
// answers the same way either way.
#[cfg(dekki_verus)]
verus! {
    pub fn card_visible_showdown_hand_match_is_chosen(showdown_hand_match: bool)
        -> (result: bool)
        ensures
            result == showdown_hand_match,
    {
        showdown_hand_match
    }
}

/// Whether the owner-seated check
/// step is chosen in the Hold'em
/// module's `GameModule::card_visible`:
/// exactly when the showdown-hand
/// match holds
/// (`showdown_hand_match`), so this
/// step computes whether the hand's
/// owner is seated inside the reveal
/// match arm. It follows
/// [`card_visible_showdown_hand_match_is_chosen`],
/// which gated entering that match,
/// so this check is the next ungated
/// step. The not-chosen arm still
/// computes the same check
/// defensively, so `card_visible`
/// answers the same way either way.
/// The Hold'em module calls this for
/// its production check gating
/// decision, so that step keys on
/// the proved predicate directly
/// rather than the bare match half.
#[cfg(not(dekki_verus))]
pub const fn card_visible_owner_seated_check_is_chosen(showdown_hand_match: bool) -> bool {
    showdown_hand_match
}

// The verified definition: same executable body as above,
// plus the contract pinning the card_visible owner-seated
// check step being chosen to exactly a showdown outcome
// with the card in a hand zone — chosen then, and never
// otherwise. The check site's not-chosen arm still
// computes the same check defensively so card_visible
// answers the same way either way.
#[cfg(dekki_verus)]
verus! {
    pub fn card_visible_owner_seated_check_is_chosen(showdown_hand_match: bool)
        -> (result: bool)
        ensures
            result == showdown_hand_match,
    {
        showdown_hand_match
    }
}

/// Whether the reveal-consistency
/// check step is chosen in the
/// Hold'em module's
/// `GameModule::card_visible`:
/// exactly when the showdown-hand
/// match holds
/// (`showdown_hand_match`), so this
/// step computes the
/// contender/shown/mucked
/// reveal-consistency value inside
/// the reveal match arm. It follows
/// [`card_visible_owner_seated_check_is_chosen`],
/// which gated the owner-seated
/// check just before it, so this
/// computation is the next ungated
/// step. The not-chosen arm still
/// computes the same value
/// defensively, so `card_visible`
/// answers the same way either way.
/// The Hold'em module calls this for
/// its production check gating
/// decision, so that step keys on
/// the proved predicate directly
/// rather than the bare match half.
#[cfg(not(dekki_verus))]
pub const fn card_visible_reveal_consistency_check_is_chosen(showdown_hand_match: bool) -> bool {
    showdown_hand_match
}

// The verified definition: same executable body as above,
// plus the contract pinning the card_visible
// reveal-consistency check step being chosen to exactly
// a showdown outcome with the card in a hand zone —
// chosen then, and never otherwise. The check site's
// not-chosen arm still computes the same value
// defensively so card_visible answers the same way
// either way.
#[cfg(dekki_verus)]
verus! {
    pub fn card_visible_reveal_consistency_check_is_chosen(showdown_hand_match: bool)
        -> (result: bool)
        ensures
            result == showdown_hand_match,
    {
        showdown_hand_match
    }
}

/// Whether the default-visibility
/// check step is chosen in the
/// Hold'em module's
/// `GameModule::card_visible`:
/// exactly when the showdown-hand
/// match holds
/// (`showdown_hand_match`), so this
/// step computes the
/// default-visibility value (the
/// zone read joined through
/// `default_card_is_visible`)
/// following the showdown-reveal
/// authorization. It follows
/// [`card_visible_reveal_consistency_check_is_chosen`],
/// which gated the reveal-consistency
/// computation just before it, so
/// this computation is the next
/// ungated step. The not-chosen arm
/// still computes the same value
/// defensively, so `card_visible`
/// answers the same way either way.
/// The Hold'em module calls this for
/// its production check gating
/// decision, so that step keys on
/// the proved predicate directly
/// rather than the bare match half.
#[cfg(not(dekki_verus))]
pub const fn card_visible_default_visibility_check_is_chosen(showdown_hand_match: bool) -> bool {
    showdown_hand_match
}

// The verified definition: same executable body as above,
// plus the contract pinning the card_visible
// default-visibility check step being chosen to exactly
// a showdown outcome with the card in a hand zone —
// chosen then, and never otherwise. The check site's
// not-chosen arm still computes the same value
// defensively so card_visible answers the same way
// either way.
#[cfg(dekki_verus)]
verus! {
    pub fn card_visible_default_visibility_check_is_chosen(showdown_hand_match: bool)
        -> (result: bool)
        ensures
            result == showdown_hand_match,
    {
        showdown_hand_match
    }
}

/// Whether the reveal-or-default
/// join step is chosen in the
/// Hold'em module's
/// `GameModule::card_visible`:
/// exactly when the showdown-hand
/// match holds
/// (`showdown_hand_match`), so this
/// step joins the showdown-reveal
/// authorization with the
/// default-visibility value through
/// `card_is_visible_by_reveal_or_default`
/// following the default-visibility
/// computation. It follows
/// [`card_visible_default_visibility_check_is_chosen`],
/// which gated the default-visibility
/// computation just before it, so
/// this join is the next ungated
/// step. The not-chosen arm still
/// computes the same join
/// defensively, so `card_visible`
/// answers the same way either way.
/// The Hold'em module calls this for
/// its production join gating
/// decision, so that step keys on
/// the proved predicate directly
/// rather than the bare match half.
#[cfg(not(dekki_verus))]
pub const fn card_visible_reveal_or_default_join_is_chosen(showdown_hand_match: bool) -> bool {
    showdown_hand_match
}

// The verified definition: same executable body as above,
// plus the contract pinning the card_visible
// reveal-or-default join step being chosen to exactly
// a showdown outcome with the card in a hand zone —
// chosen then, and never otherwise. The join site's
// not-chosen arm still computes the same join
// defensively so card_visible answers the same way
// either way.
#[cfg(dekki_verus)]
verus! {
    pub fn card_visible_reveal_or_default_join_is_chosen(showdown_hand_match: bool)
        -> (result: bool)
        ensures
            result == showdown_hand_match,
    {
        showdown_hand_match
    }
}
