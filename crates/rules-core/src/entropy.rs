//! Injected randomness and the unbiased shuffle.
//!
//! `rules-core` never reads the clock or a global RNG. The application passes
//! an [`Entropy`] source in: the OS CSPRNG in the service and the local host,
//! and [`DeterministicEntropy`] in tests and replays. A transaction retry
//! reuses the same pre-drawn values (`docs/architecture.md`, commands).

/// A source of uniformly random 64-bit words.
pub trait Entropy {
    /// The next uniformly random word.
    fn next_u64(&mut self) -> u64;

    /// Fill `out` with random bytes.
    fn fill_bytes(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(8) {
            let word = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&word[..chunk.len()]);
        }
    }
}

/// A uniform value in `0..n`, by rejection sampling so no value is favoured.
///
/// Values below `2^64 mod n` are rejected; the accepted range then holds a
/// whole number of copies of `0..n`. Returns `None` when `n` is zero.
pub fn uniform_below(entropy: &mut (impl Entropy + ?Sized), n: u64) -> Option<u64> {
    if n == 0 {
        return None;
    }
    let threshold = n.wrapping_neg() % n;
    loop {
        let x = entropy.next_u64();
        if x >= threshold {
            return Some(x % n);
        }
    }
}

/// Shuffle `items` in place with Fisher–Yates driven by `entropy`.
pub fn shuffle<T>(items: &mut [T], entropy: &mut (impl Entropy + ?Sized)) {
    for i in (1..items.len()).rev() {
        let bound = u64::try_from(i + 1).unwrap_or(u64::MAX);
        let j = uniform_below(entropy, bound).map_or(0, |j| usize::try_from(j).unwrap_or(0));
        items.swap(i, j);
    }
}

/// SplitMix64: a small, fast, **non-cryptographic** generator for tests,
/// fixtures and seeded random walks. Never use it to deal real hands; the
/// service and local host pass the OS CSPRNG.
#[derive(Clone, Debug)]
pub struct DeterministicEntropy {
    state: u64,
}

impl DeterministicEntropy {
    /// A generator seeded with `seed`.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }
}

impl Entropy for DeterministicEntropy {
    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Replays fixed words, to force the rejection branch.
    struct Script(Vec<u64>);

    impl Entropy for Script {
        fn next_u64(&mut self) -> u64 {
            self.0.remove(0)
        }
    }

    #[test]
    fn uniform_below_rejects_the_biased_tail() {
        // 2^64 mod 3 = 1, so 0 is rejected and the next word is used.
        let mut e = Script(vec![0, 7]);
        assert_eq!(uniform_below(&mut e, 3), Some(7 % 3));
        assert!(e.0.is_empty());
        assert_eq!(uniform_below(&mut DeterministicEntropy::new(1), 0), None);
        assert_eq!(uniform_below(&mut DeterministicEntropy::new(1), 1), Some(0));
    }

    #[test]
    fn fill_bytes_handles_partial_words() {
        let mut out = [0u8; 13];
        DeterministicEntropy::new(9).fill_bytes(&mut out);
        let mut again = [0u8; 13];
        DeterministicEntropy::new(9).fill_bytes(&mut again);
        assert_eq!(out, again);
        assert!(out.iter().any(|b| *b != 0));
    }

    #[test]
    fn shuffle_is_a_permutation_and_seed_stable() {
        let mut a: Vec<u32> = (0..52).collect();
        let mut b = a.clone();
        shuffle(&mut a, &mut DeterministicEntropy::new(42));
        shuffle(&mut b, &mut DeterministicEntropy::new(42));
        assert_eq!(a, b);
        let mut sorted = a.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..52).collect::<Vec<_>>());
    }
}
