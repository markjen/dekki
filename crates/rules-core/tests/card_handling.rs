//! Tests derived from the hand part of `spec/CardHandling.tla`.
//!
//! * `reference` restates `Start`, `Draw` and `Play` over plain vectors:
//!   `zones` indexed by deck position, and the event log as a list.
//! * Transition tests cover each action and its refusals.
//! * `random_walk` runs several hands per case, applying the same seeded
//!   actions to the engine and the reference, and checks `CardConservation`,
//!   `DrawOrder`, one zone per card, `HandPinsGame`'s deck half (each hand's
//!   shuffle record fixes its order) and the commitment after every step.

use dekki_rules_core::commitment::{Salt, verify};
use dekki_rules_core::{
    Card, CardError, CardMoved, DeterministicEntropy, HandCards, Rank, Seat, Suit, Zone,
};
use proptest::prelude::*;

mod reference {
    use super::{Card, Zone};

    #[derive(Clone, Debug)]
    pub struct Ref {
        pub deck: Vec<Card>,
        pub drawn: usize,
        pub zones: Vec<Zone>,
        /// (card, from, to) per move, in order.
        pub log: Vec<(Card, Zone, Zone)>,
    }

    impl Ref {
        pub fn start(deck: Vec<Card>) -> Self {
            let zones = vec![Zone::Stock; deck.len()];
            Self {
                deck,
                drawn: 0,
                zones,
                log: Vec::new(),
            }
        }

        fn pos(&self, card: Card) -> Option<usize> {
            self.deck.iter().position(|c| *c == card)
        }

        pub fn draw(&mut self, to: Zone) -> bool {
            if to == Zone::Stock || self.drawn == self.deck.len() {
                return false;
            }
            let card = self.deck[self.drawn];
            self.zones[self.drawn] = to;
            self.drawn += 1;
            self.log.push((card, Zone::Stock, to));
            true
        }

        pub fn play(&mut self, card: Card, from: Zone, to: Zone) -> bool {
            let Some(i) = self.pos(card) else {
                return false;
            };
            if to == Zone::Stock || from == Zone::Stock || self.zones[i] != from {
                return false;
            }
            self.zones[i] = to;
            self.log.push((card, from, to));
            true
        }

        pub fn zone_of(&self, card: Card) -> Option<Zone> {
            self.pos(card).map(|i| self.zones[i])
        }
    }
}

const NINE_HEARTS: Card = Card::new(Rank::Nine, Suit::Hearts);

fn small_deck() -> Vec<Card> {
    [Rank::Ace, Rank::King, Rank::Queen, Rank::Jack]
        .into_iter()
        .map(|r| Card::new(r, Suit::Spades))
        .collect()
}

fn hand(order: Vec<Card>) -> HandCards {
    HandCards::from_order(order, Salt([3; 32])).unwrap().0
}

#[test]
fn start_puts_every_card_in_the_stock_and_commits() {
    let (cards, record) =
        HandCards::shuffle(&Card::standard_deck(), &mut DeterministicEntropy::new(1)).unwrap();
    assert_eq!(cards.drawn(), 0);
    assert_eq!(cards.remaining(), 52);
    assert_eq!(cards.cards_in(Zone::Stock).len(), 52);
    assert_eq!(record.order, cards.order());
    assert!(verify(&record.commitment, cards.order(), &record.salt));
    assert!(
        !format!("{record:?} {cards:?}").contains('♠'),
        "Debug output never prints the deck order"
    );
}

#[test]
fn start_rejects_bad_compositions() {
    let mut e = DeterministicEntropy::new(1);
    assert_eq!(
        HandCards::shuffle(&[], &mut e).unwrap_err(),
        CardError::EmptyDeck
    );
    let dup = [NINE_HEARTS, NINE_HEARTS];
    assert_eq!(
        HandCards::shuffle(&dup, &mut e).unwrap_err(),
        CardError::DuplicateCard(NINE_HEARTS)
    );
}

#[test]
fn draws_follow_deck_order_until_exhausted() {
    let deck = small_deck();
    let mut cards = hand(deck.clone());
    let seat = Zone::Hand(Seat(0));
    let first = cards.draw(seat).unwrap();
    assert_eq!(
        first,
        CardMoved {
            seq: 1,
            card: deck[0],
            from: Zone::Stock,
            to: seat
        }
    );
    assert_eq!(cards.draw(Zone::Burn).unwrap().card, deck[1]);
    assert_eq!(cards.draw(Zone::Stock), Err(CardError::IntoStock));
    cards.draw(Zone::Board).unwrap();
    cards.draw(Zone::Board).unwrap();
    assert_eq!(cards.draw(Zone::Board), Err(CardError::DeckExhausted));
    assert_eq!(cards.cards_in(Zone::Board), {
        let mut b = vec![deck[2], deck[3]];
        b.sort();
        b
    });
}

#[test]
fn moves_check_the_source_zone() {
    let deck = small_deck();
    let mut cards = hand(deck.clone());
    let seat = Zone::Hand(Seat(1));
    let card = cards.draw(seat).unwrap().card;
    let moved = cards.move_card(card, seat, Zone::Public).unwrap();
    assert_eq!((moved.seq, moved.from, moved.to), (2, seat, Zone::Public));
    assert_eq!(
        cards.move_card(card, seat, Zone::Trick),
        Err(CardError::WrongZone {
            card,
            expected: seat,
            actual: Zone::Public
        })
    );
    assert!(matches!(
        cards.move_card(deck[1], Zone::Stock, Zone::Trick),
        Err(CardError::WrongZone { .. })
    ));
    assert_eq!(
        cards.move_card(card, Zone::Public, Zone::Stock),
        Err(CardError::IntoStock)
    );
    assert_eq!(
        cards.move_card(NINE_HEARTS, Zone::Public, Zone::Trick),
        Err(CardError::UnknownCard(NINE_HEARTS))
    );
}

#[derive(Clone, Copy, Debug)]
enum Step {
    Draw(Zone),
    /// Move the card at this deck position to `to`, from wherever the reference says it is.
    Play(usize, Zone),
    /// Move with a deliberately wrong source zone.
    Misplay(usize, Zone, Zone),
}

fn zone() -> impl Strategy<Value = Zone> {
    prop_oneof![
        Just(Zone::Stock),
        Just(Zone::Burn),
        Just(Zone::Board),
        (0u8..3).prop_map(|s| Zone::Hand(Seat(s))),
        Just(Zone::Trick),
        Just(Zone::Kitty),
        Just(Zone::Discard),
        Just(Zone::Public),
    ]
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => zone().prop_map(Step::Draw),
        3 => (0usize..8, zone()).prop_map(|(i, z)| Step::Play(i, z)),
        1 => (0usize..8, zone(), zone()).prop_map(|(i, f, t)| Step::Misplay(i, f, t)),
    ]
}

fn check(cards: &HandCards, r: &reference::Ref, log: &[CardMoved]) -> Result<(), TestCaseError> {
    // Engine and reference agree card by card: one zone per card.
    for card in &r.deck {
        prop_assert_eq!(cards.zone_of(*card), r.zone_of(*card));
    }
    prop_assert_eq!(cards.drawn(), r.drawn);
    // CardConservation: out of the stock = the drawn prefix of the deck.
    let mut out: Vec<Card> = r
        .deck
        .iter()
        .copied()
        .filter(|c| cards.zone_of(*c) != Some(Zone::Stock))
        .collect();
    let mut prefix = r.deck[..r.drawn].to_vec();
    out.sort();
    prefix.sort();
    prop_assert_eq!(out, prefix);
    // DrawOrder: the i-th draw moved deck[i].
    let draws: Vec<Card> = log
        .iter()
        .filter(|m| m.from == Zone::Stock)
        .map(|m| m.card)
        .collect();
    prop_assert_eq!(&draws[..], &r.deck[..r.drawn]);
    // Movement records match the reference log and are numbered 1..n.
    let records: Vec<(Card, Zone, Zone)> = log.iter().map(|m| (m.card, m.from, m.to)).collect();
    prop_assert_eq!(&records, &r.log);
    for (i, m) in log.iter().enumerate() {
        prop_assert_eq!(m.seq as usize, i + 1);
        prop_assert!(m.to != Zone::Stock, "a card returned to the stock");
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn random_walk(
        seed in any::<u64>(),
        deck_size in 1usize..9,
        hands in prop::collection::vec(prop::collection::vec(step(), 0..30), 1..4),
    ) {
        let composition: Vec<Card> = Card::standard_deck().into_iter().take(deck_size).collect();
        let mut entropy = DeterministicEntropy::new(seed);
        for steps in hands {
            // Start: a fresh shuffle per hand. Its record fixes the order.
            let (mut cards, record) = HandCards::shuffle(&composition, &mut entropy).unwrap();
            prop_assert!(verify(&record.commitment, &record.order, &record.salt));
            let mut model = reference::Ref::start(record.order.clone());
            let mut log = Vec::new();
            for s in steps {
                let (got, enabled) = match s {
                    Step::Draw(to) => (cards.draw(to), model.draw(to)),
                    Step::Play(i, to) => {
                        let card = model.deck[i % model.deck.len()];
                        let from = model.zone_of(card).unwrap();
                        (cards.move_card(card, from, to), model.play(card, from, to))
                    }
                    Step::Misplay(i, from, to) => {
                        let card = model.deck[i % model.deck.len()];
                        (cards.move_card(card, from, to), model.play(card, from, to))
                    }
                };
                prop_assert_eq!(got.is_ok(), enabled, "{:?}: engine {:?}", s, got);
                if let Ok(m) = got {
                    log.push(m);
                }
                check(&cards, &model, &log)?;
            }
            prop_assert_eq!(cards.order(), &record.order[..], "the hand's order never changes");
        }
    }
}
