//! Game run and hand flow, ported from `spec/GameFlow.tla`.
//!
//! A run plays one game through a [`GameModule`]: it keeps the variant
//! options, per-seat scores, team setup and dealer rotation across its
//! hands. A hand pins the run, the module's rules version, the seats in
//! play, the teams and the starting stacks, then moves lobby -> dealing
//! -> playing -> settled. Game-specific commands go to the module while
//! the hand is playing; settlement credits the supplied winner one run
//! point and returns the table to the lobby for the next hand. Selecting
//! a different game, or resetting the run, happens between hands (see
//! [`crate::lifecycle::TableLifecycle::apply`] `SelectGame`); the flow
//! never changes its game mid-hand —
//! `spec/alternatives/GameFlowNoPin.cfg` shows what breaks when a
//! selection lands mid-hand.
//!
//! | TLA+ | Rust |
//! | --- | --- |
//! | `phase` | [`FlowPhase`] |
//! | `dealer`, `hand`, `scores` | [`GameFlow::dealer`], [`GameFlow::hand_no`], [`GameFlow::scores`] |
//! | `pinned` | [`Hand::game`], [`Hand::rules_version`] |
//! | `seats` | the hand's seat count ([`Hand::seat_count`]); the model
//! | | fixes it per run, the engine lets it vary by hand and wraps the
//! | | dealer into the new hand's seats at `StartHand` |
//! | `DealerSeated` | the dealer is always one of the hand's seats |
//! | `DealerRotates` | the dealer moves one seat clockwise each hand,
//! | | within the seats in play; the model's ghost `base` (the rotation
//! | | origin) is what `MoveDeal` moves, so the invariant still holds
//! | | after an admin move — the engine stores only the dealer |
//! | `Abort` | [`FlowAction::Abort`]: an unfinished hand is void, no
//! | | winner is credited, the dealer stays for the redeal; the model's
//! | | per-run `aborts` bound (`MaxAborts`) is a verification device
//! | | only — the engine imposes no bound |
//! | `MoveDeal` | [`FlowAction::MoveDealer`]: the leader moves the
//! | | dealer button to any seat in play, in any phase |
//! | `SelectGame` | lifecycle `SelectGame` (between hands only) |
//! | `StartHand` | [`FlowAction::StartHand`] |
//! | `Deal` | [`FlowAction::Deal`] |
//! | `PlayStep` | [`FlowAction::Game`] via the module |
//! | `Settle` | [`FlowAction::Settle`] |
//! | `NextHand` | [`FlowAction::NextHand`] |
//!
//! The dealer rotates by seat number within the seats in play, and
//! `Deal` passes the hand's pinned dealer into the module
//! ([`GameModule::deal_with_dealer`]): Hold'em deals that seat as the
//! button and Euchre as the dealer, instead of each drawing its own
//! from entropy while the flow's dealer rotates unused (#79). The
//! proper dead-button advance (`docs/rules/holdem.md` §2.3: the big
//! blind always advances one eligible seat when seats bust or join)
//! needs big-blind and member tracking across seat-map changes, which
//! this flow does not carry yet; a dealer seat that cannot play the
//! hand refuses in the module (Hold'em's dead button) and the leader
//! moves the deal, rather than the flow guessing an advance.
//!
//! The machine is pure: [`GameFlow::apply`] takes the current state, the
//! module, one [`FlowAction`] and the entropy the deal draws from, and
//! returns the next state with its events, or a [`FlowError`]. The caller
//! commits the returned state as one transaction under the table's single
//! writer, conditioned on the head version it read. Deal entropy comes
//! from the caller — the table service passes its OS CSPRNG there — so
//! the flow never reads a clock or a global RNG, and a transaction retry
//! reuses the same entropy. The `DeckShuffled` record a deal returns
//! ([`FlowOutcome::audit`]) is audit storage only: never put it in a
//! view, log or export.
//!
//! The flow is generic over one module because a run plays one game. The
//! command-processor wiring (a `Machine` over the flow, with the receipt
//! and turn-token checks) belongs to the table service (#73), which owns
//! the entropy source for deals.

pub mod catalog;
pub mod switch;

use std::collections::BTreeMap;

use dekki_rules_core::{DeckShuffled, Entropy, GameModule, HandCards, Seat};

pub use crate::status::StatusClass;

/// How many seats a hand can hold: the seating capacity. Hold'em tables
/// seat 6, 9 or 10, so the flow must host them; the model checks per-run
/// seat counts of 2..4.
pub const MAX_SEATS: usize = 10;

/// Wrap `dealer` into `1..=seat_count`: the dealer of a hand is always
/// one of the hand's seats. `StartHand` uses it when the next hand plays
/// fewer seats than the previous one, so a stored dealer above the new
/// seat count wraps instead of starting a hand nobody deals.
const fn dealer_within(dealer: Seat, seat_count: u8) -> Seat {
    Seat((dealer.0 - 1) % seat_count + 1)
}

/// A hand's phase. Matches `Phases` in the model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum FlowPhase {
    /// Between hands: the lobby. A hand can start.
    Lobby,
    /// A hand is pinned and its cards are being dealt.
    Dealing,
    /// A hand is in play; the module takes game actions.
    Playing,
    /// A hand is settled; the next hand can start.
    Settled,
}

/// One command to the flow machine. Each variant maps to one action in
/// the model; `Game` is one `PlayStep` through the module.
///
/// `Clone` and `Debug` are implemented by hand: the derived versions
/// would demand `M: Clone` / `M: Debug`, which the trait does not
/// promise — only the associated types used here need those bounds.
pub enum FlowAction<M: GameModule> {
    /// `StartHand`: pin the run, the seats, the teams and the starting
    /// stacks, and move lobby -> dealing. Seats are `Seat(1)` through
    /// `Seat(seat_count)`: the module deals by seat count, so a hand's
    /// seats are always contiguous from seat 1.
    StartHand {
        /// How many seats play this hand: 2..=MAX_SEATS.
        seat_count: u8,
        /// The starting stack per seat. Every seat in the hand needs one.
        starting_stacks: BTreeMap<Seat, u64>,
    },
    /// `Deal`: shuffle and deal through the module, dealing -> playing.
    Deal,
    /// One `PlayStep`: a game action by `seat` through the module.
    Game {
        /// The acting seat.
        seat: Seat,
        /// The module action.
        action: M::Action,
    },
    /// `Settle`: credit `winner` one run point and move playing ->
    /// settled. The caller determines the winner from the module state
    /// (see `testgame::winner`); the flow checks only that the hand is
    /// complete and the winner is seated, as the model's `Settle` does.
    /// Chip awards go through the ledger, not this action.
    Settle {
        /// The seat credited with the hand.
        winner: Seat,
    },
    /// `Abort`: void an unfinished hand and return to the lobby for a
    /// redeal. Enabled in dealing and playing; the hand does not count
    /// (no winner is credited, the scores from completed hands are kept,
    /// the hand number is unchanged) and the dealer stays, so the redeal
    /// is dealt by the same seat unless the leader moves it with
    /// `MoveDealer`. The hand is dropped, the turn token resets, and the
    /// stage machine is at rest. The model's per-run abort bound is a
    /// verification device only; the engine imposes no bound.
    Abort,
    /// `MoveDeal`: move the dealer button to `dealer`, in any phase.
    /// The moved seat is the rotation origin: it deals the next hand
    /// when the table is between hands, and the seat after it deals when
    /// a hand is in progress or just settled (`NextHand` rotates one
    /// seat from the moved button). The hand in progress is untouched:
    /// its dealer was pinned at `StartHand`.
    MoveDealer {
        /// The seat the dealer button moves to.
        dealer: Seat,
    },
    /// `NextHand`: settled -> lobby for the next hand; the dealer rotates.
    NextHand,
}

impl<M: GameModule> Clone for FlowAction<M>
where
    M::Action: Clone,
{
    fn clone(&self) -> Self {
        match self {
            Self::StartHand {
                seat_count,
                starting_stacks,
            } => Self::StartHand {
                seat_count: *seat_count,
                starting_stacks: starting_stacks.clone(),
            },
            Self::Deal => Self::Deal,
            Self::Game { seat, action } => Self::Game {
                seat: *seat,
                action: action.clone(),
            },
            Self::Settle { winner } => Self::Settle { winner: *winner },
            Self::Abort => Self::Abort,
            Self::MoveDealer { dealer } => Self::MoveDealer { dealer: *dealer },
            Self::NextHand => Self::NextHand,
        }
    }
}

impl<M: GameModule> std::fmt::Debug for FlowAction<M>
where
    M::Action: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::StartHand {
                seat_count,
                starting_stacks,
            } => f
                .debug_struct("StartHand")
                .field("seat_count", seat_count)
                .field("starting_stacks", starting_stacks)
                .finish(),
            Self::Deal => f.write_str("Deal"),
            Self::Game { seat, action } => f
                .debug_struct("Game")
                .field("seat", seat)
                .field("action", action)
                .finish(),
            Self::Settle { winner } => f.debug_struct("Settle").field("winner", winner).finish(),
            Self::Abort => f.write_str("Abort"),
            Self::MoveDealer { dealer } => f
                .debug_struct("MoveDealer")
                .field("dealer", dealer)
                .finish(),
            Self::NextHand => f.write_str("NextHand"),
        }
    }
}

/// What one accepted flow action produces.
pub struct FlowOutcome<M: GameModule> {
    /// The next state.
    pub state: GameFlow<M>,
    /// The events, in order.
    pub events: Vec<FlowEvent<M>>,
    /// The `DeckShuffled` record for a deal, if this action dealt.
    /// Audit storage only.
    pub audit: Option<DeckShuffled>,
}

impl<M: GameModule> Clone for FlowOutcome<M>
where
    M::Config: Clone,
    M::State: Clone,
    M::Event: Clone,
{
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            events: self.events.clone(),
            audit: self.audit.clone(),
        }
    }
}

impl<M: GameModule> std::fmt::Debug for FlowOutcome<M>
where
    M::Config: std::fmt::Debug,
    M::State: std::fmt::Debug,
    M::Event: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FlowOutcome")
            .field("state", &self.state)
            .field("events", &self.events)
            .field("audit", &self.audit)
            .finish_non_exhaustive()
    }
}

impl<M: GameModule> PartialEq for FlowOutcome<M>
where
    M::Config: PartialEq,
    M::State: PartialEq,
    M::Event: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.state == other.state && self.events == other.events && self.audit == other.audit
    }
}

impl<M: GameModule> Eq for FlowOutcome<M>
where
    M::Config: Eq,
    M::State: Eq,
    M::Event: Eq,
{
}

/// A typed flow event.
pub enum FlowEvent<M: GameModule> {
    /// A hand started: the run, rules version, seats and dealer are pinned.
    HandStarted {
        /// The hand number within the run.
        hand_no: u32,
        /// The module name.
        game: &'static str,
        /// The pinned rules version.
        rules_version: u32,
        /// The hand's dealer.
        dealer: Seat,
        /// How many seats play.
        seat_count: u8,
    },
    /// The hand's cards are out.
    Dealt {
        /// The hand number within the run.
        hand_no: u32,
    },
    /// A module event from a game action.
    Game(M::Event),
    /// The hand settled and credited `winner` one run point.
    HandSettled {
        /// The hand number within the run.
        hand_no: u32,
        /// The credited seat.
        winner: Seat,
    },
    /// An unfinished hand was voided; no winner was credited and the
    /// hand does not count. The run is back in the lobby for a redeal.
    HandAborted {
        /// The hand number within the run.
        hand_no: u32,
    },
    /// The dealer button moved to `dealer`. The hand in progress, if
    /// any, is untouched.
    DealerMoved {
        /// The hand number within the run.
        hand_no: u32,
        /// The seat the dealer button moved to.
        dealer: Seat,
    },
    /// The next hand can start; the dealer rotated to `dealer`.
    NextHand {
        /// The new hand number within the run.
        hand_no: u32,
        /// The next hand's dealer.
        dealer: Seat,
    },
}

impl<M: GameModule> Clone for FlowEvent<M>
where
    M::Event: Clone,
{
    fn clone(&self) -> Self {
        match self {
            Self::HandStarted {
                hand_no,
                game,
                rules_version,
                dealer,
                seat_count,
            } => Self::HandStarted {
                hand_no: *hand_no,
                game,
                rules_version: *rules_version,
                dealer: *dealer,
                seat_count: *seat_count,
            },
            Self::Dealt { hand_no } => Self::Dealt { hand_no: *hand_no },
            Self::Game(event) => Self::Game(event.clone()),
            Self::HandSettled { hand_no, winner } => Self::HandSettled {
                hand_no: *hand_no,
                winner: *winner,
            },
            Self::HandAborted { hand_no } => Self::HandAborted { hand_no: *hand_no },
            Self::DealerMoved { hand_no, dealer } => Self::DealerMoved {
                hand_no: *hand_no,
                dealer: *dealer,
            },
            Self::NextHand { hand_no, dealer } => Self::NextHand {
                hand_no: *hand_no,
                dealer: *dealer,
            },
        }
    }
}

impl<M: GameModule> std::fmt::Debug for FlowEvent<M>
where
    M::Event: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HandStarted {
                hand_no,
                game,
                rules_version,
                dealer,
                seat_count,
            } => f
                .debug_struct("HandStarted")
                .field("hand_no", hand_no)
                .field("game", game)
                .field("rules_version", rules_version)
                .field("dealer", dealer)
                .field("seat_count", seat_count)
                .finish(),
            Self::Dealt { hand_no } => f.debug_struct("Dealt").field("hand_no", hand_no).finish(),
            Self::Game(event) => f.debug_tuple("Game").field(event).finish(),
            Self::HandSettled { hand_no, winner } => f
                .debug_struct("HandSettled")
                .field("hand_no", hand_no)
                .field("winner", winner)
                .finish(),
            Self::HandAborted { hand_no } => f
                .debug_struct("HandAborted")
                .field("hand_no", hand_no)
                .finish(),
            Self::DealerMoved { hand_no, dealer } => f
                .debug_struct("DealerMoved")
                .field("hand_no", hand_no)
                .field("dealer", dealer)
                .finish(),
            Self::NextHand { hand_no, dealer } => f
                .debug_struct("NextHand")
                .field("hand_no", hand_no)
                .field("dealer", dealer)
                .finish(),
        }
    }
}

impl<M: GameModule> PartialEq for FlowEvent<M>
where
    M::Event: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::HandStarted {
                    hand_no: a_no,
                    game: a_game,
                    rules_version: a_version,
                    dealer: a_dealer,
                    seat_count: a_seats,
                },
                Self::HandStarted {
                    hand_no: b_no,
                    game: b_game,
                    rules_version: b_version,
                    dealer: b_dealer,
                    seat_count: b_seats,
                },
            ) => {
                a_no == b_no
                    && a_game == b_game
                    && a_version == b_version
                    && a_dealer == b_dealer
                    && a_seats == b_seats
            }
            (Self::Dealt { hand_no: a }, Self::Dealt { hand_no: b }) => a == b,
            (Self::Game(a), Self::Game(b)) => a == b,
            (
                Self::HandSettled {
                    hand_no: a_no,
                    winner: a_winner,
                },
                Self::HandSettled {
                    hand_no: b_no,
                    winner: b_winner,
                },
            ) => a_no == b_no && a_winner == b_winner,
            (Self::HandAborted { hand_no: a }, Self::HandAborted { hand_no: b }) => a == b,
            (
                Self::DealerMoved {
                    hand_no: a_no,
                    dealer: a_dealer,
                },
                Self::DealerMoved {
                    hand_no: b_no,
                    dealer: b_dealer,
                },
            ) => a_no == b_no && a_dealer == b_dealer,
            (
                Self::NextHand {
                    hand_no: a_no,
                    dealer: a_dealer,
                },
                Self::NextHand {
                    hand_no: b_no,
                    dealer: b_dealer,
                },
            ) => a_no == b_no && a_dealer == b_dealer,
            _ => false,
        }
    }
}

impl<M: GameModule> Eq for FlowEvent<M> where M::Event: Eq {}

/// Why a flow action was refused. A refused action has no effect.
///
/// `Clone`, `Debug`, `PartialEq` and `Eq` are implemented by hand for
/// the same reason as [`FlowAction`]: only the module error needs them.
#[derive(thiserror::Error)]
pub enum FlowError<M: GameModule> {
    /// The action needs the table between hands.
    #[error("a hand can only start between hands")]
    NotLobby,
    /// The action needs a hand being dealt.
    #[error("the hand is not being dealt")]
    NotDealing,
    /// The action needs a hand in play.
    #[error("no hand is in play")]
    NotPlaying,
    /// The action needs a settled hand.
    #[error("the hand has not settled")]
    NotSettled,
    /// Settlement needs the module to report the hand complete.
    #[error("the hand is not complete")]
    HandNotComplete,
    /// A hand needs at least two seats.
    #[error("at least two seats are needed to start a hand")]
    TooFewSeats,
    /// A hand holds at most ten seats.
    #[error("a hand holds at most ten seats")]
    TooManySeats,
    /// Every seat in the hand needs exactly one starting stack.
    #[error("every seat needs a starting stack")]
    BadStartingStacks,
    /// The seat is not in this hand.
    #[error("seat {0:?} is not in this hand")]
    NotSeated(Seat),
    /// A counter would overflow. Unreachable in practice; checked
    /// arithmetic refuses it.
    #[error("a table counter would overflow")]
    Overflow,
    /// The module refused the deal or the game action.
    #[error(transparent)]
    Module(M::Error),
}

impl<M: GameModule> FlowError<M> {
    /// The status class this refusal maps to on the wire. A module
    /// refusal maps to `FailedPrecondition` here; the service refines it
    /// per module when it wires the flow (#73).
    #[must_use]
    pub const fn status(&self) -> StatusClass {
        match self {
            Self::NotSeated(_) => StatusClass::PermissionDenied,
            Self::Overflow => StatusClass::OutOfRange,
            _ => StatusClass::FailedPrecondition,
        }
    }
}

impl<M: GameModule> Clone for FlowError<M>
where
    M::Error: Clone,
{
    fn clone(&self) -> Self {
        match self {
            Self::NotLobby => Self::NotLobby,
            Self::NotDealing => Self::NotDealing,
            Self::NotPlaying => Self::NotPlaying,
            Self::NotSettled => Self::NotSettled,
            Self::HandNotComplete => Self::HandNotComplete,
            Self::TooFewSeats => Self::TooFewSeats,
            Self::TooManySeats => Self::TooManySeats,
            Self::BadStartingStacks => Self::BadStartingStacks,
            Self::NotSeated(seat) => Self::NotSeated(*seat),
            Self::Overflow => Self::Overflow,
            Self::Module(error) => Self::Module(error.clone()),
        }
    }
}

impl<M: GameModule> std::fmt::Debug for FlowError<M>
where
    M::Error: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotLobby => f.write_str("NotLobby"),
            Self::NotDealing => f.write_str("NotDealing"),
            Self::NotPlaying => f.write_str("NotPlaying"),
            Self::NotSettled => f.write_str("NotSettled"),
            Self::HandNotComplete => f.write_str("HandNotComplete"),
            Self::TooFewSeats => f.write_str("TooFewSeats"),
            Self::TooManySeats => f.write_str("TooManySeats"),
            Self::BadStartingStacks => f.write_str("BadStartingStacks"),
            Self::NotSeated(seat) => f.debug_tuple("NotSeated").field(seat).finish(),
            Self::Overflow => f.write_str("Overflow"),
            Self::Module(error) => f.debug_tuple("Module").field(error).finish(),
        }
    }
}

impl<M: GameModule> PartialEq for FlowError<M>
where
    M::Error: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::NotSeated(a), Self::NotSeated(b)) => a == b,
            (Self::Module(a), Self::Module(b)) => a == b,
            (Self::NotLobby, Self::NotLobby)
            | (Self::NotDealing, Self::NotDealing)
            | (Self::NotPlaying, Self::NotPlaying)
            | (Self::NotSettled, Self::NotSettled)
            | (Self::HandNotComplete, Self::HandNotComplete)
            | (Self::TooFewSeats, Self::TooFewSeats)
            | (Self::TooManySeats, Self::TooManySeats)
            | (Self::BadStartingStacks, Self::BadStartingStacks)
            | (Self::Overflow, Self::Overflow) => true,
            _ => false,
        }
    }
}

impl<M: GameModule> Eq for FlowError<M> where M::Error: Eq {}

/// One pinned hand: the run, the module's rules version, the seats and
/// teams, the starting stacks, and the module's state and cards once dealt.
///
/// `Deserialize` is implemented by hand (below): `game` is a
/// `&'static str`, which serde would otherwise borrow from the input.
#[derive(serde::Serialize)]
#[serde(bound(serialize = "M::State: serde::Serialize"))]
pub struct Hand<M: GameModule> {
    /// Always `M::NAME`; stored for inspection and checked on load.
    game: &'static str,
    rules_version: u32,
    seat_count: u8,
    teams: [u8; MAX_SEATS],
    starting_stacks: BTreeMap<Seat, u64>,
    dealer: Seat,
    game_state: Option<M::State>,
    cards: Option<HandCards>,
}

/// The stored form of a [`Hand`], with an owned module name.
#[derive(serde::Deserialize)]
struct StoredHand<S> {
    game: String,
    rules_version: u32,
    seat_count: u8,
    teams: [u8; MAX_SEATS],
    starting_stacks: BTreeMap<Seat, u64>,
    dealer: Seat,
    game_state: Option<S>,
    cards: Option<HandCards>,
}

impl<'de, M: GameModule> serde::Deserialize<'de> for Hand<M>
where
    M::State: serde::Deserialize<'de>,
{
    /// The pinned module name must be `M::NAME`, so a stored hand never
    /// loads into another game's flow (#276).
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let stored = StoredHand::<M::State>::deserialize(deserializer)?;
        if stored.game != M::NAME {
            return Err(serde::de::Error::custom(format!(
                "stored hand is for {}, not {}",
                stored.game,
                M::NAME
            )));
        }
        Ok(Self {
            game: M::NAME,
            rules_version: stored.rules_version,
            seat_count: stored.seat_count,
            teams: stored.teams,
            starting_stacks: stored.starting_stacks,
            dealer: stored.dealer,
            game_state: stored.game_state,
            cards: stored.cards,
        })
    }
}

impl<M: GameModule> Hand<M> {
    /// The module name this hand pinned.
    #[must_use]
    pub const fn game(&self) -> &'static str {
        self.game
    }

    /// The rules version this hand pinned.
    #[must_use]
    pub const fn rules_version(&self) -> u32 {
        self.rules_version
    }

    /// How many seats play this hand.
    #[must_use]
    pub const fn seat_count(&self) -> u8 {
        self.seat_count
    }

    /// The pinned team per seat position (`0` is unteamed).
    #[must_use]
    pub const fn teams(&self) -> [u8; MAX_SEATS] {
        self.teams
    }

    /// The starting stack per seat.
    #[must_use]
    pub const fn starting_stacks(&self) -> &BTreeMap<Seat, u64> {
        &self.starting_stacks
    }

    /// The hand's dealer.
    #[must_use]
    pub const fn dealer(&self) -> Seat {
        self.dealer
    }

    /// The module's state, once dealt.
    #[must_use]
    pub const fn game_state(&self) -> Option<&M::State> {
        self.game_state.as_ref()
    }

    /// The hand's cards, once dealt.
    #[must_use]
    pub const fn cards(&self) -> Option<&HandCards> {
        self.cards.as_ref()
    }
}

impl<M: GameModule> Clone for Hand<M>
where
    M::State: Clone,
{
    fn clone(&self) -> Self {
        Self {
            game: self.game,
            rules_version: self.rules_version,
            seat_count: self.seat_count,
            teams: self.teams,
            starting_stacks: self.starting_stacks.clone(),
            dealer: self.dealer,
            game_state: self.game_state.clone(),
            cards: self.cards.clone(),
        }
    }
}

impl<M: GameModule> std::fmt::Debug for Hand<M>
where
    M::State: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hand")
            .field("game", &self.game)
            .field("rules_version", &self.rules_version)
            .field("seat_count", &self.seat_count)
            .field("teams", &self.teams)
            .field("starting_stacks", &self.starting_stacks)
            .field("dealer", &self.dealer)
            .field("game_state", &self.game_state)
            .field("cards", &self.cards)
            .finish()
    }
}

impl<M: GameModule> PartialEq for Hand<M>
where
    M::State: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.game == other.game
            && self.rules_version == other.rules_version
            && self.seat_count == other.seat_count
            && self.teams == other.teams
            && self.starting_stacks == other.starting_stacks
            && self.dealer == other.dealer
            && self.game_state == other.game_state
            && self.cards == other.cards
    }
}

impl<M: GameModule> Eq for Hand<M> where M::State: Eq {}

/// The durable run and hand state of one table's game flow (`phase`,
/// `dealer`, `hand`, `scores`, `pinned`).
///
/// `Clone`, `Debug`, `PartialEq` and `Eq` are implemented by hand for
/// the same reason as [`FlowAction`]. Serde derives bound the module's
/// associated types the same way (#276).
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(bound(
    serialize = "M::Config: serde::Serialize, M::State: serde::Serialize",
    deserialize = "M::Config: serde::Deserialize<'de>, M::State: serde::Deserialize<'de>"
))]
pub struct GameFlow<M: GameModule> {
    config: M::Config,
    teams: [u8; MAX_SEATS],
    dealer: Seat,
    scores: [u32; MAX_SEATS],
    hand_no: u32,
    phase: FlowPhase,
    hand: Option<Hand<M>>,
    turn_token: u64,
}

/// A module the flow drives needs a `Clone` config and state: the flow
/// clones the head on every action, so a transaction retry can reuse the
/// same pre-drawn entropy and still produce the same decision.
impl<M: GameModule> GameFlow<M>
where
    M::Config: Clone,
    M::State: Clone,
{
    /// A new run for `module`'s game: lobby, dealer at seat 1, no scores,
    /// hand 1 to come. `config` is the run's variant options, `teams` the
    /// team per seat position (`0` is unteamed).
    #[must_use]
    pub fn new(config: M::Config, teams: [u8; MAX_SEATS]) -> Self {
        Self {
            config,
            teams,
            dealer: Seat(1),
            scores: [0; MAX_SEATS],
            hand_no: 1,
            phase: FlowPhase::Lobby,
            hand: None,
            turn_token: 0,
        }
    }

    /// The run's variant options.
    #[must_use]
    pub const fn config(&self) -> &M::Config {
        &self.config
    }

    /// Replace the run's variant options between hands (#42). The hand
    /// in progress — if any — keeps the config it was dealt under: each
    /// hand's state carries its own copy, dealt from this config at
    /// `start_hand`. Callers must refuse the change mid-hand.
    pub fn set_config(&mut self, config: M::Config) {
        self.config = config;
    }

    /// The team per seat position (`0` is unteamed).
    #[must_use]
    pub const fn teams(&self) -> [u8; MAX_SEATS] {
        self.teams
    }

    /// The dealer for the current or next hand; rotates each hand.
    #[must_use]
    pub const fn dealer(&self) -> Seat {
        self.dealer
    }

    /// Run points per seat position: `scores()[n - 1]` is seat `n`'s total.
    #[must_use]
    pub const fn scores(&self) -> [u32; MAX_SEATS] {
        self.scores
    }

    /// The current hand number within the run, starting at 1.
    #[must_use]
    pub const fn hand_no(&self) -> u32 {
        self.hand_no
    }

    /// The hand's phase.
    #[must_use]
    pub const fn phase(&self) -> FlowPhase {
        self.phase
    }

    /// The pinned hand, if one is in progress.
    #[must_use]
    pub const fn hand(&self) -> Option<&Hand<M>> {
        self.hand.as_ref()
    }

    /// The per-hand turn token: 0 between hands, 1 from the deal, then
    /// one higher per game action. The command processor uses it for
    /// stale-turn detection once it wires the flow (#73).
    #[must_use]
    pub const fn turn_token(&self) -> u64 {
        self.turn_token
    }

    /// Whether `seat` plays in the current hand.
    #[must_use]
    pub fn is_seated(&self, seat: Seat) -> bool {
        self.hand
            .as_ref()
            .is_some_and(|hand| seat.0 >= 1 && seat.0 <= hand.seat_count)
    }

    /// Apply one action. On success the result is the next state with its
    /// events (and the deal's audit record, if it dealt); on refusal
    /// nothing changes.
    ///
    /// # Errors
    ///
    /// Returns the [`FlowError`] for the first precondition that fails.
    pub fn apply(
        &self,
        module: &M,
        action: FlowAction<M>,
        entropy: &mut dyn Entropy,
    ) -> Result<FlowOutcome<M>, FlowError<M>> {
        match action {
            FlowAction::StartHand {
                seat_count,
                starting_stacks,
            } => {
                if self.phase != FlowPhase::Lobby {
                    return Err(FlowError::NotLobby);
                }
                if seat_count < 2 {
                    return Err(FlowError::TooFewSeats);
                }
                if seat_count > MAX_SEATS as u8 {
                    return Err(FlowError::TooManySeats);
                }
                if starting_stacks.len() != usize::from(seat_count)
                    || (1..=seat_count).any(|n| !starting_stacks.contains_key(&Seat(n)))
                {
                    return Err(FlowError::BadStartingStacks);
                }
                // The run's dealer may sit above this hand's seat count
                // (the previous hand played more seats): wrap it into
                // the new hand's seats so no hand starts with an
                // unseated dealer.
                let dealer = dealer_within(self.dealer, seat_count);
                let mut next = self.clone();
                next.dealer = dealer;
                next.hand = Some(Hand {
                    game: M::NAME,
                    rules_version: M::RULES_VERSION,
                    seat_count,
                    teams: self.teams,
                    starting_stacks,
                    dealer,
                    game_state: None,
                    cards: None,
                });
                next.phase = FlowPhase::Dealing;
                Ok(FlowOutcome {
                    events: vec![FlowEvent::HandStarted {
                        hand_no: self.hand_no,
                        game: M::NAME,
                        rules_version: M::RULES_VERSION,
                        dealer,
                        seat_count,
                    }],
                    state: next,
                    audit: None,
                })
            }
            FlowAction::Deal => {
                if self.phase != FlowPhase::Dealing {
                    return Err(FlowError::NotDealing);
                }
                let Some(hand) = &self.hand else {
                    return Err(FlowError::NotDealing);
                };
                // The deal plays the hand's pinned starting stacks
                // (#288): a chip game deals the stacks its table holds,
                // so the escrow the deal posts is the members' chips.
                // Score-only games ignore the stacks in their default
                // `deal_with_stacks` and deal as before. The hand's
                // pinned dealer goes in too (#79): a module with a
                // dealer/button seat deals that seat instead of drawing
                // one from entropy, so the run's rotating dealer (and a
                // leader's `MoveDealer`) is the button the blinds hang
                // off.
                let stacks: Vec<u64> = (1..=hand.seat_count)
                    .map(|seat| hand.starting_stacks.get(&Seat(seat)).copied().unwrap_or(0))
                    .collect();
                let dealt = module
                    .deal_with_dealer(&self.config, hand.seat_count, &stacks, hand.dealer, entropy)
                    .map_err(FlowError::Module)?;
                let mut next = self.clone();
                let mut next_hand = hand.clone();
                next_hand.game_state = Some(dealt.transition.state);
                next_hand.cards = Some(dealt.transition.cards);
                next.hand = Some(next_hand);
                next.phase = FlowPhase::Playing;
                next.turn_token = 1;
                // The deal's module events travel with the outcome
                // (#288): a Hold'em deal posts the blinds, and a deal
                // that runs the hand out at once can close streets too.
                // The service reads them for the ledger write-through.
                // The `Dealt` marker closes the step, as before.
                let mut events: Vec<FlowEvent<M>> = dealt
                    .transition
                    .events
                    .into_iter()
                    .map(FlowEvent::Game)
                    .collect();
                events.push(FlowEvent::Dealt {
                    hand_no: self.hand_no,
                });
                Ok(FlowOutcome {
                    events,
                    state: next,
                    audit: Some(dealt.record),
                })
            }
            FlowAction::Game { seat, action } => {
                if self.phase != FlowPhase::Playing {
                    return Err(FlowError::NotPlaying);
                }
                if !self.is_seated(seat) {
                    return Err(FlowError::NotSeated(seat));
                }
                let Some(hand) = &self.hand else {
                    return Err(FlowError::NotPlaying);
                };
                let (Some(game_state), Some(cards)) =
                    (hand.game_state.as_ref(), hand.cards.as_ref())
                else {
                    return Err(FlowError::NotPlaying);
                };
                let transition = module
                    .apply(game_state, cards, seat, &action)
                    .map_err(FlowError::Module)?;
                let mut next = self.clone();
                let mut next_hand = hand.clone();
                next_hand.game_state = Some(transition.state);
                next_hand.cards = Some(transition.cards);
                next.hand = Some(next_hand);
                next.turn_token = self.turn_token.checked_add(1).ok_or(FlowError::Overflow)?;
                Ok(FlowOutcome {
                    events: transition.events.into_iter().map(FlowEvent::Game).collect(),
                    state: next,
                    audit: None,
                })
            }
            FlowAction::Settle { winner } => {
                if self.phase != FlowPhase::Playing {
                    return Err(FlowError::NotPlaying);
                }
                if !self.is_seated(winner) {
                    return Err(FlowError::NotSeated(winner));
                }
                let Some(hand) = &self.hand else {
                    return Err(FlowError::NotPlaying);
                };
                let Some(game_state) = hand.game_state.as_ref() else {
                    return Err(FlowError::NotPlaying);
                };
                if !module.is_complete(game_state) {
                    return Err(FlowError::HandNotComplete);
                }
                let mut next = self.clone();
                let index = usize::from(winner.0 - 1);
                next.scores[index] = self.scores[index]
                    .checked_add(1)
                    .ok_or(FlowError::Overflow)?;
                next.phase = FlowPhase::Settled;
                Ok(FlowOutcome {
                    events: vec![FlowEvent::HandSettled {
                        hand_no: self.hand_no,
                        winner,
                    }],
                    state: next,
                    audit: None,
                })
            }
            FlowAction::Abort => {
                if !matches!(self.phase, FlowPhase::Dealing | FlowPhase::Playing) {
                    return Err(FlowError::NotPlaying);
                }
                if self.hand.is_none() {
                    return Err(FlowError::NotPlaying);
                }
                // The hand is void: no winner is credited, the scores
                // from completed hands are kept, the hand number and
                // the dealer are unchanged, and the run returns to the
                // lobby for a redeal.
                let mut next = self.clone();
                next.hand = None;
                next.phase = FlowPhase::Lobby;
                next.turn_token = 0;
                Ok(FlowOutcome {
                    events: vec![FlowEvent::HandAborted {
                        hand_no: self.hand_no,
                    }],
                    state: next,
                    audit: None,
                })
            }
            FlowAction::MoveDealer { dealer } => {
                // The dealer must be a seat in play: one of the hand's
                // seats while a hand is in progress, any seat number
                // between hands (the next hand wraps it into its seats
                // at `StartHand`).
                let seats = self
                    .hand
                    .as_ref()
                    .map_or(MAX_SEATS as u8, |hand| hand.seat_count);
                if dealer.0 < 1 || dealer.0 > seats {
                    return Err(FlowError::NotSeated(dealer));
                }
                let mut next = self.clone();
                next.dealer = dealer;
                Ok(FlowOutcome {
                    events: vec![FlowEvent::DealerMoved {
                        hand_no: self.hand_no,
                        dealer,
                    }],
                    state: next,
                    audit: None,
                })
            }
            FlowAction::NextHand => {
                if self.phase != FlowPhase::Settled {
                    return Err(FlowError::NotSettled);
                }
                let mut next = self.clone();
                next.hand_no = self.hand_no.checked_add(1).ok_or(FlowError::Overflow)?;
                // Rotate one seat clockwise within the seats the hand
                // just played: the dealer of the next hand is always a
                // seat that was in play.
                let seats = self
                    .hand
                    .as_ref()
                    .map_or(MAX_SEATS as u8, |hand| hand.seat_count);
                next.dealer = Seat(self.dealer.0 % seats + 1);
                next.hand = None;
                next.phase = FlowPhase::Lobby;
                next.turn_token = 0;
                Ok(FlowOutcome {
                    events: vec![FlowEvent::NextHand {
                        hand_no: next.hand_no,
                        dealer: next.dealer,
                    }],
                    state: next,
                    audit: None,
                })
            }
        }
    }
}

impl<M: GameModule> Clone for GameFlow<M>
where
    M::Config: Clone,
    M::State: Clone,
{
    fn clone(&self) -> Self {
        Self {
            config: self.config.clone(),
            teams: self.teams,
            dealer: self.dealer,
            scores: self.scores,
            hand_no: self.hand_no,
            phase: self.phase,
            hand: self.hand.clone(),
            turn_token: self.turn_token,
        }
    }
}

impl<M: GameModule> std::fmt::Debug for GameFlow<M>
where
    M::Config: std::fmt::Debug,
    M::State: std::fmt::Debug,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GameFlow")
            .field("config", &self.config)
            .field("teams", &self.teams)
            .field("dealer", &self.dealer)
            .field("scores", &self.scores)
            .field("hand_no", &self.hand_no)
            .field("phase", &self.phase)
            .field("hand", &self.hand)
            .field("turn_token", &self.turn_token)
            .finish()
    }
}

impl<M: GameModule> PartialEq for GameFlow<M>
where
    M::Config: PartialEq,
    M::State: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.config == other.config
            && self.teams == other.teams
            && self.dealer == other.dealer
            && self.scores == other.scores
            && self.hand_no == other.hand_no
            && self.phase == other.phase
            && self.hand == other.hand
            && self.turn_token == other.turn_token
    }
}

impl<M: GameModule> Eq for GameFlow<M>
where
    M::Config: Eq,
    M::State: Eq,
{
}

#[cfg(test)]
mod tests {
    use super::dealer_within;
    use dekki_rules_core::Seat;

    /// The wrap `StartHand` relies on when a hand plays fewer seats than
    /// the previous one: a dealer above the new seat count wraps into it
    /// instead of starting a hand nobody deals.
    #[test]
    fn dealer_wraps_into_the_seats_in_play() {
        assert_eq!(dealer_within(Seat(1), 2), Seat(1));
        assert_eq!(dealer_within(Seat(2), 2), Seat(2));
        assert_eq!(dealer_within(Seat(3), 2), Seat(1));
        assert_eq!(dealer_within(Seat(4), 2), Seat(2));
        assert_eq!(dealer_within(Seat(4), 4), Seat(4));
        assert_eq!(dealer_within(Seat(10), 10), Seat(10));
        assert_eq!(dealer_within(Seat(10), 6), Seat(4));
    }
}
