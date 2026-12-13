//! The checked stack update and the pot layer amount, payout split,
//! selection predicates, odd-chip order, run-merging step,
//! per-winner share, distinct-level compression, credit
//! accumulation, and contributor counting built by Cargo and proved by Verus.

pub(crate) mod pots;

// The standalone verifier enables this cfg without a Cargo dependency on
// vstd; the cfg is declared in the workspace Cargo.toml so a typo still warns.

#[cfg(dekki_verus)]
use vstd::prelude::*;

#[cfg(not(dekki_verus))]
macro_rules! verus {
    ($item:item) => {
        $item
    };
}

verus! {
    pub(crate) enum StackError {
        BelowZero,
        Overflow,
        AboveLimit,
    }
}

#[cfg_attr(dekki_verus, vstd::prelude::verus_spec(result =>
    ensures
        match result {
            Ok(value) => value as int == stack as int + delta as int && value <= max,
            Err(StackError::BelowZero) => (stack as int + delta as int) < 0,
            Err(StackError::Overflow) => stack as int + delta as int > u64::MAX as int,
            Err(StackError::AboveLimit) =>
                (max as int) < stack as int + delta as int && stack as int + delta as int <= u64::MAX as int,
        },
))]
pub(crate) fn apply(stack: u64, delta: i64, max: u64) -> Result<u64, StackError> {
    // The sum of a u64 and i64 always fits in i128, even for i64::MIN.
    let total = stack as i128 + delta as i128;
    if total < 0 {
        return Err(StackError::BelowZero);
    }
    if total > u64::MAX as i128 {
        return Err(StackError::Overflow);
    }
    if total > max as i128 {
        return Err(StackError::AboveLimit);
    }
    Ok(total as u64)
}
