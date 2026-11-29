//! A toy game proves the `GameModule` interface is implementable end to end:
//! two seats each receive one card, then reveal; the higher card wins.

use dekki_rules_core::{
    Card, Dealt, Entropy, GameModule, HandCards, Seat, Transition, Viewer, Zone,
};

struct HighCard;

#[derive(Clone, Debug, PartialEq, Eq)]
struct State {
    revealed: [bool; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Reveal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Dealt,
    Revealed(Seat, Card),
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
enum Error {
    #[error("high card needs two seats")]
    Seats,
    #[error("not your turn")]
    NotYourTurn,
    #[error(transparent)]
    Cards(#[from] dekki_rules_core::CardError),
}

impl GameModule for HighCard {
    type Config = ();
    type State = State;
    type Action = Action;
    type Event = Event;
    type Error = Error;
    const NAME: &'static str = "high-card";
    const RULES_VERSION: u32 = 1;

    fn composition(&self, (): &()) -> Vec<Card> {
        Card::standard_deck()
    }

    fn deal(
        &self,
        config: &(),
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<State, Event>, Error> {
        if seats != 2 {
            return Err(Error::Seats);
        }
        let (mut cards, record) = HandCards::shuffle(&self.composition(config), entropy)?;
        cards.draw(Zone::Hand(Seat(0)))?;
        cards.draw(Zone::Hand(Seat(1)))?;
        let state = State {
            revealed: [false; 2],
        };
        Ok(Dealt {
            transition: Transition {
                state,
                cards,
                events: vec![Event::Dealt],
            },
            record,
        })
    }

    fn legal_actions(&self, state: &State, _: &HandCards, seat: Seat) -> Vec<Action> {
        let turn = usize::from(state.revealed[0]);
        if usize::from(seat.0) == turn && !self.is_complete(state) {
            vec![Action::Reveal]
        } else {
            Vec::new()
        }
    }

    fn apply(
        &self,
        state: &State,
        cards: &HandCards,
        seat: Seat,
        action: &Action,
    ) -> Result<Transition<State, Event>, Error> {
        if !self.legal_actions(state, cards, seat).contains(action) {
            return Err(Error::NotYourTurn);
        }
        let mut cards = cards.clone();
        let card = cards.cards_in(Zone::Hand(seat))[0];
        cards.move_card(card, Zone::Hand(seat), Zone::Public)?;
        let mut state = state.clone();
        state.revealed[usize::from(seat.0)] = true;
        Ok(Transition {
            state,
            cards,
            events: vec![Event::Revealed(seat, card)],
        })
    }

    fn is_complete(&self, state: &State) -> bool {
        state.revealed == [true, true]
    }
}

#[test]
fn a_toy_game_runs_through_the_interface() {
    let game = HighCard;
    let mut entropy = dekki_rules_core::DeterministicEntropy::new(5);
    assert_eq!(game.deal(&(), 3, &mut entropy).unwrap_err(), Error::Seats);
    let Dealt {
        transition: dealt,
        record,
    } = game.deal(&(), 2, &mut entropy).unwrap();
    assert_eq!(dealt.cards.drawn(), 2);
    assert_eq!(dealt.cards.order(), &record.order[..]);

    let (s0, s1) = (Seat(0), Seat(1));
    let mine = dealt.cards.cards_in(Zone::Hand(s0))[0];
    assert!(game.card_visible(&dealt.state, &dealt.cards, mine, Viewer::Seat(s0)));
    assert!(!game.card_visible(&dealt.state, &dealt.cards, mine, Viewer::Seat(s1)));
    assert!(!game.card_visible(&dealt.state, &dealt.cards, mine, Viewer::Rail));
    let undealt = record.order[2];
    assert!(!game.card_visible(&dealt.state, &dealt.cards, undealt, Viewer::Seat(s0)));

    assert_eq!(
        game.apply(&dealt.state, &dealt.cards, s1, &Action::Reveal),
        Err(Error::NotYourTurn)
    );
    let t1 = game
        .apply(&dealt.state, &dealt.cards, s0, &Action::Reveal)
        .unwrap();
    assert_eq!(t1.events, vec![Event::Revealed(s0, mine)]);
    assert!(
        game.card_visible(&t1.state, &t1.cards, mine, Viewer::Rail),
        "played face up"
    );
    let t2 = game
        .apply(&t1.state, &t1.cards, s1, &Action::Reveal)
        .unwrap();
    assert!(game.is_complete(&t2.state));
    assert!(game.legal_actions(&t2.state, &t2.cards, s0).is_empty());
}
