//! The pot payout split built by Cargo and proved by Verus (#79).
//!
//! A pot layer that splits among tied winners pays every winner the same
//! base share, with the odd chips going one at a time to the first
//! winners in odd-chip order (`spec/HoldemPots.tla`, `TiedShare`). This
//! function is that arithmetic: the Hold'em module's `pots::credits`
//! calls it for every split pot instead of dividing inline, so the
//! function Cargo builds is the function Verus proves.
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
#[cfg_attr(dekki_verus, vstd::prelude::verus_spec(result =>
    ensures
        match result {
            None => winners == 0,
            Some((base, odd)) => winners > 0
                && (odd as int) < (winners as int)
                && (amount as int)
                    == (base as int) * (winners as int) + (odd as int),
        },
))]
pub fn split_pot(amount: u64, winners: u64) -> Option<(u64, u64)> {
    if winners == 0 {
        return None;
    }
    Some((amount / winners, amount % winners))
}
