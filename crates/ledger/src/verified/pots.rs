//! The pot payout split built by Cargo and proved by Verus (#79).
//!
//! A pot layer that splits among tied winners pays every winner the same
//! base share, with the odd chips going one at a time to the first
//! winners in odd-chip order (`spec/HoldemPots.tla`, `TiedShare`). This
//! function is that arithmetic: the Hold'em module's `pots::credits`
//! calls it for every split pot instead of dividing inline. The solver
//! does not unfold `u64` div/mod into the contract's identity on its
//! own, so the proof needs the fundamental div/mod lemmas — and proof
//! code cannot live in a `verus_spec` body, which is plain Rust. The
//! definition therefore appears twice below, once for Cargo and once
//! inside `verus!` with the proof; the executable bodies are identical
//! apart from the proof block, and the ledger tests pin the split at
//! the public API.
//!
//! The contract is the payout half of #79's Verus acceptance criteria:
//! with `odd` winners receiving one extra chip, total awards are
//! `winners * base + odd`, which the contract pins equal to the pot
//! amount, and every share is `base` or `base + 1`, so tied shares
//! differ by at most one chip and no share is negative (`u64`). Pot
//! decomposition itself — layering contributions, eligibility, refunds —
//! stays in the Hold'em module under proptest; this proof covers only
//! the split arithmetic.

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
