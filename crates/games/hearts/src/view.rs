//! Per-viewer projections: the Hearts half of the visibility rule (#55).
//!
//! The one authorization and visibility function (#55) will call this
//! from `rules-core`'s `project(state, viewer)` once it lands; until
//! then this is the per-game projection the module supplies. It shows a
//! viewer exactly what the rules authorize:
//! - their own hand, with per-card legality and explanations;
//! - the public trick, the turn, the scores, and the pass state;
//! - how many cards each seat holds and how many points each seat has
//!   taken — counts, never faces.
//!
//! Other seats' hands and the faces of won tricks stay hidden (the
//! default [`GameModule::card_visible`] already enforces this: hands
//! are owner-only, the trick is public, the discard pile is hidden).
//!
//! The same rule applies to the event log: `Event::Passed` and
//! `Event::CardsPassed` carry the passed cards for audit, so the
//! projection (#55's `project`) must show each viewer only the cards
//! they passed or received — never another seat's pass.

use dekki_rules_core::{Card, HandCards, Seat, Viewer, Zone};

use crate::engine::taken_points_for;
use crate::legality::card_legality;
use crate::rules::PassDirection;
use crate::scoring::winners;
use crate::state::{IllegalReason, Phase, State};

/// One card's legality in the viewer's hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardLegality {
    /// The card.
    pub card: Card,
    /// Whether the viewer may play it now.
    pub legal: bool,
    /// Why not, when illegal. Machine-readable; see
    /// [`explain`](crate::state::explain).
    pub reason: Option<IllegalReason>,
    /// The human-readable explanation, e.g. "Must follow ♦".
    pub explanation: String,
}

/// The Hearts view for one viewer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeartsView {
    /// The hand phase.
    pub phase: Phase,
    /// The pass direction for this hand.
    pub direction: PassDirection,
    /// The hand number within the match (1-based).
    pub hand_number: u32,
    /// The cumulative match scores, per seat — including this hand's
    /// scores once the hand completes.
    pub match_scores: [i32; 4],
    /// The target score in force for this match.
    pub target_score: u32,
    /// The seat leading the current trick.
    pub leader: Seat,
    /// The seat to act now.
    pub turn: Seat,
    /// The current trick, in play order: `(seat, card)`. Public.
    pub trick: Vec<(Seat, Card)>,
    /// The current trick number, 1 through 13.
    pub trick_number: u8,
    /// Whether a heart has been played.
    pub hearts_broken: bool,
    /// The viewer's own hand. Empty for the rail and for other seats.
    /// Sorted lowest first.
    pub hand: Vec<Card>,
    /// Per-card legality for the viewer's hand.
    pub card_legality: Vec<CardLegality>,
    /// How many cards each seat holds. Public counts, never faces.
    pub hand_sizes: [usize; 4],
    /// Points each seat has taken so far this hand. Public.
    pub taken_points: [i32; 4],
    /// How many cards each seat has taken so far this hand. Public.
    pub taken_counts: [usize; 4],
    /// Whether each seat has submitted its pass.
    pub passed: [bool; 4],
    /// The hand scores once the hand completes, per seat.
    pub hand_scores: Option<[i32; 4]>,
    /// Whether the match ends on the completed hand's scores.
    pub match_over: bool,
    /// The winners once the match is over: every seat tied for the
    /// lowest cumulative score.
    pub winners: Vec<Seat>,
}

/// Project `state` and `cards` for `viewer`.
#[must_use]
pub fn view(state: &State, cards: &HandCards, viewer: Viewer) -> HeartsView {
    let viewer_seat = match viewer {
        Viewer::Seat(seat) => Some(seat),
        Viewer::Rail => None,
    };
    let mut hand = viewer_seat
        .map(|seat| cards.cards_in(Zone::Hand(seat)))
        .unwrap_or_default();
    hand.sort_by_key(|card| (card.rank(), card.suit()));
    let card_legality = viewer_seat
        .map(|seat| {
            card_legality(state, &hand, seat)
                .into_iter()
                .map(|(card, reason)| CardLegality {
                    card,
                    legal: reason.is_none(),
                    explanation: reason.map_or_else(String::new, crate::state::explain),
                    reason,
                })
                .collect()
        })
        .unwrap_or_default();
    let hand_sizes = [
        cards.cards_in(Zone::Hand(Seat(1))).len(),
        cards.cards_in(Zone::Hand(Seat(2))).len(),
        cards.cards_in(Zone::Hand(Seat(3))).len(),
        cards.cards_in(Zone::Hand(Seat(4))).len(),
    ];
    let taken_points = [
        taken_points_for(state, Seat(1)),
        taken_points_for(state, Seat(2)),
        taken_points_for(state, Seat(3)),
        taken_points_for(state, Seat(4)),
    ];
    let taken_counts = [
        state.taken[0].len(),
        state.taken[1].len(),
        state.taken[2].len(),
        state.taken[3].len(),
    ];
    let match_scores = state.hand_scores.map_or(state.match_scores, |hand_scores| {
        crate::scoring::fold_hand(state.match_scores, hand_scores)
    });
    let match_over = state
        .hand_scores
        .is_some_and(|_| crate::scoring::match_over(match_scores, state.target_score));
    let winners = if match_over {
        winners(match_scores)
    } else {
        Vec::new()
    };
    HeartsView {
        phase: state.phase,
        direction: state.direction,
        hand_number: state.hand_number,
        match_scores,
        target_score: state.target_score,
        leader: state.leader,
        turn: state.turn,
        trick: state.trick.clone(),
        trick_number: state.trick_number,
        hearts_broken: state.hearts_broken,
        hand,
        card_legality,
        hand_sizes,
        taken_points,
        taken_counts,
        passed: state.passed,
        hand_scores: state.hand_scores,
        match_over,
        winners,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::dealt;
    use dekki_rules_core::Viewer;

    #[test]
    fn view_shows_only_the_viewers_hand() {
        let (state, cards) = dealt(5);
        let own = view(&state, &cards, Viewer::Seat(Seat(1)));
        assert_eq!(own.hand.len(), 13);
        let mut expected = cards.cards_in(Zone::Hand(Seat(1)));
        expected.sort_by_key(|card| (card.rank(), card.suit()));
        assert_eq!(own.hand, expected);
        assert_eq!(own.hand_sizes, [13, 13, 13, 13]);
        assert_eq!(own.taken_points, [0, 0, 0, 0]);
        assert_eq!(own.card_legality.len(), 13);
        // The pass phase: every card is illegal with the wrong-phase reason.
        assert!(
            own.card_legality
                .iter()
                .all(|entry| !entry.legal && entry.reason == Some(IllegalReason::WrongPhase))
        );
        let rail = view(&state, &cards, Viewer::Rail);
        assert!(rail.hand.is_empty());
        assert!(rail.card_legality.is_empty());
        assert_eq!(rail.hand_sizes, [13, 13, 13, 13]);
        // Another seat sees counts, not faces.
        let other = view(&state, &cards, Viewer::Seat(Seat(2)));
        assert_eq!(other.hand.len(), 13);
        assert_ne!(other.hand, own.hand);
    }

    #[test]
    fn view_marks_the_two_of_clubs_legal_for_the_leader() {
        use crate::Hearts;
        use crate::state::Action;
        use dekki_rules_core::{GameModule, Seat};

        let (mut state, mut cards) = dealt(6);
        // Pass three cards each, in seat order.
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            let hand = cards.cards_in(Zone::Hand(seat));
            let next = Hearts
                .apply(
                    &state,
                    &cards,
                    seat,
                    &Action::Pass([hand[0], hand[1], hand[2]]),
                )
                .expect("pass");
            state = next.state;
            cards = next.cards;
        }
        let leader = state.leader;
        let leader_view = view(&state, &cards, Viewer::Seat(leader));
        let two = leader_view
            .card_legality
            .iter()
            .find(|entry| entry.card == crate::rules::TWO_OF_CLUBS)
            .expect("leader holds the 2♣");
        assert!(two.legal);
        assert_eq!(two.reason, None);
        // Every other card is illegal with the must-lead reason.
        assert!(
            leader_view
                .card_legality
                .iter()
                .filter(|entry| entry.card != crate::rules::TWO_OF_CLUBS)
                .all(
                    |entry| entry.reason == Some(IllegalReason::MustLeadTwoOfClubs)
                        && entry.explanation == "Must lead 2♣"
                )
        );
    }
}
