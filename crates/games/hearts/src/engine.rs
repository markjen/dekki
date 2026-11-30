//! The Hearts engine: the [`GameModule`] implementation.
//!
//! The mapping from `spec/Hearts.tla` and `spec/HeartsMatch.tla` to code
//! is in `docs/rules/hearts.md` (§6). Each model action is one
//! [`GameModule::apply`] call, committed atomically by the table:
//!
//! | Model action | Engine step | Atomic boundary |
//! | --- | --- | --- |
//! | `Pass` | Four sequential [`Action::Pass`] submissions, then the card movement on the fourth | Each submission is one transaction; the movement runs inside the fourth submission's transaction, so no seat ever sees a half-passed hand. |
//! | `Play` | One [`Action::Play`] | One transaction: legality check, card move, trick close and scoring. |
//! | `NextHand` | [`HeartsMatch::start_hand`](crate::matchplay::HeartsMatch::start_hand) | One transaction deals the next hand with the rotated pass direction and the folded match scores. |

use dekki_rules_core::{Card, Dealt, Entropy, GameModule, HandCards, Seat, Transition, Zone};

use crate::legality::{check_pass, legal_plays, lowest_legal_play, play_reason};
use crate::rules::{HeartsRules, PassDirection, TWO_OF_CLUBS, seat_index};
use crate::scoring::{fold_hand, match_over, score_hand, taken_points};
use crate::state::{Action, Error, Event, IllegalReason, Phase, State};

/// The Hearts module: a unit struct, all state lives in [`State`] and
/// [`HandCards`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hearts;

impl Hearts {
    /// Deal a hand with explicit match context: `hand_number` selects
    /// the pass direction ([`PassDirection::for_hand`]) and
    /// `match_scores` are the cumulative scores before this hand. This
    /// is what the match layer calls between hands; [`GameModule::deal`]
    /// is the first hand (`hand_number` 1, zero scores).
    ///
    /// # Errors
    ///
    /// The seat count is not four, or a card operation failed.
    pub fn deal_hand(
        &self,
        rules: &HeartsRules,
        hand_number: u32,
        match_scores: [i32; 4],
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<State, Event>, Error> {
        if seats != 4 {
            return Err(Error::WrongSeatCount);
        }
        let (mut cards, record) = HandCards::shuffle(&self.composition(rules), entropy)?;
        // Round-robin deal, one card at a time clockwise from Seat(1),
        // thirteen rounds.
        for _ in 0..13 {
            for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                cards.draw(Zone::Hand(seat))?;
            }
        }
        let hands = [
            cards.cards_in(Zone::Hand(Seat(1))),
            cards.cards_in(Zone::Hand(Seat(2))),
            cards.cards_in(Zone::Hand(Seat(3))),
            cards.cards_in(Zone::Hand(Seat(4))),
        ];
        let direction = PassDirection::for_hand(hand_number);
        let state = State::dealt(
            hands,
            direction,
            hand_number,
            match_scores,
            rules.effective_target(),
        );
        Ok(Dealt {
            transition: Transition {
                state,
                cards,
                events: Vec::new(),
            },
            record,
        })
    }

    /// All three-card combinations of `hand`, as pass actions. The hand
    /// has 13 cards, so this is 286 actions.
    fn pass_combinations(hand: &[Card]) -> Vec<Action> {
        let mut out = Vec::new();
        for i in 0..hand.len() {
            for j in (i + 1)..hand.len() {
                for k in (j + 1)..hand.len() {
                    out.push(Action::Pass([hand[i], hand[j], hand[k]]));
                }
            }
        }
        out
    }

    /// The three highest cards of `hand`: highest rank, ties broken by
    /// highest suit in canonical order. This is the timeout fallback for
    /// the passing phase (pinned here, #76): it sheds the most dangerous
    /// cards first. The three are returned in card order, matching the
    /// order [`legal_actions`](GameModule::legal_actions) enumerates
    /// pass combinations in.
    fn highest_three(hand: &[Card]) -> [Card; 3] {
        let mut sorted = hand.to_vec();
        sorted.sort_by_key(|card| (card.rank(), card.suit()));
        sorted.reverse();
        let mut top = [sorted[0], sorted[1], sorted[2]];
        top.sort();
        top
    }

    /// Apply a pass submission from `seat`.
    fn apply_pass(
        &self,
        state: &State,
        cards: &HandCards,
        seat: Seat,
        picks: [Card; 3],
    ) -> Result<Transition<State, Event>, Error> {
        if state.phase != Phase::Passing {
            return Err(Error::NotPassing);
        }
        if state.turn != seat {
            return Err(Error::NotYourTurn(seat));
        }
        if state.passed[seat_index(seat)] {
            return Err(Error::AlreadyPassed(seat));
        }
        let hand = cards.cards_in(Zone::Hand(seat));
        check_pass(&hand, seat, &picks)?;
        let mut next = state.clone();
        next.passed[seat_index(seat)] = true;
        next.pass_picks[seat_index(seat)] = Some(picks);
        let mut events = vec![Event::Passed { seat, cards: picks }];
        if next.passed == [true; 4] {
            // Everyone has passed: move the cards simultaneously. The
            // movement runs inside this transaction, so no seat ever
            // sees a half-passed hand (the model's atomic `Pass`).
            let mut next_cards = cards.clone();
            let direction = state.direction;
            for from in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                let Some(to) = direction.recipient(from) else {
                    continue;
                };
                let Some(passed) = next.pass_picks[seat_index(from)] else {
                    continue;
                };
                for card in passed {
                    next_cards.move_card(card, Zone::Hand(from), Zone::Hand(to))?;
                }
                events.push(Event::CardsPassed {
                    from,
                    to,
                    cards: passed,
                });
            }
            let leader = holder_of(&next_cards, TWO_OF_CLUBS).unwrap_or(Seat(1));
            next.leader = leader;
            next.turn = leader;
            next.phase = Phase::Playing;
            return Ok(Transition {
                state: next,
                cards: next_cards,
                events,
            });
        }
        next.turn = State::next_seat(seat);
        Ok(Transition {
            state: next,
            cards: cards.clone(),
            events,
        })
    }

    /// Apply a card play from `seat`.
    fn apply_play(
        &self,
        state: &State,
        cards: &HandCards,
        seat: Seat,
        card: Card,
    ) -> Result<Transition<State, Event>, Error> {
        if state.phase == Phase::Complete {
            return Err(Error::HandComplete);
        }
        if state.phase != Phase::Playing {
            return Err(Error::NotPlaying);
        }
        if state.turn != seat {
            return Err(Error::NotYourTurn(seat));
        }
        let hand = cards.cards_in(Zone::Hand(seat));
        if let Some(reason) = play_reason(state, &hand, seat, card) {
            return Err(match reason {
                IllegalReason::NotInHand => Error::CardNotInHand(card, seat),
                other => Error::IllegalPlay(other),
            });
        }
        let mut next = state.clone();
        let mut next_cards = cards.clone();
        next_cards.move_card(card, Zone::Hand(seat), Zone::Trick)?;
        next.trick.push((seat, card));
        let mut events = vec![Event::Played { seat, card }];
        let was_broken = next.hearts_broken;
        if card.suit() == dekki_rules_core::Suit::Hearts {
            next.hearts_broken = true;
            if !was_broken {
                events.push(Event::HeartsBroken { seat });
            }
        }
        if next.trick.len() < 4 {
            next.turn = State::next_seat(seat);
            return Ok(Transition {
                state: next,
                cards: next_cards,
                events,
            });
        }
        // The trick is complete: the highest card of the led suit wins.
        let led = next.trick[0].1.suit();
        let winner = next
            .trick
            .iter()
            .filter(|(_, c)| c.suit() == led)
            .max_by_key(|(_, c)| c.rank())
            .map(|(s, _)| *s)
            .unwrap_or(seat);
        let trick_cards: Vec<Card> = next.trick.iter().map(|(_, c)| *c).collect();
        let trick_points: i32 = trick_cards.iter().map(|c| crate::rules::points(*c)).sum();
        for trick_card in &trick_cards {
            next_cards.move_card(*trick_card, Zone::Trick, Zone::Discard)?;
        }
        next.taken[seat_index(winner)].extend_from_slice(&trick_cards);
        events.push(Event::TrickWon {
            winner,
            cards: trick_cards,
            points: trick_points,
        });
        next.trick.clear();
        next.leader = winner;
        next.turn = winner;
        if state.trick_number == 13 {
            let (scores, moon) = score_hand(&next.taken);
            let match_scores = fold_hand(state.match_scores, scores);
            let over = match_over(match_scores, state.target_score);
            next.hand_scores = Some(scores);
            next.phase = Phase::Complete;
            events.push(Event::HandComplete {
                scores,
                moon,
                match_scores,
                match_over: over,
            });
        } else {
            next.trick_number += 1;
        }
        Ok(Transition {
            state: next,
            cards: next_cards,
            events,
        })
    }
}

/// The seat holding `card`, if any.
fn holder_of(cards: &HandCards, card: Card) -> Option<Seat> {
    [Seat(1), Seat(2), Seat(3), Seat(4)]
        .into_iter()
        .find(|seat| cards.zone_of(card) == Some(Zone::Hand(*seat)))
}

impl GameModule for Hearts {
    type Config = HeartsRules;
    type State = State;
    type Action = Action;
    type Event = Event;
    type Error = Error;

    const NAME: &'static str = "hearts";
    const RULES_VERSION: u32 = crate::rules::RULES_VERSION;

    fn composition(&self, _config: &Self::Config) -> Vec<Card> {
        Card::standard_deck()
    }

    fn deal(
        &self,
        config: &Self::Config,
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        self.deal_hand(config, 1, [0; 4], seats, entropy)
    }

    fn legal_actions(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
    ) -> Vec<Self::Action> {
        if !(1..=4).contains(&seat.0) {
            return Vec::new();
        }
        match state.phase {
            Phase::Passing => {
                if state.turn == seat && !state.passed[seat_index(seat)] {
                    let hand = cards.cards_in(Zone::Hand(seat));
                    Self::pass_combinations(&hand)
                } else {
                    Vec::new()
                }
            }
            Phase::Playing => {
                if state.turn != seat {
                    return Vec::new();
                }
                let hand = cards.cards_in(Zone::Hand(seat));
                legal_plays(state, &hand, seat)
                    .into_iter()
                    .map(Action::Play)
                    .collect()
            }
            Phase::Complete => Vec::new(),
        }
    }

    /// The timeout fallback (pinned by #75, with the pass choice pinned
    /// here, #76): the three highest cards when passing, or the lowest
    /// legal card when playing. `None` when it is not the seat's turn.
    fn automatic_action(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
    ) -> Option<Self::Action> {
        if !(1..=4).contains(&seat.0) || state.turn != seat {
            return None;
        }
        match state.phase {
            Phase::Passing => {
                if state.passed[seat_index(seat)] {
                    return None;
                }
                let hand = cards.cards_in(Zone::Hand(seat));
                if hand.len() < 3 {
                    return None;
                }
                Some(Action::Pass(Self::highest_three(&hand)))
            }
            Phase::Playing => {
                let hand = cards.cards_in(Zone::Hand(seat));
                lowest_legal_play(state, &hand, seat).map(Action::Play)
            }
            Phase::Complete => None,
        }
    }

    fn apply(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<Transition<Self::State, Self::Event>, Self::Error> {
        if !(1..=4).contains(&seat.0) {
            return Err(Error::NotSeated(seat));
        }
        match action {
            Action::Pass(picks) => self.apply_pass(state, cards, seat, *picks),
            Action::Play(card) => self.apply_play(state, cards, seat, *card),
        }
    }

    fn is_complete(&self, state: &Self::State) -> bool {
        state.is_complete()
    }
}

/// Points taken by a seat so far this hand, for views.
pub(crate) fn taken_points_for(state: &State, seat: Seat) -> i32 {
    taken_points(&state.taken[seat_index(seat)])
}

/// Deal one hand with a fixed seed. Test helper, shared by the
/// integration tests.
#[cfg(test)]
pub(crate) fn dealt(seed: u64) -> (State, HandCards) {
    use dekki_rules_core::DeterministicEntropy;

    let mut entropy = DeterministicEntropy::new(seed);
    let dealt = Hearts
        .deal(&HeartsRules::default(), 4, &mut entropy)
        .expect("four-seat deal");
    (dealt.transition.state, dealt.transition.cards)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::DeterministicEntropy;

    #[test]
    fn deal_gives_thirteen_cards_and_the_two_of_clubs_leads() {
        let (state, cards) = dealt(1);
        assert_eq!(state.phase, Phase::Passing);
        assert_eq!(state.direction, PassDirection::Left);
        assert_eq!(state.hand_number, 1);
        assert_eq!(state.trick_number, 1);
        assert!(!state.hearts_broken);
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            assert_eq!(cards.cards_in(Zone::Hand(seat)).len(), 13);
        }
        assert_eq!(cards.remaining(), 0);
        // The 2♣ holder leads once the pass completes.
        assert_eq!(state.leader, holder_of(&cards, TWO_OF_CLUBS).unwrap());
    }

    #[test]
    fn deal_refuses_anything_but_four_seats() {
        let mut entropy = DeterministicEntropy::new(1);
        assert_eq!(
            Hearts.deal(&HeartsRules::default(), 3, &mut entropy),
            Err(Error::WrongSeatCount)
        );
    }

    #[test]
    fn pass_moves_three_cards_left_once_everyone_passes() {
        let (mut state, mut cards) = dealt(2);
        let mut picks = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            let hand = cards.cards_in(Zone::Hand(seat));
            let pick = [hand[0], hand[1], hand[2]];
            picks[seat_index(seat)] = pick.to_vec();
            let next = Hearts
                .apply(&state, &cards, seat, &Action::Pass(pick))
                .expect("pass in turn order");
            state = next.state;
            cards = next.cards;
        }
        assert_eq!(state.phase, Phase::Playing);
        // Left: seat 1's picks went to seat 2, seat 2's to seat 3, and so on.
        for (from, to) in [(1, 2), (2, 3), (3, 4), (4, 1)] {
            let from = Seat(from);
            let to = Seat(to);
            for card in &picks[seat_index(from)] {
                assert_eq!(cards.zone_of(*card), Some(Zone::Hand(to)));
            }
        }
        // Everyone still holds thirteen cards.
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            assert_eq!(cards.cards_in(Zone::Hand(seat)).len(), 13);
        }
        // The leader is whoever holds the 2♣ after the pass.
        assert_eq!(state.leader, holder_of(&cards, TWO_OF_CLUBS).unwrap());
        assert_eq!(state.turn, state.leader);
    }

    #[test]
    fn pass_refusals_leave_state_unchanged() {
        let (state, cards) = dealt(3);
        let hand = cards.cards_in(Zone::Hand(Seat(1)));
        // Wrong seat: seat 2 cannot pass before seat 1.
        assert_eq!(
            Hearts.apply(
                &state,
                &cards,
                Seat(2),
                &Action::Pass([hand[0], hand[1], hand[2]])
            ),
            Err(Error::NotYourTurn(Seat(2)))
        );
        // A card from another hand.
        let other = cards.cards_in(Zone::Hand(Seat(2)))[0];
        assert_eq!(
            Hearts.apply(
                &state,
                &cards,
                Seat(1),
                &Action::Pass([hand[0], hand[1], other])
            ),
            Err(Error::CardNotInHand(other, Seat(1)))
        );
        // A repeated card.
        assert_eq!(
            Hearts.apply(
                &state,
                &cards,
                Seat(1),
                &Action::Pass([hand[0], hand[0], hand[1]])
            ),
            Err(Error::DuplicatePassCard(hand[0]))
        );
        // A play during the pass.
        assert_eq!(
            Hearts.apply(&state, &cards, Seat(1), &Action::Play(hand[0])),
            Err(Error::NotPlaying)
        );
    }

    #[test]
    fn automatic_action_is_a_legal_action_while_passing_and_playing() {
        let (mut state, mut cards) = dealt(4);
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            let fallback = Hearts
                .automatic_action(&state, &cards, seat)
                .expect("pass fallback");
            assert!(
                Hearts
                    .legal_actions(&state, &cards, seat)
                    .contains(&fallback),
                "pass fallback must be a legal action"
            );
            let next = Hearts
                .apply(&state, &cards, seat, &fallback)
                .expect("fallback applies");
            state = next.state;
            cards = next.cards;
        }
        assert_eq!(state.phase, Phase::Playing);
        // The leader's fallback is the lowest legal card: the 2♣.
        let leader = state.leader;
        let fallback = Hearts
            .automatic_action(&state, &cards, leader)
            .expect("play fallback");
        assert_eq!(fallback, Action::Play(TWO_OF_CLUBS));
        assert!(
            Hearts
                .legal_actions(&state, &cards, leader)
                .contains(&fallback)
        );
        // No fallback off-turn.
        let other = State::next_seat(leader);
        assert_eq!(Hearts.automatic_action(&state, &cards, other), None);
    }
}
