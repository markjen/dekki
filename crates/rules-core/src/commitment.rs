//! The per-hand salted deck commitment.
//!
//! Before any deal, the authority records `SHA-256(tag ‖ salt ‖ canonical
//! deck bytes)` (`docs/architecture.md`, audit). The order and the salt stay
//! in restricted audit storage; the commitment alone fixes one order without
//! revealing it, and supports a controlled later audit.

use sha2::{Digest, Sha256};

use crate::Card;

/// Domain separation for version 1 of the canonical encoding.
const TAG: &[u8] = b"dekki.deck.v1\0";

/// A random per-hand salt. Private: it lives with the deck in audit storage.
#[derive(Clone, PartialEq, Eq)]
pub struct Salt(pub [u8; 32]);

impl std::fmt::Debug for Salt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Salt(<redacted>)")
    }
}

/// The published commitment to one hand's deck order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DeckCommitment(pub [u8; 32]);

/// The canonical bytes of a deck order: a big-endian `u16` length, then each
/// card's [`Card::id`] in order.
#[must_use]
pub fn canonical_deck_bytes(order: &[Card]) -> Vec<u8> {
    let len = u16::try_from(order.len()).unwrap_or(u16::MAX);
    let mut bytes = Vec::with_capacity(2 + order.len());
    bytes.extend_from_slice(&len.to_be_bytes());
    bytes.extend(order.iter().map(|c| c.id()));
    bytes
}

/// Commit to `order` under `salt`.
#[must_use]
pub fn commit(order: &[Card], salt: &Salt) -> DeckCommitment {
    let mut hash = Sha256::new();
    hash.update(TAG);
    hash.update(salt.0);
    hash.update(canonical_deck_bytes(order));
    DeckCommitment(hash.finalize().into())
}

/// Whether `commitment` was made for `order` under `salt`.
#[must_use]
pub fn verify(commitment: &DeckCommitment, order: &[Card], salt: &Salt) -> bool {
    commit(order, salt) == *commitment
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commitment_binds_order_and_salt() {
        let deck = Card::standard_deck();
        let salt = Salt([7; 32]);
        let c = commit(&deck, &salt);
        assert!(verify(&c, &deck, &salt));
        let mut swapped = deck.clone();
        swapped.swap(0, 1);
        assert!(!verify(&c, &swapped, &salt));
        assert!(!verify(&c, &deck, &Salt([8; 32])));
        assert!(!verify(&c, &deck[..51], &salt));
    }

    #[test]
    fn canonical_bytes_are_length_prefixed_ids() {
        let order = [Card::from_id(51).unwrap(), Card::from_id(0).unwrap()];
        assert_eq!(canonical_deck_bytes(&order), vec![0, 2, 51, 0]);
        assert_eq!(format!("{:?}", Salt([1; 32])), "Salt(<redacted>)");
    }
}
