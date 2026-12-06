//! Hearts hand state, actions, events, and refusal reasons.
//!
//! The state mirrors `spec/Hearts.tla`: phase, pass direction, leader and
//! turn, the current trick, the trick number, whether hearts are broken,
//! the cards each seat has taken, the pass submissions, and the hand
//! scores once the hand completes. Cards themselves live in
//! [`HandCards`](dekki_rules_core::HandCards); `taken` attributes the
//! won tricks per seat for scoring (the discard zone carries no owner).

use dekki_rules_core::{Card, CardError, Seat, Suit};

use crate::rules::{PassDirection, index_seat};

/// Where a hand is.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub enum Phase {
    /// Seats are submitting their three-card pass, in seat order.
    Passing,
    /// Tricks are being played.
    Playing,
    /// All 13 tricks are played and the hand is scored.
    Complete,
}

/// Per-hand Hearts state. Seats are `Seat(1)` through `Seat(4)`; per-seat
/// arrays are indexed by `seat.0 - 1`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    /// The hand phase.
    pub phase: Phase,
    /// The pass direction for this hand.
    pub direction: PassDirection,
    /// The hand number within the match (1-based). It selects the pass
    /// direction; see [`PassDirection::for_hand`].
    pub hand_number: u32,
    /// Cumulative match scores before this hand, per seat.
    pub match_scores: [i32; 4],
    /// The target score in force for this match.
    pub target_score: u32,
    /// The seat leading the current trick. During the pass this is the
    /// seat holding the 2♣ before the pass; after the pass it is the
    /// seat holding the 2♣.
    pub leader: Seat,
    /// The seat to act now: the next seat to pass, or the next seat to play.
    pub turn: Seat,
    /// The current trick, in play order: `(seat, card)`.
    pub trick: Vec<(Seat, Card)>,
    /// The current trick number, 1 through 13.
    pub trick_number: u8,
    /// Whether a heart has been played, so hearts may be led.
    pub hearts_broken: bool,
    /// Cards each seat has won in completed tricks, per seat.
    pub taken: [Vec<Card>; 4],
    /// Whether each seat has submitted its pass.
    pub passed: [bool; 4],
    /// Each seat's submitted pass, while the pass is in progress.
    pub pass_picks: [Option<[Card; 3]>; 4],
    /// The hand scores once the hand completes, per seat.
    pub hand_scores: Option<[i32; 4]>,
}

impl State {
    /// The seat after `seat`, clockwise.
    #[must_use]
    pub const fn next_seat(seat: Seat) -> Seat {
        Seat((seat.0 % 4) + 1)
    }

    /// Whether the hand is over.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.phase == Phase::Complete
    }

    /// The seat holding `card` in `hand`, if any.
    fn holder(hand: &[Vec<Card>; 4], card: Card) -> Option<Seat> {
        hand.iter()
            .position(|cards| cards.contains(&card))
            .map(index_seat)
    }

    /// The fresh state for a dealt hand: `hands` are the dealt hands per
    /// seat, `hand_number` and `match_scores` carry the match context,
    /// `target_score` is the effective target. On a hold hand the state
    /// starts in [`Phase::Playing`] with the 2♣ holder to lead; otherwise
    /// it starts in [`Phase::Passing`] with `Seat(1)` to pass first.
    #[must_use]
    pub fn dealt(
        hands: [Vec<Card>; 4],
        direction: PassDirection,
        hand_number: u32,
        match_scores: [i32; 4],
        target_score: u32,
    ) -> Self {
        let holder = Self::holder(&hands, crate::rules::TWO_OF_CLUBS).unwrap_or(Seat(1));
        let (phase, turn) = if direction == PassDirection::Hold {
            (Phase::Playing, holder)
        } else {
            (Phase::Passing, Seat(1))
        };
        Self {
            phase,
            direction,
            hand_number,
            match_scores,
            target_score,
            leader: holder,
            turn,
            trick: Vec::new(),
            trick_number: 1,
            hearts_broken: false,
            taken: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            passed: [false; 4],
            pass_picks: [None; 4],
            hand_scores: None,
        }
    }
}

/// A player action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Pass three cards. Only during [`Phase::Passing`], from the seat
    /// whose turn it is to pass.
    Pass([Card; 3]),
    /// Play one card. Only during [`Phase::Playing`], from the seat whose
    /// turn it is to play.
    Play(Card),
}

/// A typed Hearts event, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A seat submitted its three-card pass. The cards stay in the
    /// seat's hand until every seat has passed.
    Passed {
        /// The passing seat.
        seat: Seat,
        /// The three cards passed.
        cards: [Card; 3],
    },
    /// The pass completed: `cards` moved from `from` to `to`.
    CardsPassed {
        /// The seat the cards came from.
        from: Seat,
        /// The seat the cards went to.
        to: Seat,
        /// The three cards that moved.
        cards: [Card; 3],
    },
    /// A seat played a card to the current trick.
    Played {
        /// The playing seat.
        seat: Seat,
        /// The card played.
        card: Card,
    },
    /// The first heart was played, so hearts are broken.
    HeartsBroken {
        /// The seat that broke hearts.
        seat: Seat,
    },
    /// A trick was won.
    TrickWon {
        /// The winning seat.
        winner: Seat,
        /// The four cards in the trick, in play order.
        cards: Vec<Card>,
        /// Points in the trick.
        points: i32,
    },
    /// The hand completed: all 13 tricks played and scored.
    HandComplete {
        /// The hand scores, per seat.
        scores: [i32; 4],
        /// The moon shooter, if someone took all 26 points.
        moon: Option<Seat>,
        /// The cumulative match scores after this hand, per seat.
        match_scores: [i32; 4],
        /// Whether the match ends on these scores.
        match_over: bool,
    },
}

/// Why a play is illegal. Machine-readable for the UI; see
/// [`explain`] for the human-readable form.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IllegalReason {
    /// It is not this seat's turn.
    NotYourTurn,
    /// The card is not in the seat's hand.
    NotInHand,
    /// The player must follow the led suit.
    MustFollowSuit(Suit),
    /// The first trick of the hand must be led with the 2♣.
    MustLeadTwoOfClubs,
    /// Hearts have not been broken yet.
    HeartsNotBroken,
    /// No point card may be played on the first trick.
    NoPointsOnFirstTrick,
    /// The hand is in the wrong phase for this action.
    WrongPhase,
    /// The seat already submitted its pass.
    AlreadyPassed,
    /// The pass repeats a card.
    DuplicatePassCard,
}

/// The human-readable explanation for a refusal, as shown in the UI.
/// The suit in [`IllegalReason::MustFollowSuit`] renders as its symbol,
/// so the message reads e.g. "Must follow ♦".
#[must_use]
pub fn explain(reason: IllegalReason) -> String {
    match reason {
        IllegalReason::NotYourTurn => "Not your turn".to_string(),
        IllegalReason::NotInHand => "Card is not in your hand".to_string(),
        IllegalReason::MustFollowSuit(suit) => {
            format!("Must follow {}", suit_symbol(suit))
        }
        IllegalReason::MustLeadTwoOfClubs => "Must lead 2♣".to_string(),
        IllegalReason::HeartsNotBroken => "Hearts not broken".to_string(),
        IllegalReason::NoPointsOnFirstTrick => "No points on the first trick".to_string(),
        IllegalReason::WrongPhase => "Wrong phase for this action".to_string(),
        IllegalReason::AlreadyPassed => "You already passed".to_string(),
        IllegalReason::DuplicatePassCard => "Pass repeats a card".to_string(),
    }
}

/// The suit symbol used in explanations.
const fn suit_symbol(suit: Suit) -> &'static str {
    match suit {
        Suit::Clubs => "♣",
        Suit::Diamonds => "♦",
        Suit::Hearts => "♥",
        Suit::Spades => "♠",
    }
}

impl std::fmt::Display for IllegalReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&explain(*self))
    }
}

/// Why a deal or an action was refused. A refusal changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// Hearts needs exactly four seats.
    #[error("hearts needs exactly four seats")]
    WrongSeatCount,
    /// The seat is not in this hand.
    #[error("seat {0:?} is not in this hand")]
    NotSeated(Seat),
    /// It is not this seat's turn.
    #[error("it is not seat {0:?}'s turn")]
    NotYourTurn(Seat),
    /// The hand is not in the passing phase.
    #[error("the hand is not in the passing phase")]
    NotPassing,
    /// The hand is not in the playing phase.
    #[error("the hand is not in the playing phase")]
    NotPlaying,
    /// The hand is complete.
    #[error("the hand is complete")]
    HandComplete,
    /// The hand belongs to a different match.
    #[error("the hand belongs to a different match")]
    WrongMatch,
    /// The seat already submitted its pass.
    #[error("seat {0:?} already passed")]
    AlreadyPassed(Seat),
    /// The card is not in the seat's hand.
    #[error("{0} is not in seat {1:?}'s hand")]
    CardNotInHand(Card, Seat),
    /// The pass repeats a card.
    #[error("pass repeats {0}")]
    DuplicatePassCard(Card),
    /// The play is illegal for the reason given.
    #[error("illegal play: {0}")]
    IllegalPlay(IllegalReason),
    /// A card operation failed.
    #[error(transparent)]
    Card(#[from] CardError),
}

impl Error {
    /// The machine-readable reason for this refusal, when it is a play
    /// rule. `None` for seat, phase, and card-operation refusals, which
    /// carry their own typed variants.
    #[must_use]
    pub const fn reason(&self) -> Option<IllegalReason> {
        match self {
            Self::IllegalPlay(reason) => Some(*reason),
            Self::NotYourTurn(_) => Some(IllegalReason::NotYourTurn),
            Self::CardNotInHand(_, _) => Some(IllegalReason::NotInHand),
            Self::AlreadyPassed(_) => Some(IllegalReason::AlreadyPassed),
            Self::DuplicatePassCard(_) => Some(IllegalReason::DuplicatePassCard),
            Self::NotPassing | Self::NotPlaying | Self::HandComplete => {
                Some(IllegalReason::WrongPhase)
            }
            Self::WrongSeatCount | Self::NotSeated(_) | Self::Card(_) | Self::WrongMatch => None,
        }
    }
}
