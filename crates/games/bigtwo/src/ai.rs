//! A Big Two computer player (#1564): the pure strategy behind AI seats.
//!
//! [`SeatView`] is everything a human in one seat could see: their own
//! hand plus the public table (the combination to beat, who played it,
//! cards left per seat, the finishing order and whether 3♦ is still
//! required). It is built from [`BigTwoState::view`] and the seat's own
//! hand zone only, so the strategy has no path to another seat's cards or
//! the deck order.
//!
//! [`choose_action`] picks one of the engine's legal actions for that
//! seat. It never invents a move: the result is always an element of the
//! `legal` slice it is given (normally
//! [`GameModule::legal_actions`](dekki_rules_core::GameModule::legal_actions)),
//! so every AI play is legal under the pinned variant by construction,
//! including the opening card, pass lockout and lead reset. It is a pure
//! function with no randomness: the same view and legal actions always
//! give the same choice, so a hand replays identically.
//!
//! The heuristic plans the hand as rank groups:
//! - **Cost:** each single, pair or triple left is one more turn to shed.
//!   Aces and 2s count as lead-winners that offset a turn.
//! - **Lead:** choose the play that leaves the cheapest hand. That prefers
//!   five-card hands that clear several loose cards, and low groups over
//!   high ones. A lead that leaves exactly one combination goes before
//!   a cheaper-looking lead that leaves loose cards: it is a two-turn
//!   plan, where rank-group cost alone can prefer breaking two
//!   five-card hands into pairs. A lead that leaves exactly two
//!   combinations goes before hand cost too, behind the
//!   one-combination tier: it is a three-turn plan, where cost alone
//!   can tie the pair that preserves two flushes with a lower pair
//!   that breaks them and then prefer the lower pair. A lead that
//!   leaves exactly three combinations goes before hand cost next,
//!   behind the two-combination tier, on the same reasoning one turn
//!   later: it is a four-turn plan, where cost alone can tie the
//!   pair that preserves two flushes and a single with a lower pair
//!   that breaks the flushes. A lead that leaves exactly four
//!   combinations goes before hand cost next, behind the
//!   three-combination tier, on the same reasoning one turn later
//!   again: it is a five-turn plan, where cost alone can tie the
//!   single that preserves two flushes and two singles with a lower
//!   pair that breaks the flushes. A lead that leaves exactly five
//!   combinations goes before hand cost next, behind the
//!   four-combination tier, on the same reasoning one turn later
//!   again: it is a six-turn plan, where cost alone can tie the
//!   pair formed from a flush and a matching single with the queen
//!   that preserves the flush, and strength then breaks the flush.
//!   A lead that leaves exactly six combinations goes before hand
//!   cost next, behind the five-combination tier, on the same
//!   reasoning one turn later again: it is a seven-turn plan, where
//!   cost alone can tie the pair formed from a flush and a matching
//!   single with the queen that preserves the flush, an ace and a
//!   king, and strength then breaks the flush. A lead that
//!   leaves exactly seven combinations goes before hand cost
//!   next, behind the six-combination tier, on the same
//!   reasoning one turn later again: it is an eight-turn plan,
//!   where cost alone can tie the pair formed from a flush and a
//!   matching single with the queen that preserves the flush, a
//!   matching seven, an ace and a king, and strength then breaks
//!   the flush. A lead that leaves exactly eight combinations
//!   goes before hand cost next, behind the seven-combination
//!   tier, on the same reasoning one turn later again: it is a
//!   nine-turn plan, where cost alone can tie the pair formed
//!   from a flush and a matching single with the queen that
//!   preserves the flush, a matching seven, a four, an eight,
//!   an ace and a king, and strength then breaks the flush.
//!   A lead that leaves exactly nine combinations goes before
//!   hand cost next, behind the eight-combination tier, on the
//!   same reasoning one turn later again: it is a ten-turn
//!   plan, where cost alone can tie the queen that preserves
//!   a triple and eight singles with the triple, and strength
//!   then spends the triple. A lead that leaves exactly ten
//!   combinations goes before hand cost next, behind the
//!   nine-combination tier, on the same reasoning one turn
//!   later again: it is an eleven-turn plan, where cost alone
//!   can tie the queen that preserves a triple and nine
//!   singles with the triple, and strength then spends the
//!   triple. An unbeatable lead that leaves
//!   exactly one combination goes first instead: nobody can
//!   beat it, so no opponent gets a play before the lead
//!   returns and the remaining combination goes out.
//! - **Follow:** play only when it makes the hand cheaper, and hold 2s
//!   back early. A follow that leaves exactly one combination goes
//!   ahead of hand cost (but keeps the early hold on 2s): rank-group
//!   cost alone passes on one of two flushes, since the flush left
//!   behind costs the same as the pairs both flushes form together,
//!   yet following is a two-turn plan if it wins the lead. A follow
//!   that leaves exactly two combinations goes ahead of hand cost
//!   next, behind the one-combination tier and keeping the early
//!   hold on 2s: it is a three-turn plan, where cost alone can tie
//!   the pair that preserves two flushes with a lower pair that
//!   breaks them, or pass on a flush that leaves a flush and a pair
//!   at the same cost as the pairs they form together. A follow
//!   that leaves exactly three combinations goes ahead of hand
//!   cost next, behind the two-combination tier and keeping the
//!   early hold on 2s, on the same reasoning one turn later: it is
//!   a four-turn plan, where cost alone can tie the pair that
//!   preserves two flushes and a single with a lower pair that
//!   breaks the flushes, or pass on a flush that leaves a flush, a
//!   pair and a single at the same cost as the rank groups they
//!   form together. A follow that leaves exactly four combinations
//!   goes ahead of hand cost next, behind the three-combination
//!   tier and keeping the early hold on 2s, on the same reasoning
//!   one turn later again: it is a five-turn plan, where cost alone
//!   can pass on a flush that leaves a flush and three singles at
//!   the same cost as the rank groups they form together. A follow
//!   that leaves exactly five combinations goes ahead of hand
//!   cost next, behind the four-combination tier and keeping the
//!   early hold on 2s, on the same reasoning one turn later
//!   again: it is a six-turn plan, where cost alone can pass on
//!   a pair from a triple that leaves a flush, two pairs and two
//!   singles at the same cost as the rank groups they form
//!   together. A follow
//!   that leaves exactly six combinations goes ahead of hand
//!   cost next, behind the five-combination tier and keeping the
//!   early hold on 2s, on the same reasoning one turn later
//!   again: it is a seven-turn plan, where cost alone can pass on
//!   a pair from a triple that leaves a flush, a pair and four
//!   singles at the same cost as the rank groups they form
//!   together. A follow that leaves exactly seven combinations
//!   goes ahead of hand cost next, behind the six-combination
//!   tier and keeping the early hold on 2s, on the same reasoning
//!   one turn later again: it is an eight-turn plan, where cost
//!   alone can pass on a pair from a triple that leaves a flush
//!   and six singles at the same cost as the rank groups they
//!   form together. A follow that leaves exactly eight combinations
//!   goes ahead of hand cost next, behind the seven-combination
//!   tier and keeping the early hold on 2s, on the same reasoning
//!   one turn later again: it is a nine-turn plan, where cost
//!   alone can pass on a pair from a triple that leaves three
//!   pairs and five singles at the same cost as the rank groups
//!   they form together. A follow that leaves exactly nine combinations
//!   goes ahead of hand cost next, behind the eight-combination
//!   tier and keeping the early hold on 2s, on the same reasoning
//!   one turn later again: it is a ten-turn plan, where cost
//!   alone can pass on a pair from a triple that leaves two
//!   pairs and seven singles at the same cost as the rank groups
//!   they form together. A follow that leaves exactly ten combinations
//!   goes ahead of hand cost next, behind the nine-combination
//!   tier and keeping the early hold on 2s, on the same reasoning
//!   one turn later again: it is an eleven-turn plan, where cost
//!   alone can pass on a pair from a triple that leaves a pair
//!   and nine singles at the same cost as the rank groups
//!   they form together. A follow that leaves exactly eleven
//!   combinations goes ahead of hand cost next, behind the
//!   ten-combination tier and keeping the early hold on 2s, on
//!   the same reasoning one turn later again: it is a twelve-turn
//!   plan, where cost alone can pass on a single from a pair that
//!   leaves a pair and ten singles at the same cost as the rank
//!   groups they form together. Eleven is the last grouped tier:
//!   a follow leaves at most twelve cards, and twelve combinations
//!   would be twelve loose singles, no grouped plan. A follow
//!   that cannot be beaten and leaves exactly one combination spends
//!   2s early too, since it then goes out on the lead it wins back.
//!   A follow that cannot be beaten and leaves exactly two
//!   combinations spends 2s early next, behind the one-combination
//!   tier: the lead is guaranteed back for a three-turn plan, where
//!   a beatable follow leaving two combinations may never win it.
//!   A follow that cannot be beaten and leaves exactly three
//!   combinations spends 2s early next, behind the beatable
//!   two-combination tier: the lead is guaranteed back for a
//!   four-turn plan, where a beatable follow leaving three
//!   combinations may never win it. A follow that cannot be beaten
//!   and leaves exactly four combinations spends 2s early next,
//!   behind the beatable three-combination tier: the lead is
//!   guaranteed back for a five-turn plan, where a beatable follow
//!   leaving four combinations may never win it. A follow that
//!   cannot be beaten and leaves exactly five combinations spends
//!   2s early next, behind the beatable four-combination tier: the
//!   lead is guaranteed back for a six-turn plan, where a beatable
//!   follow leaving five combinations may never win it. A follow
//!   that cannot be beaten and leaves exactly six combinations
//!   spends 2s early next, behind the beatable five-combination
//!   tier: the lead is guaranteed back for a seven-turn plan, where
//!   a beatable follow leaving six combinations may never win it. A
//!   follow that cannot be beaten and leaves exactly seven
//!   combinations spends 2s early next, behind the beatable
//!   six-combination tier: the lead is guaranteed back for an
//!   eight-turn plan, where a beatable follow leaving seven
//!   combinations may never win it. A follow that cannot be beaten
//!   and leaves exactly eight combinations spends 2s early next,
//!   behind the beatable seven-combination tier: the lead is
//!   guaranteed back for a nine-turn plan, where a beatable follow
//!   leaving eight combinations may never win it. A follow that
//!   cannot be beaten and leaves exactly nine combinations spends
//!   2s early next, behind the beatable eight-combination tier:
//!   the lead is guaranteed back for a ten-turn plan, where a
//!   beatable follow leaving nine combinations may never win it.
//!   A follow that cannot be beaten and leaves exactly ten
//!   combinations spends 2s early next, behind the beatable
//!   nine-combination tier: the lead is guaranteed back for an
//!   eleven-turn plan, where a beatable follow leaving ten
//!   combinations may never win it. A follow that cannot be beaten
//!   and leaves exactly eleven combinations spends 2s early next,
//!   behind the beatable ten-combination tier: the lead is
//!   guaranteed back for a twelve-turn plan, where a beatable
//!   follow leaving eleven combinations may never win it. Eleven
//!   is the last grouped tier, since twelve combinations would be
//!   twelve loose singles. A beatable 2 still holds back early.
//! - **Endgame:** always go out when possible. When an opponent is about
//!   to go out, play the strongest legal beat, and avoid leading a
//!   combination of a size any such opponent could follow to go out (a
//!   single into a one-card seat, a pair into a two-card seat, a triple
//!   into a three-card seat, a five-card hand into a five-card seat).
//!   The same sizes threaten on a follow: an opponent holding exactly
//!   as many cards as the current play could follow it to go out, so a
//!   triple facing a three-card seat and a five-card hand facing a
//!   five-card seat also draw the strongest beat, not a cheap follow.
//!
//! Seat integration (host controls, service-driven pacing, UI) lives in
//! the service and app; this module is only the strategy.

use dekki_rules_core::{Card, HandCards, Rank, Seat, Suit, Zone};

use crate::combo::{CombinationKind, classify};
use crate::engine::{Action, BigTwoState, SEATS};
use crate::order::{card_key, rank_value, sort_cards};

/// Rank value of an ace in Big Two order (3 is 0, 2 is 12).
const ACE: u8 = 11;
/// Rank value of a 2, the highest rank.
const TWO: u8 = 12;
/// A hand at or below this many cards may spend its 2s freely.
const SPEND_TWOS_AT: usize = 6;
/// An opponent at or below this many cards is about to go out.
const THREAT_AT: u8 = 2;

/// What one seat can see: its own hand and the public table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatView {
    /// The seat this view belongs to.
    pub seat: Seat,
    /// The seat's own hand, sorted ascending by Big Two order.
    pub hand: Vec<Card>,
    /// The combination to beat; empty on a fresh lead.
    pub current_play: Vec<Card>,
    /// The seat that played `current_play`, if any.
    pub current_owner: Option<Seat>,
    /// Cards left per seat, in seat order.
    pub cards_left: [u8; SEATS as usize],
    /// Seats that have finished, in finish order.
    pub finish_order: Vec<Seat>,
    /// Whether the next play must still contain 3♦.
    pub opening_card_required: bool,
}

impl SeatView {
    /// The view for `seat`: the public fields of [`BigTwoState::view`] and
    /// the cards in `seat`'s own hand zone, nothing else.
    #[must_use]
    pub fn new(state: &BigTwoState, cards: &HandCards, seat: Seat) -> Self {
        let public = state.view(cards, seat);
        let mut hand = cards.cards_in(Zone::Hand(seat));
        sort_cards(&mut hand);
        Self {
            seat,
            hand,
            current_play: public.current_play,
            current_owner: public.current_owner,
            cards_left: public.cards_left,
            finish_order: public.finish_order,
            opening_card_required: public.opening_card_required,
        }
    }

    /// Whether the seat is leading (no combination to beat).
    fn is_lead(&self) -> bool {
        self.current_play.is_empty()
    }

    /// The fewest cards any other unfinished seat holds, if any.
    fn closest_opponent(&self) -> Option<u8> {
        self.opponent_counts().min()
    }

    /// Whether any other unfinished seat holds exactly `left` cards.
    fn has_opponent_with(&self, left: u8) -> bool {
        self.opponent_counts().any(|count| count == left)
    }

    /// Cards left for every other unfinished seat still holding cards.
    fn opponent_counts(&self) -> impl Iterator<Item = u8> + '_ {
        (1..=SEATS)
            .map(Seat)
            .filter(|seat| *seat != self.seat && !self.finish_order.contains(seat))
            .map(|seat| self.cards_left[usize::from(seat.0 - 1)])
            .filter(|left| *left > 0)
    }
}

/// The action the AI takes for `view`, chosen from `legal`. `None` only
/// when `legal` is empty (not this seat's turn, or the hand is over).
#[must_use]
pub fn choose_action(view: &SeatView, legal: &[Action]) -> Option<Action> {
    let plays: Vec<&Vec<Card>> = legal
        .iter()
        .filter_map(|action| match action {
            Action::Play(cards) => Some(cards),
            Action::Pass => None,
        })
        .collect();
    let can_pass = legal.iter().any(|action| matches!(action, Action::Pass));

    // Going out ends the hand for this seat: always take it.
    if let Some(out) = plays.iter().find(|cards| cards.len() == view.hand.len()) {
        return Some(Action::Play((*out).clone()));
    }

    let closest = view.closest_opponent();
    // A follow is also threatened when an opponent holds exactly as
    // many cards as the current play: that seat could follow the play
    // with its whole hand to go out. This extends the one-/two-card
    // threat to a triple facing a three-card seat and a five-card
    // hand facing a five-card seat, mirroring `lead_risk`.
    let follow_threat = !view.is_lead()
        && u8::try_from(view.current_play.len()).is_ok_and(|size| view.has_opponent_with(size));
    let threatened = closest.is_some_and(|left| left <= THREAT_AT) || follow_threat;
    let chosen = if view.is_lead() {
        best_lead(view, &plays)
    } else {
        best_follow(view, &plays, threatened)
    };
    match chosen {
        Some(cards) => Some(Action::Play(cards.clone())),
        None if can_pass => Some(Action::Pass),
        // A lead has no pass; fall back to the cheapest legal play.
        None => plays
            .iter()
            .min_by_key(|cards| strength(cards))
            .map(|cards| Action::Play((*cards).clone())),
    }
}

/// The lead that leaves the cheapest hand, low plays first on ties.
/// A lead leaving exactly one combination ranks ahead of hand cost
/// (but behind `lead_risk`): the hand is then two plays from out,
/// while a lead leaving loose cards needs at least three, however
/// cheap its rank groups look. Two flushes of the same ranks are the
/// case rank-group cost gets wrong — breaking them into pairs leaves
/// four pairs, cheaper than a flush, but five pair turns instead of
/// two flush turns. A lead leaving exactly two combinations ranks
/// ahead of hand cost next, on the same reasoning one turn later:
/// two flushes plus a pair is a three-turn plan if the pair leads,
/// but cost ties that pair with a lower pair formed from the
/// flushes, and strength then breaks a flush for a six-pair hand.
/// A lead leaving exactly three combinations ranks ahead of hand
/// cost after that: two flushes plus a pair and a king is a
/// four-turn plan if the pair leads, but cost ties that pair with
/// the lower pairs formed from the flushes, and strength then
/// breaks both flushes. A lead leaving exactly four combinations
/// ranks ahead of hand cost after that: two flushes plus a queen,
/// a king and an ace is a five-turn plan if the queen leads, but
/// cost ties that single with the lower pairs formed from the
/// flushes, and strength then breaks both flushes. A lead leaving
/// exactly five combinations ranks ahead of hand cost after that:
/// a flush, two matching singles, a pair, a queen and a king is a
/// six-turn plan if the queen leads, but cost ties that single
/// with the lower pairs formed from the flush and a matching
/// single, and strength then breaks the flush. A lead leaving
/// exactly six combinations ranks ahead of hand cost after that:
/// a flush, two matching singles, a pair, a queen, a king and an
/// ace is a seven-turn plan if the queen leads, but cost ties that
/// single with the lower pairs formed from the flush and a
/// matching single, and strength then breaks the flush. A lead
/// leaving exactly seven combinations ranks ahead of hand cost
/// after that: a flush, two matching singles, a pair, a matching
/// seven, a queen, a king and an ace is an eight-turn plan if
/// the queen leads, but cost ties that single with the lower
/// pairs formed from the flush and a matching single, and
/// strength then breaks the flush. A lead leaving exactly
/// eight combinations ranks ahead of hand cost after that: a
/// flush, two matching singles, a matching seven, a four, an
/// eight, a queen, a king and an ace is a nine-turn plan if
/// the queen leads, but cost ties that single with the lower
/// pairs formed from the flush and a matching single, and
/// strength then breaks the flush. A lead leaving exactly
/// nine combinations ranks ahead of hand cost after that: a
/// triple, eight singles and a queen is a ten-turn plan if
/// the queen leads, but cost ties that single with the
/// triple, and strength then spends the triple. A lead
/// leaving exactly ten combinations ranks ahead of hand
/// cost after that: a triple, nine singles and a queen is
/// an eleven-turn plan if the queen leads, but cost ties
/// that single with the triple, and strength then spends
/// the triple.
fn best_lead<'a>(view: &SeatView, plays: &[&'a Vec<Card>]) -> Option<&'a Vec<Card>> {
    // An unbeatable lead that leaves exactly one combination is a
    // forced finish: nobody can beat it, so the lead comes back with
    // no opponent having played, and the remaining combination goes
    // out. Leading that remaining combination first would leave the
    // unbeatable cards behind, but an opponent could beat it and
    // another could then go out before the turn returns. A beatable
    // lead (a pair of 2s without 2♠ can still lose to a pair
    // containing it) or one leaving loose cards earns no exception.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| is_unbeatable(cards) && classify(&remaining(&view.hand, cards)).is_some())
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    let highest = view.hand.iter().copied().max_by_key(|card| card_key(*card));
    let highest_pair = plays
        .iter()
        .copied()
        .filter(|cards| cards.len() == 2)
        .max_by_key(|cards| strength(cards));
    let highest_triple = plays
        .iter()
        .copied()
        .filter(|cards| cards.len() == 3)
        .max_by_key(|cards| strength(cards));
    let highest_five = plays
        .iter()
        .copied()
        .filter(|cards| cards.len() == 5)
        .max_by_key(|cards| strength(cards));
    plays.iter().copied().min_by_key(|cards| {
        let rest = remaining(&view.hand, cards);
        let one = rest.is_empty() || classify(&rest).is_some();
        let two = is_two_combinations(&rest);
        // A hand that partitions into two combinations often also
        // partitions into three (a flush and a pair is also a flush
        // and two singles), so the three-combination tier counts
        // only hands the earlier tiers do not already cover.
        let three = !one && !two && is_three_combinations(&rest);
        // Likewise, a hand that partitions into three combinations
        // often also partitions into four (a flush, a pair and a
        // single is also a flush and three singles), so the
        // four-combination tier counts only hands the earlier tiers
        // do not already cover.
        let four = !one && !two && !three && is_four_combinations(&rest);
        // Likewise, a hand that partitions into four combinations
        // often also partitions into five (a flush, a pair and two
        // singles is also a flush and four singles), so the
        // five-combination tier counts only hands the earlier tiers
        // do not already cover.
        let five = !one && !two && !three && !four && is_five_combinations(&rest);
        // Likewise, a hand that partitions into five combinations
        // often also partitions into six (a flush, a pair and three
        // singles is also a flush and five singles), so the
        // six-combination tier counts only hands the earlier tiers
        // do not already cover.
        let six = !one && !two && !three && !four && !five && is_six_combinations(&rest);
        // Likewise, a hand that partitions into six combinations
        // often also partitions into seven (a flush, a pair and
        // four singles is also a flush and six singles), so the
        // seven-combination tier counts only hands the earlier
        // tiers do not already cover.
        let seven =
            !one && !two && !three && !four && !five && !six && is_seven_combinations(&rest);
        // Likewise, a hand that partitions into seven combinations
        // often also partitions into eight (a flush, a pair and
        // five singles is also a flush and seven singles), so the
        // eight-combination tier counts only hands the earlier
        // tiers do not already cover.
        let eight = !one
            && !two
            && !three
            && !four
            && !five
            && !six
            && !seven
            && is_eight_combinations(&rest);
        // Likewise, a hand that partitions into eight combinations
        // often also partitions into nine (two pairs and six
        // singles is also a pair and eight singles), so the
        // nine-combination tier counts only hands the earlier
        // tiers do not already cover.
        let nine = !one
            && !two
            && !three
            && !four
            && !five
            && !six
            && !seven
            && !eight
            && is_nine_combinations(&rest);
        // Likewise, a hand that partitions into nine combinations
        // often also partitions into ten (a triple and eight
        // singles is also a pair and nine singles), so the
        // ten-combination tier counts only hands the earlier
        // tiers do not already cover.
        let ten = !one
            && !two
            && !three
            && !four
            && !five
            && !six
            && !seven
            && !eight
            && !nine
            && is_ten_combinations(&rest);
        (
            lead_risk(
                cards,
                view,
                highest,
                highest_pair,
                highest_triple,
                highest_five,
            ),
            // The combination tiers in order, as one array so the
            // key stays within the tuple `Ord` arity.
            [
                u8::from(!one),
                u8::from(!two),
                u8::from(!three),
                u8::from(!four),
                u8::from(!five),
                u8::from(!six),
                u8::from(!seven),
                u8::from(!eight),
                u8::from(!nine),
                u8::from(!ten),
            ],
            hand_cost(&rest),
            strength(cards),
        )
    })
}

/// Whether `cards` partitions into exactly two combinations. Only
/// lengths that are the sum of two combination sizes (1, 2, 3 or 5)
/// can, which also bounds the subset search: the first combination
/// must contain `cards[0]`, so each partition is tried once.
fn is_two_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 2..=8 | 10) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        let second = cards.len() - first;
        if !matches!(first, 1 | 2 | 3 | 5) || !matches!(second, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut second_cards) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                second_cards.push(*card);
            }
        }
        classify(&first_cards).is_some() && classify(&second_cards).is_some()
    })
}

/// Whether `cards` partitions into exactly three combinations. The
/// first combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into two. Only
/// lengths that are the sum of three combination sizes (1, 2, 3 or
/// 5) can, which bounds the subset search.
fn is_three_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 3..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && is_two_combinations(&rest)
    })
}

/// Whether `cards` partitions into exactly four combinations. The
/// first combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into three. Only
/// lengths that are the sum of four combination sizes (1, 2, 3 or
/// 5) can, which bounds the subset search.
fn is_four_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 4..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && is_three_combinations(&rest)
    })
}

/// Whether `cards` partitions into exactly five combinations. The
/// first combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into four. Only
/// lengths that are the sum of five combination sizes (1, 2, 3 or
/// 5) can, which bounds the subset search.
fn is_five_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 5..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && is_four_combinations(&rest)
    })
}

/// Whether `cards` partitions into exactly six combinations with
/// at least one multi-card combination among them. The first
/// combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into five. Only
/// lengths that are the sum of six combination sizes (1, 2, 3 or
/// 5) can, which bounds the subset search; the length floor
/// excludes six loose singles, which partition trivially but are
/// no grouped plan worth following for.
fn is_six_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 7..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && is_five_combinations(&rest)
    })
}

/// Whether `cards` partitions into exactly seven combinations with
/// at least one multi-card combination among them. The first
/// combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into six: either
/// six loose singles, or a six-combination partition with a
/// multi-card combination. Only lengths that are the sum of seven
/// combination sizes (1, 2, 3 or 5) can, which bounds the subset
/// search; the length floor excludes seven loose singles, which
/// partition trivially but are no grouped plan worth following
/// for.
fn is_seven_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 8..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && (rest.len() == 6 || is_six_combinations(&rest))
    })
}

/// Whether `cards` partitions into exactly eight combinations with
/// at least one multi-card combination among them. The first
/// combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into seven:
/// either seven loose singles, or a seven-combination partition
/// with a multi-card combination. Only lengths that are the sum
/// of eight combination sizes (1, 2, 3 or 5) can, which bounds
/// the subset search; the length floor excludes eight loose
/// singles, which partition trivially but are no grouped plan
/// worth following for.
fn is_eight_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 9..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && (rest.len() == 7 || is_seven_combinations(&rest))
    })
}

/// Whether `cards` partitions into exactly nine combinations with
/// at least one multi-card combination among them. The first
/// combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into eight:
/// either eight loose singles, or an eight-combination partition
/// with a multi-card combination. Only lengths that are the sum
/// of nine combination sizes (1, 2, 3 or 5) can, which bounds
/// the subset search; the length floor excludes nine loose
/// singles, which partition trivially but are no grouped plan
/// worth following for.
fn is_nine_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 10..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && (rest.len() == 8 || is_eight_combinations(&rest))
    })
}

/// Whether `cards` partitions into exactly ten combinations with
/// at least one multi-card combination among them. The first
/// combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into nine:
/// either nine loose singles, or a nine-combination partition
/// with a multi-card combination. Only lengths that are the sum
/// of ten combination sizes (1, 2, 3 or 5) can, which bounds
/// the subset search; the length floor excludes ten loose
/// singles, which partition trivially but are no grouped plan
/// worth following for.
fn is_ten_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 11..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && (rest.len() == 9 || is_nine_combinations(&rest))
    })
}

/// Whether `cards` partitions into exactly eleven combinations
/// with at least one multi-card combination among them. The first
/// combination must contain `cards[0]`, so each partition is
/// tried once, and the remainder must partition into ten: either
/// ten loose singles, or a ten-combination partition with a
/// multi-card combination. Only lengths that are the sum of
/// eleven combination sizes (1, 2, 3 or 5) can, which bounds the
/// subset search; the length floor excludes eleven loose singles,
/// which partition trivially but are no grouped plan worth
/// following for.
fn is_eleven_combinations(cards: &[Card]) -> bool {
    if !matches!(cards.len(), 12..=13) {
        return false;
    }
    (1u32..(1 << cards.len())).any(|mask| {
        if mask & 1 == 0 {
            return false;
        }
        let first = mask.count_ones() as usize;
        if !matches!(first, 1 | 2 | 3 | 5) {
            return false;
        }
        let (mut first_cards, mut rest) = (Vec::new(), Vec::new());
        for (index, card) in cards.iter().enumerate() {
            if mask & (1 << index) != 0 {
                first_cards.push(*card);
            } else {
                rest.push(*card);
            }
        }
        classify(&first_cards).is_some() && (rest.len() == 10 || is_ten_combinations(&rest))
    })
}

/// How easily a lead lets an opponent about to go out finish: 0 for a
/// lead no such opponent can follow to finish, 1 for this hand's
/// strongest lead of a size one of them could follow to finish, 2 for
/// any weaker lead of such a size. A one-card seat can only go out on
/// a single, a two-card seat only on a pair, a three-card seat only
/// on a triple and a five-card seat only on a five-card hand, so
/// other sizes are safe; a 2 single, a pair of 2s, a triple of 2s and
/// the top straight flush cannot be beaten at all. Every such
/// opponent counts, not only the closest: with seats at one and two
/// cards, both a single and a pair lead can be followed to finish, by
/// different seats.
fn lead_risk(
    cards: &[Card],
    view: &SeatView,
    highest: Option<Card>,
    highest_pair: Option<&Vec<Card>>,
    highest_triple: Option<&Vec<Card>>,
    highest_five: Option<&Vec<Card>>,
) -> u8 {
    let one_card_threat = view.has_opponent_with(1);
    let two_card_threat = view.has_opponent_with(2);
    let three_card_threat = view.has_opponent_with(3);
    let five_card_threat = view.has_opponent_with(5);
    match cards.len() {
        1 if one_card_threat && rank_value(cards[0].rank()) == TWO => 0,
        1 if one_card_threat && Some(cards[0]) == highest => 1,
        1 if one_card_threat => 2,
        2 if two_card_threat && cards.iter().all(|card| rank_value(card.rank()) == TWO) => 0,
        2 if two_card_threat && highest_pair.is_some_and(|pair| pair.as_slice() == cards) => 1,
        2 if two_card_threat => 2,
        3 if three_card_threat && cards.iter().all(|card| rank_value(card.rank()) == TWO) => 0,
        3 if three_card_threat
            && highest_triple.is_some_and(|triple| triple.as_slice() == cards) =>
        {
            1
        }
        3 if three_card_threat => 2,
        5 if five_card_threat && is_top_straight_flush(cards) => 0,
        5 if five_card_threat && highest_five.is_some_and(|five| five.as_slice() == cards) => 1,
        5 if five_card_threat => 2,
        _ => 0,
    }
}

/// Whether a legal combination cannot be beaten at all: a single,
/// pair or triple containing 2♠ (the highest card, so its key is the
/// highest of its size), or the top straight flush. A pair or triple
/// of 2s without 2♠ is still beatable by one containing it.
fn is_unbeatable(cards: &[Card]) -> bool {
    match cards.len() {
        1..=3 => cards.contains(&Card::new(Rank::Two, Suit::Spades)),
        5 => is_top_straight_flush(cards),
        _ => false,
    }
}

/// Whether `cards` is the unbeatable five-card hand: the highest
/// straight flush, 10♠ J♠ Q♠ K♠ A♠. A straight flush containing A♠
/// can only be that hand, and no category or key beats it.
fn is_top_straight_flush(cards: &[Card]) -> bool {
    classify(cards).is_some_and(|combination| combination.kind == CombinationKind::StraightFlush)
        && cards.contains(&Card::new(Rank::Ace, Suit::Spades))
}

/// The follow worth making, or `None` to pass.
fn best_follow<'a>(
    view: &SeatView,
    plays: &[&'a Vec<Card>],
    threatened: bool,
) -> Option<&'a Vec<Card>> {
    if plays.is_empty() {
        return None;
    }
    if threatened {
        // Hold the lead away from a seat about to go out.
        return plays.iter().copied().max_by_key(|cards| strength(cards));
    }
    // An unbeatable follow that leaves exactly one combination is a
    // forced finish: nobody can beat it, so the lead comes back and
    // the remaining combination goes out. That is worth spending 2s
    // on even early, when they would otherwise be held back. A
    // beatable follow (a pair of 2s without 2♠ can still lose to a
    // pair containing it) or one leaving loose cards earns no such
    // exception.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| is_unbeatable(cards) && classify(&remaining(&view.hand, cards)).is_some())
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    let now = hand_cost(&view.hand);
    let early = view.hand.len() > SPEND_TWOS_AT;
    // A beatable follow that leaves exactly one combination ranks
    // ahead of hand cost, mirroring the lead tier: one of two
    // flushes leaves a flush costing the same as the pairs both
    // flushes form together, so the cost filter below would pass,
    // but following sheds five cards and leaves a single play to go
    // out with if it wins the lead. The early hold on 2s still
    // applies — only the unbeatable follows spend them early,
    // since a beatable follow does not guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| {
            let rest = remaining(&view.hand, cards);
            !rest.is_empty() && classify(&rest).is_some()
        })
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly two combinations
    // spends 2s early too, behind the one-combination tier and
    // ahead of the beatable two-combination tier below: nobody can
    // beat it, so the lead is guaranteed back and the two
    // combinations left behind are a three-turn plan. A beatable
    // pair of 2s without 2♠ earns no such exception, since a pair
    // containing it could still take the lead. The threatened and
    // unbeatable-one cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| is_unbeatable(cards) && is_two_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly two combinations ranks
    // ahead of hand cost next, mirroring the lead tier one turn
    // later: with two flushes and a pair of queens, following a
    // pair of 4s with a pair from the flushes ties on cost with the
    // queens and wins on strength, breaking both flushes into five
    // pairs, while the queens leave a three-turn plan; following a
    // flush instead leaves a flush and a pair costing the same as
    // the six pairs they form together, so the cost filter below
    // would pass on that three-turn plan too. The threatened,
    // unbeatable and one-combination cases above keep precedence,
    // and the early hold on 2s still applies, since a beatable
    // follow does not guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_two_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly three combinations
    // spends 2s early too, behind the beatable two-combination
    // tier above and ahead of the beatable three-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the three combinations left behind are a four-turn plan.
    // A beatable pair of 2s without 2♠ earns no such exception,
    // since a pair containing it could still take the lead, and
    // neither does an unbeatable follow leaving twelve or more
    // combinations, where the guaranteed lead buys a longer plan
    // than the 2s are worth early. The threatened, unbeatable-one,
    // unbeatable-two and beatable one- and two-combination cases
    // above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| {
            is_unbeatable(cards) && is_three_combinations(&remaining(&view.hand, cards))
        })
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly three combinations
    // ranks ahead of hand cost next, mirroring the lead tier one
    // turn later: with two flushes, a pair of queens and a king,
    // following a pair of 4s with a pair from the flushes ties on
    // cost with the queens and wins on strength, breaking both
    // flushes, while the queens leave a four-turn plan; following
    // a flush instead leaves a flush, a pair and a single costing
    // the same as the rank groups they form together, so the cost
    // filter below would pass on that four-turn plan too. The
    // threatened, unbeatable, one-combination, two-combination and
    // unbeatable-three cases above keep precedence, and the early
    // hold on 2s still
    // applies, since a beatable follow does not guarantee the lead
    // returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_three_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly four combinations
    // spends 2s early too, behind the beatable three-combination
    // tier above and ahead of the beatable four-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the four combinations left behind are a five-turn plan.
    // A beatable pair of 2s without 2♠ earns no such exception,
    // since a pair containing it could still take the lead, and
    // neither does an unbeatable follow leaving twelve or more
    // combinations, where the guaranteed lead buys a longer plan
    // than the 2s are worth early. The threatened, unbeatable-one,
    // unbeatable-two, unbeatable-three and beatable one-, two- and
    // three-combination cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| is_unbeatable(cards) && is_four_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly four combinations
    // ranks ahead of hand cost next, mirroring the lead tier one
    // turn later again: with two flushes plus a queen, a king and
    // an ace, following a flush leaves a flush and the three
    // singles costing the same by rank groups as the whole hand,
    // so the cost filter below would pass on that five-turn plan.
    // The threatened, unbeatable, one-, two-, three- and
    // unbeatable-four cases above keep precedence (a remainder
    // that also partitions into fewer combinations is claimed by
    // those tiers first), and the early hold on 2s still applies,
    // since a beatable follow does not guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_four_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly five combinations
    // spends 2s early too, behind the beatable four-combination
    // tier above and ahead of the beatable five-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the five combinations left behind are a six-turn plan.
    // A beatable pair of 2s without 2♠ earns no such exception,
    // since a pair containing it could still take the lead, and
    // neither does an unbeatable follow leaving twelve or more
    // combinations, where the guaranteed lead buys a longer plan
    // than the 2s are worth early. The threatened, unbeatable-one
    // to unbeatable-four and beatable one- to four-combination
    // cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| is_unbeatable(cards) && is_five_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly five combinations
    // ranks ahead of hand cost next, mirroring the four-combination
    // tier one turn later again: with a flush, pairs of 6s and 8s,
    // three queens and a king, following a pair of queens leaves
    // the flush, both pairs, a queen and the king costing the same
    // by rank groups as the whole hand, so the cost filter below
    // would pass on that six-turn plan. The threatened, unbeatable,
    // one-, two-, three-, four- and unbeatable-five cases above keep
    // precedence (a remainder that also partitions into fewer
    // combinations is claimed by those tiers first), and the early
    // hold on 2s still applies, since a beatable follow does not
    // guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_five_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly six combinations
    // spends 2s early too, behind the beatable five-combination
    // tier above and ahead of the beatable six-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the six combinations left behind are a seven-turn plan.
    // A beatable pair of 2s without 2♠ earns no such exception,
    // since a pair containing it could still take the lead, and
    // neither does an unbeatable follow leaving twelve or more
    // combinations, where the guaranteed lead buys a longer plan
    // than the 2s are worth early. The threatened, unbeatable-one
    // to unbeatable-five and beatable one- to five-combination
    // cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| is_unbeatable(cards) && is_six_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly six combinations
    // ranks ahead of hand cost next, mirroring the five-combination
    // tier one turn later again: with a flush, a pair of 6s, a 4,
    // an 8, three queens and a king, following a pair of queens
    // leaves the flush, the pair, the 4, the 8, a queen and the
    // king costing the same by rank groups as the whole hand, so
    // the cost filter below would pass on that seven-turn plan.
    // The threatened, unbeatable, one-, two-, three-, four-,
    // five- and unbeatable-six cases above keep precedence (a remainder
    // that also partitions into fewer combinations is claimed by
    // those tiers first), and the early hold on 2s still applies,
    // since a beatable follow does not guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_six_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly seven combinations
    // spends 2s early too, behind the beatable six-combination
    // tier above and ahead of the beatable seven-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the seven combinations left behind are an eight-turn
    // plan. A beatable pair of 2s without 2♠ earns no such
    // exception, since a pair containing it could still take the
    // lead, and neither does an unbeatable follow leaving twelve
    // or more combinations, where the guaranteed lead buys a
    // longer plan than the 2s are worth early. The threatened,
    // unbeatable-one to unbeatable-six and beatable one- to
    // six-combination cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| {
            is_unbeatable(cards) && is_seven_combinations(&remaining(&view.hand, cards))
        })
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly seven combinations
    // ranks ahead of hand cost next, mirroring the six-combination
    // tier one turn later again: with a flush, a 4, an 8, a 10,
    // three queens, a king and an ace, following a pair of queens
    // leaves the flush and six singles costing the same by rank
    // groups as the whole hand, so the cost filter below would
    // pass on that eight-turn plan. The threatened, unbeatable,
    // one-, two-, three-, four-, five-, six- and unbeatable-seven
    // cases above keep precedence (a remainder that also partitions
    // into fewer combinations is claimed by those tiers first), and
    // the early hold on 2s still applies, since a beatable follow
    // does not guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_seven_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly eight combinations
    // spends 2s early too, behind the beatable seven-combination
    // tier above and ahead of the beatable eight-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the eight combinations left behind are a nine-turn plan.
    // A beatable pair of 2s without 2♠ earns no such exception,
    // since a pair containing it could still take the lead, and
    // neither does an unbeatable follow leaving twelve or more
    // combinations, where the guaranteed lead buys a longer plan
    // than the 2s are worth early. The threatened, unbeatable-one
    // to unbeatable-seven and beatable one- to seven-combination
    // cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| {
            is_unbeatable(cards) && is_eight_combinations(&remaining(&view.hand, cards))
        })
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly eight combinations
    // ranks ahead of hand cost next, mirroring the seven-combination
    // tier one turn later again: with pairs of 4s, 7s and 10s, a 3,
    // a 5, three queens, a king and an ace, following a pair of
    // queens leaves the three pairs and five singles costing the
    // same by rank groups as the whole hand, so the cost filter
    // below would pass on that nine-turn plan. The threatened,
    // unbeatable, one-, two-, three-, four-, five-, six-, seven-
    // and unbeatable-eight cases above keep precedence (a remainder
    // that also partitions into fewer combinations is claimed by
    // those tiers first), and the early hold on 2s still applies,
    // since a beatable follow does not guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_eight_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly nine combinations
    // spends 2s early too, behind the beatable eight-combination
    // tier above and ahead of the beatable nine-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the nine combinations left behind are a ten-turn plan.
    // A beatable pair of 2s without 2♠ earns no such exception,
    // since a pair containing it could still take the lead, and
    // neither does an unbeatable follow leaving twelve or more
    // combinations, where the guaranteed lead buys a longer plan
    // than the 2s are worth early. The threatened, unbeatable-one
    // to unbeatable-eight and beatable one- to eight-combination
    // cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| is_unbeatable(cards) && is_nine_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly nine combinations
    // ranks ahead of hand cost next, mirroring the eight-combination
    // tier one turn later again: with pairs of 4s and 9s, a 3, a
    // 6, an 8, a jack, three queens, a king and an ace, following
    // a pair of jacks leaves the two pairs and seven singles
    // costing the same by rank groups as the whole hand, so the
    // cost filter below would pass on that ten-turn plan. The
    // threatened, unbeatable, one-, two-, three-, four-, five-,
    // six-, seven-, eight- and unbeatable-nine cases above keep
    // precedence (a remainder that also partitions into fewer
    // combinations is claimed by those tiers first), and the
    // early hold on 2s still applies, since a beatable follow
    // does not guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_nine_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly ten combinations
    // spends 2s early too, behind the beatable nine-combination
    // tier above and ahead of the beatable ten-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the ten combinations left behind are an eleven-turn
    // plan. A beatable pair of 2s without 2♠ earns no such
    // exception, since a pair containing it could still take the
    // lead, and neither does an unbeatable follow leaving twelve
    // or more combinations, where the guaranteed lead buys a
    // longer plan than the 2s are worth early. The threatened,
    // unbeatable-one to unbeatable-nine and beatable one- to
    // nine-combination cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| is_unbeatable(cards) && is_ten_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly ten combinations
    // ranks ahead of hand cost next, mirroring the nine-combination
    // tier one turn later again: with a pair of 4s, a 3, a 5, a
    // 6, an 8, a 9, a jack, three queens, a king and an ace,
    // following a pair of jacks leaves the pair and nine singles
    // costing the same by rank groups as the whole hand, so the
    // cost filter below would pass on that eleven-turn plan. The
    // threatened, unbeatable, one-, two-, three-, four-, five-,
    // six-, seven-, eight-, unbeatable-nine, nine- and
    // unbeatable-ten cases above keep precedence (a remainder
    // that also partitions into fewer combinations is claimed by
    // those tiers first), and the early hold on 2s still applies,
    // since a beatable follow does not guarantee the lead
    // returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_ten_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    // An unbeatable follow that leaves exactly eleven combinations
    // spends 2s early too, behind the beatable ten-combination
    // tier above and ahead of the beatable eleven-combination tier
    // below: nobody can beat it, so the lead is guaranteed back
    // and the eleven combinations left behind are a twelve-turn
    // plan. A beatable 2 without 2♠ earns no such exception, since
    // the 2♠ could still take the lead. Eleven is the last grouped
    // tier: twelve combinations would be twelve loose singles, no
    // grouped plan worth spending 2s for. The threatened,
    // unbeatable-one to unbeatable-ten and beatable one- to
    // ten-combination cases above keep precedence.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| {
            is_unbeatable(cards) && is_eleven_combinations(&remaining(&view.hand, cards))
        })
        .min_by_key(|cards| strength(cards))
    {
        return Some(setup);
    }
    // A beatable follow that leaves exactly eleven combinations
    // ranks ahead of hand cost next, mirroring the ten-combination
    // tier one turn later again: with pairs of 4s and aces, a 3,
    // a 5, a 6, an 8, a 9, a 10, a queen, a king and a 2,
    // following a king with an ace leaves the pair and ten
    // singles costing the same by rank groups as the whole hand,
    // so the cost filter below would pass on that twelve-turn
    // plan. The threatened, unbeatable, one-, two-, three-,
    // four-, five-, six-, seven-, eight-, unbeatable-nine,
    // nine-, unbeatable-ten, ten- and unbeatable-eleven cases
    // above keep precedence (a remainder that also partitions into fewer
    // combinations is claimed by those tiers first), and the
    // early hold on 2s still applies, since a beatable follow
    // does not guarantee the lead returns.
    if let Some(setup) = plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .filter(|cards| is_eleven_combinations(&remaining(&view.hand, cards)))
        .min_by_key(|cards| (hand_cost(&remaining(&view.hand, cards)), strength(cards)))
    {
        return Some(setup);
    }
    plays
        .iter()
        .copied()
        .filter(|cards| !(early && cards.iter().any(|card| rank_value(card.rank()) == TWO)))
        .map(|cards| (hand_cost(&remaining(&view.hand, cards)), cards))
        .filter(|(cost, _)| *cost < now)
        .min_by_key(|(cost, cards)| (*cost, strength(cards)))
        .map(|(_, cards)| cards)
}

/// `hand` without the cards in `play`.
fn remaining(hand: &[Card], play: &[Card]) -> Vec<Card> {
    hand.iter()
        .copied()
        .filter(|card| !play.contains(card))
        .collect()
}

/// How costly a hand is to shed: two points per rank group still to
/// play (four of a rank is two pairs), less one per group of aces or 2s,
/// which win leads back. Lower is better.
fn hand_cost(hand: &[Card]) -> i32 {
    let mut counts = [0u8; 13];
    for card in hand {
        counts[usize::from(rank_value(card.rank()))] += 1;
    }
    let mut cost = 0i32;
    for (rank, count) in counts.iter().enumerate() {
        let groups = match count {
            0 => 0,
            1..=3 => 1,
            _ => 2,
        };
        cost += 2 * groups;
        if groups > 0 && u8::try_from(rank).is_ok_and(|rank| rank >= ACE) {
            cost -= groups;
        }
    }
    cost
}

/// A total order on plays: category, then key, then the card keys,
/// matching the engine's fallback order.
///
/// Between plays of the same size this is their real strength. Across
/// sizes it is only a tie-break (in [`best_lead`] after the hand cost,
/// and in the no-pass fallback). Singles, pairs and triples share
/// category 0 while five-card hands take 1 to 5, so on equal cost a
/// smaller play sorts first.
fn strength(cards: &[Card]) -> (u8, u32, Vec<u8>) {
    let (category, key) = classify(cards).map_or((0, 0), |combination| {
        (combination.kind.category(), combination.key())
    });
    let mut keys: Vec<u8> = cards.iter().map(|card| card_key(*card)).collect();
    keys.sort_unstable();
    (category, key, keys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::{Rank, Suit};

    fn card(rank: Rank, suit: Suit) -> Card {
        Card::new(rank, suit)
    }

    fn view(hand: Vec<Card>, current_play: Vec<Card>, cards_left: [u8; 4]) -> SeatView {
        let mut hand = hand;
        sort_cards(&mut hand);
        SeatView {
            seat: Seat(1),
            hand,
            current_play,
            current_owner: None,
            cards_left,
            finish_order: Vec::new(),
            opening_card_required: false,
        }
    }

    /// Two flushes of the same ranks, diamonds below hearts.
    fn two_flushes() -> (Vec<Card>, Vec<Card>) {
        let ranks = [Rank::Three, Rank::Five, Rank::Seven, Rank::Nine, Rank::Jack];
        (
            ranks
                .iter()
                .map(|rank| card(*rank, Suit::Diamonds))
                .collect(),
            ranks.iter().map(|rank| card(*rank, Suit::Hearts)).collect(),
        )
    }

    #[test]
    fn no_legal_action_means_no_choice() {
        let v = view(
            vec![card(Rank::Three, Suit::Diamonds)],
            Vec::new(),
            [1, 5, 5, 5],
        );
        assert_eq!(choose_action(&v, &[]), None);
    }

    #[test]
    fn goes_out_when_the_whole_hand_is_legal() {
        let pair = vec![
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
        ];
        let v = view(pair.clone(), Vec::new(), [2, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![pair[0]]),
            Action::Play(vec![pair[1]]),
            Action::Play(pair.clone()),
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn leads_a_straight_that_clears_loose_cards() {
        let straight = vec![
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Seven, Suit::Spades),
            card(Rank::Eight, Suit::Diamonds),
        ];
        let mut hand = straight.clone();
        hand.push(card(Rank::King, Suit::Clubs));
        let v = view(hand, Vec::new(), [6, 9, 9, 9]);
        let mut legal: Vec<Action> = straight.iter().map(|c| Action::Play(vec![*c])).collect();
        legal.push(Action::Play(vec![card(Rank::King, Suit::Clubs)]));
        legal.push(Action::Play(straight.clone()));
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(straight)));
    }

    #[test]
    fn keeps_a_pair_together_rather_than_breaking_it_to_follow() {
        let hand = vec![
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Ten, Suit::Spades),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let v = view(hand, vec![card(Rank::Nine, Suit::Diamonds)], [7, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Ten, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Ten, Suit::Spades)]),
            Action::Play(vec![card(Rank::Jack, Suit::Hearts)]),
            Action::Play(vec![card(Rank::Queen, Suit::Diamonds)]),
            Action::Pass,
        ];
        // The jack is a loose card; a ten would split the pair.
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Jack, Suit::Hearts)]))
        );
    }

    #[test]
    fn holds_twos_back_early_and_passes() {
        let hand = vec![
            card(Rank::Two, Suit::Spades),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
        ];
        let v = view(hand, vec![card(Rank::Ace, Suit::Spades)], [7, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Two, Suit::Spades)]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_a_two_to_follow_once_the_hand_is_short() {
        // The complement of `holds_twos_back_early_and_passes`: at six
        // cards (the `SPEND_TWOS_AT` boundary) the same 2♠ follow
        // against A♠ is worth making instead of passing, so control
        // is spent to shed rather than preserved.
        let hand = vec![
            card(Rank::Two, Suit::Spades),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Clubs),
        ];
        let v = view(hand, vec![card(Rank::Ace, Suit::Spades)], [6, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Two, Suit::Spades)]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Two, Suit::Spades)]))
        );
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_one_combination() {
        // Seven cards is early, so 2s are normally held back, but a
        // pair of 2s containing 2♠ cannot be beaten: the lead comes
        // back and the straight left behind goes out.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [7, 9, 9, 9]);
        let legal = vec![Action::Play(pair.clone()), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_one_combination() {
        // The complement: a pair of 2s without 2♠ can still lose to a
        // pair containing it, so the lead is not guaranteed and the
        // early hold on 2s stands.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [7, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn holds_an_unbeatable_pair_early_when_it_leaves_loose_cards() {
        // The other complement: the pair cannot be beaten, but what
        // remains is nine loose cards, not one combination to go out
        // with (and more than the eight an unbeatable follow may
        // leave), so the 2s are still held back early.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
            card(Rank::Four, Suit::Spades),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [11, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_two_combinations() {
        // Nine cards is early, so 2s are normally held back, but a
        // pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // flush and pair of queens left behind are a three-turn
        // plan. Following with the queens instead would leave the
        // same two-combination shape (flush and pair of 2s) but
        // could lose the lead to a higher pair, so the unbeatable
        // pair goes first despite spending the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [9, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_two_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the flush and
        // pair of queens left behind are two combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [9, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_three_combinations() {
        // Ten cards is early, so 2s are normally held back, but a
        // pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // flush, pair of queens and king left behind are a
        // four-turn plan. Following with the queens instead would
        // leave the same three-combination shape (flush, king and
        // pair of 2s) but could lose the lead to a higher pair, so
        // the unbeatable pair goes first despite spending the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::King, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [10, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_three_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the flush, pair
        // of queens and king left behind are three combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [10, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_four_combinations() {
        // Eleven cards is early, so 2s are normally held back, but
        // a pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // flush, pair of queens, king and ace left behind are a
        // five-turn plan. Following with the queens instead would
        // leave the same four-combination shape (flush, king, ace
        // and pair of 2s) but could lose the lead to a higher
        // pair, so the unbeatable pair goes first despite spending
        // the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [11, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_four_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the flush, pair
        // of queens, king and ace left behind are four
        // combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [11, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_five_combinations() {
        // Twelve cards is early, so 2s are normally held back, but
        // a pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // flush, pair of queens, king, ace and four left behind are
        // a six-turn plan. Following with the queens instead would
        // leave the same five-combination shape (flush, king, ace,
        // four and pair of 2s) but could lose the lead to a higher
        // pair, so the unbeatable pair goes first despite spending
        // the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [12, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_five_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the flush, pair
        // of queens, king, ace and four left behind are five
        // combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [12, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_six_combinations() {
        // Thirteen cards is early, so 2s are normally held back, but
        // a pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // flush, pair of queens, king, ace, four and eight left
        // behind are a seven-turn plan. Following with the queens
        // instead would leave the same six-combination shape (flush,
        // king, ace, four, eight and pair of 2s) but could lose the
        // lead to a higher pair, so the unbeatable pair goes first
        // despite spending the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_six_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the flush, pair
        // of queens, king, ace, four and eight left behind are six
        // combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [13, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_seven_combinations() {
        // Thirteen cards is early, so 2s are normally held back, but
        // a pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // pairs of queens, 4s, 7s and 10s and the king, ace and
        // eight left behind are an eight-turn plan. Following with
        // the queens instead would leave the same seven-combination
        // shape (pairs of 2s, 4s, 7s and 10s and the king, ace and
        // eight) but could lose the lead to a higher pair, so the
        // unbeatable pair goes first despite spending the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_seven_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the pairs of
        // queens, 4s, 7s and 10s and the king, ace and eight left
        // behind are seven combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [13, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_eight_combinations() {
        // Thirteen cards is early, so 2s are normally held back, but
        // a pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // pairs of queens, 4s and 7s and the 10, king, ace, eight
        // and three left behind are a nine-turn plan. Following with
        // the queens instead would leave the same eight-combination
        // shape (pairs of 2s, 4s and 7s and the same five singles)
        // but could lose the lead to a higher pair, so the
        // unbeatable pair goes first despite spending the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_eight_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the pairs of
        // queens, 4s and 7s and the 10, king, ace, eight and three
        // left behind are eight combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [13, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_nine_combinations() {
        // Thirteen cards is early, so 2s are normally held back, but
        // a pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // pairs of queens and 4s and the 7, 10, king, ace, eight,
        // three and five left behind are a ten-turn plan. Following
        // with the queens instead would leave the same
        // nine-combination shape (pairs of 2s and 4s and the same
        // seven singles) but could lose the lead to a higher pair,
        // so the unbeatable pair goes first despite spending the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_nine_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the pairs of
        // queens and 4s and the 7, 10, king, ace, eight, three and
        // five left behind are nine combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [13, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_pair_early_when_it_leaves_ten_combinations() {
        // Thirteen cards is early, so 2s are normally held back, but
        // a pair of 2s containing 2♠ cannot be beaten: following a
        // pair of jacks with it guarantees the lead back, and the
        // pair of queens and the 4, 7, 9, 10, king, ace, eight,
        // three and five left behind are an eleven-turn plan.
        // Following with the queens instead would leave the same
        // ten-combination shape (a pair of 2s and the same nine
        // singles) but could lose the lead to a higher pair, so the
        // unbeatable pair goes first despite spending the 2s.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let queens = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend(queens.iter().copied());
        hand.extend([
            card(Rank::Four, Suit::Clubs),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Diamonds),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
        ]);
        let jacks = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, jacks, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(queens),
            Action::Play(pair.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn holds_a_beatable_pair_of_twos_early_even_leaving_ten_combinations() {
        // The complement: a pair of 2s without 2♠ can still lose to
        // a pair containing it, so the lead is not guaranteed and
        // the early hold on 2s stands even though the pair of
        // queens and the 4, 7, 9, 10, king, ace, eight, three and
        // five left behind are ten combinations.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Diamonds),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
        ]);
        let aces = vec![
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Spades),
        ];
        let v = view(hand, aces, [13, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn spends_an_unbeatable_single_early_when_it_leaves_eleven_combinations() {
        // Thirteen cards is early, so 2s are normally held back, but
        // the single 2♠ cannot be beaten: following an ace with it
        // guarantees the lead back, and the pair of queens and the
        // 2, 3, 4, 5, 7, 8, 9, 10, king and ace left behind are a
        // twelve-turn plan. Following with the 2♦ instead would
        // leave the same eleven-combination shape but could lose
        // the lead to the 2♠, so the unbeatable single goes first
        // despite spending the 2. Eleven is the last grouped tier:
        // twelve combinations would be twelve loose singles.
        let two = vec![card(Rank::Two, Suit::Spades)];
        let mut hand = two.clone();
        hand.extend([
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::Ace, Suit::Hearts),
        ]);
        let ace = vec![card(Rank::Ace, Suit::Spades)];
        let v = view(hand, ace, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Two, Suit::Diamonds)]),
            Action::Play(two.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(two)));
    }

    #[test]
    fn holds_a_beatable_single_two_early_even_leaving_eleven_combinations() {
        // The complement: a single 2 without 2♠ can still lose to
        // it, so the lead is not guaranteed and the early hold on
        // 2s stands even though the pair of queens and the 2, 3, 4,
        // 5, 7, 8, 9, 10, king and ace left behind are eleven
        // combinations.
        let two = vec![card(Rank::Two, Suit::Hearts)];
        let mut hand = two.clone();
        hand.extend([
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Clubs),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::Ace, Suit::Hearts),
        ]);
        let ace = vec![card(Rank::Ace, Suit::Spades)];
        let v = view(hand, ace, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Two, Suit::Diamonds)]),
            Action::Play(two),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn leads_an_unbeatable_pair_when_it_leaves_one_combination() {
        // The lead-side mirror of
        // `spends_an_unbeatable_pair_early_when_it_leaves_one_combination`:
        // leading the straight would leave the cheaper hand (the pair
        // of 2s), but an opponent could beat the straight and another
        // could go out before the turn returns. The pair containing
        // 2♠ cannot be beaten, so it leads and the straight left
        // behind goes out on the returning lead.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let straight = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let mut hand = pair.clone();
        hand.extend(straight.iter().copied());
        let v = view(hand, Vec::new(), [7, 9, 9, 9]);
        let legal = vec![Action::Play(straight), Action::Play(pair.clone())];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn does_not_lead_a_beatable_pair_of_twos_leaving_one_combination() {
        // The complement: a pair of 2s without 2♠ can still lose to a
        // pair containing it, so the lead is not guaranteed and the
        // cheaper remaining hand wins — the straight leads, keeping
        // the pair behind it.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let straight = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let mut hand = pair.clone();
        hand.extend(straight.iter().copied());
        let v = view(hand, Vec::new(), [7, 9, 9, 9]);
        let legal = vec![Action::Play(pair), Action::Play(straight.clone())];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(straight)));
    }

    #[test]
    fn does_not_lead_an_unbeatable_pair_leaving_loose_cards() {
        // The other complement: the pair cannot be beaten, but what
        // remains is five loose cards, not one combination to go out
        // with, so the low single leads as usual.
        let pair = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Spades),
        ];
        let mut hand = pair.clone();
        hand.extend([
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        let v = view(hand.clone(), Vec::new(), [7, 9, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        legal.push(Action::Play(pair));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Three, Suit::Diamonds)]))
        );
    }

    #[test]
    fn plays_the_strongest_beat_against_a_seat_about_to_go_out() {
        let hand = vec![
            card(Rank::Two, Suit::Spades),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Clubs),
        ];
        let v = view(hand, vec![card(Rank::Eight, Suit::Spades)], [7, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Nine, Suit::Diamonds)]),
            Action::Play(vec![card(Rank::Ten, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Jack, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Two, Suit::Spades)]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Two, Suit::Spades)]))
        );
    }

    #[test]
    fn follows_cheaply_when_the_closest_seat_has_three_cards() {
        // The complement of
        // `plays_the_strongest_beat_against_a_seat_about_to_go_out`:
        // three cards is above the `THREAT_AT` boundary, so the same
        // hand follows 8♠ with its cheapest cost-improving beat
        // (9♦) and keeps 2♠ as control instead of spending it.
        let hand = vec![
            card(Rank::Two, Suit::Spades),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Clubs),
        ];
        let v = view(hand, vec![card(Rank::Eight, Suit::Spades)], [7, 3, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Nine, Suit::Diamonds)]),
            Action::Play(vec![card(Rank::Ten, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Jack, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Two, Suit::Spades)]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Nine, Suit::Diamonds)]))
        );
    }

    #[test]
    fn plays_the_strongest_beat_when_the_closest_seat_has_two_cards() {
        // The exact `THREAT_AT` boundary, between the pinned one-card
        // threat and three-card cheap follow: two cards still counts
        // as about to go out, so the same hand spends 2♠ on 8♠
        // instead of following cheaply with 9♦.
        let hand = vec![
            card(Rank::Two, Suit::Spades),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Clubs),
        ];
        let v = view(hand, vec![card(Rank::Eight, Suit::Spades)], [7, 2, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Nine, Suit::Diamonds)]),
            Action::Play(vec![card(Rank::Ten, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Jack, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Two, Suit::Spades)]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Two, Suit::Spades)]))
        );
    }

    #[test]
    fn plays_the_strongest_triple_against_a_three_card_seat() {
        // A three-card seat is above `THREAT_AT`, but it can follow a
        // triple with its whole hand to go out, so the cheap triple
        // of 9s is passed over for the strongest beat, the kings.
        let hand = vec![
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Eight, Suit::Hearts),
        ];
        let v = view(hand, current, [8, 3, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Nine, Suit::Clubs),
                card(Rank::Nine, Suit::Diamonds),
                card(Rank::Nine, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::King, Suit::Clubs),
                card(Rank::King, Suit::Diamonds),
                card(Rank::King, Suit::Hearts),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::King, Suit::Clubs),
                card(Rank::King, Suit::Diamonds),
                card(Rank::King, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn plays_the_strongest_five_card_hand_against_a_five_card_seat() {
        // A five-card seat can follow a five-card hand with its whole
        // hand to go out, so the cheap straight is passed over for
        // the strongest beat, the full house.
        let straight = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Seven, Suit::Spades),
            card(Rank::Eight, Suit::Clubs),
        ];
        let full_house = vec![
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
        ];
        let mut hand = straight.clone();
        hand.extend(full_house.iter().copied());
        hand.push(card(Rank::Nine, Suit::Diamonds));
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let v = view(hand, current, [11, 5, 9, 9]);
        let legal = vec![
            Action::Play(straight),
            Action::Play(full_house.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(full_house)));
    }

    #[test]
    fn follows_a_triple_cheaply_when_no_seat_holds_three_cards() {
        // Complement of the three-card follow threat: with the
        // closest seat at four cards, no seat can follow a triple to
        // go out, so the same hand follows with its cheap triple of
        // 9s and keeps the kings.
        let hand = vec![
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
            card(Rank::King, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Eight, Suit::Hearts),
        ];
        let v = view(hand, current, [8, 4, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Nine, Suit::Clubs),
                card(Rank::Nine, Suit::Diamonds),
                card(Rank::Nine, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::King, Suit::Clubs),
                card(Rank::King, Suit::Diamonds),
                card(Rank::King, Suit::Hearts),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Nine, Suit::Clubs),
                card(Rank::Nine, Suit::Diamonds),
                card(Rank::Nine, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn leads_a_pair_not_a_low_single_into_a_seat_with_one_card() {
        let hand = vec![
            card(Rank::Four, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::King, Suit::Diamonds),
        ];
        let v = view(hand, Vec::new(), [4, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Four, Suit::Hearts)]),
            Action::Play(vec![card(Rank::Nine, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Nine, Suit::Spades)]),
            Action::Play(vec![card(Rank::King, Suit::Diamonds)]),
            Action::Play(vec![
                card(Rank::Nine, Suit::Clubs),
                card(Rank::Nine, Suit::Spades),
            ]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Nine, Suit::Clubs),
                card(Rank::Nine, Suit::Spades)
            ]))
        );
    }

    #[test]
    fn leads_its_highest_single_into_a_seat_with_one_card() {
        // Complement of `leads_a_pair_not_a_low_single_into_a_seat_with_one_card`:
        // with only singles to lead, the highest single is exempt from
        // the risky-single penalty, so it is led instead of a low
        // single the threatened seat could easily follow to go out.
        let hand = vec![
            card(Rank::Four, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::King, Suit::Diamonds),
        ];
        let v = view(hand.clone(), Vec::new(), [3, 1, 9, 9]);
        let legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::King, Suit::Diamonds)]))
        );
    }

    #[test]
    fn leads_a_low_single_when_the_closest_seat_has_three_cards() {
        // The lead-side complement of
        // `leads_a_pair_not_a_low_single_into_a_seat_with_one_card`:
        // three cards is above the `THREAT_AT` boundary, so the
        // risky-single penalty does not apply and the same hand
        // leads its low single (4♥), keeping the pair together,
        // instead of spending the pair to avoid a low lead.
        let hand = vec![
            card(Rank::Four, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::King, Suit::Diamonds),
        ];
        let v = view(hand, Vec::new(), [4, 3, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Four, Suit::Hearts)]),
            Action::Play(vec![card(Rank::Nine, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Nine, Suit::Spades)]),
            Action::Play(vec![card(Rank::King, Suit::Diamonds)]),
            Action::Play(vec![
                card(Rank::Nine, Suit::Clubs),
                card(Rank::Nine, Suit::Spades),
            ]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Four, Suit::Hearts)]))
        );
    }

    #[test]
    fn does_not_lead_a_pair_into_a_seat_with_two_cards() {
        // A two-card seat can go out only by beating a pair, so the
        // pair lead that is cheapest on hand cost is passed over for
        // a single the seat cannot finish on.
        let hand = vec![
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Diamonds),
        ];
        let v = view(hand.clone(), Vec::new(), [4, 2, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        legal.push(Action::Play(vec![hand[0], hand[1]]));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );

        // With only pairs to lead, the highest pair is the hardest
        // for the two-card seat to beat to go out.
        let hand = vec![
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let v = view(hand.clone(), Vec::new(), [4, 2, 9, 9]);
        let legal = vec![
            Action::Play(vec![hand[0], hand[1]]),
            Action::Play(vec![hand[2], hand[3]]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![hand[2], hand[3]]))
        );
    }

    #[test]
    fn leads_a_triple_when_seats_hold_one_and_two_cards() {
        // Both threats at once: the one-card seat can go out on a
        // single and the two-card seat on a pair, so neither size is
        // safe even though only one seat is closest. The pair of 9s
        // and the triple of queens leave equally costly hands, and
        // the pair would win that tie on strength, but the triple is
        // the only lead neither threatened seat can finish on.
        let hand = vec![
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Diamonds),
        ];
        let v = view(hand.clone(), Vec::new(), [6, 1, 2, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        legal.push(Action::Play(vec![hand[0], hand[1]]));
        legal.push(Action::Play(vec![hand[2], hand[3]]));
        legal.push(Action::Play(vec![hand[2], hand[3], hand[4]]));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![hand[2], hand[3], hand[4]]))
        );

        // With no safer size to lead, the strongest risky lead (the
        // highest pair) is chosen over weaker singles and pairs.
        let hand = vec![
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let v = view(hand.clone(), Vec::new(), [4, 1, 2, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        legal.push(Action::Play(vec![hand[0], hand[1]]));
        legal.push(Action::Play(vec![hand[2], hand[3]]));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![hand[2], hand[3]]))
        );
    }

    #[test]
    fn does_not_lead_a_triple_into_a_seat_with_three_cards() {
        // A three-card seat can go out only by beating a triple, so
        // the triple lead that wins on strength at equal hand cost
        // is passed over for a pair the seat cannot finish on.
        let hand = vec![
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let v = view(hand.clone(), Vec::new(), [5, 3, 9, 9]);
        let legal = vec![
            Action::Play(vec![hand[0], hand[1], hand[2]]),
            Action::Play(vec![hand[3], hand[4]]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![hand[3], hand[4]]))
        );

        // With only triples to lead, the highest triple is the
        // hardest for the three-card seat to beat to go out.
        let hand = vec![
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let v = view(hand.clone(), Vec::new(), [6, 3, 9, 9]);
        let legal = vec![
            Action::Play(vec![hand[0], hand[1], hand[2]]),
            Action::Play(vec![hand[3], hand[4], hand[5]]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![hand[3], hand[4], hand[5]]))
        );
    }

    #[test]
    fn does_not_lead_a_five_card_hand_into_a_seat_with_five_cards() {
        // A five-card seat can go out only by beating a five-card
        // hand, so the straight that leaves the cheapest hand is
        // passed over for a pair the seat cannot finish on.
        let straight = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let pair = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let mut hand = straight.clone();
        hand.extend(pair.iter().copied());
        let v = view(hand, Vec::new(), [7, 5, 9, 9]);
        let legal = vec![Action::Play(straight), Action::Play(pair.clone())];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));

        // With only five-card hands to lead, the highest is the
        // hardest for the five-card seat to beat to go out.
        let low = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
        ];
        let high = vec![
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Jack, Suit::Spades),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let mut hand = low.clone();
        hand.extend(high.iter().copied());
        let v = view(hand, Vec::new(), [10, 5, 9, 9]);
        let legal = vec![Action::Play(low), Action::Play(high.clone())];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(high)));

        // The top straight flush cannot be beaten at all, so it
        // stays safe to lead into a five-card seat.
        let top = vec![
            card(Rank::Ten, Suit::Spades),
            card(Rank::Jack, Suit::Spades),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Spades),
        ];
        let pair = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let mut hand = top.clone();
        hand.extend(pair.iter().copied());
        let v = view(hand, Vec::new(), [7, 5, 9, 9]);
        let legal = vec![Action::Play(top.clone()), Action::Play(pair)];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(top)));
    }

    #[test]
    fn leads_one_of_two_flushes_rather_than_breaking_them_into_pairs() {
        // Two flushes of the same ranks: leading a pair leaves four
        // pairs, cheaper by rank-group cost than the flush a flush
        // lead leaves, but that is five pair turns against two flush
        // turns. The lead leaving exactly one combination goes
        // first, and the lower (diamond) flush leads, keeping the
        // higher flush behind it.
        let diamonds = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ];
        let hearts = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Jack, Suit::Hearts),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        let v = view(hand.clone(), Vec::new(), [10, 9, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds.clone()));
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(diamonds)));
    }

    #[test]
    fn breaks_two_flushes_into_pairs_when_a_seat_holds_five_cards() {
        // The complement: the same two flushes facing a five-card
        // seat. A flush lead could be followed by that seat's whole
        // hand to go out, so `lead_risk` still ranks ahead of the
        // one-combination tier and the lowest pair leads instead.
        let diamonds = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ];
        let hearts = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Jack, Suit::Hearts),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        let v = view(hand.clone(), Vec::new(), [10, 5, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn leads_a_pair_when_no_lead_leaves_one_combination() {
        // The other complement: one flush and five loose cards
        // (four diamonds and a club) that are not a combination. No lead leaves exactly one
        // combination, so the tier is inert and hand cost decides —
        // the lowest pair, as before.
        let hearts = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Jack, Suit::Hearts),
        ];
        let diamonds = [
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::King, Suit::Clubs),
        ];
        let mut hand = hearts.clone();
        hand.extend(diamonds.iter().copied());
        let v = view(hand.clone(), Vec::new(), [10, 9, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            if diamond.rank() == heart.rank() {
                legal.push(Action::Play(vec![*diamond, *heart]));
            }
        }
        legal.push(Action::Play(hearts));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn leads_the_pair_that_leaves_two_flushes_rather_than_breaking_them() {
        // Two flushes plus a pair of 4s is a three-turn plan if the
        // pair leads. Rank-group cost ties that pair with the lower
        // pairs formed from the flushes (five pairs either way), so
        // cost and strength alone lead the pair of 3s and break both
        // flushes into a six-pair hand. The lead leaving exactly two
        // combinations goes first; a flush lead also leaves two
        // combinations, but the pair leaves the cheaper hand.
        let (diamonds, hearts) = two_flushes();
        let pair = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend(pair.iter().copied());
        let v = view(hand.clone(), Vec::new(), [12, 9, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(pair.clone()));
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds));
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn leads_a_flush_leaving_two_combinations_into_a_two_card_seat() {
        // The complement: the same hand facing a two-card seat. The
        // pair of 4s still leaves two flushes, but a pair lead could
        // be followed by that seat's whole hand to go out, so
        // `lead_risk` still ranks ahead of the two-combination tier
        // and the lower flush leads instead.
        let (diamonds, hearts) = two_flushes();
        let pair = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend(pair.iter().copied());
        let v = view(hand.clone(), Vec::new(), [12, 2, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(pair));
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds.clone()));
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(diamonds)));
    }

    #[test]
    fn leads_the_pair_that_leaves_two_flushes_and_a_king_rather_than_breaking_them() {
        // Two flushes plus a pair of 4s and a king is a four-turn
        // plan if the pair leads. Rank-group cost ties that pair
        // with the lower pairs formed from the flushes (six rank
        // groups either way), so cost and strength alone lead the
        // pair of 3s and break both flushes. The lead leaving
        // exactly three combinations goes first; leading the king
        // also leaves three, but the pair is the weaker lead at
        // the same cost, and a flush lead leaves three at a higher
        // cost.
        let (diamonds, hearts) = two_flushes();
        let pair = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend(pair.iter().copied());
        hand.push(card(Rank::King, Suit::Clubs));
        let v = view(hand.clone(), Vec::new(), [13, 9, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(pair.clone()));
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds));
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn leads_the_king_leaving_three_combinations_into_a_two_card_seat() {
        // The complement: the same hand facing a two-card seat.
        // The pair of 4s still leaves two flushes and the king,
        // but a pair lead could be followed by that seat's whole
        // hand to go out, so `lead_risk` still ranks ahead of the
        // three-combination tier and the king leads instead,
        // leaving the flushes and the pair.
        let (diamonds, hearts) = two_flushes();
        let pair = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend(pair.iter().copied());
        hand.push(card(Rank::King, Suit::Clubs));
        let v = view(hand.clone(), Vec::new(), [13, 2, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(pair));
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::King, Suit::Clubs)]))
        );
    }

    #[test]
    fn leads_a_loose_single_when_no_lead_leaves_two_combinations() {
        // Two flushes plus two loose cards: no lead leaves exactly
        // two combinations, but leading a loose single leaves two
        // flushes and the other single, exactly three. That tier
        // ranks ahead of the lowest pair hand cost and strength
        // alone would lead, breaking both flushes, and the queen
        // is the weaker of the two loose singles at the same cost.
        let (diamonds, hearts) = two_flushes();
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::King, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
        ]);
        let v = view(hand.clone(), Vec::new(), [12, 9, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Diamonds)]))
        );
    }

    #[test]
    fn leads_the_queen_that_leaves_two_flushes_a_king_and_an_ace() {
        // Two flushes plus a queen, a king and an ace is a
        // five-turn plan if the queen leads, leaving the flushes
        // and the two singles. Rank-group cost ties that single
        // with the lower pairs formed from the flushes, and
        // strength alone would lead the pair of 3s and break both
        // flushes. The lead leaving exactly four combinations
        // goes first; leading the king also leaves four at the
        // same cost, but the queen is the weaker lead, and a flush
        // lead leaves four at a higher cost.
        let (diamonds, hearts) = two_flushes();
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
        ]);
        let v = view(hand.clone(), Vec::new(), [13, 9, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Clubs)]))
        );
    }

    #[test]
    fn leads_a_flush_leaving_four_combinations_into_a_one_card_seat() {
        // The complement: the same hand facing a one-card seat.
        // The queen still leaves two flushes, the king and the
        // ace, but a single lead could be followed by that seat's
        // whole hand to go out, so `lead_risk` still ranks ahead
        // of the four-combination tier and the lower flush leads
        // instead, leaving the other flush and the three singles.
        let (diamonds, hearts) = two_flushes();
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
        ]);
        let v = view(hand.clone(), Vec::new(), [13, 1, 9, 9]);
        let mut legal: Vec<Action> = hand.iter().map(|c| Action::Play(vec![*c])).collect();
        for (diamond, heart) in diamonds.iter().zip(&hearts) {
            legal.push(Action::Play(vec![*diamond, *heart]));
        }
        legal.push(Action::Play(hearts));
        legal.push(Action::Play(diamonds.clone()));
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(diamonds)));
    }

    #[test]
    fn follows_one_of_two_flushes_rather_than_passing() {
        // The follow-side mirror of
        // `leads_one_of_two_flushes_rather_than_breaking_them_into_pairs`:
        // following with a flush leaves the other flush, which costs
        // the same by rank groups as the five pairs both flushes
        // form together, so the cost filter alone would pass. The
        // follow leaving exactly one combination goes first, and the
        // lower (diamond) flush is spent, keeping the higher flush
        // behind it.
        let diamonds = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ];
        let hearts = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Jack, Suit::Hearts),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [10, 9, 9, 9]);
        let legal = vec![
            Action::Play(hearts),
            Action::Play(diamonds.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(diamonds)));
    }

    #[test]
    fn holds_an_early_two_flush_even_when_it_leaves_one_combination() {
        // The complement: the only follow leaves a flush behind, but
        // it spends a 2 early and can still be beaten, so the lead
        // is not guaranteed to return and the early hold stands.
        let diamonds = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ];
        let hearts = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = diamonds;
        hand.extend(hearts.iter().copied());
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [10, 9, 9, 9]);
        let legal = vec![Action::Play(hearts), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn passes_on_an_equal_cost_follow_leaving_loose_cards() {
        // The other complement: splitting a pair to follow leaves
        // loose cards at the same hand cost, so neither the
        // one-combination tier nor the cost filter takes it.
        let hand = vec![
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Ten, Suit::Spades),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Hearts),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let v = view(hand, vec![card(Rank::Nine, Suit::Diamonds)], [7, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Ten, Suit::Clubs)]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn follows_the_pair_that_leaves_two_flushes_rather_than_breaking_them() {
        // The follow-side mirror of
        // `leads_the_pair_that_leaves_two_flushes_rather_than_breaking_them`:
        // two flushes plus a pair of queens, following a pair of 4s.
        // Every pair follow leaves five rank groups, so hand cost
        // ties and strength alone follows the pair of 5s, breaking
        // both flushes into five pairs. The follow leaving exactly
        // two combinations goes first, even though the queens are
        // the strongest pair spent.
        let (diamonds, hearts) = two_flushes();
        let pair = vec![
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend(pair.iter().copied());
        let current = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Spades),
        ];
        let v = view(hand, current, [12, 9, 9, 9]);
        let mut legal: Vec<Action> = diamonds
            .iter()
            .zip(&hearts)
            .filter(|(diamond, _)| diamond.rank() != Rank::Three)
            .map(|(diamond, heart)| Action::Play(vec![*diamond, *heart]))
            .collect();
        legal.push(Action::Play(pair.clone()));
        legal.push(Action::Pass);
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn follows_a_flush_leaving_two_combinations_rather_than_passing() {
        // Two flushes plus a pair of 4s, following a club flush.
        // Following either flush leaves a flush and the pair, which
        // costs the same by rank groups as the six pairs the whole
        // hand forms, so the cost filter alone would pass. The
        // follow leaving exactly two combinations goes first, and
        // the lower (diamond) flush is spent.
        let (diamonds, hearts) = two_flushes();
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Four, Suit::Hearts),
            card(Rank::Four, Suit::Spades),
        ]);
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [12, 9, 9, 9]);
        let legal = vec![
            Action::Play(hearts),
            Action::Play(diamonds.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(diamonds)));
    }

    #[test]
    fn holds_an_early_two_flush_even_when_it_leaves_two_combinations() {
        // The complement: the only follow leaves a flush and a pair
        // behind, but it spends a 2 early and can still be beaten,
        // so the lead is not guaranteed to return and the early
        // hold stands over the two-combination tier.
        let (diamonds, _) = two_flushes();
        let hearts = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = diamonds;
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Four, Suit::Hearts),
            card(Rank::Four, Suit::Spades),
        ]);
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [12, 9, 9, 9]);
        let legal = vec![Action::Play(hearts), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_pair_against_a_two_card_seat_leaving_two_combinations() {
        // The other complement: two flushes plus a pair of 4s,
        // following a pair of 3s, would follow the 4s to leave the
        // flushes — but a seat holds two cards, so the threatened
        // strongest beat still ranks ahead of the two-combination
        // tier and the pair of jacks is spent instead.
        let (diamonds, hearts) = two_flushes();
        let pair = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend(pair.iter().copied());
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Spades),
        ];
        let v = view(hand, current, [12, 2, 9, 9]);
        let mut legal: Vec<Action> = diamonds
            .iter()
            .zip(&hearts)
            .filter(|(diamond, _)| diamond.rank() != Rank::Three)
            .map(|(diamond, heart)| Action::Play(vec![*diamond, *heart]))
            .collect();
        legal.push(Action::Play(pair));
        legal.push(Action::Pass);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Jack, Suit::Diamonds),
                card(Rank::Jack, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn follows_the_pair_that_leaves_two_flushes_and_a_king_rather_than_breaking_them() {
        // The follow-side mirror of
        // `leads_the_pair_that_leaves_two_flushes_and_a_king_rather_than_breaking_them`:
        // two flushes plus a pair of queens and a king, following a
        // pair of 4s. Every pair follow leaves six rank groups, so
        // hand cost ties and strength alone follows the pair of 5s,
        // breaking both flushes. The follow leaving exactly three
        // combinations goes first, even though the queens are the
        // strongest pair spent.
        let (diamonds, hearts) = two_flushes();
        let pair = vec![
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend(pair.iter().copied());
        hand.push(card(Rank::King, Suit::Clubs));
        let current = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let mut legal: Vec<Action> = diamonds
            .iter()
            .zip(&hearts)
            .filter(|(diamond, _)| diamond.rank() != Rank::Three)
            .map(|(diamond, heart)| Action::Play(vec![*diamond, *heart]))
            .collect();
        legal.push(Action::Play(pair.clone()));
        legal.push(Action::Pass);
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(pair)));
    }

    #[test]
    fn follows_a_flush_leaving_three_combinations_rather_than_passing() {
        // Two flushes plus a pair of 4s and a king, following a
        // club flush. Following either flush leaves a flush, the
        // pair and the king, which costs the same by rank groups
        // as the whole hand, so the cost filter alone would pass.
        // The follow leaving exactly three combinations goes
        // first, and the lower (diamond) flush is spent.
        let (diamonds, hearts) = two_flushes();
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Four, Suit::Hearts),
            card(Rank::Four, Suit::Spades),
            card(Rank::King, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(hearts),
            Action::Play(diamonds.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(diamonds)));
    }

    #[test]
    fn holds_an_early_two_flush_even_when_it_leaves_three_combinations() {
        // The complement: the only follow leaves a flush, a pair
        // and a king behind, but it spends a 2 early and can still
        // be beaten, so the lead is not guaranteed to return and
        // the early hold stands over the three-combination tier.
        let (diamonds, _) = two_flushes();
        let hearts = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = diamonds;
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Four, Suit::Hearts),
            card(Rank::Four, Suit::Spades),
            card(Rank::King, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![Action::Play(hearts), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_pair_against_a_two_card_seat_leaving_three_combinations() {
        // The other complement: two flushes plus a pair of 4s and
        // a king, following a pair of 3s, would follow the 4s to
        // leave the flushes and the king — but a seat holds two
        // cards, so the threatened strongest beat still ranks
        // ahead of the three-combination tier and the pair of
        // jacks is spent instead.
        let (diamonds, hearts) = two_flushes();
        let pair = vec![
            card(Rank::Four, Suit::Clubs),
            card(Rank::Four, Suit::Diamonds),
        ];
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend(pair.iter().copied());
        hand.push(card(Rank::King, Suit::Clubs));
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Spades),
        ];
        let v = view(hand, current, [13, 2, 9, 9]);
        let mut legal: Vec<Action> = diamonds
            .iter()
            .zip(&hearts)
            .filter(|(diamond, _)| diamond.rank() != Rank::Three)
            .map(|(diamond, heart)| Action::Play(vec![*diamond, *heart]))
            .collect();
        legal.push(Action::Play(pair));
        legal.push(Action::Pass);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Jack, Suit::Diamonds),
                card(Rank::Jack, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn follows_a_flush_leaving_four_combinations_rather_than_passing() {
        // Two flushes plus a queen, a king and an ace, following a
        // club flush. Following either flush leaves a flush and
        // the three singles — four combinations, not three, since
        // no five-card hand or pair groups the singles — which
        // costs the same by rank groups as the whole hand, so the
        // cost filter alone would pass. The follow leaving exactly
        // four combinations goes first, and the lower (diamond)
        // flush is spent.
        let (diamonds, hearts) = two_flushes();
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(hearts),
            Action::Play(diamonds.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(diamonds)));
    }

    #[test]
    fn holds_an_early_two_flush_even_when_it_leaves_four_combinations() {
        // The complement: the only follow leaves a flush and three
        // singles behind, but it spends a 2 early and can still be
        // beaten, so the lead is not guaranteed to return and the
        // early hold stands over the four-combination tier.
        let (diamonds, _) = two_flushes();
        let hearts = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Two, Suit::Hearts),
        ];
        let mut hand = diamonds;
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![Action::Play(hearts), Action::Pass];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_flush_against_a_five_card_seat_leaving_four_combinations() {
        // The other complement: two flushes plus a queen, a king
        // and an ace, following a club flush, would follow the
        // lower flush to leave a flush and the three singles — but
        // a seat holds five cards and could follow a five-card
        // play to go out, so the threatened strongest beat still
        // ranks ahead of the four-combination tier and the higher
        // (heart) flush is spent instead.
        let (diamonds, hearts) = two_flushes();
        let mut hand = diamonds.clone();
        hand.extend(hearts.iter().copied());
        hand.extend([
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Ten, Suit::Clubs),
        ];
        let v = view(hand, current, [13, 5, 9, 9]);
        let legal = vec![
            Action::Play(diamonds),
            Action::Play(hearts.clone()),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Play(hearts)));
    }

    #[test]
    fn follows_a_pair_leaving_five_combinations_rather_than_passing() {
        // A diamond flush, pairs of 6s and 8s, three queens and a
        // king, following a pair of jacks. Following a pair of
        // queens leaves the flush, both pairs, a queen and the
        // king — five combinations, not four, since no triple or
        // second five-card hand groups them further — which costs
        // the same by rank groups as the whole hand (the queen
        // group remains), so the cost filter alone would pass.
        // The follow leaving exactly five combinations goes
        // first, and the lowest pair of queens is spent.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]))
        );
    }

    #[test]
    fn holds_an_early_pair_of_twos_even_when_it_leaves_five_combinations() {
        // The complement: the only follow leaves a flush, two
        // pairs, a 2 and a king behind, but it spends 2s early and
        // can still be beaten (no 2 of spades), so the lead is not
        // guaranteed to return and the early hold stands over the
        // five-combination tier.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_pair_against_a_two_card_seat_leaving_five_combinations() {
        // The other complement: a diamond flush, pairs of 6s and
        // 8s, three queens and a king, following a pair of jacks,
        // would follow the lowest pair of queens to leave five
        // combinations — but a seat holds two cards and could
        // follow a pair to go out, so the threatened strongest
        // beat still ranks ahead of the five-combination tier and
        // the highest pair of queens is spent instead.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 2, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn follows_a_pair_leaving_six_combinations_rather_than_passing() {
        // A diamond flush, a pair of 6s, a 4, an 8, three queens
        // and a king, following a pair of jacks. Following a pair
        // of queens leaves the flush, the pair, the 4, the 8, a
        // queen and the king — six combinations, not five, since
        // no triple or second five-card hand groups them further
        // without breaking the flush into more singles — which
        // costs the same by rank groups as the whole hand (the
        // queen group remains), so the cost filter alone would
        // pass. The follow leaving exactly six combinations goes
        // first, and the lowest pair of queens is spent.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]))
        );
    }

    #[test]
    fn holds_an_early_pair_of_twos_even_when_it_leaves_six_combinations() {
        // The complement: the only follow leaves a flush, a pair,
        // a 4, an 8, a 2 and a king behind, but it spends 2s early
        // and can still be beaten (no 2 of spades), so the lead is
        // not guaranteed to return and the early hold stands over
        // the six-combination tier.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_pair_against_a_two_card_seat_leaving_six_combinations() {
        // The other complement: a diamond flush, a pair of 6s, a
        // 4, an 8, three queens and a king, following a pair of
        // jacks, would follow the lowest pair of queens to leave
        // six combinations — but a seat holds two cards and could
        // follow a pair to go out, so the threatened strongest
        // beat still ranks ahead of the six-combination tier and
        // the highest pair of queens is spent instead.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 2, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn follows_a_pair_leaving_seven_combinations_rather_than_passing() {
        // A diamond flush, a 4, an 8, a 10, three queens, a king
        // and an ace, following a pair of jacks. Following a pair
        // of queens leaves the flush and six singles (the 4, 8,
        // 10, queen, king and ace) — seven combinations, not six,
        // since every remaining rank is distinct, so no pair or
        // triple groups them further, and no second five-card
        // hand sits beside the flush — which costs the same by
        // rank groups as the whole hand (the queen group remains),
        // so the cost filter alone would pass. The follow leaving
        // exactly seven combinations goes first, and the lowest
        // pair of queens is spent.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Four, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Spades),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]))
        );
    }

    #[test]
    fn holds_an_early_pair_of_twos_even_when_it_leaves_seven_combinations() {
        // The complement: the only follow leaves a flush and six
        // singles behind, but it spends 2s early and can still be
        // beaten (no 2 of spades), so the lead is not guaranteed
        // to return and the early hold stands over the
        // seven-combination tier.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Four, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Spades),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_pair_against_a_two_card_seat_leaving_seven_combinations() {
        // The other complement: a diamond flush, a 4, an 8, a 10,
        // three queens, a king and an ace, following a pair of
        // jacks, would follow the lowest pair of queens to leave
        // seven combinations — but a seat holds two cards and
        // could follow a pair to go out, so the threatened
        // strongest beat still ranks ahead of the
        // seven-combination tier and the highest pair of queens
        // is spent instead.
        let (diamonds, _) = two_flushes();
        let mut hand = diamonds;
        hand.extend([
            card(Rank::Four, Suit::Clubs),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::Ace, Suit::Spades),
        ]);
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 2, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn follows_a_pair_leaving_eight_combinations_rather_than_passing() {
        // Pairs of 4s, 7s and 10s, a 3, a 5, three queens, a king
        // and an ace, following a pair of jacks. Following a pair
        // of queens leaves the three pairs and five singles (the
        // 3, 5, queen, king and ace) — eight combinations, not
        // seven, since no triple or five-card hand groups the
        // singles further — which costs the same by rank groups
        // as the whole hand (the queen group remains), so the
        // cost filter alone would pass. The follow leaving
        // exactly eight combinations goes first, and the lowest
        // pair of queens is spent.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Spades),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Ten, Suit::Diamonds),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]))
        );
    }

    #[test]
    fn holds_an_early_pair_of_twos_even_when_it_leaves_eight_combinations() {
        // The complement: the only follow leaves three pairs and
        // five singles behind, but it spends 2s early and can
        // still be beaten (no 2 of spades), so the lead is not
        // guaranteed to return and the early hold stands over the
        // eight-combination tier.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Spades),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Ten, Suit::Diamonds),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_pair_against_a_two_card_seat_leaving_eight_combinations() {
        // The other complement: pairs of 4s, 7s and 10s, a 3, a
        // 5, three queens, a king and an ace, following a pair of
        // jacks, would follow the lowest pair of queens to leave
        // eight combinations — but a seat holds two cards and
        // could follow a pair to go out, so the threatened
        // strongest beat still ranks ahead of the
        // eight-combination tier and the highest pair of queens
        // is spent instead.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Seven, Suit::Spades),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Ten, Suit::Diamonds),
            card(Rank::Ten, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 2, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn follows_a_pair_leaving_nine_combinations_rather_than_passing() {
        // Pairs of 4s and 9s, a 3, a 6, an 8, a jack, three
        // queens, a king and an ace, following a pair of jacks.
        // Following a pair of queens leaves the two pairs and
        // seven singles (the 3, 6, 8, jack, queen, king and ace)
        // — nine combinations, not eight, since no triple,
        // straight or flush groups the singles further — which
        // costs the same by rank groups as the whole hand (the
        // queen group remains), so the cost filter alone would
        // pass. The follow leaving exactly nine combinations
        // goes first, and the lowest pair of queens is spent.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]))
        );
    }

    #[test]
    fn holds_an_early_pair_of_twos_even_when_it_leaves_nine_combinations() {
        // The complement: the only follow leaves two pairs and
        // seven singles behind, but it spends 2s early and can
        // still be beaten (no 2 of spades), so the lead is not
        // guaranteed to return and the early hold stands over the
        // nine-combination tier.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_pair_against_a_two_card_seat_leaving_nine_combinations() {
        // The other complement: pairs of 4s and 9s, a 3, a 6, an
        // 8, a jack, three queens, a king and an ace, following
        // a pair of jacks, would follow the lowest pair of
        // queens to leave nine combinations — but a seat holds
        // two cards and could follow a pair to go out, so the
        // threatened strongest beat still ranks ahead of the
        // nine-combination tier and the highest pair of queens
        // is spent instead.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Spades),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 2, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn follows_a_pair_leaving_ten_combinations_rather_than_passing() {
        // A pair of 4s, a 3, a 5, a 6, an 8, a 9, a jack, three
        // queens, a king and an ace, following a pair of jacks.
        // Following a pair of queens leaves the pair and nine
        // singles (the 3, 5, 6, 8, 9, jack, queen, king and ace)
        // — ten combinations, not nine, since no triple, straight
        // or flush groups the singles further — which costs the
        // same by rank groups as the whole hand (the queen group
        // remains), so the cost filter alone would pass. The
        // follow leaving exactly ten combinations goes first, and
        // the lowest pair of queens is spent.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]))
        );
    }

    #[test]
    fn holds_an_early_pair_of_twos_even_when_it_leaves_ten_combinations() {
        // The complement: the only follow leaves a pair and nine
        // singles behind, but it spends 2s early and can still be
        // beaten (no 2 of spades), so the lead is not guaranteed
        // to return and the early hold stands over the
        // ten-combination tier.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Two, Suit::Diamonds),
                card(Rank::Two, Suit::Clubs),
            ]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_pair_against_a_two_card_seat_leaving_ten_combinations() {
        // The other complement: a pair of 4s, a 3, a 5, a 6, an
        // 8, a 9, a jack, three queens, a king and an ace,
        // following a pair of jacks, would follow the lowest pair
        // of queens to leave ten combinations — but a seat holds
        // two cards and could follow a pair to go out, so the
        // threatened strongest beat still ranks ahead of the
        // ten-combination tier and the highest pair of queens is
        // spent instead.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
        ];
        let current = vec![
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Spades),
        ];
        let v = view(hand, current, [13, 2, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Clubs),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Diamonds),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Queen, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn follows_an_ace_leaving_eleven_combinations_rather_than_passing() {
        // Pairs of 4s and aces, a 3, a 5, a 6, an 8, a 9, a 10,
        // a queen, a king and a 2, following a king. Following
        // an ace leaves the pair and ten singles (the 3, 5, 6, 8,
        // 9, 10, queen, king, ace and 2) — eleven combinations,
        // not ten, since no triple, straight or flush groups the
        // singles further — which costs the same by rank groups
        // as the whole hand (the ace group remains), so the cost
        // filter alone would pass. The follow leaving exactly
        // eleven combinations goes first, and the lowest ace is
        // spent; the 2 is held back early.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Diamonds),
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ];
        let current = vec![card(Rank::King, Suit::Spades)];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Ace, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Ace, Suit::Diamonds)]),
            Action::Play(vec![card(Rank::Two, Suit::Hearts)]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Ace, Suit::Diamonds)]))
        );
    }

    #[test]
    fn holds_an_early_two_even_when_it_leaves_eleven_combinations() {
        // The complement: the only follows leave a pair and ten
        // singles behind, but they spend a 2 early and can still
        // be beaten (no 2 of spades), so the lead is not
        // guaranteed to return and the early hold stands over the
        // eleven-combination tier.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Diamonds),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Two, Suit::Hearts),
        ];
        let current = vec![card(Rank::Ace, Suit::Spades)];
        let v = view(hand, current, [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Two, Suit::Diamonds)]),
            Action::Play(vec![card(Rank::Two, Suit::Hearts)]),
            Action::Pass,
        ];
        assert_eq!(choose_action(&v, &legal), Some(Action::Pass));
    }

    #[test]
    fn plays_the_strongest_single_against_a_one_card_seat_leaving_eleven_combinations() {
        // The other complement: pairs of 4s and aces, a 3, a 5, a
        // 6, an 8, a 9, a 10, a queen, a king and a 2, following
        // a king, would follow the lowest ace to leave eleven
        // combinations — but a seat holds one card and could
        // follow a single to go out, so the threatened strongest
        // beat still ranks ahead of the eleven-combination tier
        // and the 2 is spent instead.
        let hand = vec![
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Queen, Suit::Spades),
            card(Rank::King, Suit::Diamonds),
            card(Rank::Ace, Suit::Diamonds),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ];
        let current = vec![card(Rank::King, Suit::Spades)];
        let v = view(hand, current, [13, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Ace, Suit::Diamonds)]),
            Action::Play(vec![card(Rank::Ace, Suit::Clubs)]),
            Action::Play(vec![card(Rank::Two, Suit::Hearts)]),
            Action::Pass,
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Two, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_the_queen_that_leaves_a_flush_two_singles_a_pair_and_a_king() {
        // A flush, matching 3 and 5 singles, a pair of 6s, a queen
        // and a king. Leading the queen leaves the flush, both
        // singles, the pair and the king — five combinations, not
        // four, since no straight, full house or second flush
        // groups them further. Leading a pair of 3s or 5s formed
        // from the flush and a matching single ties on hand cost
        // (seven rank groups either way) and wins on strength, so
        // cost alone breaks the flush; the five-combination tier
        // leads the queen instead, ahead of the king, which also
        // leaves five combinations at the same cost.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
        ];
        let v = view(hand, Vec::new(), [11, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Five, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_a_pair_not_a_queen_leaving_five_combinations_into_a_one_card_seat() {
        // The complement: the same hand would lead the queen to
        // leave five combinations, but a seat holds one card and
        // could follow a single to go out, so lead risk still
        // ranks ahead of the five-combination tier and the lowest
        // pair leads instead — a pair cannot be followed by a
        // one-card seat.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
        ];
        let v = view(hand, Vec::new(), [11, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Five, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]))
        );
    }

    #[test]
    fn leads_the_queen_leaving_four_combinations_ahead_of_five() {
        // The other complement: a flush, matching 3 and 5 singles,
        // three 6s and a queen. Leading the queen leaves the
        // flush, both singles and the triple — four combinations
        // (which also partition into five), while leading a pair
        // of 6s leaves the flush and four singles, exactly five.
        // The four-combination tier still ranks ahead of the
        // five-combination tier, so the queen leads.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
        ];
        let v = view(hand, Vec::new(), [11, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Six, Suit::Clubs),
                card(Rank::Six, Suit::Hearts),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_the_queen_that_leaves_a_flush_two_singles_a_pair_a_king_and_an_ace() {
        // A flush, matching 3 and 5 singles, a pair of 6s, a queen,
        // a king and an ace. Leading the queen leaves the flush,
        // both singles, the pair, the king and the ace — six
        // combinations, not five, since no straight, full house or
        // second flush groups them further. Leading a pair of 3s
        // or 5s formed from the flush and a matching single ties
        // on hand cost (eight rank groups either way, ace credited)
        // and wins on strength, so cost alone breaks the flush;
        // the six-combination tier leads the queen instead, ahead
        // of the king, which also leaves six combinations at the
        // same cost.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [12, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Five, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_a_pair_not_a_queen_leaving_six_combinations_into_a_one_card_seat() {
        // The complement: the same hand would lead the queen to
        // leave six combinations, but a seat holds one card and
        // could follow a single to go out, so lead risk still
        // ranks ahead of the six-combination tier and the lowest
        // pair leads instead — a pair cannot be followed by a
        // one-card seat.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [12, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Five, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]))
        );
    }

    #[test]
    fn leads_the_queen_leaving_five_combinations_ahead_of_six() {
        // The other complement: a flush, matching 3 and 5 singles,
        // three 6s, a queen and a king. Leading the queen leaves
        // the flush, both singles, the triple and the king — five
        // combinations (which also partition into six), while
        // leading a pair of 6s leaves the flush and five singles,
        // exactly six. The five-combination tier still ranks
        // ahead of the six-combination tier, so the queen leads.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
        ];
        let v = view(hand, Vec::new(), [12, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Six, Suit::Clubs),
                card(Rank::Six, Suit::Hearts),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_the_queen_that_leaves_a_flush_two_singles_a_pair_a_seven_a_king_and_an_ace() {
        // A flush, matching 3 and 5 singles, a pair of 6s, a
        // matching 7, a queen, a king and an ace. Leading the
        // queen leaves the flush, both singles, the pair, the
        // matching 7, the king and the ace — seven combinations,
        // not six, since no straight, full house or second flush
        // groups them further. Leading a pair of 3s or 5s formed
        // from the flush and a matching single ties on hand cost
        // (eight rank groups either way, ace credited) and wins
        // on strength, so cost alone breaks the flush; the
        // seven-combination tier leads the queen instead, ahead
        // of the king, which also leaves seven combinations at
        // the same cost.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Five, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_a_pair_not_a_queen_leaving_seven_combinations_into_a_one_card_seat() {
        // The complement: the same hand would lead the queen to
        // leave seven combinations, but a seat holds one card
        // and could follow a single to go out, so lead risk
        // still ranks ahead of the seven-combination tier and
        // the lowest pair leads instead — a pair cannot be
        // followed by a one-card seat.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Five, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]))
        );
    }

    #[test]
    fn leads_the_queen_leaving_six_combinations_ahead_of_seven() {
        // The other complement: a flush, matching 3 and 5
        // singles, three 6s, a matching 7, a queen and a king.
        // Leading the queen leaves the flush, both singles, the
        // triple, the matching 7 and the king — six combinations
        // (which also partition into seven), while leading a
        // pair of 6s leaves the flush and six singles, exactly
        // seven. The six-combination tier still ranks ahead of
        // the seven-combination tier, so the queen leads.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
        ];
        let v = view(hand, Vec::new(), [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Six, Suit::Clubs),
                card(Rank::Six, Suit::Hearts),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_the_queen_that_leaves_a_flush_and_seven_singles() {
        // A flush, matching 3, 5 and 7 singles, a four, an
        // eight, a queen, a king and an ace. Leading the queen
        // leaves the flush and seven singles — eight
        // combinations, not seven, since no straight, full
        // house or second flush groups them further. Leading a
        // pair of 3s or 5s formed from the flush and a matching
        // single ties on hand cost (nine rank groups either
        // way, ace credited) and wins on strength, so cost
        // alone breaks the flush; the eight-combination tier
        // leads the queen instead, ahead of the king, which
        // also leaves eight combinations at the same cost.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Five, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_a_pair_not_a_queen_leaving_eight_combinations_into_a_one_card_seat() {
        // The complement: the same hand would lead the queen to
        // leave eight combinations, but a seat holds one card
        // and could follow a single to go out, so lead risk
        // still ranks ahead of the eight-combination tier and
        // the lowest pair leads instead — a pair cannot be
        // followed by a one-card seat.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![
                card(Rank::Five, Suit::Diamonds),
                card(Rank::Five, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]))
        );
    }

    #[test]
    fn leads_the_queen_leaving_seven_combinations_ahead_of_eight() {
        // The other complement: a flush, matching 3 and 5
        // singles, a pair of 6s, a matching 7, a queen, a king
        // and an ace. Leading the queen leaves the flush, both
        // singles, the pair, the matching 7, the king and the
        // ace — seven combinations — while leading a pair of
        // 3s leaves three pairs and five singles, exactly
        // eight, at the same hand cost and lower strength. The
        // seven-combination tier still ranks ahead of the
        // eight-combination tier, so the queen leads.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_the_queen_that_leaves_a_triple_and_eight_singles() {
        // A triple of 3s, eight singles and a queen. Leading
        // the queen leaves the triple and eight singles — nine
        // combinations, not eight, since no pair, straight or
        // flush groups them further. Leading the triple ties
        // on hand cost (nine rank groups either way, ace
        // credited) and wins on strength, leaving nine loose
        // singles, so cost alone spends the triple; the
        // nine-combination tier leads the queen instead, ahead
        // of the king, which also leaves nine combinations at
        // the same cost.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [12, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_a_triple_not_a_queen_leaving_nine_combinations_into_a_one_card_seat() {
        // The complement: the same hand would lead the queen to
        // leave nine combinations, but a seat holds one card
        // and could follow a single to go out, so lead risk
        // still ranks ahead of the nine-combination tier and
        // the triple leads instead — a triple cannot be
        // followed by a one-card seat.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [12, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
            Action::Play(vec![card(Rank::King, Suit::Spades)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn leads_the_queen_leaving_eight_combinations_ahead_of_nine() {
        // The other complement: a flush, matching 3, 5 and 7
        // singles, a four, an eight, a queen, a king and an
        // ace. Leading the queen leaves the flush and seven
        // singles — eight combinations — while leading a pair
        // of 3s leaves two pairs and seven singles, exactly
        // nine, at the same hand cost and lower strength. The
        // eight-combination tier still ranks ahead of the
        // nine-combination tier, so the queen leads.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Seven, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Spades),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_the_queen_that_leaves_a_triple_and_nine_singles() {
        // A triple of jacks, nine singles and a queen. Leading
        // the queen leaves the triple and nine singles — ten
        // combinations, not nine, since no pair, straight or
        // flush groups them further. Leading the triple ties
        // on hand cost (ten rank groups either way, ace
        // credited) and wins on strength, leaving ten loose
        // singles, so cost alone spends the triple; the
        // ten-combination tier leads the queen instead.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Jack, Suit::Diamonds),
                card(Rank::Jack, Suit::Clubs),
                card(Rank::Jack, Suit::Hearts),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![card(Rank::Queen, Suit::Hearts)]))
        );
    }

    #[test]
    fn leads_a_triple_not_a_queen_leaving_ten_combinations_into_a_one_card_seat() {
        // The complement: the same hand would lead the queen to
        // leave ten combinations, but a seat holds one card
        // and could follow a single to go out, so lead risk
        // still ranks ahead of the ten-combination tier and
        // the triple leads instead — a triple cannot be
        // followed by a one-card seat.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Ten, Suit::Hearts),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Jack, Suit::Clubs),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 1, 9, 9]);
        let legal = vec![
            Action::Play(vec![
                card(Rank::Jack, Suit::Diamonds),
                card(Rank::Jack, Suit::Clubs),
                card(Rank::Jack, Suit::Hearts),
            ]),
            Action::Play(vec![card(Rank::Queen, Suit::Hearts)]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Jack, Suit::Diamonds),
                card(Rank::Jack, Suit::Clubs),
                card(Rank::Jack, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn leads_a_triple_leaving_nine_combinations_ahead_of_ten() {
        // The other complement: a triple of 3s, a pair of 5s
        // and eight singles. Leading the triple leaves the
        // pair and eight singles — nine combinations — while
        // leading one 5 leaves the triple and nine singles,
        // exactly ten. The nine-combination tier still ranks
        // ahead of the ten-combination tier, so the triple
        // leads.
        let hand = vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Hearts),
            card(Rank::Eight, Suit::Clubs),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Spades),
            card(Rank::Ace, Suit::Clubs),
        ];
        let v = view(hand, Vec::new(), [13, 9, 9, 9]);
        let legal = vec![
            Action::Play(vec![card(Rank::Five, Suit::Diamonds)]),
            Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
            ]),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(vec![
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Three, Suit::Hearts),
            ]))
        );
    }

    #[test]
    fn hand_cost_counts_rank_groups_and_credits_high_cards() {
        assert_eq!(hand_cost(&[]), 0);
        assert_eq!(hand_cost(&[card(Rank::Four, Suit::Hearts)]), 2);
        assert_eq!(
            hand_cost(&[
                card(Rank::Four, Suit::Hearts),
                card(Rank::Four, Suit::Clubs)
            ]),
            2
        );
        assert_eq!(hand_cost(&[card(Rank::Two, Suit::Hearts)]), 1);
        assert_eq!(hand_cost(&[card(Rank::Ace, Suit::Hearts)]), 1);
        let quads: Vec<Card> = Suit::ALL.iter().map(|s| card(Rank::Six, *s)).collect();
        assert_eq!(hand_cost(&quads), 4);
    }
}
