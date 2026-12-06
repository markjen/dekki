//! One hand's cards: the private deck order, the draw cursor, and the zone
//! each card is in. Ported from the hand part of `spec/CardHandling.tla`
//! (`Start`, `Draw`, `Play`); game selection and hand pinning live in
//! `dekki-table`.
//!
//! | TLA+ | Rust |
//! | --- | --- |
//! | `s.deck` | [`HandCards::order`] (private, audit only) |
//! | `s.drawn` | [`HandCards::drawn`] |
//! | `s.zones` | [`HandCards::zone_of`] |
//! | `Start(p, deck)` | [`HandCards::shuffle`] / [`HandCards::from_order`] |
//! | `Draw(zone)` | [`HandCards::draw`] |
//! | `Play(p, c)` | [`HandCards::move_card`] from [`Zone::Hand`] to [`Zone::Public`] |
//!
//! Invariants kept by construction and checked in the tests:
//! `CardConservation` (the cards out of the stock are exactly the drawn
//! prefix of the deck), `DrawOrder` (draw events follow the deck order), and
//! one zone per card.

use std::collections::BTreeMap;

use crate::Card;
use crate::commitment::{DeckCommitment, Salt, commit};
use crate::entropy::{Entropy, shuffle};

/// A seat within one hand. Hands pin seats, so card ownership is by seat.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct Seat(pub u8);

/// A named place a card can be (`docs/architecture.md`, portable backend).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Zone {
    /// Undealt, in deck order behind the cursor. Cards never return here.
    Stock,
    /// Burned face down (Hold'em).
    Burn,
    /// Community cards (Hold'em).
    Board,
    /// A seat's private hand.
    Hand(Seat),
    /// The trick being played (Hearts, Euchre) or the current combination (Big Two).
    Trick,
    /// Cards set aside face down: Euchre's kitty.
    Kitty,
    /// Cards out of play: won tricks, Big Two's cleared combinations, mucked hands.
    Discard,
    /// Played face up and settled in public (the model's `Public`).
    Public,
}

/// One card movement record (`CardMoved`): card, source, destination and
/// its sequence number within the hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CardMoved {
    /// 1-based order of this movement within the hand.
    pub seq: u32,
    /// The card.
    pub card: Card,
    /// Where it was.
    pub from: Zone,
    /// Where it went.
    pub to: Zone,
}

/// The internal `DeckShuffled` record. It holds the exact order, so it
/// belongs in restricted audit storage and never in a view, log or export.
#[derive(Clone, PartialEq, Eq)]
pub struct DeckShuffled {
    /// The exact deck order, top first.
    pub order: Vec<Card>,
    /// The salt for the commitment.
    pub salt: Salt,
    /// The commitment recorded before any deal.
    pub commitment: DeckCommitment,
}

impl std::fmt::Debug for DeckShuffled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeckShuffled")
            .field("cards", &self.order.len())
            .field("commitment", &self.commitment)
            .finish_non_exhaustive()
    }
}

/// Why a card operation was refused. A refusal changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CardError {
    /// The deck composition is empty.
    #[error("the deck is empty")]
    EmptyDeck,
    /// The deck composition repeats a card.
    #[error("the deck repeats {0}")]
    DuplicateCard(Card),
    /// The deck is longer than the canonical encoding allows.
    #[error("the deck is too large")]
    DeckTooLarge,
    /// Every card has been drawn.
    #[error("no cards are left to draw")]
    DeckExhausted,
    /// Cards never go back into the stock.
    #[error("cards cannot return to the stock")]
    IntoStock,
    /// The card is not in this hand's deck.
    #[error("{0} is not in this deck")]
    UnknownCard(Card),
    /// The card is not where the move says it is.
    #[error("{card} is in {actual:?}, not {expected:?}")]
    WrongZone {
        /// The card.
        card: Card,
        /// Where the move expected it.
        expected: Zone,
        /// Where it is.
        actual: Zone,
    },
}

/// One hand's card state.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HandCards {
    order: Vec<Card>,
    drawn: usize,
    zones: BTreeMap<Card, Zone>,
    moves: u32,
}

impl std::fmt::Debug for HandCards {
    // The order is private: Debug output can reach logs and crash traces.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HandCards")
            .field("cards", &self.order.len())
            .field("drawn", &self.drawn)
            .field("moves", &self.moves)
            .finish_non_exhaustive()
    }
}

impl HandCards {
    /// `Start`: shuffle `composition` with Fisher–Yates, draw a salt, and
    /// commit to the order before any card is dealt.
    ///
    /// # Errors
    ///
    /// The composition is empty, too large, or repeats a card.
    pub fn shuffle(
        composition: &[Card],
        entropy: &mut (impl Entropy + ?Sized),
    ) -> Result<(Self, DeckShuffled), CardError> {
        validate(composition)?;
        let mut order = composition.to_vec();
        shuffle(&mut order, entropy);
        let mut salt = [0u8; 32];
        entropy.fill_bytes(&mut salt);
        Self::from_order(order, Salt(salt))
    }

    /// Rebuild a hand from a recorded order and salt, for replay and audit.
    ///
    /// # Errors
    ///
    /// The order is empty, too large, or repeats a card.
    pub fn from_order(order: Vec<Card>, salt: Salt) -> Result<(Self, DeckShuffled), CardError> {
        validate(&order)?;
        let commitment = commit(&order, &salt);
        let zones = order.iter().map(|c| (*c, Zone::Stock)).collect();
        let record = DeckShuffled {
            order: order.clone(),
            salt,
            commitment,
        };
        Ok((
            Self {
                order,
                drawn: 0,
                zones,
                moves: 0,
            },
            record,
        ))
    }

    /// `Draw(zone)`: move the next card in deck order to `to`.
    ///
    /// # Errors
    ///
    /// [`CardError::DeckExhausted`] or [`CardError::IntoStock`].
    pub fn draw(&mut self, to: Zone) -> Result<CardMoved, CardError> {
        if to == Zone::Stock {
            return Err(CardError::IntoStock);
        }
        let card = *self.order.get(self.drawn).ok_or(CardError::DeckExhausted)?;
        self.drawn += 1;
        Ok(self.record(card, Zone::Stock, to))
    }

    /// Move `card` from `from` to `to`, such as a play (`Play(p, c)`), a pass,
    /// a trick being gathered or a discard.
    ///
    /// # Errors
    ///
    /// The card is unknown, not in `from`, or `to` is the stock. Drawing out
    /// of the stock goes through [`Self::draw`] so draw order is kept.
    pub fn move_card(&mut self, card: Card, from: Zone, to: Zone) -> Result<CardMoved, CardError> {
        if to == Zone::Stock {
            return Err(CardError::IntoStock);
        }
        let actual = *self.zones.get(&card).ok_or(CardError::UnknownCard(card))?;
        if actual != from || from == Zone::Stock {
            return Err(CardError::WrongZone {
                card,
                expected: from,
                actual,
            });
        }
        Ok(self.record(card, from, to))
    }

    fn record(&mut self, card: Card, from: Zone, to: Zone) -> CardMoved {
        self.zones.insert(card, to);
        self.moves += 1;
        CardMoved {
            seq: self.moves,
            card,
            from,
            to,
        }
    }

    /// The zone `card` is in, or `None` if it is not in this deck.
    #[must_use]
    pub fn zone_of(&self, card: Card) -> Option<Zone> {
        self.zones.get(&card).copied()
    }

    /// The cards in `zone`, in card order (not deal order).
    #[must_use]
    pub fn cards_in(&self, zone: Zone) -> Vec<Card> {
        self.zones
            .iter()
            .filter(|(_, z)| **z == zone)
            .map(|(c, _)| *c)
            .collect()
    }

    /// How many cards have been drawn from the stock.
    #[must_use]
    pub const fn drawn(&self) -> usize {
        self.drawn
    }

    /// How many cards are left in the stock.
    #[must_use]
    pub fn remaining(&self) -> usize {
        self.order.len() - self.drawn
    }

    /// The exact deck order. Audit and replay only: never put it in a view.
    #[must_use]
    pub fn order(&self) -> &[Card] {
        &self.order
    }
}

fn validate(order: &[Card]) -> Result<(), CardError> {
    if order.is_empty() {
        return Err(CardError::EmptyDeck);
    }
    if u16::try_from(order.len()).is_err() {
        return Err(CardError::DeckTooLarge);
    }
    let mut seen = std::collections::BTreeSet::new();
    for card in order {
        if !seen.insert(*card) {
            return Err(CardError::DuplicateCard(*card));
        }
    }
    Ok(())
}
