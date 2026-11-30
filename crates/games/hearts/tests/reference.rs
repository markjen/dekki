//! A reference model for Hearts: a plain, independent port of the rules
//! in `spec/Hearts.tla` (scaled to the full 52-card deck and the
//! three-card pass), used by the random walk to cross-check the engine.
//!
//! The reference keeps hands as sets and implements the pass, the play
//! legality, trick winning, and scoring directly from the rules text in
//! `docs/rules/hearts.md`, sharing no code with the engine. Any
//! disagreement between the two is a bug in one of them.

use std::collections::BTreeSet;

use dekki_game_hearts::{PassDirection, Phase, TWO_OF_CLUBS, is_point, points};
use dekki_rules_core::{Card, Seat, Suit};

/// The reference hand state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefHand {
    /// Hands per seat, as sets.
    pub hands: [BTreeSet<Card>; 4],
    /// The current trick, in play order.
    pub trick: Vec<(Seat, Card)>,
    /// The current trick number, 1 through 13.
    pub trick_number: u8,
    /// The seat leading the current trick.
    pub leader: Seat,
    /// The seat to act now.
    pub turn: Seat,
    /// Cards each seat has won.
    pub taken: [BTreeSet<Card>; 4],
    /// Whether a heart has been played.
    pub broken: bool,
    /// The hand phase.
    pub phase: Phase,
    /// The pass direction for this hand.
    pub direction: PassDirection,
    /// Whether each seat has passed.
    pub passed: [bool; 4],
    /// Each seat's submitted pass.
    pub picks: [Option<[Card; 3]>; 4],
    /// The hand scores once the hand completes.
    pub scores: Option<[i32; 4]>,
}

fn idx(seat: Seat) -> usize {
    (seat.0 - 1) as usize
}

fn next(seat: Seat) -> Seat {
    Seat((seat.0 % 4) + 1)
}

impl RefHand {
    /// A fresh hand from a deal: `hands` per seat, `direction` for the
    /// pass. On a hold hand the state starts playing with the 2♣ holder
    /// to lead; otherwise it starts passing with Seat(1) to pass first.
    #[must_use]
    pub fn new(hands: [BTreeSet<Card>; 4], direction: PassDirection) -> Self {
        let holder = (1..=4)
            .map(Seat)
            .find(|seat| hands[idx(*seat)].contains(&TWO_OF_CLUBS))
            .unwrap_or(Seat(1));
        let (phase, turn) = if direction == PassDirection::Hold {
            (Phase::Playing, holder)
        } else {
            (Phase::Passing, Seat(1))
        };
        Self {
            hands,
            trick: Vec::new(),
            trick_number: 1,
            leader: holder,
            turn,
            taken: Default::default(),
            broken: false,
            phase,
            direction,
            passed: [false; 4],
            picks: [None; 4],
            scores: None,
        }
    }

    /// The reason `card` is illegal for `seat` now, or `None` when legal.
    /// Written directly from the rules, not from the engine's predicate.
    #[must_use]
    pub fn play_reason(&self, seat: Seat, card: Card) -> Option<&'static str> {
        if self.phase != Phase::Playing {
            return Some("wrong phase");
        }
        if self.turn != seat {
            return Some("not your turn");
        }
        let hand = &self.hands[idx(seat)];
        if !hand.contains(&card) {
            return Some("not in hand");
        }
        if self.trick.is_empty() {
            if self.trick_number == 1 && card != TWO_OF_CLUBS {
                return Some("must lead 2♣");
            }
            if card.suit() == Suit::Hearts
                && !self.broken
                && !hand.iter().all(|c| c.suit() == Suit::Hearts)
            {
                return Some("hearts not broken");
            }
            return None;
        }
        let led = self.trick[0].1.suit();
        if hand.iter().any(|c| c.suit() == led) && card.suit() != led {
            return Some("must follow suit");
        }
        if self.trick_number == 1 && is_point(card) && !hand.iter().all(|c| is_point(*c)) {
            return Some("no points on the first trick");
        }
        None
    }

    /// The legal plays for `seat` now.
    #[must_use]
    pub fn legal_plays(&self, seat: Seat) -> Vec<Card> {
        self.hands[idx(seat)]
            .iter()
            .copied()
            .filter(|card| self.play_reason(seat, *card).is_none())
            .collect()
    }

    /// Submit `seat`'s pass. On the fourth pass the cards move.
    ///
    /// # Errors
    ///
    /// The pass is out of turn, repeated, or holds a card the seat does
    /// not have.
    pub fn pass(&mut self, seat: Seat, picks: [Card; 3]) -> Result<(), String> {
        if self.phase != Phase::Passing {
            return Err("not passing".to_string());
        }
        if self.turn != seat {
            return Err("not your turn".to_string());
        }
        if self.passed[idx(seat)] {
            return Err("already passed".to_string());
        }
        let mut seen = BTreeSet::new();
        for card in picks {
            if !seen.insert(card) {
                return Err("duplicate pass card".to_string());
            }
            if !self.hands[idx(seat)].contains(&card) {
                return Err("card not in hand".to_string());
            }
        }
        self.passed[idx(seat)] = true;
        self.picks[idx(seat)] = Some(picks);
        if self.passed == [true; 4] {
            for from in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                let Some(to) = self.direction.recipient(from) else {
                    continue;
                };
                let Some(passed) = self.picks[idx(from)] else {
                    continue;
                };
                for card in passed {
                    self.hands[idx(from)].remove(&card);
                    self.hands[idx(to)].insert(card);
                }
            }
            self.leader = (1..=4)
                .map(Seat)
                .find(|seat| self.hands[idx(*seat)].contains(&TWO_OF_CLUBS))
                .unwrap_or(Seat(1));
            self.turn = self.leader;
            self.phase = Phase::Playing;
        } else {
            self.turn = next(seat);
        }
        Ok(())
    }

    /// Play `card` for `seat`.
    ///
    /// # Errors
    ///
    /// The play is illegal.
    pub fn play(&mut self, seat: Seat, card: Card) -> Result<(), String> {
        if let Some(reason) = self.play_reason(seat, card) {
            return Err(reason.to_string());
        }
        self.hands[idx(seat)].remove(&card);
        self.trick.push((seat, card));
        if card.suit() == Suit::Hearts {
            self.broken = true;
        }
        if self.trick.len() < 4 {
            self.turn = next(seat);
            return Ok(());
        }
        let led = self.trick[0].1.suit();
        let winner = self
            .trick
            .iter()
            .filter(|(_, c)| c.suit() == led)
            .max_by_key(|(_, c)| c.rank())
            .map(|(s, _)| *s)
            .expect("a trick has a winner");
        for (_, trick_card) in self.trick.drain(..) {
            self.taken[idx(winner)].insert(trick_card);
        }
        self.leader = winner;
        self.turn = winner;
        if self.trick_number == 13 {
            // Score the hand independently: raw points, with the moon
            // adjustment (all 26 points scores -26 for the shooter).
            let raw: [i32; 4] = [
                self.taken_points(Seat(1)),
                self.taken_points(Seat(2)),
                self.taken_points(Seat(3)),
                self.taken_points(Seat(4)),
            ];
            let scores = if let Some(shooter) = raw.iter().position(|score| *score == 26) {
                let mut scores = [0; 4];
                scores[shooter] = -26;
                scores
            } else {
                raw
            };
            self.scores = Some(scores);
            self.phase = Phase::Complete;
        } else {
            self.trick_number += 1;
        }
        Ok(())
    }

    /// Points taken by `seat` so far this hand.
    #[must_use]
    pub fn taken_points(&self, seat: Seat) -> i32 {
        self.taken[idx(seat)].iter().map(|c| points(*c)).sum()
    }
}
