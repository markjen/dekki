//! The Hearts computer player: a pure strategy over one seat's view.
//!
//! The first slice of #1563 added the pure strategy: [`choose_action`]
//! picks one element of the legal actions it is handed, so every AI pass
//! and play is legal under the pinned variant by construction, including
//! the first-trick and hearts-breaking restrictions. It adds no state,
//! transition, or rule.
//!
//! The seat-integration slice adds the driver entry point the service
//! will call: [`computer_action`] returns the acting computer seat's
//! action (or `None` when a human is to act), building its view with
//! [`SeatView::from_hand`], which derives the completed-trick history
//! from the durable hand state alone — the flow retains no event log,
//! so a driver restarting mid-hand must not need one. Host controls
//! landed generically in the table seating; service pacing/scheduling
//! and the app UI are later slices.
//!
//! [`SeatView`] is everything a human in that seat could see: their own
//! hand, the cards already played this hand (completed tricks are
//! public — everyone watched them), the current trick, the points each
//! seat has taken, the match scores, and the pass direction. It has no
//! path to another seat's hand or to the deck order, so hidden
//! information cannot leak into a decision. The strategy is pure and
//! has no RNG, so a hand replays identically; recording a seed with the
//! hand (#86) is therefore not needed for this strategy.
//!
//! The heuristic, in brief:
//! - **Passing** scores every legal three-card pass by the danger of
//!   the hand it leaves behind: an unprotected queen of spades, the ace
//!   and king of spades while the queen is out, high hearts, and long
//!   high suits count against a hand; voids in the side suits count
//!   for it. That sheds queen danger, creates voids, and unloads high
//!   hearts without a hand-written rule per case.
//! - **Following** ducks under the current trick winner with the
//!   highest card that still loses, drops the queen only on the ace or
//!   king of spades — and, when that winner is settled (last to act,
//!   every seat behind known void in spades, or the ace itself
//!   winning), not when her points are what carry that winner to the
//!   match target while another seat stands below this one,
//!   mirroring the discard below — and, last or effectively last
//!   to act (every seat behind known void in the led suit and
//!   unable to shed a point, so a winning card collects exactly
//!   the trick as it stands), does not duck under a winner the
//!   trick points already carry to the target — nor duck a heart
//!   whose own point is the one that carries it there — while
//!   another seat stands below this one, when winning the trick
//!   and collecting its points would not end the match lost
//!   either, since ducking lets that winner collect and end the
//!   match and winning is the only alternative — and sheds high
//!   cards on tricks that carry no
//!   points. When every seat still to act is known void in the led
//!   suit, nobody behind can overtake, so a winning card is played as
//!   if last to act: the highest winner sheds on a point trick the
//!   seat is collecting anyway, and the ace or king of spades is safe
//!   to shed because the queen cannot be behind. The same shed
//!   applies on a point trick when every winner held is guaranteed
//!   to hold — every higher card of the suit is seen or held — so
//!   no seat behind can overtake any of them; a winner a seat
//!   behind could still overtake is preferred over a guaranteed
//!   one, in hope of handing the points on. Genuinely last to
//!   act on a point-free trick, the highest winner sheds too: nobody
//!   is behind to shed points onto it, unlike the known-void case —
//!   unless every seat behind is known void in the led suit and
//!   none of those void seats can shed a point (each also known
//!   void in spades while the queen is out, and in hearts or with
//!   every heart seen), when winning collects no points exactly as
//!   if last and the highest winner sheds instead of ducking.
//!   On a point-free trick with a seat still to act known void in
//!   the led suit that could actually shed a point, it likewise
//!   does not win with a guaranteed master when an overtakable
//!   winner is held: the void seat would shed the queen or a heart
//!   onto a trick this seat wins for certain, while a seat behind
//!   that is not known void may overtake the gamble and collect
//!   the shed. A void seat that cannot hold a point forces no
//!   gamble, so the master sheds there.
//! - **Discarding** (void in the led suit) sheds the queen first, then
//!   the ace and king of spades while the queen is still out, then the
//!   highest heart; below those, while points are still outstanding,
//!   it sheds the last card of a suit to create a void ahead of a
//!   higher card from a longer suit, so the next lead of that suit
//!   lets this seat shed points instead of following. When the
//!   trick winner is settled — last to act, every seat behind known
//!   void in the led suit, or the winning card guaranteed to hold
//!   because every higher card of its suit is seen or held — it
//!   does not shed the point card that carries that winner
//!   to the match target while another seat stands below this one
//!   on the scores as they stand — that shed would end the match
//!   without this seat among the winners — and sheds a non-point
//!   card, or the cheapest point when only points are held, instead.
//! - **Leading** plays low from a side suit, flushes the ace and king
//!   of spades with a low spade when holding a protected queen —
//!   until both have been seen, when there is nothing left to flush
//!   and a spade lead only strips the queen's own protection — and
//!   avoids leading spades while holding the ace or king with the
//!   queen still out, and never leads the queen herself while an
//!   alternative exists: the ace and king holders duck under her
//!   rather than overtake and collect her, and once both are seen
//!   she is the master spade, so either way she wins her own
//!   13 points. It does not lead a guaranteed master — every
//!   higher card of its suit seen or held — in a side suit or in
//!   spades into a known void while points are still outstanding:
//!   the void seat would shed the queen or a heart onto a trick this
//!   seat wins for certain — except against a moon threat once the
//!   queen is no longer out, when that shed can only be a heart and
//!   stops the shot, or while she is still out when the led suit
//!   is not spades and every non-threat void seat is also known
//!   void in spades, so no discarder can hold her and followers
//!   must follow suit. Nor does it lead any suit every other
//!   seat is known void in while points are outstanding: nobody can
//!   follow, so even a low card wins the trick for certain and all
//!   three void seats shed points onto it — except against a moon
//!   threat in those same queen-safe cases, when the void seats
//!   can shed only hearts and that shed stops the shot. A known
//!   void that cannot shed a point — known void in spades while
//!   the queen is out, and known void in hearts or with every
//!   heart seen — triggers neither guard, since its shed can
//!   only be a non-point card; a master spade stays guarded
//!   while the queen is out regardless, because a follower
//!   holding her could drop her on the certain winner.
//! - **The moon:** when one opponent has taken every point so far and
//!   the total is large enough to matter, the strategy stops feeding
//!   that seat points — including points shed into a trick that seat,
//!   still to act behind, could overtake, and giving it only the
//!   cheapest point when a shed is forced — and tries to take a point
//!   itself, leading a guaranteed master heart — every higher heart
//!   seen or held — when the queen of spades is no longer out so a
//!   void seat can shed
//!   only a heart onto it, or when every non-threat seat known void
//!   in hearts is also known void in spades and so cannot shed her
//!   either (a heart void held by the threat itself does not block
//!   the lead: the threat sheds no point onto another seat),
//!   so it wins
//!   the led heart's point for certain and the shot stops instead of
//!   continuing on a point-free side-suit lead — or, when the threat
//!   itself is known void in hearts in those same queen-safe cases,
//!   leading its lowest heart, master or not: the threat cannot
//!   follow, so the led point lands on a non-threat seat whoever
//!   wins the trick, and a follower may collect it instead of this
//!   seat — or leading a
//!   guaranteed master in a side suit or spades into a known void
//!   held by a non-threat seat once the queen is no longer out, so
//!   that void seat can shed only a heart onto a trick this seat
//!   wins for certain — or, while she is still out, a guaranteed
//!   master in a side suit into such a void when every non-threat
//!   void seat is also known void in spades and so cannot shed
//!   her, followers having to follow suit (a master spade stays
//!   excluded then, since a follower holding her could drop her
//!   on the certain winner) — or leading any card — a heart
//!   included — in a suit every other seat is known void in in
//!   those same queen-safe cases, which wins for certain by voids
//!   rather than by rank and lets a non-threat void seat shed only
//!   a heart onto it, winning a point trick
//!   with its highest card when the threat behind could otherwise
//!   overtake a duck or a low winner — or with its lowest guaranteed
//!   winner, every higher card seen or held, when the threat cannot
//!   overtake that card, preserving its masters for later tricks
//!   while still stopping the shot for certain — stealing a point
//!   trick the threat is already winning with that same lowest
//!   guaranteed winner, or its highest card when no winner is
//!   guaranteed, and overtaking the threat's point-free winning
//!   trick when a seat still to act is known void in the led suit,
//!   so the void seat sheds its points onto this seat instead of
//!   feeding the
//!   threat, and winning a point-free trick with the lowest
//!   guaranteed winner when the threat behind could overtake the
//!   current winner and a void seat behind would shed points onto
//!   it, so the shed lands on this seat instead — a winner the
//!   threat could still overtake ranks below ducking there, since
//!   it wastes the card without stopping the shed;
//!   when it has taken every point itself and still holds
//!   the high cards to keep winning, it plays to take the rest —
//!   including shedding a low non-point card when void in the led
//!   suit, and ducking with a low spade under the ace or king,
//!   rather than feeding the queen to a point-free trick winner
//!   and ending its own shot, and not dumping her onto a settled
//!   point-trick winner — discarding, or following spades under
//!   the ace or king — when her points would carry that seat to
//!   the match target while another seat stands below this one,
//!   mirroring the non-shooting discard and follow; when it
//!   cannot beat the winner of a point-free trick it ducks with
//!   its lowest follower rather than shedding its highest loser,
//!   keeping that card to win a later trick in the suit;
//!   following suit, it wins with the
//!   lowest card that is guaranteed to hold — nobody behind can
//!   overtake it, or every higher card of the suit is seen or held
//!   — preserving its masters for later tricks, and only gambles
//!   on the highest winner when no winner is guaranteed; likewise
//!   it does not lead a point card — the queen of spades or a
//!   heart — while a higher card of its suit is still unseen in
//!   another hand, which could overtake it and collect its points,
//!   and it leads a guaranteed master — every higher card of its
//!   suit seen or held — before a non-point card a higher unseen
//!   card could overtake, keeping the lead instead of handing it
//!   to that card along with any points shed onto the trick.

use dekki_rules_core::{Card, GameModule, HandCards, Rank, Seat, Suit, Zone};

use crate::engine::Hearts;
use crate::rules::{PassDirection, QUEEN_OF_SPADES, index_seat, points, seat_index};
use crate::scoring::taken_points;
use crate::state::{Action, Phase, State};

/// What a human in one seat could see, and therefore all the AI may
/// see. Built with [`SeatView::from_state`]; the fields are public so
/// seat integration and tests can construct one directly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeatView {
    /// The seat this view belongs to.
    pub seat: Seat,
    /// The seat's own hand. No other hand is reachable from here.
    pub hand: Vec<Card>,
    /// The hand phase.
    pub phase: Phase,
    /// The pass direction for this hand.
    pub direction: PassDirection,
    /// The current trick, in play order: `(seat, card)`. Public.
    pub trick: Vec<(Seat, Card)>,
    /// Completed tricks this hand, in play order: `(seat, card)` for
    /// every card played. Public — every seat watched these cards.
    pub played: Vec<(Seat, Card)>,
    /// The current trick number, 1 through 13.
    pub trick_number: u8,
    /// Whether a heart has been played, so hearts may be led.
    pub hearts_broken: bool,
    /// Points each seat has taken so far this hand. Public.
    pub taken_points: [i32; 4],
    /// How many cards each seat holds. Public counts, never faces.
    pub hand_sizes: [usize; 4],
    /// Cumulative match scores before this hand, per seat.
    pub match_scores: [i32; 4],
    /// The target score in force for this match.
    pub target_score: u32,
}

impl SeatView {
    /// Project `state` and `cards` for `seat`. `played` is the public
    /// history of completed tricks in play order, which the caller
    /// tracks from the event log; the current trick is taken from the
    /// state. Only `seat`'s own hand zone is read.
    #[must_use]
    pub fn from_state(
        state: &State,
        cards: &HandCards,
        seat: Seat,
        played: &[(Seat, Card)],
    ) -> Self {
        Self {
            seat,
            hand: cards.cards_in(Zone::Hand(seat)),
            phase: state.phase,
            direction: state.direction,
            trick: state.trick.clone(),
            played: played.to_vec(),
            trick_number: state.trick_number,
            hearts_broken: state.hearts_broken,
            taken_points: [
                taken_points(&state.taken[0]),
                taken_points(&state.taken[1]),
                taken_points(&state.taken[2]),
                taken_points(&state.taken[3]),
            ],
            hand_sizes: [
                cards.cards_in(Zone::Hand(Seat(1))).len(),
                cards.cards_in(Zone::Hand(Seat(2))).len(),
                cards.cards_in(Zone::Hand(Seat(3))).len(),
                cards.cards_in(Zone::Hand(Seat(4))).len(),
            ],
            match_scores: state.match_scores,
            target_score: state.target_score,
        }
    }

    /// Project `state` and `cards` for `seat`, deriving the completed
    /// tricks from the state itself instead of a caller-tracked event
    /// history. This is the constructor a seat driver uses: the durable
    /// flow state retains no event log, so the view must be rebuildable
    /// after a restart mid-hand.
    ///
    /// The derivation is exact, not an approximation. `State::taken`
    /// holds each won trick's four cards in play order under its
    /// winner; the winning card (highest of the led suit) sits at the
    /// winner's position in that order, and seats act clockwise, so
    /// every card's player is recovered. Trick order across different
    /// winners is the one thing not retained, and nothing in the
    /// strategy depends on it: `seen` is a membership test and
    /// known-void detection reads one trick at a time.
    #[must_use]
    pub fn from_hand(state: &State, cards: &HandCards, seat: Seat) -> Self {
        Self::from_state(state, cards, seat, &completed_tricks(state))
    }

    /// Whether `card` has already been played this hand (completed
    /// tricks or the current one).
    fn seen(&self, card: Card) -> bool {
        self.played.iter().any(|(_, c)| *c == card) || self.trick.iter().any(|(_, c)| *c == card)
    }

    /// Whether the queen of spades is still in someone's hand (not
    /// played, and not in this seat's own hand).
    fn queen_out(&self) -> bool {
        !self.seen(QUEEN_OF_SPADES) && !self.hand.contains(&QUEEN_OF_SPADES)
    }

    /// Cards of `suit` in this seat's hand.
    fn suit_cards(&self, suit: Suit) -> Vec<Card> {
        self.hand
            .iter()
            .copied()
            .filter(|card| card.suit() == suit)
            .collect()
    }

    /// Seats known void in `suit`: they failed to follow it in a
    /// completed trick.
    fn known_voids(&self, suit: Suit) -> Vec<Seat> {
        let mut voids = Vec::new();
        for trick in self.played.chunks(4) {
            if trick.len() < 4 {
                break;
            }
            let led = trick[0].1.suit();
            if led != suit {
                continue;
            }
            for (seat, card) in trick {
                if card.suit() != led && !voids.contains(seat) {
                    voids.push(*seat);
                }
            }
        }
        voids
    }

    /// The seat threatening to shoot the moon, if any: one opponent
    /// has taken every point so far and the total is at least 8, so
    /// the shot is a real risk rather than an accident of one trick.
    fn moon_threat(&self) -> Option<Seat> {
        let total: i32 = self.taken_points.iter().sum();
        if total < 8 {
            return None;
        }
        (1..=4)
            .map(Seat)
            .find(|seat| *seat != self.seat && self.taken_points[seat_index(*seat)] == total)
    }

    /// Whether `threat` is still to act in the current trick and could
    /// overtake `winner_card` in the led suit: the threat has not
    /// played yet, is not known void in the led suit, and some higher
    /// card of that suit is neither seen nor in this seat's hand.
    /// Points shed into such a trick may land on the threat, who
    /// wants them, even though another seat is winning as it stands.
    fn moon_threat_behind_can_overtake(&self, threat: Seat, led: Suit, winner_card: Card) -> bool {
        if threat == self.seat || self.trick.iter().any(|(seat, _)| *seat == threat) {
            return false;
        }
        if self.known_voids(led).contains(&threat) {
            return false;
        }
        Rank::ALL
            .iter()
            .filter(|rank| **rank > winner_card.rank())
            .any(|rank| {
                let card = Card::new(*rank, led);
                !self.seen(card) && !self.hand.contains(&card)
            })
    }

    /// Whether this seat has taken every point so far and might shoot
    /// the moon itself: at least 8 points taken, nobody else has any,
    /// and the hand still holds enough high cards to keep winning.
    fn shooting(&self) -> bool {
        let mine = self.taken_points[seat_index(self.seat)];
        if mine < 8 || self.taken_points.iter().sum::<i32>() != mine {
            return false;
        }
        // Keep shooting only while the hand can plausibly win out:
        // every remaining suit is headed by a card nobody can beat
        // with a card still unseen, or the hand is nearly gone.
        self.hand.len() <= 4
            || Suit::ALL.iter().all(|suit| {
                let cards = self.suit_cards(*suit);
                cards.is_empty()
                    || cards.iter().any(|card| {
                        Rank::ALL
                            .iter()
                            .filter(|rank| **rank > card.rank())
                            .all(|rank| self.seen(Card::new(*rank, *suit)))
                    })
            })
    }
}

/// Rank as a small number, 2 through 14 (ace high).
const fn rank_value(card: Card) -> i32 {
    card.rank() as i32 + 2
}

/// The danger of holding `hand` for the rest of the hand, in tenths of
/// a point, roughly. Lower is safer. Used to score passes: the best
/// pass leaves the least dangerous hand behind.
fn hand_danger(hand: &[Card]) -> i32 {
    let mut danger = 0;
    for suit in Suit::ALL {
        let cards: Vec<Card> = hand
            .iter()
            .copied()
            .filter(|card| card.suit() == suit)
            .collect();
        let len = i32::try_from(cards.len()).unwrap_or(13);
        match suit {
            Suit::Spades => {
                let has_queen = cards.contains(&QUEEN_OF_SPADES);
                for card in &cards {
                    danger += match card.rank() {
                        // The queen is the hand's biggest liability;
                        // low spades protect her, so each extra spade
                        // below her pays some of that back.
                        Rank::Queen => 400 - 45 * (len - 1).min(6),
                        // Ace and king are queen magnets while she is
                        // out; length delays the day they must fall.
                        Rank::Ace => 190 - 18 * (len - 1).min(6),
                        Rank::King => 170 - 18 * (len - 1).min(6),
                        _ => 0,
                    };
                }
                if !has_queen && len <= 2 {
                    // Short spades with no queen: a void is near, and
                    // a void sheds points on demand.
                    danger -= 40 * (3 - len);
                }
            }
            Suit::Hearts => {
                for card in &cards {
                    // High hearts are hard to duck under; low hearts
                    // are nearly free.
                    danger += (rank_value(*card) - 8).max(0) * 14;
                }
                if len <= 2 {
                    danger -= 25 * (3 - len);
                }
            }
            Suit::Clubs | Suit::Diamonds => {
                for card in &cards {
                    // High side cards win tricks that may carry
                    // points; length makes them safer to hold.
                    danger += (rank_value(*card) - 10).max(0) * 16;
                }
                if len == 0 {
                    // A void in a side suit is the pass's biggest
                    // asset: it sheds the queen or hearts the first
                    // time the suit is led. The seeded simulation
                    // (tests/ai_simulation.rs) is what sizes this
                    // weight — halving it costs most of the AI's
                    // edge over the baseline.
                    danger -= 220;
                } else if len <= 2 {
                    danger -= 70 * (3 - len);
                }
            }
        }
    }
    danger
}

/// Score a pass: the danger of the hand it leaves, with a small bonus
/// for the danger it sheds and a direction nudge. Lower is better.
fn pass_score(view: &SeatView, picks: [Card; 3]) -> i32 {
    let remaining: Vec<Card> = view
        .hand
        .iter()
        .copied()
        .filter(|card| !picks.contains(card))
        .collect();
    let mut score = hand_danger(&remaining);
    // Prefer shedding dangerous cards outright, not merely rearranging
    // the hand: a tenth of the shed danger breaks near-ties toward
    // passing the queen and the high hearts.
    score -= hand_danger(&picks) / 10;
    // Direction: passing right, the recipient plays before this seat
    // in most tricks, so high cards passed right come back as leads
    // this seat can duck under — shed a little more freely. Passing
    // left, the recipient plays after this seat and can dump points
    // on its leads, so keep low cards that duck.
    match view.direction {
        PassDirection::Right => {
            score -= picks.iter().map(|card| rank_value(*card)).sum::<i32>();
        }
        PassDirection::Left => {
            score += picks
                .iter()
                .filter(|card| rank_value(**card) <= 5 && card.suit() != Suit::Hearts)
                .count() as i32
                * 12;
        }
        PassDirection::Across | PassDirection::Hold => {}
    }
    score
}

/// Whether discarding `card` onto a trick `winner` takes is the shed
/// that carries `winner` to the match target — its match score, the
/// points it has taken this hand, and `trick_points` already in the
/// trick stay below the target without `card` and reach it with it —
/// while some other seat stands strictly below this seat on the same
/// projection, so the match would end without this seat among the
/// winners (a tie for lowest is a shared win). The projection is the
/// score as it stands; later tricks and a moon shot can still move it.
fn shed_ends_match_lost(view: &SeatView, winner: Seat, trick_points: i32, card: Card) -> bool {
    let target = i32::try_from(view.target_score).unwrap_or(i32::MAX);
    let projected = |seat: Seat| {
        let index = seat_index(seat);
        view.match_scores[index] + view.taken_points[index]
    };
    let without = projected(winner) + trick_points;
    let with = without + points(card);
    if without >= target || with < target {
        return false;
    }
    let mine = projected(view.seat);
    (1..=4).map(Seat).any(|seat| {
        seat != view.seat
            && (if seat == winner {
                with
            } else {
                projected(seat)
            }) < mine
    })
}

/// Whether ducking with `card` under `winner` ends the match lost:
/// either `card`'s own point is the shed that carries `winner` to
/// the target (the marginal heart, as in [`shed_ends_match_lost`]),
/// or the `trick_points` already in the trick carry `winner` there
/// by themselves, whatever the duck card is worth — in both cases
/// while some other seat stands strictly below this seat on the
/// projection, so the match would end without this seat among the
/// winners. The caller must know `winner` is settled; a winner
/// already at the target before this trick is not carried there by
/// the duck, so that case does not count.
fn duck_ends_match_lost(view: &SeatView, winner: Seat, trick_points: i32, card: Card) -> bool {
    let target = i32::try_from(view.target_score).unwrap_or(i32::MAX);
    let projected = |seat: Seat| {
        let index = seat_index(seat);
        view.match_scores[index] + view.taken_points[index]
    };
    let winner_before_trick = projected(winner);
    let winner_with_trick = winner_before_trick + trick_points;
    let marginal = winner_with_trick < target && winner_with_trick + points(card) >= target;
    let already_carried = winner_before_trick < target && winner_with_trick >= target;
    if !marginal && !already_carried {
        return false;
    }
    let winner_final = winner_with_trick + points(card);
    let mine = projected(view.seat);
    (1..=4).map(Seat).any(|seat| {
        seat != view.seat
            && (if seat == winner {
                winner_final
            } else {
                projected(seat)
            }) < mine
    })
}

/// Whether no seat still to act can shed a point onto the trick:
/// each such seat is known void in spades while the queen is out,
/// and known void in hearts while an unseen heart could still be
/// held. Only meaningful when every seat behind is known void in
/// the led suit (effectively last), so a seat behind can only shed
/// — and then its shed can only be a non-point card, so a winning
/// card collects exactly the trick as it stands.
fn behind_cannot_shed_point(view: &SeatView) -> bool {
    let spade_voids = view.known_voids(Suit::Spades);
    let heart_voids = view.known_voids(Suit::Hearts);
    let unseen_heart = Rank::ALL.iter().any(|rank| {
        let heart = Card::new(*rank, Suit::Hearts);
        !view.seen(heart) && !view.hand.contains(&heart)
    });
    (1..=4).map(Seat).all(|seat| {
        seat == view.seat
            || view
                .trick
                .iter()
                .any(|(played_seat, _)| *played_seat == seat)
            || (!(view.queen_out() && !spade_voids.contains(&seat))
                && !(unseen_heart && !heart_voids.contains(&seat)))
    })
}

/// Whether this seat holds a card that beats `winner_card` in the
/// led suit — never the queen of spades, who is never played to
/// win — and collecting `trick_points` plus that card's own points
/// keeps this seat below the target, or ends the match with this
/// seat lowest (a tie for lowest is a shared win). The caller must
/// know the collection is exact: last to act, or effectively last
/// with no seat behind able to shed a point.
fn win_keeps_match_alive(view: &SeatView, led: Suit, winner_card: Card, trick_points: i32) -> bool {
    let target = i32::try_from(view.target_score).unwrap_or(i32::MAX);
    let projected = |seat: Seat| {
        let index = seat_index(seat);
        view.match_scores[index] + view.taken_points[index]
    };
    view.hand.iter().any(|candidate| {
        *candidate != QUEEN_OF_SPADES
            && candidate.suit() == led
            && rank_value(*candidate) > rank_value(winner_card)
            && {
                let collected = projected(view.seat) + trick_points + points(*candidate);
                collected < target
                    || (1..=4)
                        .map(Seat)
                        .all(|seat| seat == view.seat || projected(seat) >= collected)
            }
    })
}

/// Score a play. Higher is better. `legal` is the full legal set, so
/// the score can reason about the alternatives (for example whether
/// ducking is possible at all).
fn play_score(view: &SeatView, card: Card) -> i32 {
    let trick_points: i32 = view.trick.iter().map(|(_, c)| points(*c)).sum();
    let shooting = view.shooting();
    let threat = view.moon_threat();

    if view.trick.is_empty() {
        return lead_score(view, card, shooting, threat);
    }

    let led = view.trick[0].1.suit();
    let winner_card = view
        .trick
        .iter()
        .filter(|(_, c)| c.suit() == led)
        .map(|(_, c)| *c)
        .max_by_key(|c| rank_value(*c))
        .unwrap_or(view.trick[0].1);
    let winner_seat = view
        .trick
        .iter()
        .find(|(_, c)| *c == winner_card)
        .map_or(view.trick[0].0, |(seat, _)| *seat);
    let last = view.trick.len() == 3;
    // Effectively last among the followers: every seat still to act
    // is known void in the led suit (they failed to follow it in a
    // completed trick), so nobody behind can overtake a winning card
    // — the seats behind can only shed onto it. A winner played now
    // collects the trick exactly as if this seat were last to act.
    let known_voids = view.known_voids(led);
    let effectively_last = last
        || (1..=4).map(Seat).all(|seat| {
            seat == view.seat
                || view
                    .trick
                    .iter()
                    .any(|(played_seat, _)| *played_seat == seat)
                || known_voids.contains(&seat)
        });
    // The trick winner is settled when nobody behind can overtake
    // it: effectively last, or every higher card of the led suit is
    // already seen or in this hand, so the winning card is
    // guaranteed to hold. Points shed onto a settled winner land
    // on that seat for certain, exactly as if this seat were last
    // to act.
    let winner_settled = effectively_last
        || Rank::ALL
            .iter()
            .filter(|rank| **rank > winner_card.rank())
            .all(|rank| {
                let higher = Card::new(*rank, led);
                view.seen(higher) || view.hand.contains(&higher)
            });
    let following = card.suit() == led;
    // Points shed now feed the moon threat not only when it is
    // winning as the trick stands, but also when it is still to act
    // behind and could overtake the current winner to collect them.
    let threat_can_overtake =
        threat.is_some_and(|seat| view.moon_threat_behind_can_overtake(seat, led, winner_card));

    if shooting {
        if !following && trick_points == 0 {
            // Void in the led suit on a point-free trick, this seat
            // cannot win it, so any point shed lands on the trick
            // winner and ends the shot. Shed the lowest non-point
            // card instead, keeping the queen and hearts for tricks
            // this seat wins; shed the cheapest point only when
            // nothing else is held.
            return if points(card) == 0 {
                -rank_value(card)
            } else {
                -100 - points(card) * 40
            };
        }
        if following
            && card == QUEEN_OF_SPADES
            && trick_points == 0
            && rank_value(card) < rank_value(winner_card)
        {
            // Following spades under the ace or king on a point-free
            // trick, dropping the queen hands that winner 13 points
            // and ends the shot, just as shedding her when void
            // would. Duck with a low spade and keep her for a trick
            // this seat wins.
            return -1000;
        }
        if following && trick_points == 0 && rank_value(card) < rank_value(winner_card) {
            // Following suit under the winner of a point-free trick,
            // this seat cannot win it, but the trick winner takes no
            // point either, so the shot lives. Duck with the lowest
            // follower instead of shedding the highest loser as a
            // non-shooting seat would: the high card is this seat's
            // best chance to win a later trick in the suit (the
            // queen under the king, once the ace has been seen, is
            // the top card left once the king falls), while a low
            // follower can win no later trick the high card could
            // not, and ducking is no use to a seat trying to take
            // every point.
            return -rank_value(card);
        }
        if !following
            && trick_points > 0
            && winner_settled
            && points(card) > 0
            && shed_ends_match_lost(view, winner_seat, trick_points, card)
        {
            // A discard onto a point trick would normally dump the
            // queen on its winner below, the shot being dead either
            // way. But when the winner is settled and her points are
            // what carry that seat to the match target while another
            // seat stands below this one, dumping her ends the match
            // without this seat among the winners, so rank the shed
            // below every non-point discard and give only the
            // cheapest point when nothing else is held, mirroring
            // the non-shooting discard.
            return -500 - points(card) * 40 + rank_value(card);
        }
        if following
            && card == QUEEN_OF_SPADES
            && trick_points > 0
            && rank_value(card) < rank_value(winner_card)
            && winner_settled
            && shed_ends_match_lost(view, winner_seat, trick_points, card)
        {
            // Following spades under the ace or king on a point
            // trick would normally drop the queen on its winner
            // below, the shot being dead either way. But when the
            // winner is settled and her points are what carry that
            // seat to the match target while another seat stands
            // below this one, dropping her ends the match without
            // this seat among the winners, so duck with another
            // spade instead, mirroring the shooting discard above
            // and the non-shooting follow.
            return -1000;
        }
        // Take every trick, and take points when offered. A discard
        // onto a trick that already carries points dumps the queen
        // on its winner: that winner takes a point either way, so
        // the shot is already dead and she is better gone.
        let mut score = rank_value(card) * 10;
        if following && rank_value(card) > rank_value(winner_card) {
            // A winner is guaranteed when nobody behind can overtake
            // it — last to act, or every seat behind known void in
            // the led suit — or when every higher card of the suit
            // is already seen or in this hand. Win with the lowest
            // guaranteed winner, preserving masters for later tricks
            // the shot still has to win; a guaranteed winner also
            // outranks a lower gamble a seat behind could overtake.
            // With no guaranteed winner held, play the highest
            // winner and hope it holds.
            let guaranteed = effectively_last
                || Rank::ALL
                    .iter()
                    .filter(|rank| **rank > card.rank())
                    .all(|rank| {
                        let higher = Card::new(*rank, led);
                        view.seen(higher) || view.hand.contains(&higher)
                    });
            score = if guaranteed {
                800 - rank_value(card)
            } else {
                500 + rank_value(card) * 10
            };
        }
        if !following {
            score += points(card) * 40;
        }
        return score;
    }

    if !following {
        // Discarding: shed danger. The queen first, then the ace and
        // king of spades while she is out, then high hearts, then the
        // highest card. Against a moon threat, do not feed points to
        // a trick it is winning or could still overtake from behind.
        if (threat == Some(winner_seat) || threat_can_overtake) && points(card) > 0 {
            // A point shed here feeds the shot, so it ranks below
            // every non-point discard. When the hand holds only
            // points and a shed is forced, give the threat the
            // cheapest one — the highest heart, never the queen's
            // 13 — mirroring the shooting discard above.
            return -500 - points(card) * 40 + rank_value(card);
        }
        if winner_settled
            && points(card) > 0
            && shed_ends_match_lost(view, winner_seat, trick_points, card)
        {
            // The trick winner is settled: this point
            // shed is the one that carries that seat to the match
            // target while another seat stands below this one, so
            // it would end the match with this seat not winning.
            // Rank it below every non-point discard, and when only
            // points are held shed the cheapest, as above.
            return -500 - points(card) * 40 + rank_value(card);
        }
        // Below the queen, ace/king-of-spades, and heart sheds, the
        // last card of a suit is worth more gone than a higher card
        // from a longer suit while points are still outstanding
        // (the queen out, or an unseen heart in another hand):
        // shedding it creates a void, so the next lead of that suit
        // lets this seat shed points instead of following. With no
        // points outstanding a void sheds nothing, so the highest
        // card goes as usual. Among singletons the higher card goes
        // first, shedding the most danger with the void.
        let points_outstanding = view.queen_out()
            || Rank::ALL.iter().any(|rank| {
                let heart = Card::new(*rank, Suit::Hearts);
                !view.seen(heart) && !view.hand.contains(&heart)
            });
        let creates_void =
            points_outstanding && view.hand.len() > 1 && view.suit_cards(card.suit()).len() == 1;
        return match (card.suit(), card.rank()) {
            (Suit::Spades, Rank::Queen) => 1000,
            (Suit::Spades, Rank::Ace) if view.queen_out() => 900,
            (Suit::Spades, Rank::King) if view.queen_out() => 880,
            (Suit::Hearts, _) => 600 + rank_value(card) * 10,
            (Suit::Spades, Rank::Ace) => 500,
            (Suit::Spades, Rank::King) => 490,
            _ if creates_void => 450 + rank_value(card),
            _ => rank_value(card) * 10,
        };
    }

    // Following suit.
    if card == QUEEN_OF_SPADES {
        // Shed her only when the ace or king is already in the trick
        // and so is certain to take her — even when hearts already sit
        // in that trick, since that winner collects them either way.
        // Otherwise she is currently winning, and winning collects her
        // own 13 points: hoping the ace or king sits behind is a
        // gamble, so duck with another spade instead. Never feed her
        // to a moon threat's trick, including one it could overtake
        // from behind (the king winning with the ace still unseen).
        if threat == Some(winner_seat) || threat_can_overtake {
            return -1000;
        }
        // Under the ace or king with the winner settled — last to
        // act, every seat behind known void in spades, or the ace
        // itself winning — when her 13 points are what carry that
        // seat to the match target while another seat stands below
        // this one, dropping her ends the match without this seat
        // among the winners, so duck with another spade instead, as
        // the discard does. The same holds when the trick points
        // already carry the winner to the target by themselves and
        // this seat is last or effectively last with no seat behind
        // able to shed a point: dropping her (or ducking low) lets
        // that winner collect and end the match lost, so when
        // winning with the ace instead collects exactly the trick
        // and keeps the match alive, rank her below that winner.
        if winner_settled && shed_ends_match_lost(view, winner_seat, trick_points, card) {
            return -1000;
        }
        if effectively_last
            && behind_cannot_shed_point(view)
            && duck_ends_match_lost(view, winner_seat, trick_points, card)
            && win_keeps_match_alive(view, led, winner_card, trick_points)
        {
            return -1000;
        }
        return if rank_value(winner_card) > rank_value(card) {
            1000
        } else {
            -1000
        };
    }
    let beats_winner = rank_value(card) > rank_value(winner_card);
    if threat_can_overtake && trick_points > 0 {
        // A point trick the moon threat behind could still overtake:
        // ducking, or winning low and hoping to be overtaken, hands
        // the threat the points and keeps the shot alive. Win it
        // instead, taking a point to stop the shot; a duck is only
        // the fallback when no winner is held. A guaranteed winner
        // — every higher card of the led suit seen or in this hand —
        // cannot be overtaken by the threat, so the lowest such
        // winner stops the shot for certain and preserves masters
        // for later tricks, mirroring the shooting follow. With no
        // guaranteed winner held, win as high as possible and hope
        // the threat cannot overtake that either.
        if !beats_winner {
            return -200 + rank_value(card);
        }
        let guaranteed = Rank::ALL
            .iter()
            .filter(|rank| **rank > card.rank())
            .all(|rank| {
                let higher = Card::new(*rank, led);
                view.seen(higher) || view.hand.contains(&higher)
            });
        return if guaranteed {
            900 - rank_value(card)
        } else {
            850 + rank_value(card)
        };
    }
    if !beats_winner {
        // Last or effectively last to act, ducking lets the settled
        // winner collect the trick. When the trick points already
        // carry that winner to the match target by themselves —
        // whatever the led suit and whatever the duck card is
        // worth — or, following hearts, this heart's own point is
        // the one that carries it there, the duck ends the match
        // while another seat stands below this one, without this
        // seat among the winners. Winning the trick and collecting
        // its points instead is the only alternative, so rank the
        // duck below that winner when collecting keeps this seat
        // below the target, or ends the match with this seat
        // lowest; when collecting would end the match lost too,
        // the duck stands. Effectively last — every seat behind
        // known void in the led suit, so nobody can overtake —
        // counts only when no seat behind can shed a point either
        // (each also known void in spades while the queen is out
        // and in hearts while a heart is unseen): a winning card
        // then collects exactly the trick as it stands, as if
        // genuinely last. A seat behind that could shed the queen
        // or a heart onto the winner keeps the duck, since the
        // collection would no longer be exact.
        if effectively_last
            && behind_cannot_shed_point(view)
            && duck_ends_match_lost(view, winner_seat, trick_points, card)
            && win_keeps_match_alive(view, led, winner_card, trick_points)
        {
            return -1000;
        }
        // Ducking under the winner: shed the highest card that still
        // loses, so high cards leave on someone else's trick. This is
        // the core of the strategy — under a point trick it avoids
        // the points, under a plain trick it unloads danger.
        let mut score = 400 + rank_value(card) * 10;
        if led == Suit::Spades && matches!(card.rank(), Rank::Ace | Rank::King) && view.queen_out()
        {
            // Cannot happen (ace and king beat every spade but the
            // queen), kept for clarity if ranks ever change.
            score -= 300;
        }
        return score;
    }
    // This card wins the trick as it stands.
    let void_behind = known_voids.iter().any(|seat| {
        *seat != view.seat
            && !view
                .trick
                .iter()
                .any(|(played_seat, _)| played_seat == seat)
    });
    // A known void behind can actually shed a point only if it
    // could hold one: the queen while she is out and that seat is
    // not known void in spades, or an unseen heart while that
    // seat is not known void in hearts. A void seat known void
    // in both point suits (or with every heart seen) sheds only
    // a non-point card, so it forces nothing below even while
    // the queen is still out in a follower's hand.
    let spade_voids = view.known_voids(Suit::Spades);
    let heart_voids = view.known_voids(Suit::Hearts);
    let unseen_heart = Rank::ALL.iter().any(|rank| {
        let heart = Card::new(*rank, Suit::Hearts);
        !view.seen(heart) && !view.hand.contains(&heart)
    });
    let void_can_shed_point = known_voids.iter().any(|seat| {
        *seat != view.seat
            && !view
                .trick
                .iter()
                .any(|(played_seat, _)| played_seat == seat)
            && ((view.queen_out() && !spade_voids.contains(seat))
                || (unseen_heart && !heart_voids.contains(seat)))
    });
    if threat.is_some() && trick_points > 0 && winner_seat == threat.unwrap_or(view.seat) {
        // Stealing a point trick from the moon threat stops the shot.
        // A guaranteed winner — every higher card of the led suit
        // seen or in this hand — cannot be overtaken from behind, so
        // the lowest such winner steals the trick for certain and
        // preserves masters for later tricks, mirroring the
        // threat-behind point trick above. With no guaranteed winner
        // held, steal as high as possible and hope no seat behind
        // overtakes that either (an overtake from behind would take
        // the points and stop the shot just the same).
        let guaranteed = Rank::ALL
            .iter()
            .filter(|rank| **rank > card.rank())
            .all(|rank| {
                let higher = Card::new(*rank, led);
                view.seen(higher) || view.hand.contains(&higher)
            });
        return if guaranteed {
            950 - rank_value(card)
        } else {
            900 + rank_value(card)
        };
    }
    if threat == Some(winner_seat) && trick_points == 0 && void_behind && void_can_shed_point {
        // The moon threat is winning a point-free trick and a seat
        // still to act is known void in the led suit: ducking lets
        // the void seat shed the queen or a heart onto the threat,
        // feeding the shot. Overtake instead, so the shed lands on
        // this seat (or on a seat behind that overtakes in turn)
        // and the shot stops. The lowest winner invites that
        // overtake and preserves high cards; when every seat behind
        // is known void nobody can overtake, so shed the highest
        // winner as usual. The queen of spades never reaches here:
        // she is never played to win.
        return if effectively_last {
            900 + rank_value(card)
        } else {
            900 - rank_value(card)
        };
    }
    if threat_can_overtake && trick_points == 0 && void_can_shed_point {
        // The moon threat is still to act behind on a point-free
        // trick and could overtake the current winner, and a
        // non-threat seat still to act is known void in the led
        // suit: ducking lets the threat win the trick and the void
        // seat shed the queen or a heart onto it, feeding the shot
        // just as if the threat were already winning. Win instead
        // with the lowest guaranteed winner — every higher card of
        // the led suit seen or in this hand — which the threat
        // cannot overtake, so the shed lands on this seat and the
        // shot stops, preserving masters for later tricks. A
        // winner the threat could still overtake ranks below
        // ducking: the threat takes the trick and the shed either
        // way, so the card is better kept. With no void seat
        // behind, no shed is coming and the duck stands; likewise
        // when the void seat cannot hold a point (known void in
        // spades with every heart seen, say) it can shed only a
        // non-point card. The queen of spades never reaches here:
        // she is never played to win.
        let void_behind_threat = known_voids.iter().any(|seat| {
            Some(*seat) != threat
                && *seat != view.seat
                && !view
                    .trick
                    .iter()
                    .any(|(played_seat, _)| played_seat == seat)
        });
        if void_behind_threat {
            let guaranteed = Rank::ALL
                .iter()
                .filter(|rank| **rank > card.rank())
                .all(|rank| {
                    let higher = Card::new(*rank, led);
                    view.seen(higher) || view.hand.contains(&higher)
                });
            return if guaranteed {
                900 - rank_value(card)
            } else {
                40 + rank_value(card)
            };
        }
    }
    if trick_points > 0 {
        // Winning points is bad. If a seat behind could still
        // overtake, play the lowest winner and hope to be overtaken;
        // if last, or every seat behind is known void in the led suit
        // and so cannot overtake, the points are ours either way, so
        // shed the highest card of the suit. The same holds when
        // every winner held is guaranteed to hold — every higher
        // card of the suit is seen or in this hand — even with seats
        // behind still to act: nobody can overtake any winner, so
        // shed the highest instead of keeping it for a later trick.
        // A guaranteed winner still loses to a gamble a seat behind
        // could overtake, which might hand the points on; the queen
        // of spades is no such gamble, as she is never played to win.
        let guaranteed = |candidate: Card| {
            effectively_last
                || Rank::ALL
                    .iter()
                    .filter(|rank| **rank > candidate.rank())
                    .all(|rank| {
                        let higher = Card::new(*rank, led);
                        view.seen(higher) || view.hand.contains(&higher)
                    })
        };
        if !guaranteed(card) {
            return 200 - rank_value(card) * 10;
        }
        let gamble_available = view.hand.iter().any(|candidate| {
            *candidate != QUEEN_OF_SPADES
                && candidate.suit() == led
                && rank_value(*candidate) > rank_value(winner_card)
                && !guaranteed(*candidate)
        });
        return if gamble_available {
            40 + rank_value(card)
        } else {
            rank_value(card) * 10
        };
    }
    if last {
        // Genuinely last to act on a point-free trick: nobody is
        // behind to shed points onto the winner, so shed the highest
        // winner instead of ducking the highest loser and keeping a
        // king or ace that may have to win a later trick carrying
        // points. This is stricter than effectively last: a seat
        // behind known void in the led suit cannot overtake, but it
        // can still shed the queen or a heart onto a winning card.
        return 600 + rank_value(card) * 10;
    }
    if effectively_last && !void_can_shed_point {
        // Effectively last on a point-free trick, and no seat behind
        // can shed a point: every seat still to act is known void
        // in the led suit, so nobody can overtake, and each such
        // void seat is also known void in spades while the queen is
        // out and in hearts (or every heart is seen), so its shed
        // can only be a non-point card. Winning collects no points,
        // exactly as if genuinely last, so shed the highest winner
        // instead of ducking and keeping it for a later trick that
        // may carry points. The ace or king of spades sheds too:
        // the queen cannot be behind a spade void. A void seat that
        // could shed the queen or a heart keeps the duck, as above.
        return 600 + rank_value(card) * 10;
    }
    // Winning a point-free trick: shed the highest card of the suit
    // (the ace of clubs on the first trick, high side cards later),
    // except the ace and king of spades while the queen is out — a
    // later seat may drop her on them. Duck those if any alternative
    // exists; the duck branch above already prefers losing cards, so
    // this only bites when every legal card wins. When every seat
    // behind is known void in spades the queen cannot be behind, so
    // the ace and king are safe to shed as if last to act.
    if led == Suit::Spades
        && matches!(card.rank(), Rank::Ace | Rank::King)
        && view.queen_out()
        && !effectively_last
    {
        return -400 + rank_value(card);
    }
    // A guaranteed master — every higher card of the led suit seen
    // or held — wins this trick for certain, so winning with one
    // while a seat still to act is known void in the led suit and
    // could actually shed a point lets the void seat shed that
    // point onto this seat. An overtakable winner is better: a
    // seat behind that is not known void may overtake it and
    // collect the shed instead, mirroring the master-into-known-
    // void lead guards. A void seat that cannot hold a point —
    // known void in spades with the queen out, and known void in
    // hearts or with every heart seen — sheds only a non-point
    // card, so it forces no gamble and the master sheds. When
    // every seat behind is known void nobody can overtake any
    // winner, so the highest winner sheds as usual; the score
    // below still orders masters highest-first when no gamble is
    // held.
    let master = Rank::ALL
        .iter()
        .filter(|rank| **rank > card.rank())
        .all(|rank| {
            let higher = Card::new(*rank, led);
            view.seen(higher) || view.hand.contains(&higher)
        });
    if master && void_can_shed_point && !effectively_last {
        return 40 + rank_value(card);
    }
    300 + rank_value(card) * 10
}

/// Score a lead. Higher is better.
fn lead_score(view: &SeatView, card: Card, shooting: bool, threat: Option<Seat>) -> i32 {
    if shooting {
        // Lead high to keep winning; hearts pull points in. A card
        // a higher unseen card could overtake is the exception:
        // leading the queen of spades into an unseen ace or king,
        // or a heart into an unseen higher heart, invites that card
        // to overtake and collect the point, ending the shot, and
        // leading a non-point king into an unseen ace hands that
        // ace the lead along with any points a void seat sheds
        // onto the trick. So a guaranteed master — every higher
        // card of its suit seen or held — leads before any such
        // gamble, whatever its rank. Among gambles a non-point
        // card still goes before a point card, and when every lead
        // is an overtakable point card the cheapest point at the
        // highest rank goes: a heart before the queen's 13.
        let overtakable = Rank::ALL
            .iter()
            .filter(|rank| **rank > card.rank())
            .any(|rank| {
                let overtake = Card::new(*rank, card.suit());
                !view.seen(overtake) && !view.hand.contains(&overtake)
            });
        if overtakable {
            return if points(card) > 0 {
                -1000 - points(card) * 40 + rank_value(card)
            } else {
                -500 + rank_value(card) * 10
            };
        }
        return rank_value(card) * 10 + points(card) * 30;
    }
    let suit_len = i32::try_from(view.suit_cards(card.suit()).len()).unwrap_or(13);
    // A guaranteed master — every higher card of its suit seen or
    // held — wins its trick for certain, so leading one into a known
    // void while points are still outstanding (the queen out, or an
    // unseen heart in another hand) lets the void seat shed those
    // points onto this seat. The side-suit and spade leads below
    // both guard against it.
    let master = Rank::ALL
        .iter()
        .filter(|rank| **rank > card.rank())
        .all(|rank| {
            let higher = Card::new(*rank, card.suit());
            view.seen(higher) || view.hand.contains(&higher)
        });
    let points_outstanding = view.queen_out()
        || Rank::ALL.iter().any(|rank| {
            let heart = Card::new(*rank, Suit::Hearts);
            !view.seen(heart) && !view.hand.contains(&heart)
        });
    // A known void can actually shed a point only if it could
    // hold one: the queen while she is out and that seat is not
    // known void in spades, or an unseen heart while that seat
    // is not known void in hearts. A void seat known void in
    // both point suits (or with every heart seen) sheds only a
    // non-point card, so it triggers none of the lead guards
    // below, mirroring the follow guards.
    let spade_voids = view.known_voids(Suit::Spades);
    let heart_voids = view.known_voids(Suit::Hearts);
    let unseen_heart = Rank::ALL.iter().any(|rank| {
        let heart = Card::new(*rank, Suit::Hearts);
        !view.seen(heart) && !view.hand.contains(&heart)
    });
    let void_can_shed_point = |voids: &[Seat]| {
        voids.iter().any(|seat| {
            *seat != view.seat
                && ((view.queen_out() && !spade_voids.contains(seat))
                    || (unseen_heart && !heart_voids.contains(seat)))
        })
    };
    let mut score = 0;
    let mut threat_heart_void_lead = false;
    match card.suit() {
        Suit::Hearts => {
            // Lead low hearts only once the queen is gone (a heart
            // lead before that just feeds points around); high hearts
            // are never a good lead.
            score -= rank_value(card) * 12;
            if view.queen_out() || view.hand.contains(&QUEEN_OF_SPADES) {
                score -= 200;
            }
            let heart_lead_queen_safe = threat.is_some_and(|threat_seat| {
                !view.queen_out()
                    || heart_voids
                        .iter()
                        .filter(|seat| **seat != threat_seat && **seat != view.seat)
                        .all(|seat| view.known_voids(Suit::Spades).contains(seat))
            });
            if master && heart_lead_queen_safe {
                // Against a moon threat, a guaranteed master heart
                // — every higher heart seen or held — wins this
                // trick for certain, so this seat takes the led
                // heart's point itself and the shot stops. That
                // beats the usual low side-suit lead, which is
                // point-free and lets the shot continue. A heart a
                // higher unseen heart could overtake gets no bonus:
                // the threat may hold that card and collect the
                // point instead. Nor, while the queen is still
                // out, does a master heart lead into a known void
                // in hearts, whose seat could shed her onto a
                // trick this seat wins for certain; once she is
                // seen or held here that shed is impossible, and a
                // heart shed by the void seat only adds a point to
                // a trick that already stops the shot. The same
                // holds while she is still out when every
                // non-threat seat known void in hearts is also
                // known void in spades: no non-threat discarder
                // can hold her, followers must follow hearts, and
                // the threat sheds no point onto another seat's
                // trick — shedding her would stop its own shot —
                // so a heart void held by the threat itself does
                // not block the lead either. Among master
                // hearts the lowest still leads, by the rank
                // penalty above.
                score += 700;
            }
            if heart_lead_queen_safe
                && threat.is_some_and(|threat_seat| heart_voids.contains(&threat_seat))
            {
                // When the threat itself is known void in hearts,
                // no master is needed: the threat cannot follow
                // the led heart, so it cannot win the trick, and
                // the led point lands on a non-threat seat whoever
                // wins it — this seat, or a follower with a higher
                // heart — stopping the shot either way. The same
                // queen-safe condition as the master lead above
                // keeps a non-threat discarder from shedding her
                // onto a trick this seat might win. The floor
                // band (620-740) ranks this above a master heart
                // lead, which collects the point for certain, and
                // above every point-free lead; among hearts the
                // lowest leads, giving a follower the best chance
                // to collect the point instead and preserving any
                // master heart for later.
                score = score.max(760 - rank_value(card) * 10);
                threat_heart_void_lead = true;
            }
        }
        Suit::Spades => {
            if card == QUEEN_OF_SPADES {
                // Never lead the queen herself while any alternative
                // exists. With the ace or king still unseen, their
                // holders duck under her rather than overtake and
                // collect her 13 points, so she wins her own trick;
                // once both have been seen she is the master spade
                // and wins it for certain. Either way the lead
                // collects 13 points a high heart lead would not.
                // (Shooting leads return above, so this is only the
                // non-shooting seat.) She still leads when she is
                // the only legal card. The penalty sits below the
                // worst alternative lead (a side-suit master into
                // an all-void suit scores about -1084), so no
                // alternative is ever passed over for her.
                score -= 2000;
            } else if view.hand.contains(&QUEEN_OF_SPADES) {
                // Holding the queen with protection, a low spade
                // flushes the ace and king so she can fall safely
                // later. Short spades: do not invite the suit. Once
                // the ace and king have both been seen there is
                // nothing left to flush — she is the master spade —
                // and each spade lead only strips her own protection,
                // bringing closer the trick she must win herself, so
                // lead elsewhere and keep the protection until a
                // void lets her be shed.
                let flushable = !view.seen(Card::new(Rank::Ace, Suit::Spades))
                    || !view.seen(Card::new(Rank::King, Suit::Spades));
                if suit_len >= 4 && card != QUEEN_OF_SPADES && flushable {
                    score += 260 - rank_value(card) * 10;
                } else {
                    score -= 300;
                }
            } else if view.queen_out() && matches!(card.rank(), Rank::Ace | Rank::King) {
                // Leading the ace or king of spades invites the queen
                // onto this seat's trick.
                score -= 500;
            } else if view.queen_out() {
                // A low spade lead may flush the queen onto the ace or
                // king behind; mildly good, worse if a seat behind is
                // known void in spades and would shed points instead.
                score += 60 - rank_value(card) * 4;
                if !view.known_voids(Suit::Spades).is_empty() {
                    score -= 80;
                }
            } else {
                score += 40 - rank_value(card) * 4;
            }
            if master
                && !spade_voids.is_empty()
                && (view.queen_out() || void_can_shed_point(&spade_voids))
            {
                // The ace once the queen has fallen, or any spade
                // master with the higher spades seen: the known-void
                // seat sheds a heart onto a trick this seat wins for
                // certain, so lead something else. While the queen
                // is still out the guard stands even when the void
                // seat cannot shed her, because a follower holding
                // her could drop her on the certain winner; once
                // she is gone, a void seat that cannot shed a heart
                // either forces nothing.
                score -= 400;
            }
        }
        Suit::Clubs | Suit::Diamonds => {
            // The workhorse lead: low from a side suit, longer suits
            // preferred (more chances to duck under later leads of
            // the same suit). Avoid leading a suit a moon threat is
            // void in — they would shed nothing and keep shooting —
            // and prefer suits where others are void while the queen
            // is out, so points get shed onto someone else's trick.
            // The exception is a guaranteed master — every higher
            // card of its suit seen or held — led into a known void
            // while points are still outstanding: this seat wins the
            // trick for certain, so the void seat sheds the queen or
            // a heart onto it and this seat collects them.
            score += 200 - rank_value(card) * 10 + suit_len * 6;
            let voids = view.known_voids(card.suit());
            if let Some(threat_seat) = threat
                && voids.contains(&threat_seat)
            {
                score -= 150;
            }
            if master && void_can_shed_point(&voids) {
                score -= 400;
            } else if view.queen_out() && void_can_shed_point(&voids) {
                score += 40;
            }
        }
    }
    // Against a moon threat, the master-into-a-void guards above
    // invert once the queen of spades is no longer out — seen, or
    // held here: a guaranteed master in a side suit or spades led
    // into a known void held by a non-threat seat wins the trick
    // for certain, and that void seat can shed only a heart onto
    // it, taking a point that stops the shot instead of letting
    // it continue on a point-free low lead. The same inversion
    // holds while she is still out when the led suit is not
    // spades and every non-threat seat known void in it is also
    // known void in spades: no discarder can hold her, followers
    // must follow suit, and the threat sheds no point onto
    // another seat's trick, so the only point that can land on
    // the certain winner is a heart. A master spade lead stays
    // excluded while she is out, because a follower holding her
    // could drop her on the certain winner. A void held only by
    // the threat earns nothing: the threat sheds no point onto
    // another seat's trick. With no unseen heart left there is
    // no point to collect, so the guards stand. The floor band
    // (306-318) ranks this hopeful shed below a master heart
    // lead, which takes its point for certain — 332 even for
    // the ace with the queen held here, where the hearts branch
    // subtracts 200 — and above every point-free lead (at most
    // about 258); among such masters the lowest still leads, by
    // rank. The queen herself is excluded: as master spade she
    // would win her own 13 points, which no shed is worth.
    //
    // A suit every other seat is known void in needs no master:
    // nobody can follow, so any card led in it wins the trick for
    // certain by voids rather than by rank, and both non-threat
    // void seats can shed only a heart onto it in the queen-safe
    // cases above. That lead earns the same floor in a side suit or
    // spades, and the all-void guard below stands down for it.
    // In hearts the led card's own point is certain as well, so
    // its floor band (326-338) sits above the hopeful shed; the
    // lowest such heart still leads, by rank, preserving any
    // master heart for later.
    let voids = view.known_voids(card.suit());
    let all_void = (1..=4)
        .map(Seat)
        .all(|seat| seat == view.seat || voids.contains(&seat));
    let stop_moon_void_lead = card != QUEEN_OF_SPADES
        && unseen_heart
        && threat.is_some_and(|threat_seat| {
            let queen_cannot_be_shed = !view.queen_out()
                || (card.suit() != Suit::Spades
                    && voids
                        .iter()
                        .filter(|seat| **seat != threat_seat && **seat != view.seat)
                        .all(|seat| spade_voids.contains(seat)));
            queen_cannot_be_shed
                && (all_void
                    || (card.suit() != Suit::Hearts
                        && master
                        && voids
                            .iter()
                            .any(|seat| *seat != threat_seat && *seat != view.seat)))
        });
    if stop_moon_void_lead {
        let floor = if card.suit() == Suit::Hearts {
            340 - rank_value(card)
        } else {
            320 - rank_value(card)
        };
        score = score.max(floor);
    }
    // A suit every other seat is known void in is a certain winner
    // by voids rather than by rank: nobody can follow, so even a
    // low card wins the trick and all three void seats shed points
    // onto it. The master guards above miss the hearts lead (which
    // has no master guard) and can leave a low all-void side-suit
    // lead ahead of worse-looking alternatives, so penalize the
    // all-void lead in every suit while points are outstanding —
    // except the moon-stop lead above, where the shed can only be
    // a heart and stops the shot, and except a heart led into the
    // threat's own heart void in the queen-safe cases, where the
    // led point itself stops the shot and no discarder can shed
    // the queen onto it (the moon-stop lead above additionally
    // requires an unseen heart to shed, which this lead does
    // not).
    if points_outstanding
        && all_void
        && void_can_shed_point(&voids)
        && !stop_moon_void_lead
        && !threat_heart_void_lead
    {
        score -= 600;
    }
    score
}

/// The completed tricks of `state` as `(seat, card)` in play order
/// within each trick, recovered from `State::taken` (see
/// [`SeatView::from_hand`] for why the recovery is exact). Tricks won
/// by the same seat keep their chronological order; tricks are grouped
/// by winner, so the order across winners is not chronological.
fn completed_tricks(state: &State) -> Vec<(Seat, Card)> {
    let mut played = Vec::new();
    for (winner_index, taken) in state.taken.iter().enumerate() {
        for trick in taken.chunks(4) {
            if trick.len() < 4 {
                break;
            }
            let led = trick[0].suit();
            // The winner played the highest card of the led suit; its
            // position in play order fixes the leader, and seats act
            // clockwise from there.
            let winner_position = trick
                .iter()
                .enumerate()
                .filter(|(_, card)| card.suit() == led)
                .max_by_key(|(_, card)| rank_value(**card))
                .map_or(0, |(position, _)| position);
            let leader_index = (winner_index + 4 - winner_position) % 4;
            for (offset, card) in trick.iter().enumerate() {
                played.push((index_seat((leader_index + offset) % 4), *card));
            }
        }
    }
    played
}

/// The computer seat to act now and its action, or `None` when the
/// acting seat is not in `computer_seats`, the hand is complete, or
/// the acting seat has no legal action. This is the entry point the
/// service driver calls on a computer seat's turn (after its pacing
/// delay, through the turn-token path, per `spec/ComputerSeats.tla`);
/// the caller applies the action through the same path as a human
/// move, so it is a real move with public card events, not a timeout
/// fallback. Pure and deterministic, and the view it decides from
/// contains only what that seat could see.
#[must_use]
pub fn computer_action(
    state: &State,
    cards: &HandCards,
    computer_seats: &[Seat],
) -> Option<(Seat, Action)> {
    if state.phase == Phase::Complete || !computer_seats.contains(&state.turn) {
        return None;
    }
    let legal = Hearts.legal_actions(state, cards, state.turn);
    let view = SeatView::from_hand(state, cards, state.turn);
    choose_action(&view, &legal).map(|action| (state.turn, action))
}

/// Choose this seat's action from `legal`, the legal actions for the
/// seat now (from `GameModule::legal_actions`). Returns an element of
/// `legal`, so the choice is legal by construction, or `None` when
/// `legal` is empty. Pure and deterministic: the same view and legal
/// set always give the same action, with ties broken toward the
/// earliest action in `legal`.
#[must_use]
pub fn choose_action(view: &SeatView, legal: &[Action]) -> Option<Action> {
    let mut best: Option<(i32, &Action)> = None;
    for action in legal {
        let score = match action {
            Action::Pass(picks) => -pass_score(view, *picks),
            Action::Play(card) => play_score(view, *card),
        };
        if best.is_none_or(|(best_score, _)| score > best_score) {
            best = Some((score, action));
        }
    }
    best.map(|(_, action)| action.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(rank: Rank, suit: Suit) -> Card {
        Card::new(rank, suit)
    }

    fn view(hand: Vec<Card>) -> SeatView {
        SeatView {
            seat: Seat(1),
            hand,
            phase: Phase::Playing,
            direction: PassDirection::Left,
            trick: Vec::new(),
            played: Vec::new(),
            trick_number: 5,
            hearts_broken: true,
            taken_points: [0; 4],
            hand_sizes: [8, 8, 8, 8],
            match_scores: [0; 4],
            target_score: 100,
        }
    }

    fn plays(cards: &[Card]) -> Vec<Action> {
        cards.iter().copied().map(Action::Play).collect()
    }

    #[test]
    fn pass_sheds_an_unprotected_queen() {
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Three, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::King, Suit::Hearts),
            card(Rank::Two, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Six, Suit::Clubs),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Eight, Suit::Diamonds),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Ten, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
        ]);
        v.phase = Phase::Passing;
        let hand = v.hand.clone();
        let mut legal = Vec::new();
        for i in 0..hand.len() {
            for j in (i + 1)..hand.len() {
                for k in (j + 1)..hand.len() {
                    legal.push(Action::Pass([hand[i], hand[j], hand[k]]));
                }
            }
        }
        let Some(Action::Pass(picks)) = choose_action(&v, &legal) else {
            panic!("expected a pass");
        };
        assert!(picks.contains(&QUEEN_OF_SPADES), "picks: {picks:?}");
    }

    #[test]
    fn pass_creates_a_void_in_a_short_side_suit() {
        let mut v = view(vec![
            card(Rank::Two, Suit::Clubs),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Spades),
            card(Rank::Five, Suit::Spades),
            card(Rank::Six, Suit::Spades),
            card(Rank::Seven, Suit::Spades),
            card(Rank::Two, Suit::Hearts),
            card(Rank::Three, Suit::Hearts),
            card(Rank::Four, Suit::Hearts),
            card(Rank::Five, Suit::Diamonds),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Seven, Suit::Diamonds),
            card(Rank::Eight, Suit::Diamonds),
        ]);
        v.phase = Phase::Passing;
        let hand = v.hand.clone();
        let mut legal = Vec::new();
        for i in 0..hand.len() {
            for j in (i + 1)..hand.len() {
                for k in (j + 1)..hand.len() {
                    legal.push(Action::Pass([hand[i], hand[j], hand[k]]));
                }
            }
        }
        let Some(Action::Pass(picks)) = choose_action(&v, &legal) else {
            panic!("expected a pass");
        };
        assert!(
            picks.contains(&card(Rank::Two, Suit::Clubs))
                && picks.contains(&card(Rank::Three, Suit::Clubs)),
            "picks: {picks:?}"
        );
    }

    #[test]
    fn drops_the_queen_on_the_ace_of_spades() {
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Three, Suit::Spades),
            card(Rank::Nine, Suit::Clubs),
        ]);
        v.trick = vec![(Seat(4), card(Rank::Ace, Suit::Spades))];
        let legal = plays(&[QUEEN_OF_SPADES, card(Rank::Three, Suit::Spades)]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        // Hearts already shed into that trick do not change it: the
        // ace is taking them either way, so she still goes.
        v.trick = vec![
            (Seat(4), card(Rank::Ace, Suit::Spades)),
            (Seat(2), card(Rank::King, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn does_not_drop_the_queen_onto_low_spades() {
        // Last to act on a low spade lead: playing the queen wins the
        // trick and collects her own 13 points, so duck instead. The
        // same holds earlier in the trick, where the ace or king
        // behind is only a hope, and against a moon threat winning
        // with the ace, whom she must not be fed to.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Five, Suit::Spades),
            card(Rank::Nine, Suit::Clubs),
        ]);
        let legal = plays(&[QUEEN_OF_SPADES, card(Rank::Five, Suit::Spades)]);
        v.trick = vec![
            (Seat(2), card(Rank::Two, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Spades)),
            (Seat(4), card(Rank::Four, Suit::Spades)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Five, Suit::Spades)))
        );
        v.trick = vec![(Seat(4), card(Rank::Two, Suit::Spades))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Five, Suit::Spades)))
        );
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![(Seat(2), card(Rank::Ace, Suit::Spades))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Five, Suit::Spades)))
        );
    }

    #[test]
    fn ducks_under_a_point_trick_with_the_highest_loser() {
        let mut v = view(vec![
            card(Rank::King, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::Three, Suit::Hearts),
        ]);
        v.trick = vec![
            (Seat(4), card(Rank::Ten, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Hearts)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Hearts)))
        );
    }

    #[test]
    fn sheds_the_ace_of_clubs_on_the_first_trick() {
        let mut v = view(vec![
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Five, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
        ]);
        v.trick_number = 1;
        v.trick = vec![(Seat(4), card(Rank::Two, Suit::Clubs))];
        let legal = plays(&[card(Rank::Ace, Suit::Clubs), card(Rank::Five, Suit::Clubs)]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
    }

    #[test]
    fn discard_sheds_queen_then_ace_of_spades_then_high_heart() {
        let mut v = view(vec![
            card(Rank::Ace, Suit::Spades),
            card(Rank::King, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
        ]);
        v.trick = vec![(Seat(4), card(Rank::Five, Suit::Diamonds))];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
        v.hand[0] = QUEEN_OF_SPADES;
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn does_not_lead_the_ace_of_spades_while_the_queen_is_out() {
        let v = view(vec![
            card(Rank::Ace, Suit::Spades),
            card(Rank::Four, Suit::Spades),
            card(Rank::Six, Suit::Diamonds),
            card(Rank::Eight, Suit::Diamonds),
        ]);
        let legal = plays(&v.hand.clone());
        let chosen = choose_action(&v, &legal);
        assert_ne!(chosen, Some(Action::Play(card(Rank::Ace, Suit::Spades))));
    }

    #[test]
    fn stops_feeding_a_moon_threat() {
        // Seat 2 has taken every point so far (10) and is winning this
        // trick with the ace of diamonds; this seat is void in
        // diamonds and must not shed the queen or a heart onto it.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::King, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![(Seat(2), card(Rank::Ace, Suit::Diamonds))];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );
    }

    #[test]
    fn does_not_shed_points_a_moon_threat_behind_could_overtake_for() {
        // Seat 2 has taken every point so far (10) and is still to act
        // behind this seat. Another seat is winning as the trick
        // stands, but seat 2 wants points and could overtake to
        // collect anything shed now, so the queen and the heart stay.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::King, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![
            (Seat(4), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );
        // The ace of diamonds winning cannot be overtaken, so the
        // queen is safe to shed onto that trick.
        v.trick = vec![
            (Seat(4), card(Rank::Ace, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        // A threat known void in the led suit cannot overtake either:
        // seat 2 failed to follow diamonds in a completed trick.
        v.trick = vec![
            (Seat(4), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Four, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Diamonds)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn does_not_drop_the_queen_on_the_king_with_a_moon_threat_behind() {
        // Seat 2 (every point so far) is still to act behind, the king
        // of spades is winning, and the ace is unseen: seat 2 could
        // overtake with the ace and collect the queen, so duck. Once
        // the ace has been seen, the king cannot be overtaken and she
        // goes on him as usual.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Five, Suit::Spades),
            card(Rank::Nine, Suit::Clubs),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![
            (Seat(4), card(Rank::King, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Spades)),
        ];
        let legal = plays(&[QUEEN_OF_SPADES, card(Rank::Five, Suit::Spades)]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Five, Suit::Spades)))
        );
        v.played = vec![(Seat(2), card(Rank::Ace, Suit::Spades))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn wins_a_point_trick_high_when_a_moon_threat_behind_could_overtake() {
        // Seat 2 has taken every point so far (10) and is still to act
        // behind this seat on a heart trick. Ducking, or winning with
        // the nine and hoping to be overtaken, lets seat 2 collect
        // the points; the king wins as high as possible instead.
        let mut v = view(vec![
            card(Rank::Four, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::King, Suit::Hearts),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![
            (Seat(4), card(Rank::Five, Suit::Hearts)),
            (Seat(3), card(Rank::Three, Suit::Hearts)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Without the threat, the same trick is ducked under as usual.
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Four, Suit::Hearts)))
        );
        // A threat known void in hearts cannot overtake, so duck too:
        // seat 2 failed to follow hearts in a completed trick.
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Hearts)),
            (Seat(1), card(Rank::Six, Suit::Hearts)),
            (Seat(2), card(Rank::Four, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Four, Suit::Hearts)))
        );
        // Holding the ace as well, the king is a guaranteed winner:
        // the threat behind cannot overtake it, because the only
        // higher heart is in this hand. Win with the king and keep
        // the ace master for a later trick, instead of spending
        // the ace to stop a shot the king already stops for
        // certain. The nine is still a gamble the threat could
        // overtake with a higher heart, so it ranks below both.
        v.played = Vec::new();
        v.hand = vec![
            card(Rank::Nine, Suit::Hearts),
            card(Rank::King, Suit::Hearts),
            card(Rank::Ace, Suit::Hearts),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
    }

    #[test]
    fn steals_a_moon_threats_point_trick_with_the_lowest_guaranteed_winner() {
        // Seat 2 has taken every point so far (10) and is winning
        // this heart trick with the five. Ducking with the four lets
        // seat 2 collect the points and keep shooting, so steal the
        // trick. Holding the ace as well, the king is a guaranteed
        // winner — no seat behind can overtake it, because the only
        // higher heart is in this hand — so the king steals for
        // certain and the ace master is preserved, instead of
        // spending the ace. The nine is still a gamble a seat
        // behind could overtake, so it ranks below both.
        let mut v = view(vec![
            card(Rank::Four, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::King, Suit::Hearts),
            card(Rank::Ace, Suit::Hearts),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![(Seat(2), card(Rank::Five, Suit::Hearts))];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Without the ace, no winner is guaranteed — the ace is
        // unseen behind — so steal as high as possible instead.
        v.hand = vec![
            card(Rank::Four, Suit::Hearts),
            card(Rank::Nine, Suit::Hearts),
            card(Rank::King, Suit::Hearts),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Control: without the threat, the same trick is ducked
        // under as usual.
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Four, Suit::Hearts)))
        );
    }

    #[test]
    fn shooting_discard_does_not_feed_the_queen_to_a_point_free_trick() {
        // This seat has taken every point so far (10) and is shooting,
        // but it is void in diamonds and cannot win this point-free
        // trick. Shedding the queen or a heart would hand the trick
        // winner a point and end the shot, so the lowest non-point
        // card goes instead.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::King, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Three, Suit::Clubs),
        ]);
        v.taken_points = [10, 0, 0, 0];
        v.trick = vec![(Seat(4), card(Rank::Five, Suit::Diamonds))];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // Holding only points, shed the cheapest one: a heart, not
        // the queen.
        v.hand = vec![QUEEN_OF_SPADES, card(Rank::Nine, Suit::Hearts)];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Hearts)))
        );
        // Control: the trick already carries a point, so its winner
        // ends the shot either way and the queen is dumped on them
        // as before.
        v.hand = vec![
            QUEEN_OF_SPADES,
            card(Rank::King, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Three, Suit::Clubs),
        ];
        v.trick = vec![
            (Seat(4), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Queen, Suit::Hearts)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn shooting_follow_does_not_drop_the_queen_on_a_point_free_trick() {
        // This seat has taken every point so far (10) and is shooting.
        // The ace of spades is winning a point-free trick: dropping
        // the queen on it hands that winner 13 points and ends the
        // shot, so duck with the low spade instead. Same under the
        // king.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Five, Suit::Spades),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Three, Suit::Clubs),
        ]);
        v.taken_points = [10, 0, 0, 0];
        let legal = plays(&[QUEEN_OF_SPADES, card(Rank::Five, Suit::Spades)]);
        v.trick = vec![(Seat(4), card(Rank::Ace, Suit::Spades))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Five, Suit::Spades)))
        );
        v.trick = vec![(Seat(4), card(Rank::King, Suit::Spades))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Five, Suit::Spades)))
        );
        // Control: the queen beats the current winner, so she is
        // played to win the trick and keep the shot going.
        v.trick = vec![(Seat(4), card(Rank::Jack, Suit::Spades))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        // Control: the trick already carries a point, so its winner
        // ends the shot either way and the queen is dumped on them.
        v.trick = vec![
            (Seat(4), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Queen, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn shooting_follow_ducks_low_under_a_point_free_winner() {
        // This seat has taken every point so far (10) and is
        // shooting. The king of clubs is winning a point-free trick
        // and the ace of clubs has been seen, so the queen is the
        // top club left once the king falls: duck with the three
        // and keep her to win a later club trick, instead of
        // shedding her as the highest loser.
        let mut v = view(vec![
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
        ]);
        v.taken_points = [10, 0, 0, 0];
        v.trick = vec![(Seat(4), card(Rank::King, Suit::Clubs))];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Clubs)),
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Ace, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Clubs)),
        ];
        let legal = plays(&[
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Three, Suit::Clubs),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // Control: the trick already carries a point, so its winner
        // ends the shot either way and the queen sheds as the
        // highest loser, as before.
        v.trick = vec![
            (Seat(4), card(Rank::King, Suit::Clubs)),
            (Seat(3), card(Rank::Queen, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // Control: a winner is still played to win the trick rather
        // than ducking low under it.
        v.trick = vec![(Seat(4), card(Rank::Jack, Suit::Clubs))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // Control: without the shot, the same point-free trick is
        // ducked under with the highest loser as usual.
        v.taken_points = [0, 10, 1, 0];
        v.trick = vec![(Seat(4), card(Rank::King, Suit::Clubs))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
    }

    #[test]
    fn shooting_lead_does_not_lead_the_queen_into_an_unseen_ace_or_king() {
        // This seat has taken every point so far (10) and is
        // shooting. It holds the ace and queen of spades while the
        // king is unseen: leading the queen invites the king to
        // overtake and collect her 13 points, ending the shot, so
        // the ace leads first to flush the king.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Ace, Suit::Spades),
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
        ]);
        v.taken_points = [10, 0, 0, 0];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
        // Control: the king has been seen, so the queen is the top
        // spade and leading her to collect her own points stays.
        v.played = vec![(Seat(2), card(Rank::King, Suit::Spades))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        // Control: both the ace and king are held, so nothing can
        // overtake her either.
        v.played = Vec::new();
        v.hand = vec![
            QUEEN_OF_SPADES,
            card(Rank::Ace, Suit::Spades),
            card(Rank::King, Suit::Spades),
            card(Rank::Three, Suit::Clubs),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        // Without the ace, another high card leads rather than
        // feeding the queen to an unseen ace or king.
        v.hand = vec![
            QUEEN_OF_SPADES,
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Three, Suit::Clubs),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
    }

    #[test]
    fn shooting_lead_does_not_lead_a_heart_into_an_unseen_higher_heart() {
        // This seat has taken every point so far (10) and is
        // shooting. The queen of hearts would pull points in, but
        // the ace and king of hearts are unseen: either one behind
        // could overtake her and collect her point, ending the
        // shot, so the king of clubs leads instead — losing that
        // point-free trick to an ace behind would leave the shot
        // alive.
        let mut v = view(vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
        ]);
        v.taken_points = [10, 0, 0, 0];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Clubs)))
        );
        // Control: the ace and king of hearts have been seen, so
        // the queen is the top heart left and leading her to
        // collect her own point stays.
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Hearts)),
            (Seat(1), card(Rank::Six, Suit::Hearts)),
            (Seat(2), card(Rank::Ace, Suit::Hearts)),
            (Seat(3), card(Rank::King, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Hearts)))
        );
        // Control: the ace of hearts is the top heart by rank, so
        // it leads as before even with the king unseen.
        v.played = Vec::new();
        v.hand = vec![
            card(Rank::Ace, Suit::Hearts),
            card(Rank::King, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
        // Forced gamble: every lead is an overtakable point card,
        // so the highest heart goes — the cheapest point, with the
        // fewest cards that can overtake it — never the queen of
        // spades and her 13 points.
        v.hand = vec![
            QUEEN_OF_SPADES,
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Queen, Suit::Hearts),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Hearts)))
        );
    }

    #[test]
    fn shooting_lead_prefers_a_guaranteed_master_over_an_overtakable_card() {
        // This seat has taken every point so far (10) and is
        // shooting. The ace and king of diamonds have been seen,
        // so the queen of diamonds is a guaranteed master, while
        // the higher king of clubs could still be overtaken by
        // the unseen ace of clubs, handing it the lead and any
        // points shed onto the trick. Lead the master first.
        let mut v = view(vec![
            card(Rank::King, Suit::Clubs),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Three, Suit::Spades),
        ]);
        v.taken_points = [10, 0, 0, 0];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Five, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Diamonds)),
            (Seat(3), card(Rank::King, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Diamonds)))
        );
        // Control: the ace of clubs has been seen too, so the king
        // of clubs is also a master and the higher master leads,
        // as before.
        v.played.extend([
            (Seat(4), card(Rank::Two, Suit::Clubs)),
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Ace, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Clubs)),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Clubs)))
        );
        // Control: no master is held, so the highest gamble leads,
        // as before.
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Clubs)))
        );
    }

    #[test]
    fn effectively_last_sheds_the_highest_winner_on_a_point_trick() {
        // Seat 4 led the ten of hearts and seats 2 and 3, still to
        // act behind this seat, are both known void in hearts: they
        // failed to follow hearts in a completed trick. Nobody behind
        // can overtake, so this seat collects the point either way
        // and sheds the king rather than winning low in hope of an
        // overtake that cannot come.
        let mut v = view(vec![
            card(Rank::King, Suit::Hearts),
            card(Rank::Jack, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
        ]);
        v.trick = vec![(Seat(4), card(Rank::Ten, Suit::Hearts))];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Hearts)),
            (Seat(1), card(Rank::Six, Suit::Hearts)),
            (Seat(2), card(Rank::Four, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Diamonds)),
        ];
        let legal = plays(&[
            card(Rank::King, Suit::Hearts),
            card(Rank::Jack, Suit::Hearts),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Control: no known voids behind, so a seat behind could
        // still overtake and the lowest winner plays as usual.
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Hearts)))
        );
        // Control: only seat 2 is known void; seat 3 followed hearts
        // in the completed trick and could still overtake, so the
        // lowest winner still plays.
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Hearts)),
            (Seat(1), card(Rank::Six, Suit::Hearts)),
            (Seat(2), card(Rank::Four, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Hearts)))
        );
        // One seat behind, known void in hearts, is effectively last
        // too: seats 3 and 4 have played, only seat 2 remains.
        v.trick = vec![
            (Seat(3), card(Rank::Ten, Suit::Hearts)),
            (Seat(4), card(Rank::Eight, Suit::Hearts)),
        ];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Hearts)),
            (Seat(1), card(Rank::Six, Suit::Hearts)),
            (Seat(2), card(Rank::Four, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
    }

    #[test]
    fn effectively_last_sheds_the_ace_of_spades_while_the_queen_is_out() {
        // Seat 4 led a low spade and seats 2 and 3, still to act
        // behind this seat, are both known void in spades, so the
        // queen cannot be behind to drop on the ace. Every legal card
        // wins this point-free trick, so the ace sheds instead of
        // being kept as a queen magnet.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Spades),
            card(Rank::Jack, Suit::Spades),
            card(Rank::Nine, Suit::Clubs),
        ]);
        v.trick = vec![(Seat(4), card(Rank::Two, Suit::Spades))];
        v.played = vec![
            (Seat(4), card(Rank::Three, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
            (Seat(2), card(Rank::Five, Suit::Clubs)),
            (Seat(3), card(Rank::Six, Suit::Diamonds)),
        ];
        let legal = plays(&[
            card(Rank::Ace, Suit::Spades),
            card(Rank::Jack, Suit::Spades),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
        // Control: no known voids behind, so the queen may still drop
        // on the ace and the jack wins the trick instead.
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Spades)))
        );
        // Control: only seat 2 is known void; seat 3 followed spades
        // in the completed trick and could still hold the queen.
        v.played = vec![
            (Seat(4), card(Rank::Three, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
            (Seat(2), card(Rank::Five, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Spades)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Spades)))
        );
    }

    #[test]
    fn last_on_a_point_free_trick_sheds_the_highest_winner() {
        // Last to act under the queen of clubs on a point-free trick:
        // nobody is behind to shed points onto the winner, so shed
        // the king instead of ducking with the nine and keeping a
        // card that may have to win a later trick carrying points.
        let mut v = view(vec![
            card(Rank::King, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
        ]);
        let legal = plays(&[card(Rank::King, Suit::Clubs), card(Rank::Nine, Suit::Clubs)]);
        v.trick = vec![
            (Seat(2), card(Rank::Queen, Suit::Clubs)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Clubs)))
        );
        // Control: not last to act, so a seat behind could shed
        // points onto the king; duck with the nine instead.
        v.trick = vec![
            (Seat(3), card(Rank::Queen, Suit::Clubs)),
            (Seat(4), card(Rank::Four, Suit::Clubs)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );
        // Control: the seat behind is known void in clubs, so it
        // cannot overtake the king — but it can still shed points
        // onto it, so the duck stays.
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
            (Seat(3), card(Rank::Seven, Suit::Clubs)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );
        // Control: last to act, but the trick already carries a
        // heart shed by a void seat, so winning collects a point;
        // duck with the nine instead.
        v.played = Vec::new();
        v.trick = vec![
            (Seat(2), card(Rank::Queen, Suit::Clubs)),
            (Seat(3), card(Rank::King, Suit::Hearts)),
            (Seat(4), card(Rank::Four, Suit::Clubs)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );
    }

    #[test]
    fn effectively_last_on_a_point_free_trick_sheds_the_highest_winner_when_the_void_cannot_shed_a_point()
     {
        // Seat 3 led the queen of clubs, seat 4 followed low, and
        // seat 2, still to act behind this seat, is known void in
        // clubs, spades, and hearts: it shed a diamond on each lead.
        // Nobody behind can overtake, and seat 2 can hold neither
        // the queen of spades nor a heart, so its shed onto a
        // winning king of clubs can only be a non-point card. Shed
        // the king, as if last to act, instead of ducking with the
        // nine and keeping a card that may have to win a later
        // trick carrying points.
        let club_void = vec![
            (Seat(3), card(Rank::Three, Suit::Clubs)),
            (Seat(4), card(Rank::Four, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
        ];
        let spade_void = vec![
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), card(Rank::Three, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
        ];
        let heart_void = vec![
            (Seat(3), card(Rank::Two, Suit::Hearts)),
            (Seat(4), card(Rank::Three, Suit::Hearts)),
            (Seat(1), card(Rank::Four, Suit::Hearts)),
            (Seat(2), card(Rank::Six, Suit::Diamonds)),
        ];
        let mut v = view(vec![
            card(Rank::King, Suit::Clubs),
            card(Rank::Nine, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
        ]);
        v.trick = vec![
            (Seat(3), card(Rank::Queen, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
        ];
        v.played = [club_void.clone(), spade_void.clone(), heart_void.clone()].concat();
        let legal = plays(&[card(Rank::King, Suit::Clubs), card(Rank::Nine, Suit::Clubs)]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Clubs)))
        );
        // Control: seat 2 is not known void in spades, so it could
        // hold the queen and shed her onto the king; duck with the
        // nine as before.
        v.played = [club_void.clone(), heart_void.clone()].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );
        // Control: seat 2 is not known void in hearts, so it could
        // hold and shed an unseen heart even though it cannot hold
        // the queen; duck with the nine as before.
        v.played = [club_void.clone(), spade_void.clone()].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );
        // Control: seat 2 is not known void in clubs, so this seat
        // is not effectively last and a seat behind could still
        // overtake; duck with the nine as before.
        v.played = [spade_void.clone(), heart_void.clone()].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );

        // The same for the ace of spades while the queen is out:
        // seat 2 behind is known void in spades, so the queen
        // cannot be behind, and known void in hearts, so it cannot
        // shed a heart onto the ace either. Shed the ace instead
        // of ducking with the nine under the jack.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Spades),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
        ]);
        v.trick = vec![
            (Seat(3), card(Rank::Jack, Suit::Spades)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
        ];
        v.played = [spade_void.clone(), heart_void].concat();
        let legal = plays(&[
            card(Rank::Ace, Suit::Spades),
            card(Rank::Nine, Suit::Spades),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
        // Control: seat 2 is not known void in hearts, so it could
        // shed a heart onto the ace; duck with the nine as before.
        v.played = spade_void;
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Spades)))
        );
    }

    #[test]
    fn shooting_follow_wins_with_the_lowest_guaranteed_winner() {
        // This seat has taken every point so far (10) and is
        // shooting. The jack of clubs is winning and the ace of
        // clubs has been seen, so both the queen and the king are
        // guaranteed to hold: win with the queen and preserve the
        // king as a master for a later trick.
        let mut v = view(vec![
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
        ]);
        v.taken_points = [10, 0, 0, 0];
        v.trick = vec![(Seat(4), card(Rank::Jack, Suit::Clubs))];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Clubs)),
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Ace, Suit::Clubs)),
            (Seat(3), card(Rank::Seven, Suit::Clubs)),
        ];
        let legal = plays(&[
            card(Rank::Queen, Suit::Clubs),
            card(Rank::King, Suit::Clubs),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // Control: the ace is unseen, so neither winner is
        // guaranteed and the highest winner plays instead.
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Clubs)))
        );
        // Control: last to act, nobody behind can overtake even
        // with the ace unseen, so the lowest winner plays again.
        v.trick = vec![
            (Seat(2), card(Rank::Jack, Suit::Clubs)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // Effectively last counts too: seats 2 and 3 behind are
        // known void in clubs, so neither can overtake the queen
        // even though the ace is unseen. The heart they shed in
        // that completed trick was taken by this seat, keeping
        // every point so far on this seat.
        v.trick = vec![(Seat(4), card(Rank::Jack, Suit::Clubs))];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
            (Seat(3), card(Rank::Seven, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // A guaranteed winner outranks a lower gamble: holding the
        // queen and ace of clubs with the king unseen, the ace is
        // the only winner nobody behind can overtake.
        v.played = Vec::new();
        v.hand = vec![
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
        ];
        let legal = plays(&[card(Rank::Queen, Suit::Clubs), card(Rank::Ace, Suit::Clubs)]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
    }

    #[test]
    fn sheds_the_highest_winner_when_no_winner_can_be_overtaken_on_a_point_trick() {
        // Seat 4 led the ten of hearts and seats 2 and 3 are still to
        // act behind this seat, but the ace of hearts has been seen,
        // so both the queen and the king are guaranteed to hold:
        // nobody behind can overtake either winner and take the
        // point instead. The points are this seat's either way, so
        // shed the king rather than winning low in hope of an
        // overtake that cannot come.
        let mut v = view(vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
        ]);
        v.taken_points = [0, 4, 0, 0];
        v.trick = vec![(Seat(4), card(Rank::Ten, Suit::Hearts))];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Hearts)),
            (Seat(1), card(Rank::Six, Suit::Hearts)),
            (Seat(2), card(Rank::Ace, Suit::Hearts)),
            (Seat(3), card(Rank::Seven, Suit::Hearts)),
        ];
        let legal = plays(&[
            card(Rank::Queen, Suit::Hearts),
            card(Rank::King, Suit::Hearts),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Control: the ace is unseen, so a seat behind could still
        // overtake the queen and take the point; the lowest winner
        // plays in hope of being overtaken, as usual.
        v.taken_points = [0; 4];
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Hearts)))
        );
        // Control: holding the queen and ace with the king unseen,
        // the queen is a gamble the king behind could overtake,
        // while the ace is guaranteed to collect the point. The
        // gamble is preferred over the guaranteed winner.
        v.hand = vec![
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
        ];
        let legal = plays(&[
            card(Rank::Queen, Suit::Hearts),
            card(Rank::Ace, Suit::Hearts),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Hearts)))
        );
    }

    #[test]
    fn forced_point_discard_to_a_moon_threat_sheds_the_cheapest_point() {
        // Seat 2 has taken every point so far (10) and is winning
        // this trick; this seat is void in diamonds and holds only
        // points, so a shed onto the threat is forced. Give it the
        // highest heart, never the queen's 13 points.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::King, Suit::Hearts),
            card(Rank::Two, Suit::Hearts),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![(Seat(2), card(Rank::Ace, Suit::Diamonds))];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Same when the threat is still to act behind and could
        // overtake the current winner to collect the shed.
        v.trick = vec![
            (Seat(4), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Control: a non-point discard still beats every point, so
        // the cheap heart stays in hand when one is held.
        v.hand = vec![
            QUEEN_OF_SPADES,
            card(Rank::King, Suit::Hearts),
            card(Rank::Nine, Suit::Clubs),
        ];
        v.trick = vec![(Seat(2), card(Rank::Ace, Suit::Diamonds))];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Clubs)))
        );
        // Control: without the threat, the queen sheds first as
        // usual onto another seat's trick.
        v.taken_points = [0, 10, 1, 0];
        v.hand = vec![
            QUEEN_OF_SPADES,
            card(Rank::King, Suit::Hearts),
            card(Rank::Two, Suit::Hearts),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn lead_does_not_lead_a_side_suit_master_into_a_known_void() {
        // Seat 2 is known void in clubs: it shed a diamond on a club
        // lead. Leading the ace of clubs wins the trick for certain,
        // so seat 2 sheds the queen of spades or a heart onto it and
        // this seat collects the points. Lead the low heart instead,
        // even while the queen is still out.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ]);
        v.played = vec![
            (Seat(3), card(Rank::Three, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Seven, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // Same once the queen has fallen: unseen hearts are still
        // points seat 2 can shed onto the certain winner.
        v.played.extend([
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), card(Rank::Three, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
            (Seat(2), QUEEN_OF_SPADES),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // Control: no point is outstanding — the queen and every
        // other heart have been seen — so seat 2 can shed only a
        // non-point card and the ace leads as before.
        for rank in Rank::ALL {
            if rank != Rank::Two {
                v.played.push((Seat(2), card(rank, Suit::Hearts)));
            }
        }
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: nobody is known void in clubs, so the ace leads
        // as before even while the queen is out.
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
    }

    #[test]
    fn lead_does_not_lead_a_spade_master_into_a_known_void() {
        // Seat 2 is known void in spades: it shed a diamond on a
        // spade lead. The queen has fallen, so the ace of spades is
        // a guaranteed master; leading it wins the trick for
        // certain and seat 2 sheds a heart onto it. Lead the low
        // heart instead while unseen hearts are still outstanding.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Spades),
            card(Rank::Two, Suit::Hearts),
        ]);
        v.played = vec![
            (Seat(3), card(Rank::Three, Suit::Spades)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Seven, Suit::Spades)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Four, Suit::Clubs)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // Control: no point is outstanding — every other heart has
        // been seen — so seat 2 can shed only a non-point card and
        // the ace leads as before.
        for rank in Rank::ALL {
            if rank != Rank::Two {
                v.played.push((Seat(2), card(rank, Suit::Hearts)));
            }
        }
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
        // Control: nobody is known void in spades, so the ace leads
        // as before even while hearts are outstanding.
        v.played = vec![
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Four, Suit::Spades)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
    }

    #[test]
    fn follow_does_not_win_with_a_master_into_a_known_void_behind() {
        // Seat 4 led the ten of clubs and seat 2, still to act, is
        // known void in clubs: it shed a diamond on a club lead.
        // Winning with the ace of clubs wins the trick for certain,
        // so seat 2 sheds the queen of spades or a heart onto it
        // and this seat collects the points. Win with the queen of
        // clubs instead: the unseen king may sit with seat 3, who
        // would overtake and collect the shed.
        let mut v = view(vec![
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
        ]);
        v.trick = vec![(Seat(4), card(Rank::Ten, Suit::Clubs))];
        v.played = vec![
            (Seat(3), card(Rank::Three, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Seven, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
        ];
        let legal = plays(&[card(Rank::Queen, Suit::Clubs), card(Rank::Ace, Suit::Clubs)]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // Control: nobody behind is known void in clubs, so the ace
        // sheds as the highest winner as before.
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: both seats behind are known void in clubs, so
        // nobody can overtake the queen either and this seat
        // collects any shed either way; the ace sheds as before.
        v.played = vec![
            (Seat(3), card(Rank::Three, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Seven, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
            (Seat(4), card(Rank::Two, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Eight, Suit::Diamonds)),
            (Seat(3), card(Rank::Nine, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: no point is outstanding — the queen and every
        // heart have been seen — so seat 2 can shed only a
        // non-point card and the ace sheds as before.
        v.played = vec![
            (Seat(3), card(Rank::Three, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Seven, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
        ];
        v.played.push((Seat(2), QUEEN_OF_SPADES));
        for rank in Rank::ALL {
            v.played.push((Seat(2), card(rank, Suit::Hearts)));
        }
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
    }

    #[test]
    fn follow_master_into_a_void_that_cannot_shed_a_point_sheds() {
        // Seat 4 led the ten of clubs and seat 2, still to act, is
        // known void in clubs, spades, and hearts: it shed a
        // diamond on each lead. The queen is still out and hearts
        // are unseen, but seat 2 can hold neither, so its shed
        // onto a winning ace of clubs can only be a non-point
        // card. The ace sheds as the highest winner instead of
        // gambling on the queen of clubs and keeping the master
        // for a later trick that may carry points.
        let club_void = vec![
            (Seat(3), card(Rank::Three, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Seven, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
        ];
        let spade_void = vec![
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), card(Rank::Three, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
        ];
        let heart_void = vec![
            (Seat(3), card(Rank::Two, Suit::Hearts)),
            (Seat(4), card(Rank::Three, Suit::Hearts)),
            (Seat(1), card(Rank::Four, Suit::Hearts)),
            (Seat(2), card(Rank::Six, Suit::Diamonds)),
        ];
        let mut v = view(vec![
            card(Rank::Queen, Suit::Clubs),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Nine, Suit::Diamonds),
        ]);
        v.trick = vec![(Seat(4), card(Rank::Ten, Suit::Clubs))];
        v.played = [club_void.clone(), spade_void.clone(), heart_void.clone()].concat();
        let legal = plays(&[card(Rank::Queen, Suit::Clubs), card(Rank::Ace, Suit::Clubs)]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: seat 2 is not known void in spades, so it could
        // hold the queen and shed her onto the ace; the queen of
        // clubs gambles as before.
        v.played = [club_void.clone(), heart_void.clone()].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // Control: seat 2 is not known void in hearts, so it could
        // hold and shed an unseen heart even though it cannot hold
        // the queen; the queen of clubs gambles as before.
        v.played = [club_void, spade_void].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
    }

    #[test]
    fn lead_into_a_void_that_cannot_shed_a_point_leads() {
        // Seat 2 is known void in clubs, spades, and hearts: it
        // shed a diamond on each lead. The queen is still out and
        // hearts are unseen, but seat 2 can hold neither, so its
        // shed onto a led ace of clubs can only be a non-point
        // card. The ace leads instead of the low heart a master
        // into a point-shedding void would give way to.
        let club_void = vec![
            (Seat(3), card(Rank::Three, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Seven, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
        ];
        let spade_void = vec![
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), card(Rank::Three, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
        ];
        let heart_void = vec![
            (Seat(3), card(Rank::Two, Suit::Hearts)),
            (Seat(4), card(Rank::Three, Suit::Hearts)),
            (Seat(1), card(Rank::Four, Suit::Hearts)),
            (Seat(2), card(Rank::Six, Suit::Diamonds)),
        ];
        let mut v = view(vec![
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ]);
        v.played = [club_void.clone(), spade_void.clone(), heart_void.clone()].concat();
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: seat 2 is not known void in spades, so it could
        // hold the queen and shed her onto the ace; the low heart
        // leads as before.
        v.played = [club_void.clone(), heart_void.clone()].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // Control: seat 2 is not known void in hearts, so it could
        // hold and shed an unseen heart even though it cannot hold
        // the queen; the low heart leads as before.
        v.played = [club_void, spade_void].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );

        // The same for a spade master once the queen has fallen:
        // seat 2 is known void in spades and hearts, so it can
        // shed only a non-point card onto a led ace of spades
        // even while unseen hearts are outstanding.
        let queen_seen = vec![
            (Seat(3), card(Rank::Eight, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Nine, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
        ];
        let mut v = view(vec![
            card(Rank::Ace, Suit::Spades),
            card(Rank::Two, Suit::Hearts),
        ]);
        v.played = [
            vec![
                (Seat(3), card(Rank::Two, Suit::Spades)),
                (Seat(4), card(Rank::Three, Suit::Spades)),
                (Seat(1), card(Rank::Four, Suit::Spades)),
                (Seat(2), card(Rank::Five, Suit::Diamonds)),
            ],
            heart_void.clone(),
            queen_seen,
        ]
        .concat();
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
        // Control: while the queen is still out the ace stays
        // guarded even though seat 2 cannot shed her — a follower
        // holding her could drop her on the certain winner.
        v.played.truncate(8);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );

        // And for a suit every other seat is known void in: each
        // void seat is also known void in spades and hearts, so
        // nobody can shed a point onto the low club that wins by
        // voids, and it leads instead of the low heart.
        let all_club_void = vec![
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
            (Seat(4), card(Rank::Four, Suit::Diamonds)),
        ];
        let all_spade_void = vec![
            (Seat(1), card(Rank::Five, Suit::Spades)),
            (Seat(2), card(Rank::Six, Suit::Diamonds)),
            (Seat(3), card(Rank::Seven, Suit::Diamonds)),
            (Seat(4), card(Rank::Eight, Suit::Diamonds)),
        ];
        let all_heart_void = vec![
            (Seat(1), card(Rank::Five, Suit::Hearts)),
            (Seat(2), card(Rank::Nine, Suit::Diamonds)),
            (Seat(3), card(Rank::Ten, Suit::Diamonds)),
            (Seat(4), card(Rank::Jack, Suit::Diamonds)),
        ];
        let mut v = view(vec![
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ]);
        v.played = [
            all_club_void.clone(),
            all_spade_void.clone(),
            all_heart_void.clone(),
        ]
        .concat();
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Clubs)))
        );
        // Control: the void seats are not known void in spades,
        // so one could shed the queen onto the certain winner;
        // the low heart leads as before. Seat 4 follows hearts
        // here so the heart lead is not itself an all-void lead.
        v.played = [
            all_club_void.clone(),
            vec![
                (Seat(1), card(Rank::Five, Suit::Hearts)),
                (Seat(2), card(Rank::Nine, Suit::Diamonds)),
                (Seat(3), card(Rank::Ten, Suit::Diamonds)),
                (Seat(4), card(Rank::Six, Suit::Hearts)),
            ],
        ]
        .concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // Control: the void seats are not known void in hearts,
        // so one could shed an unseen heart; the low heart leads
        // as before.
        v.played = [all_club_void, all_spade_void].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
    }

    #[test]
    fn lead_stops_flushing_spades_once_the_ace_and_king_are_seen() {
        // Holding the queen with three low spades of protection, a
        // low spade lead flushes the ace and king so she can fall
        // safely later. Once both have been seen she is the master
        // spade: there is nothing left to flush, and each spade
        // lead only strips her own protection, bringing closer the
        // trick she must win herself. Lead the low club instead,
        // keeping the protection until a void lets her be shed.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Two, Suit::Spades),
            card(Rank::Three, Suit::Spades),
            card(Rank::Four, Suit::Spades),
            card(Rank::Five, Suit::Clubs),
        ]);
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Spades)))
        );
        // Only the ace seen: the king is still out there to flush,
        // so the low spade still leads.
        v.played = vec![
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Six, Suit::Spades)),
            (Seat(4), card(Rank::Seven, Suit::Spades)),
            (Seat(1), card(Rank::Eight, Suit::Spades)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Spades)))
        );
        // Both seen: the flush is over and the low club leads.
        v.played.extend([
            (Seat(2), card(Rank::King, Suit::Spades)),
            (Seat(3), card(Rank::Nine, Suit::Spades)),
            (Seat(4), card(Rank::Ten, Suit::Spades)),
            (Seat(1), card(Rank::Jack, Suit::Spades)),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Five, Suit::Clubs)))
        );
    }

    #[test]
    fn lead_does_not_lead_a_suit_every_other_seat_is_known_void_in() {
        // Every other seat is known void in hearts: each shed a
        // diamond on a heart lead. Nobody can follow a heart lead,
        // so even the two wins the trick for certain and all three
        // void seats shed points onto it — the queen, while she is
        // still out. Lead the ace of spades instead, risky as it is
        // while the queen is out: at least the queen may duck under
        // it behind a low spade.
        let mut v = view(vec![
            card(Rank::Two, Suit::Hearts),
            card(Rank::Ace, Suit::Spades),
        ]);
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
            (Seat(4), card(Rank::Four, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
        // Control: only seat 2 is known void in hearts, so a seat
        // behind can still follow and overtake the two; the low
        // heart leads as before.
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
            (Seat(3), card(Rank::Six, Suit::Hearts)),
            (Seat(4), card(Rank::Seven, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // The same certain winner by voids in a side suit: every
        // other seat is known void in clubs, so the low club wins
        // for certain and collects every shed; lead the low heart
        // instead, even while the queen is still out.
        let mut v = view(vec![
            card(Rank::Two, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ]);
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
            (Seat(4), card(Rank::Four, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // Control: no point is outstanding — the queen and every
        // other heart have been seen — so the void seats can shed
        // only non-point cards and the ace of clubs leads as before.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Two, Suit::Hearts),
        ]);
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
            (Seat(4), card(Rank::Four, Suit::Diamonds)),
            (Seat(2), QUEEN_OF_SPADES),
        ];
        for rank in Rank::ALL {
            if rank != Rank::Two {
                v.played.push((Seat(2), card(rank, Suit::Hearts)));
            }
        }
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
    }

    #[test]
    fn overtakes_a_moon_threats_point_free_winner_when_a_void_behind_would_feed_it() {
        // Seat 2 has taken every point so far (10) and is winning
        // this point-free trick with the ten of diamonds. Seat 3,
        // still to act, is known void in diamonds: it shed a club
        // on a diamond lead. Ducking with the nine lets seat 3 shed
        // the queen of spades or a heart onto seat 2 and feed the
        // shot, so overtake with the lowest winner instead: the
        // shed then lands on this seat, or on seat 4 if it
        // overtakes in turn, and either stops the shot.
        let mut v = view(vec![
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Ace, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![(Seat(2), card(Rank::Ten, Suit::Diamonds))];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Diamonds)))
        );
        // Control: nobody behind is known void in diamonds, so no
        // shed is coming and the nine ducks under as usual.
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
        // Control: seat 3 is known void but there is no moon
        // threat, so the shed feeding seat 2 is seat 2's problem
        // and the nine ducks under as usual.
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
        ];
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
        // Control: no point is outstanding — the queen and every
        // heart have been seen — so seat 3 can shed only a
        // non-point card onto the threat and the nine ducks under
        // as usual.
        v.taken_points = [0, 10, 0, 0];
        v.played.push((Seat(3), QUEEN_OF_SPADES));
        for rank in Rank::ALL {
            v.played.push((Seat(3), card(rank, Suit::Hearts)));
        }
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
        // Both seats behind are known void in diamonds, so nobody
        // can overtake the jack either and this seat collects any
        // shed either way; the ace sheds as the highest winner.
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
            (Seat(1), card(Rank::Eight, Suit::Diamonds)),
            (Seat(2), card(Rank::Three, Suit::Diamonds)),
            (Seat(3), card(Rank::Five, Suit::Clubs)),
            (Seat(4), card(Rank::Nine, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Diamonds)))
        );
    }

    #[test]
    fn wins_a_point_free_trick_the_moon_threat_behind_could_overtake() {
        // Seat 2 has taken every point so far (10) and is still to
        // act behind this seat on a point-free trick seat 4 is
        // winning with the ten of diamonds. The jack of diamonds is
        // unseen, so seat 2 could overtake the ten; seat 3, also
        // still to act, is known void in diamonds — it shed a club
        // on a diamond lead — and would shed the queen of spades or
        // a heart onto seat 2 if seat 2 wins, feeding the shot.
        // Ducking with the nine lets that happen, so win instead
        // with the lowest guaranteed winner: every diamond above
        // the queen is in this hand, so seat 2 cannot overtake her
        // and seat 3's shed lands here, stopping the shot.
        let mut v = view(vec![
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::King, Suit::Diamonds),
            card(Rank::Ace, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![(Seat(4), card(Rank::Ten, Suit::Diamonds))];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Diamonds)))
        );
        // Control: nobody behind is known void in diamonds, so no
        // shed is coming even if the threat overtakes, and the
        // nine ducks under as usual.
        v.played = Vec::new();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
        // Control: seat 3 is known void but there is no moon
        // threat, so the shed landing on whoever wins is their
        // problem and the nine ducks under as usual.
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
        ];
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
        // Control: no point is outstanding — the queen and every
        // heart have been seen — so seat 3 can shed only a
        // non-point card onto the threat and the nine ducks under
        // as usual.
        v.taken_points = [0, 10, 0, 0];
        v.played.push((Seat(3), QUEEN_OF_SPADES));
        for rank in Rank::ALL {
            v.played.push((Seat(3), card(rank, Suit::Hearts)));
        }
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
        // Control: the jack and king of diamonds have been seen,
        // so the threat behind cannot overtake the ten at all —
        // seat 3's shed lands on seat 4 either way and the nine
        // ducks under as usual.
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
            (Seat(4), card(Rank::Two, Suit::Hearts)),
            (Seat(1), card(Rank::Jack, Suit::Diamonds)),
            (Seat(2), card(Rank::Three, Suit::Hearts)),
            (Seat(3), card(Rank::King, Suit::Diamonds)),
        ];
        v.hand = vec![
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::Ace, Suit::Diamonds),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
        // No guaranteed winner held: the ace of diamonds is
        // unseen, so the threat could overtake the king just as
        // it could overtake the ten, and seat 3's shed would land
        // on the threat either way. The gamble ranks below
        // ducking, so the two ducks under and the king is kept.
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
        ];
        v.hand = vec![
            card(Rank::Two, Suit::Diamonds),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::King, Suit::Diamonds),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Diamonds)))
        );
    }

    #[test]
    fn void_behind_that_cannot_shed_a_point_does_not_force_a_moon_stop() {
        // Seat 2 has taken every point so far (10) and is winning
        // this point-free trick with the ten of diamonds. Seat 3,
        // still to act, is known void in diamonds and in spades
        // (it shed a club on each lead), and every heart has been
        // seen. The queen is still out, but seat 3 cannot hold
        // her and holds no heart, so its shed onto the threat can
        // only be a non-point card: no overtake is needed to stop
        // a shed that cannot feed the shot, and the nine ducks
        // under as usual.
        let diamond_void = vec![
            (Seat(4), card(Rank::Two, Suit::Diamonds)),
            (Seat(1), card(Rank::Six, Suit::Diamonds)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
            (Seat(3), card(Rank::Four, Suit::Clubs)),
        ];
        let spade_void = vec![
            (Seat(4), card(Rank::Two, Suit::Spades)),
            (Seat(1), card(Rank::Three, Suit::Spades)),
            (Seat(2), card(Rank::Four, Suit::Spades)),
            (Seat(3), card(Rank::Five, Suit::Clubs)),
        ];
        let hearts_seen: Vec<(Seat, Card)> = Rank::ALL
            .iter()
            .map(|rank| (Seat(3), card(*rank, Suit::Hearts)))
            .collect();
        let mut v = view(vec![
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Jack, Suit::Diamonds),
            card(Rank::Ace, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.trick = vec![(Seat(2), card(Rank::Ten, Suit::Diamonds))];
        v.played = [
            diamond_void.clone(),
            spade_void.clone(),
            hearts_seen.clone(),
        ]
        .concat();
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
        // Control: seat 3 is not known void in spades, so it
        // could hold the queen and shed her onto the threat; the
        // jack overtakes as before.
        v.played = [diamond_void.clone(), hearts_seen.clone()].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Diamonds)))
        );
        // Control: one heart is unseen, so seat 3 could hold and
        // shed it even though it cannot hold the queen; the jack
        // overtakes as before.
        v.played = [
            diamond_void.clone(),
            spade_void.clone(),
            hearts_seen[..12].to_vec(),
        ]
        .concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Diamonds)))
        );
        // The same void behind a threat still to act: seat 4 is
        // winning with the ten of diamonds, the threat (seat 2)
        // could overtake with the unseen jack, and seat 3's shed
        // cannot be a point, so the nine ducks instead of winning
        // with the lowest guaranteed winner.
        v.hand = vec![
            card(Rank::Nine, Suit::Diamonds),
            card(Rank::Queen, Suit::Diamonds),
            card(Rank::King, Suit::Diamonds),
            card(Rank::Ace, Suit::Diamonds),
        ];
        v.trick = vec![(Seat(4), card(Rank::Ten, Suit::Diamonds))];
        v.played = [diamond_void, spade_void, hearts_seen].concat();
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Nine, Suit::Diamonds)))
        );
    }

    #[test]
    fn lead_never_leads_the_queen_of_spades() {
        // Short spades holding the queen, with only a high heart
        // beside her: the queen and the low spade used to tie, and
        // legal order could put the queen first. Leading her
        // collects her own 13 points — the ace and king holders
        // duck under her rather than overtake and collect her —
        // so the low spade leads instead.
        let v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Three, Suit::Spades),
            card(Rank::Ace, Suit::Hearts),
        ]);
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Spades)))
        );
        // Once the ace and king have both been seen she is the
        // master spade and a queen lead wins her 13 points for
        // certain, so even the ace of hearts leads before her.
        let mut v = view(vec![QUEEN_OF_SPADES, card(Rank::Ace, Suit::Hearts)]);
        v.played = vec![
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::King, Suit::Spades)),
            (Seat(4), card(Rank::Six, Suit::Spades)),
            (Seat(1), card(Rank::Seven, Suit::Spades)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
        // Forced: she is the only legal lead, so she still leads.
        let legal = plays(&[QUEEN_OF_SPADES]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn lead_master_heart_to_stop_a_moon_threat() {
        // Seat 2 has taken every point so far (10). The ace of
        // hearts is a guaranteed master, so leading it wins the
        // trick for certain and this seat takes a point itself,
        // stopping the shot; the usual low club lead is point-free
        // and lets the shot continue.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
        ]);
        v.taken_points = [0, 10, 0, 0];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
        // Control: no moon threat, so the low club leads as usual
        // and the ace of hearts stays in hand.
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // Control: the king of hearts is no master while the ace
        // is unseen — the threat may hold it and overtake to
        // collect the point — so the low club still leads.
        v.taken_points = [0, 10, 0, 0];
        v.hand[0] = card(Rank::King, Suit::Hearts);
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // Once the ace has been seen the king is the master heart
        // and leads to stop the shot.
        v.played = vec![
            (Seat(2), card(Rank::Ace, Suit::Hearts)),
            (Seat(3), card(Rank::Six, Suit::Hearts)),
            (Seat(4), card(Rank::Seven, Suit::Hearts)),
            (Seat(1), card(Rank::Eight, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Control: seat 3 is known void in hearts — it shed a
        // diamond on the threat's ace-of-hearts trick — so it
        // could shed the queen onto a master heart lead this seat
        // wins for certain; the low club leads instead.
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Hearts)),
            (Seat(2), card(Rank::Ace, Suit::Hearts)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
            (Seat(4), card(Rank::Six, Suit::Hearts)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // But once the queen has been seen — dropped on the
        // threat's ace of spades — the void seat cannot shed her
        // onto the master heart lead, only a heart, so the king
        // leads into the void and stops the shot.
        v.taken_points = [0, 23, 0, 0];
        v.played.extend([
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
    }

    #[test]
    fn lead_master_heart_into_a_void_that_cannot_shed_the_queen() {
        // Seat 2 has taken every point so far (10) and the queen
        // of spades is still out. Seat 3 is known void in hearts
        // — it shed a diamond on the threat's ace-of-hearts trick
        // — but it is also known void in spades, shedding a
        // diamond on a spade trick, so it cannot hold the queen
        // and cannot shed her onto a master heart lead. Followers
        // must follow hearts, so nobody can drop her on the
        // trick: the king of hearts, a guaranteed master once
        // the ace has been seen, wins for certain, this seat
        // takes the led point, and the shot stops instead of
        // continuing on the point-free low club lead.
        let mut v = view(vec![
            card(Rank::King, Suit::Hearts),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(2), card(Rank::Ace, Suit::Hearts)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
            (Seat(4), card(Rank::Six, Suit::Hearts)),
            (Seat(1), card(Rank::Eight, Suit::Hearts)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Control: without the spade-void evidence seat 3 could
        // hold the queen and shed her onto the certain winner,
        // so the low club leads instead.
        v.played.truncate(4);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // Control: seat 4 is also known void in hearts but not
        // in spades, so it could shed the queen even though
        // seat 3 cannot; the low club still leads.
        v.played = vec![
            (Seat(2), card(Rank::Ace, Suit::Hearts)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
            (Seat(4), card(Rank::Two, Suit::Clubs)),
            (Seat(1), card(Rank::Eight, Suit::Hearts)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // Control: no moon threat, so the low club leads as
        // usual and the king of hearts stays in hand.
        v.played[2] = (Seat(4), card(Rank::Six, Suit::Hearts));
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
    }

    #[test]
    fn lead_master_heart_into_a_threats_heart_void_to_stop_a_moon_threat() {
        // Seat 2 has taken every point so far (10), the queen of
        // spades is still out, and seat 2 itself is known void in
        // hearts — it shed a diamond on a heart trick — without
        // being known void in spades. That void does not block a
        // master heart lead: the threat sheds no point onto
        // another seat's trick, since shedding the queen would
        // stop its own shot, and the other seats must follow
        // hearts. So the king of hearts, a guaranteed master
        // once the ace has been seen, leads, wins for certain,
        // and this seat takes the led point instead of letting
        // the shot continue on the point-free low club lead.
        let mut v = view(vec![
            card(Rank::King, Suit::Hearts),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(3), card(Rank::Ace, Suit::Hearts)),
            (Seat(4), card(Rank::Six, Suit::Hearts)),
            (Seat(1), card(Rank::Eight, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Control: seat 3 is also known void in hearts and not
        // in spades, so a non-threat discarder could hold the
        // queen and shed her onto the certain winner; the low
        // club leads instead.
        v.played = vec![
            (Seat(4), card(Rank::Ace, Suit::Hearts)),
            (Seat(1), card(Rank::Eight, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // But once seat 3 is also known void in spades it cannot
        // hold the queen, so only the threat's own heart void
        // remains and the king leads again.
        v.played.extend([
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Four, Suit::Diamonds)),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Hearts)))
        );
        // Control: no moon threat, so the low club leads as
        // usual and the king of hearts stays in hand.
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
    }

    #[test]
    fn lead_a_low_heart_into_a_threats_heart_void_to_stop_a_moon_threat() {
        // Seat 2 has taken every point so far (10), the queen of
        // spades is still out, and seat 2 itself is known void in
        // hearts — it shed a diamond on a heart trick. No master
        // is needed to stop the shot then: seat 2 cannot follow a
        // led heart, so it cannot win the trick, and the led
        // point lands on a non-threat seat whoever wins it. The
        // three of hearts is no master — the king is unseen —
        // but it leads over the point-free low club, which would
        // let the shot continue. The other seats must follow
        // hearts, so nobody can shed the queen onto the trick.
        let mut v = view(vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(3), card(Rank::Ace, Suit::Hearts)),
            (Seat(4), card(Rank::Six, Suit::Hearts)),
            (Seat(1), card(Rank::Eight, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Hearts)))
        );
        // Control: no moon threat, so the low club leads as usual
        // and the heart stays in hand.
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // Control: the threat is not known void in hearts — it
        // followed the heart trick — so it may hold the king and
        // overtake a led heart to collect the point; the low
        // club still leads.
        v.taken_points = [0, 10, 0, 0];
        v.played[3] = (Seat(2), card(Rank::Nine, Suit::Hearts));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // Control: seat 3 is also known void in hearts and not in
        // spades, so a non-threat discarder could hold the queen
        // and shed her onto a trick this seat might win; the low
        // club leads instead.
        v.played = vec![
            (Seat(4), card(Rank::Ace, Suit::Hearts)),
            (Seat(1), card(Rank::Eight, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Clubs)))
        );
        // But once seat 3 is also known void in spades it cannot
        // hold the queen, so the low heart leads again.
        v.played.extend([
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Four, Suit::Diamonds)),
        ]);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Hearts)))
        );
        // Among hearts the lowest leads, preserving a master
        // heart for later: the two leads over the ace, giving a
        // follower the best chance to collect the point instead
        // of this seat collecting it for certain with the ace.
        v.hand = vec![
            card(Rank::Two, Suit::Hearts),
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Three, Suit::Clubs),
        ];
        v.played = vec![
            (Seat(3), card(Rank::King, Suit::Hearts)),
            (Seat(4), card(Rank::Six, Suit::Hearts)),
            (Seat(1), card(Rank::Eight, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // Every other seat known void in hearts does not revive
        // the all-void guard for this lead, even with no unseen
        // heart left for a void seat to shed: the led point
        // itself stops the shot, and with both non-threat void
        // seats also known void in spades nobody can shed the
        // queen, still out, onto the certain winner.
        v.hand = vec![
            card(Rank::Three, Suit::Hearts),
            card(Rank::Three, Suit::Clubs),
            card(Rank::Four, Suit::Clubs),
        ];
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Hearts)),
            (Seat(2), card(Rank::Two, Suit::Diamonds)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
            (Seat(4), card(Rank::Four, Suit::Diamonds)),
            (Seat(1), card(Rank::Five, Suit::Spades)),
            (Seat(2), card(Rank::Six, Suit::Spades)),
            (Seat(3), card(Rank::Seven, Suit::Diamonds)),
            (Seat(4), card(Rank::Eight, Suit::Diamonds)),
        ];
        v.played.extend(
            Rank::ALL
                .iter()
                .map(|rank| (Seat(2), card(*rank, Suit::Hearts))),
        );
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Hearts)))
        );
    }

    #[test]
    fn lead_master_into_a_void_to_stop_a_moon_threat_once_the_queen_is_gone() {
        // Seat 2 has taken every point so far (23, the queen
        // included) and seat 3 is known void in clubs — it shed a
        // diamond on a club trick. The ace of clubs is a
        // guaranteed master, so leading it wins the trick for
        // certain and seat 3 can shed only a heart onto it,
        // stopping the shot; the usual low diamond lead is
        // point-free and lets the shot continue. The queen has
        // been seen, dropped on the threat's ace of spades, so
        // no void seat can shed her 13 points instead.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 23, 0, 0];
        v.played = vec![
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Eight, Suit::Clubs)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: the queen is still out, so the void seat could
        // shed her onto the master lead; the low diamond leads.
        v.played.truncate(4);
        v.taken_points = [0, 10, 0, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // But with the queen held here she is no longer out
        // either, so the master club leads into the void again.
        v.hand.push(QUEEN_OF_SPADES);
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        v.hand.pop();
        // Control: no moon threat, so the master-into-a-void
        // guard stands and the low diamond leads as usual.
        v.played.extend([
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ]);
        v.taken_points = [0, 23, 1, 0];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // Control: the only seat known void in clubs is the
        // threat itself, which sheds no point onto another
        // seat's trick, so the low diamond still leads.
        v.taken_points = [0, 23, 0, 0];
        v.played[2] = (Seat(2), card(Rank::Two, Suit::Diamonds));
        v.played[3] = (Seat(3), card(Rank::Eight, Suit::Clubs));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        v.played[2] = (Seat(2), card(Rank::Eight, Suit::Clubs));
        v.played[3] = (Seat(3), card(Rank::Two, Suit::Diamonds));
        // A master heart still leads ahead of the master club:
        // it takes its point for certain, where the club only
        // hopes the void seat sheds one.
        v.hand.push(card(Rank::Ace, Suit::Hearts));
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
        v.hand.pop();
        // Control: every heart has been seen, so the void seat
        // has no point left to shed and the low diamond leads.
        v.played.extend(
            Rank::ALL
                .iter()
                .map(|rank| (Seat(2), card(*rank, Suit::Hearts))),
        );
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // The same lead in spades: the ace has been seen, so the
        // king is the master spade, seat 3 is known void in
        // spades, and the queen is gone, so the king leads into
        // the void to collect a heart shed.
        let mut v = view(vec![
            card(Rank::King, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 23, 0, 0];
        v.played = vec![
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Spades)))
        );
        // Control: the queen herself, master spade once the ace
        // and king have been seen, never leads into the void:
        // she would collect her own 13 points along with any
        // heart shed, so the low diamond leads instead.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), card(Rank::King, Suit::Spades)),
            (Seat(1), card(Rank::Three, Suit::Spades)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // A master heart also leads ahead of the master club
        // when the queen is held here rather than seen: the
        // hearts branch subtracts 200 for holding her, so the
        // ace of hearts scores 332 and the floor must sit below
        // that while staying above the low diamond.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Ace, Suit::Hearts),
            QUEEN_OF_SPADES,
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Eight, Suit::Clubs)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
    }

    #[test]
    fn lead_an_all_void_suit_to_stop_a_moon_threat_once_the_queen_is_gone() {
        // Seat 2 has taken every point so far (23, the queen
        // included) and every other seat is known void in clubs —
        // each shed a diamond on a club lead. Nobody can follow a
        // club lead, so even the two wins the trick for certain
        // by voids rather than by rank, and the non-threat void
        // seats can shed only a heart onto it, stopping the shot;
        // the usual low diamond lead is point-free and lets the
        // shot continue. The queen has been seen, dropped on the
        // threat's ace of spades, so no void seat can shed her 13
        // points instead.
        let mut v = view(vec![
            card(Rank::Two, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 23, 0, 0];
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Six, Suit::Diamonds)),
            (Seat(4), card(Rank::Seven, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Clubs)))
        );
        // Control: the queen is still out, so a void seat could
        // shed her onto the all-void lead; the low diamond leads.
        v.played.truncate(4);
        v.taken_points = [0, 10, 0, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // But with the queen held here she is no longer out
        // either, so the all-void club leads again.
        v.hand.push(QUEEN_OF_SPADES);
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Clubs)))
        );
        v.hand.pop();
        // Control: no moon threat, so the all-void guard stands
        // and the low diamond leads as usual.
        v.played.extend([
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ]);
        v.taken_points = [0, 23, 1, 0];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // A non-master club led into a single known void wins
        // nothing for certain, so the low diamond still leads;
        // the same king leads once every other seat is known
        // void in clubs, and stops leading once every heart has
        // been seen and no void seat has a point left to shed.
        let mut v = view(vec![
            card(Rank::King, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 23, 0, 0];
        v.played = vec![
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Eight, Suit::Clubs)),
            (Seat(3), card(Rank::Eight, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Six, Suit::Diamonds)),
            (Seat(4), card(Rank::Seven, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::King, Suit::Clubs)))
        );
        v.played.extend(
            Rank::ALL
                .iter()
                .map(|rank| (Seat(2), card(*rank, Suit::Hearts))),
        );
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // The same lead in hearts: every other seat is known
        // void in hearts, so the two wins for certain and its
        // own point stops the shot, where the low diamond lets
        // it continue. While the queen is still out a void seat
        // could shed her onto it, and with no moon threat the
        // all-void guard stands, so the low diamond leads in
        // both controls.
        let mut v = view(vec![
            card(Rank::Two, Suit::Hearts),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 23, 0, 0];
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Hearts)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Six, Suit::Diamonds)),
            (Seat(4), card(Rank::Seven, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        v.played.truncate(4);
        v.taken_points = [0, 10, 0, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        v.played.extend([
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ]);
        v.taken_points = [0, 23, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // A master heart in the all-void suit leads too: the
        // all-void guard no longer cancels its moon-stop bonus.
        v.taken_points = [0, 23, 0, 0];
        v.hand[0] = card(Rank::Ace, Suit::Hearts);
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
        // The all-void heart also leads ahead of a master club
        // into a known void: its point is certain, where the
        // club only hopes a void seat sheds one.
        let mut v = view(vec![
            card(Rank::Two, Suit::Hearts),
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 23, 0, 0];
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Hearts)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Six, Suit::Diamonds)),
            (Seat(4), card(Rank::Seven, Suit::Diamonds)),
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Eight, Suit::Clubs)),
            (Seat(3), card(Rank::Eight, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Three, Suit::Spades)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Hearts)))
        );
        // The same lead in spades: every other seat is known
        // void in spades and the queen is gone, so the low spade
        // wins for certain and collects a heart shed.
        let mut v = view(vec![
            card(Rank::Two, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 23, 0, 0];
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Spades)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Six, Suit::Diamonds)),
            (Seat(4), card(Rank::Seven, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Spades)),
            (Seat(4), QUEEN_OF_SPADES),
            (Seat(1), card(Rank::Four, Suit::Spades)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Spades)))
        );
        // Control: the queen herself never leads the all-void
        // suit, even held here with the ace and king seen: she
        // would collect her own 13 points along with any heart
        // shed, so the low diamond leads instead.
        let mut v = view(vec![
            QUEEN_OF_SPADES,
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Spades)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Six, Suit::Diamonds)),
            (Seat(4), card(Rank::Seven, Suit::Diamonds)),
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Spades)),
            (Seat(4), card(Rank::King, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
    }

    #[test]
    fn lead_into_a_void_that_cannot_shed_the_queen_to_stop_a_moon_threat() {
        // Seat 2 has taken every point so far (10) and the queen
        // of spades is still out. Seat 3 is known void in clubs —
        // it shed a diamond on a club trick — but it is also
        // known void in spades, shedding a diamond on a spade
        // trick, so it cannot hold the queen. The ace of clubs
        // is a guaranteed master, so leading it wins the trick
        // for certain; followers must follow clubs and seat 3
        // can shed only a heart onto it, stopping the shot
        // instead of letting it continue on the point-free low
        // diamond lead.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Eight, Suit::Clubs)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: without the spade-void evidence seat 3 could
        // hold the queen and shed her onto the certain winner,
        // so the low diamond leads instead.
        v.played.truncate(4);
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // Control: seat 4 is also known void in clubs but not in
        // spades, so it could shed the queen even though seat 3
        // cannot; the low diamond still leads.
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Eight, Suit::Clubs)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
            (Seat(4), card(Rank::Six, Suit::Diamonds)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // Control: no moon threat, so the master-into-a-void
        // guard stands and the low diamond leads as usual.
        v.played = vec![
            (Seat(4), card(Rank::Five, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Eight, Suit::Clubs)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Three, Suit::Diamonds)),
        ];
        v.taken_points = [0, 10, 1, 0];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // Control: a master spade stays excluded while the
        // queen is out — seat 3 is known void in spades, but a
        // follower holding the queen could drop her on the ace,
        // so the low diamond leads instead.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Spades),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(4), card(Rank::Five, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Spades)),
            (Seat(3), card(Rank::Two, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // The same extension in an all-void suit: every other
        // seat is known void in clubs and both non-threat seats
        // are also known void in spades, so the two of clubs
        // wins for certain by voids and neither non-threat seat
        // can shed the queen onto it while she is still out.
        let mut v = view(vec![
            card(Rank::Two, Suit::Clubs),
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Four, Suit::Diamonds),
        ]);
        v.taken_points = [0, 10, 0, 0];
        v.played = vec![
            (Seat(1), card(Rank::Five, Suit::Clubs)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
            (Seat(3), card(Rank::Six, Suit::Diamonds)),
            (Seat(4), card(Rank::Seven, Suit::Diamonds)),
            (Seat(1), card(Rank::Five, Suit::Spades)),
            (Seat(2), card(Rank::Six, Suit::Spades)),
            (Seat(3), card(Rank::Eight, Suit::Diamonds)),
            (Seat(4), card(Rank::Nine, Suit::Diamonds)),
        ];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Clubs)))
        );
        // Control: seat 4 followed spades, so it could hold the
        // queen and shed her onto the all-void lead; the low
        // diamond leads instead.
        v.played[7] = (Seat(4), card(Rank::Seven, Suit::Spades));
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // Control: every heart has been seen, so no void seat
        // has a point left to shed even though the queen is
        // still out; the low diamond leads.
        v.played[7] = (Seat(4), card(Rank::Nine, Suit::Diamonds));
        v.played.extend(
            Rank::ALL
                .iter()
                .map(|rank| (Seat(2), card(*rank, Suit::Hearts))),
        );
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
    }

    #[test]
    fn discard_creates_a_void_below_the_point_sheds() {
        // Void in the led clubs, queen still out: the singleton
        // three of diamonds goes ahead of the higher jack of spades
        // from a longer suit, creating a diamond void to shed
        // points on the next diamond lead.
        let mut v = view(vec![
            card(Rank::Three, Suit::Diamonds),
            card(Rank::Nine, Suit::Spades),
            card(Rank::Jack, Suit::Spades),
        ]);
        v.trick = vec![(Seat(4), card(Rank::Five, Suit::Clubs))];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Three, Suit::Diamonds)))
        );
        // Control: with a second diamond held the three creates no
        // void, so the highest card sheds as usual.
        v.hand.push(card(Rank::Four, Suit::Diamonds));
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Spades)))
        );
        // Control: no points outstanding — queen and every heart
        // seen — a void would shed nothing, so the highest card
        // sheds instead of the singleton.
        v.hand.pop();
        v.played = Rank::ALL
            .iter()
            .map(|rank| (Seat(2), card(*rank, Suit::Hearts)))
            .chain([(Seat(3), QUEEN_OF_SPADES)])
            .collect();
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Jack, Suit::Spades)))
        );
        // The queen and a heart still shed ahead of the singleton:
        // creating a void never keeps points that can go now.
        v.played = Vec::new();
        v.hand.push(QUEEN_OF_SPADES);
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        v.hand.pop();
        v.hand.push(card(Rank::Ace, Suit::Hearts));
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
    }

    #[test]
    fn discard_does_not_end_the_match_while_another_seat_leads() {
        // Last to act and void in clubs, seat 1 would normally shed
        // the queen onto seat 2's ace. Seat 2 sits on 90, so her 13
        // points carry it to 103 and end the match — and seat 3, on
        // 30, stands below seat 1's 50, so seat 3 would win. Seat 1
        // sheds the diamond instead and keeps the match alive.
        let mut v = view(vec![QUEEN_OF_SPADES, card(Rank::Two, Suit::Diamonds)]);
        v.trick = vec![
            (Seat(2), card(Rank::Ace, Suit::Clubs)),
            (Seat(3), card(Rank::Five, Suit::Clubs)),
            (Seat(4), card(Rank::Six, Suit::Clubs)),
        ];
        v.match_scores = [50, 90, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Diamonds)))
        );
        // A heart alone keeps seat 2 under the target, so it sheds
        // freely; only the queen is held back.
        v.hand = vec![QUEEN_OF_SPADES, card(Rank::Ace, Suit::Hearts)];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
    }

    #[test]
    fn discard_ends_the_match_when_this_seat_would_win() {
        // The same shed with seat 1 lowest on 20: the queen carries
        // seat 2 past the target and the match ends with seat 1 the
        // winner, so she goes as usual.
        let mut v = view(vec![QUEEN_OF_SPADES, card(Rank::Two, Suit::Diamonds)]);
        v.trick = vec![
            (Seat(2), card(Rank::Ace, Suit::Clubs)),
            (Seat(3), card(Rank::Five, Suit::Clubs)),
            (Seat(4), card(Rank::Six, Suit::Clubs)),
        ];
        v.match_scores = [20, 90, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn follow_does_not_drop_the_queen_to_end_the_match_while_another_seat_leads() {
        // Last to act under seat 2's ace of spades, seat 1 would
        // normally drop the queen on it. Seat 2 sits on 90, so her
        // 13 points carry it to 103 and end the match — and seat 3,
        // on 30, stands below seat 1's 50, so seat 3 would win.
        // Seat 1 ducks with the four instead.
        let mut v = view(vec![QUEEN_OF_SPADES, card(Rank::Four, Suit::Spades)]);
        v.trick = vec![
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Five, Suit::Spades)),
            (Seat(4), card(Rank::Six, Suit::Spades)),
        ];
        v.match_scores = [50, 90, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Four, Suit::Spades)))
        );
        // With seat 1 lowest the match ends in its favour, so she
        // drops as usual.
        v.match_scores = [20, 90, 30, 60];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn discard_does_not_end_the_match_when_the_winner_is_settled() {
        // Seat 2 led the ace of clubs with seats 3 and 4 still to
        // act behind this seat, but nobody can overtake an ace, so
        // the winner is settled exactly as if this seat were last:
        // shedding the queen carries seat 2 from 90 to 103 and ends
        // the match with seat 3, on 30, below seat 1's 50. Seat 1
        // sheds the diamond instead.
        let mut v = view(vec![QUEEN_OF_SPADES, card(Rank::Two, Suit::Diamonds)]);
        v.trick = vec![(Seat(2), card(Rank::Ace, Suit::Clubs))];
        v.match_scores = [50, 90, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Diamonds)))
        );
        // Control: the king led with the ace unseen — a seat behind
        // could still overtake and collect the queen instead, so
        // she sheds as usual.
        v.trick = vec![(Seat(2), card(Rank::King, Suit::Clubs))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        // Effectively last settles the winner too: seat 4's king is
        // winning, the ace is unseen (seat 3, already played, could
        // hold it), but seat 2, the only seat still to act, is
        // known void in clubs and cannot overtake. Shedding the
        // queen carries seat 4 from 90 past the target with seat 2,
        // on 30, below seat 1, so the diamond goes instead.
        v.trick = vec![
            (Seat(3), card(Rank::Five, Suit::Clubs)),
            (Seat(4), card(Rank::King, Suit::Clubs)),
        ];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Clubs)),
            (Seat(1), card(Rank::Six, Suit::Clubs)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
            (Seat(3), card(Rank::Seven, Suit::Clubs)),
        ];
        v.match_scores = [50, 30, 60, 90];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Diamonds)))
        );
    }

    #[test]
    fn follow_does_not_drop_the_queen_when_the_winner_is_settled() {
        // Seat 2 led the ace of spades with seats 3 and 4 still to
        // act, but nobody can overtake an ace, so the winner is
        // settled: dropping the queen carries seat 2 from 90 to
        // 103 and ends the match with seat 3 below seat 1. Seat 1
        // ducks with the four instead.
        let mut v = view(vec![QUEEN_OF_SPADES, card(Rank::Four, Suit::Spades)]);
        v.trick = vec![(Seat(2), card(Rank::Ace, Suit::Spades))];
        v.match_scores = [50, 90, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Four, Suit::Spades)))
        );
        // Control: the king led with the ace unseen — a seat behind
        // could still overtake and collect her instead, so she
        // drops as usual.
        v.trick = vec![(Seat(2), card(Rank::King, Suit::Spades))];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        // Effectively last settles the winner too: seat 4's king is
        // winning, the ace is unseen (seat 3, already played, could
        // hold it), but seat 2, the only seat still to act, is
        // known void in spades and cannot overtake. Dropping the
        // queen carries seat 4 from 90 past the target with seat 2
        // below seat 1, so seat 1 ducks with the four.
        v.trick = vec![
            (Seat(3), card(Rank::Five, Suit::Spades)),
            (Seat(4), card(Rank::King, Suit::Spades)),
        ];
        v.played = vec![
            (Seat(4), card(Rank::Two, Suit::Spades)),
            (Seat(1), card(Rank::Six, Suit::Spades)),
            (Seat(2), card(Rank::Four, Suit::Diamonds)),
            (Seat(3), card(Rank::Seven, Suit::Spades)),
        ];
        v.match_scores = [50, 30, 60, 90];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Four, Suit::Spades)))
        );
    }

    #[test]
    fn shooting_discard_does_not_end_the_match_while_another_seat_leads() {
        // This seat has taken every point so far (10) and is
        // shooting, but it is void in clubs and seat 2's ace is
        // winning a trick that already carries a heart, so the shot
        // is dead either way and the queen would normally be dumped
        // on the settled winner. Seat 2 sits on 90, so her 13 points
        // carry it past the target and end the match — and seat 3,
        // on 30, stands below seat 1's projected 60, so seat 3 would
        // win. Seat 1 sheds the diamond instead.
        let mut v = view(vec![QUEEN_OF_SPADES, card(Rank::Two, Suit::Diamonds)]);
        v.taken_points = [10, 0, 0, 0];
        v.trick = vec![
            (Seat(2), card(Rank::Ace, Suit::Clubs)),
            (Seat(3), card(Rank::Queen, Suit::Hearts)),
        ];
        v.match_scores = [50, 90, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Two, Suit::Diamonds)))
        );
        // Holding only points, the cheapest point goes: a heart
        // alone keeps seat 2 under the target.
        v.hand = vec![QUEEN_OF_SPADES, card(Rank::Ace, Suit::Hearts)];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
        // Control: with seat 1 tied lowest the match ends in its
        // favour, so the queen is dumped as usual.
        v.hand = vec![QUEEN_OF_SPADES, card(Rank::Two, Suit::Diamonds)];
        v.match_scores = [20, 90, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn shooting_follow_does_not_drop_the_queen_to_end_the_match_while_another_seat_leads() {
        // This seat has taken every point so far (10) and is
        // shooting, but seat 2's ace of spades is winning a trick
        // that already carries a heart, so the shot is dead either
        // way and the queen would normally be dropped on the settled
        // winner. Seat 2 sits on 90, so the heart plus her 13 points
        // carry it past the target and end the match — and seat 3,
        // on 30, stands below seat 1's projected 60, so seat 3 would
        // win. Seat 1 ducks with the four instead.
        let mut v = view(vec![QUEEN_OF_SPADES, card(Rank::Four, Suit::Spades)]);
        v.taken_points = [10, 0, 0, 0];
        v.trick = vec![
            (Seat(2), card(Rank::Ace, Suit::Spades)),
            (Seat(3), card(Rank::Queen, Suit::Hearts)),
        ];
        v.match_scores = [50, 90, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Four, Suit::Spades)))
        );
        // Control: with seat 1 tied lowest the match ends in its
        // favour, so she drops as usual.
        v.match_scores = [20, 90, 30, 60];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn follow_does_not_duck_a_heart_to_end_the_match_while_another_seat_leads() {
        // Last to act under seat 2's king of hearts, seat 1 would
        // normally duck with the queen and keep the ace. The trick
        // already carries three hearts, so seat 2 on 96 reaches 99
        // without the queen and 100 with her, ending the match —
        // and seat 3, on 30, stands below seat 1's 50, so seat 3
        // would win. Winning with the ace collects four points
        // instead and keeps seat 1 on 54, so the ace goes.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Queen, Suit::Hearts),
        ]);
        v.trick = vec![
            (Seat(2), card(Rank::King, Suit::Hearts)),
            (Seat(3), card(Rank::Five, Suit::Hearts)),
            (Seat(4), card(Rank::Six, Suit::Hearts)),
        ];
        v.match_scores = [50, 96, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
        // Control: with seat 1 lowest the duck ends the match in
        // its favour, so it ducks as usual.
        v.match_scores = [20, 96, 30, 60];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Hearts)))
        );
        // Control: winning would end the match lost too — seat 1
        // on 97 collects four points and reaches 101 with seat 3
        // below it — so the duck stands.
        v.match_scores = [97, 96, 30, 60];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Hearts)))
        );
    }

    #[test]
    fn effectively_last_follow_does_not_duck_a_heart_to_end_the_match_while_another_seat_leads() {
        // Seat 3's king of hearts is winning a two-heart trick and
        // seat 2, still to act behind this seat, is known void in
        // hearts and spades: it shed a diamond on each lead. Nobody
        // behind can overtake, and seat 2 can hold neither a heart
        // nor the queen of spades, so its shed can only be a
        // non-point card. Ducking with the queen of hearts would
        // carry seat 3 from 99 to the target and end the match —
        // and seat 4, on 30, stands below seat 1's 50, so seat 4
        // would win. Winning with the ace collects exactly the
        // three hearts and keeps seat 1 on 53, so the ace goes,
        // exactly as if this seat were last to act.
        let heart_void = vec![
            (Seat(3), card(Rank::Two, Suit::Hearts)),
            (Seat(4), card(Rank::Three, Suit::Hearts)),
            (Seat(1), card(Rank::Four, Suit::Hearts)),
            (Seat(2), card(Rank::Six, Suit::Diamonds)),
        ];
        let spade_void = vec![
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), card(Rank::Three, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
        ];
        let mut v = view(vec![
            card(Rank::Ace, Suit::Hearts),
            card(Rank::Queen, Suit::Hearts),
        ]);
        v.trick = vec![
            (Seat(3), card(Rank::King, Suit::Hearts)),
            (Seat(4), card(Rank::Five, Suit::Hearts)),
        ];
        v.played = [heart_void.clone(), spade_void.clone()].concat();
        v.match_scores = [50, 60, 97, 30];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Hearts)))
        );
        // Control: seat 2 is not known void in spades, so it could
        // shed the queen onto a winning ace and the collection is
        // no longer exact; the duck stands as before.
        v.played = heart_void.clone();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Hearts)))
        );
        // Control: winning would end the match lost too — seat 1
        // on 98 collects three points and reaches 101 with seat 4
        // below it — so the duck stands.
        v.played = [heart_void, spade_void].concat();
        v.match_scores = [98, 60, 97, 30];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Hearts)))
        );
    }

    #[test]
    fn follow_does_not_duck_under_a_point_trick_that_ends_the_match_while_another_seat_leads() {
        // Last to act under seat 2's king of clubs, seat 1 would
        // normally duck with the queen and keep the ace. But the
        // trick already carries two hearts, so ducking lets seat 2
        // collect them and carry itself from 98 to the target,
        // ending the match — and seat 3, on 30, stands below seat
        // 1's 50, so seat 3 would win. The duck card itself is no
        // point; the points already in the trick do the damage.
        // Winning with the ace collects the two hearts instead and
        // keeps seat 1 on 52, so the ace goes.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Clubs),
            card(Rank::Queen, Suit::Clubs),
        ]);
        v.trick = vec![
            (Seat(2), card(Rank::King, Suit::Clubs)),
            (Seat(3), card(Rank::Five, Suit::Hearts)),
            (Seat(4), card(Rank::Six, Suit::Hearts)),
        ];
        v.match_scores = [50, 98, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: with seat 1 lowest the duck ends the match in
        // its favour, so it ducks as usual.
        v.match_scores = [20, 98, 30, 60];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // Control: winning would end the match lost too — seat 1
        // on 98 collects two points and reaches the target with
        // seat 3 below it — so the duck stands.
        v.match_scores = [98, 98, 30, 60];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
        // Effectively last holds too: seat 3's king of clubs is
        // winning a trick carrying one heart and seat 2, still to
        // act behind this seat, is known void in clubs, hearts,
        // and spades — it shed a diamond on each lead. Nobody
        // behind can overtake, and seat 2 can hold neither a heart
        // nor the queen of spades, so its shed can only be a
        // non-point card. Ducking lets seat 3 collect the heart
        // and reach the target from 99 with seat 4 below seat 1,
        // while winning with the ace collects exactly that heart
        // and keeps seat 1 on 51, so the ace goes.
        let club_void = vec![
            (Seat(3), card(Rank::Two, Suit::Clubs)),
            (Seat(4), card(Rank::Three, Suit::Clubs)),
            (Seat(1), card(Rank::Four, Suit::Clubs)),
            (Seat(2), card(Rank::Six, Suit::Diamonds)),
        ];
        let heart_void = vec![
            (Seat(3), card(Rank::Two, Suit::Hearts)),
            (Seat(4), card(Rank::Three, Suit::Hearts)),
            (Seat(1), card(Rank::Four, Suit::Hearts)),
            (Seat(2), card(Rank::Five, Suit::Diamonds)),
        ];
        let spade_void = vec![
            (Seat(3), card(Rank::Two, Suit::Spades)),
            (Seat(4), card(Rank::Three, Suit::Spades)),
            (Seat(1), card(Rank::Four, Suit::Spades)),
            (Seat(2), card(Rank::Seven, Suit::Diamonds)),
        ];
        v.trick = vec![
            (Seat(3), card(Rank::King, Suit::Clubs)),
            (Seat(4), card(Rank::Five, Suit::Hearts)),
        ];
        v.played = [club_void.clone(), heart_void, spade_void.clone()].concat();
        v.match_scores = [50, 60, 99, 30];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Clubs)))
        );
        // Control: seat 2 is not known void in hearts, so it could
        // shed a heart onto a winning ace and the collection is no
        // longer exact; the duck stands as before.
        v.played = [club_void, spade_void].concat();
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Queen, Suit::Clubs)))
        );
    }

    #[test]
    fn follow_does_not_drop_the_queen_under_a_point_trick_that_ends_the_match() {
        // Last to act under seat 2's king of spades, seat 1 would
        // normally drop the queen and keep the ace. But the trick
        // already carries two hearts, so dropping her (or ducking
        // low) lets seat 2 collect them and carry itself from 98
        // to the target, ending the match — and seat 3, on 30,
        // stands below seat 1's 50, so seat 3 would win. Winning
        // with the ace collects the two hearts instead and keeps
        // seat 1 on 52, so the ace goes and the queen stays.
        let mut v = view(vec![
            card(Rank::Ace, Suit::Spades),
            QUEEN_OF_SPADES,
            card(Rank::Two, Suit::Spades),
        ]);
        v.trick = vec![
            (Seat(2), card(Rank::King, Suit::Spades)),
            (Seat(3), card(Rank::Five, Suit::Hearts)),
            (Seat(4), card(Rank::Six, Suit::Hearts)),
        ];
        v.match_scores = [50, 98, 30, 60];
        let legal = plays(&v.hand.clone());
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(card(Rank::Ace, Suit::Spades)))
        );
        // Control: with seat 1 lowest the drop ends the match in
        // its favour, so the queen drops as usual.
        v.match_scores = [20, 98, 30, 60];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
        // Control: winning would end the match lost too — seat 1
        // on 98 collects two points and reaches the target with
        // seat 3 below it — so the queen drops as usual.
        v.match_scores = [98, 98, 30, 60];
        assert_eq!(
            choose_action(&v, &legal),
            Some(Action::Play(QUEEN_OF_SPADES))
        );
    }

    #[test]
    fn empty_legal_set_chooses_nothing() {
        let v = view(vec![card(Rank::Two, Suit::Clubs)]);
        assert_eq!(choose_action(&v, &[]), None);
    }
}
