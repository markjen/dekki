//! Big Two engine: a pure [`GameModule`] port of `spec/BigTwo.tla`.
//!
//! One hand, four seats, 13 cards each. The state mirrors the model's
//! variables (`hands` live in [`HandCards`]; the rest is [`BigTwoState`]),
//! and each action mirrors one model action:
//!
//! | TLA+ action | Handler | Atomic boundary |
//! | --- | --- | --- |
//! | `Play` | [`BigTwo::apply`] with [`Action::Play`] | One transaction checking `phase = "play"`, `turn = seat`, `seat ∉ passed`, `cards ⊆ hand`, the opening-card rule, and combination legality / beating; moves the cards, appends to `finish_order` when the seat empties its hand, and either finishes the hand, resets the lead, or advances `turn`. |
//! | `Pass` | [`BigTwo::apply`] with [`Action::Pass`] | One transaction checking `phase = "play"`, `turn = seat`, `current_play ≠ {}`, `seat ∉ passed`; records the pass, and either resets the lead or advances `turn`. |
//!
//! The table (`dekki-table`, #64) drives the module: it pins the module and
//! rules version per hand, passes in entropy and the authenticated seat, and
//! commits each transition atomically. The module does no I/O and reads no
//! clock.
//!
//! # What this module does not decide
//!
//! Who leads hands 2 and later is settled by owner decision #158
//! (confirmed 2026-11-29: the previous hand's 1st-place finisher leads,
//! opening with any legal combination). The run layer
//! ([`BigTwoRun`](crate::BigTwoRun)) picks the rule per hand in
//! [`BigTwoConfig`]; this module implements both mechanisms
//! ([`OpeningRule::ThreeOfDiamonds`] and
//! [`OpeningRule::PreviousWinnerLeads`]). Likewise the hand result is
//! the finishing order plus cards left, and the run score counts hand
//! wins (the Finish mockup: "Jo 1 win"); no per-card points rule is
//! pinned anywhere, so none is implemented.
//!
//! Visibility is pinned by a [`GameModule::card_visible`] override: a seat
//! sees its own hand and everyone sees the current combination — nothing
//! else, so a restored layout that parked a card in another game's zone
//! or a non-seat's hand cannot reveal it. Projections and replays are
//! #55, still open.

use dekki_rules_core::{
    Card, CardError, Dealt, Entropy, GameModule, HandCards, Rank, Seat, Suit, Transition, Viewer,
    Zone,
};

use crate::combo::{Combination, CombinationKind, classify, classify_kind};
use crate::grouping::{PatternGroup, group_patterns};
use crate::order::{card_key, sort_cards};

/// The number of seats in a Big Two hand. Seats are `Seat(1)` through
/// `Seat(4)` — 1-based like Hearts, Euchre, Hold'em, the table flow and
/// `Seats == 1..4` in `spec/BigTwo.tla`; per-seat arrays are indexed by
/// `seat.0 - 1` (see [`seat_index`]).
pub const SEATS: u8 = 4;

/// The index of `seat` in a per-seat array (`Seat(1)` is index 0).
/// Callers pass a seat in `Seat(1)..=Seat(4)`; check [`is_seat`] first
/// for a seat from a restored state.
pub(crate) const fn seat_index(seat: Seat) -> usize {
    (seat.0 - 1) as usize
}

/// Whether `seat` is one of the four Big Two seats, `Seat(1)..=Seat(4)`.
pub(crate) const fn is_seat(seat: Seat) -> bool {
    seat.0 >= 1 && seat.0 <= SEATS
}

/// Cards dealt to each seat.
pub const HAND_SIZE: usize = 13;

/// The opening card: 3♦ opens hand 1, and the opening play must contain it.
#[must_use]
pub const fn opening_card() -> Card {
    Card::new(Rank::Three, Suit::Diamonds)
}

/// Who leads a hand, and whether the opening play must contain 3♦.
///
/// Hand 1 always uses [`OpeningRule::ThreeOfDiamonds`]. Hands 2 and
/// later use [`OpeningRule::PreviousWinnerLeads`] with the previous
/// hand's winner; [`BigTwoRun`](crate::BigTwoRun) picks the rule for
/// each hand (owner decision #158, confirmed 2026-11-29).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OpeningRule {
    /// The holder of 3♦ leads, and the opening play must contain 3♦.
    #[default]
    ThreeOfDiamonds,
    /// The given seat leads and may open with any legal combination.
    /// This is the confirmed rule for hands 2 and later in
    /// `docs/rules/big-two.md` (owner decision #158).
    PreviousWinnerLeads(Seat),
}

/// Variant options for one Big Two hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BigTwoConfig {
    /// Who leads this hand and whether 3♦ is required in the opening play.
    pub opening: OpeningRule,
    /// When true, 3♦ opens every hand instead of the previous hand's
    /// 1st-place finisher leading hands 2 and later. Official default: false.
    #[serde(default)]
    pub three_diamonds_every_hand: bool,
    /// When true, the hand stops as soon as the first player goes out and
    /// the remaining three players are ranked by cards left (fewest first,
    /// ties broken by seat order). Official default: false.
    #[serde(default)]
    pub stop_on_first_out: bool,
}

/// Whether a hand is in play or has a full finishing order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// Cards are being played.
    Playing,
    /// The finishing order is complete.
    Done,
}

/// Per-hand Big Two state. Card locations live in [`HandCards`]; this is
/// the rest of the `BigTwo.tla` variables.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BigTwoState {
    opening: OpeningRule,
    #[serde(default)]
    stop_on_first_out: bool,
    turn: Seat,
    current_play: Vec<Card>,
    current_owner: Option<Seat>,
    passed: [bool; SEATS as usize],
    finish_order: Vec<Seat>,
    phase: Phase,
    opening_done: bool,
}

impl BigTwoState {
    /// The seat to act.
    #[must_use]
    pub const fn turn(&self) -> Seat {
        self.turn
    }

    /// Whether this hand ends as soon as the first player empties their hand.
    #[must_use]
    pub const fn stop_on_first_out(&self) -> bool {
        self.stop_on_first_out
    }

    /// Who led this hand, and whether its opening play had to contain 3♦.
    #[must_use]
    pub const fn opening(&self) -> OpeningRule {
        self.opening
    }

    /// The combination on the table, sorted ascending; empty on a fresh lead.
    #[must_use]
    pub fn current_play(&self) -> &[Card] {
        &self.current_play
    }

    /// The seat that played [`BigTwoState::current_play`], if any.
    #[must_use]
    pub const fn current_owner(&self) -> Option<Seat> {
        self.current_owner
    }

    /// Whether `seat` has passed on the current combination.
    #[must_use]
    pub const fn has_passed(&self, seat: Seat) -> bool {
        is_seat(seat) && self.passed[seat_index(seat)]
    }

    /// The seats that have finished, in finish order.
    #[must_use]
    pub fn finish_order(&self) -> &[Seat] {
        &self.finish_order
    }

    /// Whether the hand is in play or has a full finishing order.
    #[must_use]
    pub const fn phase(&self) -> Phase {
        self.phase
    }

    /// Whether the hand has a full finishing order.
    #[must_use]
    pub const fn is_complete(&self) -> bool {
        matches!(self.phase, Phase::Done)
    }

    /// Whether the opening play of this hand has been made. Unlike
    /// [`BigTwoState::opening_card_required`], this names the stored
    /// fact under every opening rule: under
    /// [`OpeningRule::PreviousWinnerLeads`] no play must contain 3♦,
    /// so `opening_card_required` is false both before and after the
    /// opening play and cannot tell the two apart.
    #[must_use]
    pub const fn opening_done(&self) -> bool {
        self.opening_done
    }

    /// Whether the next play must still contain 3♦: hand 1 before its
    /// opening play.
    #[must_use]
    pub const fn opening_card_required(&self) -> bool {
        !self.opening_done && matches!(self.opening, OpeningRule::ThreeOfDiamonds)
    }

    /// The view data for `viewer`: the table, the finish order, cards left,
    /// and the rank-pattern groups in the viewer's own hand. The wire form
    /// is `BigTwoView` in `api/dekki/card/v1/big_two.proto`; projections
    /// (#55) own turning this into a per-viewer message. A viewer that is
    /// not one of the four seats has no hand to group — cards a restored
    /// layout parked in a non-seat's hand zone stay hidden, exactly as
    /// [`BigTwoState::has_passed`] refuses non-seats — while the public
    /// table fields still project verbatim.
    #[must_use]
    pub fn view(&self, cards: &HandCards, viewer: Seat) -> BigTwoViewData {
        BigTwoViewData {
            current_play: self.current_play.clone(),
            current_owner: self.current_owner,
            passed: all_seats()
                .iter()
                .copied()
                .filter(|seat| self.has_passed(*seat))
                .collect(),
            turn: self.turn,
            finish_order: self.finish_order.clone(),
            cards_left: cards_left(cards),
            hand_complete: self.is_complete(),
            pattern_groups: if is_seat(viewer) {
                group_patterns(&cards_in(cards, viewer))
            } else {
                Vec::new()
            },
            opening_card_required: self.opening_card_required(),
        }
    }
}

/// The data behind `BigTwoView` in `api/dekki/card/v1/big_two.proto`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BigTwoViewData {
    /// The combination on the table; empty on a fresh lead.
    pub current_play: Vec<Card>,
    /// The seat that played `current_play`, if any.
    pub current_owner: Option<Seat>,
    /// The seats that passed on the current combination.
    pub passed: Vec<Seat>,
    /// The seat to act.
    pub turn: Seat,
    /// The seats that have finished, in finish order.
    pub finish_order: Vec<Seat>,
    /// Cards left per seat, in seat order.
    pub cards_left: [u8; SEATS as usize],
    /// Whether the hand has a full finishing order.
    pub hand_complete: bool,
    /// Rank-pattern groups in the viewer's hand.
    pub pattern_groups: Vec<PatternGroup>,
    /// Whether the next play must still contain 3♦.
    pub opening_card_required: bool,
}

/// A player command: play a combination, or pass on the current one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Play these cards as one combination.
    Play(Vec<Card>),
    /// Pass on the current combination. Illegal on a fresh lead.
    Pass,
}

/// A typed Big Two event, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A hand was dealt; the named seat leads.
    Dealt {
        /// The seat that leads the hand.
        leader: Seat,
    },
    /// A seat played a combination.
    Played {
        /// The seat that played.
        seat: Seat,
        /// The cards played, sorted ascending.
        cards: Vec<Card>,
        /// The kind of the combination.
        kind: CombinationKind,
    },
    /// A seat passed on the current combination.
    Passed {
        /// The seat that passed.
        seat: Seat,
    },
    /// Every other active seat passed: the table cleared and the named seat
    /// leads the new round.
    LeadReset {
        /// The seat that leads the new round.
        leader: Seat,
    },
    /// A seat emptied its hand.
    Finished {
        /// The seat that finished.
        seat: Seat,
        /// 1-based finishing position.
        position: u8,
    },
    /// The hand ended with a full finishing order.
    HandComplete {
        /// All four seats, in finish order.
        finish_order: Vec<Seat>,
        /// Cards left per seat, in seat order.
        cards_left: [u8; SEATS as usize],
    },
}

/// Why a Big Two action was refused. A refusal changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BigTwoError {
    /// Big Two needs exactly 4 seats, and a previous-winner opening
    /// leader among them. The payload is the offending seat count, or
    /// the non-seat leader a hand-built config named.
    #[error("Big Two needs exactly 4 seats with the opening leader among them, got {0}")]
    SeatCount(u8),
    /// The hand already has a full finishing order.
    #[error("the hand is complete")]
    HandComplete,
    /// The hand has no full finishing order yet.
    #[error("the hand is not complete")]
    HandIncomplete,
    /// It is not this seat's turn.
    #[error("it is not seat {0}'s turn")]
    NotYourTurn(u8),
    /// The seat already passed on the current combination.
    #[error("seat {0} already passed on this combination")]
    AlreadyPassed(u8),
    /// The play is not a legal combination (or is empty, a duplicate, or a
    /// 4-card play), or the combination on the table is not one a legal
    /// play could have left there (a restored state whose current play is
    /// illegal or ownerless, or whose owner/passed/turn/finish order break
    /// the lead, turn-order, finishing-order, opening, or card-location
    /// invariants).
    #[error("the cards are not a legal Big Two combination")]
    IllegalCombination,
    /// A card in the play is not in the seat's hand.
    #[error("{0} is not in the seat's hand")]
    CardNotInHand(Card),
    /// The opening play of hand 1 must contain 3♦.
    #[error("the opening play must contain 3♦")]
    MissingOpeningCard,
    /// The play has a different card count from the current combination.
    #[error("the play must have the same card count as the current combination")]
    WrongCardCount,
    /// The play does not beat the current combination.
    #[error("the play does not beat the current combination")]
    DoesNotBeatCurrent,
    /// Passing is not allowed on a fresh lead.
    #[error("cannot pass on a fresh lead")]
    CannotPassOnLead,
    /// A card operation failed.
    #[error(transparent)]
    Card(#[from] CardError),
}

/// The result of a completed hand: the finishing order and cards left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandResult {
    /// All four seats, in finish order.
    pub finish_order: Vec<Seat>,
    /// Cards left per seat, in seat order.
    pub cards_left: [u8; SEATS as usize],
}

impl HandResult {
    /// The hand's winner: the first seat in the finishing order. A
    /// hand-built or restored result no legal hand could produce — its
    /// finish order is not a permutation of the four seats, or its
    /// cards left match neither ending (see
    /// [`result_cards_left_is_legal`]) — has no winner, so it counts
    /// for nobody in the standings and names no leader for the next
    /// hand.
    #[must_use]
    pub fn winner(&self) -> Option<Seat> {
        if self.is_genuine() {
            self.finish_order.first().copied()
        } else {
            None
        }
    }

    /// The 1-based finishing position of `seat`: 1 for the winner
    /// (see [`HandResult::winner`]), through 4 for the last seat.
    /// The fields are public, so a hand-built or restored result can
    /// name a finish order no legal hand could produce; like
    /// [`HandResult::winner`], such a result reports no position for
    /// any seat instead of letting the Finish screen label seats
    /// from an unchecked order. A `seat` that is not one of the four
    /// seats likewise has no position.
    #[must_use]
    pub fn position(&self, seat: Seat) -> Option<u8> {
        if !self.is_genuine() {
            return None;
        }
        self.finish_order
            .iter()
            .position(|finisher| *finisher == seat)
            .and_then(|index| u8::try_from(index + 1).ok())
    }

    /// How many cards `seat` still held when the hand ended: 0 for
    /// the winner (see [`HandResult::winner`]). The fields are
    /// public, so indexing `cards_left` by `seat.0 - 1` unchecked
    /// panics for a seat that does not exist and labels seats from
    /// a hand-built or restored result no legal hand could
    /// produce; like [`HandResult::position`], such a result
    /// reports no count for any seat, and a `seat` that is not one
    /// of the four seats likewise has no count.
    #[must_use]
    pub fn cards_left_for(&self, seat: Seat) -> Option<u8> {
        if !self.is_genuine() || !is_seat(seat) {
            return None;
        }
        Some(self.cards_left[seat_index(seat)])
    }

    /// The seat that finished in 1-based `position`: position 1 is
    /// the winner (see [`HandResult::winner`]), position 4 the last
    /// seat. The inverse of [`HandResult::position`]. The fields are
    /// public, so indexing `finish_order` by `position - 1`
    /// unchecked panics for position 0 or a short order and labels
    /// places from a hand-built or restored result no legal hand
    /// could produce; like [`HandResult::position`], such a result
    /// reports no finisher for any position, and a `position`
    /// outside 1..=4 likewise has no finisher.
    #[must_use]
    pub fn finisher_at(&self, position: u8) -> Option<Seat> {
        if !self.is_genuine() || position == 0 || position > SEATS {
            return None;
        }
        self.finish_order.get(usize::from(position - 1)).copied()
    }

    /// Whether this result is one a legal hand could produce under
    /// either ending: its finish order is a permutation of the four
    /// seats and its cards left match an ending (see
    /// [`result_cards_left_is_legal`]).
    fn is_genuine(&self) -> bool {
        is_finish_order(&self.finish_order)
            && result_cards_left_is_legal(&self.finish_order, &self.cards_left)
    }
}

/// Whether `finish_order` is a permutation of the four seats, as the
/// rules and `spec/BigTwo.tla` require of a completed hand.
fn is_finish_order(finish_order: &[Seat]) -> bool {
    let mut seen = [false; SEATS as usize];
    finish_order.len() == SEATS as usize
        && finish_order
            .iter()
            .all(|seat| is_seat(*seat) && !std::mem::replace(&mut seen[seat_index(*seat)], true))
}

/// Whether `cards_left` could accompany `finish_order` (a permutation
/// of the four seats) at the end of a legal hand, per the
/// `phase = "done"` branch of `FinishingOrderValid` in
/// `spec/BigTwo.tla`. The result does not record which ending produced
/// it, so either must fit: the standard ending (first three finishers
/// empty-handed, last seat still holding cards) or stop-on-first-out
/// (winner empty-handed, the other three still holding cards ranked by
/// fewest left, ties by lower seat). No seat holds more than the 13
/// cards it was dealt.
fn result_cards_left_is_legal(finish_order: &[Seat], cards_left: &[u8; SEATS as usize]) -> bool {
    if cards_left
        .iter()
        .any(|count| usize::from(*count) > HAND_SIZE)
    {
        return false;
    }
    let left = |seat: Seat| cards_left[seat_index(seat)];
    let standard =
        finish_order[..3].iter().all(|seat| left(*seat) == 0) && left(finish_order[3]) > 0;
    let stop_on_first_out = left(finish_order[0]) == 0
        && finish_order[1..].iter().all(|seat| left(*seat) > 0)
        && finish_order[1..]
            .windows(2)
            .all(|pair| (left(pair[0]), pair[0].0) < (left(pair[1]), pair[1].0));
    standard || stop_on_first_out
}

/// Whether every card is where a Big Two hand can put it, per `Init`
/// (the whole deck dealt) and `CardConservation` in `spec/BigTwo.tla`
/// (every card is in a hand or among the played cards): each of the 52
/// cards is in one of the four seats' hands, the Trick, or the Discard
/// — never undealt in the Stock, missing from the deck, parked in
/// another game's zone (Burn/Board/Kitty/Public), or in a non-seat's
/// hand. Once the opening play is done under the 3♦ rule, 3♦ itself
/// is among the played cards (Trick or Discard), because the opening
/// combination contained it.
fn card_locations_are_legal(state: &BigTwoState, cards: &HandCards) -> bool {
    let every_card_placed = Card::standard_deck().iter().all(|card| {
        matches!(
            cards.zone_of(*card),
            Some(Zone::Hand(seat)) if is_seat(seat)
        ) || matches!(cards.zone_of(*card), Some(Zone::Trick | Zone::Discard))
    });
    let opening_card_played = !state.opening_done
        || !matches!(state.opening, OpeningRule::ThreeOfDiamonds)
        || matches!(
            cards.zone_of(opening_card()),
            Some(Zone::Trick | Zone::Discard)
        );
    every_card_placed && opening_card_played
}

/// Whether the opening rule names a leader a legal deal could have
/// had: under [`OpeningRule::PreviousWinnerLeads`] the previous
/// winner is one of the four seats (`Seats == 1..4` in
/// `spec/BigTwo.tla`) for the whole hand, not only before the opening
/// play, so a restored state naming a non-seat leader is refused
/// mid-hand and at completion instead of being played on or scored.
fn opening_rule_is_legal(state: &BigTwoState) -> bool {
    match state.opening {
        OpeningRule::ThreeOfDiamonds => true,
        OpeningRule::PreviousWinnerLeads(winner) => is_seat(winner),
    }
}

/// Whether the opening leader has actually played once the opening
/// is done: the opening combination came out of the leader's hand
/// (`Play` in `spec/BigTwo.tla` moves its cards to the table and
/// sets `opening_done`), so under
/// [`OpeningRule::PreviousWinnerLeads`] the previous winner holds
/// fewer than the 13 cards `Init` dealt them for the rest of the
/// hand. A restored state where they still hold all 13 was opened
/// by somebody else. Under the 3♦ rule the same fact is already
/// pinned by 3♦ being among the played cards (see
/// [`card_locations_are_legal`]).
fn opening_leader_has_played(state: &BigTwoState, left: &[u8; SEATS as usize]) -> bool {
    match state.opening {
        OpeningRule::ThreeOfDiamonds => true,
        OpeningRule::PreviousWinnerLeads(winner) => {
            !state.opening_done
                || (is_seat(winner) && usize::from(left[seat_index(winner)]) < HAND_SIZE)
        }
    }
}

/// Whether a completed state could have been produced by legal play
/// against `cards`, per the `phase = "done"` branch of
/// `FinishingOrderValid` and the hand-ending branch of `Play` in
/// `spec/BigTwo.tla`: the finish order is a permutation of the four
/// seats, the table is cleared (no current play, owner, passed seat, or
/// card left in the Trick), every card is in a hand or the discard
/// (see [`card_locations_are_legal`]), the opening rule names a real
/// leader (see [`opening_rule_is_legal`]), the opening play happened,
/// and the cards left match how the hand ended — under
/// stop-on-first-out the winner emptied their hand and the other
/// three still hold cards ranked by
/// fewest left (ties by lower seat); otherwise the first three
/// finishers emptied their hands and the last seat still holds cards.
/// The turn still names the seat whose play ended the hand: the winner
/// under stop-on-first-out, the third finisher otherwise.
fn completed_state_is_consistent(state: &BigTwoState, cards: &HandCards) -> bool {
    if !state.opening_done
        || !opening_rule_is_legal(state)
        || !card_locations_are_legal(state, cards)
        || !state.current_play.is_empty()
        || state.current_owner.is_some()
        || state.passed.iter().any(|passed| *passed)
        || !cards.cards_in(Zone::Trick).is_empty()
        || !is_finish_order(&state.finish_order)
    {
        return false;
    }
    let left = cards_left(cards);
    if left.iter().any(|count| usize::from(*count) > HAND_SIZE)
        || !opening_leader_has_played(state, &left)
    {
        return false;
    }
    let order = &state.finish_order;
    if state.stop_on_first_out {
        state.turn == order[0]
            && left[seat_index(order[0])] == 0
            && order[1..].iter().all(|seat| left[seat_index(*seat)] > 0)
            && order[1..].windows(2).all(|pair| {
                (left[seat_index(pair[0])], pair[0].0) < (left[seat_index(pair[1])], pair[1].0)
            })
    } else {
        state.turn == order[2]
            && order[..3].iter().all(|seat| left[seat_index(*seat)] == 0)
            && left[seat_index(order[3])] > 0
    }
}

/// The result of a completed hand, or `None` while it is still in play.
/// A restored state claiming completion that no legal hand could have
/// produced (see [`completed_state_is_consistent`]) also yields
/// `None`, rather than naming a bogus winner who would lead the next
/// hand.
#[must_use]
pub fn hand_result(state: &BigTwoState, cards: &HandCards) -> Option<HandResult> {
    if !state.is_complete() || !completed_state_is_consistent(state, cards) {
        return None;
    }
    Some(HandResult {
        finish_order: state.finish_order.clone(),
        cards_left: cards_left(cards),
    })
}

/// Run standings: hand wins per seat, in seat order. The Finish mockup
/// counts wins ("Jo 1 win"); no per-card points rule is pinned. A result
/// with no winner (see [`HandResult::winner`]) counts for nobody.
#[must_use]
pub fn tally_wins(results: &[HandResult]) -> [u32; SEATS as usize] {
    let mut wins = [0u32; SEATS as usize];
    for result in results {
        if let Some(winner) = result.winner()
            && is_seat(winner)
        {
            wins[seat_index(winner)] = wins[seat_index(winner)].saturating_add(1);
        }
    }
    wins
}

/// The Big Two game module.
#[derive(Clone, Copy, Debug, Default)]
pub struct BigTwo;

impl BigTwo {
    /// All legal combinations in `hand`, sorted by (card count, highest
    /// card key). Only combinations containing 3♦ are returned when
    /// `opening_card_required` is set.
    fn combinations(hand: &[Card], opening_card_required: bool) -> Vec<Combination> {
        let mut sorted: Vec<Card> = hand.to_vec();
        sort_cards(&mut sorted);
        let mut out: Vec<Combination> = Vec::new();
        // Singles, pairs and triples from same-rank runs.
        let mut index = 0;
        while index < sorted.len() {
            let mut end = index + 1;
            while end < sorted.len() && sorted[end].rank() == sorted[index].rank() {
                end += 1;
            }
            let run = &sorted[index..end];
            for card in run {
                out.push(Combination {
                    kind: CombinationKind::Single,
                    cards: vec![*card],
                });
            }
            for first in 0..run.len() {
                for second in first + 1..run.len() {
                    out.push(Combination {
                        kind: CombinationKind::Pair,
                        cards: vec![run[first], run[second]],
                    });
                }
            }
            for first in 0..run.len() {
                for second in first + 1..run.len() {
                    for third in second + 1..run.len() {
                        out.push(Combination {
                            kind: CombinationKind::Triple,
                            cards: vec![run[first], run[second], run[third]],
                        });
                    }
                }
            }
            index = end;
        }
        // Five-card combinations: every 5-card subset that classifies.
        let n = sorted.len();
        if n >= 5 {
            let mut idx = [0usize, 1, 2, 3, 4];
            loop {
                let hand5: Vec<Card> = idx.iter().map(|i| sorted[*i]).collect();
                if let Some(kind) = classify_kind(&hand5) {
                    out.push(Combination { kind, cards: hand5 });
                }
                // Advance to the next combination in lexicographic order.
                let mut position = 5;
                let mut advanced = false;
                while position > 0 {
                    position -= 1;
                    if idx[position] < n - 5 + position {
                        idx[position] += 1;
                        for next in position + 1..5 {
                            idx[next] = idx[next - 1] + 1;
                        }
                        advanced = true;
                        break;
                    }
                }
                if !advanced {
                    break;
                }
            }
        }
        finish_combinations(out, opening_card_required)
    }
}

/// Drop combinations that miss the opening card, then sort by (card count,
/// highest card key) for a stable order.
fn finish_combinations(
    mut combinations: Vec<Combination>,
    opening_card_required: bool,
) -> Vec<Combination> {
    if opening_card_required {
        combinations.retain(|combination| combination.cards.contains(&opening_card()));
    }
    combinations.sort_by_key(|combination| {
        (
            combination.cards.len(),
            combination
                .cards
                .iter()
                .map(|card| card_key(*card))
                .max()
                .unwrap_or(0),
        )
    });
    combinations
}

/// The combination on the table: `Some(None)` on a fresh lead,
/// `Some(Some(combination))` for a legal current play with an owner, and
/// `None` for a state no legal play could have produced — a restored
/// state whose current play is not a legal combination or has no owner,
/// or one breaking `LeadResetExact` in `spec/BigTwo.tla`: a fresh lead
/// still naming an owner or a passed seat, or a combination whose owner
/// is the seat to act, has passed on their own play, or is not one of
/// the four seats. Callers refuse (`legal_actions` offers nothing,
/// `apply` errors) instead of panicking or playing on such a state.
fn current_combination(state: &BigTwoState) -> Option<Option<Combination>> {
    if state.current_play.is_empty() {
        if state.current_owner.is_some() || state.passed.iter().any(|passed| *passed) {
            return None;
        }
        return Some(None);
    }
    let owner = state.current_owner?;
    if !is_seat(owner) || owner == state.turn || state.passed[seat_index(owner)] {
        return None;
    }
    classify(&state.current_play).map(Some)
}

/// Whether some subset of `discard` with as many cards as
/// `current` is a legal combination weaker than `current`.
/// With `exclude_opening_card`, subsets holding 3♦ do not
/// count: under the 3♦ rule such a subset would be the
/// opening combination itself, which a beating play leaves
/// as the whole discard, so it cannot be the beaten
/// combination when the discard holds anything beside it.
/// Combinations are at most five cards, so enumerating the
/// discard's combination-sized subsets by index stays bounded
/// however large the discard grows — unlike a bitmask over
/// every discard card.
fn discard_holds_weaker_combination(
    discard: &[Card],
    current: &Combination,
    exclude_opening_card: bool,
) -> bool {
    let size = current.cards.len();
    if size == 0 || discard.len() < size {
        return false;
    }
    let mut indices: Vec<usize> = (0..size).collect();
    loop {
        let beaten: Vec<Card> = indices.iter().map(|index| discard[*index]).collect();
        if !(exclude_opening_card && beaten.contains(&opening_card()))
            && classify(&beaten).is_some_and(|beaten| current.beats(&beaten))
        {
            return true;
        }
        // Advance to the next combination of indices, or finish.
        let mut position = size;
        loop {
            if position == 0 {
                return false;
            }
            position -= 1;
            if indices[position] < discard.len() - size + position {
                indices[position] += 1;
                for next in position + 1..size {
                    indices[next] = indices[next - 1] + 1;
                }
                break;
            }
        }
    }
}

/// Whether an in-progress state could have been produced by legal play
/// against `cards`, per `Init`, `CardConservation`,
/// `FinishingOrderValid` and `LeadResetExact` in `spec/BigTwo.tla`:
/// the Trick zone holds exactly the current play (so no table card is
/// still in a hand or already discarded, and no card is stranded on
/// the table of a fresh lead), every card is in a hand, the Trick, or
/// the discard (see [`card_locations_are_legal`]), no hand holds more
/// than the 13 cards it was dealt, and the opening flag matches the
/// played cards: before the first play the deal is pristine (13 cards
/// in each hand, nothing in the Trick or discard), nobody has passed
/// or finished, and the turn belongs to the opening leader (the 3♦
/// holder, or the previous winner), while once the opening is done at
/// least one card has been played, and the opening rule names a real
/// leader for the whole hand (see [`opening_rule_is_legal`]); a
/// current play containing 3♦ under the 3♦ rule is the opening play
/// itself, so the discard is still empty, and a combination whose
/// discard holds no weaker combination-sized subset is the lead
/// play of its round (a beaten combination of the same size would
/// be in the discard; while the discard holds fewer cards than
/// the combination no such subset can exist), so only seats
/// clockwise between its owner and the seat to act can have passed,
/// and over a non-empty discard smaller than that lead its owner
/// owned the previous round's final combination, so they have
/// already played a discarded card and hold fewer than 13 minus
/// the lead; when the discard is non-empty and the combination's
/// owner holds exactly 13 minus it, that first play beat a
/// combination in the discard — unless it is the lead a finisher
/// handed on, which sits over at least the finisher's 13 discarded
/// cards and belongs only to the next active seat clockwise from
/// the most recent finisher — so some combination-sized subset
/// of the discard is a legal combination weaker than the one
/// on the table; under the previous-winner rule that first
/// play cannot be the winner's at all over a non-empty
/// discard, since the winner's first play is the opening lead
/// itself, and the winner's second play — one card, the
/// opening single, played before it — over a discard of more
/// than that card is a beating play, with the beaten
/// combination and its eligible owner in the discard beside
/// the opening round's cards, unless a finisher handed the
/// winner the lead; and a passed seat beyond the turn proves the
/// combination is a beating play, so the discard holds both
/// the combination it beat and every card its owner played
/// before it — disjoint, since an owner cannot beat their
/// own combination — at least as many cards as the owner has
/// played in total, and some other, unpassed seat played at
/// least as many cards as the combination holds, since that
/// seat owned the beaten combination and its owner has not
/// passed, and no active, unpassed seat sits clockwise
/// between that seat and the owner — such a seat acted on
/// the beaten combination before it was beaten and would
/// have passed or already finished — and if that seat has
/// finished it is the most recent finisher other than the
/// owner, since any later finisher played a combination
/// after it and that later combination, not the earlier
/// finisher's, is the one the owner beat, and under the
/// previous-winner rule that seat is not the winner who
/// played exactly as many cards as the combination holds
/// over a larger discard — their one play of that size
/// would be the opening combination, beaten into a discard
/// holding exactly it, and smaller plays summing to that
/// many are no combination of that size to beat, nor is
/// that seat the winner who played exactly one card more
/// than a multi-card combination holds unless the discard holds
/// exactly that many cards — an opening single everyone
/// passed on, beside the beaten combination the winner
/// then led — or at least twice the combination plus two:
/// an opening single that was beaten leaves at least two
/// singles in the discard, and the winner's combination
/// then beat a lead combination of its own size before
/// being beaten itself (the same
/// bounds apply to a first play that beat a combination in the
/// discard), and any beaten owner who played exactly as many
/// cards as the combination holds — that combination was their
/// only play, so it was the opening combination beaten directly
/// (the discard holds exactly it), a lead handed on by a
/// finisher (at least that finisher's 13 discarded cards beside
/// it), or a beating play (the same-sized combination it beat
/// beside it) — never sits over a discard larger than the
/// combination but smaller than twice it, and over a
/// discard of at least twice it but less than a finisher
/// hand-on that only play beat an earlier combination of
/// the same size, whose owner played at least that many
/// cards, did not pass before the current play, and is
/// unscreened by an active, unpassed seat clockwise
/// between them and the beaten owner, and an earlier owner
/// who likewise played only that earlier combination — the
/// current owner, only it plus the combination on the
/// table — never sits over a discard larger than twice the
/// combination but smaller than three times it: that
/// earlier combination was the opening combination beaten
/// in a direct chain (the discard holds exactly it beside
/// the beaten combination), a lead handed on by a finisher
/// (at least that finisher's 13 discarded cards beside
/// both), or a beating play (the same-sized combination it
/// beat beside both), and over a discard of at least three
/// times the combination that only play beat a
/// still-earlier combination of the same size, whose owner
/// played at least that many cards -- more than that many
/// while the discard sits strictly between three and four
/// times the combination, and, for a previous winner who
/// played only it, exactly three times it in the discard
/// -- did not pass before the current play, unless the
/// earlier owner is the current owner beating back after
/// that owner passed on the beaten combination, and is
/// unscreened by an active, unpassed seat clockwise
/// between them and the earlier owner, and a still-earlier
/// owner who likewise played only that combination -- the
/// current owner, only it plus the combination on the
/// table -- over a discard of at least four times the
/// combination beat a yet-earlier combination of the same
/// size, whose owner played at least that many cards --
/// more than that many while the discard sits strictly
/// between four and five times the combination, and, for a
/// previous winner who played only it, exactly four times
/// it in the discard -- did not pass before the current
/// play, unless the earlier or still-earlier owner is the
/// current owner beating back, and is unscreened by an
/// active, unpassed seat clockwise between them and the
/// still-earlier owner, and while the
/// discard holds fewer than twice the combination a passed
/// seat beyond the turn sits clockwise between that beaten
/// owner and the current owner — no earlier combination of
/// that size fits beside the beaten one, so it was the
/// round's lead and the passed seat acted on it before it
/// was beaten — and under the 3♦
/// rule that beaten combination contains 3♦ only when it is
/// the whole discard, since a
/// combination holding 3♦ is the opening combination itself
/// and beating it leaves nothing else discarded;
/// the finish order is
/// exactly the empty-handed seats (nobody, under
/// stop-on-first-out, whose hand
/// ends at the first empty hand; at least two active seats otherwise),
/// the turn belongs to an active seat that has not passed, only active
/// seats are marked passed, and the combination on the table is itself
/// consistent (see [`current_combination`]). The turn also follows
/// the clockwise order of `Play`/`Pass`: every active seat strictly
/// clockwise between the current owner and the seat to act has passed
/// on the combination, so no seat is skipped without a pass. A
/// restored state breaking these invariants is refused rather than
/// played on into a duplicated or bogus finish order. The current
/// owner may be finished — going out on the current combination is
/// legal — so the owner is not required to be active, but a finished
/// owner went out on that combination and is therefore the most
/// recent finisher. The current combination came out of its owner's
/// dealt hand, so the owner's cards left plus the combination on the
/// table never exceed the 13 cards `Init` dealt them. Likewise a
/// fresh lead after the opening belongs to the seat whose
/// combination everyone else passed on — a seat that has played, so
/// holds fewer than 13 cards — or, when that seat went out on it, to
/// the next active seat clockwise from the most recent finisher; a
/// leader still holding all 13 cards is only the second of those,
/// and under the previous-winner rule a leader who is that winner
/// and still holds 12 played only the opening single, so over a
/// discard of more than that card they too are only the second.
fn playing_state_is_consistent(state: &BigTwoState, cards: &HandCards) -> bool {
    let left = cards_left(cards);
    let active: [bool; SEATS as usize] = std::array::from_fn(|index| left[index] > 0);
    let active_count = active.iter().filter(|active| **active).count();
    let finish_order_is_exact = state.finish_order.len() == SEATS as usize - active_count
        && state
            .finish_order
            .iter()
            .enumerate()
            .all(|(index, seat)| !state.finish_order[..index].contains(seat))
        && all_seats()
            .iter()
            .all(|seat| active[seat_index(*seat)] || state.finish_order.contains(seat));
    let active_count_is_legal = if state.stop_on_first_out {
        active_count == SEATS as usize
    } else {
        active_count >= 2
    };
    let turn_is_active = all_seats()
        .iter()
        .any(|seat| *seat == state.turn && active[seat_index(*seat)]);
    let passed_are_active = all_seats()
        .iter()
        .all(|seat| !state.has_passed(*seat) || active[seat_index(*seat)]);
    // `CardConservation`: the current play is a subset of the played
    // cards and every card is in exactly one place, so in zones the
    // Trick holds exactly the current play. A table card still in a
    // hand could be played a second time; one in the discard is an
    // already-played card resurrected as the combination to beat; and
    // a card stranded in the Trick on a fresh lead would be silently
    // discarded by the next play.
    let mut trick = cards.cards_in(Zone::Trick);
    sort_cards(&mut trick);
    let mut current = state.current_play.clone();
    sort_cards(&mut current);
    let trick_is_current = trick == current;
    // `Init` deals 13 cards to each seat and cards only leave hands.
    // The current combination left its owner's hand in `Play`, so the
    // owner's cards left plus that combination also fit in the deal;
    // otherwise the owner could play more cards over the hand than
    // they were dealt.
    let hand_sizes_are_legal = all_seats()
        .iter()
        .all(|seat| cards_in(cards, *seat).len() <= HAND_SIZE)
        && match state.current_owner {
            None => state.current_play.is_empty(),
            Some(owner) => {
                is_seat(owner)
                    && usize::from(left[seat_index(owner)]) + state.current_play.len() <= HAND_SIZE
            }
        };
    // `Play` sets `opening_done` and moves its cards to the table,
    // and `Pass` needs a combination on the table, so a pending
    // opening is the pristine `Init` state: 13 cards in each hand,
    // nothing played, nobody passed or finished, and the opening
    // leader to act. Once the opening is done, at least the opening
    // combination is among the played cards (the Trick or discard);
    // under the previous-winner rule nothing else distinguishes that
    // state from a deal nobody opened.
    let played_count = cards.cards_in(Zone::Trick).len() + cards.cards_in(Zone::Discard).len();
    let opening_is_consistent = if state.opening_done {
        played_count > 0 && opening_leader_has_played(state, &left)
    } else {
        played_count == 0
            && left.iter().all(|count| usize::from(*count) == HAND_SIZE)
            && state.current_play.is_empty()
            && state.current_owner.is_none()
            && state.passed.iter().all(|passed| !passed)
            && state.finish_order.is_empty()
            && match state.opening {
                OpeningRule::ThreeOfDiamonds => {
                    cards_in(cards, state.turn).contains(&opening_card())
                }
                OpeningRule::PreviousWinnerLeads(winner) => state.turn == winner,
            }
    };
    // Under the 3♦ rule the opening combination contains 3♦, and 3♦
    // can be played only once, so a current play containing it is the
    // opening play itself: no combination has been beaten or passed
    // around yet, and the discard — where `Play` and the lead-reset
    // branch of `Pass` put a combination leaving the table — is
    // still empty. (With the discard empty, card conservation and
    // the hand-size checks above already pin every other hand at 13
    // and the owner's at 13 minus the opening combination.) Under
    // the previous-winner rule 3♦ is an ordinary card and can reach
    // the table at any point.
    let opening_play_is_first = !matches!(state.opening, OpeningRule::ThreeOfDiamonds)
        || !state.current_play.contains(&opening_card())
        || cards.cards_in(Zone::Discard).is_empty();
    // A combination on the table whose discard holds no weaker
    // combination-sized subset is the lead play of its round,
    // whichever opening rule dealt the hand and whoever owns it:
    // a beating play would have moved the combination it beat —
    // the same size, since a round keeps one card count — into
    // the discard, and no card ever leaves the discard. (While
    // the discard holds fewer cards than the combination, no
    // such subset can exist; an empty discard is the first play
    // of the hand, the smallest case.) Nobody had acted in the
    // round before a lead play (the lead reset clears every
    // pass, and `Play` records no pass), so the only seats that
    // can have passed are those clockwise between its owner and
    // the seat to act, whom `turn_order_is_legal` below already
    // requires to have passed or finished. A passed seat beyond
    // the turn never acted in this round, yet would stay locked
    // out of it. Otherwise, when the discard does hold a weaker
    // combination the play may be a beating one, and a passed
    // seat beyond the turn is ordinary: passes persist for the
    // round while the owner changes. That passed seat also
    // proves the play is a beating one, so the discard holds
    // more than the beaten combination: every card the owner
    // played before this combination is in the discard too —
    // each earlier combination was beaten or cleared by a lead
    // reset — and the two are disjoint, since an owner cannot
    // beat their own combination (the turn never returns to
    // the current owner). The discard therefore holds at
    // least as many cards as the owner has played in total,
    // 13 minus their cards left; a smaller discard is entirely
    // the owner's earlier plays, with nothing there to beat.
    // The beaten combination also had an owner of its own —
    // not the current owner, who cannot beat their own
    // combination — and that seat played at least as many
    // cards as the combination holds, so some other seat
    // holds at most 13 minus that many. That owner has not
    // passed, either: a seat passed beyond the turn passed
    // earlier in this round, and a passed seat is locked out
    // of the round, so it cannot have played the beaten
    // combination after passing; and a seat passed between
    // the owner and the turn cannot have owned it, because
    // every active seat clockwise between the beaten owner
    // and the current owner passed on the beaten combination
    // (any play of theirs would be the combination that was
    // beaten), so the seat to act — active and unpassed —
    // would be one of those passed seats. The same holds for
    // the first-play beating play below. Bounding the other
    // seats only in total would accept a beaten pair played
    // one card apiece by two seats, and counting a passed
    // seat would accept one nobody still in the round played.
    // Nor can that owner be screened by an active, unpassed
    // seat clockwise between it and the current owner: that
    // seat acted on the beaten combination before the current
    // owner beat it, and any play of theirs would be the
    // combination that was beaten, so it passed or had
    // already finished. And a finished owner of the beaten
    // combination is the most recent finisher other than the
    // current owner: any later finisher played a combination
    // after it — beating it, or leading after a reset cleared
    // it — and that later combination, not the earlier
    // finisher's, is the one the current owner beat, while a
    // finisher after the current play would itself be the
    // current owner. Counting an earlier finisher would
    // accept a beaten pair nobody still had on the table.
    // The beaten combination itself is likewise pinned under
    // the 3♦ rule when the discard holds more than it: a
    // beaten combination containing 3♦ would be the opening
    // combination — 3♦ is played once, in the opening play —
    // and beating it leaves the discard holding exactly that
    // combination, so beside any other discarded card the
    // weaker subset proving the beat cannot contain 3♦.
    // Counting it would accept a beaten pair that was the
    // opening play with an extra card played by nobody.
    // The beaten owner is likewise pinned under the
    // previous-winner rule: the winner plays the opening
    // combination, so a winner who has played exactly as
    // many cards as the combination on the table cannot
    // own the beaten combination over a larger discard.
    // Either their one play of that size was the opening
    // combination, and beating it leaves exactly it in the
    // discard, or their played cards split across smaller
    // plays, none of them a combination of that size to
    // beat. Counting such a winner would accept a beaten
    // pair that was the opening play with an extra card
    // played by nobody, or two singles nobody could beat
    // with a pair. (A winner who played more may own a
    // later beaten combination beside their opening cards;
    // under the 3♦ rule the beaten owner need not be the
    // opening leader at all.)
    // A winner who played exactly one card more than a
    // multi-card combination holds is pinned the same way.
    // (A second single can instead beat the opening
    // single's beater in the same round, leaving a
    // three-card discard, so singles carry no such pin.) Their
    // beaten combination is then preceded by exactly an
    // opening single: any other split of those cards either
    // plays no combination of that size, or plays it as
    // the opening combination with a single after it, and
    // no single can intervene before the combination on
    // the table beats the opening one. If everyone passed
    // on the opening single, the winner led the beaten
    // combination next and the discard holds exactly the
    // single beside it. If the opening single was beaten,
    // its round leaves at least two singles in the discard
    // and somebody else owned its final combination, so
    // the winner's combination beat a lead combination of
    // its own size (or a finisher handed the winner the
    // lead over that finisher's 13 discarded cards): the
    // discard holds at least the two singles, that lead,
    // and the beaten combination. A discard between those
    // sizes was never beaten into by such a winner.
    // Any beaten owner who played exactly as many cards
    // as the combination holds is pinned the same way,
    // whichever opening rule dealt the hand: that
    // combination was their only play, so either it was
    // the opening combination beaten directly by the
    // current play, leaving the discard holding exactly
    // it; a lead handed on by a finisher, over at least
    // that finisher's 13 discarded cards beside it; or a
    // beating play, leaving the combination it beat —
    // the same size, since a round keeps one card count —
    // in the discard beside it. A later round's lead
    // belongs to the previous round's final owner, who
    // already played that combination, so it is never a
    // seat's only play. A discard larger than the
    // combination but smaller than twice it was never
    // beaten into by such an owner. (Singles carry no
    // such pin: no discard sits strictly between one card
    // and two.)
    // A passed seat beyond the turn is likewise pinned
    // against the beaten owner while the discard holds
    // fewer than twice the combination: no earlier
    // combination of that size fits in the discard beside
    // the beaten one, so the beaten combination was the
    // round's lead and nobody acted in the round before
    // its owner led it. The passed seat acted in the
    // round before the current owner beat that lead, so
    // it sits clockwise between the beaten owner and the
    // current owner. Counting an owner sitting elsewhere
    // relative to it would accept a pass from a seat
    // that never had a turn in the round. Over a discard
    // of at least twice the combination an earlier
    // combination may sit beside the beaten one, and the
    // passed seat may have passed on that earlier
    // combination before the beaten owner played at all.
    // Over a discard of at least twice the combination but
    // less than a finisher hand-on, that only play was a
    // beating play, as above: it beat an earlier combination
    // of the same size in the same round. That earlier
    // combination's owner played at least as many cards as
    // it holds -- the current owner, if they owned it, at
    // least twice as many, counting the combination on the
    // table -- and did not pass before the current play:
    // passing on the beaten combination would take a full
    // turn of the round past the current owner, who either
    // already passed (and so could not play) or played an
    // intermediate combination. A pass clockwise between
    // the current owner and the turn is on the combination
    // on the table, after it was played, and is ordinary.
    // Nor is that owner screened by an active, unpassed seat
    // clockwise between them and the beaten owner, the
    // current owner included: such a seat acted on the
    // earlier combination before it was beaten, and any play
    // of theirs would be the combination that was beaten, so
    // it passed or had already finished. Counting a beaten
    // owner with no such earlier owner would accept a
    // beating play that beat nobody. An earlier owner who
    // likewise played only that earlier combination -- the
    // current owner, only it plus the combination on the
    // table -- is pinned by the discard the same way: that
    // earlier combination was the opening combination
    // beaten in a direct chain, leaving the discard holding
    // exactly it beside the beaten combination; a lead
    // handed on by a finisher, over at least that finisher's
    // 13 discarded cards beside both; or a beating play,
    // leaving the same-sized combination it beat beside
    // both. A later round's lead belongs to a seat that
    // already played the previous round's final combination,
    // so it is never a seat's only play. A discard larger
    // than twice the combination but smaller than three
    // times it was never beaten into through such an earlier
    // owner. (Singles carry no such pin: no discard sits
    // strictly between two cards and three.) Such an earlier
    // owner who is the previous winner played that earlier
    // combination as the opening combination -- the winner
    // plays first, so no finisher handed them the lead and
    // nothing preceded it -- leaving the discard holding
    // exactly it beside the beaten combination, so a winner
    // who played only the earlier combination cannot sit
    // over any larger discard. A winner who played exactly
    // one card more than a multi-card earlier combination
    // holds is pinned the same way: that card is an opening
    // single played before it, since a single after an
    // opening combination cannot intervene before the
    // combination on the table beats the play that beat it,
    // and smaller plays summing to that many play no
    // combination of that size. Everyone passing on the
    // opening single leaves the discard holding exactly it
    // beside the earlier and beaten combinations; a beaten
    // opening single leaves at least two singles in the
    // discard and somebody else owning its final
    // combination, so the earlier combination beat a lead
    // of its own size (or a finisher handed the winner the
    // lead over at least that finisher's 13 discarded
    // cards) and the discard holds at least the two
    // singles, that lead, the earlier combination, and the
    // beaten one. A discard between those sizes was never
    // beaten into through such a winner. The same pin one
    // level up: a still-earlier owner who is the previous
    // winner and played exactly one card more than a
    // multi-card still-earlier combination holds played an
    // opening single before it, so everyone passing on that
    // single leaves the discard holding exactly it beside
    // the still-earlier, earlier, and beaten combinations,
    // while a beaten opening single leaves at least two
    // singles, a same-sized lead the still-earlier
    // combination beat, and all three combinations (a
    // finisher hand-on is larger still). A discard between
    // those sizes was never beaten into through such a
    // winner. And that still-earlier combination's owner
    // must exist whenever the discard holds at least three
    // combinations, not only strictly between three and
    // four: exactly three is the opening combination
    // beaten in a direct chain, and anything larger short
    // of a finisher hand-on -- at least that finisher's 13
    // discarded cards beside the earlier and beaten
    // combinations, more than a beaten owner who played
    // only the beaten combination ever sits over -- is a
    // beating play with the still-earlier combination in
    // the discard beside both. Its owner played at least
    // it -- more than it strictly between three and four
    // combinations, where an owner who played only it is
    // pinned to exactly three or at least four -- and a
    // still-earlier owner who is the previous winner and
    // played only it played the opening combination, so
    // the discard holds exactly the three combinations.
    // One level up, a still-earlier owner who played only
    // that combination over a discard of at least four
    // combinations likewise beat a yet-earlier combination
    // of the same size: exactly three combinations is the
    // opening combination beaten in a direct chain, a lead
    // handed on by a finisher sits over at least that
    // finisher's 13 discarded cards beside all three
    // combinations -- more than a beaten owner who played
    // only the beaten combination ever sits over -- and
    // anything else is a beating play with the yet-earlier
    // combination in the discard beside the still-earlier,
    // earlier, and beaten ones. Its owner played at least
    // it -- more than it strictly between four and five
    // combinations, where an owner who played only it is
    // pinned to exactly four or at least five -- did not
    // pass before the current play unless the earlier or
    // still-earlier owner is the current owner beating
    // back, and is unscreened clockwise between them and
    // the still-earlier owner; a yet-earlier owner who is
    // the previous winner and played only it played the
    // opening combination, so the discard holds exactly
    // the four combinations.
    // The subset search only runs when a passed seat beyond
    // the turn needs it.
    let discard = cards.cards_in(Zone::Discard);
    let discard_len = discard.len();
    let discard_holds_beaten_combination = |current: &Combination| {
        discard_holds_weaker_combination(
            &discard,
            current,
            matches!(state.opening, OpeningRule::ThreeOfDiamonds)
                && discard_len > current.cards.len(),
        )
    };
    // Whether `seat` sits strictly clockwise between
    // `from` and `to`.
    let clockwise_between = |from: Seat, to: Seat, seat: Seat| {
        let distance = |start: Seat, end: Seat| {
            (i16::from(end.0) - i16::from(start.0)).rem_euclid(i16::from(SEATS))
        };
        let offset = distance(from, seat);
        offset != 0 && offset < distance(from, to)
    };
    // Whether some seat other than `beaten_owner`,
    // `earlier_owner`, and `still_earlier_owner` could have
    // played the yet-earlier combination a still-earlier
    // owner whose only play beat it must have beaten over a
    // discard of at least four combinations (see above).
    // That owner played at least the yet-earlier combination
    // -- the current owner, at least it plus the combination
    // on the table, and more than that strictly between
    // four and five combinations -- did not pass before the
    // current play, unless the earlier or still-earlier
    // owner is the current owner beating back after that
    // owner passed on a later combination, and is
    // unscreened by an active, unpassed seat clockwise
    // between them and the still-earlier owner, mirroring
    // the still-earlier owner below. Such an owner who is
    // the previous winner and played only that combination
    // -- the current owner, only it plus the combination on
    // the table -- played it as the opening combination,
    // leaving the discard holding exactly the four
    // combinations, so a larger discard excludes such a
    // winner. A winner who played exactly one card more
    // than a multi-card yet-earlier combination holds --
    // the current owner, that plus the combination on the
    // table -- played an opening single before it, so the
    // discard holds exactly that single beside the
    // yet-earlier, still-earlier, earlier, and beaten
    // combinations, or at least two singles, a same-sized
    // lead the yet-earlier combination beat, and all four
    // combinations; a discard between those sizes excludes
    // such a winner too.
    let yet_earlier_combination_owner_has_played =
        |beaten_owner: Seat, earlier_owner: Seat, still_earlier_owner: Seat, owner: Seat| {
            // Strictly between four and five combinations the
            // yet-earlier owner played more than that
            // combination (see above); at exactly four, or at
            // least five, playing only it fits.
            let played_more = usize::from(
                discard_len > 4 * state.current_play.len()
                    && discard_len < 5 * state.current_play.len(),
            );
            all_seats().iter().any(|seat| {
                *seat != still_earlier_owner
                    && *seat != earlier_owner
                    && *seat != beaten_owner
                    && !(matches!(
                        state.opening,
                        OpeningRule::PreviousWinnerLeads(winner) if winner == *seat
                    ) && discard_len > 4 * state.current_play.len()
                        && if *seat == owner {
                            usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len()
                                == HAND_SIZE
                        } else {
                            usize::from(left[seat_index(*seat)]) + state.current_play.len()
                                == HAND_SIZE
                        })
                    && !(matches!(
                        state.opening,
                        OpeningRule::PreviousWinnerLeads(winner) if winner == *seat
                    ) && state.current_play.len() >= 2
                        && discard_len != 4 * state.current_play.len() + 1
                        && discard_len < 5 * state.current_play.len() + 2
                        && if *seat == owner {
                            usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len()
                                == HAND_SIZE - 1
                        } else {
                            usize::from(left[seat_index(*seat)]) + state.current_play.len()
                                == HAND_SIZE - 1
                        })
                    && if *seat == owner {
                        usize::from(left[seat_index(*seat)])
                            + 2 * state.current_play.len()
                            + played_more
                            <= HAND_SIZE
                    } else {
                        (!state.has_passed(*seat)
                            || clockwise_between(owner, state.turn, *seat)
                            || earlier_owner == owner
                            || still_earlier_owner == owner)
                            && usize::from(left[seat_index(*seat)])
                                + state.current_play.len()
                                + played_more
                                <= HAND_SIZE
                            && (active[seat_index(*seat)]
                                || state
                                    .finish_order
                                    .iter()
                                    .rev()
                                    .find(|finisher| **finisher != owner)
                                    == Some(seat))
                    }
                    && all_seats().iter().all(|between| {
                        !clockwise_between(*seat, still_earlier_owner, *between)
                            || (*between != owner
                                && !(active[seat_index(*between)] && !state.has_passed(*between)))
                    })
            })
        };
    // Whether some seat other than `beaten_owner` and
    // `earlier_owner` could have played the still-earlier
    // combination an earlier owner whose only play beat it
    // must have beaten over a discard of at least three
    // combinations (see above). That owner played at least
    // the still-earlier combination -- the current owner,
    // at least it plus the combination on the table, and
    // more than that strictly between three and four
    // combinations -- did not pass before the current
    // play, unless the earlier owner is the current owner
    // beating back after that owner passed on the beaten
    // combination, and is unscreened by an active,
    // unpassed seat clockwise between them and the earlier
    // owner, mirroring the earlier owner below. Such an
    // owner who is the previous winner and played only that
    // combination -- the current owner, only it plus the
    // combination on the table -- played it as the opening
    // combination, leaving the discard holding exactly the
    // three combinations, so a larger discard excludes
    // such a winner. A winner who played exactly
    // one card more than a multi-card still-earlier
    // combination holds -- the current owner, that plus
    // the combination on the table -- played an opening
    // single before it, so the discard holds exactly that
    // single beside the still-earlier, earlier, and beaten
    // combinations, or at least two singles, a same-sized
    // lead the still-earlier combination beat, and all
    // three combinations; a discard between those sizes
    // excludes such a winner too. A still-earlier owner who
    // played only that combination over a discard of at
    // least four combinations beat a yet-earlier combination
    // whose owner is pinned the same way (see
    // `yet_earlier_combination_owner_has_played` above).
    let still_earlier_combination_owner_has_played =
        |beaten_owner: Seat, earlier_owner: Seat, owner: Seat| {
            // Strictly between three and four combinations
            // the still-earlier owner played more than that
            // combination (see above); at exactly three, or
            // at least four, playing only it fits.
            let played_more = usize::from(
                discard_len > 3 * state.current_play.len()
                    && discard_len < 4 * state.current_play.len(),
            );
            all_seats().iter().any(|seat| {
                *seat != earlier_owner
                    && *seat != beaten_owner
                    && !(matches!(
                        state.opening,
                        OpeningRule::PreviousWinnerLeads(winner) if winner == *seat
                    ) && discard_len > 3 * state.current_play.len()
                        && if *seat == owner {
                            usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len()
                                == HAND_SIZE
                        } else {
                            usize::from(left[seat_index(*seat)]) + state.current_play.len()
                                == HAND_SIZE
                        })
                    && !(matches!(
                        state.opening,
                        OpeningRule::PreviousWinnerLeads(winner) if winner == *seat
                    ) && state.current_play.len() >= 2
                        && discard_len != 3 * state.current_play.len() + 1
                        && discard_len < 4 * state.current_play.len() + 2
                        && if *seat == owner {
                            usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len()
                                == HAND_SIZE - 1
                        } else {
                            usize::from(left[seat_index(*seat)]) + state.current_play.len()
                                == HAND_SIZE - 1
                        })
                    && !(discard_len >= 4 * state.current_play.len()
                        && if *seat == owner {
                            usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len()
                                == HAND_SIZE
                        } else {
                            usize::from(left[seat_index(*seat)]) + state.current_play.len()
                                == HAND_SIZE
                        }
                        && !yet_earlier_combination_owner_has_played(
                            beaten_owner,
                            earlier_owner,
                            *seat,
                            owner,
                        ))
                    && if *seat == owner {
                        usize::from(left[seat_index(*seat)])
                            + 2 * state.current_play.len()
                            + played_more
                            <= HAND_SIZE
                    } else {
                        (!state.has_passed(*seat)
                            || clockwise_between(owner, state.turn, *seat)
                            || earlier_owner == owner)
                            && usize::from(left[seat_index(*seat)])
                                + state.current_play.len()
                                + played_more
                                <= HAND_SIZE
                            && (active[seat_index(*seat)]
                                || state
                                    .finish_order
                                    .iter()
                                    .rev()
                                    .find(|finisher| **finisher != owner)
                                    == Some(seat))
                    }
                    && all_seats().iter().all(|between| {
                        !clockwise_between(*seat, earlier_owner, *between)
                            || (*between != owner
                                && !(active[seat_index(*between)] && !state.has_passed(*between)))
                    })
            })
        };
    // Whether some seat other than `beaten_owner` could have
    // played the earlier combination a beaten owner whose
    // only play beat it must have beaten (see above). A seat
    // that played only that earlier combination -- the
    // current owner, only it plus the combination on the
    // table -- cannot sit over a discard larger than twice
    // the combination but smaller than three times it. Such
    // a seat who is the previous winner played that
    // combination as the opening combination -- the winner
    // plays first, so no finisher handed them the lead and
    // no earlier combination preceded it -- and beating it
    // and then beating that play leaves the discard holding
    // exactly it beside the beaten combination, so a winner
    // who played only the earlier combination cannot sit
    // over any larger discard either. A winner who played
    // exactly one card more than a multi-card earlier
    // combination holds -- the current owner, that plus the
    // combination on the table -- played an opening single
    // before it, so the discard holds exactly that single
    // beside the earlier and beaten combinations, or at
    // least two singles, a same-sized lead the earlier
    // combination beat, and both combinations; a discard
    // between those sizes excludes such a winner too. An
    // earlier owner who played only that combination over
    // a discard of at least three combinations beat a
    // still-earlier combination of the same size --
    // exactly three combinations is the opening
    // combination beaten in a direct chain, anything
    // larger is a beating play, and a lead handed on by a
    // finisher, at least that finisher's 13 discarded
    // cards beside the earlier and beaten combinations,
    // is more than a beaten owner who played only the
    // beaten combination ever sits over -- whose owner
    // played at least it, more than it strictly between
    // three and four combinations, did not pass before the
    // current play unless the earlier owner is the current
    // owner beating back, and is unscreened clockwise
    // between them and the earlier owner (see
    // `still_earlier_combination_owner_has_played` above).
    let earlier_combination_owner_has_played = |beaten_owner: Seat, owner: Seat| {
        all_seats().iter().any(|seat| {
            *seat != beaten_owner
                && !(discard_len > 2 * state.current_play.len()
                    && (discard_len < 3 * state.current_play.len()
                        || matches!(
                            state.opening,
                            OpeningRule::PreviousWinnerLeads(winner) if winner == *seat
                        ))
                    && if *seat == owner {
                        usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len()
                            == HAND_SIZE
                    } else {
                        usize::from(left[seat_index(*seat)]) + state.current_play.len() == HAND_SIZE
                    })
                && !(matches!(
                    state.opening,
                    OpeningRule::PreviousWinnerLeads(winner) if winner == *seat
                ) && state.current_play.len() >= 2
                    && discard_len != 2 * state.current_play.len() + 1
                    && discard_len < 3 * state.current_play.len() + 2
                    && if *seat == owner {
                        usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len()
                            == HAND_SIZE - 1
                    } else {
                        usize::from(left[seat_index(*seat)]) + state.current_play.len()
                            == HAND_SIZE - 1
                    })
                && !(discard_len >= 3 * state.current_play.len()
                    && if *seat == owner {
                        usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len()
                            == HAND_SIZE
                    } else {
                        usize::from(left[seat_index(*seat)]) + state.current_play.len() == HAND_SIZE
                    }
                    && !still_earlier_combination_owner_has_played(beaten_owner, *seat, owner))
                && if *seat == owner {
                    usize::from(left[seat_index(*seat)]) + 2 * state.current_play.len() <= HAND_SIZE
                } else {
                    (!state.has_passed(*seat) || clockwise_between(owner, state.turn, *seat))
                        && usize::from(left[seat_index(*seat)]) + state.current_play.len()
                            <= HAND_SIZE
                        && (active[seat_index(*seat)]
                            || state
                                .finish_order
                                .iter()
                                .rev()
                                .find(|finisher| **finisher != owner)
                                == Some(seat))
                }
                && all_seats().iter().all(|between| {
                    !clockwise_between(*seat, beaten_owner, *between)
                        || (*between != owner
                            && !(active[seat_index(*between)] && !state.has_passed(*between)))
                })
        })
    };
    let beaten_combination_owner_has_played = |owner: Seat| {
        all_seats().iter().any(|seat| {
            *seat != owner
                && !state.has_passed(*seat)
                && usize::from(left[seat_index(*seat)]) + state.current_play.len() <= HAND_SIZE
                && !(usize::from(left[seat_index(*seat)]) + state.current_play.len() == HAND_SIZE
                    && discard_len > state.current_play.len()
                    && discard_len < 2 * state.current_play.len())
                && !(usize::from(left[seat_index(*seat)]) + state.current_play.len() == HAND_SIZE
                    && discard_len >= 2 * state.current_play.len()
                    && discard_len < HAND_SIZE + state.current_play.len()
                    && !earlier_combination_owner_has_played(*seat, owner))
                && !(matches!(
                    state.opening,
                    OpeningRule::PreviousWinnerLeads(winner) if winner == *seat
                ) && usize::from(left[seat_index(*seat)]) + state.current_play.len()
                    == HAND_SIZE
                    && discard_len > state.current_play.len())
                && !(matches!(
                    state.opening,
                    OpeningRule::PreviousWinnerLeads(winner) if winner == *seat
                ) && usize::from(left[seat_index(*seat)]) + state.current_play.len()
                    == HAND_SIZE - 1
                    && state.current_play.len() >= 2
                    && discard_len != state.current_play.len() + 1
                    && discard_len < 2 * state.current_play.len() + 2)
                && (active[seat_index(*seat)]
                    || state
                        .finish_order
                        .iter()
                        .rev()
                        .find(|finisher| **finisher != owner)
                        == Some(seat))
                && {
                    // Every active seat clockwise between the
                    // beaten combination's owner and the current
                    // owner acted on it before it was beaten, and
                    // any play of theirs would be the combination
                    // that was beaten, so each such seat passed
                    // or had already finished. An active,
                    // unpassed seat in between screens this seat:
                    // its combination was never the one on the
                    // table for the current owner to beat.
                    let mut between = seat.0 % SEATS + 1;
                    let mut unscreened = true;
                    for _ in 0..SEATS {
                        if between == owner.0 {
                            break;
                        }
                        if active[seat_index(Seat(between))] && !state.has_passed(Seat(between)) {
                            unscreened = false;
                            break;
                        }
                        between = between % SEATS + 1;
                    }
                    unscreened
                }
                && (discard_len >= 2 * state.current_play.len()
                    || all_seats().iter().all(|passed_seat| {
                        // A passed seat between the current
                        // owner and the turn passed on the
                        // combination on the table. Any other
                        // passed seat acted in the round
                        // before that combination beat the
                        // beaten one, which — while no earlier
                        // combination of this size fits in the
                        // discard beside the beaten one — was
                        // the round's lead, so the passed seat
                        // sits clockwise between its owner
                        // and the current owner.
                        !state.has_passed(*passed_seat)
                            || clockwise_between(owner, state.turn, *passed_seat)
                            || clockwise_between(*seat, owner, *passed_seat)
                    }))
        })
    };
    let lead_play_passes_are_legal = state.current_play.is_empty()
        || match state.current_owner {
            Some(owner) if is_seat(owner) && is_seat(state.turn) => {
                let mut between = [false; SEATS as usize];
                let mut seat = owner.0 % SEATS + 1;
                for _ in 0..SEATS {
                    if seat == state.turn.0 {
                        break;
                    }
                    between[seat_index(Seat(seat))] = true;
                    seat = seat % SEATS + 1;
                }
                let passed_beyond_the_turn = all_seats()
                    .iter()
                    .any(|seat| state.has_passed(*seat) && !between[seat_index(*seat)]);
                !passed_beyond_the_turn
                    || (discard_len + usize::from(left[seat_index(owner)]) >= HAND_SIZE
                        && beaten_combination_owner_has_played(owner)
                        && classify(&state.current_play)
                            .is_some_and(|current| discard_holds_beaten_combination(&current)))
            }
            _ => true,
        };
    // The same lead play over a non-empty discard belongs to the
    // seat that owned the previous round's final combination: the
    // lead-reset branches of `Play` and `Pass` name that owner, or
    // the next active seat clockwise when the owner went out on it.
    // Nobody can have gone out yet here — a finisher alone played
    // the 13 cards `Init` dealt them, while discard plus lead is
    // fewer than ten cards in total — so the owner is the previous
    // round's final owner and has already played that combination
    // into the discard. An owner still holding 13 minus the lead
    // combination never played before this round, so somebody else
    // owned the previous round and would be leading instead. (An
    // empty discard is the first play of the hand, where the owner
    // legitimately holds exactly that many.)
    let lead_owner_has_played_before = discard_len == 0
        || discard_len >= state.current_play.len()
        || state.current_play.is_empty()
        || match state.current_owner {
            Some(owner) if is_seat(owner) => {
                usize::from(left[seat_index(owner)]) + state.current_play.len() < HAND_SIZE
            }
            _ => true,
        };
    // When the discard is non-empty and the combination's
    // owner still holds 13 minus that combination — their
    // first play of the hand — the combination is a beating
    // play, not a lead: a lead over a non-empty discard belongs
    // to the previous round's final owner, who already played
    // that combination into the discard (above), unless that
    // owner finished on it and the lead passed to the next
    // active seat clockwise. A finisher played all 13 cards
    // `Init` dealt them and the lead reset moves their final
    // combination into the discard, so a handed-on lead sits
    // over at least 13 discarded cards and belongs only to
    // that next active seat; a first play by any other seat,
    // over a discard of any size, beat the combination that
    // was on the table. `Play` moves the beaten combination —
    // the same size, since a round keeps one card count — into
    // the discard, and no card ever leaves the discard, so the
    // beaten combination is still there among the earlier
    // rounds' cards: some combination-sized subset of the
    // discard is a legal combination weaker than the one on
    // the table, and some other seat played at least that
    // many cards: the beaten combination's owner (see
    // `beaten_combination_owner_has_played` above). A discard
    // with no weaker combination in it, or no seat that could
    // have played it, was never beaten by the owner's first
    // play. (An owner
    // who has played before may instead be leading over
    // earlier rounds' cards, which need not form a
    // combination.)
    let first_play_beat_the_discard = discard_len == 0
        || match state.current_owner {
            Some(owner)
                if is_seat(owner)
                    && usize::from(left[seat_index(owner)]) + state.current_play.len()
                        == HAND_SIZE =>
            {
                let lead_handed_on_by_finisher = discard_len >= HAND_SIZE
                    && state.finish_order.last().is_some_and(|finisher| {
                        is_seat(*finisher) && owner == next_clockwise(*finisher, &active)
                    });
                if lead_handed_on_by_finisher {
                    true
                } else {
                    let Some(current) = classify(&state.current_play) else {
                        return false;
                    };
                    beaten_combination_owner_has_played(owner)
                        && discard_holds_beaten_combination(&current)
                }
            }
            _ => true,
        };
    // Under the previous-winner rule the winner plays the
    // opening combination (`Init` names them to act and `Play`
    // sets `opening_done`), so their first play of the hand —
    // the owner holding exactly 13 minus the combination on
    // the table — is that opening lead and sits over an empty
    // discard: nothing was on the table before it to beat, no
    // round has reset, and nobody can have finished and handed
    // them the lead before they ever played. The first-play
    // guard above would still accept it over a discard holding
    // a weaker subset, or through its finisher hand-on
    // exemption; either way the opening play came from somebody
    // else. (Under the 3♦ rule the same fact is already pinned
    // by the opening play containing 3♦ over an empty discard,
    // and another seat's first play may legitimately beat a
    // combination in the discard.)
    let opening_leader_first_play_is_opening = discard_len == 0
        || match state.opening {
            OpeningRule::PreviousWinnerLeads(winner) => {
                state.current_owner != Some(winner)
                    || !is_seat(winner)
                    || usize::from(left[seat_index(winner)]) + state.current_play.len() != HAND_SIZE
            }
            OpeningRule::ThreeOfDiamonds => true,
        };
    // The winner's second play is pinned the same way: an
    // owner who is that winner and had played exactly one
    // card before the combination on the table — holding
    // 12 minus that combination — played only the opening
    // single. Over a discard of more than that card the
    // combination cannot be a lead they own, since everyone
    // passing on the opening single leaves a one-card
    // discard and any later round's final combination was
    // somebody else's, so unless a finisher handed them the
    // lead it is a beating play. A handed-on lead belongs
    // only to the next active seat clockwise from the most
    // recent finisher and sits over at least that finisher's
    // 13 discarded cards, as in the first-play guard above.
    // A beating play moves the combination it beat into the
    // discard beside the opening single — disjoint, since
    // the winner cannot beat their own combination — and
    // for a multi-card combination beside at least one more
    // card from the opening round: that round ended with
    // somebody else's combination, because the opening
    // single was beaten (everyone passing on it is the
    // one-card discard above) and the winner played nothing
    // else in it. The beaten combination and its eligible
    // owner are pinned as in the beating-play guards above.
    // (An owner who played more before the combination may
    // own the previous round's final combination and lead
    // over any discard; under the 3♦ rule the owner's single
    // may instead have beaten the opening play.)
    let opening_leader_second_play_is_legal = discard_len <= 1
        || match state.opening {
            OpeningRule::PreviousWinnerLeads(winner)
                if state.current_owner == Some(winner)
                    && is_seat(winner)
                    && usize::from(left[seat_index(winner)]) + state.current_play.len()
                        == HAND_SIZE - 1 =>
            {
                let lead_handed_on_by_finisher = discard_len >= HAND_SIZE
                    && state.finish_order.last().is_some_and(|finisher| {
                        is_seat(*finisher) && winner == next_clockwise(*finisher, &active)
                    });
                if lead_handed_on_by_finisher {
                    true
                } else {
                    let Some(current) = classify(&state.current_play) else {
                        return false;
                    };
                    let beside_the_beaten = if state.current_play.len() >= 2 { 2 } else { 1 };
                    discard_len >= state.current_play.len() + beside_the_beaten
                        && beaten_combination_owner_has_played(winner)
                        && discard_holds_beaten_combination(&current)
                }
            }
            _ => true,
        };
    // `Play` and `Pass` advance the turn clockwise to the next
    // eligible seat (`NextClockwise` over the active, unpassed seats
    // other than the owner), so the seats strictly clockwise between
    // the owner and the seat to act were each skipped only because
    // they had passed or finished. A seat skipped while still active
    // and unpassed would be locked out of the round without passing.
    // A finished owner emptied their hand on the current combination,
    // so they are the most recent finisher: any later finisher would
    // have taken the table with their own play, or reset the lead.
    let turn_order_is_legal = match state.current_owner {
        None => true,
        Some(owner) => {
            is_seat(owner)
                && is_seat(state.turn)
                && (active[seat_index(owner)] || state.finish_order.last() == Some(&owner))
                && {
                    let mut seat = owner.0 % SEATS + 1;
                    let mut skipped_are_passed = true;
                    for _ in 0..SEATS {
                        if seat == state.turn.0 {
                            break;
                        }
                        if active[seat_index(Seat(seat))] && !state.passed[seat_index(Seat(seat))] {
                            skipped_are_passed = false;
                            break;
                        }
                        seat = seat % SEATS + 1;
                    }
                    skipped_are_passed
                }
        }
    };
    // The lead-reset branches of `Play` and `Pass` name the leader of
    // a fresh lead once the opening is done: the owner everyone else
    // passed on, who played that combination and so holds fewer than
    // the 13 cards dealt, or — when the owner went out on it — the
    // next active seat clockwise from them, the most recent finisher.
    // A leader still holding all 13 cards never played, so only the
    // second case can name them. Before the opening play the leader
    // legitimately holds all 13.
    let fresh_lead_leader_is_legal = !state.opening_done
        || !state.current_play.is_empty()
        || (is_seat(state.turn)
            && (usize::from(left[seat_index(state.turn)]) < HAND_SIZE
                || state.finish_order.last().is_some_and(|finisher| {
                    is_seat(*finisher) && state.turn == next_clockwise(*finisher, &active)
                })));
    // Under the previous-winner rule the winner plays the
    // opening combination, so a fresh-lead leader who is
    // that winner and still holds 12 cards has played
    // exactly one card: the opening single. They lead the
    // fresh round as its owner only when everyone passed
    // on that single, leaving the discard holding exactly
    // it; otherwise the lead reaches them only handed on
    // from the most recent finisher. Over a larger discard
    // with no such hand-on, another card was played after
    // the opening — beating it, or in a later round whose
    // final combination was somebody else's — so the lead
    // cannot have reset to the winner. (A winner holding
    // all 13 is the never-played leader above; one holding
    // fewer than 12 played again after opening and may own
    // the final combination. Under the 3♦ rule the
    // leader's single may instead have beaten the opening
    // play, so no such pin applies.)
    let fresh_lead_opening_leader_is_legal = !state.opening_done
        || !state.current_play.is_empty()
        || discard_len <= 1
        || match state.opening {
            OpeningRule::PreviousWinnerLeads(winner) => {
                state.turn != winner
                    || !is_seat(winner)
                    || usize::from(left[seat_index(winner)]) != HAND_SIZE - 1
                    || state.finish_order.last().is_some_and(|finisher| {
                        is_seat(*finisher) && state.turn == next_clockwise(*finisher, &active)
                    })
            }
            OpeningRule::ThreeOfDiamonds => true,
        };
    trick_is_current
        && fresh_lead_leader_is_legal
        && fresh_lead_opening_leader_is_legal
        && turn_order_is_legal
        && opening_rule_is_legal(state)
        && card_locations_are_legal(state, cards)
        && hand_sizes_are_legal
        && finish_order_is_exact
        && active_count_is_legal
        && turn_is_active
        && !state.has_passed(state.turn)
        && passed_are_active
        && opening_is_consistent
        && opening_play_is_first
        && lead_play_passes_are_legal
        && lead_owner_has_played_before
        && first_play_beat_the_discard
        && opening_leader_first_play_is_opening
        && opening_leader_second_play_is_legal
        && current_combination(state).is_some()
}

const fn all_seats() -> [Seat; SEATS as usize] {
    [Seat(1), Seat(2), Seat(3), Seat(4)]
}

fn cards_in(cards: &HandCards, seat: Seat) -> Vec<Card> {
    cards.cards_in(Zone::Hand(seat))
}

fn cards_left(cards: &HandCards) -> [u8; SEATS as usize] {
    let mut left = [0u8; SEATS as usize];
    for seat in all_seats() {
        left[seat_index(seat)] = cards_in(cards, seat).len() as u8;
    }
    left
}

/// The next seat clockwise from `from` that is in `eligible`.
fn next_clockwise(from: Seat, eligible: &[bool; SEATS as usize]) -> Seat {
    // `NextSeat(p) == (p % 4) + 1` in `spec/BigTwo.tla`.
    let mut seat = from.0 % SEATS + 1;
    for _ in 0..SEATS {
        if eligible[seat_index(Seat(seat))] {
            return Seat(seat);
        }
        seat = seat % SEATS + 1;
    }
    from
}

/// The timeout fallback's order: the lowest play in combination order —
/// five-card category first (straight < flush < full house < four of a
/// kind + 1 < straight flush), then the comparator key, then the card
/// keys so equal-strength plays (a full house's pair, a four's kicker)
/// spend the lower cards. This is the "lowest legal combination" of
/// `docs/rules/big-two.md`: on a fresh lead it is always the lowest
/// single card, and when following it is the weakest play that still
/// beats the current combination. Ordering by highest card instead
/// would spend a low flush over a straight that beats the current
/// straight, even though the flush is the stronger combination.
fn fallback_key(combination: &Combination) -> (u8, u32, Vec<u8>) {
    (
        combination.kind.category(),
        combination.key(),
        combination
            .cards
            .iter()
            .map(|card| card_key(*card))
            .collect(),
    )
}

impl GameModule for BigTwo {
    type Config = BigTwoConfig;
    type State = BigTwoState;
    type Action = Action;
    type Event = Event;
    type Error = BigTwoError;

    const NAME: &'static str = "bigtwo";
    /// Rules version pinned by every hand. Bump it on any rule change.
    const RULES_VERSION: u32 = 1;

    fn composition(&self, _config: &Self::Config) -> Vec<Card> {
        Card::standard_deck()
    }

    fn deal(
        &self,
        config: &Self::Config,
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        if seats != SEATS {
            return Err(BigTwoError::SeatCount(seats));
        }
        // `three_diamonds_every_hand` means 3♦ opens every hand instead
        // of the previous winner leading, so it overrides a carried
        // previous winner (`ThreeDiamondsOpens` in `spec/BigTwo.tla`).
        // Otherwise the previous winner must be one of the four seats
        // (`Seats == 1..4`, `turn \in Seats`): a hand-built config
        // naming a non-seat would deal a hand nobody can act in.
        let opening = if config.three_diamonds_every_hand {
            OpeningRule::ThreeOfDiamonds
        } else {
            match config.opening {
                OpeningRule::PreviousWinnerLeads(winner) if !is_seat(winner) => {
                    return Err(BigTwoError::SeatCount(winner.0));
                }
                opening => opening,
            }
        };
        let (mut cards, record) = HandCards::shuffle(&self.composition(config), entropy)?;
        // Deal round-robin: card i goes to seat i % 4, 13 cards each.
        for _ in 0..HAND_SIZE {
            for seat in all_seats() {
                cards.draw(Zone::Hand(seat))?;
            }
        }
        let leader = match opening {
            OpeningRule::ThreeOfDiamonds => all_seats()
                .iter()
                .copied()
                .find(|seat| cards_in(&cards, *seat).contains(&opening_card()))
                .ok_or(BigTwoError::CardNotInHand(opening_card()))?,
            OpeningRule::PreviousWinnerLeads(winner) => winner,
        };
        let state = BigTwoState {
            opening,
            stop_on_first_out: config.stop_on_first_out,
            turn: leader,
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: false,
        };
        Ok(Dealt {
            transition: Transition {
                state,
                cards,
                events: vec![Event::Dealt { leader }],
            },
            record,
        })
    }

    fn legal_actions(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
    ) -> Vec<Self::Action> {
        if state.is_complete() || state.turn != seat || !playing_state_is_consistent(state, cards) {
            return Vec::new();
        }
        let hand = cards_in(cards, seat);
        let current = match current_combination(state) {
            Some(Some(current)) => current,
            Some(None) => {
                return Self::combinations(&hand, state.opening_card_required())
                    .into_iter()
                    .map(|combination| Action::Play(combination.cards))
                    .collect();
            }
            None => return Vec::new(),
        };
        let mut actions: Vec<Action> = Self::combinations(&hand, false)
            .into_iter()
            .filter(|combination| {
                combination.cards.len() == current.cards.len() && combination.beats(&current)
            })
            .map(|combination| Action::Play(combination.cards))
            .collect();
        actions.push(Action::Pass);
        actions
    }

    fn automatic_action(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
    ) -> Option<Self::Action> {
        let legal = self.legal_actions(state, cards, seat);
        // Lowest legal play (the lowest single card on a fresh lead), or
        // pass when no play beats the current combination. The timeout
        // fallback in `docs/rules/big-two.md` and #75.
        let lowest_play = legal
            .iter()
            .filter_map(|action| match action {
                Action::Play(cards) => {
                    classify(cards).map(|combination| (fallback_key(&combination), action))
                }
                Action::Pass => None,
            })
            .min_by(|(first, _), (second, _)| first.cmp(second))
            .map(|(_, action)| action.clone());
        lowest_play.or_else(|| {
            legal
                .into_iter()
                .find(|action| matches!(action, Action::Pass))
        })
    }

    fn apply(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<Transition<Self::State, Self::Event>, Self::Error> {
        if state.is_complete() {
            return Err(BigTwoError::HandComplete);
        }
        if state.turn != seat {
            return Err(BigTwoError::NotYourTurn(seat.0));
        }
        if !playing_state_is_consistent(state, cards) {
            return Err(BigTwoError::IllegalCombination);
        }
        if state.has_passed(seat) {
            return Err(BigTwoError::AlreadyPassed(seat.0));
        }
        match action {
            Action::Play(play) => self.apply_play(state, cards, seat, play),
            Action::Pass => self.apply_pass(state, cards, seat),
        }
    }

    fn is_complete(&self, state: &Self::State) -> bool {
        state.is_complete()
    }

    /// A seat sees its own hand and everyone sees the current
    /// combination (`Trick`); nothing else is ever face up. This
    /// narrows the trait default, which would also reveal the
    /// face-up zones Big Two never produces (`Board`, `Public`) and
    /// a hand zone naming a non-seat — a restored layout that parked
    /// a card there must not reveal it, exactly as
    /// [`BigTwoState::view`] hides non-seat hand zones. Cleared
    /// combinations in the `Discard` stay hidden, as under the
    /// default, so reachable hands are unchanged.
    fn card_visible(
        &self,
        _state: &Self::State,
        cards: &HandCards,
        card: Card,
        viewer: Viewer,
    ) -> bool {
        match cards.zone_of(card) {
            Some(Zone::Hand(owner)) => is_seat(owner) && viewer == Viewer::Seat(owner),
            Some(Zone::Trick) => true,
            _ => false,
        }
    }
}

impl BigTwo {
    /// The `Play` action of `spec/BigTwo.tla`.
    fn apply_play(
        &self,
        state: &BigTwoState,
        cards: &HandCards,
        seat: Seat,
        play: &[Card],
    ) -> Result<Transition<BigTwoState, Event>, BigTwoError> {
        if play.is_empty() {
            return Err(BigTwoError::IllegalCombination);
        }
        let mut sorted_play: Vec<Card> = play.to_vec();
        sort_cards(&mut sorted_play);
        if sorted_play.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(BigTwoError::IllegalCombination);
        }
        let hand = cards_in(cards, seat);
        for card in &sorted_play {
            if !hand.contains(card) {
                return Err(BigTwoError::CardNotInHand(*card));
            }
        }
        let combination = classify(&sorted_play).ok_or(BigTwoError::IllegalCombination)?;
        if state.opening_card_required() && !sorted_play.contains(&opening_card()) {
            return Err(BigTwoError::MissingOpeningCard);
        }
        match current_combination(state) {
            Some(Some(current)) => {
                if combination.cards.len() != current.cards.len() {
                    return Err(BigTwoError::WrongCardCount);
                }
                if !combination.beats(&current) {
                    return Err(BigTwoError::DoesNotBeatCurrent);
                }
            }
            Some(None) => {}
            None => return Err(BigTwoError::IllegalCombination),
        }

        let mut new_cards = cards.clone();
        // Clear the previous combination from the table.
        for card in cards.cards_in(Zone::Trick) {
            new_cards.move_card(card, Zone::Trick, Zone::Discard)?;
        }
        for card in &sorted_play {
            new_cards.move_card(*card, Zone::Hand(seat), Zone::Trick)?;
        }

        let left = cards_left(&new_cards);
        let active: [bool; SEATS as usize] = std::array::from_fn(|index| left[index] > 0);
        let active_count = active.iter().filter(|active| **active).count();
        let went_out = left[seat_index(seat)] == 0;
        let mut finish_order = state.finish_order.clone();
        if went_out {
            finish_order.push(seat);
        }
        let mut events = vec![Event::Played {
            seat,
            cards: sorted_play.clone(),
            kind: combination.kind,
        }];
        if went_out {
            events.push(Event::Finished {
                seat,
                position: finish_order.len() as u8,
            });
        }

        let mut new_state = state.clone();
        new_state.opening_done = true;
        let hand_ends = if state.stop_on_first_out {
            went_out
        } else {
            active_count <= 1
        };
        if hand_ends {
            if state.stop_on_first_out {
                // Hand ends on the first seat out: rank remaining seats by
                // fewest cards left, breaking ties by lower seat index.
                let mut remaining: Vec<Seat> = all_seats()
                    .iter()
                    .copied()
                    .filter(|seat| active[seat_index(*seat)])
                    .collect();
                remaining.sort_by_key(|seat| (left[seat_index(*seat)], seat.0));
                finish_order.extend(remaining);
            } else if active_count == 1 {
                // Hand ends: append the last remaining seat, if any.
                let last = all_seats()
                    .iter()
                    .copied()
                    .find(|seat| active[seat_index(*seat)])
                    .expect("one active seat remains");
                finish_order.push(last);
            }
            for card in new_cards.cards_in(Zone::Trick) {
                new_cards.move_card(card, Zone::Trick, Zone::Discard)?;
            }
            new_state.phase = Phase::Done;
            new_state.finish_order = finish_order.clone();
            new_state.current_play = Vec::new();
            new_state.current_owner = None;
            new_state.passed = [false; SEATS as usize];
            events.push(Event::HandComplete {
                finish_order,
                cards_left: left,
            });
            return Ok(Transition {
                state: new_state,
                cards: new_cards,
                events,
            });
        }

        // Hand continues.
        let mut new_passed = state.passed;
        for (index, passed) in new_passed.iter_mut().enumerate() {
            *passed = *passed && active[index];
        }
        let eligible: [bool; SEATS as usize] = std::array::from_fn(|index| {
            active[index] && index != seat_index(seat) && !new_passed[index]
        });
        new_state.finish_order = finish_order;
        if !eligible.contains(&true) {
            // Every other active seat already passed: the lead resets.
            for card in new_cards.cards_in(Zone::Trick) {
                new_cards.move_card(card, Zone::Trick, Zone::Discard)?;
            }
            let leader = if active[seat_index(seat)] {
                seat
            } else {
                next_clockwise(seat, &active)
            };
            new_state.current_play = Vec::new();
            new_state.current_owner = None;
            new_state.passed = [false; SEATS as usize];
            new_state.turn = leader;
            events.push(Event::LeadReset { leader });
        } else {
            new_state.current_play = sorted_play;
            new_state.current_owner = Some(seat);
            new_state.passed = new_passed;
            new_state.turn = next_clockwise(seat, &eligible);
        }
        Ok(Transition {
            state: new_state,
            cards: new_cards,
            events,
        })
    }

    /// The `Pass` action of `spec/BigTwo.tla`.
    fn apply_pass(
        &self,
        state: &BigTwoState,
        cards: &HandCards,
        seat: Seat,
    ) -> Result<Transition<BigTwoState, Event>, BigTwoError> {
        match current_combination(state) {
            Some(Some(_)) => {}
            Some(None) => return Err(BigTwoError::CannotPassOnLead),
            None => return Err(BigTwoError::IllegalCombination),
        }
        let mut new_cards = cards.clone();
        let left = cards_left(&new_cards);
        let active: [bool; SEATS as usize] = std::array::from_fn(|index| left[index] > 0);
        // Checked above: a non-empty current play here has an owner.
        let owner = state.current_owner.ok_or(BigTwoError::IllegalCombination)?;

        let mut new_passed = state.passed;
        new_passed[seat_index(seat)] = true;
        let eligible: [bool; SEATS as usize] = std::array::from_fn(|index| {
            active[index] && index != seat_index(owner) && !new_passed[index]
        });
        let mut new_state = state.clone();
        let mut events = vec![Event::Passed { seat }];
        if !eligible.contains(&true) {
            // Everyone else active has passed: the lead resets.
            for card in new_cards.cards_in(Zone::Trick) {
                new_cards.move_card(card, Zone::Trick, Zone::Discard)?;
            }
            let leader = if active[seat_index(owner)] {
                owner
            } else {
                next_clockwise(owner, &active)
            };
            new_state.current_play = Vec::new();
            new_state.current_owner = None;
            new_state.passed = [false; SEATS as usize];
            new_state.turn = leader;
            events.push(Event::LeadReset { leader });
        } else {
            new_state.passed = new_passed;
            new_state.turn = next_clockwise(seat, &eligible);
        }
        Ok(Transition {
            state: new_state,
            cards: new_cards,
            events,
        })
    }
}

#[cfg(test)]
mod tests {
    use dekki_rules_core::DeterministicEntropy;
    use dekki_rules_core::commitment::Salt;

    use crate::combo::beats;

    use super::*;

    fn card(rank: Rank, suit: Suit) -> Card {
        Card::new(rank, suit)
    }

    /// Build a [`HandCards`] from a fixed deck order, dealt round-robin to
    /// the four seats (13 each), mirroring [`BigTwo::deal`] without the
    /// shuffle. `order` must hold 52 distinct cards.
    fn dealt_from_order(order: Vec<Card>) -> HandCards {
        let (mut cards, _) =
            HandCards::from_order(order, Salt([0u8; 32])).expect("valid deck order");
        for _ in 0..HAND_SIZE {
            for seat in all_seats() {
                cards.draw(Zone::Hand(seat)).expect("deck has cards left");
            }
        }
        cards
    }

    /// Deal explicit per-seat hands of exactly 13 cards each, in order.
    fn deal_hands(hands: [Vec<Card>; 4]) -> HandCards {
        assert!(hands.iter().all(|hand| hand.len() == HAND_SIZE));
        let mut order = Vec::with_capacity(52);
        let mut iters: Vec<_> = hands.iter().map(|hand| hand.iter()).collect();
        for _ in 0..HAND_SIZE {
            for iter in iters.iter_mut() {
                order.push(*iter.next().expect("thirteen cards per hand"));
            }
        }
        dealt_from_order(order)
    }

    /// Mid-hand cards: the given per-seat hands are in play; every other
    /// card is already played (in the Discard zone).
    fn hands_as_dealt(kept: [Vec<Card>; 4]) -> HandCards {
        let mut queues: Vec<std::collections::VecDeque<Card>> = kept
            .iter()
            .map(|hand| hand.iter().copied().collect())
            .collect();
        let kept_set: std::collections::BTreeSet<Card> = kept.iter().flatten().copied().collect();
        let mut rest: std::collections::VecDeque<Card> = Card::standard_deck()
            .into_iter()
            .filter(|card| !kept_set.contains(card))
            .collect();
        let mut order = Vec::with_capacity(52);
        for position in 0..52 {
            let seat = position % 4;
            if let Some(card) = queues[seat].pop_front() {
                order.push(card);
            } else {
                order.push(rest.pop_front().expect("rest has enough cards"));
            }
        }
        let mut cards = dealt_from_order(order);
        for card in Card::standard_deck() {
            if kept_set.contains(&card) {
                continue;
            }
            let zone = cards.zone_of(card).expect("card is dealt");
            if let Zone::Hand(_) = zone {
                cards
                    .move_card(card, zone, Zone::Discard)
                    .expect("move to discard");
            }
        }
        cards
    }

    /// Mid-hand cards like [`hands_as_dealt`], except `held_back` is
    /// never drawn: it stays in the Stock (`in_stock`), or is missing
    /// from the deck entirely. `move_card` refuses the Stock, so a
    /// restored undealt card is built by drawing around it.
    fn cards_with_held_back(kept: [Vec<Card>; 4], held_back: Card, in_stock: bool) -> HandCards {
        let mut order: Vec<Card> = Card::standard_deck()
            .into_iter()
            .filter(|card| *card != held_back)
            .collect();
        if in_stock {
            order.push(held_back);
        }
        let (mut cards, _) =
            HandCards::from_order(order.clone(), Salt([0u8; 32])).expect("valid deck order");
        for card in order {
            if card == held_back {
                break;
            }
            let zone = all_seats()
                .iter()
                .find(|seat| kept[seat_index(**seat)].contains(&card))
                .map_or(Zone::Discard, |seat| Zone::Hand(*seat));
            cards.draw(zone).expect("deck has cards left");
        }
        cards
    }

    /// The reduced 13-card deal from `spec/BigTwo.tla`, padded to a full
    /// 52-card deck with the lowest remaining cards so each seat holds 13.
    /// Seat 1: 3♦ 4♣ 5♥ 6♠ 7♦ (a straight containing 3♦); seat 2: 4♠ 5♠ 7♠
    /// 8♠ 9♠ (a flush); seat 3: 8♥ 8♣ (a pair); seat 4: 2♠.
    fn tla_deal() -> HandCards {
        let named: [Vec<Card>; 4] = [
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Four, Suit::Clubs),
                card(Rank::Five, Suit::Hearts),
                card(Rank::Six, Suit::Spades),
                card(Rank::Seven, Suit::Diamonds),
            ],
            vec![
                card(Rank::Four, Suit::Spades),
                card(Rank::Five, Suit::Spades),
                card(Rank::Seven, Suit::Spades),
                card(Rank::Eight, Suit::Spades),
                card(Rank::Nine, Suit::Spades),
            ],
            vec![
                card(Rank::Eight, Suit::Hearts),
                card(Rank::Eight, Suit::Clubs),
            ],
            vec![card(Rank::Two, Suit::Spades)],
        ];
        let used: std::collections::BTreeSet<Card> = named.iter().flatten().copied().collect();
        let mut padding: Vec<Card> = Card::standard_deck()
            .into_iter()
            .filter(|card| !used.contains(card))
            .collect();
        let mut hands: [Vec<Card>; 4] = named;
        for seat in all_seats() {
            while hands[seat_index(seat)].len() < HAND_SIZE {
                hands[seat_index(seat)].push(padding.remove(0));
            }
        }
        deal_hands(hands)
    }

    /// A deal where seat 1 holds exactly the 13 cards of the mockup hand
    /// (3♦ 3♣ 5♠ 6♠ 8♥ 8♠ 9♦ 10♥ J♦ Q♣ K♠ A♥ 2♣) and the other seats hold
    /// the remaining 39 cards round-robin.
    fn mockup_deal() -> HandCards {
        let seat1 = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Two, Suit::Clubs),
        ];
        let mut order: Vec<Card> = Vec::with_capacity(52);
        let mut rest: Vec<Card> = Card::standard_deck()
            .into_iter()
            .filter(|card| !seat1.contains(card))
            .collect();
        // Round-robin: seat 1's cards at positions 0, 4, 8, ...; the other
        // seats fill the gaps.
        let mut seat1_index = 0;
        for position in 0..52 {
            if position % 4 == 0 {
                order.push(seat1[seat1_index]);
                seat1_index += 1;
            } else {
                order.push(rest.remove(0));
            }
        }
        dealt_from_order(order)
    }

    fn initial_state(cards: &HandCards, opening: OpeningRule) -> BigTwoState {
        let leader = match opening {
            OpeningRule::ThreeOfDiamonds => all_seats()
                .iter()
                .copied()
                .find(|seat| cards_in(cards, *seat).contains(&opening_card()))
                .expect("3♦ is dealt"),
            OpeningRule::PreviousWinnerLeads(winner) => winner,
        };
        BigTwoState {
            opening,
            stop_on_first_out: false,
            turn: leader,
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: false,
        }
    }

    fn engine() -> BigTwo {
        BigTwo
    }

    #[test]
    fn deal_gives_thirteen_cards_and_three_of_diamonds_leads() {
        let module = engine();
        let mut entropy = DeterministicEntropy::new(7);
        let dealt = module
            .deal(&BigTwoConfig::default(), SEATS, &mut entropy)
            .expect("deal succeeds");
        let cards = &dealt.transition.cards;
        assert_eq!(cards_left(cards), [13, 13, 13, 13]);
        assert_eq!(
            dealt.transition.events,
            vec![Event::Dealt {
                leader: dealt.transition.state.turn()
            }]
        );
        let leader = dealt.transition.state.turn();
        assert!(cards_in(cards, leader).contains(&opening_card()));
        assert!(dealt.transition.state.opening_card_required());
        assert!(!module.is_complete(&dealt.transition.state));
    }

    #[test]
    fn deal_refuses_anything_but_four_seats() {
        let module = engine();
        let mut entropy = DeterministicEntropy::new(7);
        assert_eq!(
            module.deal(&BigTwoConfig::default(), 3, &mut entropy),
            Err(BigTwoError::SeatCount(3))
        );
    }

    #[test]
    fn deal_with_previous_winner_leads_that_seat() {
        let module = engine();
        let mut entropy = DeterministicEntropy::new(7);
        let config = BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
            ..BigTwoConfig::default()
        };
        let dealt = module
            .deal(&config, SEATS, &mut entropy)
            .expect("deal succeeds");
        assert_eq!(dealt.transition.state.turn(), Seat(3));
        assert!(!dealt.transition.state.opening_card_required());
    }

    #[test]
    fn deal_refuses_a_previous_winner_who_is_not_a_seat() {
        // `Seats == 1..4` and `turn \in Seats` in `spec/BigTwo.tla`: a
        // hand-built config naming a non-seat previous winner would deal
        // a hand nobody can act in, so the deal refuses it instead. The
        // run layer already keeps a bogus result from naming such a
        // leader; this pins the direct deal path the same way.
        let module = engine();
        for winner in [Seat(0), Seat(5), Seat(9)] {
            let mut entropy = DeterministicEntropy::new(7);
            let config = BigTwoConfig {
                opening: OpeningRule::PreviousWinnerLeads(winner),
                ..BigTwoConfig::default()
            };
            assert_eq!(
                module.deal(&config, SEATS, &mut entropy),
                Err(BigTwoError::SeatCount(winner.0)),
                "non-seat previous winner {winner:?}"
            );
        }
    }

    #[test]
    fn deal_three_diamonds_every_hand_overrides_the_previous_winner() {
        // `three_diamonds_every_hand` means 3♦ opens every hand instead
        // of the previous winner leading (`docs/rules/big-two.md`, and
        // `ThreeDiamondsOpens` in `spec/BigTwo.tla`): a config carrying
        // both the flag and a previous winner still deals a 3♦ opening,
        // and the named winner is not consulted at all.
        let module = engine();
        for winner in [Seat(3), Seat(9)] {
            let mut entropy = DeterministicEntropy::new(7);
            let config = BigTwoConfig {
                opening: OpeningRule::PreviousWinnerLeads(winner),
                three_diamonds_every_hand: true,
                ..BigTwoConfig::default()
            };
            let dealt = module
                .deal(&config, SEATS, &mut entropy)
                .expect("deal succeeds");
            let leader = dealt.transition.state.turn();
            assert!(
                cards_in(&dealt.transition.cards, leader).contains(&opening_card()),
                "3♦ holder leads over previous winner {winner:?}"
            );
            assert!(dealt.transition.state.opening_card_required());
        }
    }

    #[test]
    fn opening_play_must_contain_three_of_diamonds() {
        let module = engine();
        let cards = mockup_deal();
        let state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        assert_eq!(state.turn(), Seat(1));
        // A pair of 8s does not contain 3♦.
        let pair_of_8s = vec![
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ];
        assert_eq!(
            module.apply(&state, &cards, Seat(1), &Action::Play(pair_of_8s)),
            Err(BigTwoError::MissingOpeningCard)
        );
        // The pair of 3s does.
        let pair_of_3s = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
        ];
        let next = module
            .apply(&state, &cards, Seat(1), &Action::Play(pair_of_3s.clone()))
            .expect("opening pair of 3s is legal");
        assert!(!next.state.opening_card_required());
        assert_eq!(next.state.current_play(), pair_of_3s.as_slice());
        assert_eq!(next.state.turn(), Seat(2));
        assert_eq!(cards_left(&next.cards), [11, 13, 13, 13]);
    }

    #[test]
    fn passing_locks_out_and_lead_resets_to_last_player() {
        let module = engine();
        // Mid-hand cards: seat 1 holds the pair of 3s plus two singletons;
        // seats 1-3 hold three singletons each with no pair, so none of
        // them can answer a pair. (Their other cards were already played.)
        let cards = hands_as_dealt([
            vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Five, Suit::Spades),
                card(Rank::Six, Suit::Spades),
            ],
            vec![
                card(Rank::Four, Suit::Diamonds),
                card(Rank::Six, Suit::Clubs),
                card(Rank::Nine, Suit::Hearts),
            ],
            vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Seven, Suit::Clubs),
                card(Rank::Ten, Suit::Hearts),
            ],
            vec![
                card(Rank::Eight, Suit::Diamonds),
                card(Rank::Jack, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ],
        ]);
        // Mid-hand, so the opening play is already done and seat 1 is
        // on a fresh lead (a pending opening only ever sits over the
        // pristine 13-card deal).
        let mut state = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        state.opening_done = true;
        // Seat 1 leads the pair of 3s.
        let first = module
            .apply(
                &state,
                &cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                ]),
            )
            .expect("seat 1 leads the pair of 3s");
        // Seats 1, 2 and 3 hold no pair, so each can only pass.
        let mut state = first.state;
        let mut cards = first.cards;
        for seat in [Seat(2), Seat(3), Seat(4)] {
            assert_eq!(state.turn(), seat);
            let legal = module.legal_actions(&state, &cards, seat);
            assert_eq!(legal, vec![Action::Pass], "seat {seat:?} can only pass");
            let next = module
                .apply(&state, &cards, seat, &Action::Pass)
                .expect("pass succeeds");
            state = next.state;
            cards = next.cards;
        }
        // All three passed: the lead reset to seat 1, the last player.
        assert_eq!(state.turn(), Seat(1));
        assert!(state.current_play().is_empty());
        assert_eq!(state.current_owner(), None);
        assert!(!state.has_passed(Seat(2)));
        // Seat 1 may now lead anything, including a pass-free fresh lead.
        assert_eq!(
            module.apply(&state, &cards, Seat(1), &Action::Pass),
            Err(BigTwoError::CannotPassOnLead)
        );
    }

    #[test]
    fn following_must_beat_with_the_same_count() {
        let module = engine();
        let cards = mockup_deal();
        let state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        let first = module
            .apply(
                &state,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Diamonds)]),
            )
            .expect("opening single 3♦");
        let state = first.state;
        let cards = first.cards;
        // Seat 2's lowest single cannot beat 3♦... it can: any higher single
        // beats it. A single 2♣ would, but a pair may not answer a single.
        let pair = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Three, Suit::Spades),
        ];
        let pair_in_hand = pair
            .iter()
            .all(|card| cards_in(&cards, Seat(2)).contains(card));
        if pair_in_hand {
            assert_eq!(
                module.apply(&state, &cards, Seat(2), &Action::Play(pair)),
                Err(BigTwoError::WrongCardCount)
            );
        }
        // Playing a card the seat does not hold is refused.
        assert_eq!(
            module.apply(
                &state,
                &cards,
                Seat(2),
                &Action::Play(vec![card(Rank::Three, Suit::Diamonds)])
            ),
            Err(BigTwoError::CardNotInHand(card(
                Rank::Three,
                Suit::Diamonds
            )))
        );
        // A 4-card play is illegal, whatever the cards are: take four
        // cards seat 2 actually holds.
        let hand1 = cards_in(&cards, Seat(2));
        let four: Vec<Card> = hand1.iter().take(4).copied().collect();
        assert_eq!(four.len(), 4);
        assert_eq!(
            module.apply(&state, &cards, Seat(2), &Action::Play(four)),
            Err(BigTwoError::IllegalCombination)
        );
    }

    #[test]
    fn legal_actions_cover_lead_follow_and_pass() {
        let module = engine();
        let cards = mockup_deal();
        let state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        // On the opening lead only combinations containing 3♦ are legal.
        let lead = module.legal_actions(&state, &cards, Seat(1));
        assert!(!lead.is_empty());
        assert!(lead.iter().all(|action| match action {
            Action::Play(play) => play.contains(&opening_card()),
            Action::Pass => false,
        }));
        assert!(lead.contains(&Action::Play(vec![card(Rank::Three, Suit::Diamonds)])));
        assert!(lead.contains(&Action::Play(vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
        ])));
        // Nobody else may act out of turn.
        assert!(module.legal_actions(&state, &cards, Seat(2)).is_empty());
        // After the opening single 3♦, seat 2 may play any higher single or
        // pass, and nothing else.
        let first = module
            .apply(
                &state,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Diamonds)]),
            )
            .expect("opening single");
        let follow = module.legal_actions(&first.state, &first.cards, Seat(2));
        assert!(follow.contains(&Action::Pass));
        assert!(follow.iter().all(|action| match action {
            Action::Play(play) =>
                play.len() == 1 && beats(play, &[card(Rank::Three, Suit::Diamonds)]),
            Action::Pass => true,
        }));
        // The number of beating singles equals the number of cards in seat
        // 1's hand above 3♦.
        let hand1 = cards_in(&first.cards, Seat(2));
        let expected = hand1
            .iter()
            .filter(|card| card_key(**card) > card_key(opening_card()))
            .count();
        assert_eq!(
            follow
                .iter()
                .filter(|action| matches!(action, Action::Play(_)))
                .count(),
            expected
        );
    }

    #[test]
    fn automatic_action_is_the_lowest_legal_play_or_pass() {
        let module = engine();
        let cards = mockup_deal();
        let state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        // Fresh lead: the lowest single card, 3♦.
        assert_eq!(
            module.automatic_action(&state, &cards, Seat(1)),
            Some(Action::Play(vec![card(Rank::Three, Suit::Diamonds)]))
        );
        // Following a single 3♦: the lowest beating single in seat 2's hand.
        let first = module
            .apply(
                &state,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Diamonds)]),
            )
            .expect("opening single");
        let hand1 = cards_in(&first.cards, Seat(2));
        let lowest = hand1
            .iter()
            .copied()
            .filter(|card| card_key(*card) > card_key(opening_card()))
            .min_by_key(|card| card_key(*card))
            .expect("seat 2 has a beating single");
        assert_eq!(
            module.automatic_action(&first.state, &first.cards, Seat(2)),
            Some(Action::Play(vec![lowest]))
        );
        // Out of turn: no automatic action.
        assert_eq!(module.automatic_action(&state, &cards, Seat(2)), None);
    }

    #[test]
    fn automatic_action_five_card_follow_is_the_lowest_beating_combination() {
        // docs/rules/big-two.md: on a timeout the table plays "the lowest
        // legal combination that beats the current one when following".
        // Combination order is category first (straight < flush), so
        // following a 10-J-Q-K-A straight whose high card is A♦, the
        // A♠-high straight is a lower beating play than any flush — even
        // a low flush whose highest card (8♦) is far below A♠. Ordering
        // five-card plays by their highest card instead would spend the
        // flush, the stronger combination.
        let module = engine();
        let straight = vec![
            card(Rank::Ten, Suit::Spades),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Spades),
        ];
        let flush = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Eight, Suit::Diamonds),
        ];
        let current = vec![
            card(Rank::Ten, Suit::Diamonds),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Hearts),
            card(Rank::Ace, Suit::Diamonds),
        ];
        assert!(beats(&straight, &current));
        assert!(beats(&flush, &current));
        assert!(beats(&flush, &straight), "flush is the stronger play");

        let mut seat1 = straight.clone();
        seat1.extend(flush.iter().copied());
        let mut cards = hands_as_dealt([
            vec![card(Rank::Two, Suit::Clubs)],
            seat1,
            vec![card(Rank::Two, Suit::Hearts)],
            vec![card(Rank::Two, Suit::Spades)],
        ]);
        for card in &current {
            cards
                .move_card(*card, Zone::Discard, Zone::Trick)
                .expect("current play starts in the discard");
        }
        let state = BigTwoState {
            // A later hand: the previous winner led, so 3♦ can still be in a hand.
            opening: OpeningRule::PreviousWinnerLeads(Seat(1)),
            stop_on_first_out: false,
            turn: Seat(2),
            current_play: current,
            current_owner: Some(Seat(1)),
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: true,
        };
        assert_eq!(
            module.automatic_action(&state, &cards, Seat(2)),
            Some(Action::Play(straight))
        );
    }

    #[test]
    fn automatic_action_equal_strength_plays_spend_the_lower_cards() {
        // A full house's pair and a four's kicker do not affect
        // strength (docs/rules/big-two.md), so when several
        // equal-strength plays beat the current combination, the
        // timeout fallback spends the lower pair or kicker rather
        // than whichever play enumeration happens to reach first.
        let module = engine();

        // Following a flush, seat 2 can answer with 3s full of 4s or
        // 3s full of 5s. Both beat the flush and tie each other; the
        // fallback plays the lower pair.
        let house = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
        ];
        let mut seat1 = house.clone();
        seat1.extend([
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
        ]);
        let mut cards = hands_as_dealt([
            vec![card(Rank::Two, Suit::Clubs)],
            seat1,
            vec![card(Rank::Two, Suit::Hearts)],
            vec![card(Rank::Two, Suit::Spades)],
        ]);
        let flush = [
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Jack, Suit::Spades),
            card(Rank::King, Suit::Spades),
        ];
        for card in flush {
            cards
                .move_card(card, Zone::Discard, Zone::Trick)
                .expect("current play starts in the discard");
        }
        let state = BigTwoState {
            // A later hand: the previous winner led, so 3♦ can still be in a hand.
            opening: OpeningRule::PreviousWinnerLeads(Seat(1)),
            stop_on_first_out: false,
            turn: Seat(2),
            current_play: flush.to_vec(),
            current_owner: Some(Seat(1)),
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: true,
        };
        assert_eq!(
            module.automatic_action(&state, &cards, Seat(2)),
            Some(Action::Play(house))
        );

        // Following a full house, seat 2 can answer with four 3s and
        // either kicker. The fallback spends the lower kicker.
        let four = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
        ];
        let mut seat1 = four.clone();
        seat1.push(card(Rank::Five, Suit::Diamonds));
        let mut cards = hands_as_dealt([
            vec![card(Rank::Two, Suit::Clubs)],
            seat1,
            vec![card(Rank::Two, Suit::Hearts)],
            vec![card(Rank::Two, Suit::Spades)],
        ]);
        let house = [
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Eight, Suit::Clubs),
        ];
        for card in house {
            cards
                .move_card(card, Zone::Discard, Zone::Trick)
                .expect("current play starts in the discard");
        }
        let state = BigTwoState {
            current_play: house.to_vec(),
            ..state
        };
        assert_eq!(
            module.automatic_action(&state, &cards, Seat(2)),
            Some(Action::Play(four))
        );
    }

    #[test]
    fn finishing_order_is_a_permutation_and_hand_ends() {
        let module = engine();
        let cards = mockup_deal();
        let mut state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        let mut cards = cards;
        // Play a full hand with the automatic action until it completes.
        // The automatic action is always legal, so this terminates.
        for _ in 0..200 {
            if state.is_complete() {
                break;
            }
            let seat = state.turn();
            let action = module
                .automatic_action(&state, &cards, seat)
                .expect("a seat to act always has an automatic action");
            let next = module
                .apply(&state, &cards, seat, &action)
                .expect("automatic action is legal");
            state = next.state;
            cards = next.cards;
        }
        assert!(state.is_complete());
        assert_eq!(state.finish_order().len(), 4);
        let mut order: Vec<u8> = state.finish_order().iter().map(|seat| seat.0).collect();
        order.sort_unstable();
        assert_eq!(order, vec![1, 2, 3, 4]);
        // The last finisher still holds cards; the first three hold none.
        let left = cards_left(&cards);
        assert_eq!(left[seat_index(state.finish_order()[0])], 0);
        assert_eq!(left[seat_index(state.finish_order()[1])], 0);
        assert_eq!(left[seat_index(state.finish_order()[2])], 0);
        assert!(left[seat_index(state.finish_order()[3])] > 0);
        let result = hand_result(&state, &cards).expect("hand is complete");
        assert_eq!(result.finish_order, state.finish_order().to_vec());
        assert_eq!(result.cards_left, left);
        assert_eq!(
            tally_wins(std::slice::from_ref(&result))[seat_index(result.winner().expect("winner"))],
            1
        );
        // No further actions once complete.
        assert!(
            module
                .legal_actions(&state, &cards, state.turn())
                .is_empty()
        );
        assert_eq!(
            module.apply(&state, &cards, state.turn(), &Action::Pass),
            Err(BigTwoError::HandComplete)
        );
    }

    #[test]
    fn lead_resets_to_last_player_after_a_flush() {
        let module = engine();
        let cards = tla_deal();
        let state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        assert_eq!(state.turn(), Seat(1));
        // Seat 1 opens with the 5-card straight containing 3♦.
        let straight = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let first = module
            .apply(&state, &cards, Seat(1), &Action::Play(straight))
            .expect("opening straight");
        // Seat 2 beats it with its flush; seats 3, 4 and 1 cannot beat a
        // flush, so they pass; the lead resets to seat 2.
        let second = module
            .apply(
                &first.state,
                &first.cards,
                Seat(2),
                &Action::Play(vec![
                    card(Rank::Four, Suit::Spades),
                    card(Rank::Five, Suit::Spades),
                    card(Rank::Seven, Suit::Spades),
                    card(Rank::Eight, Suit::Spades),
                    card(Rank::Nine, Suit::Spades),
                ]),
            )
            .expect("seat 2 flush beats the straight");
        let mut state = second.state;
        let mut cards = second.cards;
        for seat in [Seat(3), Seat(4), Seat(1)] {
            assert_eq!(state.turn(), seat, "turn should reach {seat:?}");
            let next = module
                .apply(&state, &cards, seat, &Action::Pass)
                .expect("pass succeeds");
            state = next.state;
            cards = next.cards;
        }
        // Everyone passed on seat 2's flush: the lead resets to seat 2.
        assert_eq!(state.turn(), Seat(2));
        assert!(state.current_play().is_empty());
    }

    #[test]
    fn lead_passes_to_next_active_seat_when_last_player_goes_out() {
        let module = engine();
        // Mid-hand state: seat 1 holds only 2♠ (its other 12 cards were
        // already played), the opening is done, and the lead has just reset
        // to seat 1. Seat 1 plays 2♠ and goes out; nobody can beat 2♠, so
        // all three pass and the fresh lead goes to the next active seat
        // clockwise from seat 1 — seat 2.
        let mut cards = mockup_deal();
        // Move every card out of seat 1's hand except one 2, then move 2♠
        // in from whichever seat holds it.
        let holder = all_seats()
            .iter()
            .copied()
            .find(|seat| cards_in(&cards, *seat).contains(&card(Rank::Two, Suit::Spades)))
            .expect("2♠ is dealt");
        for card in cards_in(&cards, Seat(1)) {
            cards
                .move_card(card, Zone::Hand(Seat(1)), Zone::Discard)
                .expect("card is in seat 1's hand");
        }
        cards
            .move_card(
                card(Rank::Two, Suit::Spades),
                Zone::Hand(holder),
                Zone::Hand(Seat(1)),
            )
            .expect("2♠ is in its holder's hand");
        assert_eq!(
            cards_in(&cards, Seat(1)),
            vec![card(Rank::Two, Suit::Spades)]
        );
        let state = BigTwoState {
            opening: OpeningRule::ThreeOfDiamonds,
            stop_on_first_out: false,
            turn: Seat(1),
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: true,
        };
        let first = module
            .apply(
                &state,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Two, Suit::Spades)]),
            )
            .expect("last card plays");
        assert_eq!(first.state.finish_order(), &[Seat(1)]);
        let mut state = first.state;
        let mut cards = first.cards;
        for seat in [Seat(2), Seat(3), Seat(4)] {
            assert_eq!(state.turn(), seat, "turn should reach {seat:?}");
            assert_eq!(
                module.legal_actions(&state, &cards, seat),
                vec![Action::Pass],
                "nothing beats 2♠"
            );
            let next = module
                .apply(&state, &cards, seat, &Action::Pass)
                .expect("pass succeeds");
            state = next.state;
            cards = next.cards;
        }
        // The last player went out, so the fresh lead passes to the next
        // active seat clockwise from seat 1: seat 2.
        assert_eq!(state.turn(), Seat(2));
        assert!(state.current_play().is_empty());
        assert_eq!(state.finish_order(), &[Seat(1)]);
    }

    #[test]
    fn stop_on_first_out_ends_immediately_and_ranks_remaining_by_cards_left() {
        let module = engine();
        // Trim a full deal down to the TLA+ hand sizes:
        //   Seat 1: 5 cards (contains 3D)
        //   Seat 2: 5 cards
        //   Seat 3: 2 cards
        //   Seat 4: 1 card  (2S)
        // Seat 1 leads 3D; seats 2 and 3 pass; seat 4 plays 2S and goes out.
        // With stop_on_first_out=true, the hand stops immediately:
        //   1st: Seat 4 (0 cards)
        //   2nd: Seat 3 (2 cards)
        //   3rd: Seat 1 (4 cards)
        //   4th: Seat 2 (5 cards)
        let mut cards = tla_deal();
        for (seat, keep, must_keep) in [
            (Seat(1), 5, Some(card(Rank::Three, Suit::Diamonds))),
            (Seat(2), 5, None),
            (Seat(3), 2, None),
            (Seat(4), 1, Some(card(Rank::Two, Suit::Spades))),
        ] {
            let hand = cards_in(&cards, seat);
            let to_drop = hand.len() - keep;
            for c in hand
                .into_iter()
                .filter(|c| Some(*c) != must_keep)
                .take(to_drop)
            {
                cards
                    .move_card(c, Zone::Hand(seat), Zone::Discard)
                    .expect("discard padding");
            }
        }
        assert_eq!(cards_left(&cards), [5, 5, 2, 1]);
        // The trimmed hands are a mid-hand state, so the opening play
        // is already done and seat 1 is on a fresh lead (a pending
        // opening only ever sits over the pristine 13-card deal).
        let mut state = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        state.stop_on_first_out = true;
        state.opening_done = true;

        let t1 = module
            .apply(
                &state,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Diamonds)]),
            )
            .expect("seat 1 leads 3D");
        assert!(!t1.state.is_complete());
        let t2 = module
            .apply(&t1.state, &t1.cards, Seat(2), &Action::Pass)
            .expect("seat 2 passes");
        let t3 = module
            .apply(&t2.state, &t2.cards, Seat(3), &Action::Pass)
            .expect("seat 3 passes");
        let t4 = module
            .apply(
                &t3.state,
                &t3.cards,
                Seat(4),
                &Action::Play(vec![card(Rank::Two, Suit::Spades)]),
            )
            .expect("seat 4 plays 2S and goes out");

        assert!(t4.state.is_complete());
        assert_eq!(
            t4.state.finish_order(),
            &[Seat(4), Seat(3), Seat(1), Seat(2)]
        );
        let result = hand_result(&t4.state, &t4.cards).expect("hand complete");
        assert_eq!(result.winner(), Some(Seat(4)));
        assert_eq!(result.cards_left, [4, 5, 2, 0]);
        assert!(t4.state.current_play().is_empty());
    }

    #[test]
    fn stop_on_first_out_breaks_cards_left_ties_by_seat_order() {
        let module = engine();
        // Give seats 2 and 3 equal card counts (2 each), seat 1 holds 5 cards,
        // and seat 4 holds 1 card (2S). When seat 4 goes out, Seat 2 precedes
        // Seat 3 (lower seat index breaks the 2-card tie).
        let mut cards = tla_deal();
        for (seat, keep, must_keep) in [
            (Seat(1), 5, None),
            (Seat(2), 2, None),
            (Seat(3), 2, None),
            (Seat(4), 1, Some(card(Rank::Two, Suit::Spades))),
        ] {
            let hand = cards_in(&cards, seat);
            let to_drop = hand.len() - keep;
            for c in hand
                .into_iter()
                .filter(|c| Some(*c) != must_keep)
                .take(to_drop)
            {
                cards
                    .move_card(c, Zone::Hand(seat), Zone::Discard)
                    .expect("discard padding");
            }
        }
        assert_eq!(cards_left(&cards), [5, 2, 2, 1]);
        // The trimmed hands are a mid-hand state, so the opening play
        // is already done and seat 4 is on a fresh lead (a pending
        // opening only ever sits over the pristine 13-card deal).
        let state = BigTwoState {
            opening: OpeningRule::PreviousWinnerLeads(Seat(4)),
            stop_on_first_out: true,
            turn: Seat(4),
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: true,
        };
        let done = module
            .apply(
                &state,
                &cards,
                Seat(4),
                &Action::Play(vec![card(Rank::Two, Suit::Spades)]),
            )
            .expect("seat 4 goes out immediately");
        assert!(done.state.is_complete());
        assert_eq!(
            done.state.finish_order(),
            &[Seat(4), Seat(2), Seat(3), Seat(1)]
        );
    }

    #[test]
    fn view_shows_table_and_pattern_groups() {
        let module = engine();
        let cards = mockup_deal();
        let state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        let view = state.view(&cards, Seat(1));
        assert_eq!(view.turn, Seat(1));
        assert!(view.current_play.is_empty());
        assert_eq!(view.cards_left, [13, 13, 13, 13]);
        assert!(!view.hand_complete);
        assert!(view.opening_card_required);
        assert_eq!(view.pattern_groups.len(), 5);
        let _ = module;
    }

    #[test]
    fn illegal_or_ownerless_current_play_refuses_instead_of_panicking() {
        // A restored state (the state is serde-deserialized) can carry a
        // current play `apply` would never have accepted: four cards is
        // not a combination, and a play with no owner cannot reset the
        // lead. Every entry point must refuse, not panic.
        let module = engine();
        let cards = mockup_deal();
        let base = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        let turn = base.turn();
        let hand = cards_in(&cards, turn);
        for (current_play, current_owner) in [
            // Illegal combination, with an owner.
            (hand[..4].to_vec(), Some(Seat(2))),
            // Legal combination, but no owner.
            (vec![card(Rank::Three, Suit::Diamonds)], None),
            // Duplicate cards are not a combination either.
            (
                vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Diamonds),
                ],
                Some(Seat(2)),
            ),
        ] {
            let mut state = base.clone();
            state.current_play = current_play;
            state.current_owner = current_owner;
            state.opening_done = true;
            assert!(
                module.legal_actions(&state, &cards, turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Play(vec![hand[0]]))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination)
            );
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination)
            );
        }
    }

    #[test]
    fn invalid_finish_order_yields_no_result_and_no_win() {
        // A restored state (the state is serde-deserialized) can claim the
        // hand is done with a finish order no legal hand could produce:
        // the rules and the model require a permutation of the four seats.
        // Scoring must refuse it instead of naming a bogus winner (who
        // would lead the next hand) or panicking in `tally_wins` on a
        // hand-built result whose winner is not a seat at all.
        let cards = mockup_deal();
        let base = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        for finish_order in [
            // A seat that does not exist.
            vec![Seat(9), Seat(1), Seat(2), Seat(3)],
            // A duplicated seat, so one seat never finished.
            vec![Seat(1), Seat(1), Seat(2), Seat(3)],
            // Done, but short of a full order.
            vec![Seat(1), Seat(2), Seat(3)],
            // Done with nobody finished.
            Vec::new(),
        ] {
            let mut state = base.clone();
            state.phase = Phase::Done;
            state.finish_order = finish_order;
            assert_eq!(hand_result(&state, &cards), None, "no result for {state:?}");
        }
        // A genuine permutation over a deal nobody played out of does
        // not score either: the first three finishers still hold all
        // 13 cards (see the completed-state test below).
        let mut state = base;
        state.phase = Phase::Done;
        state.finish_order = vec![Seat(3), Seat(1), Seat(4), Seat(2)];
        assert_eq!(hand_result(&state, &cards), None);
        let result = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        assert_eq!(result.winner(), Some(Seat(3)));
        assert_eq!(tally_wins(std::slice::from_ref(&result)), [0, 0, 1, 0]);
        // A hand-built result naming a non-seat winner counts for nobody.
        let bogus = HandResult {
            finish_order: vec![Seat(9), Seat(1), Seat(2), Seat(3)],
            cards_left: [0; SEATS as usize],
        };
        assert_eq!(tally_wins(&[bogus, result]), [0, 0, 1, 0]);
    }

    #[test]
    fn position_reports_the_validated_finishing_order_for_both_endings() {
        // Standard ending: seats 3, 1, 4 went out in that order and
        // seat 2 is last still holding cards.
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        // Stop-on-first-out: seat 2 went out and the rest are ranked
        // by fewest cards left (seat 4, then seat 1, then seat 3).
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 9, 2],
        };
        for (result, expected) in [
            (&standard, [(3, 1), (1, 2), (4, 3), (2, 4)]),
            (&stop_on_first_out, [(2, 1), (4, 2), (1, 3), (3, 4)]),
        ] {
            for (seat, position) in expected {
                assert_eq!(result.position(Seat(seat)), Some(position), "{result:?}");
            }
            // Position 1 is exactly the winner, and only the winner
            // counts in the standings.
            let winner = result.winner().expect("a genuine result has a winner");
            assert_eq!(result.position(winner), Some(1));
            assert_eq!(
                tally_wins(std::slice::from_ref(result))[seat_index(winner)],
                1
            );
            // A seat that does not exist has no position.
            for non_seat in [Seat(0), Seat(5), Seat(9)] {
                assert_eq!(result.position(non_seat), None, "{result:?}");
            }
        }
    }

    #[test]
    fn position_rejects_hand_built_divergences() {
        // Results no legal hand could produce report no position for
        // any seat, matching winner() naming nobody and tally_wins
        // counting nobody, even when the raw finish_order lists the
        // seat.
        for bogus in [
            // A duplicated seat, so one seat never finished.
            HandResult {
                finish_order: vec![Seat(1), Seat(1), Seat(2), Seat(3)],
                cards_left: [0, 0, 0, 4],
            },
            // Short of a full order, and empty.
            HandResult {
                finish_order: vec![Seat(1), Seat(2), Seat(3)],
                cards_left: [0, 0, 0, 4],
            },
            HandResult {
                finish_order: Vec::new(),
                cards_left: [0; SEATS as usize],
            },
            // A seat that does not exist.
            HandResult {
                finish_order: vec![Seat(9), Seat(1), Seat(2), Seat(3)],
                cards_left: [0; SEATS as usize],
            },
            // Cards left matching neither ending: the last seat also
            // emptied its hand.
            HandResult {
                finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                cards_left: [0, 0, 0, 0],
            },
            // More cards left than the seat was dealt.
            HandResult {
                finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                cards_left: [0, 14, 0, 0],
            },
            // Stop-on-first-out shape, but the remaining seats are
            // not ranked by fewest cards left.
            HandResult {
                finish_order: vec![Seat(2), Seat(1), Seat(4), Seat(3)],
                cards_left: [5, 0, 9, 2],
            },
        ] {
            assert_eq!(bogus.winner(), None, "{bogus:?}");
            assert_eq!(
                tally_wins(std::slice::from_ref(&bogus)),
                [0; SEATS as usize]
            );
            for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                assert_eq!(bogus.position(seat), None, "{bogus:?}");
            }
        }
    }

    #[test]
    fn cards_left_for_reports_the_validated_counts_for_both_endings() {
        // The same two genuine results as the position test:
        // standard (seats 3, 1, 4 out, seat 2 last holding cards)
        // and stop-on-first-out (seat 2 out, the rest ranked by
        // fewest cards left).
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 9, 2],
        };
        for result in [&standard, &stop_on_first_out] {
            for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                assert_eq!(
                    result.cards_left_for(seat),
                    Some(result.cards_left[seat_index(seat)]),
                    "{result:?}"
                );
                // Every seat with a count also has a position, and
                // the winner is exactly a seat holding no cards in
                // first place.
                assert!(result.position(seat).is_some(), "{result:?}");
            }
            let winner = result.winner().expect("a genuine result has a winner");
            assert_eq!(result.cards_left_for(winner), Some(0), "{result:?}");
            // A seat that does not exist has no count (indexing the
            // public array by seat.0 - 1 would panic for Seat(0)).
            for non_seat in [Seat(0), Seat(5), Seat(9)] {
                assert_eq!(result.cards_left_for(non_seat), None, "{result:?}");
            }
        }
        // Standard ending: only the last seat still holds cards.
        for seat in [Seat(3), Seat(1), Seat(4)] {
            assert_eq!(standard.cards_left_for(seat), Some(0));
        }
        assert_eq!(standard.cards_left_for(Seat(2)), Some(4));
        // Stop-on-first-out: counts rise with finishing position.
        let mut by_position: Vec<(u8, u8)> = [Seat(1), Seat(2), Seat(3), Seat(4)]
            .iter()
            .map(|seat| {
                (
                    stop_on_first_out.position(*seat).expect("genuine"),
                    stop_on_first_out.cards_left_for(*seat).expect("genuine"),
                )
            })
            .collect();
        by_position.sort_unstable();
        assert_eq!(by_position, [(1, 0), (2, 2), (3, 5), (4, 9)]);
    }

    #[test]
    fn cards_left_for_rejects_hand_built_divergences() {
        // Results no legal hand could produce report no count for
        // any seat, matching winner()/position(), even when the raw
        // cards_left array holds a plausible count for the seat.
        for bogus in [
            // A duplicated seat, so one seat never finished.
            HandResult {
                finish_order: vec![Seat(1), Seat(1), Seat(2), Seat(3)],
                cards_left: [0, 0, 0, 4],
            },
            // Short of a full order, and empty.
            HandResult {
                finish_order: vec![Seat(1), Seat(2), Seat(3)],
                cards_left: [0, 0, 0, 4],
            },
            HandResult {
                finish_order: Vec::new(),
                cards_left: [0; SEATS as usize],
            },
            // A seat that does not exist.
            HandResult {
                finish_order: vec![Seat(9), Seat(1), Seat(2), Seat(3)],
                cards_left: [0; SEATS as usize],
            },
            // Cards left matching neither ending: the last seat also
            // emptied its hand.
            HandResult {
                finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                cards_left: [0, 0, 0, 0],
            },
            // More cards left than the seat was dealt.
            HandResult {
                finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                cards_left: [0, 14, 0, 0],
            },
            // Stop-on-first-out shape, but the remaining seats are
            // not ranked by fewest cards left.
            HandResult {
                finish_order: vec![Seat(2), Seat(1), Seat(4), Seat(3)],
                cards_left: [5, 0, 9, 2],
            },
        ] {
            assert_eq!(bogus.winner(), None, "{bogus:?}");
            for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                assert_eq!(bogus.position(seat), None, "{bogus:?}");
                assert_eq!(bogus.cards_left_for(seat), None, "{bogus:?}");
            }
        }
    }

    #[test]
    fn finisher_at_reports_the_validated_order_for_both_endings() {
        // The same two genuine results as the position and
        // cards-left tests: standard (seats 3, 1, 4 out, seat 2
        // last) and stop-on-first-out (seat 2 out, the rest ranked
        // by fewest cards left).
        let standard = HandResult {
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            cards_left: [0, 4, 0, 0],
        };
        let stop_on_first_out = HandResult {
            finish_order: vec![Seat(2), Seat(4), Seat(1), Seat(3)],
            cards_left: [5, 0, 9, 2],
        };
        for result in [&standard, &stop_on_first_out] {
            // Position 1 is the winner, and finisher_at inverts
            // position() for every seat.
            assert_eq!(result.finisher_at(1), result.winner(), "{result:?}");
            for position in 1..=SEATS {
                let seat = result
                    .finisher_at(position)
                    .expect("a genuine result has a finisher per position");
                assert_eq!(result.position(seat), Some(position), "{result:?}");
                assert_eq!(
                    result.finish_order[usize::from(position - 1)],
                    seat,
                    "{result:?}"
                );
            }
            // Positions that do not exist have no finisher (indexing
            // the public order by position - 1 would panic for 0).
            for non_position in [0, 5, 9, u8::MAX] {
                assert_eq!(result.finisher_at(non_position), None, "{result:?}");
            }
        }
        assert_eq!(standard.finisher_at(4), Some(Seat(2)));
        assert_eq!(stop_on_first_out.finisher_at(4), Some(Seat(3)));
    }

    #[test]
    fn finisher_at_rejects_hand_built_divergences() {
        // Results no legal hand could produce report no finisher
        // for any position, matching winner()/position(), even
        // when the raw finish_order names a seat there.
        for bogus in [
            // A duplicated seat, so one seat never finished.
            HandResult {
                finish_order: vec![Seat(1), Seat(1), Seat(2), Seat(3)],
                cards_left: [0, 0, 0, 4],
            },
            // Short of a full order, and empty.
            HandResult {
                finish_order: vec![Seat(1), Seat(2), Seat(3)],
                cards_left: [0, 0, 0, 4],
            },
            HandResult {
                finish_order: Vec::new(),
                cards_left: [0; SEATS as usize],
            },
            // A seat that does not exist.
            HandResult {
                finish_order: vec![Seat(9), Seat(1), Seat(2), Seat(3)],
                cards_left: [0; SEATS as usize],
            },
            // Cards left matching neither ending: the last seat also
            // emptied its hand.
            HandResult {
                finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                cards_left: [0, 0, 0, 0],
            },
            // More cards left than the seat was dealt.
            HandResult {
                finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
                cards_left: [0, 14, 0, 0],
            },
            // Stop-on-first-out shape, but the remaining seats are
            // not ranked by fewest cards left.
            HandResult {
                finish_order: vec![Seat(2), Seat(1), Seat(4), Seat(3)],
                cards_left: [5, 0, 9, 2],
            },
        ] {
            assert_eq!(bogus.winner(), None, "{bogus:?}");
            for position in 1..=SEATS {
                assert_eq!(bogus.finisher_at(position), None, "{bogus:?}");
            }
        }
    }

    #[test]
    fn restored_completed_state_breaking_done_invariants_yields_no_result() {
        // The `phase = "done"` branch of `FinishingOrderValid` and the
        // hand-ending branch of `Play` in `spec/BigTwo.tla`: a completed
        // hand has a cleared table and cards left matching how it ended.
        // A restored state claiming completion without those invariants
        // would otherwise score, count a win, and name the next hand's
        // leader from a finish order no legal hand produced.
        // Default game: seats 3, 1, 4 went out in that order; seat 2 is
        // last with two cards, and seat 4's play ended the hand.
        let cards = hands_as_dealt([
            Vec::new(),
            vec![
                card(Rank::Four, Suit::Diamonds),
                card(Rank::Five, Suit::Diamonds),
            ],
            Vec::new(),
            Vec::new(),
        ]);
        let base = BigTwoState {
            opening: OpeningRule::ThreeOfDiamonds,
            stop_on_first_out: false,
            turn: Seat(4),
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order: vec![Seat(3), Seat(1), Seat(4), Seat(2)],
            phase: Phase::Done,
            opening_done: true,
        };
        let result = hand_result(&base, &cards).expect("a legal completed hand scores");
        assert_eq!(result.winner(), Some(Seat(3)));
        assert_eq!(result.cards_left, [0, 2, 0, 0]);

        let mut cases: Vec<(BigTwoState, HandCards)> = Vec::new();
        // The previous winner who was to lead finishes last still
        // holding all 13 cards: the opening combination came out of
        // the leader's hand, so this hand was never opened by them.
        let mut state = base.clone();
        state.opening = OpeningRule::PreviousWinnerLeads(Seat(2));
        cases.push((
            state,
            hands_as_dealt([
                Vec::new(),
                Card::standard_deck()[..HAND_SIZE].to_vec(),
                Vec::new(),
                Vec::new(),
            ]),
        ));
        // The last seat also emptied its hand: nobody is fourth.
        cases.push((
            base.clone(),
            hands_as_dealt([Vec::new(), Vec::new(), Vec::new(), Vec::new()]),
        ));
        // A finisher still holds cards.
        cases.push((
            base.clone(),
            hands_as_dealt([
                vec![card(Rank::Four, Suit::Diamonds)],
                vec![
                    card(Rank::Five, Suit::Diamonds),
                    card(Rank::Six, Suit::Diamonds),
                ],
                Vec::new(),
                Vec::new(),
            ]),
        ));
        // The table was never cleared.
        let mut state = base.clone();
        state.current_play = vec![card(Rank::Three, Suit::Clubs)];
        state.current_owner = Some(Seat(4));
        let mut table_cards = cards.clone();
        table_cards
            .move_card(card(Rank::Three, Suit::Clubs), Zone::Discard, Zone::Trick)
            .expect("3♣ starts in the discard");
        cases.push((state, table_cards));
        // A card is stranded in the Trick with no current play.
        let mut stranded = cards.clone();
        stranded
            .move_card(card(Rank::Three, Suit::Clubs), Zone::Discard, Zone::Trick)
            .expect("3♣ starts in the discard");
        cases.push((base.clone(), stranded));
        // A seat is still marked passed, the opening never happened, or
        // the turn names a seat whose play did not end the hand.
        let mut state = base.clone();
        state.passed[1] = true;
        cases.push((state, cards.clone()));
        let mut state = base.clone();
        state.opening_done = false;
        cases.push((state, cards.clone()));
        let mut state = base.clone();
        state.turn = Seat(2);
        cases.push((state, cards.clone()));
        // The named previous winner who led the hand is not one of
        // the four seats: no legal deal produced this state, so it
        // must not score or name the next hand's leader.
        for winner in [Seat(0), Seat(9)] {
            let mut state = base.clone();
            state.opening = OpeningRule::PreviousWinnerLeads(winner);
            cases.push((state, cards.clone()));
        }
        // A card is stranded outside the hands and discard (never dealt,
        // or parked in another game's zone): `CardConservation` puts
        // every card in a hand or among the played cards.
        let kept = [
            Vec::new(),
            vec![
                card(Rank::Four, Suit::Diamonds),
                card(Rank::Five, Suit::Diamonds),
            ],
            Vec::new(),
            Vec::new(),
        ];
        cases.push((
            base.clone(),
            cards_with_held_back(kept.clone(), card(Rank::Three, Suit::Clubs), true),
        ));
        // A card missing from the deck entirely.
        cases.push((
            base.clone(),
            cards_with_held_back(kept, card(Rank::Three, Suit::Clubs), false),
        ));
        // The opening play contained 3♦, so it cannot still be in the
        // last seat's hand.
        cases.push((
            base.clone(),
            hands_as_dealt([
                Vec::new(),
                vec![
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Five, Suit::Diamonds),
                ],
                Vec::new(),
                Vec::new(),
            ]),
        ));
        // Stop-on-first-out: the winner is out, but places 2-4 are not
        // ranked by fewest cards left (seat 1 holds one, seat 4 holds
        // two, yet seat 4 is ranked ahead of seat 1).
        let stop_cards = hands_as_dealt([
            vec![card(Rank::Four, Suit::Diamonds)],
            vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Six, Suit::Diamonds),
                card(Rank::Seven, Suit::Diamonds),
            ],
            Vec::new(),
            vec![
                card(Rank::Eight, Suit::Diamonds),
                card(Rank::Nine, Suit::Diamonds),
            ],
        ]);
        let mut state = base.clone();
        state.stop_on_first_out = true;
        state.turn = Seat(3);
        state.finish_order = vec![Seat(3), Seat(4), Seat(1), Seat(2)];
        cases.push((state, stop_cards.clone()));
        // The same cards ranked legally do score.
        let mut state = base;
        state.stop_on_first_out = true;
        state.turn = Seat(3);
        state.finish_order = vec![Seat(3), Seat(1), Seat(4), Seat(2)];
        let result = hand_result(&state, &stop_cards).expect("ranked by cards left scores");
        assert_eq!(result.cards_left, [1, 3, 0, 2]);

        for (state, cards) in cases {
            assert_eq!(hand_result(&state, &cards), None, "no result for {state:?}");
        }
    }

    #[test]
    fn seats_are_one_based_and_a_zero_based_restored_state_refuses() {
        // #609: the module numbers seats `Seat(1)..=Seat(4)`, like the
        // table flow and `Seats == 1..4` in `spec/BigTwo.tla`. A state
        // restored from the old 0-based numbering names no seat the
        // flow can act for, so every entry point refuses it instead of
        // panicking or stalling on a seat nobody holds.
        let module = engine();
        let cards = mockup_deal();
        let state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        assert!((1..=SEATS).contains(&state.turn().0));
        assert!(!state.has_passed(Seat(0)));
        assert!(!state.has_passed(Seat(SEATS + 1)));
        let mut restored = state;
        restored.turn = Seat(0);
        for seat in all_seats() {
            assert!(module.legal_actions(&restored, &cards, seat).is_empty());
        }
        assert!(module.legal_actions(&restored, &cards, Seat(0)).is_empty());
        assert_eq!(module.automatic_action(&restored, &cards, Seat(0)), None);
        assert_eq!(
            module
                .apply(&restored, &cards, Seat(0), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );
    }

    #[test]
    fn restored_state_breaking_lead_invariants_refuses() {
        // `LeadResetExact` in `spec/BigTwo.tla`: a fresh lead has no owner
        // and nobody passed; with a combination on the table the owner is
        // never the seat to act and never among the passed. A restored
        // state breaking those invariants would let the owner pass on (or
        // beat) their own combination, or keep a seat locked out of a
        // fresh lead. Every entry point must refuse it instead.
        let module = engine();
        let cards = mockup_deal();
        let base = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        let turn = base.turn();
        let hand = cards_in(&cards, turn);
        let other = Seat(turn.0 % SEATS + 1);
        let single = vec![card(Rank::Three, Suit::Diamonds)];
        // (current_play, current_owner, passed)
        let mut cases: Vec<(Vec<Card>, Option<Seat>, [bool; SEATS as usize])> = vec![
            // The owner is the seat to act.
            (single.clone(), Some(turn), [false; SEATS as usize]),
            // The owner has also passed on their own combination.
            (single.clone(), Some(other), [false; SEATS as usize]),
            // A fresh lead still naming an owner.
            (Vec::new(), Some(other), [false; SEATS as usize]),
            // A fresh lead with a seat still locked out.
            (Vec::new(), None, [false; SEATS as usize]),
            // The owner is not one of the four seats.
            (single, Some(Seat(9)), [false; SEATS as usize]),
        ];
        cases[1].2[seat_index(other)] = true;
        cases[3].2[seat_index(other)] = true;
        for (current_play, current_owner, passed) in cases {
            let mut state = base.clone();
            state.current_play = current_play;
            state.current_owner = current_owner;
            state.passed = passed;
            state.opening_done = true;
            assert!(
                module.legal_actions(&state, &cards, turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Play(vec![hand[0]]))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_breaking_turn_order_invariants_refuses() {
        // `Play`/`Pass` in `spec/BigTwo.tla` advance the turn clockwise
        // to the next eligible seat, so with a combination on the table
        // every active seat strictly clockwise between the owner and
        // the seat to act has already passed on it (or finished). A
        // restored state that skips such a seat locks it out of the
        // round without a pass. Likewise a finished owner went out on
        // the current combination, so they are the most recent
        // finisher; an earlier finisher still owning the table means a
        // later finisher played on without taking it. Every entry
        // point must refuse those states instead.
        let module = engine();
        let three_clubs = card(Rank::Three, Suit::Clubs);
        let mut cards = hands_as_dealt([
            vec![card(Rank::Four, Suit::Diamonds)],
            vec![card(Rank::Five, Suit::Diamonds)],
            vec![card(Rank::Six, Suit::Diamonds)],
            vec![card(Rank::Seven, Suit::Diamonds)],
        ]);
        cards
            .move_card(three_clubs, Zone::Discard, Zone::Trick)
            .expect("current play starts in the discard");
        let base = BigTwoState {
            opening: OpeningRule::PreviousWinnerLeads(Seat(1)),
            stop_on_first_out: false,
            turn: Seat(2),
            current_play: vec![three_clubs],
            current_owner: Some(Seat(1)),
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: true,
        };

        // Valid controls: the next seat clockwise is to act; a passed
        // seat between owner and turn was skipped legitimately; and a
        // seat that passed before the owner beat the previous
        // combination stays locked out after the turn wraps past it.
        for (owner, turn, passed) in [
            (Seat(1), Seat(2), [false, false, false, false]),
            (Seat(1), Seat(3), [false, true, false, false]),
            (Seat(3), Seat(1), [false, true, false, true]),
        ] {
            let mut state = base.clone();
            state.current_owner = Some(owner);
            state.turn = turn;
            state.passed = passed;
            assert!(
                module
                    .legal_actions(&state, &cards, turn)
                    .contains(&Action::Pass),
                "valid turn order against {state:?}"
            );
        }

        let mut cases: Vec<(BigTwoState, HandCards, Seat, Vec<Card>)> = Vec::new();
        // Seat 2 was skipped without passing.
        let mut state = base.clone();
        state.turn = Seat(3);
        cases.push((
            state,
            cards.clone(),
            Seat(3),
            vec![card(Rank::Six, Suit::Diamonds)],
        ));
        // Seat 2 passed, but seat 3 was skipped without passing.
        let mut state = base.clone();
        state.turn = Seat(4);
        state.passed[1] = true;
        cases.push((
            state,
            cards.clone(),
            Seat(4),
            vec![card(Rank::Seven, Suit::Diamonds)],
        ));
        // The skip wraps past seat 4: seat 1 never passed.
        let mut state = base.clone();
        state.current_owner = Some(Seat(4));
        state.turn = Seat(2);
        cases.push((
            state,
            cards.clone(),
            Seat(2),
            vec![card(Rank::Five, Suit::Diamonds)],
        ));
        // A finished owner who is not the most recent finisher: seat 3
        // finished after seat 2, so seat 3's play (or a lead reset)
        // would have taken the table from seat 2.
        let mut finished_cards = hands_as_dealt([
            vec![card(Rank::Four, Suit::Diamonds)],
            Vec::new(),
            Vec::new(),
            vec![card(Rank::Seven, Suit::Diamonds)],
        ]);
        finished_cards
            .move_card(three_clubs, Zone::Discard, Zone::Trick)
            .expect("current play starts in the discard");
        let mut state = base.clone();
        state.current_owner = Some(Seat(2));
        state.turn = Seat(4);
        state.finish_order = vec![Seat(2), Seat(3)];
        cases.push((
            state,
            finished_cards,
            Seat(4),
            vec![card(Rank::Seven, Suit::Diamonds)],
        ));

        for (state, cards, turn, play) in cases {
            assert!(
                module.legal_actions(&state, &cards, turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_fresh_lead_leader_never_played_refuses() {
        // The lead-reset branches of `Play`/`Pass` in `spec/BigTwo.tla`
        // name the leader of a fresh lead after the opening: the seat
        // whose combination everyone else passed on, or — when that
        // seat went out on it — the next active seat clockwise from
        // them. So a leader still holding all 13 dealt cards, who has
        // never played, can only lead when the most recent finisher
        // sits immediately counterclockwise of the next active seat:
        // themselves. A restored fresh lead naming any other
        // never-played seat hands the lead to a seat no legal round
        // produced. Every entry point must refuse it instead.
        let module = engine();
        // Kept hands are slices of the deck without 3♦, so 3♦ is among
        // the played cards (the discard) as a done opening requires.
        let deck: Vec<Card> = Card::standard_deck()
            .into_iter()
            .filter(|card| *card != opening_card())
            .collect();
        let kept = |sizes: [usize; SEATS as usize]| {
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = deck.iter();
            for (hand, size) in hands.iter_mut().zip(sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            hands_as_dealt(hands)
        };
        let fresh_lead = |turn: Seat, finish_order: Vec<Seat>| BigTwoState {
            opening: OpeningRule::ThreeOfDiamonds,
            stop_on_first_out: false,
            turn,
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order,
            phase: Phase::Playing,
            opening_done: true,
        };

        // Valid controls: the leader played the opening single and
        // everyone passed, so the lead reset to them; and a leader who
        // never played leads only because the finisher counterclockwise
        // of them went out on the combination everyone passed on.
        for (cards, state) in [
            (kept([12, 13, 13, 13]), fresh_lead(Seat(1), Vec::new())),
            (kept([5, 0, 13, 5]), fresh_lead(Seat(3), vec![Seat(2)])),
        ] {
            assert!(
                !module
                    .legal_actions(&state, &cards, state.turn())
                    .is_empty(),
                "valid fresh lead against {state:?}"
            );
        }

        // Nobody has finished and seat 2 still holds all 13 cards, so
        // seat 1's opening combination cannot have reset the lead to
        // seat 2. With seat 2 finished, the lead resets to seat 3, not
        // to the never-played seat 4. With seats 2 and 3 finished, it
        // resets to seat 4, not to the never-played seat 1.
        for (cards, state) in [
            (kept([12, 13, 13, 13]), fresh_lead(Seat(2), Vec::new())),
            (kept([5, 0, 5, 13]), fresh_lead(Seat(4), vec![Seat(2)])),
            (
                kept([13, 0, 0, 5]),
                fresh_lead(Seat(1), vec![Seat(2), Seat(3)]),
            ),
        ] {
            let turn = state.turn();
            let play = vec![cards_in(&cards, turn)[0]];
            assert!(
                module.legal_actions(&state, &cards, turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_owner_holds_more_than_the_deal_refuses() {
        // `Init` in `spec/BigTwo.tla` deals 13 cards to each seat and
        // `Play` moves the current combination out of its owner's
        // hand, so the owner's cards left plus the combination on the
        // table can never exceed the 13 cards they were dealt. A
        // restored state breaking that bound would let the owner play
        // more cards over the hand than they were ever dealt.
        let module = engine();
        // Not the lowest straight: with eight cards left the
        // owner is making their first play over a large discard,
        // so the discard must hold the weaker straight it beat.
        // Seat 2 led the hand as the previous winner and has
        // played, so seat 1's first play can be that beating
        // play; the winner's own first play would be the
        // opening lead over an empty discard.
        let straight = vec![
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Hearts),
        ];
        let owner_hand = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Clubs),
        ];
        let state = BigTwoState {
            opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out: false,
            turn: Seat(2),
            current_play: straight.clone(),
            current_owner: Some(Seat(1)),
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: true,
        };
        let cards_with_owner = |owner: Vec<Card>| {
            let mut cards = hands_as_dealt([
                owner,
                vec![card(Rank::King, Suit::Diamonds)],
                vec![card(Rank::Ace, Suit::Diamonds)],
                vec![card(Rank::Two, Suit::Diamonds)],
            ]);
            for played in &straight {
                cards
                    .move_card(*played, Zone::Discard, Zone::Trick)
                    .expect("current play starts in the discard");
            }
            cards
        };

        // Valid control: eight cards left plus the five on the table
        // is exactly the 13-card deal.
        let valid_cards = cards_with_owner(owner_hand[..8].to_vec());
        assert!(
            module
                .legal_actions(&state, &valid_cards, Seat(2))
                .contains(&Action::Pass)
        );

        // Nine cards left plus five on the table is 14 cards from a
        // 13-card deal: every entry point refuses.
        let cards = cards_with_owner(owner_hand);
        assert!(module.legal_actions(&state, &cards, Seat(2)).is_empty());
        assert_eq!(module.automatic_action(&state, &cards, Seat(2)), None);
        assert_eq!(
            module
                .apply(
                    &state,
                    &cards,
                    Seat(2),
                    &Action::Play(vec![card(Rank::King, Suit::Diamonds)])
                )
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );
        assert_eq!(
            module
                .apply(&state, &cards, Seat(2), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );
    }

    #[test]
    fn restored_state_breaking_finish_order_invariants_refuses() {
        // `FinishingOrderValid` and `LeadResetExact` in `spec/BigTwo.tla`:
        // while a hand is playing, the finish order is exactly the seats
        // with empty hands (nobody, under stop-on-first-out), at least two
        // seats are still active in the default game, the turn belongs to
        // an active seat that has not passed, and only active seats can be
        // marked passed. A restored state breaking those invariants could
        // otherwise be played on and produce a duplicated or bogus finish
        // order. Every entry point must refuse it instead.
        let module = engine();
        let cards = hands_as_dealt([
            vec![card(Rank::Four, Suit::Diamonds)],
            vec![card(Rank::Five, Suit::Diamonds)],
            Vec::new(),
            vec![card(Rank::Six, Suit::Diamonds)],
        ]);
        let base = BigTwoState {
            opening: OpeningRule::PreviousWinnerLeads(Seat(1)),
            stop_on_first_out: false,
            turn: Seat(1),
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order: vec![Seat(3)],
            phase: Phase::Playing,
            opening_done: true,
        };
        let play = vec![card(Rank::Four, Suit::Diamonds)];

        // A finished owner is legal: seat 3 went out on the current play,
        // seat 4 passed, and seat 1 is to act.
        let mut valid = base.clone();
        valid.current_play = vec![card(Rank::Three, Suit::Clubs)];
        valid.current_owner = Some(Seat(3));
        valid.passed[3] = true;
        let mut valid_cards = cards.clone();
        valid_cards
            .move_card(card(Rank::Three, Suit::Clubs), Zone::Discard, Zone::Trick)
            .expect("current play starts in the discard");
        assert!(
            module
                .legal_actions(&valid, &valid_cards, Seat(1))
                .contains(&Action::Pass)
        );

        let mut cases: Vec<(BigTwoState, HandCards, Seat)> = Vec::new();
        // The finish order names a seat that still holds cards.
        let mut state = base.clone();
        state.finish_order = vec![Seat(3), Seat(2)];
        cases.push((state, cards.clone(), Seat(1)));
        // An empty-handed seat is missing from the finish order.
        let mut state = base.clone();
        state.finish_order = Vec::new();
        cases.push((state, cards.clone(), Seat(1)));
        // The same seat finished twice.
        let mut state = base.clone();
        state.finish_order = vec![Seat(3), Seat(3)];
        cases.push((state, cards.clone(), Seat(1)));
        // The turn belongs to a finished seat.
        let mut state = base.clone();
        state.turn = Seat(3);
        cases.push((state, cards.clone(), Seat(3)));
        // A finished seat is marked passed on the current combination.
        let mut state = base.clone();
        state.current_play = vec![card(Rank::Three, Suit::Clubs)];
        state.current_owner = Some(Seat(2));
        state.passed[2] = true;
        cases.push((state, cards.clone(), Seat(1)));
        // The seat to act has already passed on the current combination.
        let mut state = base.clone();
        state.current_play = vec![card(Rank::Three, Suit::Clubs)];
        state.current_owner = Some(Seat(2));
        state.passed[0] = true;
        cases.push((state, cards.clone(), Seat(1)));
        // Stop-on-first-out should already have ended when seat 3 went out.
        let mut state = base.clone();
        state.stop_on_first_out = true;
        cases.push((state, cards.clone(), Seat(1)));
        // Only one active seat remains, so the default hand should be done.
        let one_active = hands_as_dealt([
            vec![card(Rank::Four, Suit::Diamonds)],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ]);
        let mut state = base;
        state.finish_order = vec![Seat(2), Seat(3), Seat(4)];
        cases.push((state, one_active, Seat(1)));

        for (state, cards, turn) in cases {
            assert!(
                module.legal_actions(&state, &cards, turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Play(play.clone()))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_breaking_opening_invariants_refuses() {
        // `Init` in `spec/BigTwo.tla`: before the first play
        // (`opening_done = false`) the deal is pristine (13 cards in
        // each hand, nothing played), nobody has passed or finished,
        // and the turn belongs to the opening leader — the 3♦ holder,
        // or the previous winner. `Play` sets `opening_done` and moves
        // its cards to the table, and `Pass` needs a combination on
        // the table, so no legal hand reaches a state where the
        // opening is still pending but play has already moved on, or
        // where the opening is done but nothing has been played. A
        // restored state like that would let the wrong seat open,
        // apply the 3♦ requirement to a follow, deadlock on a leader
        // who does not hold 3♦, or hand a fresh lead to a seat in a
        // hand that never opened. Every entry point must refuse it
        // instead.
        let module = engine();
        let cards = mockup_deal();
        // Seat 1 holds 3♦ in the mockup deal.
        let base = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        assert_eq!(base.turn(), Seat(1));
        assert!(!module.legal_actions(&base, &cards, Seat(1)).is_empty());
        let winner_base = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(2)));
        assert!(
            !module
                .legal_actions(&winner_base, &cards, Seat(2))
                .is_empty()
        );

        let mut cases: Vec<(BigTwoState, HandCards, Seat, Vec<Card>)> = Vec::new();
        // The 3♦ opening is pending but the turn is not the 3♦ holder:
        // no legal play exists and passing on the lead is illegal.
        let mut state = base.clone();
        state.turn = Seat(2);
        let play = vec![cards_in(&cards, Seat(2))[0]];
        cases.push((state, cards.clone(), Seat(2), play));
        // The previous winner should lead, but another seat is to act
        // before the opening play.
        let mut state = winner_base.clone();
        state.turn = Seat(1);
        cases.push((
            state,
            cards.clone(),
            Seat(1),
            vec![card(Rank::Three, Suit::Diamonds)],
        ));
        // The named previous winner is not one of the four seats.
        let mut state = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(9)));
        state.turn = Seat(1);
        cases.push((
            state,
            cards.clone(),
            Seat(1),
            vec![card(Rank::Three, Suit::Diamonds)],
        ));
        // A combination is already on the table while the opening play
        // is still pending.
        let mut state = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        state.current_play = vec![card(Rank::Three, Suit::Clubs)];
        state.current_owner = Some(Seat(2));
        cases.push((
            state,
            cards.clone(),
            Seat(1),
            vec![card(Rank::Two, Suit::Clubs)],
        ));
        // A seat has already finished while the opening play is still
        // pending.
        let partial = hands_as_dealt([
            vec![card(Rank::Four, Suit::Diamonds)],
            vec![card(Rank::Five, Suit::Diamonds)],
            Vec::new(),
            vec![card(Rank::Six, Suit::Diamonds)],
        ]);
        let state = BigTwoState {
            opening: OpeningRule::PreviousWinnerLeads(Seat(1)),
            stop_on_first_out: false,
            turn: Seat(1),
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order: vec![Seat(3)],
            phase: Phase::Playing,
            opening_done: false,
        };
        cases.push((
            state,
            partial,
            Seat(1),
            vec![card(Rank::Four, Suit::Diamonds)],
        ));
        // Cards are already in the discard while the opening play is
        // still pending, under either opening rule: `Init` deals 13
        // cards to each seat with nothing played, and only `Play`
        // moves a card out of a hand, so a pending opening over a
        // short hand is a deal that never happened.
        for (state, turn, play) in [
            (
                base.clone(),
                Seat(1),
                vec![card(Rank::Three, Suit::Diamonds)],
            ),
            (
                winner_base.clone(),
                Seat(2),
                vec![cards_in(&cards, Seat(2))[0]],
            ),
        ] {
            let mut discarded = cards.clone();
            let extra = cards_in(&discarded, Seat(3))[0];
            discarded
                .move_card(extra, Zone::Hand(Seat(3)), Zone::Discard)
                .expect("move a card to the discard");
            cases.push((state, discarded, turn, play));
        }
        // The named previous winner is not one of the four seats, but
        // the opening is already done: the leader recorded in the
        // state is a seat in `Seats == 1..4` in `spec/BigTwo.tla` for
        // the whole hand, not only before the first play, so a
        // mid-hand state naming a non-seat leader is one no legal
        // deal produced and must not be played on.
        let opened = module
            .apply(
                &winner_base,
                &cards,
                Seat(2),
                &Action::Play(vec![cards_in(&cards, Seat(2))[0]]),
            )
            .expect("the previous winner opens");
        assert!(
            !module
                .legal_actions(&opened.state, &opened.cards, Seat(3))
                .is_empty(),
            "the unmutated opened hand is playable"
        );
        for winner in [Seat(0), Seat(9)] {
            let mut state = opened.state.clone();
            state.opening = OpeningRule::PreviousWinnerLeads(winner);
            cases.push((
                state,
                opened.cards.clone(),
                Seat(3),
                vec![cards_in(&opened.cards, Seat(3))[0]],
            ));
        }
        // The opening play is marked done, yet nothing has been
        // played: every card is still in a hand. `Play` is the only
        // action that sets `opening_done`, and it moves its cards to
        // the table, so this state would otherwise hand the previous
        // winner a fresh lead in a hand that never opened. (Under the
        // 3♦ rule the same state is already refused because 3♦ is
        // still in a hand; see the card-location test.)
        let mut state = winner_base;
        state.opening_done = true;
        cases.push((
            state,
            cards.clone(),
            Seat(2),
            vec![cards_in(&cards, Seat(2))[0]],
        ));
        // The opening is done and cards have been played, but the
        // previous winner who was to lead still holds all 13 cards:
        // the opening combination came out of the leader's hand, so
        // no legal hand reaches this state — somebody else opened a
        // hand that was not theirs to open. (Under the 3♦ rule the
        // same shape is already refused because 3♦ must be among
        // the played cards.)
        let mut played_by_another = cards.clone();
        let extra = cards_in(&played_by_another, Seat(1))[0];
        played_by_another
            .move_card(extra, Zone::Hand(Seat(1)), Zone::Discard)
            .expect("move a card to the discard");
        let state = BigTwoState {
            opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out: false,
            turn: Seat(3),
            current_play: Vec::new(),
            current_owner: None,
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: true,
        };
        cases.push((
            state,
            played_by_another,
            Seat(3),
            vec![cards_in(&cards, Seat(3))[0]],
        ));

        for (state, cards, turn, play) in cases {
            assert!(
                module.legal_actions(&state, &cards, turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }
    #[test]
    fn restored_state_breaking_card_location_invariants_refuses() {
        // `CardConservation` in `spec/BigTwo.tla`: every card is in
        // exactly one place, the current play is a subset of the played
        // cards, and `Init` deals 13 cards to each seat. In the engine's
        // zones that means the Trick holds exactly the current play and
        // no hand holds more than 13 cards. A restored state breaking
        // those invariants could otherwise be played on: a table card
        // still in a hand can be played a second time, a card stranded
        // in the Trick on a fresh lead is silently discarded by the
        // next play, and an oversized hand was never dealt.
        let module = engine();
        let three_clubs = card(Rank::Three, Suit::Clubs);
        let follow_state = BigTwoState {
            opening: OpeningRule::PreviousWinnerLeads(Seat(1)),
            stop_on_first_out: false,
            turn: Seat(2),
            current_play: vec![three_clubs],
            current_owner: Some(Seat(1)),
            passed: [false; SEATS as usize],
            finish_order: Vec::new(),
            phase: Phase::Playing,
            opening_done: true,
        };
        let kept = [
            vec![card(Rank::Two, Suit::Clubs)],
            vec![card(Rank::Four, Suit::Diamonds)],
            vec![card(Rank::Five, Suit::Diamonds)],
            vec![card(Rank::Six, Suit::Diamonds)],
        ];

        // Valid control: the current play is in the Trick zone.
        let mut valid_cards = hands_as_dealt(kept.clone());
        valid_cards
            .move_card(three_clubs, Zone::Discard, Zone::Trick)
            .expect("3♣ starts in the discard");
        assert!(
            module
                .legal_actions(&follow_state, &valid_cards, Seat(2))
                .contains(&Action::Pass)
        );

        let mut cases: Vec<(BigTwoState, HandCards, Seat, Vec<Card>)> = Vec::new();
        // The current play is in the discard, not on the table: an
        // already-played card resurrected as the combination to beat.
        cases.push((
            follow_state.clone(),
            hands_as_dealt(kept.clone()),
            Seat(2),
            vec![card(Rank::Four, Suit::Diamonds)],
        ));
        // The current play is still in the following seat's hand, so it
        // could be played a second time.
        let mut reused = kept.clone();
        reused[1].push(three_clubs);
        cases.push((
            follow_state.clone(),
            hands_as_dealt(reused),
            Seat(2),
            vec![card(Rank::Four, Suit::Diamonds)],
        ));
        // A fresh lead with a card stranded in the Trick zone.
        let mut stranded = hands_as_dealt(kept.clone());
        stranded
            .move_card(three_clubs, Zone::Discard, Zone::Trick)
            .expect("3♣ starts in the discard");
        let lead_state = BigTwoState {
            current_play: Vec::new(),
            current_owner: None,
            turn: Seat(1),
            ..follow_state.clone()
        };
        cases.push((
            lead_state.clone(),
            stranded,
            Seat(1),
            vec![card(Rank::Two, Suit::Clubs)],
        ));
        // A card stranded outside the four hands, the Trick and the
        // discard: undealt in the Stock or missing from the deck, parked in another game's zone
        // (Burn/Board/Kitty/Public), or in a non-seat's hand. No legal
        // deal or play puts a card there, and playing on would silently
        // drop it from the hand.
        for in_stock in [true, false] {
            cases.push((
                lead_state.clone(),
                cards_with_held_back(kept.clone(), three_clubs, in_stock),
                Seat(1),
                vec![card(Rank::Two, Suit::Clubs)],
            ));
        }
        for zone in [
            Zone::Burn,
            Zone::Board,
            Zone::Kitty,
            Zone::Public,
            Zone::Hand(Seat(0)),
            Zone::Hand(Seat(9)),
        ] {
            let mut stranded = hands_as_dealt(kept.clone());
            stranded
                .move_card(three_clubs, Zone::Discard, zone)
                .expect("3♣ starts in the discard");
            cases.push((
                lead_state.clone(),
                stranded,
                Seat(1),
                vec![card(Rank::Two, Suit::Clubs)],
            ));
        }
        // The opening play is done under the 3♦ rule, yet 3♦ is still
        // in a hand: the opening combination must have contained it, so
        // it belongs on the table or in the discard.
        let opening_cards = mockup_deal();
        let mut state = initial_state(&opening_cards, OpeningRule::ThreeOfDiamonds);
        state.opening_done = true;
        cases.push((
            state,
            opening_cards,
            Seat(1),
            vec![card(Rank::Three, Suit::Clubs)],
        ));
        // A hand holding more than the 13 cards it was dealt.
        let mut oversized = mockup_deal();
        let extra = cards_in(&oversized, Seat(2))[0];
        oversized
            .move_card(extra, Zone::Hand(Seat(2)), Zone::Hand(Seat(1)))
            .expect("move a card into seat 1's hand");
        let mut state = initial_state(&oversized, OpeningRule::PreviousWinnerLeads(Seat(1)));
        state.opening_done = true;
        cases.push((
            state,
            oversized,
            Seat(1),
            vec![card(Rank::Three, Suit::Diamonds)],
        ));
        for (state, cards, turn, play) in cases {
            assert!(
                module.legal_actions(&state, &cards, turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_with_opening_card_on_table_and_cards_discarded_refuses() {
        // Under the 3♦ opening rule the opening combination contains
        // 3♦, and 3♦ can be played only once, so a current play
        // containing it is the opening play itself: nothing has been
        // beaten or passed around yet, so the discard is still empty
        // (`Play`/`Pass` in `spec/BigTwo.tla` move a beaten or
        // passed-around combination off the table, and no card ever
        // returns). A restored state with 3♦ on the table and a card
        // already in the discard names a hand no legal play produced
        // and must refuse instead of being played on.
        let module = engine();
        let cards = mockup_deal();
        // Seat 1 holds 3♦ in the mockup deal and opens with it.
        let base = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        let opened = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Diamonds)]),
            )
            .expect("seat 1 opens with 3♦");
        assert_eq!(opened.state.turn(), Seat(2));
        assert!(
            !module
                .legal_actions(&opened.state, &opened.cards, Seat(2))
                .is_empty(),
            "the genuine opening play is playable"
        );

        // The same state with one more card already discarded — from
        // a following seat's hand, or from the opener's own — is not.
        for from in [Seat(1), Seat(3)] {
            let mut tampered = opened.cards.clone();
            let extra = cards_in(&tampered, from)[0];
            tampered
                .move_card(extra, Zone::Hand(from), Zone::Discard)
                .expect("move a card to the discard");
            assert!(
                module
                    .legal_actions(&opened.state, &tampered, Seat(2))
                    .is_empty(),
                "no legal actions with {extra} discarded under the opening play"
            );
            assert_eq!(
                module.automatic_action(&opened.state, &tampered, Seat(2)),
                None
            );
            assert_eq!(
                module
                    .apply(&opened.state, &tampered, Seat(2), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination)
            );
        }

        // Control: under the previous-winner rule 3♦ is an ordinary
        // card, so it can reach the table after other cards were
        // discarded. Seat 1 (the previous winner) opens with 3♣,
        // everyone passes, and seat 1 then leads 3♦ over the
        // discarded 3♣.
        let winner_base = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        let mut transition = module
            .apply(
                &winner_base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 3♣");
        }
        assert_eq!(transition.state.turn(), Seat(1));
        let transition = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Diamonds)]),
            )
            .expect("seat 1 leads 3♦ on the fresh lead");
        assert_eq!(transition.state.turn(), Seat(2));
        assert!(
            !module
                .legal_actions(&transition.state, &transition.cards, Seat(2))
                .is_empty(),
            "3♦ on the table over a discard is legal under the previous-winner rule"
        );
    }

    #[test]
    fn restored_state_with_a_pass_beyond_the_turn_on_the_first_play_refuses() {
        // While the discard is still empty the combination on the
        // table is the first play of the hand: any earlier
        // combination would have moved to the discard when beaten or
        // passed around (`Play`/`Pass` in `spec/BigTwo.tla`). Nobody
        // had acted before that play (`Init` starts with nobody
        // passed), so the only seats that can have passed are those
        // clockwise between its owner and the seat to act. A restored
        // state marking a seat beyond the turn as already passed
        // locks that seat out of the first round without it ever
        // acting and must refuse instead of being played on.
        let module = engine();
        let cards = mockup_deal();
        // Seat 1 holds 3♦ in the mockup deal and opens with it.
        let base = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        let opened = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Diamonds)]),
            )
            .expect("seat 1 opens with 3♦");
        assert_eq!(opened.state.turn(), Seat(2));
        assert!(
            !module
                .legal_actions(&opened.state, &opened.cards, Seat(2))
                .is_empty(),
            "the genuine opening play is playable"
        );

        // Seats 3 and 4 have not acted yet, so neither can already
        // have passed on the opening play.
        for beyond in [Seat(3), Seat(4)] {
            let mut tampered = opened.state.clone();
            tampered.passed[seat_index(beyond)] = true;
            assert!(
                module
                    .legal_actions(&tampered, &opened.cards, Seat(2))
                    .is_empty(),
                "no legal actions with seat {} passed beyond the turn",
                beyond.0
            );
            assert_eq!(
                module.automatic_action(&tampered, &opened.cards, Seat(2)),
                None
            );
            assert_eq!(
                module
                    .apply(&tampered, &opened.cards, Seat(2), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination)
            );
        }

        // Control: a genuine pass on the opening play is fine — seat 2
        // passes, leaving seat 2 clockwise between the owner (seat 1)
        // and the seat to act (seat 3).
        let passed = module
            .apply(&opened.state, &opened.cards, Seat(2), &Action::Pass)
            .expect("seat 2 passes on the opening play");
        assert_eq!(passed.state.turn(), Seat(3));
        assert!(
            !module
                .legal_actions(&passed.state, &passed.cards, Seat(3))
                .is_empty(),
            "a genuine pass on the opening play is playable"
        );

        // Control: once the discard is non-empty a passed seat beyond
        // the turn is ordinary — passed seats stay locked out for the
        // round. Seat 1 (the previous winner) opens with 3♣, seat 2
        // passes, and seat 3 beats it, leaving seat 2 passed beyond
        // the turn (seat 4) with 3♣ in the discard.
        let winner_base = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        let transition = module
            .apply(
                &winner_base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        let transition = module
            .apply(&transition.state, &transition.cards, Seat(2), &Action::Pass)
            .expect("seat 2 passes on 3♣");
        let beating = module
            .legal_actions(&transition.state, &transition.cards, Seat(3))
            .into_iter()
            .find(|action| matches!(action, Action::Play(_)))
            .expect("seat 3 can beat 3♣");
        let transition = module
            .apply(&transition.state, &transition.cards, Seat(3), &beating)
            .expect("seat 3 beats 3♣");
        assert_eq!(transition.state.turn(), Seat(4));
        assert!(transition.state.has_passed(Seat(2)));
        assert!(
            !module
                .legal_actions(&transition.state, &transition.cards, Seat(4))
                .is_empty(),
            "a passed seat beyond the turn is legal once cards are discarded"
        );
    }

    #[test]
    fn restored_state_with_a_pass_beyond_the_turn_on_a_lead_play_refuses() {
        // While the discard holds fewer cards than the combination on
        // the table, that combination is the lead play of its round:
        // a beating play would have moved the combination it beat —
        // the same size, since a round keeps one card count — into
        // the discard (`Play` in `spec/BigTwo.tla`), and no card ever
        // leaves the discard. Nobody had acted in the round before
        // the lead play (the lead reset clears every pass), so only
        // seats clockwise between its owner and the seat to act can
        // have passed. A restored state marking a seat beyond the
        // turn as already passed locks that seat out of the round
        // without it ever acting and must refuse instead of being
        // played on. This generalizes the empty-discard first-play
        // guard above to later rounds.
        let module = engine();
        let cards = mockup_deal();
        // Seat 1 (the previous winner) opens with the single 3♣,
        // everyone passes, and seat 1 leads the pair of 8s over the
        // one discarded card: discard (1) < current play (2), so the
        // pair is the lead play of its round.
        let base = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        let mut transition = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 3♣");
        }
        assert_eq!(transition.state.turn(), Seat(1));
        let lead = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Eight, Suit::Spades),
                ]),
            )
            .expect("seat 1 leads the pair of 8s");
        assert_eq!(lead.state.turn(), Seat(2));
        assert!(
            !module
                .legal_actions(&lead.state, &lead.cards, Seat(2))
                .is_empty(),
            "the genuine lead play is playable"
        );

        // Seats 3 and 4 have not acted in this round yet, so neither
        // can already have passed on the lead play.
        for beyond in [Seat(3), Seat(4)] {
            let mut tampered = lead.state.clone();
            tampered.passed[seat_index(beyond)] = true;
            assert!(
                module
                    .legal_actions(&tampered, &lead.cards, Seat(2))
                    .is_empty(),
                "no legal actions with seat {} passed beyond the turn",
                beyond.0
            );
            assert_eq!(
                module.automatic_action(&tampered, &lead.cards, Seat(2)),
                None
            );
            assert_eq!(
                module
                    .apply(&tampered, &lead.cards, Seat(2), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination)
            );
        }

        // Control: a genuine pass on the lead play is fine — seat 2
        // passes, leaving seat 2 clockwise between the owner (seat 1)
        // and the seat to act (seat 3), with the discard still
        // smaller than the combination on the table.
        let passed = module
            .apply(&lead.state, &lead.cards, Seat(2), &Action::Pass)
            .expect("seat 2 passes on the pair");
        assert_eq!(passed.state.turn(), Seat(3));
        assert!(
            !module
                .legal_actions(&passed.state, &passed.cards, Seat(3))
                .is_empty(),
            "a genuine pass on the lead play is playable"
        );
    }

    #[test]
    fn restored_state_whose_lead_owner_never_played_before_refuses() {
        // While the discard holds fewer cards than the combination on
        // the table, that combination is the lead play of its round
        // (see the guard above). When the discard is also non-empty a
        // previous round completed, and the lead belongs to the seat
        // that owned that round's final combination: the lead-reset
        // branches of `Play`/`Pass` in `spec/BigTwo.tla` name that
        // owner, or the next active seat clockwise when the owner
        // went out on it — but nobody can have finished yet, since a
        // finisher alone played 13 cards and fewer than ten cards
        // (discard plus lead) have been played in total. So the lead
        // owner has already played the previous round's final
        // combination into the discard, and holds fewer than
        // 13 minus the lead combination. A restored owner still
        // holding exactly that many never played before this round,
        // so somebody else owned the previous round and would lead.
        let module = engine();
        let cards = mockup_deal();
        // Seat 1 (the previous winner) opens with the single 3♣,
        // everyone passes, and seat 1 leads the pair of 8s over the
        // one discarded card, holding 13 - 1 - 2 = 10 cards.
        let base = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        let mut transition = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 3♣");
        }
        let lead = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Eight, Suit::Spades),
                ]),
            )
            .expect("seat 1 leads the pair of 8s");
        assert_eq!(lead.state.turn(), Seat(2));
        assert!(
            !module
                .legal_actions(&lead.state, &lead.cards, Seat(2))
                .is_empty(),
            "the genuine lead play is playable"
        );

        // Tamper: the discarded card came from seat 2 instead of the
        // owner, who now holds 13 - 2 = 11 cards — the pair is the
        // first thing seat 1 ever played, so seat 2 owned the
        // previous round and seat 1 cannot be leading this one.
        let mut tampered = lead.cards.clone();
        tampered
            .move_card(
                card(Rank::Three, Suit::Clubs),
                Zone::Discard,
                Zone::Hand(Seat(1)),
            )
            .expect("return the discarded card to seat 1");
        let from_seat_two = cards_in(&tampered, Seat(2))[0];
        tampered
            .move_card(from_seat_two, Zone::Hand(Seat(2)), Zone::Discard)
            .expect("discard a card from seat 2 instead");
        assert!(
            module
                .legal_actions(&lead.state, &tampered, Seat(2))
                .is_empty(),
            "no legal actions when the lead owner never played before"
        );
        assert_eq!(
            module.automatic_action(&lead.state, &tampered, Seat(2)),
            None
        );
        assert_eq!(
            module
                .apply(&lead.state, &tampered, Seat(2), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );
    }

    #[test]
    fn restored_state_whose_first_play_did_not_beat_the_discard_refuses() {
        // When the discard holds exactly as many cards as the
        // combination on the table and its owner still holds 13
        // minus that combination — their first play of the hand —
        // the combination is a beating play, not a lead: a lead
        // over a non-empty discard belongs to the previous round's
        // final owner, who already played that combination into
        // the discard (see the guard above; nobody can have
        // finished and handed the lead on, since at most ten cards
        // have been played). `Play` in `spec/BigTwo.tla` moves the
        // beaten combination — the same size, since a round keeps
        // one card count — into the discard, and the discard holds
        // exactly that many cards, so the discard is the beaten
        // combination itself: a legal combination weaker than the
        // one on the table. A restored discard that is stronger
        // than the table, or not a combination at all, was never
        // beaten by the owner's first play and must refuse.
        let module = engine();
        let cards = mockup_deal();
        // Seat 1 (the previous winner) opens with the pair of 8s,
        // seat 2 passes, and seat 3 beats it with the pair of
        // queens as their first play of the hand, holding
        // 13 - 2 = 11 cards with the pair of 8s in the discard.
        let base = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        let transition = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Eight, Suit::Spades),
                ]),
            )
            .expect("the previous winner opens");
        let transition = module
            .apply(&transition.state, &transition.cards, Seat(2), &Action::Pass)
            .expect("seat 2 passes on the pair of 8s");
        let beating = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(3),
                &Action::Play(vec![
                    card(Rank::Queen, Suit::Hearts),
                    card(Rank::Queen, Suit::Spades),
                ]),
            )
            .expect("seat 3 beats the pair of 8s");
        assert_eq!(beating.state.turn(), Seat(4));
        assert!(
            !module
                .legal_actions(&beating.state, &beating.cards, Seat(4))
                .is_empty(),
            "the genuine beating pair is playable"
        );

        // Tamper: the discard holds the pair of kings from seat 4
        // instead of the pair of 8s — stronger than the queens on
        // the table, so seat 3's first play never beat it.
        let mut stronger = beating.cards.clone();
        for discarded in [
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ] {
            stronger
                .move_card(discarded, Zone::Discard, Zone::Hand(Seat(4)))
                .expect("return the discarded card to seat 4");
        }
        for king in [
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Hearts),
        ] {
            stronger
                .move_card(king, Zone::Hand(Seat(4)), Zone::Discard)
                .expect("discard a king from seat 4 instead");
        }
        assert!(
            module
                .legal_actions(&beating.state, &stronger, Seat(4))
                .is_empty(),
            "no legal actions when the discard is stronger than the first play"
        );
        assert_eq!(
            module.automatic_action(&beating.state, &stronger, Seat(4)),
            None
        );
        assert_eq!(
            module
                .apply(&beating.state, &stronger, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );

        // Tamper: the discard is not a combination at all — one 8
        // swapped for seat 4's 6♣ — so no pair was beaten.
        let mut not_a_pair = beating.cards.clone();
        not_a_pair
            .move_card(
                card(Rank::Eight, Suit::Hearts),
                Zone::Discard,
                Zone::Hand(Seat(4)),
            )
            .expect("return the discarded card to seat 4");
        not_a_pair
            .move_card(
                card(Rank::Six, Suit::Clubs),
                Zone::Hand(Seat(4)),
                Zone::Discard,
            )
            .expect("discard a card from seat 4 instead");
        assert!(
            module
                .legal_actions(&beating.state, &not_a_pair, Seat(4))
                .is_empty(),
            "no legal actions when the discard is not a combination"
        );
        assert_eq!(
            module.automatic_action(&beating.state, &not_a_pair, Seat(4)),
            None
        );
        assert_eq!(
            module
                .apply(&beating.state, &not_a_pair, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );

        // Control: a discard the same size as the combination on
        // the table that is not a combination is ordinary when the
        // owner has played before — it is earlier rounds' cards
        // under a lead play. Seat 1 wins two single-card rounds
        // (3♣, then 5♠, everyone passing) and leads the pair of
        // 8s over the two discarded singles.
        let mut transition = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 3♣");
        }
        transition = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Five, Suit::Spades)]),
            )
            .expect("seat 1 leads 5♠");
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 5♠");
        }
        let lead = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Eight, Suit::Spades),
                ]),
            )
            .expect("seat 1 leads the pair of 8s");
        assert_eq!(lead.state.turn(), Seat(2));
        assert!(
            !module
                .legal_actions(&lead.state, &lead.cards, Seat(2))
                .is_empty(),
            "a lead pair over two discarded singles is playable"
        );
    }

    #[test]
    fn restored_state_whose_first_play_beat_no_discard_subset_refuses() {
        // One card past the guard above: when the discard holds
        // exactly one more card than the combination on the table
        // and its owner still holds 13 minus that combination —
        // their first play of the hand — the combination is a
        // beating play, not a lead: a lead over a non-empty
        // discard belongs to the previous round's final owner,
        // who already played that combination into the discard
        // (nobody can have finished and handed the lead on, since
        // discard plus current play is at most eleven cards).
        // `Play` in `spec/BigTwo.tla` moves the beaten combination
        // — the same size, since a round keeps one card count —
        // into the discard and no card leaves it, so the discard
        // less its one earlier card is the beaten combination
        // itself: a legal combination weaker than the one on the
        // table. A restored discard containing no such subset was
        // never beaten by the owner's first play and must refuse.
        let module = engine();
        let cards = mockup_deal();
        // Seat 1 (the previous winner) opens with 3♣, everyone
        // passes, seat 1 leads the pair of 8s, seat 2 passes, and
        // seat 3 beats it with the pair of queens as their first
        // play of the hand, holding 13 - 2 = 11 cards with the
        // 3♣ and the pair of 8s in the discard.
        let base = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        let mut transition = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 3♣");
        }
        transition = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Eight, Suit::Spades),
                ]),
            )
            .expect("seat 1 leads the pair of 8s");
        transition = module
            .apply(&transition.state, &transition.cards, Seat(2), &Action::Pass)
            .expect("seat 2 passes on the pair of 8s");
        let beating = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(3),
                &Action::Play(vec![
                    card(Rank::Queen, Suit::Hearts),
                    card(Rank::Queen, Suit::Spades),
                ]),
            )
            .expect("seat 3 beats the pair of 8s");
        assert_eq!(beating.state.turn(), Seat(4));
        assert!(
            !module
                .legal_actions(&beating.state, &beating.cards, Seat(4))
                .is_empty(),
            "the genuine beating pair over a three-card discard is playable"
        );

        // Tamper: the discard holds the pair of kings and the 6♣
        // from seat 4 instead of the 3♣ and the pair of 8s. Its
        // only pair is stronger than the queens on the table, so
        // no subset of it was beaten by seat 3's first play.
        let mut stronger = beating.cards.clone();
        for discarded in [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ] {
            stronger
                .move_card(discarded, Zone::Discard, Zone::Hand(Seat(4)))
                .expect("return the discarded card to seat 4");
        }
        for replacement in [
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Hearts),
            card(Rank::Six, Suit::Clubs),
        ] {
            stronger
                .move_card(replacement, Zone::Hand(Seat(4)), Zone::Discard)
                .expect("discard a card from seat 4 instead");
        }
        assert!(
            module
                .legal_actions(&beating.state, &stronger, Seat(4))
                .is_empty(),
            "no legal actions when no discard subset is weaker than the first play"
        );
        assert_eq!(
            module.automatic_action(&beating.state, &stronger, Seat(4)),
            None
        );
        assert_eq!(
            module
                .apply(&beating.state, &stronger, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );

        // Tamper: the discard holds no pair at all — the pair of
        // 8s swapped for seat 4's kings — so no pair was beaten,
        // even though the remaining 3♣ is weaker than the queens.
        let mut not_a_pair = beating.cards.clone();
        for discarded in [
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ] {
            not_a_pair
                .move_card(discarded, Zone::Discard, Zone::Hand(Seat(4)))
                .expect("return the discarded card to seat 4");
        }
        for king in [
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Hearts),
        ] {
            not_a_pair
                .move_card(king, Zone::Hand(Seat(4)), Zone::Discard)
                .expect("discard a king from seat 4 instead");
        }
        assert!(
            module
                .legal_actions(&beating.state, &not_a_pair, Seat(4))
                .is_empty(),
            "no legal actions when the discard holds no beaten pair"
        );
        assert_eq!(
            module.automatic_action(&beating.state, &not_a_pair, Seat(4)),
            None
        );
        assert_eq!(
            module
                .apply(&beating.state, &not_a_pair, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );

        // Control: a three-card discard is ordinary when the
        // owner has played before — it is earlier rounds' cards
        // under a lead play. Seat 1 wins three single-card rounds
        // (3♣, 5♠, 6♠, everyone passing) and leads the pair of
        // 8s over the three discarded singles, holding
        // 13 - 3 - 2 = 8 cards.
        let mut transition = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        for single in [
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Spades),
        ] {
            for seat in [Seat(2), Seat(3), Seat(4)] {
                transition = module
                    .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                    .expect("pass on the single");
            }
            transition = module
                .apply(
                    &transition.state,
                    &transition.cards,
                    Seat(1),
                    &Action::Play(vec![single]),
                )
                .expect("seat 1 leads the next single");
        }
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 6♠");
        }
        let lead = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Eight, Suit::Spades),
                ]),
            )
            .expect("seat 1 leads the pair of 8s");
        assert_eq!(lead.state.turn(), Seat(2));
        assert!(
            !module
                .legal_actions(&lead.state, &lead.cards, Seat(2))
                .is_empty(),
            "a lead pair over three discarded singles is playable"
        );
    }

    #[test]
    fn restored_state_whose_first_play_beat_no_subset_of_a_larger_discard_refuses() {
        // The guards above cover a discard holding as many cards
        // as the combination on the table, or one more. The same
        // argument covers every non-empty discard smaller than a
        // whole dealt hand: when the owner still holds 13 minus
        // the combination — their first play of the hand — the
        // combination is a beating play, not a lead. A lead over
        // a non-empty discard belongs to the previous round's
        // final owner, who already played that combination into
        // the discard, unless that owner finished on it and the
        // lead passed to the next active seat; but a finisher
        // played all 13 cards `Init` dealt them and the lead
        // reset moves their final combination into the discard,
        // so the discard would hold at least 13 cards. `Play` in
        // `spec/BigTwo.tla` moves the beaten combination — the
        // same size, since a round keeps one card count — into
        // the discard and no card leaves it, so some
        // combination-sized subset of the discard is a legal
        // combination weaker than the one on the table. A
        // restored discard containing no such subset was never
        // beaten by the owner's first play and must refuse.
        let module = engine();
        let cards = mockup_deal();
        // Seat 1 (the previous winner) wins three single-card
        // rounds (3♣, 5♠, 9♦, everyone passing), leads the pair
        // of 8s, seat 2 passes, and seat 3 beats it with the
        // pair of queens as their first play of the hand, holding
        // 13 - 2 = 11 cards with five cards in the discard: the
        // three singles and the pair of 8s.
        let base = initial_state(&cards, OpeningRule::PreviousWinnerLeads(Seat(1)));
        let mut transition = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        for single in [
            card(Rank::Five, Suit::Spades),
            card(Rank::Nine, Suit::Diamonds),
        ] {
            for seat in [Seat(2), Seat(3), Seat(4)] {
                transition = module
                    .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                    .expect("pass on the single");
            }
            transition = module
                .apply(
                    &transition.state,
                    &transition.cards,
                    Seat(1),
                    &Action::Play(vec![single]),
                )
                .expect("seat 1 leads the next single");
        }
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 9♦");
        }
        transition = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Eight, Suit::Spades),
                ]),
            )
            .expect("seat 1 leads the pair of 8s");
        transition = module
            .apply(&transition.state, &transition.cards, Seat(2), &Action::Pass)
            .expect("seat 2 passes on the pair of 8s");
        let beating = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(3),
                &Action::Play(vec![
                    card(Rank::Queen, Suit::Hearts),
                    card(Rank::Queen, Suit::Spades),
                ]),
            )
            .expect("seat 3 beats the pair of 8s");
        assert_eq!(beating.state.turn(), Seat(4));
        assert!(
            !module
                .legal_actions(&beating.state, &beating.cards, Seat(4))
                .is_empty(),
            "the genuine beating pair over a five-card discard is playable"
        );

        // Tamper: the pair of 8s in the discard is swapped for
        // seat 4's kings. The discard's only pair is stronger
        // than the queens on the table, so no subset of it was
        // beaten by seat 3's first play.
        let mut stronger = beating.cards.clone();
        for discarded in [
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ] {
            stronger
                .move_card(discarded, Zone::Discard, Zone::Hand(Seat(4)))
                .expect("return the discarded card to seat 4");
        }
        for king in [
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Hearts),
        ] {
            stronger
                .move_card(king, Zone::Hand(Seat(4)), Zone::Discard)
                .expect("discard a king from seat 4 instead");
        }
        assert!(
            module
                .legal_actions(&beating.state, &stronger, Seat(4))
                .is_empty(),
            "no legal actions when no subset of a larger discard is weaker"
        );
        assert_eq!(
            module.automatic_action(&beating.state, &stronger, Seat(4)),
            None
        );
        assert_eq!(
            module
                .apply(&beating.state, &stronger, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );

        // Tamper: the discard holds no pair at all — the pair of
        // 8s swapped for seat 4's 6♣ and K♥ — so no pair was
        // beaten, even though its singles are weaker than the
        // queens.
        let mut not_a_pair = beating.cards.clone();
        for discarded in [
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ] {
            not_a_pair
                .move_card(discarded, Zone::Discard, Zone::Hand(Seat(4)))
                .expect("return the discarded card to seat 4");
        }
        for replacement in [card(Rank::Six, Suit::Clubs), card(Rank::King, Suit::Hearts)] {
            not_a_pair
                .move_card(replacement, Zone::Hand(Seat(4)), Zone::Discard)
                .expect("discard a card from seat 4 instead");
        }
        assert!(
            module
                .legal_actions(&beating.state, &not_a_pair, Seat(4))
                .is_empty(),
            "no legal actions when a larger discard holds no beaten pair"
        );
        assert_eq!(
            module.automatic_action(&beating.state, &not_a_pair, Seat(4)),
            None
        );
        assert_eq!(
            module
                .apply(&beating.state, &not_a_pair, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination)
        );

        // Control: a five-card discard is ordinary when the
        // owner has played before — it is earlier rounds' cards
        // under a lead play. Seat 1 wins five single-card rounds
        // (3♣, 5♠, 6♠, 9♦, 10♥, everyone passing) and leads the
        // pair of 8s over the five discarded singles, holding
        // 13 - 5 - 2 = 6 cards.
        let mut transition = module
            .apply(
                &base,
                &cards,
                Seat(1),
                &Action::Play(vec![card(Rank::Three, Suit::Clubs)]),
            )
            .expect("the previous winner opens");
        for single in [
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Spades),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Ten, Suit::Hearts),
        ] {
            for seat in [Seat(2), Seat(3), Seat(4)] {
                transition = module
                    .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                    .expect("pass on the single");
            }
            transition = module
                .apply(
                    &transition.state,
                    &transition.cards,
                    Seat(1),
                    &Action::Play(vec![single]),
                )
                .expect("seat 1 leads the next single");
        }
        for seat in [Seat(2), Seat(3), Seat(4)] {
            transition = module
                .apply(&transition.state, &transition.cards, seat, &Action::Pass)
                .expect("pass on 10♥");
        }
        let lead = module
            .apply(
                &transition.state,
                &transition.cards,
                Seat(1),
                &Action::Play(vec![
                    card(Rank::Eight, Suit::Hearts),
                    card(Rank::Eight, Suit::Spades),
                ]),
            )
            .expect("seat 1 leads the pair of 8s");
        assert_eq!(lead.state.turn(), Seat(2));
        assert!(
            !module
                .legal_actions(&lead.state, &lead.cards, Seat(2))
                .is_empty(),
            "a lead pair over five discarded singles is playable"
        );
    }

    #[test]
    fn restored_state_whose_first_play_over_a_large_discard_beat_no_subset_refuses() {
        // PR #881 exempted every discard of 13 or more cards from
        // the first-play guard, because a finisher's 13 dealt
        // cards all sit in the discard after the lead reset. But
        // that lead passes only to the next active seat clockwise
        // from the most recent finisher (the lead-reset branches
        // of `Play`/`Pass` in `spec/BigTwo.tla`). A first play
        // over a large discard by any other seat — nobody has
        // finished, or the finisher handed the lead elsewhere —
        // is still a beating play, so some combination-sized
        // subset of the discard is a legal combination weaker
        // than the one on the table. A restored discard with no
        // such subset was never beaten by the owner's first play
        // and must refuse, however large it is.
        let module = engine();
        // Fifteen discarded cards holding no pair weaker than
        // queens: one card of each rank below a queen (3♦ among
        // them, as a done opening requires), the four kings, and
        // two aces. The only pairs in it are stronger than the
        // pair of queens on the table.
        let unbeaten_discard = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Ace, Suit::Diamonds),
        ];
        // The same discard with two kings swapped for two more
        // 8s, so a pair of 8s in it was beaten by the queens.
        let beaten_discard: Vec<Card> = unbeaten_discard
            .iter()
            .map(|discarded| match *discarded {
                discarded if discarded == card(Rank::King, Suit::Hearts) => {
                    card(Rank::Eight, Suit::Hearts)
                }
                discarded if discarded == card(Rank::King, Suit::Spades) => {
                    card(Rank::Eight, Suit::Diamonds)
                }
                other => other,
            })
            .collect();
        // Seat 3 owns the pair of queens and holds 13 - 2 = 11
        // cards, so it is their first play of the hand; seat 4
        // is to act. Every card outside the kept hands and the
        // table is the discard named above.
        let restored = |discard: &[Card],
                        sizes: [usize; SEATS as usize],
                        finish_order: Vec<Seat>,
                        passed: [bool; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn: Seat(4),
                current_play: current,
                current_owner: Some(Seat(3)),
                passed,
                finish_order,
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Control: the discard holds the pair of 8s the queens
        // beat, so the first play over 15 discarded cards is
        // playable with nobody finished.
        let (cards, state) = restored(
            &beaten_discard,
            [8, 8, 11, 8],
            Vec::new(),
            [false, true, false, false],
        );
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "the genuine beating pair over a 15-card discard is playable"
        );

        // Control: seat 2 finished and handed the lead to seat 3,
        // the next active seat clockwise, so seat 3's first play
        // is that lead and need not have beaten anything in the
        // discard.
        let (cards, state) = restored(
            &unbeaten_discard,
            [12, 0, 11, 12],
            vec![Seat(2)],
            [false; SEATS as usize],
        );
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a first-play lead handed on by the finisher is playable"
        );

        // Nobody has finished, so no finisher handed seat 3 the
        // lead; and with seat 1 finished the lead passed to
        // seat 2, not seat 3. Either way the queens are a
        // beating play over a discard holding no weaker pair.
        for (sizes, finish_order) in [
            ([8, 8, 11, 8], Vec::new()),
            ([0, 12, 11, 12], vec![Seat(1)]),
        ] {
            let (cards, state) = restored(
                &unbeaten_discard,
                sizes,
                finish_order,
                [false, true, false, false],
            );
            assert!(
                module.legal_actions(&state, &cards, Seat(4)).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, Seat(4)), None);
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(4), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_with_a_pass_beyond_the_turn_on_a_handed_on_first_play_lead_refuses() {
        // PR #882 exempted a first play handed on by the most
        // recent finisher from the beat-a-discard-subset guard,
        // because it may be that lead. But when the discard holds
        // no weaker combination-sized subset, that first play
        // cannot be a beating play — `Play` would have moved the
        // beaten combination into the discard — so it is provably
        // the handed-on lead itself. The lead reset clears every
        // pass (`LeadResetExact` in `spec/BigTwo.tla`), so only
        // seats clockwise between its owner and the seat to act
        // can have passed on it. A passed seat beyond the turn
        // never acted in this round, yet would stay locked out
        // of it, so such a restored state must refuse.
        let module = engine();
        // Fifteen discarded cards holding no pair weaker than
        // queens: one card of each rank below a queen (3♦ among
        // them, as a done opening requires), the four kings, and
        // two aces. The only pairs in it are stronger than the
        // pair of queens on the table.
        let unbeaten_discard = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Ace, Suit::Diamonds),
        ];
        // The same discard with two kings swapped for two more
        // 8s, so a pair of 8s in it was beaten by the queens.
        let beaten_discard: Vec<Card> = unbeaten_discard
            .iter()
            .map(|discarded| match *discarded {
                discarded if discarded == card(Rank::King, Suit::Hearts) => {
                    card(Rank::Eight, Suit::Hearts)
                }
                discarded if discarded == card(Rank::King, Suit::Spades) => {
                    card(Rank::Eight, Suit::Diamonds)
                }
                other => other,
            })
            .collect();
        // Seat 2 finished and handed the lead to seat 3, the
        // next active seat clockwise. Seat 3 owns the pair of
        // queens and holds 13 - 2 = 11 cards, so it is their
        // first play of the hand. Every card outside the kept
        // hands and the table is the discard named above.
        let restored = |discard: &[Card], turn: Seat, passed: [bool; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip([12, 0, 11, 12]) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn,
                current_play: current,
                current_owner: Some(Seat(3)),
                passed,
                finish_order: vec![Seat(2)],
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Control: the discard holds the pair of 8s the queens
        // beat, so the first play may be a beating play and a
        // pass beyond the turn (seat 1, with seat 4 to act) is
        // ordinary round history.
        let (cards, state) = restored(&beaten_discard, Seat(4), [true, false, false, false]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a beating first play with a pass beyond the turn is playable"
        );

        // Control: over the unbeaten discard the queens are the
        // handed-on lead, and seat 4 — clockwise between the
        // owner and seat 1 to act — has passed on it.
        let (cards, state) = restored(&unbeaten_discard, Seat(1), [false, false, false, true]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(1)).is_empty(),
            "the handed-on lead with only a between-seats pass is playable"
        );

        // Over the unbeaten discard the queens are provably the
        // lead, so seat 1 cannot have passed on them while
        // seat 4 is still to act.
        let (cards, state) = restored(&unbeaten_discard, Seat(4), [true, false, false, false]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(4)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );
    }

    #[test]
    fn restored_state_with_a_pass_beyond_the_turn_on_a_provably_lead_play_refuses() {
        // PR #884 refused a pass beyond the turn only on a
        // handed-on first play that was provably the lead. The
        // argument is general: whenever the discard holds no
        // weaker combination-sized subset, the combination on
        // the table cannot be a beating play — `Play` would
        // have moved the beaten combination into the discard,
        // and no card ever leaves it — so it is the lead play
        // of its round whoever owns it. The lead reset clears
        // every pass (`LeadResetExact` in `spec/BigTwo.tla`), so
        // only seats clockwise between its owner and the seat
        // to act can have passed on it. A passed seat beyond
        // the turn never acted in this round, yet would stay
        // locked out of it, so such a restored state must
        // refuse even when the owner has played before and
        // nobody has finished.
        let module = engine();
        // Fifteen discarded cards holding no pair weaker than
        // queens: one card of each rank below a queen (3♦ among
        // them, as a done opening requires), the four kings, and
        // two aces. The only pairs in it are stronger than the
        // pair of queens on the table.
        let unbeaten_discard = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Ace, Suit::Diamonds),
        ];
        // The same discard with two kings swapped for two more
        // 8s, so a pair of 8s in it was beaten by the queens.
        let beaten_discard: Vec<Card> = unbeaten_discard
            .iter()
            .map(|discarded| match *discarded {
                discarded if discarded == card(Rank::King, Suit::Hearts) => {
                    card(Rank::Eight, Suit::Hearts)
                }
                discarded if discarded == card(Rank::King, Suit::Spades) => {
                    card(Rank::Eight, Suit::Diamonds)
                }
                other => other,
            })
            .collect();
        // Seat 3 owns the pair of queens and holds eight cards,
        // so they have played before this round; nobody has
        // finished. Every card outside the kept hands and the
        // table is the discard named above.
        let restored = |discard: &[Card], turn: Seat, passed: [bool; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip([9, 9, 8, 9]) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn,
                current_play: current,
                current_owner: Some(Seat(3)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Control: the discard holds the pair of 8s the queens
        // beat, so the queens may be a beating play and a pass
        // beyond the turn (seat 1, with seat 4 to act) is
        // ordinary round history.
        let (cards, state) = restored(&beaten_discard, Seat(4), [true, false, false, false]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a beating play with a pass beyond the turn is playable"
        );

        // Control: over the unbeaten discard the queens are the
        // lead, and seat 4 — clockwise between the owner and
        // seat 1 to act — has passed on them.
        let (cards, state) = restored(&unbeaten_discard, Seat(1), [false, false, false, true]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(1)).is_empty(),
            "the lead with only a between-seats pass is playable"
        );

        // Over the unbeaten discard the queens are provably the
        // lead, so seat 1 cannot have passed on them while
        // seat 4 is still to act.
        let (cards, state) = restored(&unbeaten_discard, Seat(4), [true, false, false, false]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(4)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );
    }

    #[test]
    fn restored_state_whose_opening_leader_first_play_sits_over_a_discard_refuses() {
        // Under `PreviousWinnerLeads` the previous winner plays
        // the opening combination, so their first play of the
        // hand is that opening lead and sits over an empty
        // discard: nothing has been beaten or passed around
        // yet, and nobody can have finished before the leader
        // ever played. The first-play guard alone still accepts
        // the winner's first play over a non-empty discard when
        // the discard holds a weaker combination-sized subset,
        // as if it were a beating play, or through the finisher
        // hand-on exemption, as if the lead had been handed to
        // them. Both name a hand whose opening play came from
        // somebody else, so they must refuse.
        let module = engine();
        // A pair of 4s the pair of queens on the table beats.
        let beaten_discard = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        // Fifteen discarded cards, still holding that pair.
        let large_discard = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        // Seat 1 led the hand as the previous winner. The pair
        // of queens is on the table; `owner` holds eleven
        // cards, so it is their first play unless `hand_sizes`
        // says otherwise. Every card outside the kept hands and
        // the table is the discard named above.
        let restored = |discard: &[Card],
                        owner: Seat,
                        turn: Seat,
                        hand_sizes: [usize; SEATS as usize],
                        finish_order: Vec<Seat>| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::PreviousWinnerLeads(Seat(1)),
                stop_on_first_out: false,
                turn,
                current_play: current,
                current_owner: Some(owner),
                passed: [false; SEATS as usize],
                finish_order,
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Control: the winner's opening play over an empty
        // discard.
        let (cards, state) = restored(&[], Seat(1), Seat(2), [11, 13, 13, 13], Vec::new());
        assert!(
            !module.legal_actions(&state, &cards, Seat(2)).is_empty(),
            "the opening play over an empty discard is playable"
        );

        // Control: another seat's first play beating the pair
        // of 4s in the discard, after the winner opened with
        // that pair (eleven cards left).
        let (cards, state) = restored(
            &beaten_discard,
            Seat(2),
            Seat(3),
            [11, 11, 13, 13],
            Vec::new(),
        );
        assert!(
            !module.legal_actions(&state, &cards, Seat(3)).is_empty(),
            "another seat's first play may beat the discard"
        );

        // Control: the winner has played before (nine cards
        // left), so the queens may sit over the discard.
        let (cards, state) = restored(
            &beaten_discard,
            Seat(1),
            Seat(2),
            [9, 13, 13, 13],
            Vec::new(),
        );
        assert!(
            !module.legal_actions(&state, &cards, Seat(2)).is_empty(),
            "the winner's later play over a discard is playable"
        );

        // The winner's first play over the beaten pair: the
        // queens cannot be a beating play, because the winner
        // led the hand and nothing was on the table before
        // their opening combination.
        let (cards, state) = restored(
            &beaten_discard,
            Seat(1),
            Seat(2),
            [11, 13, 13, 11],
            Vec::new(),
        );
        assert!(
            module.legal_actions(&state, &cards, Seat(2)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(2)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(2), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );

        // The same first play dressed as a lead handed on by
        // seat 4, the most recent finisher: nobody finished
        // before the opening leader ever played.
        let (cards, state) = restored(
            &large_discard,
            Seat(1),
            Seat(2),
            [11, 12, 12, 0],
            vec![Seat(4)],
        );
        assert!(
            module.legal_actions(&state, &cards, Seat(2)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(
            module
                .apply(&state, &cards, Seat(2), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );
    }

    #[test]
    fn restored_state_whose_beating_play_outgrew_the_discard_refuses() {
        // A passed seat beyond the turn proves the combination
        // on the table is a beating play: a lead admits no such
        // pass (the lead reset clears every pass, and only seats
        // clockwise between the owner and the seat to act can
        // have passed on a lead). `Play` moves the beaten
        // combination into the discard, and every card the
        // owner played before this combination is in the
        // discard too — each earlier combination was beaten or
        // cleared by a lead reset. The two are disjoint, since
        // an owner cannot beat their own combination (the turn
        // never returns to the current owner), so the discard
        // holds at least as many cards as the owner has played
        // in total: 13 minus their cards left. A smaller
        // discard under a pass beyond the turn was never beaten
        // by the combination on the table.
        let module = engine();
        // Four discarded cards holding a pair of 4s the pair of
        // queens on the table beats, with 3♦ among them as a
        // done opening requires.
        let small_discard = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
        ];
        // The same discard grown to six cards, as many as the
        // owner below has played in total.
        let mut grown_discard = small_discard.clone();
        grown_discard.push(card(Rank::Six, Suit::Clubs));
        grown_discard.push(card(Rank::Seven, Suit::Clubs));
        // Seat 3 owns the pair of queens and holds seven cards,
        // so they have played six cards in total, four of them
        // before the queens. Every card outside the kept hands
        // and the table is the discard named above.
        let restored = |discard: &[Card],
                        turn: Seat,
                        passed: [bool; SEATS as usize],
                        hand_sizes: [usize; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn,
                current_play: current,
                current_owner: Some(Seat(3)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Control: over the grown discard the queens may be a
        // beating play — the owner's four earlier cards and the
        // beaten pair all fit in it, and seat 2 has played three
        // cards, so seat 2 may have owned that pair — so a pass
        // beyond the turn (seat 1, with seat 4 to act) is
        // ordinary round history.
        let (cards, state) = restored(
            &grown_discard,
            Seat(4),
            [true, false, false, false],
            [13, 10, 8, 13],
        );
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a beating play the discard can hold is playable"
        );

        // Control: over the small discard the queens may be
        // the lead the owner won by leading alone while
        // everyone else passed, and seat 4 — clockwise between
        // the owner and seat 1 to act — has passed on them.
        let (cards, state) = restored(
            &small_discard,
            Seat(1),
            [false, false, false, true],
            [13, 13, 7, 13],
        );
        assert!(
            !module.legal_actions(&state, &cards, Seat(1)).is_empty(),
            "the lead over the owner's own discard is playable"
        );

        // Over the small discard, seat 1 passed beyond the
        // turn (seat 4 to act) makes the queens a beating
        // play, but everyone else still holds all 13 cards:
        // the four discarded cards are exactly the owner's
        // earlier plays, so nothing was on the table for the
        // queens to beat.
        let (cards, state) = restored(
            &small_discard,
            Seat(4),
            [true, false, false, false],
            [13, 13, 7, 13],
        );
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(4)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );
    }

    #[test]
    fn restored_state_whose_beaten_combination_nobody_played_refuses() {
        // Where the guards above prove the combination on the
        // table is a beating play — a passed seat beyond the
        // turn, or a first play over a non-empty discard that
        // is not a finisher hand-on — the beaten combination
        // had an owner other than the current owner, since an
        // owner cannot beat their own combination. That seat
        // played at least as many cards as the combination
        // holds. Bounding the other seats' played cards only
        // in total still accepts a beating pair whose beaten
        // pair was supposedly played one card apiece by two
        // seats.
        let module = engine();
        // Discarded cards holding a pair of 4s the pair of
        // queens on the table beats, with 3♦ among them as a
        // done opening requires.
        let discard = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
        ];
        // Seat 3 owns the pair of queens. Every card outside
        // the kept hands and the table is the discard named
        // above, truncated to fit the hand sizes.
        let restored = |discard_len: usize,
                        passed: [bool; SEATS as usize],
                        hand_sizes: [usize; SEATS as usize]| {
            let discard = &discard[..discard_len];
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn: Seat(4),
                current_play: current,
                current_owner: Some(Seat(3)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Control: seat 1 passed beyond the turn (seat 4 to
        // act) makes the queens a beating play, and seat 2
        // has played three cards, so seat 2 may have owned the
        // beaten pair.
        let (cards, state) = restored(6, [true, false, false, false], [13, 10, 8, 13]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a beating play somebody could have been beaten by is playable"
        );

        // The same pass beyond the turn, but seats 2 and 4
        // have each played only one card and seat 1 none:
        // the discard is large enough and holds a weaker
        // pair, yet no seat ever played that pair.
        let (cards, state) = restored(6, [true, false, false, false], [13, 12, 7, 12]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(4)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );

        // Control: the queens are seat 3's first play (eleven
        // cards left) over a four-card discard, and seat 2
        // has played three cards, so seat 2 may have owned the
        // beaten pair.
        let (cards, state) = restored(4, [false, false, false, false], [13, 10, 11, 12]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a first play beating a pair somebody played is playable"
        );

        // The same first play over a three-card discard, but
        // every other seat has played only one card: nobody
        // ever played the beaten pair.
        let (cards, state) = restored(3, [false, false, false, false], [12, 12, 11, 12]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
    }

    #[test]
    fn restored_state_whose_beaten_combination_owner_has_passed_refuses() {
        // Where the guards above prove the combination on the
        // table is a beating play, PR #892 requires some other
        // seat to have played at least as many cards as the
        // combination holds, since that seat owned the beaten
        // combination. That owner has not passed: a seat passed
        // beyond the turn passed earlier in this round and a
        // passed seat is locked out of the round, so it cannot
        // have played the beaten combination after passing; and
        // a seat passed between the owner and the turn cannot
        // have owned it either, because every active seat
        // clockwise between the beaten owner and the current
        // owner passed on the beaten combination (any play of
        // theirs would be the combination that was beaten), so
        // the seat to act — active and unpassed — would be one
        // of those passed seats. A restored state whose only
        // seat that played enough cards has passed was never
        // beaten by the combination on the table.
        let module = engine();
        // Discarded cards holding a pair of 4s the pair of
        // queens on the table beats, with 3♦ among them as a
        // done opening requires.
        let discard = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
        ];
        // Seat 3 owns the pair of queens. Every card outside
        // the kept hands and the table is the discard named
        // above, truncated to fit the hand sizes.
        let restored = |discard_len: usize,
                        turn: Seat,
                        passed: [bool; SEATS as usize],
                        hand_sizes: [usize; SEATS as usize]| {
            let discard = &discard[..discard_len];
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn,
                current_play: current,
                current_owner: Some(Seat(3)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Control: seat 1 passed beyond the turn (seat 4 to
        // act) makes the queens a beating play, and unpassed
        // seat 2 has played three cards, so seat 2 may have
        // owned the beaten pair.
        let (cards, state) = restored(6, Seat(4), [true, false, false, false], [13, 10, 8, 13]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a beating play an unpassed seat could have been beaten by is playable"
        );

        // The same pass beyond the turn, but only passed
        // seat 1 has played two cards; seats 2 and 4 still
        // hold all 13. Seat 1 passed earlier in the round and
        // was locked out of it, so nobody played the beaten
        // pair.
        let (cards, state) = restored(6, Seat(4), [true, false, false, false], [11, 13, 7, 13]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(4)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );

        // Seat 2 passed beyond the turn (seat 1 to act, seat 4
        // passed between the owner and the turn) likewise
        // makes the queens a beating play, but only seat 4,
        // passed between, has played two cards. Had seat 4
        // owned the beaten pair, seats 1 and 2 would both
        // have passed on it before seat 3 could beat it, so
        // seat 1 could not be to act unpassed.
        let (cards, state) = restored(6, Seat(1), [false, true, false, true], [13, 13, 7, 11]);
        assert!(
            module.legal_actions(&state, &cards, Seat(1)).is_empty(),
            "no legal actions against {state:?}"
        );

        // Control: the queens are seat 3's first play (eleven
        // cards left) over a four-card discard, seat 1 has
        // passed beyond the turn, and unpassed seat 2 has
        // played two cards beating seat 4's earlier pair, so
        // seat 2 may have owned the beaten pair.
        let (cards, state) = restored(4, Seat(4), [true, false, false, false], [13, 11, 11, 11]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a first play beating a pair an unpassed seat played is playable"
        );

        // The same first play, but only passed seat 1 has
        // played two cards and seats 2 and 4 one apiece:
        // nobody who could still play in this round ever
        // played the beaten pair.
        let (cards, state) = restored(4, Seat(4), [true, false, false, false], [11, 12, 11, 12]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
    }

    #[test]
    fn restored_state_whose_beaten_combination_owner_is_screened_refuses() {
        // Where the guards above prove the combination on the
        // table is a beating play, PR #893 requires the beaten
        // combination's owner to be some other, unpassed seat
        // that played at least as many cards as the combination
        // holds. But every active seat clockwise between that
        // owner and the current owner acted on the beaten
        // combination before the current owner beat it, and any
        // play of theirs would be the combination that was
        // beaten — so each such seat passed, or had already
        // finished. A qualifying seat screened by an active,
        // unpassed seat never had its combination beaten by the
        // combination on the table.
        let module = engine();
        // Discarded cards holding a pair of 4s the pair of
        // queens on the table beats, with 3♦ among them as a
        // done opening requires.
        let discard = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
        ];
        // Seat 3 owns the pair of queens, seat 4 is to act.
        // Every card outside the kept hands and the table is
        // the discard named above, truncated to fit the hand
        // sizes.
        let restored = |discard_len: usize,
                        passed: [bool; SEATS as usize],
                        hand_sizes: [usize; SEATS as usize]| {
            let discard = &discard[..discard_len];
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn: Seat(4),
                current_play: current,
                current_owner: Some(Seat(3)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // The queens are seat 3's first play (eleven cards
        // left) over a four-card discard. Seats 1 and 4 have
        // each played two cards, but seat 2 — clockwise
        // between seat 1 and seat 3, and between seat 4 and
        // seat 3 — is active and unpassed, still holding all
        // 13: seat 2 acted on either seat's pair before seat 3
        // could beat it, and neither passed nor played, so
        // nobody's pair was there for the queens to beat.
        let (cards, state) = restored(4, [false; SEATS as usize], [11, 13, 11, 11]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(4)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );

        // Control: the same first play with seat 2 passed on
        // seat 1's pair, so seat 1 may have owned the beaten
        // pair.
        let (cards, state) = restored(4, [false, true, false, false], [11, 13, 11, 11]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a first play beating a pair nobody was screened from is playable"
        );

        // Seat 1 passed beyond the turn makes the queens a
        // beating play, and only seat 4 has played two cards —
        // but unpassed seat 2, still holding all 13, sits
        // clockwise between seat 4 and seat 3 and acted on
        // seat 4's pair before seat 3 could beat it.
        let (cards, state) = restored(6, [true, false, false, false], [13, 13, 7, 11]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );

        // Control: seat 2 passed as well, so seat 4 may have
        // owned the beaten pair.
        let (cards, state) = restored(6, [true, true, false, false], [13, 13, 7, 11]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a beating play an unscreened seat could have been beaten by is playable"
        );
    }

    #[test]
    fn restored_state_whose_beaten_combination_owner_finished_earlier_refuses() {
        // Where the guards above prove the combination on the
        // table is a beating play, PR #894 requires the beaten
        // combination's owner to be some other, unpassed,
        // unscreened seat that played at least as many cards as
        // the combination holds. A finished seat can only have
        // owned it if it is the most recent finisher other than
        // the current owner: any later finisher played a
        // combination after it — beating it, or leading after a
        // reset cleared it — and that later combination, not
        // the earlier finisher's, is the one the current owner
        // beat. A finisher after the current play would itself
        // be the current owner, since its play would have taken
        // the table.
        let module = engine();
        // Discarded cards holding a pair of 4s the pair of
        // queens on the table beats, with 3♦ among them as a
        // done opening requires. Every card outside the kept
        // hands and the table is discarded too.
        let discard = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        // Seat 2 owns the pair of queens as its first play
        // (eleven cards left), seat 4 is to act holding twelve,
        // and seats 1 and 3 have finished. Seat 1 is unscreened
        // (nobody sits clockwise between it and seat 2) while
        // seat 3 is screened by active, unpassed seat 4, and
        // seat 4 has played only one card — so seat 1 is the
        // only seat that could have owned a beaten pair.
        let restored = |finish_order: Vec<Seat>, hand_sizes: [usize; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn: Seat(4),
                current_play: current,
                current_owner: Some(Seat(2)),
                passed: [false; SEATS as usize],
                finish_order,
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Seat 1 finished before seat 3, so seat 3 played a
        // combination after seat 1's last one and seat 1's pair
        // was no longer on the table for the queens to beat:
        // nobody played the beaten pair, and the first play
        // over the discard must refuse. (It is not a lead handed
        // on by the most recent finisher either — that lead
        // belongs to seat 4, the next active seat clockwise
        // from seat 3.)
        let (cards, state) = restored(vec![Seat(1), Seat(3)], [0, 11, 0, 12]);
        assert!(
            module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(4)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(4), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );

        // Control: the same cards with seat 1 the most recent
        // finisher, so its pair may be the one the queens beat
        // (or the queens are the lead it handed to seat 2).
        let (cards, state) = restored(vec![Seat(3), Seat(1)], [0, 11, 0, 12]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a first play after the most recent finisher is playable"
        );

        // Control: seat 4 has played two cards and is
        // unscreened (finished seat 1 sits clockwise between it
        // and seat 2), so seat 4 may have owned the beaten pair
        // even though seat 1 finished earlier.
        let (cards, state) = restored(vec![Seat(1), Seat(3)], [0, 11, 0, 11]);
        assert!(
            !module.legal_actions(&state, &cards, Seat(4)).is_empty(),
            "a beating play an active seat could have been beaten by is playable"
        );
    }

    #[test]
    fn restored_state_whose_only_weaker_discard_combination_holds_opening_card_refuses() {
        // Where the guards above prove the combination on the
        // table is a beating play, some combination-sized subset
        // of the discard is the weaker combination it beat.
        // Under the 3♦ rule a beaten combination containing 3♦
        // would be the opening combination itself — 3♦ is
        // played once, in the opening play — so nothing was
        // played before it and the discard holds exactly that
        // combination. When the discard holds more cards than
        // the combination on the table, the beaten combination
        // therefore cannot contain 3♦, and a weaker subset
        // holding it proves no beat.
        let module = engine();
        // Seat 2 owns the pair of queens as its first play
        // (eleven cards left) over a non-empty discard, so the
        // queens beat a pair in the discard; seat 3 is to act
        // and seat 1 is the unscreened beaten-pair owner. The
        // discard is exactly the named cards: the hands take
        // every other card.
        let restored = |discard: &[Card], hand_sizes: [usize; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            assert!(rest.next().is_none(), "hands take every non-discard card");
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn: Seat(3),
                current_play: current,
                current_owner: Some(Seat(2)),
                passed: [false; SEATS as usize],
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // The discard's only weaker pair is the pair of 3s
        // holding 3♦, with a fourth card beside it: that pair
        // was the opening combination, so a play beating it
        // would leave the discard holding exactly the pair.
        // The extra discarded card was played by nobody the
        // queens could have beaten, and the state must refuse.
        let (cards, state) = restored(
            &[
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Four, Suit::Diamonds),
            ],
            [11, 11, 13, 12],
        );
        assert!(
            module.legal_actions(&state, &cards, Seat(3)).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, Seat(3)), None);
        assert_eq!(
            module
                .apply(&state, &cards, Seat(3), &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );

        // Control: the discard is exactly the opening pair of
        // 3s, so the queens may have beaten the opening play
        // itself.
        let (cards, state) = restored(
            &[
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
            ],
            [11, 11, 13, 13],
        );
        assert!(
            !module.legal_actions(&state, &cards, Seat(3)).is_empty(),
            "beating the opening combination itself is playable"
        );

        // Control: the discard holds 3♦ beside a weaker pair
        // of 4s that does not contain it, so that pair may be
        // the one the queens beat: seat 1 opened with the
        // single 3♦ everyone passed on, then led the pair.
        let (cards, state) = restored(
            &[
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Four, Suit::Clubs),
                card(Rank::Four, Suit::Diamonds),
            ],
            [10, 11, 13, 13],
        );
        assert!(
            !module.legal_actions(&state, &cards, Seat(3)).is_empty(),
            "a weaker discard combination without 3♦ is playable"
        );
    }

    #[test]
    fn restored_state_whose_fresh_lead_opening_leader_played_only_the_opening_refuses() {
        // Under the previous-winner rule the winner plays the
        // opening combination (`Init` names them to act and
        // `Play` sets `opening_done`), so a fresh-lead leader
        // who is that winner and still holds 12 cards has
        // played exactly one card: the opening single. The
        // lead-reset branches of `Play` and `Pass` name such a
        // leader only as the owner everyone else passed on —
        // the opening single itself, leaving the discard
        // holding exactly that card — or as the next active
        // seat clockwise from a finisher who went out on the
        // combination everyone passed on. Over a discard of
        // more than one card with no such hand-on, another
        // card was played after the opening, beating it or in
        // a later round, so the final combination was not the
        // winner's and the lead cannot have reset to them.
        let module = engine();
        // Kept hands are slices of the deck without 3♦, so 3♦
        // is in the discard as a done 3♦ opening requires;
        // the discard is every card outside the kept hands.
        let deck: Vec<Card> = Card::standard_deck()
            .into_iter()
            .filter(|card| *card != opening_card())
            .collect();
        let restored = |sizes: [usize; SEATS as usize],
                        opening: OpeningRule,
                        turn: Seat,
                        finish_order: Vec<Seat>| {
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = deck.iter();
            for (hand, size) in hands.iter_mut().zip(sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let cards = hands_as_dealt(hands);
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn,
                current_play: Vec::new(),
                current_owner: None,
                passed: [false; SEATS as usize],
                finish_order,
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Controls: the opening single is the whole discard
        // and everyone passed on it; a finisher in seat 4
        // handed the lead on to the winner in seat 1, who
        // played only the opening single before that; the
        // fresh leader is not the opening leader, so their
        // single may have beaten the opening single; and
        // under the 3♦ rule the leader's single may likewise
        // have beaten the 3♦ opening.
        for (cards, state) in [
            restored(
                [12, 13, 13, 13],
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                Seat(1),
                Vec::new(),
            ),
            restored(
                [12, 13, 12, 0],
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                Seat(1),
                vec![Seat(4)],
            ),
            restored(
                [12, 12, 13, 13],
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                Seat(2),
                Vec::new(),
            ),
            restored(
                [12, 12, 13, 13],
                OpeningRule::ThreeOfDiamonds,
                Seat(1),
                Vec::new(),
            ),
        ] {
            assert!(
                !module
                    .legal_actions(&state, &cards, state.turn())
                    .is_empty(),
                "valid fresh lead against {state:?}"
            );
        }

        // The winner in seat 1 holds 12 cards over a two-card
        // discard: their opening single was beaten by seat
        // 2's single, so the lead reset to seat 2, not back
        // to seat 1. With seat 2 finished instead, the lead
        // handed on from them belongs to seat 3, not to the
        // winner who played only the opening single.
        for (cards, state) in [
            restored(
                [12, 12, 13, 13],
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                Seat(1),
                Vec::new(),
            ),
            restored(
                [12, 0, 13, 12],
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                Seat(1),
                vec![Seat(2)],
            ),
        ] {
            let turn = state.turn();
            let play = vec![cards_in(&cards, turn)[0]];
            assert!(
                module.legal_actions(&state, &cards, turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_opening_leader_second_play_beat_nothing_refuses() {
        // Under the previous-winner rule the winner plays the
        // opening combination (`Init` names them to act and
        // `Play` sets `opening_done`), so a combination owner
        // who is that winner and had played exactly one card
        // before the combination on the table played only the
        // opening single. Over a discard of more than that
        // card the combination cannot be a lead they own:
        // everyone passing on the opening single leaves a
        // one-card discard, and any later round's final
        // combination was somebody else's. Unless a finisher
        // handed them the lead — the next active seat
        // clockwise from the most recent finisher, over at
        // least that finisher's 13 discarded cards — it is a
        // beating play, so the discard holds the weaker
        // combination it beat, played by an eligible beaten
        // owner, beside the opening single and, for a
        // multi-card combination, at least one more card from
        // the opening round (the opening was beaten, or the
        // winner would be leading over its single card).
        let module = engine();
        // The pair of queens is on the table, owned by seat 1,
        // who holds ten cards: one card played before the
        // queens unless `hand_sizes` says otherwise. Every
        // card outside the kept hands and the table is the
        // discard named by the caller.
        let restored = |discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        finish_order: Vec<Seat>| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn: Seat(2),
                current_play: current,
                current_owner: Some(Seat(1)),
                passed: [false; SEATS as usize],
                finish_order,
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let winner = OpeningRule::PreviousWinnerLeads(Seat(1));

        // Controls: everyone passed on the opening single, so
        // the winner leads the queens over its one card; the
        // queens beat the pair of 4s seat 4 led after the
        // opening single was beaten, leaving four discarded
        // cards; seat 4 finished and handed the lead on to
        // the winner over a discard holding no weaker pair;
        // the winner had already played twice before the
        // queens, so they may own the previous final
        // combination; and under the 3♦ rule the owner's
        // single may have beaten the opening play.
        for (cards, state) in [
            restored(
                &[card(Rank::Five, Suit::Clubs)],
                winner,
                [10, 13, 13, 13],
                Vec::new(),
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 13, 13, 10],
                Vec::new(),
            ),
            restored(
                &[
                    card(Rank::King, Suit::Clubs),
                    card(Rank::King, Suit::Diamonds),
                    card(Rank::King, Suit::Hearts),
                    card(Rank::King, Suit::Spades),
                    card(Rank::Ace, Suit::Clubs),
                    card(Rank::Ace, Suit::Diamonds),
                    card(Rank::Ace, Suit::Hearts),
                    card(Rank::Ace, Suit::Spades),
                    card(Rank::Two, Suit::Clubs),
                    card(Rank::Two, Suit::Diamonds),
                    card(Rank::Two, Suit::Hearts),
                    card(Rank::Two, Suit::Spades),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                ],
                winner,
                [10, 12, 12, 0],
                vec![Seat(4)],
            ),
            restored(
                &[
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                    card(Rank::Five, Suit::Clubs),
                ],
                winner,
                [9, 13, 13, 12],
                Vec::new(),
            ),
            restored(
                &[
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                OpeningRule::ThreeOfDiamonds,
                [10, 13, 13, 11],
                Vec::new(),
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, Seat(2)).is_empty(),
                "valid second play against {state:?}"
            );
        }

        // The winner's second play over a three-card discard
        // holding a weaker pair seat 4 could have played:
        // beside that pair only one card is discarded, but a
        // beating pair sits over the opening single, the card
        // that beat it, and the beaten pair. Over four
        // discarded cards with no weaker pair, or with a
        // weaker pair nobody played enough cards to own, the
        // queens beat nothing either, and no finisher handed
        // the winner the lead.
        for (cards, state) in [
            restored(
                &[
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                    card(Rank::Five, Suit::Clubs),
                ],
                winner,
                [10, 13, 13, 11],
                Vec::new(),
            ),
            restored(
                &[
                    card(Rank::King, Suit::Clubs),
                    card(Rank::King, Suit::Diamonds),
                    card(Rank::Ace, Suit::Clubs),
                    card(Rank::Two, Suit::Clubs),
                ],
                winner,
                [10, 13, 12, 11],
                Vec::new(),
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 12, 12, 12],
                Vec::new(),
            ),
        ] {
            let play = vec![cards_in(&cards, Seat(2))[0]];
            assert!(
                module.legal_actions(&state, &cards, Seat(2)).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, Seat(2)), None);
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(2), &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(2), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_beaten_combination_owner_is_the_opening_leader_refuses() {
        // Under the previous-winner rule the winner plays the
        // opening combination (`Init` names them to act and
        // `Play` sets `opening_done`), so a beaten-combination
        // owner who is that winner and has played exactly as
        // many cards as the combination on the table cannot
        // own the beaten combination over a larger discard:
        // either their one play of that size was the opening
        // combination, and beating it leaves exactly it in
        // the discard, or their played cards split across
        // smaller plays, none of them a combination of that
        // size to beat. Counting such a winner as the beaten
        // owner would accept a beating play over a discard
        // nobody could have played the beaten combination
        // into. Every entry point must refuse it instead.
        let module = engine();
        // The pair of queens is on the table, owned by seat 2.
        // Every card outside the kept hands and the table is
        // the discard named by the caller.
        let restored = |discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn: Seat(3),
                current_play: current,
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let winner = OpeningRule::PreviousWinnerLeads(Seat(1));
        let no_passes = [false; SEATS as usize];

        // Controls: the queens beat the winner's opening pair
        // of 4s, leaving exactly it in the discard; the
        // winner played an opening single before the pair of
        // 4s the queens beat, leaving three discarded cards;
        // under the 3♦ rule seat 1 beat seat 4's opening pair
        // of 3s with the pair of 4s the queens then beat, so
        // the beaten owner played exactly the pair over a
        // four-card discard without being the opening leader;
        // the same play under the previous-winner rule with
        // seat 4 as that winner; and a pass beyond the turn
        // proves the queens beat a pair the winner played
        // after an opening single seat 3 beat before leading
        // the pair of 3s, seat 4 having passed on that pair.
        for (cards, state) in [
            restored(
                &[
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [11, 11, 13, 13],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 11, 13, 13],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 13, 11],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 13, 11],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Three, Suit::Hearts),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 11, 10, 13],
                [false, false, false, true],
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "valid beaten combination against {state:?}"
            );
        }

        // The queens are seat 2's first play over a discard
        // holding a weaker pair beside one or two extra
        // cards, and the winner — who played exactly two
        // cards — is the only seat that could have played
        // that pair: seats 3 and 4 played at most one card
        // apiece. The winner's pair would be the opening
        // pair, beaten into a two-card discard, and two
        // singles are no pair to beat. The same holds when
        // a pass beyond the turn, rather than a first play,
        // proves the queens are a beating play.
        for (cards, state) in [
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [11, 11, 12, 13],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [11, 11, 12, 12],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [11, 10, 12, 13],
                [false, false, false, true],
            ),
        ] {
            let play = vec![cards_in(&cards, Seat(3))[0]];
            assert!(
                module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, Seat(3)), None);
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }
    #[test]
    fn restored_state_whose_beaten_owner_played_one_beyond_the_combination_refuses() {
        // Under the previous-winner rule the winner plays the
        // opening combination (`Init` names them to act and
        // `Play` sets `opening_done`), so a beaten-combination
        // owner who is that winner and has played exactly one
        // card more than the combination on the table played
        // an opening single before that combination: any
        // other split plays no combination of that size, or
        // plays it as the opening combination with a single
        // after it, and no single can intervene before the
        // combination on the table beats the opening one. If
        // everyone passed on the opening single, the winner
        // led the beaten combination next and the discard
        // holds exactly the single beside it. If the opening
        // single was beaten, its round leaves at least two
        // singles in the discard and somebody else owned its
        // final combination, so the winner's combination
        // beat a lead combination of its own size before
        // being beaten itself. A discard between those sizes
        // was never beaten into by such a winner, and every
        // entry point must refuse it instead of counting
        // that winner as the beaten owner.
        let module = engine();
        // The pair of queens is on the table, owned by seat 2.
        // Every card outside the kept hands and the table is
        // the discard named by the caller.
        let restored = |discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn: Seat(3),
                current_play: current,
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let winner = OpeningRule::PreviousWinnerLeads(Seat(1));
        let no_passes = [false; SEATS as usize];

        // Controls: everyone passed on the winner's opening
        // single and the queens beat the pair of 4s the
        // winner then led, leaving exactly those three cards
        // discarded; seat 4 beat the opening single and led
        // the pair of 3s the winner's pair of 4s beat before
        // the queens beat it, leaving six discarded cards;
        // six with a pass beyond the turn, seat 3 having
        // beaten the opening single and led the pair of 3s
        // seat 4 passed on; and under the
        // 3♦ rule seat 4 opened with the single 3♦, seat 1
        // beat it and then led the pair of 4s the queens
        // beat, so the beaten owner played exactly three
        // cards over a four-card discard without being the
        // opening leader.
        for (cards, state) in [
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 11, 13, 13],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Three, Suit::Hearts),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 11, 13, 10],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Three, Suit::Hearts),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 11, 10, 13],
                [false, false, false, true],
            ),
            restored(
                &[
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                OpeningRule::ThreeOfDiamonds,
                [10, 11, 13, 12],
                no_passes,
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "valid beaten combination against {state:?}"
            );
        }

        // The queens are seat 2's first play over a discard
        // holding a weaker pair beside two or three extra
        // cards, and the winner — who played exactly three
        // cards — is the only seat that could have played
        // that pair: seats 3 and 4 played at most one card
        // apiece. The winner's pair beside an opening single
        // everyone passed on leaves a three-card discard,
        // and beside a beaten opening single leaves at
        // least six. The same holds when a pass beyond the
        // turn, rather than a first play, proves the queens
        // are a beating play.
        for (cards, state) in [
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 11, 13, 12],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Seven, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 11, 12, 12],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Seven, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                ],
                winner,
                [10, 10, 13, 12],
                [false, false, false, true],
            ),
        ] {
            let play = vec![cards_in(&cards, Seat(3))[0]];
            assert!(
                module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, Seat(3)), None);
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_beaten_owner_played_only_the_combination_refuses() {
        // A beaten-combination owner who has played exactly
        // as many cards as the combination on the table
        // played that combination as their only play
        // (`Play` in `spec/BigTwo.tla` moves it into the
        // discard when the current play beats it). Either it
        // was the opening combination and the current play
        // beat it directly, leaving the discard holding
        // exactly it; a lead handed on by a finisher, over
        // at least that finisher's 13 discarded cards beside
        // it; or a beating play, leaving the combination it
        // beat — the same size, since a round keeps one card
        // count — in the discard beside it. A lead of any
        // later round belongs to the previous round's final
        // owner, who already played that combination, so it
        // is never a seat's only play. A discard larger than
        // the combination but smaller than twice it was
        // therefore never beaten into by such an owner,
        // whichever opening rule dealt the hand, and every
        // entry point must refuse it instead of counting
        // that seat as the beaten owner. (The opening
        // leader under the previous-winner rule is pinned
        // further still, over any larger discard.)
        let module = engine();
        // The pair of queens is on the table, owned by seat 2.
        // Every card outside the kept hands and the table is
        // the discard named by the caller.
        let restored = |discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize]| {
            let current = vec![
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Queen, Suit::Spades),
            ];
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in &current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the queens to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn: Seat(3),
                current_play: current,
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let no_passes = [false; SEATS as usize];
        let pair_of_fours = [
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];

        // Controls: the winner opened with the pair of 4s
        // and the queens beat it directly, leaving exactly
        // that pair discarded; seat 4 opened with a pair of
        // 3s (the 3♦ pair under the 3♦ rule), seat 1 beat
        // it with the pair of 4s, and the queens beat that,
        // leaving twice the pair discarded; and seat 1
        // opened with the single 3♦ everyone passed on and
        // then led the pair of 4s the queens beat, so the
        // beaten owner played three cards over the
        // three-card discard the refusing cases use.
        for (cards, state) in [
            restored(
                &pair_of_fours,
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                [11, 11, 13, 13],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Three, Suit::Hearts),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 13, 11],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 13, 11],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Three, Suit::Diamonds),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::ThreeOfDiamonds,
                [10, 11, 13, 13],
                no_passes,
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "valid beaten combination against {state:?}"
            );
        }

        // The queens beat a pair of 4s over a three-card
        // discard — larger than the pair, smaller than
        // twice it — and seat 1, who played exactly two
        // cards, is the only seat that could have played
        // that pair: the other seats beside the queens'
        // owner played at most one card apiece. Seat 1's
        // pair was no opening combination beaten directly
        // (the discard holds a third card), no handed-on
        // lead (nobody has finished), and no beating play
        // (no second pair is discarded beside it). The
        // same holds under either opening rule, and when
        // a pass beyond the turn, rather than a first
        // play, proves the queens are a beating play.
        for (cards, state) in [
            restored(
                &[
                    card(Rank::Three, Suit::Diamonds),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 12, 13],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Five, Suit::Clubs),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 12, 13],
                no_passes,
            ),
            restored(
                &[
                    card(Rank::Three, Suit::Diamonds),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::ThreeOfDiamonds,
                [11, 10, 13, 13],
                [false, false, false, true],
            ),
        ] {
            let play = vec![cards_in(&cards, Seat(3))[0]];
            assert!(
                module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, Seat(3)), None);
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_passed_seat_never_acted_on_the_beaten_combination_refuses() {
        // A passed seat beyond the turn acted in the current
        // round before the current play beat the beaten
        // combination (`Pass` in `spec/BigTwo.tla` records the
        // pass and the lead reset clears it, so the pass
        // belongs to this round). When the discard holds
        // fewer than twice as many cards as the combination
        // on the table, no earlier combination of that size
        // fits in the discard beside the beaten one, so the
        // beaten combination was the round's lead: nobody
        // acted in the round before its owner led it, and
        // every such passed seat acted clockwise between
        // that owner and the current owner, who beat it.
        // Counting a beaten-combination owner sitting
        // elsewhere relative to the passed seat would accept
        // a pass from a seat that never had a turn in the
        // round. Every entry point must refuse it instead.
        // (Over a discard of at least twice the combination
        // an earlier combination may sit beside the beaten
        // one, and the passed seat may have passed on that
        // earlier combination before the beaten owner played
        // at all, so no such pin applies there.)
        let module = engine();
        // Seat 2 owns the combination on the table and seat
        // 3 is to act, so seats 4 and 1 are beyond the turn.
        // Every card outside the kept hands and the table is
        // the discard named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize]| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn: Seat(3),
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let pair_of_queens = [
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let pair_of_fours = [
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let no_passes = [false; SEATS as usize];

        // Controls: seat 1 opened with the single 3♦
        // everyone passed on, led the pair of 4s, and seat
        // 2 beat it with the queens, nobody having passed
        // in the pair round; seat 3 opened the same way
        // and led the pair of 4s seats 4 and 1 passed on
        // before seat 2 beat it, so both passed seats sit
        // clockwise between the beaten owner and seat 2;
        // seat 3 opened with the pair of 3s seat 4 passed
        // on before seat 1 beat it with the pair of 4s
        // seat 2 then beat, over a discard of exactly
        // twice the pair; and the triple form of the
        // passed-between control, seat 3 leading the
        // triple 4s after the opening single.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &[
                    card(Rank::Three, Suit::Diamonds),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::ThreeOfDiamonds,
                [10, 11, 13, 13],
                no_passes,
            ),
            restored(
                &pair_of_queens,
                &[
                    card(Rank::Three, Suit::Diamonds),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::ThreeOfDiamonds,
                [13, 11, 10, 13],
                [true, false, false, true],
            ),
            restored(
                &pair_of_queens,
                &[
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Three, Suit::Clubs),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 11, 13],
                [false, false, false, true],
            ),
            restored(
                &triple_queens,
                &[
                    card(Rank::Three, Suit::Diamonds),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                    card(Rank::Four, Suit::Hearts),
                ],
                OpeningRule::ThreeOfDiamonds,
                [13, 10, 9, 13],
                [true, false, false, true],
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "valid beaten combination against {state:?}"
            );
        }

        // Seat 4 is marked passed beyond the turn over a
        // discard smaller than twice the combination, and
        // seat 1 — immediately clockwise before the queens'
        // owner — is the only seat that could have played
        // the beaten combination: seat 4 never acted
        // between seat 1 leading it and seat 2 beating it,
        // and no earlier combination fits beside the
        // beaten one for seat 4 to have passed on. The
        // same holds under either opening rule, when the
        // beaten combination is the whole discard, and for
        // a triple whose owner has played before, so a pass
        // beyond the turn rather than a first play proves
        // the beating play.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &[
                    card(Rank::Three, Suit::Diamonds),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::ThreeOfDiamonds,
                [10, 11, 13, 13],
                [false, false, false, true],
            ),
            restored(
                &pair_of_queens,
                &[
                    card(Rank::Five, Suit::Clubs),
                    pair_of_fours[0],
                    pair_of_fours[1],
                ],
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                [10, 11, 13, 13],
                [false, false, false, true],
            ),
            restored(
                &pair_of_queens,
                &pair_of_fours,
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                [11, 11, 13, 13],
                [false, false, false, true],
            ),
            restored(
                &triple_queens,
                &[
                    card(Rank::Five, Suit::Clubs),
                    card(Rank::Six, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                    card(Rank::Four, Suit::Diamonds),
                    card(Rank::Four, Suit::Hearts),
                ],
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [9, 9, 13, 13],
                [false, false, false, true],
            ),
        ] {
            let play = vec![cards_in(&cards, Seat(3))[0]];
            assert!(
                module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, Seat(3)), None);
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_beaten_finisher_states_stay_playable() {
        // Seat 2 has finished; seat 3 is the next active seat
        // clockwise, the seat a lead reset would hand the lead
        // to. That hand-on happens only when seat 2's final
        // combination clears: seat 4 can instead beat it
        // directly and own the table over exactly seat 2's 13
        // discarded cards, with seat 3 — who acted on the final
        // combination first — marked passed (see
        // `beaten_finisher_stays_playable_through_apply`). Those
        // beaten-finisher states, and the fresh lead and pair
        // lead that follow them over 14 discarded cards, are
        // reachable and must stay playable; no discard bound
        // separates them from a handed-on lead beaten by seat
        // 4, which sits over the same counts. The one refused
        // state below is the mirror image: seat 3 unpassed over
        // exactly 13 discarded cards, where seat 4 claims to
        // have beaten the final combination before seat 3 ever
        // acted on it — the beaten-owner screening guard
        // already refuses that, since unpassed seat 3 sits
        // clockwise between finisher seat 2 and owner seat 4.
        let module = engine();
        // Thirteen discarded cards holding 3♦ (as a done opening
        // requires) and weaker combinations than the queens.
        let discard13 = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
        ];
        let mut discard14 = discard13.clone();
        discard14.push(card(Rank::King, Suit::Spades));
        let pair_of_queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let queen = vec![card(Rank::Queen, Suit::Hearts)];
        // Seat 2 finished; every card outside the kept hands and
        // the table is the discard named above.
        let restored = |discard: &[Card],
                        current: &[Card],
                        owner: Option<Seat>,
                        turn: Seat,
                        passed: [bool; SEATS as usize],
                        hand_sizes: [usize; SEATS as usize]| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the current play to the table");
            }
            let state = BigTwoState {
                opening: OpeningRule::ThreeOfDiamonds,
                stop_on_first_out: false,
                turn,
                current_play: current.to_vec(),
                current_owner: owner,
                passed,
                finish_order: vec![Seat(2)],
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };

        // Controls: seat 4 beat seat 2's final single over
        // exactly seat 2's 13 discarded cards with seat 3
        // passed; seat 4's pair and single sit over 14 discarded
        // cards, with seat 3 passed and unpassed respectively;
        // seat 4 leads the fresh round that beating the final
        // single cleared to, over 14; and seat 3 owns the
        // handed-on lead itself over 13.
        for (cards, state) in [
            restored(
                &discard13,
                &queen,
                Some(Seat(4)),
                Seat(1),
                [false, false, true, false],
                [13, 0, 13, 12],
            ),
            restored(
                &discard14,
                &pair_of_queens,
                Some(Seat(4)),
                Seat(1),
                [false, false, true, false],
                [13, 0, 12, 11],
            ),
            restored(
                &discard14,
                &[],
                None,
                Seat(4),
                [false; SEATS as usize],
                [13, 0, 13, 12],
            ),
            restored(
                &discard14,
                &queen,
                Some(Seat(4)),
                Seat(1),
                [false; SEATS as usize],
                [13, 0, 12, 12],
            ),
            restored(
                &discard13,
                &queen,
                Some(Seat(3)),
                Seat(1),
                [false, false, false, true],
                [13, 0, 12, 13],
            ),
        ] {
            let turn = state.turn();
            assert!(
                !module.legal_actions(&state, &cards, turn).is_empty(),
                "playable against {state:?}"
            );
        }

        // Seat 4 owns the queen over only seat 2's 13 discarded
        // cards with seat 3 unpassed: seat 3 never acted on the
        // final combination seat 4 claims to have beaten.
        let (cards, state) = restored(
            &discard13,
            &queen,
            Some(Seat(4)),
            Seat(1),
            [false; SEATS as usize],
            [13, 0, 13, 12],
        );
        let turn = state.turn();
        let play = vec![cards_in(&cards, turn)[0]];
        assert!(
            module.legal_actions(&state, &cards, turn).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, turn), None);
        assert_eq!(
            module
                .apply(&state, &cards, turn, &Action::Play(play))
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "play refused against {state:?}"
        );
        assert_eq!(
            module
                .apply(&state, &cards, turn, &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );
    }

    #[test]
    fn beaten_finisher_stays_playable_through_apply() {
        // Regression: seat 2 sheds one single per round while
        // everyone else passes, goes out on J♣, seat 3 passes, and
        // seat 4 beats the final single directly with Q♥. No lead
        // was ever handed on, so seat 4 owns the table over a
        // discard holding only seat 2's 13 cards, with seat 3 —
        // the seat a hand-on would have named — marked passed.
        // That reachable state must stay playable, as must seat
        // 4's fresh lead once seat 1 passes (14 discarded cards)
        // and a pair seat 4 then leads over that same discard.
        let module = engine();
        let seat2 = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Jack, Suit::Clubs),
        ];
        let seat4_named = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
        ];
        let used: std::collections::BTreeSet<Card> =
            seat2.iter().chain(&seat4_named).copied().collect();
        let mut rest: Vec<Card> = Card::standard_deck()
            .into_iter()
            .filter(|card| !used.contains(card))
            .collect();
        let mut hands: [Vec<Card>; SEATS as usize] =
            [Vec::new(), seat2.clone(), Vec::new(), seat4_named];
        for hand in &mut hands {
            while hand.len() < HAND_SIZE {
                hand.push(rest.remove(0));
            }
        }
        let mut cards = deal_hands(hands);
        let mut state = initial_state(&cards, OpeningRule::ThreeOfDiamonds);
        assert_eq!(state.turn(), Seat(2));
        let apply = |state: &BigTwoState,
                     cards: &HandCards,
                     seat: Seat,
                     action: Action|
         -> (BigTwoState, HandCards) {
            let transition = module
                .apply(state, cards, seat, &action)
                .unwrap_or_else(|error| panic!("{seat:?} {action:?} refused: {error:?}"));
            (transition.state, transition.cards)
        };
        for single in &seat2[..seat2.len() - 1] {
            (state, cards) = apply(&state, &cards, Seat(2), Action::Play(vec![*single]));
            for seat in [Seat(3), Seat(4), Seat(1)] {
                (state, cards) = apply(&state, &cards, seat, Action::Pass);
            }
            assert_eq!(state.turn(), Seat(2), "lead resets to seat 2");
            assert!(state.current_play().is_empty());
        }
        (state, cards) = apply(
            &state,
            &cards,
            Seat(2),
            Action::Play(vec![card(Rank::Jack, Suit::Clubs)]),
        );
        assert_eq!(state.finish_order(), &[Seat(2)]);
        (state, cards) = apply(&state, &cards, Seat(3), Action::Pass);
        (state, cards) = apply(
            &state,
            &cards,
            Seat(4),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
        );
        assert_eq!(state.turn(), Seat(1));
        assert_eq!(state.current_owner(), Some(Seat(4)));
        assert!(state.has_passed(Seat(3)));
        assert_eq!(cards.cards_in(Zone::Discard).len(), HAND_SIZE);
        assert!(
            !module.legal_actions(&state, &cards, Seat(1)).is_empty(),
            "beaten-finisher state stays playable: {state:?}"
        );
        (state, cards) = apply(&state, &cards, Seat(1), Action::Pass);
        assert_eq!(state.turn(), Seat(4), "fresh lead to the beater");
        assert!(state.current_play().is_empty());
        assert_eq!(cards.cards_in(Zone::Discard).len(), HAND_SIZE + 1);
        assert!(!module.legal_actions(&state, &cards, Seat(4)).is_empty());
        (state, cards) = apply(
            &state,
            &cards,
            Seat(4),
            Action::Play(vec![
                card(Rank::King, Suit::Clubs),
                card(Rank::King, Suit::Diamonds),
            ]),
        );
        assert_eq!(state.current_owner(), Some(Seat(4)));
        assert!(!state.has_passed(Seat(3)));
        assert_eq!(cards.cards_in(Zone::Discard).len(), HAND_SIZE + 1);
        assert!(
            !module
                .legal_actions(&state, &cards, state.turn())
                .is_empty(),
            "pair led over 14 discarded cards stays playable: {state:?}"
        );
    }

    #[test]
    fn restored_state_whose_beaten_owner_only_play_beat_nobody_refuses() {
        // A beaten-combination owner who played exactly as many
        // cards as the combination on the table played that
        // combination as their only play. Over a discard of at
        // least twice the combination but less than a finisher
        // hand-on (13 discarded cards beside it), it was neither
        // the opening combination beaten directly (the discard
        // would hold exactly it) nor a handed-on lead, and a
        // later round's lead belongs to a seat that already
        // played the previous round's final combination. So it
        // beat an earlier combination of the same size: some
        // other seat played at least that many cards, did not pass
        // before the current play (the current owner, if they
        // owned it, played at least twice as many), and no
        // active, unpassed seat
        // sits clockwise between that seat and the beaten owner
        // -- such a seat acted on the earlier combination and
        // would have passed, finished, or played the combination
        // that was beaten. Counting a beaten owner with no such
        // earlier owner would accept a beating play that beat
        // nobody. Every entry point must refuse it instead.
        let module = engine();
        // Seat 2 owns the combination on the table and seat 3
        // is to act. Every card outside the kept hands and the
        // table is the discard named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize],
                        finish_order: Vec<Seat>,
                        turn: Seat| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn,
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed,
                finish_order,
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let pair_of_queens = [
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let two_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let two_triples = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
        ];
        let no_passes = [false; SEATS as usize];

        // Controls: seat 3 opened with the pair of 3s, seat 4
        // passed on it, seat 1 beat it with the pair of 4s and
        // seat 2 beat that with the queens, so the earlier
        // owner seat 3 is unscreened; and seat 2 opened with
        // the pair of 3s, seat 3 beat it with the pair of 4s
        // after seats 4 and 1 passed, and seat 2 beat it back
        // with the queens, so the current owner is the earlier
        // owner; and seat 4 opened with a single, seat 1 beat
        // it with their only card and seat 2 beat that, after
        // which seats 3 and 4 passed on the queen, so the
        // earlier owner seat 4 has passed -- on the current
        // combination, not before it.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 11, 13],
                [false, false, false, true],
                Vec::new(),
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [13, 9, 11, 13],
                [true, false, false, true],
                Vec::new(),
                Seat(3),
            ),
            restored(
                &[card(Rank::Queen, Suit::Hearts)],
                &[
                    card(Rank::Three, Suit::Clubs),
                    card(Rank::Four, Suit::Clubs),
                ],
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [12, 12, 13, 12],
                [false, false, true, true],
                Vec::new(),
                Seat(1),
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, state.turn).is_empty(),
                "valid beaten combination against {state:?}"
            );
        }

        // Seat 1 is the only possible beaten-pair owner and
        // played exactly that pair, over two discarded pairs.
        // Seat 3 is the only seat that could have played the
        // earlier pair, but seat 4 -- active and unpassed,
        // clockwise between seats 3 and 1 -- acted on it before
        // seat 1 could beat it and never passed. The same
        // holds for a triple over two discarded triples.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 11, 13],
                no_passes,
                Vec::new(),
                Seat(3),
            ),
            restored(
                &triple_queens,
                &two_triples,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [10, 10, 10, 13],
                no_passes,
                Vec::new(),
                Seat(3),
            ),
        ] {
            let play = vec![cards_in(&cards, Seat(3))[0]];
            assert!(
                module.legal_actions(&state, &cards, Seat(3)).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, Seat(3)), None);
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, Seat(3), &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_earlier_owner_only_play_was_beaten_refuses() {
        // A beaten-combination owner who played only that
        // combination beat an earlier combination of the same
        // size. An earlier owner who likewise played only that
        // earlier combination -- the current owner, only it
        // plus the combination on the table -- is pinned by
        // the discard the same way: the earlier combination
        // was the opening combination beaten in a direct
        // chain, leaving the discard holding exactly it beside
        // the beaten combination; a lead handed on by a
        // finisher, over at least that finisher's 13 discarded
        // cards beside both; or a beating play, leaving the
        // same-sized combination it beat beside both. A later
        // round's lead belongs to a seat that already played
        // the previous round's final combination, so it is
        // never a seat's only play. A discard larger than
        // twice the combination but smaller than three times
        // it was never beaten into through such an earlier
        // owner. Counting one would accept a chain of beating
        // plays with a card played by nobody. Every entry
        // point must refuse it instead.
        let module = engine();
        // Seat 2 owns the combination on the table. Every card
        // outside the kept hands and the table is the discard
        // named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize],
                        turn: Seat| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn,
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let pair_of_queens = [
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let two_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let two_pairs_and_a_single = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
        ];
        let three_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
        ];
        let two_triples_and_a_single = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
        ];
        let no_passes = [false; SEATS as usize];

        // Controls: seat 4 opened with the pair of 3s, seat 1
        // beat it with the pair of 4s and seat 2 beat that
        // with the queens, so the earlier owner seat 4 played
        // only that pair over a four-card discard; seat 3
        // opened with the pair of 3s, seat 4 beat it with the
        // pair of 4s, seat 1 beat that with the pair of 5s
        // and seat 2 beat that with the queens, so the
        // earlier owner seat 4 played only that pair over a
        // six-card discard holding the combination it beat;
        // seat 4 opened with the single 5, everyone passed,
        // seat 4 led the pair of 3s, seat 1 beat it with the
        // pair of 4s and seat 2 beat that with the queens, so
        // the earlier owner seat 4 played a card beside that
        // pair over a five-card discard; and seat 2 opened
        // with the pair of 3s, seat 3 beat it with the pair of
        // 4s after seats 4 and 1 passed, and seat 2 beat it
        // back with the queens, so the current owner is the
        // earlier owner over a four-card discard.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 13, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 11, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &two_pairs_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 13, 10],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [13, 9, 11, 13],
                [true, false, false, true],
                Seat(3),
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, state.turn).is_empty(),
                "valid earlier combination against {state:?}"
            );
        }

        // Seat 1 is the only possible beaten-pair owner and
        // played exactly that pair, over a five-card discard,
        // and seat 4 is the only seat that could have played
        // the earlier pair it beat, having played exactly
        // that pair: neither the opening chain's four
        // discarded cards nor a beating play's six. The same
        // holds under the 3♦ rule, and for a triple over a
        // seven-card discard. And seat 4 is the only possible
        // beaten-pair owner over a five-card discard, with
        // the current owner seat 2 the only seat that could
        // have played the earlier pair, having played exactly
        // it plus the queens, after seats 3 and 1 passed.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &two_pairs_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 12, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &two_pairs_and_a_single,
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 12, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &triple_queens,
                &two_triples_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [10, 10, 12, 10],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &two_pairs_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [13, 9, 12, 11],
                [true, false, true, false],
                Seat(4),
            ),
        ] {
            let play = vec![cards_in(&cards, state.turn)[0]];
            assert!(
                module.legal_actions(&state, &cards, state.turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, state.turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_earlier_owner_is_the_opening_winner_refuses() {
        // A beaten-combination owner who played only that
        // combination beat an earlier combination of the same
        // size. An earlier owner who is the previous winner
        // and played only that earlier combination -- the
        // current owner, only it plus the combination on the
        // table -- played it as the opening combination: the
        // winner plays first, so no finisher handed them the
        // lead and no earlier combination preceded it. Beating
        // it and then beating that play leaves the discard
        // holding exactly the opening and beaten combinations.
        // Over a larger discard the extra cards were played by
        // nobody in that chain, so counting such a winner as
        // the earlier owner accepts a beating play that beat
        // nobody. Every entry point must refuse it instead.
        let module = engine();
        // Seat 2 owns the combination on the table. Every card
        // outside the kept hands and the table is the discard
        // named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize],
                        turn: Seat| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn,
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let pair_of_queens = [
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let two_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let three_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
        ];
        let three_triples = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
        ];
        let no_passes = [false; SEATS as usize];

        // Controls: seat 4 the winner opened with the pair of
        // 3s, seat 1 beat it with the pair of 4s and seat 2
        // beat that with the queens, so the winner is the
        // earlier owner over a four-card discard; seat 3 the
        // winner opened with the pair of 3s, seat 4 beat it
        // with the pair of 4s, seat 1 beat that with the pair
        // of 5s and seat 2 beat that with the queens, so a
        // non-winner earlier owner sits over a six-card
        // discard; and seat 2 the winner opened with the pair
        // of 3s, seats 3 and 1 passed around seat 4 beating
        // it with the pair of 4s, and seat 2 beat that back
        // with the queens, so the current owner is the winner
        // and earlier owner over a four-card discard.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 13, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 11, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [13, 9, 13, 11],
                [true, false, true, false],
                Seat(4),
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, state.turn).is_empty(),
                "valid earlier combination against {state:?}"
            );
        }

        // Seat 1 is the only possible beaten-pair owner and
        // played exactly that pair, over a six-card discard,
        // and seat 4 the winner is the only seat that could
        // have played the earlier pair it beat, having played
        // exactly that pair: as the opening pair it leaves a
        // four-card discard, not six. The same holds for a
        // triple over a nine-card discard. And seat 4 is the
        // only possible beaten-pair owner over a six-card
        // discard, with the current owner seat 2 the winner
        // the only seat that could have played the earlier
        // pair, having played exactly it plus the queens,
        // after seats 3 and 1 passed.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 11, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &triple_queens,
                &three_triples,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [10, 10, 10, 10],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [11, 9, 13, 11],
                [true, false, true, false],
                Seat(4),
            ),
        ] {
            let play = vec![cards_in(&cards, state.turn)[0]];
            assert!(
                module.legal_actions(&state, &cards, state.turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, state.turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_earlier_owner_is_the_winner_beyond_an_opening_single_refuses() {
        // A beaten-combination owner who played only that
        // combination beat an earlier combination of the same
        // size. An earlier owner who is the previous winner
        // and played exactly one card beyond that earlier
        // multi-card combination -- the current owner, that
        // plus the combination on the table -- played an
        // opening single before it: a single after an opening
        // combination cannot intervene before the table
        // combination beats the play that beat it, and no
        // other split plays a combination of that size. If
        // everyone passed on the opening single, the winner
        // led the earlier combination and the discard holds
        // exactly the single beside it and the beaten
        // combination. If the opening single was beaten, its
        // round leaves at least two singles in the discard
        // and somebody else owned its final combination, so
        // the earlier combination beat a lead of its own size
        // (or a finisher handed the winner the lead over at
        // least that finisher's 13 discarded cards): the
        // discard holds at least the two singles, that lead,
        // the earlier combination, and the beaten one. A
        // discard between those sizes was never beaten into
        // through such a winner, so counting one as the
        // earlier owner accepts a beating play that beat
        // nobody. Every entry point must refuse it instead.
        let module = engine();
        // Seat 2 owns the combination on the table. Every card
        // outside the kept hands and the table is the discard
        // named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize],
                        turn: Seat| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn,
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let pair_of_queens = [
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let single_and_two_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
        ];
        let three_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
        ];
        let four_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
        ];
        let three_triples = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
        ];
        let no_passes = [false; SEATS as usize];

        // Controls: seat 4 the winner opened with a single,
        // everyone passed, seat 4 led the pair of 3s, seat 1
        // beat it with the pair of 4s and seat 2 beat that
        // with the queens, a five-card discard; the same
        // winner over an eight-card discard, where the
        // opening single was beaten and the earlier pair
        // beat a lead pair; and seat 2 the winner opened
        // with a single everyone passed on, led the pair of
        // 3s, seats 3 and 1 passed around seat 4 beating it
        // with the pair of 4s, and seat 2 beat that back
        // with the queens, a five-card discard.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &single_and_two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 13, 10],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 10, 10],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &single_and_two_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [13, 8, 13, 11],
                [true, false, true, false],
                Seat(4),
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, state.turn).is_empty(),
                "valid earlier combination against {state:?}"
            );
        }

        // Seat 1 is the only possible beaten-pair owner and
        // played exactly that pair, over a six-card discard,
        // and seat 4 the winner is the only seat that could
        // have played the earlier pair it beat, having played
        // exactly that pair plus one card: an opening single
        // leaves a five- or at-least-eight-card discard, not
        // six. The same holds for a triple over a nine-card
        // discard. And seat 4 is the only possible
        // beaten-pair owner over a six-card discard, with the
        // current owner seat 2 the winner the only seat that
        // could have played the earlier pair, having played
        // exactly it plus one card and the queens, after
        // seats 3 and 1 passed.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 11, 12, 10],
                no_passes,
                Seat(3),
            ),
            restored(
                &triple_queens,
                &three_triples,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [10, 10, 11, 9],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [12, 8, 13, 11],
                [true, false, true, false],
                Seat(4),
            ),
        ] {
            let play = vec![cards_in(&cards, state.turn)[0]];
            assert!(
                module.legal_actions(&state, &cards, state.turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, state.turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_earlier_owner_only_play_beat_a_still_earlier_combination_refuses() {
        // A beaten-combination owner who played only that
        // combination beat an earlier combination of the same
        // size. An earlier owner who likewise played only that
        // earlier combination -- the current owner, only it
        // plus the combination on the table -- beat a
        // still-earlier combination of the same size, unless
        // the discard holds exactly the earlier and beaten
        // combinations (the opening combination beaten in a
        // direct chain) or at least a finisher's 13 discarded
        // cards beside both (a lead handed on by a finisher).
        // Over a discard larger than three combinations but
        // smaller than four, that still-earlier combination
        // is in the discard beside the earlier and beaten
        // ones, and its owner played more than it: an owner
        // who played only it was pinned the same way one
        // level up -- exactly three combinations in the
        // discard as the opening combination beaten in a
        // direct chain, a finisher hand-on over at least 13
        // discarded cards beside all three, or a combination
        // it beat beside all three. That owner also did not
        // pass before the current play and is unscreened by
        // an active, unpassed seat clockwise between them and
        // the earlier owner. Counting an earlier owner with
        // no such still-earlier owner accepts a beating play
        // that beat nobody. Every entry point must refuse it
        // instead.
        let module = engine();
        // Seat 2 owns the combination on the table. Every card
        // outside the kept hands and the table is the discard
        // named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize],
                        turn: Seat| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn,
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let pair_of_queens = [
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let three_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
        ];
        let three_pairs_and_a_single = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Clubs),
        ];
        let four_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
        ];
        let three_triples_and_a_single = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Clubs),
        ];
        let no_passes = [false; SEATS as usize];

        // Controls: seat 3 the winner opened with a single,
        // everyone passed, seat 3 led the pair of 3s, seat 4
        // beat it with the pair of 4s, seat 1 beat that with
        // the pair of 5s and seat 2 beat that with the
        // queens, a seven-card discard; the same chain with
        // the winner opening the pair of 3s directly, a
        // six-card discard; the same winner over an
        // eight-card discard, having played a further pair
        // before the still-earlier one; seat 1 the winner
        // opened with a single everyone passed on, led the
        // pair of 3s, seat 2 beat it with the pair of 4s,
        // seat 3 beat that with the pair of 5s, seat 4
        // passed and seat 2 beat that back with the queens,
        // a seven-card discard; and the seven-card chain
        // with triples, a ten-card discard.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &three_pairs_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 10, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 11, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 9, 11],
                no_passes,
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                [10, 9, 11, 13],
                [false, false, false, true],
                Seat(3),
            ),
            restored(
                &triple_queens,
                &three_triples_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [10, 10, 9, 10],
                no_passes,
                Seat(3),
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, state.turn).is_empty(),
                "valid earlier combination against {state:?}"
            );
        }

        // Seat 1 is the only possible beaten-pair owner and
        // played exactly that pair, seat 3 the only possible
        // earlier-pair owner and played exactly that pair,
        // and seat 4, the only seat that could have played
        // the still-earlier pair it beat, has passed, over a
        // seven-card discard. The same holds for a triple
        // over a ten-card discard. And seat 4 is the only
        // possible beaten-pair owner over a seven-card
        // discard, with the current owner seat 2 the only
        // possible earlier-pair owner, having played exactly
        // it and the queens, while seat 1 has passed and
        // seat 3 never played.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &three_pairs_and_a_single,
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 11, 10],
                [false, false, false, true],
                Seat(3),
            ),
            restored(
                &triple_queens,
                &three_triples_and_a_single,
                OpeningRule::ThreeOfDiamonds,
                [10, 10, 10, 9],
                [false, false, false, true],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs_and_a_single,
                OpeningRule::ThreeOfDiamonds,
                [10, 9, 13, 11],
                [true, false, false, false],
                Seat(3),
            ),
        ] {
            let play = vec![cards_in(&cards, state.turn)[0]];
            assert!(
                module.legal_actions(&state, &cards, state.turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, state.turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_still_earlier_owner_is_the_winner_beyond_an_opening_single_refuses() {
        // One level past the still-earlier guard above: a
        // still-earlier owner who is the previous winner and
        // played exactly one card beyond that multi-card
        // combination -- the current owner, that plus the
        // combination on the table -- played an opening
        // single before it. Everyone passing on that single
        // leaves the discard holding exactly it beside the
        // still-earlier, earlier, and beaten combinations; a
        // beaten opening single leaves at least two singles
        // in the discard and somebody else owning its final
        // combination, so the still-earlier combination beat
        // a lead of its own size (or a finisher handed the
        // winner the lead over at least that finisher's 13
        // discarded cards) and the discard holds at least the
        // two singles, that lead, and all three combinations.
        // A discard between those sizes was never beaten into
        // through such a winner. Every entry point must
        // refuse it instead.
        let module = engine();
        // Seat 2 owns the combination on the table. Every card
        // outside the kept hands and the table is the discard
        // named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize]| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn: Seat(3),
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed: [true, false, false, false],
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let three_triples_and_a_single = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Clubs),
        ];
        let three_triples_and_two_singles = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Clubs),
        ];
        let four_triples_and_two_singles = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
        ];

        // Controls, seat 2 the winner and current owner
        // throughout unless noted: the opening single everyone
        // passed on, then seat 2 led the triple of 3s, seat 3
        // beat it with the 4s, seat 4 beat that with the 5s,
        // seat 1 passed, and seat 2 beat that back with the
        // queens, a ten-card discard; the same eleven-card
        // discard with seat 2 having played a further card
        // before the still-earlier triple; the eleven-card
        // discard under the 3♦ rule, where seat 2's single
        // need not have opened; and a fourteen-card discard,
        // where a beaten opening single fits.
        for (cards, state) in [
            restored(
                &triple_queens,
                &three_triples_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [13, 6, 10, 10],
            ),
            restored(
                &triple_queens,
                &three_triples_and_two_singles,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [13, 5, 10, 10],
            ),
            restored(
                &triple_queens,
                &three_triples_and_two_singles,
                OpeningRule::ThreeOfDiamonds,
                [12, 6, 10, 10],
            ),
            restored(
                &triple_queens,
                &four_triples_and_two_singles,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [9, 6, 10, 10],
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, state.turn).is_empty(),
                "valid still-earlier combination against {state:?}"
            );
        }

        // Seat 4 is the only possible beaten-triple owner and
        // played exactly that triple, seat 3 the only possible
        // earlier-triple owner and played exactly that triple,
        // and seat 2, the winner, the current owner, and the
        // only seat that could have played the still-earlier
        // triple it beat, played exactly one card beyond it
        // and the queens, over an eleven-card discard: neither
        // the ten cards an opening single everyone passed on
        // leaves, nor the fourteen a beaten opening single
        // leaves. Seat 1 has passed beyond the turn, so the
        // queens are a beating play.
        let (cards, state) = restored(
            &triple_queens,
            &three_triples_and_two_singles,
            OpeningRule::PreviousWinnerLeads(Seat(2)),
            [12, 6, 10, 10],
        );
        let play = vec![cards_in(&cards, state.turn)[0]];
        assert!(
            module.legal_actions(&state, &cards, state.turn).is_empty(),
            "no legal actions against {state:?}"
        );
        assert_eq!(module.automatic_action(&state, &cards, state.turn), None);
        assert_eq!(
            module
                .apply(&state, &cards, state.turn, &Action::Play(play))
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "play refused against {state:?}"
        );
        assert_eq!(
            module
                .apply(&state, &cards, state.turn, &Action::Pass)
                .map(|_| ()),
            Err(BigTwoError::IllegalCombination),
            "pass refused against {state:?}"
        );
    }

    #[test]
    fn restored_state_whose_earlier_owner_only_play_needs_a_still_earlier_owner_refuses() {
        // An earlier-combination owner who played only that
        // combination -- the current owner, only it plus the
        // combination on the table -- beat a still-earlier
        // combination of the same size whenever the discard
        // holds at least three combinations: exactly three
        // is the opening combination beaten in a direct
        // chain, and anything larger that is not a lead
        // handed on by a finisher (at least that finisher's
        // 13 discarded cards beside both combinations, more
        // than a beaten owner who played only the beaten
        // combination ever sits over) is a beating play with
        // the still-earlier combination in the discard
        // beside the earlier and beaten ones. That
        // still-earlier owner played at least that
        // combination -- more than it while the discard
        // sits strictly between three and four combinations,
        // where an owner who played only it is pinned to
        // exactly three or at least four -- did not pass
        // before the current play, unless the earlier owner
        // is the current owner beating back after that owner
        // passed on the beaten combination, and is
        // unscreened by an active, unpassed seat clockwise
        // between them and the earlier owner. A
        // still-earlier owner who is the previous winner
        // and played only that
        // combination -- the current owner, only it plus
        // the combination on the table -- played it as the
        // opening combination, so the discard holds exactly
        // the three combinations. Counting an earlier owner
        // with no such still-earlier owner accepts a beating
        // play that beat nobody. Every entry point must
        // refuse it instead.
        let module = engine();
        // Seat 2 owns the combination on the table. Every card
        // outside the kept hands and the table is the discard
        // named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize],
                        turn: Seat| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn,
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let pair_of_queens = [
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let three_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
        ];
        let four_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
        ];
        let four_pairs_and_a_single = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Seven, Suit::Clubs),
        ];
        let three_triples = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
        ];

        // Controls: seat 3 the winner opened the pair of 3s,
        // seat 4 beat it with the pair of 4s, seat 1 beat
        // that with the pair of 5s and seat 2 beat that with
        // the queens, a six-card discard whose still-earlier
        // owner is the winner who played only it; seat 1 the
        // winner opened the pair of 3s, seat 2 beat it with
        // the pair of 4s, seat 3 beat that with the pair of
        // 5s, seat 4 beat that with the pair of 6s, seat 1
        // passed and seat 2 beat that back with the queens,
        // an eight-card discard whose still-earlier owner
        // played only it beside the queens; and the same
        // chain over a nine-card discard, the winner having
        // opened with a single everyone passed on before
        // leading the pair of 3s; and seat 1 opened the pair
        // of 3s, seat 2 beat it with the pair of 4s, seat 3
        // passed, seat 4 beat that with the pair of 5s,
        // seat 1 passed on that and seat 2 beat it back
        // with the queens, a six-card discard whose
        // still-earlier owner has passed before the current
        // play because the earlier owner is the current
        // owner beating back.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(3)),
                [11, 11, 11, 11],
                [false; SEATS as usize],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                [11, 9, 11, 11],
                [true, false, false, false],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(1)),
                [10, 9, 11, 11],
                [true, false, false, false],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::ThreeOfDiamonds,
                [11, 9, 13, 11],
                [true, false, true, false],
                Seat(4),
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, state.turn).is_empty(),
                "valid still-earlier combination against {state:?}"
            );
        }

        // Seat 1 is the only possible beaten-pair owner and
        // played exactly that pair, seat 3 the only possible
        // earlier-pair owner and played exactly that pair,
        // and seat 4, the only seat that could have played
        // the still-earlier pair it beat, has passed, over
        // six- and nine-card discards; the same holds for a
        // triple over a nine-card discard. And over the
        // nine-card discard with seat 4 the beaten owner and
        // seat 3 the earlier owner, each playing only that
        // pair, seat 2 the winner and current owner played
        // only the still-earlier pair beside the queens, so
        // that pair was the opening combination and the
        // discard should hold exactly three pairs, while
        // seat 1 has passed beyond the turn.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 11, 11],
                [false, false, false, true],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs_and_a_single,
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 11, 8],
                [false, false, false, true],
                Seat(3),
            ),
            restored(
                &triple_queens,
                &three_triples,
                OpeningRule::ThreeOfDiamonds,
                [10, 10, 10, 10],
                [false, false, false, true],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(2)),
                [10, 9, 11, 11],
                [true, false, false, false],
                Seat(3),
            ),
        ] {
            let play = vec![cards_in(&cards, state.turn)[0]];
            assert!(
                module.legal_actions(&state, &cards, state.turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, state.turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }

    #[test]
    fn restored_state_whose_still_earlier_owner_only_play_needs_a_yet_earlier_owner_refuses() {
        // A still-earlier-combination owner who played only
        // that combination -- the current owner, only it plus
        // the combination on the table -- beat a yet-earlier
        // combination of the same size whenever the discard
        // holds at least four combinations: exactly three
        // combinations is the opening combination beaten in a
        // direct chain, a lead handed on by a finisher sits
        // over at least that finisher's 13 discarded cards
        // beside all three combinations (more than a beaten
        // owner who played only the beaten combination ever
        // sits over), and anything else is a beating play with
        // the yet-earlier combination in the discard beside
        // the still-earlier, earlier, and beaten ones. That
        // yet-earlier owner played at least that combination
        // -- more than it while the discard sits strictly
        // between four and five combinations, where an owner
        // who played only it is pinned to exactly four or at
        // least five -- did not pass before the current play,
        // unless the earlier or still-earlier owner is the
        // current owner beating back after that owner passed
        // on a later combination, and is unscreened by an
        // active, unpassed seat clockwise between them and
        // the still-earlier owner. A yet-earlier owner who is
        // the previous winner and played only that combination
        // played it as the opening combination, so the discard
        // holds exactly the four combinations. Counting a
        // still-earlier owner with no such yet-earlier owner
        // accepts a beating play that beat nobody. Every entry
        // point must refuse it instead.
        let module = engine();
        // Seat 2 owns the combination on the table. Every card
        // outside the kept hands and the table is the discard
        // named by the caller.
        let restored = |current: &[Card],
                        discard: &[Card],
                        opening: OpeningRule,
                        hand_sizes: [usize; SEATS as usize],
                        passed: [bool; SEATS as usize],
                        turn: Seat| {
            let pool: Vec<Card> = Card::standard_deck()
                .into_iter()
                .filter(|card| !discard.contains(card) && !current.contains(card))
                .collect();
            assert_eq!(pool.len(), hand_sizes.iter().sum::<usize>());
            let mut hands: [Vec<Card>; SEATS as usize] = Default::default();
            let mut rest = pool.iter();
            for (hand, size) in hands.iter_mut().zip(hand_sizes) {
                *hand = rest.by_ref().take(size).copied().collect();
            }
            let mut cards = hands_as_dealt(hands);
            for table_card in current {
                cards
                    .move_card(*table_card, Zone::Discard, Zone::Trick)
                    .expect("move the combination to the table");
            }
            let state = BigTwoState {
                opening,
                stop_on_first_out: false,
                turn,
                current_play: current.to_vec(),
                current_owner: Some(Seat(2)),
                passed,
                finish_order: Vec::new(),
                phase: Phase::Playing,
                opening_done: true,
            };
            (cards, state)
        };
        let pair_of_queens = [
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let triple_queens = [
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let three_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
        ];
        let four_pairs = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
        ];
        let four_pairs_and_a_single = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Seven, Suit::Clubs),
        ];
        let four_triples = [
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Six, Suit::Hearts),
        ];

        // Controls: seat 4 opened the pair of 3s, seat 1 beat
        // it with the pair of 4s, seat 2 beat that with the
        // pair of 5s, seat 3 beat that with the pair of 6s,
        // seats 4 and 1 passed, and seat 2 beat that back
        // with the queens, an eight-card discard whose
        // yet-earlier owner is seat 4; the same chain with
        // seat 4 the previous winner who opened the pair of
        // 3s, and over a nine-card discard where that winner
        // opened with a single everyone passed on before
        // leading the pair of 3s; seat 1 opened the pair of
        // 3s, seat 2 beat it with the pair of 4s, seat 3 beat
        // that with the pair of 5s, seat 4 beat that with the
        // pair of 6s, seat 1 passed, and seat 2 beat that
        // back with the queens, so the still-earlier owner
        // is the current owner; and seat 3 opened the pair of
        // 3s, seat 4 beat it with the pair of 4s, seat 1 beat
        // that with the pair of 5s, and seat 2 beat that with
        // the queens, a six-card discard where the
        // still-earlier combination is the opening one and no
        // yet-earlier owner is needed.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &four_pairs,
                OpeningRule::ThreeOfDiamonds,
                [11, 9, 11, 11],
                [true, false, false, true],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 9, 11, 11],
                [true, false, false, true],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs_and_a_single,
                OpeningRule::PreviousWinnerLeads(Seat(4)),
                [11, 9, 11, 10],
                [true, false, false, true],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs,
                OpeningRule::ThreeOfDiamonds,
                [11, 9, 11, 11],
                [true, false, false, false],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &three_pairs,
                OpeningRule::ThreeOfDiamonds,
                [11, 11, 11, 11],
                [false; SEATS as usize],
                Seat(3),
            ),
        ] {
            assert!(
                !module.legal_actions(&state, &cards, state.turn).is_empty(),
                "valid yet-earlier combination against {state:?}"
            );
        }

        // Seat 1 is the only possible beaten-combination
        // owner and played exactly that combination, seat 3
        // the only possible earlier-combination owner and
        // played exactly that combination, and seat 2 the
        // only possible still-earlier owner and played
        // exactly that combination beside the queens. Seat
        // 4, the only seat that could have played the
        // yet-earlier combination seat 2 beat, is screened by
        // seat 1: an active, unpassed seat clockwise between
        // seat 4 and seat 2, which acted on the yet-earlier
        // combination before seat 2 beat it and neither
        // passed nor finished. The same holds for a pair
        // over a nine-card discard and for a triple over a
        // twelve-card discard.
        for (cards, state) in [
            restored(
                &pair_of_queens,
                &four_pairs,
                OpeningRule::ThreeOfDiamonds,
                [11, 9, 11, 11],
                [false, false, false, true],
                Seat(3),
            ),
            restored(
                &pair_of_queens,
                &four_pairs_and_a_single,
                OpeningRule::ThreeOfDiamonds,
                [11, 9, 11, 10],
                [false, false, false, true],
                Seat(3),
            ),
            restored(
                &triple_queens,
                &four_triples,
                OpeningRule::ThreeOfDiamonds,
                [10, 7, 10, 10],
                [false, false, false, true],
                Seat(3),
            ),
        ] {
            let play = vec![cards_in(&cards, state.turn)[0]];
            assert!(
                module.legal_actions(&state, &cards, state.turn).is_empty(),
                "no legal actions against {state:?}"
            );
            assert_eq!(module.automatic_action(&state, &cards, state.turn), None);
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Play(play))
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "play refused against {state:?}"
            );
            assert_eq!(
                module
                    .apply(&state, &cards, state.turn, &Action::Pass)
                    .map(|_| ()),
                Err(BigTwoError::IllegalCombination),
                "pass refused against {state:?}"
            );
        }
    }
}
