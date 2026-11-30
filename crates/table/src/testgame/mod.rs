//! The scripted high-card mini-game (#64): the phase-1 test game, so the
//! vertical slice doesn't wait for Hearts.
//!
//! Two seats each draw one card from a fixed eight-card deck; each seat
//! reveals its card, and the higher card wins. There are no variant
//! options and no betting. The module is behind the `testgame` feature
//! and never appears in the production rule catalog: it has no proto
//! game ([`crate::flow::catalog::ModuleInfo::proto_game`] is `None`).
//!
//! The winner is the seat holding the higher card once both are
//! revealed; [`winner`] reads it from the dealt hand. Ties are
//! impossible — the deck holds distinct cards.

use dekki_rules_core::{
    Card, Dealt, Entropy, GameModule, HandCards, Rank, Seat, Suit, Transition, Zone,
};

use crate::flow::catalog::{ModuleInfo, module_info};

/// The module's catalog entry: two players, no betting, no proto game.
#[must_use]
pub fn info() -> ModuleInfo {
    module_info::<TestGame>(2, 2, false, None)
}

/// The scripted high-card game. A unit struct: all state lives in
/// [`State`] and [`HandCards`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TestGame;

/// No variant options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Config;

/// Per-hand state: which seats revealed their card, and the card each
/// seat showed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// `revealed[n - 1]` is whether seat `n` revealed.
    pub revealed: [bool; 2],
    /// `shown[n - 1]` is the card seat `n` revealed, if any.
    pub shown: [Option<Card>; 2],
}

/// The one player action: reveal your own card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Reveal the seat's card, moving it to the public zone.
    Reveal,
}

/// A reveal, carrying the card that went public.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A seat revealed `card`.
    Revealed {
        /// The revealing seat.
        seat: Seat,
        /// The card that went public.
        card: Card,
    },
}

/// Why a deal or an action was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// High card needs exactly two seats.
    #[error("high card needs exactly two seats")]
    WrongSeatCount,
    /// The seat is not in this hand.
    #[error("seat {0:?} is not in this hand")]
    NotSeated(Seat),
    /// The seat already revealed its card.
    #[error("seat {0:?} already revealed")]
    AlreadyRevealed(Seat),
    /// A card operation failed.
    #[error(transparent)]
    Card(#[from] dekki_rules_core::CardError),
}

/// The fixed deck: ranks two through nine of spades.
fn deck() -> Vec<Card> {
    [
        Rank::Two,
        Rank::Three,
        Rank::Four,
        Rank::Five,
        Rank::Six,
        Rank::Seven,
        Rank::Eight,
        Rank::Nine,
    ]
    .iter()
    .map(|rank| Card::new(*rank, Suit::Spades))
    .collect()
}

/// The winning seat once both cards are revealed: the seat holding the
/// higher card. `None` while either card is still hidden.
#[must_use]
pub fn winner(state: &State) -> Option<Seat> {
    let (first, second) = (state.shown[0]?, state.shown[1]?);
    Some(if first > second { Seat(1) } else { Seat(2) })
}

impl GameModule for TestGame {
    type Config = Config;
    type State = State;
    type Action = Action;
    type Event = Event;
    type Error = Error;

    const NAME: &'static str = "testgame";
    const RULES_VERSION: u32 = 1;

    fn composition(&self, _config: &Self::Config) -> Vec<Card> {
        deck()
    }

    fn deal(
        &self,
        config: &Self::Config,
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        if seats != 2 {
            return Err(Error::WrongSeatCount);
        }
        let (mut cards, record) = HandCards::shuffle(&self.composition(config), entropy)?;
        for seat in [Seat(1), Seat(2)] {
            cards.draw(Zone::Hand(seat))?;
        }
        Ok(Dealt {
            transition: Transition {
                state: State {
                    revealed: [false, false],
                    shown: [None, None],
                },
                cards,
                events: Vec::new(),
            },
            record,
        })
    }

    fn legal_actions(
        &self,
        state: &Self::State,
        _cards: &HandCards,
        seat: Seat,
    ) -> Vec<Self::Action> {
        if (seat.0 == 1 || seat.0 == 2) && !state.revealed[usize::from(seat.0 - 1)] {
            vec![Action::Reveal]
        } else {
            Vec::new()
        }
    }

    /// The mini-game has one action, so a timeout reveals the seat's card
    /// when it is still hidden, and does nothing once it is revealed.
    fn automatic_action(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
    ) -> Option<Self::Action> {
        self.legal_actions(state, cards, seat).into_iter().next()
    }

    fn apply(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<Transition<Self::State, Self::Event>, Self::Error> {
        let Action::Reveal = action;
        if seat.0 != 1 && seat.0 != 2 {
            return Err(Error::NotSeated(seat));
        }
        let index = usize::from(seat.0 - 1);
        if state.revealed[index] {
            return Err(Error::AlreadyRevealed(seat));
        }
        let mut next_cards = cards.clone();
        let card = cards
            .cards_in(Zone::Hand(seat))
            .first()
            .copied()
            .ok_or(Error::NotSeated(seat))?;
        let moved = next_cards.move_card(card, Zone::Hand(seat), Zone::Public)?;
        let mut next_state = *state;
        next_state.revealed[index] = true;
        next_state.shown[index] = Some(moved.card);
        Ok(Transition {
            state: next_state,
            cards: next_cards,
            events: vec![Event::Revealed {
                seat,
                card: moved.card,
            }],
        })
    }

    fn is_complete(&self, state: &Self::State) -> bool {
        state.revealed == [true, true]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::DeterministicEntropy;

    fn dealt() -> (State, HandCards) {
        let mut entropy = DeterministicEntropy::new(7);
        let dealt = TestGame
            .deal(&Config, 2, &mut entropy)
            .expect("two-seat deal");
        (dealt.transition.state, dealt.transition.cards)
    }

    #[test]
    fn timeout_reveals_an_unrevealed_seat_and_nothing_after() {
        let (state, cards) = dealt();
        assert_eq!(
            TestGame.automatic_action(&state, &cards, Seat(1)),
            Some(Action::Reveal)
        );
        assert_eq!(
            TestGame.automatic_action(&state, &cards, Seat(2)),
            Some(Action::Reveal)
        );
        assert_eq!(TestGame.automatic_action(&state, &cards, Seat(3)), None);

        let revealed = TestGame
            .apply(&state, &cards, Seat(1), &Action::Reveal)
            .expect("seat 1 reveals");
        assert_eq!(
            TestGame.automatic_action(&revealed.state, &revealed.cards, Seat(1)),
            None
        );
        assert_eq!(
            TestGame.automatic_action(&revealed.state, &revealed.cards, Seat(2)),
            Some(Action::Reveal)
        );
    }
}
