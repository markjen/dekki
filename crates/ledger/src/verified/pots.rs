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
//! `Refund` cases), and the Hold'em module calls them for every
//! layer instead of comparing inline. Winner selection among the
//! eligible, run merging, and conservation stay in the Hold'em
//! module under proptest.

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
