//! Game-flow routing for the table service (#73, game-flow `act` slice).
//!
//! The service holds one [`GameRun`] per table run: the [`GameFlow`] for
//! the selected game, behind an enum because the flow is generic over the
//! module. [`FlowState`] pairs the run with the hand's seat map
//! (flow seats are compacted `1..=seat_count`; the table's seat numbers
//! can have gaps) and the hand ID. The machine drives it:
//! `BeginHand` starts the flow and deals, `Act` applies one
//! [`FlowAction::Game`](dekki_table::flow::FlowAction::Game) through the
//! module, and the turn token comes from the flow.
//!
//! The flow itself is modelled (`spec/GameFlow.tla`, `PlayStep` / `Deal` /
//! phase ordering; TLC passes on this base), so this module adds no new
//! model: it wires the modelled flow to the wire commands, the way the
//! flow's docs assign the command-processor wiring to the table service.
//!
//! **Settlement write-through (#288).** A Hold'em hand plays with the
//! table's real stacks: the deal draws them from the hand's pinned
//! starting stacks (see [`GameModule::deal_with_dealer`](dekki_rules_core::GameModule::deal_with_dealer)),
//! and each flow step reports its chip movements ([`ChipMovement`]) —
//! the blinds the deal posted, each call or wager, and any uncalled
//! excess a street close returned — so the machine can commit them to
//! the ledger in event order. [`GameRun::settlement_awards`] reports the
//! completed hand's awards for `EndHand`. The settlement itself is
//! modelled in `spec/SettlementIntegration.tla` (TLC passes on this
//! base); this module only translates the modelled steps into the
//! machine's ledger calls.
//!
//! Two boundaries are deliberate:
//!
//! * **Entropy.** Deals draw from [`RequestEntropy`]: `StdRng` (ChaCha)
//!   seeded with the request [`Context`](dekki_table::command::Context)
//!   seed, which the service draws once per request from the OS CSPRNG.
//!   A transaction retry reuses the same `Context`, so it reproduces the
//!   same deal; the shuffle never depends on `DeterministicEntropy`
//!   (SplitMix64), which the rules core reserves for tests and replays.
//! * **Errors.** Module errors can name card faces (Hearts and Big Two
//!   `CardNotInHand`), which must never reach a client or a log (#101),
//!   so the service never surfaces a module error's `Display`. Every
//!   refusal is mapped to a [`FlowRefusal`] with a fixed card-free
//!   message, a wire status and an [`ErrorReason`].
//!
//! **Public card events (#452).** An `act` commits its public card
//! actions — face-up plays, board deals and showdown reveals — as
//! [`PublicCards`], derived through the shared rail projection (#55); see
//! `public_cards`. Wagers still commit only `SessionChanged` and their
//! chip entries.
//!
//! The flow's rotating dealer is passed into the deal (#79): Hold'em
//! deals that seat as the button and Euchre as the dealer, so a
//! leader's move-deal and the per-hand rotation are the button the
//! blinds hang off. A Hold'em dealer seat holding no chips refuses as
//! a dead button; the proper dead-button big-blind advance for
//! bust/join cases (`docs/rules/holdem.md` §2.3) still needs
//! big-blind tracking the flow does not carry.
//!
//! What this slice does not do: `wager` and `rule_progress` events;
//! public card events at the deal (Euchre's upcard is in the snapshot,
//! not an event); shuffle-audit storage (the deal's `DeckShuffled`
//! record is dropped — no audit store exists yet, so the `HandStarted`
//! shuffle commitment stays empty as before); and the timer fallback
//! (`automatic_action` wiring awaits the stored deadline in #75).

use std::cmp::Reverse;
use std::collections::BTreeMap;

use dekki_game_bigtwo::{
    Action as BigTwoAction, BigTwo, BigTwoConfig, BigTwoError, BigTwoState, Event as BigTwoEvent,
    OpeningRule, SeatView as BigTwoSeatView, choose_action as big_two_choose_action, hand_result,
};
use dekki_game_euchre::{
    Action as EuchreAction, Config as EuchreConfig, Error as EuchreError, Euchre,
    Event as EuchreEvent, Phase as EuchrePhase, State as EuchreState,
    rules::{Team, score_hand, team_of},
};
use dekki_game_hearts::{
    Action as HeartsAction, Error as HeartsError, Event as HeartsEvent, Hearts, HeartsRules,
    Phase as HeartsPhase, State as HeartsState, computer_action as hearts_computer_action,
};
use dekki_game_holdem::{
    Action as HoldemAction, Config as HoldemConfig, Error as HoldemError, Event as HoldemEvent,
    Holdem, Outcome, Phase as HoldemPhase, State as HoldemState, Street as HoldemStreet,
    pots::Pot as HoldemPot,
};
use dekki_proto::v1::{
    AllInOption, CallOption, Card as ProtoCard, CardSelection, Empty, ErrorReason, GameRules,
    GameScore, HandView, LegalAction, MemberAmount, PlayedCards, Pot as ProtoPot, TrumpOptions,
    WagerOption, game_rules::Settings as WireSettings, legal_action::Action as WireLegalAction,
};
use dekki_rules_core::{Card, Entropy, GameModule, HandCards, Rank, Seat, Suit, Zone};
use dekki_table::{
    StatusClass,
    flow::{FlowAction, FlowError, FlowEvent, FlowOutcome, FlowPhase, GameFlow, MAX_SEATS},
    lifecycle::{Game, MemberId},
    seating::computer_seat,
};
use rand::{RngCore, SeedableRng, rngs::StdRng};

/// Request-scoped entropy for deals. See the module docs.
pub struct RequestEntropy(StdRng);

impl RequestEntropy {
    /// A ChaCha stream seeded with the request context seed (256 bits of
    /// OS entropy drawn once per request).
    #[must_use]
    pub fn from_seed(seed: [u8; 32]) -> Self {
        Self(StdRng::from_seed(seed))
    }
}

impl Entropy for RequestEntropy {
    fn next_u64(&mut self) -> u64 {
        self.0.next_u64()
    }

    fn fill_bytes(&mut self, out: &mut [u8]) {
        self.0.fill_bytes(out);
    }
}

/// Why the flow refused a command: the wire status, the machine-readable
/// reason and a fixed card-free message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FlowRefusal {
    /// The Connect/gRPC status class.
    pub status: StatusClass,
    /// The machine-readable reason carried in `ErrorInfo`.
    pub reason: ErrorReason,
    /// A fixed message with no card faces, seats beyond numbers, or
    /// other private data.
    pub message: &'static str,
}

impl std::fmt::Display for FlowRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.message)
    }
}

impl std::error::Error for FlowRefusal {}

impl FlowRefusal {
    /// No hand is in progress on this table.
    #[must_use]
    pub const fn no_hand() -> Self {
        Self {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "no hand is in progress",
        }
    }

    /// The action names a hand other than the current one.
    #[must_use]
    pub const fn wrong_hand() -> Self {
        Self {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "the action names a different hand",
        }
    }

    /// The actor holds no seat in the current hand.
    #[must_use]
    pub const fn not_seated() -> Self {
        Self {
            status: StatusClass::PermissionDenied,
            reason: ErrorReason::NotAuthorized,
            message: "you are not seated in this hand",
        }
    }

    /// The selected rules name no known game or version.
    #[must_use]
    pub const fn invalid_rules() -> Self {
        Self {
            status: StatusClass::InvalidArgument,
            reason: ErrorReason::Unspecified,
            message: "unknown or versionless game rules",
        }
    }

    /// A turn action whose game slot does not match the hand's game.
    #[must_use]
    pub const fn wrong_game() -> Self {
        Self {
            status: StatusClass::InvalidArgument,
            reason: ErrorReason::Unspecified,
            message: "turn action does not match the hand's game",
        }
    }

    /// The hand is complete but has no single winner to credit (a tie
    /// the per-game rules do not break).
    #[must_use]
    pub const fn no_winner() -> Self {
        Self {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::Unspecified,
            message: "the hand has no single winner to credit",
        }
    }
}

/// Map a flow refusal onto a [`FlowRefusal`], refining the module error
/// per game. The flow-level arms follow [`FlowError::status`]; the
/// module arms never copy the module error's `Display` (it can name a
/// card face).
fn flow_refusal<M: GameModule>(
    error: FlowError<M>,
    map_module: impl FnOnce(&M::Error) -> FlowRefusal,
) -> FlowRefusal {
    match error {
        FlowError::NotSeated(_) => FlowRefusal {
            status: StatusClass::PermissionDenied,
            reason: ErrorReason::NotAuthorized,
            message: "seat is not in this hand",
        },
        FlowError::Overflow => FlowRefusal {
            status: StatusClass::OutOfRange,
            reason: ErrorReason::Unspecified,
            message: "a table counter would overflow",
        },
        FlowError::NotLobby => FlowRefusal {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "a hand can only start between hands",
        },
        FlowError::NotDealing => FlowRefusal {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "the hand is not being dealt",
        },
        FlowError::NotPlaying => FlowRefusal {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "no hand is in play",
        },
        FlowError::NotSettled => FlowRefusal {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "the hand has not settled",
        },
        FlowError::HandNotComplete => FlowRefusal {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "the hand is not complete",
        },
        FlowError::TooFewSeats => FlowRefusal {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "at least two seats are needed to start a hand",
        },
        FlowError::TooManySeats => FlowRefusal {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "a hand holds at most ten seats",
        },
        FlowError::BadStartingStacks => FlowRefusal {
            status: StatusClass::FailedPrecondition,
            reason: ErrorReason::InvalidPhase,
            message: "every seat needs a starting stack",
        },
        FlowError::Module(error) => map_module(&error),
    }
}

/// A Hearts refusal, card-free. `CardNotInHand` and `DuplicatePassCard`
/// name the card in their `Display`; the message here never does.
fn hearts_refusal(error: &HeartsError) -> FlowRefusal {
    use StatusClass::FailedPrecondition as Pre;
    match error {
        HeartsError::NotYourTurn(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::NotYourTurn,
            message: "it is not your turn",
        },
        HeartsError::CardNotInHand(_, _) | HeartsError::DuplicatePassCard(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::IllegalCard,
            message: "the card is not in your hand",
        },
        HeartsError::IllegalPlay(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::IllegalCard,
            message: "the play is not legal now",
        },
        HeartsError::NotPassing | HeartsError::NotPlaying | HeartsError::HandComplete => {
            FlowRefusal {
                status: Pre,
                reason: ErrorReason::InvalidPhase,
                message: "the hand is not in that phase",
            }
        }
        HeartsError::AlreadyPassed(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::InvalidPhase,
            message: "you already passed this hand",
        },
        HeartsError::NotSeated(_) => FlowRefusal {
            status: StatusClass::PermissionDenied,
            reason: ErrorReason::NotAuthorized,
            message: "seat is not in this hand",
        },
        HeartsError::WrongSeatCount => FlowRefusal {
            status: StatusClass::InvalidArgument,
            reason: ErrorReason::Unspecified,
            message: "hearts needs exactly four seats",
        },
        HeartsError::WrongMatch | HeartsError::Card(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::Unspecified,
            message: "the hand refused the action",
        },
    }
}

/// A Euchre refusal, card-free.
fn euchre_refusal(error: &EuchreError) -> FlowRefusal {
    use StatusClass::FailedPrecondition as Pre;
    match error {
        EuchreError::NotYourTurn(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::NotYourTurn,
            message: "it is not your turn",
        },
        EuchreError::IllegalAction => FlowRefusal {
            status: Pre,
            reason: ErrorReason::IllegalCard,
            message: "that action is not legal now",
        },
        EuchreError::NotSeated(_) => FlowRefusal {
            status: StatusClass::PermissionDenied,
            reason: ErrorReason::NotAuthorized,
            message: "seat is not in this hand",
        },
        EuchreError::WrongSeatCount => FlowRefusal {
            status: StatusClass::InvalidArgument,
            reason: ErrorReason::Unspecified,
            message: "euchre needs exactly four seats",
        },
        EuchreError::InvalidTargetScore => FlowRefusal::invalid_rules(),
        EuchreError::Card(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::Unspecified,
            message: "the hand refused the action",
        },
    }
}

/// A Big Two refusal, card-free. `CardNotInHand` names the card in its
/// `Display`; the message here never does.
fn big_two_refusal(error: &BigTwoError) -> FlowRefusal {
    use StatusClass::FailedPrecondition as Pre;
    match error {
        BigTwoError::NotYourTurn(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::NotYourTurn,
            message: "it is not your turn",
        },
        BigTwoError::CardNotInHand(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::IllegalCard,
            message: "the card is not in your hand",
        },
        BigTwoError::IllegalCombination
        | BigTwoError::WrongCardCount
        | BigTwoError::MissingOpeningCard
        | BigTwoError::DoesNotBeatCurrent => FlowRefusal {
            status: Pre,
            reason: ErrorReason::IllegalCard,
            message: "the play is not a legal combination",
        },
        BigTwoError::CannotPassOnLead => FlowRefusal {
            status: Pre,
            reason: ErrorReason::IllegalCard,
            message: "cannot pass on a fresh lead",
        },
        BigTwoError::HandComplete | BigTwoError::AlreadyPassed(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::InvalidPhase,
            message: "the hand is not in that phase",
        },
        BigTwoError::HandIncomplete => FlowRefusal {
            status: Pre,
            reason: ErrorReason::InvalidPhase,
            message: "the hand is not complete",
        },
        BigTwoError::SeatCount(_) => FlowRefusal {
            status: StatusClass::InvalidArgument,
            reason: ErrorReason::Unspecified,
            message: "Big Two needs exactly four seats",
        },
        BigTwoError::Card(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::Unspecified,
            message: "the hand refused the action",
        },
    }
}

/// A Hold'em refusal, card-free.
fn holdem_refusal(error: &HoldemError) -> FlowRefusal {
    use StatusClass::FailedPrecondition as Pre;
    match error {
        HoldemError::NotYourTurn(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::NotYourTurn,
            message: "it is not your turn",
        },
        HoldemError::IllegalAction => FlowRefusal {
            status: Pre,
            reason: ErrorReason::IllegalWager,
            message: "that action is not legal now",
        },
        HoldemError::HandComplete => FlowRefusal {
            status: Pre,
            reason: ErrorReason::InvalidPhase,
            message: "the hand is complete",
        },
        HoldemError::NotSeated(_) => FlowRefusal {
            status: StatusClass::PermissionDenied,
            reason: ErrorReason::NotAuthorized,
            message: "seat is not in this hand",
        },
        HoldemError::InvalidBlinds
        | HoldemError::InvalidStartingStack
        | HoldemError::WrongSeatCount
        | HoldemError::BadStacks => FlowRefusal::invalid_rules(),
        HoldemError::TooFewPlayers => FlowRefusal {
            status: Pre,
            reason: ErrorReason::InvalidPhase,
            message: "at least two seated players need chips to start a hand",
        },
        HoldemError::DeadButtonUnsupported => FlowRefusal {
            status: Pre,
            reason: ErrorReason::InvalidPhase,
            message: "the button seat holds no chips (dead-button advance is #161)",
        },
        HoldemError::Overflow => FlowRefusal {
            status: StatusClass::OutOfRange,
            reason: ErrorReason::Unspecified,
            message: "chip arithmetic overflowed",
        },
        HoldemError::Pots(_) | HoldemError::Eval(_) | HoldemError::Card(_) => FlowRefusal {
            status: Pre,
            reason: ErrorReason::Unspecified,
            message: "the hand refused the action",
        },
    }
}

/// One chip movement a flow step produced, for the ledger write-through
/// (#288). The order is the module's event order: a street close can
/// return uncalled excess to a seat that committed in the same step, so
/// a refund must never be applied before its commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipMovement {
    /// `seat` committed `amount` chips to the pot (a blind, call or wager).
    Commit {
        /// The seat that paid.
        seat: Seat,
        /// Chips committed.
        amount: u64,
    },
    /// `amount` chips of uncalled excess returned to `seat`.
    Refund {
        /// The seat the excess returns to.
        seat: Seat,
        /// Chips returned.
        amount: u64,
    },
}

/// The chip movements a Hold'em flow step's events produced, in event
/// order (#288): a blind, call or wager commits chips to the pot; a
/// street close returns uncalled excess to its owner. Checks, folds,
/// board deals, fold wins and showdowns move no chips at this step —
/// the awards settle at `EndHand`.
fn holdem_movements(events: &[FlowEvent<Holdem>]) -> Vec<ChipMovement> {
    let mut movements = Vec::new();
    for event in events {
        if let FlowEvent::Game(game) = event {
            match game {
                HoldemEvent::BlindPosted { seat, amount }
                | HoldemEvent::Called { seat, amount, .. }
                | HoldemEvent::Wagered { seat, amount, .. } => {
                    if *amount > 0 {
                        movements.push(ChipMovement::Commit {
                            seat: *seat,
                            amount: *amount,
                        });
                    }
                }
                HoldemEvent::StreetClosed {
                    uncalled_return: Some((seat, amount)),
                    ..
                } if *amount > 0 => {
                    movements.push(ChipMovement::Refund {
                        seat: *seat,
                        amount: *amount,
                    });
                }
                _ => {}
            }
        }
    }
    movements
}

/// The result of one game action: the next run, the chip movements its
/// events produced (#288) and its public card actions (#452).
#[derive(Debug)]
pub struct GameStep {
    /// The run after the action.
    pub run: GameRun,
    /// Chip movements, in event order. Hold'em only.
    pub movements: Vec<ChipMovement>,
    /// Public card actions, in event order: plays, then board, then
    /// reveals.
    pub public: Vec<PublicCards>,
}

/// The module events among a flow step's events.
fn game_events<M: GameModule>(events: &[FlowEvent<M>]) -> impl Iterator<Item = &M::Event> {
    events.iter().filter_map(|event| match event {
        FlowEvent::Game(game) => Some(game),
        _ => None,
    })
}

/// One public card action a game step produced (#452), with only the
/// faces the rail projection (#55) shows everyone. The live event read
/// and the hand replay deliver these as they are, so a participant sees
/// no face here that the table's public view does not already show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PublicCards {
    /// `seat` played `cards` face up to the trick or the table, in play
    /// order.
    Played {
        /// The playing seat.
        seat: Seat,
        /// The faces played.
        cards: Vec<Card>,
    },
    /// Cards that stay in `seat`'s hand became public: a Hold'em showdown
    /// shows a contender's hole cards. Canonical card order.
    Revealed {
        /// The seat whose cards were revealed.
        seat: Seat,
        /// The revealed faces.
        cards: Vec<Card>,
    },
    /// Community cards were dealt face up, in deal order.
    Board {
        /// The new board faces.
        cards: Vec<Card>,
    },
}

/// The public card actions of one game step, derived through the shared
/// visibility projection ([`dekki_rules_core::project`] with
/// [`Viewer::Rail`]), never from the module's own idea of what is public.
///
/// * **Plays.** `plays` are the module's reported plays, `(seat, cards)`
///   in event order. A play is projected at the moment the cards land in
///   the trick: the pre-step cards with the played cards moved from the
///   seat's hand to [`Zone::Trick`]. Only faces the rail sees there are
///   kept. Looking only at the post-step cards would miss a trick's last
///   card, which the same step sweeps into the hidden won pile.
/// * **Reveals and board.** Faces the rail sees after the step but not
///   before. A newly public card still in a seat's hand is a reveal
///   (showdown); a newly public card on the board is a board deal. Any
///   other newly public card is a play already reported above, or is
///   ignored: deny by default.
///
/// Every face in the result is one the module's
/// [`GameModule::card_visible`] authorizes for the rail, so private
/// passes, burns, the kitty, discards and folded or mucked hole cards
/// never appear.
fn public_cards<M: GameModule>(
    module: &M,
    before: Option<(&M::State, &HandCards)>,
    after: Option<(&M::State, &HandCards)>,
    plays: Vec<(Seat, Vec<Card>)>,
) -> Vec<PublicCards> {
    use dekki_rules_core::{Viewer, project};
    use std::collections::BTreeSet;

    let Some((before_state, before_cards)) = before else {
        return Vec::new();
    };
    let mut public = Vec::new();
    let mut played = BTreeSet::new();
    for (seat, cards) in plays {
        let mut landed = before_cards.clone();
        if cards.iter().any(|card| {
            landed
                .move_card(*card, Zone::Hand(seat), Zone::Trick)
                .is_err()
        }) {
            // The module's report does not match the cards: show nothing.
            continue;
        }
        let view = project(module, before_state, &landed, Viewer::Rail);
        let visible: BTreeSet<Card> = view
            .zone(Zone::Trick)
            .map(|zone| zone.visible.iter().copied().collect())
            .unwrap_or_default();
        let faces: Vec<Card> = cards
            .into_iter()
            .filter(|card| visible.contains(card))
            .collect();
        if !faces.is_empty() {
            played.extend(faces.iter().copied());
            public.push(PublicCards::Played { seat, cards: faces });
        }
    }

    let Some((after_state, after_cards)) = after else {
        return public;
    };
    let seen: BTreeSet<Card> = project(module, before_state, before_cards, Viewer::Rail)
        .visible_cards()
        .collect();
    let now = project(module, after_state, after_cards, Viewer::Rail);
    let fresh = |card: &Card| !seen.contains(card) && !played.contains(card);
    // Board faces in deal order: the board is dealt face up in order, so
    // the order of the board's own cards is public.
    let board_faces: BTreeSet<Card> = now
        .zone(Zone::Board)
        .map(|zone| zone.visible.iter().copied().filter(fresh).collect())
        .unwrap_or_default();
    let board: Vec<Card> = after_cards
        .order()
        .iter()
        .copied()
        .filter(|card| board_faces.contains(card))
        .collect();
    if !board.is_empty() {
        public.push(PublicCards::Board { cards: board });
    }
    for zone in &now.zones {
        if let Zone::Hand(seat) = zone.zone {
            let cards: Vec<Card> = zone.visible.iter().copied().filter(fresh).collect();
            if !cards.is_empty() {
                public.push(PublicCards::Revealed { seat, cards });
            }
        }
    }
    public
}

/// The pre- and post-step module state and cards of a flow, for
/// [`public_cards`].
fn hand_of<M>(flow: &GameFlow<M>) -> Option<(&M::State, &HandCards)>
where
    M: GameModule,
    M::Config: Clone,
    M::State: Clone,
{
    let hand = flow.hand()?;
    Some((hand.game_state()?, hand.cards()?))
}

/// One decoded turn action: the per-game wire slot, already mapped onto
/// the module's action. The slot must match the hand's game; a mismatch
/// is refused by [`GameRun::apply_game`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnAction {
    /// A Hearts turn action.
    Hearts(HeartsAction),
    /// A Euchre turn action.
    Euchre(EuchreAction),
    /// A Big Two turn action.
    BigTwo(BigTwoAction),
    /// A Hold'em turn action.
    Holdem(HoldemAction),
}

/// The engine card for a wire card, or `None` when the rank or suit is
/// not a real card. The wire rank is the face value (2-14); the wire
/// suit is 1-4 in canonical order.
#[must_use]
pub fn card_from_proto(card: &ProtoCard) -> Option<Card> {
    let rank = Rank::ALL
        .get(usize::try_from(card.rank - 2).ok()?)
        .copied()?;
    let suit = Suit::ALL
        .get(usize::try_from(card.suit - 1).ok()?)
        .copied()?;
    Some(Card::new(rank, suit))
}

/// The wire card for an engine card.
#[must_use]
pub fn card_to_proto(card: Card) -> ProtoCard {
    ProtoCard {
        rank: rank_to_proto(card.rank()),
        suit: suit_to_proto(card.suit()),
    }
}

fn rank_to_proto(rank: Rank) -> i32 {
    match rank {
        Rank::Two => 2,
        Rank::Three => 3,
        Rank::Four => 4,
        Rank::Five => 5,
        Rank::Six => 6,
        Rank::Seven => 7,
        Rank::Eight => 8,
        Rank::Nine => 9,
        Rank::Ten => 10,
        Rank::Jack => 11,
        Rank::Queen => 12,
        Rank::King => 13,
        Rank::Ace => 14,
    }
}

/// The engine suit for a wire suit value, or `None` when it is not a
/// real suit.
#[must_use]
pub fn suit_from_proto(value: i32) -> Option<Suit> {
    Suit::ALL.get(usize::try_from(value - 1).ok()?).copied()
}

/// The wire suit for an engine suit.
#[must_use]
pub fn suit_to_proto(suit: Suit) -> i32 {
    match suit {
        Suit::Clubs => 1,
        Suit::Diamonds => 2,
        Suit::Hearts => 3,
        Suit::Spades => 4,
    }
}

/// One table run's game flow: the flow for the selected game, behind an
/// enum because [`GameFlow`] is generic over the module.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum GameRun {
    /// A Hearts run.
    Hearts(GameFlow<Hearts>),
    /// A Euchre run.
    Euchre(GameFlow<Euchre>),
    /// A Big Two run.
    BigTwo(GameFlow<BigTwo>),
    /// A Hold'em run. Boxed: the Hold'em flow is the largest variant by
    /// far (a full deck plus pots), and an unboxed enum would carry its
    /// size in every run.
    Holdem(Box<GameFlow<Holdem>>),
}

impl GameRun {
    /// The game this run plays.
    #[must_use]
    pub const fn game(&self) -> Game {
        match self {
            Self::Hearts(_) => Game::Hearts,
            Self::Euchre(_) => Game::Euchre,
            Self::BigTwo(_) => Game::BigTwo,
            Self::Holdem(_) => Game::Holdem,
        }
    }

    /// The run's hand phase.
    #[must_use]
    pub fn phase(&self) -> FlowPhase {
        match self {
            Self::Hearts(flow) => flow.phase(),
            Self::Euchre(flow) => flow.phase(),
            Self::BigTwo(flow) => flow.phase(),
            Self::Holdem(flow) => flow.phase(),
        }
    }

    /// The per-hand turn token: 0 between hands, 1 from the deal, then
    /// one higher per game action.
    #[must_use]
    pub fn turn_token(&self) -> u64 {
        match self {
            Self::Hearts(flow) => flow.turn_token(),
            Self::Euchre(flow) => flow.turn_token(),
            Self::BigTwo(flow) => flow.turn_token(),
            Self::Holdem(flow) => flow.turn_token(),
        }
    }

    /// The current hand number within the run, starting at 1.
    #[must_use]
    pub fn hand_no(&self) -> u32 {
        match self {
            Self::Hearts(flow) => flow.hand_no(),
            Self::Euchre(flow) => flow.hand_no(),
            Self::BigTwo(flow) => flow.hand_no(),
            Self::Holdem(flow) => flow.hand_no(),
        }
    }

    /// Run points per seat position: `scores()[n - 1]` is seat `n`'s total.
    #[must_use]
    pub fn scores(&self) -> [u32; MAX_SEATS] {
        match self {
            Self::Hearts(flow) => flow.scores(),
            Self::Euchre(flow) => flow.scores(),
            Self::BigTwo(flow) => flow.scores(),
            Self::Holdem(flow) => flow.scores(),
        }
    }

    /// The team per seat position (`0` is unteamed). Euchre pins the
    /// fixed opposite teams (seats 1 and 3 vs 2 and 4); the other games
    /// do not team.
    #[must_use]
    pub fn teams(&self) -> [u8; MAX_SEATS] {
        match self {
            Self::Hearts(flow) => flow.teams(),
            Self::Euchre(flow) => flow.teams(),
            Self::BigTwo(flow) => flow.teams(),
            Self::Holdem(flow) => flow.teams(),
        }
    }

    /// A new run for `game` under `rules`: the module's config from the
    /// wire settings, defaulting every unset numeric field to the
    /// module's default (0 means default, as `HeartsRules` documents).
    /// A settings block for a different game, or a rules version other
    /// than the module's, is refused.
    ///
    /// # Errors
    ///
    /// [`FlowRefusal::invalid_rules`] for an unknown version, a
    /// mismatched settings block, or an out-of-range option.
    pub fn new(game: Game, rules: &GameRules) -> Result<Self, FlowRefusal> {
        let version: u32 = rules
            .rules_version
            .parse()
            .map_err(|_| FlowRefusal::invalid_rules())?;
        match game {
            Game::Hearts => {
                if version != Hearts::RULES_VERSION {
                    return Err(FlowRefusal::invalid_rules());
                }
                let config = match &rules.settings {
                    None => HeartsRules::default(),
                    Some(WireSettings::Hearts(settings)) => HeartsRules {
                        target_score: settings.target_score,
                    },
                    Some(_) => return Err(FlowRefusal::invalid_rules()),
                };
                Ok(Self::Hearts(GameFlow::new(config, [0; MAX_SEATS])))
            }
            Game::Euchre => {
                if version != Euchre::RULES_VERSION {
                    return Err(FlowRefusal::invalid_rules());
                }
                let defaults = EuchreConfig::default();
                let config = match &rules.settings {
                    None => defaults,
                    Some(WireSettings::Euchre(settings)) => {
                        let target_score = match u8::try_from(settings.target_score) {
                            Ok(0) => defaults.target_score,
                            Ok(score) => score,
                            Err(_) => return Err(FlowRefusal::invalid_rules()),
                        };
                        EuchreConfig {
                            target_score,
                            stick_the_dealer: settings.stick_the_dealer,
                            allow_defend_alone: settings.allow_defend_alone,
                        }
                    }
                    Some(_) => return Err(FlowRefusal::invalid_rules()),
                };
                let mut teams = [0; MAX_SEATS];
                teams[0] = 1;
                teams[1] = 2;
                teams[2] = 1;
                teams[3] = 2;
                Ok(Self::Euchre(GameFlow::new(config, teams)))
            }
            Game::BigTwo => {
                if version != BigTwo::RULES_VERSION {
                    return Err(FlowRefusal::invalid_rules());
                }
                let config = match &rules.settings {
                    None => BigTwoConfig::default(),
                    Some(WireSettings::BigTwo(settings)) => BigTwoConfig {
                        opening: OpeningRule::ThreeOfDiamonds,
                        three_diamonds_every_hand: settings.three_diamonds_every_hand,
                        stop_on_first_out: settings.stop_on_first_out,
                    },
                    Some(_) => return Err(FlowRefusal::invalid_rules()),
                };
                Ok(Self::BigTwo(GameFlow::new(config, [0; MAX_SEATS])))
            }
            Game::Holdem => {
                if version != Holdem::RULES_VERSION {
                    return Err(FlowRefusal::invalid_rules());
                }
                let defaults = HoldemConfig::default();
                let config = match &rules.settings {
                    None => defaults,
                    Some(WireSettings::HoldEm(settings)) => HoldemConfig {
                        small_blind: nonzero_or(settings.small_blind, defaults.small_blind),
                        big_blind: nonzero_or(settings.big_blind, defaults.big_blind),
                        starting_stack: nonzero_or(
                            settings.starting_stack,
                            defaults.starting_stack,
                        ),
                    },
                    Some(_) => return Err(FlowRefusal::invalid_rules()),
                };
                if config.validate().is_err() {
                    return Err(FlowRefusal::invalid_rules());
                }
                Ok(Self::Holdem(Box::new(GameFlow::new(
                    config,
                    [0; MAX_SEATS],
                ))))
            }
        }
    }

    /// Start the next hand on this run and deal it, in one step: a
    /// settled run first moves to the lobby (`NextHand`, rotating the
    /// dealer), then `StartHand` pins the seats and stacks and `Deal`
    /// shuffles through the module. The deal's audit record is dropped
    /// (no audit store exists yet — see the module docs); the dealt
    /// hand is visible in the view. The second result is the deal's chip
    /// movements for the ledger write-through (#288): the blinds the deal
    /// posted, and any uncalled excess a run-out at deal time returned.
    ///
    /// # Errors
    ///
    /// The [`FlowRefusal`] for the first precondition that fails: the
    /// run is mid-hand, the seat count does not fit the game, fewer than
    /// two seats hold chips, or the module refuses the deal.
    pub fn start_hand(
        self,
        seat_count: u8,
        starting_stacks: BTreeMap<Seat, u64>,
        entropy: &mut dyn Entropy,
    ) -> Result<(Self, Vec<ChipMovement>), FlowRefusal> {
        match self {
            Self::Hearts(flow) => Ok((
                Self::Hearts(
                    start_flow(
                        flow,
                        &Hearts,
                        seat_count,
                        starting_stacks,
                        entropy,
                        hearts_refusal,
                    )?
                    .state,
                ),
                Vec::new(),
            )),
            Self::Euchre(flow) => Ok((
                Self::Euchre(
                    start_flow(
                        flow,
                        &Euchre,
                        seat_count,
                        starting_stacks,
                        entropy,
                        euchre_refusal,
                    )?
                    .state,
                ),
                Vec::new(),
            )),
            Self::BigTwo(mut flow) => {
                // Under the official rule (`three_diamonds_every_hand == false`),
                // hand 1 opens with 3♦ and every later hand is led by the
                // previous settled hand's 1st-place finisher with any legal
                // combination. When `three_diamonds_every_hand == true` (or
                // there is no prior settled winner), 3♦ opens the hand.
                let mut config = *flow.config();
                config.opening = if config.three_diamonds_every_hand {
                    OpeningRule::ThreeOfDiamonds
                } else {
                    let prev_winner = (flow.phase() == FlowPhase::Settled)
                        .then(|| flow.hand())
                        .flatten()
                        .and_then(|hand| {
                            hand_result(hand.game_state()?, hand.cards()?)
                                .and_then(|result| result.winner())
                        });
                    match prev_winner {
                        Some(winner) => OpeningRule::PreviousWinnerLeads(winner),
                        None => OpeningRule::ThreeOfDiamonds,
                    }
                };
                flow.set_config(config);
                Ok((
                    Self::BigTwo(
                        start_flow(
                            flow,
                            &BigTwo,
                            seat_count,
                            starting_stacks,
                            entropy,
                            big_two_refusal,
                        )?
                        .state,
                    ),
                    Vec::new(),
                ))
            }
            Self::Holdem(flow) => {
                let dealt = start_flow(
                    *flow,
                    &Holdem,
                    seat_count,
                    starting_stacks,
                    entropy,
                    holdem_refusal,
                )?;
                let movements = holdem_movements(&dealt.events);
                Ok((Self::Holdem(Box::new(dealt.state)), movements))
            }
        }
    }

    /// Apply one game action by `seat` through the module: the
    /// `PlayStep` of `spec/GameFlow.tla`. The module enforces the turn
    /// and the legality; this only routes. A turn action whose slot does
    /// not match the hand's game is refused. The [`GameStep`] carries the
    /// step's chip movements for the ledger write-through (#288) — the
    /// call or wager the action posted, and any uncalled excess the
    /// street close returned — and its public card actions (#452).
    ///
    /// # Errors
    ///
    /// The [`FlowRefusal`] for the refusal: not the seat's turn, an
    /// illegal card or combination, a hand that is not in play, or a
    /// mismatched game slot.
    pub fn apply_game(
        self,
        seat: Seat,
        action: &TurnAction,
        entropy: &mut dyn Entropy,
    ) -> Result<GameStep, FlowRefusal> {
        match (self, action) {
            (Self::Hearts(flow), TurnAction::Hearts(action)) => {
                let outcome = flow
                    .apply(
                        &Hearts,
                        FlowAction::Game {
                            seat,
                            action: action.clone(),
                        },
                        entropy,
                    )
                    .map_err(|error| flow_refusal(error, hearts_refusal))?;
                let plays = game_events(&outcome.events)
                    .filter_map(|event| match event {
                        HeartsEvent::Played { seat, card } => Some((*seat, vec![*card])),
                        _ => None,
                    })
                    .collect();
                let public = public_cards(&Hearts, hand_of(&flow), hand_of(&outcome.state), plays);
                Ok(GameStep {
                    run: Self::Hearts(outcome.state),
                    movements: Vec::new(),
                    public,
                })
            }
            (Self::Euchre(flow), TurnAction::Euchre(action)) => {
                let outcome = flow
                    .apply(
                        &Euchre,
                        FlowAction::Game {
                            seat,
                            action: *action,
                        },
                        entropy,
                    )
                    .map_err(|error| flow_refusal(error, euchre_refusal))?;
                let plays = game_events(&outcome.events)
                    .filter_map(|event| match event {
                        EuchreEvent::Played { seat, card } => Some((*seat, vec![*card])),
                        _ => None,
                    })
                    .collect();
                let public = public_cards(&Euchre, hand_of(&flow), hand_of(&outcome.state), plays);
                Ok(GameStep {
                    run: Self::Euchre(outcome.state),
                    movements: Vec::new(),
                    public,
                })
            }
            (Self::BigTwo(flow), TurnAction::BigTwo(action)) => {
                let outcome = flow
                    .apply(
                        &BigTwo,
                        FlowAction::Game {
                            seat,
                            action: action.clone(),
                        },
                        entropy,
                    )
                    .map_err(|error| flow_refusal(error, big_two_refusal))?;
                let plays = game_events(&outcome.events)
                    .filter_map(|event| match event {
                        BigTwoEvent::Played { seat, cards, .. } => Some((*seat, cards.clone())),
                        _ => None,
                    })
                    .collect();
                let public = public_cards(&BigTwo, hand_of(&flow), hand_of(&outcome.state), plays);
                Ok(GameStep {
                    run: Self::BigTwo(outcome.state),
                    movements: Vec::new(),
                    public,
                })
            }
            (Self::Holdem(flow), TurnAction::Holdem(action)) => {
                let outcome = flow
                    .apply(
                        &Holdem,
                        FlowAction::Game {
                            seat,
                            action: *action,
                        },
                        entropy,
                    )
                    .map_err(|error| flow_refusal(error, holdem_refusal))?;
                let movements = holdem_movements(&outcome.events);
                // Hold'em plays no cards from a hand; the board and the
                // showdown reveal come from the projection diff.
                let public =
                    public_cards(&Holdem, hand_of(&flow), hand_of(&outcome.state), Vec::new());
                Ok(GameStep {
                    run: Self::Holdem(Box::new(outcome.state)),
                    movements,
                    public,
                })
            }
            _ => Err(FlowRefusal::wrong_game()),
        }
    }

    /// The seat to act now, if any: the seat whose legal actions are
    /// non-empty. Every module returns no actions for a seat that is not
    /// to act, so the scan finds the acting seat without per-game turn
    /// fields; a complete hand, or a hand with no cards yet, has none.
    #[must_use]
    pub fn acting_seat(&self) -> Option<Seat> {
        match self {
            Self::Hearts(flow) => acting_seat_for(flow, &Hearts),
            Self::Euchre(flow) => acting_seat_for(flow, &Euchre),
            Self::BigTwo(flow) => acting_seat_for(flow, &BigTwo),
            Self::Holdem(flow) => acting_seat_for(flow, &Holdem),
        }
    }

    /// The computer move to apply now, if the acting seat is a computer
    /// seat (#1564, `spec/ComputerSeats.tla`): the acting seat and its
    /// [`TurnAction`], chosen by the game's pure strategy from that
    /// seat's own view plus the engine's legal actions, so it sees no
    /// other hand and no deck order. `computer_seats` are flow seats
    /// (compacted `1..=seat_count`, as in [`FlowState`]), pinned for
    /// the hand by the caller. The caller applies the action through
    /// [`Self::apply_game`] like a human move — a real move with public
    /// card events, not a timeout fallback — after its pacing delay
    /// and turn-token check, which stay with the machine slice.
    ///
    /// `None` when no hand is in play, the hand is complete, the acting
    /// seat is human, or the game has no computer strategy yet (Big Two
    /// #1564 and Hearts #1563 are wired; Euchre and Hold'em are not).
    /// Deterministic: repeated calls on the same state return the same
    /// action.
    #[must_use]
    pub fn computer_action(&self, computer_seats: &[Seat]) -> Option<(Seat, TurnAction)> {
        match self {
            Self::Hearts(flow) => {
                let (state, cards) = hand_of(flow)?;
                let (seat, action) = hearts_computer_action(state, cards, computer_seats)?;
                Some((seat, TurnAction::Hearts(action)))
            }
            Self::BigTwo(flow) => {
                let seat = acting_seat_for(flow, &BigTwo)?;
                if !computer_seats.contains(&seat) {
                    return None;
                }
                let (state, cards) = hand_of(flow)?;
                let legal = BigTwo.legal_actions(state, cards, seat);
                let view = BigTwoSeatView::new(state, cards, seat);
                let action = big_two_choose_action(&view, &legal)?;
                Some((seat, TurnAction::BigTwo(action)))
            }
            Self::Euchre(_) | Self::Holdem(_) => None,
        }
    }

    /// The dealer for the current or next hand; rotates each hand.
    #[must_use]
    pub fn dealer(&self) -> Seat {
        match self {
            Self::Hearts(flow) => flow.dealer(),
            Self::Euchre(flow) => flow.dealer(),
            Self::BigTwo(flow) => flow.dealer(),
            Self::Holdem(flow) => flow.dealer(),
        }
    }

    /// Whether the current hand's module state reports the hand
    /// complete. `false` when no hand is dealt or the module state is
    /// absent.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        match self {
            Self::Hearts(flow) => is_complete_for(flow, &Hearts),
            Self::Euchre(flow) => is_complete_for(flow, &Euchre),
            Self::BigTwo(flow) => is_complete_for(flow, &BigTwo),
            Self::Holdem(flow) => is_complete_for(flow, &Holdem),
        }
    }

    /// The run-point winner of the current hand, if it is complete and
    /// has a single winner. The caller is the service's `EndHand`: a
    /// finished hand settles by crediting this seat one run point. The
    /// rules are per game, from the module state:
    /// * Hold'em: a fold win credits the sole remaining contender; a
    ///   showdown credits the largest award, ties to the lowest seat
    ///   (awards are seats-ascending).
    /// * Hearts: the lowest hand score (fewest points taken); ties to
    ///   the lowest seat. A moon-shooter scores −26, so they win the
    ///   hand.
    /// * Big Two: the first seat in the finishing order.
    /// * Euchre: the team that won the hand, credited to its lowest
    ///   seat (seats 1 and 3 are team one, 2 and 4 team two; the team's
    ///   points are summed in the view, so either seat credits the
    ///   team).
    ///
    /// Returns `None` when the hand is not complete, or when no single
    /// winner exists (a tie the rules above do not break — unreachable
    /// for the shipped games, whose completion always names one).
    #[must_use]
    pub fn winner(&self) -> Option<Seat> {
        match self {
            Self::Hearts(flow) => {
                let state = flow.hand()?.game_state()?;
                let scores = state.hand_scores?;
                scores
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, score)| *score)
                    .map(|(index, _)| Seat(u8::try_from(index + 1).unwrap_or(u8::MAX)))
            }
            Self::Euchre(flow) => {
                let state = flow.hand()?.game_state()?;
                let maker = state.maker?;
                let maker_team = team_of(maker);
                let (one, two) = score_hand(
                    maker_team,
                    state.tricks[maker_team.index()],
                    state.alone.is_some(),
                    state.defender_alone.is_some(),
                );
                let winning = if one > two {
                    Team::One
                } else if two > one {
                    Team::Two
                } else {
                    return None;
                };
                Some(match winning {
                    Team::One => Seat(1),
                    Team::Two => Seat(2),
                })
            }
            Self::BigTwo(flow) => {
                let hand = flow.hand()?;
                let (state, cards) = (hand.game_state()?, hand.cards()?);
                hand_result(state, cards).and_then(|result| result.winner())
            }
            Self::Holdem(flow) => {
                let state = flow.hand()?.game_state()?;
                match &state.outcome {
                    Some(Outcome::FoldWin { winner, .. }) => Some(*winner),
                    Some(Outcome::Showdown(showdown)) => showdown
                        .awards
                        .iter()
                        .min_by_key(|(seat, amount)| (Reverse(*amount), *seat))
                        .map(|(seat, _)| *seat),
                    None => None,
                }
            }
        }
    }

    /// The completed hand's per-seat scores (#86), index `seat - 1`, or
    /// `None` when the hand is not complete. Hearts reports its hand
    /// scores (points taken; a moon-shooter scores -26), Euchre the
    /// team points credited to each team's lowest seat (the grouping
    /// in [`FlowState::hand_game_scores`] sums teamed seats, so the
    /// partner carries 0), and Big Two / Hold'em the winner point the
    /// settle credits. Read before `end_hand`: settling clears the
    /// module state these come from.
    #[must_use]
    pub fn hand_scores(&self) -> Option<Vec<i64>> {
        if !self.is_complete() {
            return None;
        }
        let mut points = vec![0i64; MAX_SEATS];
        match self {
            Self::Hearts(flow) => {
                let scores = flow.hand()?.game_state()?.hand_scores?;
                for (slot, score) in points.iter_mut().zip(scores) {
                    *slot = i64::from(score);
                }
            }
            Self::Euchre(flow) => {
                let state = flow.hand()?.game_state()?;
                let maker = state.maker?;
                let maker_team = team_of(maker);
                let (one, two) = score_hand(
                    maker_team,
                    state.tricks[maker_team.index()],
                    state.alone.is_some(),
                    state.defender_alone.is_some(),
                );
                points[0] = i64::from(one);
                points[1] = i64::from(two);
            }
            Self::BigTwo(_) | Self::Holdem(_) => {
                let winner = self.winner()?;
                *points.get_mut(usize::from(winner.0.checked_sub(1)?))? = 1;
            }
        }
        Some(points)
    }

    /// The chip awards the completed Hold'em hand settles (#288): a fold
    /// win pays the whole pot to its winner, a showdown pays the pot
    /// credits with the odd-chip rule. `None` when the hand is not a
    /// completed Hold'em hand — another game, or no outcome yet — so the
    /// caller refunds instead of settling.
    #[must_use]
    pub fn settlement_awards(&self) -> Option<Vec<(Seat, u64)>> {
        match self {
            Self::Holdem(flow) => {
                let state = flow.hand()?.game_state()?;
                match &state.outcome {
                    Some(Outcome::FoldWin { winner, amount }) => Some(vec![(*winner, *amount)]),
                    Some(Outcome::Showdown(showdown)) => Some(showdown.awards.clone()),
                    None => None,
                }
            }
            _ => None,
        }
    }

    /// The Hold'em hand's current per-seat stacks, in seat order
    /// (`None` for another game, or before the deal). The machine's
    /// settlement test reads the completed hand's stacks as the oracle
    /// for the ledger stacks after `EndHand`.
    #[cfg(test)]
    #[must_use]
    pub fn holdem_stacks(&self) -> Option<Vec<u64>> {
        match self {
            Self::Holdem(flow) => {
                let state = flow.hand()?.game_state()?;
                Some(state.stacks[..usize::from(state.seat_count)].to_vec())
            }
            _ => None,
        }
    }

    /// End the hand in progress: a finished hand settles (the winner is
    /// credited one run point), an unfinished hand aborts (void, no
    /// winner) so the next hand can start. A hand still being dealt
    /// aborts too. Between hands there is nothing to end.
    ///
    /// # Errors
    ///
    /// The [`FlowRefusal`] for the refusal: a complete hand with no
    /// single winner to credit, or a flow refusal from the settle or
    /// abort step.
    pub fn end_hand(self, entropy: &mut dyn Entropy) -> Result<Self, FlowRefusal> {
        let phase = self.phase();
        match phase {
            FlowPhase::Playing => {
                if self.is_complete() {
                    self.settle(entropy)
                } else {
                    self.abort(entropy)
                }
            }
            FlowPhase::Dealing => self.abort(entropy),
            FlowPhase::Settled | FlowPhase::Lobby => Ok(self),
        }
    }

    /// Settle the finished hand, crediting its winner one run point.
    ///
    /// # Errors
    ///
    /// [`FlowRefusal::no_winner`] when the hand is not complete or has
    /// no single winner; otherwise the flow refusal from the settle
    /// step.
    pub fn settle(self, entropy: &mut dyn Entropy) -> Result<Self, FlowRefusal> {
        let winner = self.winner().ok_or_else(FlowRefusal::no_winner)?;
        match self {
            Self::Hearts(flow) => Ok(Self::Hearts(apply_flow(
                flow,
                &Hearts,
                FlowAction::Settle { winner },
                entropy,
                hearts_refusal,
            )?)),
            Self::Euchre(flow) => Ok(Self::Euchre(apply_flow(
                flow,
                &Euchre,
                FlowAction::Settle { winner },
                entropy,
                euchre_refusal,
            )?)),
            Self::BigTwo(flow) => Ok(Self::BigTwo(apply_flow(
                flow,
                &BigTwo,
                FlowAction::Settle { winner },
                entropy,
                big_two_refusal,
            )?)),
            Self::Holdem(flow) => Ok(Self::Holdem(Box::new(apply_flow(
                *flow,
                &Holdem,
                FlowAction::Settle { winner },
                entropy,
                holdem_refusal,
            )?))),
        }
    }

    /// Void the unfinished hand and return to the lobby for a redeal.
    ///
    /// # Errors
    ///
    /// The [`FlowRefusal`] from the abort step.
    pub fn abort(self, entropy: &mut dyn Entropy) -> Result<Self, FlowRefusal> {
        match self {
            Self::Hearts(flow) => Ok(Self::Hearts(apply_flow(
                flow,
                &Hearts,
                FlowAction::Abort,
                entropy,
                hearts_refusal,
            )?)),
            Self::Euchre(flow) => Ok(Self::Euchre(apply_flow(
                flow,
                &Euchre,
                FlowAction::Abort,
                entropy,
                euchre_refusal,
            )?)),
            Self::BigTwo(flow) => Ok(Self::BigTwo(apply_flow(
                flow,
                &BigTwo,
                FlowAction::Abort,
                entropy,
                big_two_refusal,
            )?)),
            Self::Holdem(flow) => Ok(Self::Holdem(Box::new(apply_flow(
                *flow,
                &Holdem,
                FlowAction::Abort,
                entropy,
                holdem_refusal,
            )?))),
        }
    }

    /// Move the dealer button to `dealer`, in any phase.
    ///
    /// # Errors
    ///
    /// The [`FlowRefusal`] from the move step (the seat is not in this
    /// hand).
    pub fn move_dealer(self, dealer: Seat, entropy: &mut dyn Entropy) -> Result<Self, FlowRefusal> {
        match self {
            Self::Hearts(flow) => Ok(Self::Hearts(apply_flow(
                flow,
                &Hearts,
                FlowAction::MoveDealer { dealer },
                entropy,
                hearts_refusal,
            )?)),
            Self::Euchre(flow) => Ok(Self::Euchre(apply_flow(
                flow,
                &Euchre,
                FlowAction::MoveDealer { dealer },
                entropy,
                euchre_refusal,
            )?)),
            Self::BigTwo(flow) => Ok(Self::BigTwo(apply_flow(
                flow,
                &BigTwo,
                FlowAction::MoveDealer { dealer },
                entropy,
                big_two_refusal,
            )?)),
            Self::Holdem(flow) => Ok(Self::Holdem(Box::new(apply_flow(
                *flow,
                &Holdem,
                FlowAction::MoveDealer { dealer },
                entropy,
                holdem_refusal,
            )?))),
        }
    }

    /// Replace the Euchre variant options for the next hand (#42).
    /// Only meaningful on a Euchre run; the caller must refuse the
    /// change mid-hand — the hand in progress keeps the config it was
    /// dealt under, and this only retargets the next deal.
    ///
    /// # Errors
    ///
    /// [`FlowRefusal::invalid_rules`] when this run is not Euchre, or
    /// the config is invalid (a zero target score, or defending alone,
    /// which the v1 module refuses).
    pub fn set_euchre_config(&mut self, config: EuchreConfig) -> Result<(), FlowRefusal> {
        config
            .validate()
            .map_err(|_| FlowRefusal::invalid_rules())?;
        match self {
            Self::Euchre(flow) => {
                flow.set_config(config);
                Ok(())
            }
            _ => Err(FlowRefusal::invalid_rules()),
        }
    }

    /// Replace the Big Two variant options for the next hand (#550).
    /// Only meaningful on a Big Two run; the caller must refuse the
    /// change mid-hand — the hand in progress keeps the config it was
    /// dealt under, and this only retargets the next deal.
    ///
    /// # Errors
    ///
    /// [`FlowRefusal::invalid_rules`] when this run is not Big Two.
    pub fn set_big_two_config(
        &mut self,
        three_diamonds_every_hand: bool,
        stop_on_first_out: bool,
    ) -> Result<(), FlowRefusal> {
        match self {
            Self::BigTwo(flow) => {
                let mut config = *flow.config();
                config.three_diamonds_every_hand = three_diamonds_every_hand;
                config.stop_on_first_out = stop_on_first_out;
                flow.set_config(config);
                Ok(())
            }
            _ => Err(FlowRefusal::invalid_rules()),
        }
    }
}

/// Whether the hand `flow` holds reports complete through `module`.
/// `false` when no hand is dealt or the module state is absent.
fn is_complete_for<M: GameModule>(flow: &GameFlow<M>, module: &M) -> bool
where
    M::Config: Clone,
    M::State: Clone,
{
    flow.hand()
        .and_then(|hand| hand.game_state())
        .is_some_and(|state| module.is_complete(state))
}

/// Apply one flow action to `flow`, mapping refusals through the
/// module's refusal function. Pure: the caller commits the returned
/// flow.
fn apply_flow<M: GameModule>(
    flow: GameFlow<M>,
    module: &M,
    action: FlowAction<M>,
    entropy: &mut dyn Entropy,
    map_module: impl Fn(&M::Error) -> FlowRefusal,
) -> Result<GameFlow<M>, FlowRefusal>
where
    M::Config: Clone,
    M::State: Clone,
{
    flow.apply(module, action, entropy)
        .map(|outcome| outcome.state)
        .map_err(|error| flow_refusal(error, map_module))
}

/// Start and deal one hand on `flow`, moving a settled run to the lobby
/// first. Pure: the caller commits the returned flow. The returned
/// outcome carries the deal's events, so the caller can drive the
/// ledger write-through from them (#288).
fn start_flow<M: GameModule>(
    flow: GameFlow<M>,
    module: &M,
    seat_count: u8,
    starting_stacks: BTreeMap<Seat, u64>,
    entropy: &mut dyn Entropy,
    map_module: impl Fn(&M::Error) -> FlowRefusal,
) -> Result<FlowOutcome<M>, FlowRefusal>
where
    M::Config: Clone,
    M::State: Clone,
{
    let mut flow = flow;
    if flow.phase() == FlowPhase::Settled {
        flow = flow
            .apply(module, FlowAction::NextHand, entropy)
            .map_err(|error| flow_refusal(error, &map_module))?
            .state;
    }
    flow = flow
        .apply(
            module,
            FlowAction::StartHand {
                seat_count,
                starting_stacks,
            },
            entropy,
        )
        .map_err(|error| flow_refusal(error, &map_module))?
        .state;
    flow.apply(module, FlowAction::Deal, entropy)
        .map_err(|error| flow_refusal(error, &map_module))
}

/// The acting seat of `flow`, via the legal-actions scan.
fn acting_seat_for<M: GameModule>(flow: &GameFlow<M>, module: &M) -> Option<Seat>
where
    M::Config: Clone,
    M::State: Clone,
{
    let hand = flow.hand()?;
    let (state, cards) = (hand.game_state()?, hand.cards()?);
    (1..=hand.seat_count())
        .map(Seat)
        .find(|seat| !module.legal_actions(state, cards, *seat).is_empty())
}

/// A proto `0` means the module default; any other value is used as-is.
const fn nonzero_or(value: u64, default: u64) -> u64 {
    if value == 0 { default } else { value }
}

/// The game-flow state of one table run, held in [`SessionState`](crate::machine::SessionState).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FlowState {
    /// The run's flow for the selected game.
    pub run: GameRun,
    /// The members in flow-seat order: `hand_members[n - 1]` is the
    /// member in flow `Seat(n)` of the current (or most recent) hand.
    pub hand_members: Vec<MemberId>,
    /// The current hand's ID (`hand-<start cursor>`, matching the
    /// history projection), set at `BeginHand`.
    pub hand_id: String,
}

impl FlowState {
    /// The member in flow `seat`, if that seat plays in this hand.
    #[must_use]
    pub fn member_at(&self, seat: Seat) -> Option<MemberId> {
        seat.0
            .checked_sub(1)
            .and_then(|index| self.hand_members.get(usize::from(index)).copied())
    }

    /// The hand's computer flow seats (#1564): the compacted flow-seat
    /// index (`index + 1` in `hand_members`) of each seat held by a
    /// reserved computer id, in seat order. The table-seat number
    /// encoded in that id is deliberately not used — table seats can
    /// have gaps, flow seats cannot — so this is the single source of
    /// truth the machine pacing slice reads.
    #[must_use]
    pub fn computer_seats(&self) -> Vec<Seat> {
        self.hand_members
            .iter()
            .enumerate()
            .filter(|(_, member)| computer_seat(**member).is_some())
            .map(|(index, _)| Seat(u8::try_from(index + 1).unwrap_or(u8::MAX)))
            .collect()
    }

    /// The computer move to apply now, if the acting seat is one of
    /// this hand's computer seats (see [`Self::computer_seats`] and
    /// [`GameRun::computer_action`]). `None` for a human acting seat,
    /// no hand, a complete hand, or a game with no strategy yet.
    #[must_use]
    pub fn computer_action(&self) -> Option<(Seat, TurnAction)> {
        self.run.computer_action(&self.computer_seats())
    }

    /// The flow seat of `member` in this hand, if they play in it.
    #[must_use]
    pub fn seat_of(&self, member: MemberId) -> Option<Seat> {
        self.hand_members
            .iter()
            .position(|held| *held == member)
            .map(|index| Seat(u8::try_from(index + 1).unwrap_or(u8::MAX)))
    }

    /// The run's scores as wire [`GameScore`]s, in seat order. Teamed
    /// seats share one entry (Euchre: seats 1 and 3, seats 2 and 4),
    /// with the team's summed points; unteamed seats get one entry each.
    #[must_use]
    pub fn game_scores(&self) -> Vec<GameScore> {
        let scores: Vec<i64> = self.run.scores().iter().map(|s| i64::from(*s)).collect();
        self.group_scores(&scores)
    }

    /// The completed hand's scores as wire [`GameScore`]s (#86), grouped
    /// like [`Self::game_scores`], or empty when the hand is not
    /// complete. Read before `end_hand` settles the run.
    #[must_use]
    pub fn hand_game_scores(&self) -> Vec<GameScore> {
        match self.run.hand_scores() {
            Some(points) => self.group_scores(&points),
            None => Vec::new(),
        }
    }

    fn group_scores(&self, scores: &[i64]) -> Vec<GameScore> {
        let teams = self.run.teams();
        // Group key: a nonzero team groups its seats under one entry;
        // team 0 is unteamed, so each seat gets a unique negative key.
        let mut groups: Vec<(i64, Vec<String>, i64)> = Vec::new();
        for (index, member) in self.hand_members.iter().enumerate() {
            let team = teams[index];
            let key: i64 = if team == 0 {
                -1 - i64::try_from(index).unwrap_or(0)
            } else {
                i64::from(team)
            };
            let points = scores.get(index).copied().unwrap_or(0);
            if let Some(group) = groups.iter_mut().find(|(held, _, _)| *held == key) {
                group.1.push(member.0.to_string());
                group.2 += points;
            } else {
                groups.push((key, vec![member.0.to_string()], points));
            }
        }
        groups
            .into_iter()
            .map(|(_, member_ids, points)| GameScore { member_ids, points })
            .collect()
    }

    /// The authorized hand view for `viewer`, or `None` when no hand is
    /// dealt (between hands, or before the first hand). The view carries
    /// only what the viewer may see: their own cards, the public board
    /// and current play, and their own legal actions. `turn_deadline`
    /// stays absent: no deadline source exists until the host timer
    /// lands (#75), so absence means "no timer", never an invented
    /// deadline.
    #[must_use]
    pub fn hand_view(
        &self,
        viewer: MemberId,
        rules: &GameRules,
        game_run_id: &str,
    ) -> Option<HandView> {
        let viewer_seat = self.seat_of(viewer);
        match &self.run {
            GameRun::Hearts(flow) => flow.hand().and_then(|hand| {
                let (state, cards) = (hand.game_state()?, hand.cards()?);
                Some(hearts_view(
                    self,
                    state,
                    cards,
                    viewer_seat,
                    rules,
                    game_run_id,
                ))
            }),
            GameRun::Euchre(flow) => flow.hand().and_then(|hand| {
                let (state, cards) = (hand.game_state()?, hand.cards()?);
                Some(euchre_view(
                    self,
                    state,
                    cards,
                    viewer_seat,
                    rules,
                    game_run_id,
                ))
            }),
            GameRun::BigTwo(flow) => flow.hand().and_then(|hand| {
                let (state, cards) = (hand.game_state()?, hand.cards()?);
                Some(big_two_view(
                    self,
                    state,
                    cards,
                    viewer_seat,
                    rules,
                    game_run_id,
                ))
            }),
            GameRun::Holdem(flow) => flow.hand().and_then(|hand| {
                let (state, cards) = (hand.game_state()?, hand.cards()?);
                Some(holdem_view(
                    self,
                    state,
                    cards,
                    viewer_seat,
                    rules,
                    game_run_id,
                ))
            }),
        }
    }
}

/// The hand-view fields every game shares.
struct CommonView {
    acting_member_id: Option<String>,
    acting_seat_number: Option<u32>,
    own_cards: Vec<ProtoCard>,
    board: Vec<ProtoCard>,
}

fn common_view(
    state: &FlowState,
    cards: &HandCards,
    viewer_seat: Option<Seat>,
    acting_seat: Option<Seat>,
) -> CommonView {
    let acting_member = acting_seat.and_then(|seat| state.member_at(seat));
    CommonView {
        acting_member_id: acting_member.map(|member| member.0.to_string()),
        // A computer actor's table seat is the seat its reserved id
        // names (#1564); the flow does not know a member actor's
        // table seat (flow seats are compacted, table seats can have
        // gaps), so the session projection fills that case in.
        acting_seat_number: acting_member.and_then(computer_seat).map(u32::from),
        own_cards: viewer_seat
            .map(|seat| sorted_cards(cards.cards_in(Zone::Hand(seat))))
            .unwrap_or_default(),
        board: sorted_cards(cards.cards_in(Zone::Board)),
    }
}

/// Cards as wire cards, sorted by engine ID so the view is stable.
fn sorted_cards(cards: Vec<Card>) -> Vec<ProtoCard> {
    let mut cards = cards;
    cards.sort_by_key(|card| card.id());
    cards.into_iter().map(card_to_proto).collect()
}

/// The current trick as one `PlayedCards` per seat, in play order.
fn trick_play(state: &FlowState, trick: &[(Seat, Card)]) -> Vec<PlayedCards> {
    trick
        .iter()
        .filter_map(|(seat, card)| {
            state.member_at(*seat).map(|member| PlayedCards {
                member_id: member.0.to_string(),
                cards: vec![card_to_proto(*card)],
            })
        })
        .collect()
}

/// One card-selection action over `eligible` cards.
fn selection(eligible: Vec<Card>, min_cards: u32, max_cards: u32) -> LegalAction {
    LegalAction {
        action: Some(WireLegalAction::PlayCards(CardSelection {
            eligible_cards: sorted_cards(eligible),
            min_cards,
            max_cards,
        })),
    }
}

/// The Hearts hand view: stage from the hand phase, the current trick,
/// and the viewer's legal pass/play selections. A pass is one action
/// over the whole hand (choose any three); the engine enumerates the
/// 286 combinations, the view does not.
fn hearts_view(
    state: &FlowState,
    hand_state: &HeartsState,
    cards: &HandCards,
    viewer_seat: Option<Seat>,
    rules: &GameRules,
    game_run_id: &str,
) -> HandView {
    let stage = match hand_state.phase {
        HeartsPhase::Passing => "passing",
        HeartsPhase::Playing => "playing",
        HeartsPhase::Complete => "complete",
    };
    let common = common_view(state, cards, viewer_seat, state.run.acting_seat());
    let mut legal_actions = Vec::new();
    if let Some(seat) = viewer_seat {
        let actions = Hearts.legal_actions(hand_state, cards, seat);
        let mut plays = Vec::new();
        let mut passing = false;
        for action in actions {
            match action {
                HeartsAction::Pass(_) => passing = true,
                HeartsAction::Play(card) => plays.push(card),
            }
        }
        if passing {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::PassCards(CardSelection {
                    eligible_cards: common.own_cards.clone(),
                    min_cards: 3,
                    max_cards: 3,
                })),
            });
        }
        if !plays.is_empty() {
            legal_actions.push(selection(plays, 1, 1));
        }
    }
    HandView {
        hand_id: state.hand_id.clone(),
        rules: Some(rules.clone()),
        stage: stage.to_owned(),
        acting_member_id: common.acting_member_id,
        acting_seat_number: common.acting_seat_number,
        own_cards: common.own_cards,
        board: common.board,
        current_play: trick_play(state, &hand_state.trick),
        legal_actions,
        pots: vec![],
        shuffle_commitment: vec![],
        street_commitments: vec![],
        scores: state.game_scores(),
        game_run_id: game_run_id.to_owned(),
        turn_deadline_unix_ms: None,
        folded_member_ids: vec![],
        hand_contributions: vec![],
    }
}

/// The Euchre hand view: the upcard rides on the board while it is
/// still on the table (both bidding rounds); the trump choice covers
/// both naming a suit in round two and, with the upcard's suit as the
/// only eligible suit, ordering it up in round one — the client sends
/// `order_up` for that choice in round one. `go_alone` has no generic
/// slot: the maker sees only `pass_turn` in the declare-alone phase,
/// so going alone needs the per-game view — recorded on #73 as a wire
/// gap rather than invented here.
fn euchre_view(
    state: &FlowState,
    hand_state: &EuchreState,
    cards: &HandCards,
    viewer_seat: Option<Seat>,
    rules: &GameRules,
    game_run_id: &str,
) -> HandView {
    let stage = match hand_state.phase {
        EuchrePhase::BidRound1 => "bid-round-one",
        EuchrePhase::BidRound2 => "bid-round-two",
        EuchrePhase::DealerDiscard => "dealer-discard",
        EuchrePhase::DeclareAlone => "declare-alone",
        EuchrePhase::DeclareDefendAlone => "declare-defend-alone",
        EuchrePhase::Play => "play",
        EuchrePhase::Complete => "complete",
    };
    let mut common = common_view(state, cards, viewer_seat, state.run.acting_seat());
    if matches!(
        hand_state.phase,
        EuchrePhase::BidRound1 | EuchrePhase::BidRound2
    ) {
        common.board = vec![card_to_proto(hand_state.upcard)];
    }
    let mut legal_actions = Vec::new();
    if let Some(seat) = viewer_seat {
        let actions = Euchre.legal_actions(hand_state, cards, seat);
        let mut trump_suits = Vec::new();
        let mut order_up = false;
        let mut pass = false;
        let mut discards = Vec::new();
        let mut plays = Vec::new();
        for action in actions {
            match action {
                EuchreAction::OrderUp => order_up = true,
                EuchreAction::Pass => pass = true,
                EuchreAction::NameTrump(suit) => trump_suits.push(suit),
                EuchreAction::Discard(card) => discards.push(card),
                EuchreAction::GoAlone => {}
                EuchreAction::Play(card) => plays.push(card),
            }
        }
        if order_up {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::ChooseTrump(TrumpOptions {
                    eligible_suits: vec![suit_to_proto(hand_state.upcard.suit())],
                    may_go_alone: true,
                })),
            });
        }
        if !trump_suits.is_empty() {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::ChooseTrump(TrumpOptions {
                    eligible_suits: trump_suits
                        .iter()
                        .map(|suit| suit_to_proto(*suit))
                        .collect(),
                    may_go_alone: true,
                })),
            });
        }
        if !discards.is_empty() {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::Discard(CardSelection {
                    eligible_cards: sorted_cards(discards),
                    min_cards: 1,
                    max_cards: 1,
                })),
            });
        }
        if !plays.is_empty() {
            legal_actions.push(selection(plays, 1, 1));
        }
        if pass {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::PassTurn(Empty {})),
            });
        }
    }
    HandView {
        hand_id: state.hand_id.clone(),
        rules: Some(rules.clone()),
        stage: stage.to_owned(),
        acting_member_id: common.acting_member_id,
        acting_seat_number: common.acting_seat_number,
        own_cards: common.own_cards,
        board: common.board,
        current_play: trick_play(state, &hand_state.trick),
        legal_actions,
        pots: vec![],
        shuffle_commitment: vec![],
        street_commitments: vec![],
        scores: state.game_scores(),
        game_run_id: game_run_id.to_owned(),
        turn_deadline_unix_ms: None,
        folded_member_ids: vec![],
        hand_contributions: vec![],
    }
}

/// The Big Two hand view: the current combination as one play, and the
/// viewer's legal plays as one selection over the union of the cards in
/// any legal combination (the engine validates the chosen combination;
/// the exact pattern groups live in the per-game view).
fn big_two_view(
    state: &FlowState,
    hand_state: &BigTwoState,
    cards: &HandCards,
    viewer_seat: Option<Seat>,
    rules: &GameRules,
    game_run_id: &str,
) -> HandView {
    let stage = if hand_state.is_complete() {
        "complete"
    } else {
        "playing"
    };
    let common = common_view(state, cards, viewer_seat, state.run.acting_seat());
    let current_play = match hand_state.current_owner() {
        Some(owner) if !hand_state.current_play().is_empty() => state
            .member_at(owner)
            .map(|member| PlayedCards {
                member_id: member.0.to_string(),
                cards: sorted_cards(hand_state.current_play().to_vec()),
            })
            .into_iter()
            .collect(),
        _ => vec![],
    };
    let mut legal_actions = Vec::new();
    if let Some(seat) = viewer_seat {
        let actions = BigTwo.legal_actions(hand_state, cards, seat);
        let mut union: Vec<Card> = Vec::new();
        let mut pass = false;
        let mut min_len = usize::MAX;
        let mut max_len = 0;
        for action in actions {
            match action {
                BigTwoAction::Play(combination) => {
                    min_len = min_len.min(combination.len());
                    max_len = max_len.max(combination.len());
                    for card in combination {
                        if !union.contains(&card) {
                            union.push(card);
                        }
                    }
                }
                BigTwoAction::Pass => pass = true,
            }
        }
        if !union.is_empty() {
            legal_actions.push(selection(
                union,
                u32::try_from(min_len).unwrap_or(1),
                u32::try_from(max_len).unwrap_or(5),
            ));
        }
        if pass {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::PassTurn(Empty {})),
            });
        }
    }
    HandView {
        hand_id: state.hand_id.clone(),
        rules: Some(rules.clone()),
        stage: stage.to_owned(),
        acting_member_id: common.acting_member_id,
        acting_seat_number: common.acting_seat_number,
        own_cards: common.own_cards,
        board: common.board,
        current_play,
        legal_actions,
        pots: vec![],
        shuffle_commitment: vec![],
        street_commitments: vec![],
        scores: state.game_scores(),
        game_run_id: game_run_id.to_owned(),
        turn_deadline_unix_ms: None,
        folded_member_ids: vec![],
        hand_contributions: vec![],
    }
}

/// The member IDs of `seats` in this hand, skipping empty seats.
fn member_ids(state: &FlowState, seats: &[Seat]) -> Vec<String> {
    seats
        .iter()
        .filter_map(|seat| state.member_at(*seat))
        .map(|member| member.0.to_string())
        .collect()
}

/// A settled showdown pot on the wire: who it went to is the tied best
/// eligible hands, or the sole contributor a refund pot returns to (#367).
/// A refund pot sets `is_refund` (#79): its sole recipient may still be
/// listed eligible, so without the flag the wire cannot tell a sole
/// eligible refund recipient from a sole eligible winner.
fn settled_pot(state: &FlowState, pot: &HoldemPot) -> ProtoPot {
    ProtoPot {
        amount: pot.amount,
        eligible_member_ids: member_ids(state, &pot.eligible),
        winner_member_ids: match pot.refund_to {
            Some(seat) => member_ids(state, &[seat]),
            None => member_ids(state, &pot.winners),
        },
        is_refund: pot.refund_to.is_some(),
    }
}

/// The Hold'em hand view: the street as the stage, the board, the pots
/// and the street commitments from the module state, and the betting
/// options (with their ranges) as the legal actions.
fn holdem_view(
    state: &FlowState,
    hand_state: &HoldemState,
    cards: &HandCards,
    viewer_seat: Option<Seat>,
    rules: &GameRules,
    game_run_id: &str,
) -> HandView {
    let stage = if hand_state.phase == HoldemPhase::Complete {
        "complete"
    } else {
        match hand_state.street {
            HoldemStreet::Preflop => "preflop",
            HoldemStreet::Flop => "flop",
            HoldemStreet::Turn => "turn",
            HoldemStreet::River => "river",
        }
    };
    let common = common_view(state, cards, viewer_seat, state.run.acting_seat());
    let member_ids = |seats: &[Seat]| member_ids(state, seats);
    // In play: the pots as they stand, no winners yet. Complete: the
    // showdown's settled pots with who each went to (tied winners, or the
    // sole contributor of a refund pot), or for a fold win the one pot
    // the remaining member took. Settlement zeroes the contributions, so
    // the in-play pots are empty once the hand is complete (#367).
    let pots = match &hand_state.outcome {
        Some(Outcome::Showdown(showdown)) => showdown
            .pots
            .iter()
            .map(|pot| settled_pot(state, pot))
            .collect(),
        Some(Outcome::FoldWin { winner, amount }) => vec![ProtoPot {
            amount: *amount,
            eligible_member_ids: member_ids(&[*winner]),
            winner_member_ids: member_ids(&[*winner]),
            // A fold win is a win, not a refund.
            is_refund: false,
        }],
        None => Holdem
            .current_pots(hand_state)
            .into_iter()
            .map(|pot| ProtoPot {
                amount: pot.amount,
                eligible_member_ids: member_ids(&pot.eligible),
                winner_member_ids: vec![],
                // In play: no winners yet, and no refund either.
                is_refund: false,
            })
            .collect(),
    };
    let folded_member_ids = state
        .hand_members
        .iter()
        .enumerate()
        .filter(|(index, _)| hand_state.folded[*index])
        .map(|(_, member)| member.0.to_string())
        .collect();
    let hand_contributions = if hand_state.phase == HoldemPhase::Complete {
        vec![]
    } else {
        state
            .hand_members
            .iter()
            .enumerate()
            .map(|(index, member)| MemberAmount {
                member_id: member.0.to_string(),
                amount: hand_state.contribution[index],
            })
            .collect()
    };
    let street_commitments = state
        .hand_members
        .iter()
        .enumerate()
        .map(|(index, member)| MemberAmount {
            member_id: member.0.to_string(),
            amount: hand_state.street_bet[index],
        })
        .collect();
    let mut legal_actions = Vec::new();
    if let Some(seat) = viewer_seat {
        let options = Holdem.legal_options(hand_state, seat);
        if options.check {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::Check(Empty {})),
            });
        }
        if let Some(additional) = options.call_amount {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::Call(CallOption {
                    additional_chips: additional,
                })),
            });
        }
        if let Some((min_target, max_target)) = options.wager {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::Wager(WagerOption {
                    min_street_total: min_target,
                    max_street_total: max_target,
                })),
            });
        }
        if options.fold {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::Fold(Empty {})),
            });
        }
        if let Some(total) = options.all_in_total {
            legal_actions.push(LegalAction {
                action: Some(WireLegalAction::AllIn(AllInOption {
                    street_total: total,
                })),
            });
        }
    }
    HandView {
        hand_id: state.hand_id.clone(),
        rules: Some(rules.clone()),
        stage: stage.to_owned(),
        acting_member_id: common.acting_member_id,
        acting_seat_number: common.acting_seat_number,
        own_cards: common.own_cards,
        board: common.board,
        current_play: vec![],
        legal_actions,
        pots,
        shuffle_commitment: vec![],
        street_commitments,
        scores: state.game_scores(),
        game_run_id: game_run_id.to_owned(),
        turn_deadline_unix_ms: None,
        folded_member_ids,
        hand_contributions,
    }
}

#[cfg(test)]
mod tests {
    //! The Hold'em hand view's public betting facts (#367): folded
    //! members, total hand contributions, and who each pot went to.

    use super::*;
    use dekki_proto::v1::Game as ProtoGame;

    const MEMBERS: [MemberId; 3] = [MemberId(10), MemberId(20), MemberId(30)];

    fn rules() -> GameRules {
        GameRules {
            game: ProtoGame::TexasHoldEm as i32,
            rules_version: "1".to_owned(),
            settings: None,
        }
    }

    /// A three-seat Hold'em hand dealt from `seed` with these stacks.
    fn dealt(seed: u8, stacks: [u64; 3]) -> FlowState {
        let run = GameRun::new(Game::Holdem, &rules()).expect("Hold'em rules");
        let starting = (1..=3u8).map(Seat).zip(stacks).collect();
        let (run, _) = run
            .start_hand(3, starting, &mut RequestEntropy::from_seed([seed; 32]))
            .expect("the hand deals");
        FlowState {
            run,
            hand_members: MEMBERS.to_vec(),
            hand_id: "hand-1".to_owned(),
        }
    }

    /// The acting seat takes `action`.
    fn act(flow: FlowState, action: HoldemAction) -> FlowState {
        let seat = flow.run.acting_seat().expect("a seat is to act");
        let run = flow
            .run
            .apply_game(
                seat,
                &TurnAction::Holdem(action),
                &mut RequestEntropy::from_seed([0; 32]),
            )
            .expect("the action is legal")
            .run;
        FlowState { run, ..flow }
    }

    fn view(flow: &FlowState, viewer: MemberId) -> HandView {
        flow.hand_view(viewer, &rules(), "run-1")
            .expect("a hand is dealt")
    }

    fn id(member: MemberId) -> String {
        member.0.to_string()
    }

    #[test]
    fn the_run_dealer_is_dealt_as_the_holdem_button() {
        // #79: the flow's rotating dealer (here moved by the leader
        // between hands) is the button the blinds hang off, not an
        // entropy draw.
        let run = GameRun::new(Game::Holdem, &rules()).expect("Hold'em rules");
        let run = run
            .move_dealer(Seat(3), &mut RequestEntropy::from_seed([0; 32]))
            .expect("move dealer");
        let starting = (1..=3u8).map(|seat| (Seat(seat), 100)).collect();
        let (run, _) = run
            .start_hand(3, starting, &mut RequestEntropy::from_seed([5; 32]))
            .expect("the hand deals");
        let GameRun::Holdem(flow) = &run else {
            panic!("a Hold'em run");
        };
        let state = flow
            .hand()
            .and_then(|hand| hand.game_state())
            .expect("a hand is dealt");
        assert_eq!(state.button, Seat(3));
        // Three-handed: seat 1 posts the small blind, seat 2 the big
        // blind, and the button acts first.
        assert_eq!(state.street_bet[..3], [1, 2, 0]);
        assert_eq!(run.acting_seat(), Some(Seat(3)));
    }

    #[test]
    fn a_dead_button_dealer_refuses_until_the_leader_moves_the_deal() {
        // #79: a dealer seat holding no chips refuses as a dead button
        // instead of guessing the §2.3 advance (#161). The refusal
        // commits nothing, so the leader moves the deal and retries.
        let run = GameRun::new(Game::Holdem, &rules()).expect("Hold'em rules");
        assert_eq!(run.dealer(), Seat(1));
        let starting: BTreeMap<Seat, u64> = [(Seat(1), 0), (Seat(2), 100), (Seat(3), 100)].into();
        let refusal = run
            .clone()
            .start_hand(3, starting.clone(), &mut RequestEntropy::from_seed([5; 32]))
            .unwrap_err();
        assert!(
            refusal.message.contains("dead-button"),
            "dead-button refusal: {refusal:?}"
        );
        let run = run
            .move_dealer(Seat(2), &mut RequestEntropy::from_seed([0; 32]))
            .expect("move dealer");
        let (run, _) = run
            .start_hand(3, starting, &mut RequestEntropy::from_seed([5; 32]))
            .expect("the hand deals once the button holds chips");
        let GameRun::Holdem(flow) = &run else {
            panic!("a Hold'em run");
        };
        let state = flow
            .hand()
            .and_then(|hand| hand.game_state())
            .expect("a hand is dealt");
        assert_eq!(state.button, Seat(2));
    }

    #[test]
    fn the_run_dealer_is_dealt_as_the_euchre_dealer() {
        // #79: Euchre likewise deals the run's rotating dealer.
        let rules = GameRules {
            game: ProtoGame::Euchre as i32,
            rules_version: "1".to_owned(),
            settings: None,
        };
        let run = GameRun::new(Game::Euchre, &rules).expect("Euchre rules");
        let run = run
            .move_dealer(Seat(4), &mut RequestEntropy::from_seed([0; 32]))
            .expect("move dealer");
        let starting = (1..=4u8).map(|seat| (Seat(seat), 200)).collect();
        let (run, _) = run
            .start_hand(4, starting, &mut RequestEntropy::from_seed([5; 32]))
            .expect("the hand deals");
        let GameRun::Euchre(flow) = &run else {
            panic!("a Euchre run");
        };
        let state = flow
            .hand()
            .and_then(|hand| hand.game_state())
            .expect("a hand is dealt");
        assert_eq!(state.dealer, Seat(4));
        assert_eq!(
            run.acting_seat(),
            Some(Seat(1)),
            "bidding starts left of the dealer"
        );
    }

    #[test]
    fn a_fold_and_hand_totals_show_to_every_member() {
        // Three seats, button 1: seat 2 posts the small blind, seat 3 the
        // big blind, seat 1 acts first and folds; the small blind calls.
        let flow = dealt(1, [100, 100, 100]);
        let first = flow.run.acting_seat().expect("a seat is to act");
        let flow = act(flow, HoldemAction::Fold);
        let flow = act(flow, HoldemAction::Call);
        // The big blind checks its option, so preflop closes: the flop's
        // street commitments are zero while the hand totals keep the
        // blinds and the call.
        let flow = act(flow, HoldemAction::Check);
        let folded = id(flow.member_at(first).expect("a member"));
        for viewer in MEMBERS {
            let hand = view(&flow, viewer);
            // Every viewer sees the fold, even one who never read the
            // hand before it happened.
            assert_eq!(hand.folded_member_ids, vec![folded.clone()]);
            let totals: u64 = hand.hand_contributions.iter().map(|m| m.amount).sum();
            let pots: u64 = hand.pots.iter().map(|p| p.amount).sum();
            assert_eq!(hand.hand_contributions.len(), 3);
            assert_eq!(totals, pots, "no uncalled excess once the bet is called");
            assert!(hand.pots.iter().all(|p| p.winner_member_ids.is_empty()));
            let folder_total = hand
                .hand_contributions
                .iter()
                .find(|m| m.member_id == folded)
                .expect("the folder is listed");
            assert_eq!(folder_total.amount, 0);
            assert_eq!(hand.stage, "flop");
            assert!(
                hand.street_commitments.iter().all(|m| m.amount == 0),
                "a new street starts with nothing committed: {:?}",
                hand.street_commitments
            );
            let mut amounts: Vec<u64> = hand.hand_contributions.iter().map(|m| m.amount).collect();
            amounts.sort_unstable();
            assert_eq!(amounts, vec![0, 2, 2], "the folder, then two big blinds");
        }
    }

    #[test]
    fn a_refund_pot_names_its_sole_contributor() {
        // The engine returns uncalled excess at street close, so a refund
        // layer does not arise in play; project a settled one directly.
        let flow = dealt(1, [100, 100, 100]);
        let pot = settled_pot(
            &flow,
            &HoldemPot {
                amount: 40,
                eligible: vec![],
                winners: vec![],
                refund_to: Some(Seat(2)),
            },
        );
        assert_eq!(pot.amount, 40);
        assert!(pot.eligible_member_ids.is_empty());
        assert_eq!(pot.winner_member_ids, vec![id(MEMBERS[1])]);
        assert!(pot.is_refund, "a refund layer is flagged as a refund");
    }

    #[test]
    fn a_refund_to_a_sole_eligible_recipient_is_flagged() {
        // #79: a refund layer whose sole contributor did not fold is
        // still listed eligible, so without the flag the wire cannot
        // tell them from a sole eligible winner.
        let flow = dealt(1, [100, 100, 100]);
        let pot = settled_pot(
            &flow,
            &HoldemPot {
                amount: 40,
                eligible: vec![Seat(2)],
                winners: vec![],
                refund_to: Some(Seat(2)),
            },
        );
        assert_eq!(pot.eligible_member_ids, vec![id(MEMBERS[1])]);
        assert_eq!(pot.winner_member_ids, vec![id(MEMBERS[1])]);
        assert!(
            pot.is_refund,
            "the flag is what distinguishes this refund from a win"
        );
    }

    #[test]
    fn a_fold_win_names_the_winner_of_the_pot() {
        let flow = dealt(2, [100, 100, 100]);
        let flow = act(flow, HoldemAction::Fold);
        let flow = act(flow, HoldemAction::Fold);
        let hand = view(&flow, MEMBERS[0]);
        assert_eq!(hand.stage, "complete");
        assert_eq!(hand.folded_member_ids.len(), 2);
        assert!(hand.hand_contributions.is_empty(), "settled once complete");
        let winner = MEMBERS
            .iter()
            .map(|m| id(*m))
            .find(|m| !hand.folded_member_ids.contains(m))
            .expect("one member did not fold");
        assert_eq!(hand.pots.len(), 1);
        assert_eq!(hand.pots[0].winner_member_ids, vec![winner.clone()]);
        assert_eq!(hand.pots[0].eligible_member_ids, vec![winner]);
        assert!(!hand.pots[0].is_refund, "a fold win is a win, not a refund");
        assert!(hand.pots[0].amount > 0);
    }

    /// Everyone all-in preflop with unequal stacks, so the showdown has a
    /// main pot and a side pot.
    fn all_in_showdown(seed: u8) -> HandView {
        let mut flow = dealt(seed, [30, 60, 100]);
        while let Some(seat) = flow.run.acting_seat() {
            // Shove when the module offers it; a seat that already covers
            // every other stack can only call.
            let shove = flow.run.clone().apply_game(
                seat,
                &TurnAction::Holdem(HoldemAction::AllIn),
                &mut RequestEntropy::from_seed([0; 32]),
            );
            flow = match shove {
                Ok(step) => FlowState {
                    run: step.run,
                    ..flow
                },
                Err(_) => act(flow, HoldemAction::Call),
            };
        }
        view(&flow, MEMBERS[0])
    }

    #[test]
    fn showdown_pots_name_their_winners_and_split_ties() {
        let mut split = None;
        for seed in 0..=u8::MAX {
            let hand = all_in_showdown(seed);
            assert_eq!(hand.stage, "complete");
            assert!(hand.hand_contributions.is_empty());
            assert!(hand.folded_member_ids.is_empty());
            // 30 from everyone, then 30 more from the two deeper stacks;
            // the 40 above 60 is uncalled and goes back.
            let amounts: Vec<u64> = hand.pots.iter().map(|p| p.amount).collect();
            assert_eq!(amounts, vec![90, 60], "seed {seed}");
            for pot in &hand.pots {
                assert!(!pot.winner_member_ids.is_empty(), "seed {seed}: {pot:?}");
                assert!(
                    pot.winner_member_ids
                        .iter()
                        .all(|w| pot.eligible_member_ids.contains(w)),
                    "seed {seed}: winners are eligible: {pot:?}"
                );
            }
            if split.is_none() && hand.pots.iter().any(|p| p.winner_member_ids.len() > 1) {
                split = Some(seed);
            }
        }
        assert!(split.is_some(), "some seed splits a pot");
    }
}

#[cfg(test)]
mod public_card_tests {
    //! Public card actions (#452): a seeded random walk through every
    //! game checks that each step's public plays, board deals and reveals
    //! match the cards that moved, and that every face is one the rail
    //! projection (#55) shows everyone.

    use super::*;
    use dekki_proto::v1::Game as ProtoGame;
    use dekki_rules_core::{Viewer, project};
    use rand::{Rng, rngs::StdRng};
    use std::collections::BTreeSet;

    /// The module state and cards of a dealt run.
    fn cards(run: &GameRun) -> HandCards {
        match run {
            GameRun::Hearts(flow) => hand_of(flow).map(|(_, c)| c.clone()),
            GameRun::Euchre(flow) => hand_of(flow).map(|(_, c)| c.clone()),
            GameRun::BigTwo(flow) => hand_of(flow).map(|(_, c)| c.clone()),
            GameRun::Holdem(flow) => hand_of(flow.as_ref()).map(|(_, c)| c.clone()),
        }
        .expect("a hand is dealt")
    }

    /// The faces the rail sees in `run`'s current hand.
    fn rail(run: &GameRun) -> BTreeSet<Card> {
        fn of<M>(module: &M, flow: &GameFlow<M>) -> BTreeSet<Card>
        where
            M: GameModule,
            M::Config: Clone,
            M::State: Clone,
        {
            let (state, cards) = hand_of(flow).expect("a hand is dealt");
            project(module, state, cards, Viewer::Rail)
                .visible_cards()
                .collect()
        }
        match run {
            GameRun::Hearts(flow) => of(&Hearts, flow),
            GameRun::Euchre(flow) => of(&Euchre, flow),
            GameRun::BigTwo(flow) => of(&BigTwo, flow),
            GameRun::Holdem(flow) => of(&Holdem, flow),
        }
    }

    /// `seat`'s legal actions, as turn actions.
    fn legal(run: &GameRun, seat: Seat) -> Vec<TurnAction> {
        match run {
            GameRun::Hearts(flow) => {
                let (state, cards) = hand_of(flow).expect("a hand is dealt");
                Hearts
                    .legal_actions(state, cards, seat)
                    .into_iter()
                    .map(TurnAction::Hearts)
                    .collect()
            }
            GameRun::Euchre(flow) => {
                let (state, cards) = hand_of(flow).expect("a hand is dealt");
                Euchre
                    .legal_actions(state, cards, seat)
                    .into_iter()
                    .map(TurnAction::Euchre)
                    .collect()
            }
            GameRun::BigTwo(flow) => {
                let (state, cards) = hand_of(flow).expect("a hand is dealt");
                BigTwo
                    .legal_actions(state, cards, seat)
                    .into_iter()
                    .map(TurnAction::BigTwo)
                    .collect()
            }
            GameRun::Holdem(flow) => {
                let (state, cards) = hand_of(flow.as_ref()).expect("a hand is dealt");
                Holdem
                    .legal_actions(state, cards, seat)
                    .into_iter()
                    .map(TurnAction::Holdem)
                    .collect()
            }
        }
    }

    fn deal(game: Game, wire: ProtoGame, version: u32, seats: u8, seed: u8) -> GameRun {
        let rules = GameRules {
            game: wire as i32,
            rules_version: version.to_string(),
            settings: None,
        };
        let run = GameRun::new(game, &rules).expect("known rules");
        let stacks = (1..=seats).map(|seat| (Seat(seat), 200)).collect();
        run.start_hand(seats, stacks, &mut RequestEntropy::from_seed([seed; 32]))
            .expect("the hand deals")
            .0
    }

    /// What a walk saw, for per-game assertions.
    #[derive(Default)]
    struct Seen {
        played: Vec<Card>,
        board: Vec<Card>,
        revealed: Vec<(Seat, Vec<Card>)>,
    }

    /// Play `run` with seeded random legal actions until no seat can
    /// act, checking every step's public card actions against the
    /// cards. Returns what the walk saw and the final run, so a test
    /// can require the hand to have completed rather than stalled.
    fn walk(mut run: GameRun, seed: u64) -> (Seen, GameRun) {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut seen = Seen::default();
        let mut steps = 0;
        while let Some(seat) = run.acting_seat() {
            steps += 1;
            assert!(steps < 2_000, "seed {seed}: the hand ends");
            let actions = legal(&run, seat);
            let action = actions[rng.gen_range(0..actions.len())].clone();
            let before = cards(&run);
            let rail_before = rail(&run);
            let step = run
                .apply_game(seat, &action, &mut RequestEntropy::from_seed([0; 32]))
                .expect("a legal action applies");
            run = step.run;
            let after = cards(&run);
            let rail_after = rail(&run);

            // Every card that left the actor's hand for the trick or the
            // won pile in a trick game is a public play, and nothing else
            // is; a Euchre dealer discard is the one private exit.
            let left: BTreeSet<Card> = before
                .cards_in(Zone::Hand(seat))
                .into_iter()
                .filter(|card| matches!(after.zone_of(*card), Some(Zone::Trick | Zone::Discard)))
                .collect();
            let private_exit = matches!(action, TurnAction::Euchre(EuchreAction::Discard(_)));
            let mut played = BTreeSet::new();
            for public in &step.public {
                match public {
                    PublicCards::Played { seat: by, cards } => {
                        assert_eq!(*by, seat, "seed {seed}: only the actor plays");
                        for card in cards {
                            assert_eq!(before.zone_of(*card), Some(Zone::Hand(seat)));
                            assert!(played.insert(*card), "seed {seed}: one play per card");
                        }
                        seen.played.extend(cards.iter().copied());
                    }
                    PublicCards::Board { cards } => {
                        for card in cards {
                            assert_eq!(after.zone_of(*card), Some(Zone::Board));
                            assert!(rail_after.contains(card) && !rail_before.contains(card));
                        }
                        seen.board.extend(cards.iter().copied());
                    }
                    PublicCards::Revealed { seat: owner, cards } => {
                        for card in cards {
                            assert_eq!(after.zone_of(*card), Some(Zone::Hand(*owner)));
                            assert!(rail_after.contains(card) && !rail_before.contains(card));
                        }
                        seen.revealed.push((*owner, cards.clone()));
                    }
                }
            }
            if private_exit {
                assert!(step.public.is_empty(), "seed {seed}: a discard is private");
            } else {
                assert_eq!(played, left, "seed {seed}: plays match the cards that left");
            }
        }
        (seen, run)
    }

    #[test]
    fn hearts_plays_every_card_once_and_never_shows_a_pass() {
        for seed in 0..16u8 {
            let run = deal(
                Game::Hearts,
                ProtoGame::Hearts,
                Hearts::RULES_VERSION,
                4,
                seed,
            );
            let (seen, _) = walk(run, u64::from(seed));
            // All 52 cards are played, including each trick's last card,
            // which the same step sweeps into the hidden won pile.
            let distinct: BTreeSet<Card> = seen.played.iter().copied().collect();
            assert_eq!(seen.played.len(), 52, "seed {seed}");
            assert_eq!(distinct.len(), 52, "seed {seed}");
            assert!(seen.board.is_empty() && seen.revealed.is_empty());
        }
    }

    #[test]
    fn euchre_plays_are_public_and_the_dealer_discard_is_not() {
        for seed in 0..32u8 {
            let run = deal(
                Game::Euchre,
                ProtoGame::Euchre,
                Euchre::RULES_VERSION,
                4,
                seed,
            );
            let (seen, _) = walk(run, u64::from(seed));
            assert!(seen.board.is_empty() && seen.revealed.is_empty());
        }
    }

    #[test]
    fn big_two_combinations_are_played_in_public() {
        // The module and the flow share the 1-based seat convention
        // (#609), so every seeded walk plays the hand to completion:
        // each flow seat holds 13 cards at the deal and the walk ends
        // because the hand is complete, not because it stalled.
        for seed in 0..16u8 {
            let run = deal(
                Game::BigTwo,
                ProtoGame::BigTwo,
                BigTwo::RULES_VERSION,
                4,
                seed,
            );
            let dealt = cards(&run);
            for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                assert_eq!(
                    dealt.cards_in(Zone::Hand(seat)).len(),
                    13,
                    "seed {seed}: {seat:?} holds 13 cards at the deal"
                );
            }
            let (seen, run) = walk(run, u64::from(seed));
            assert!(run.is_complete(), "seed {seed}: the hand completes");
            assert!(
                !seen.played.is_empty(),
                "seed {seed}: combinations are played"
            );
            assert!(seen.board.is_empty() && seen.revealed.is_empty());
        }
    }

    #[test]
    fn holdem_shows_the_board_and_only_the_showdown_hands() {
        let mut showdowns = 0;
        for seed in 0..64u8 {
            let run = deal(
                Game::Holdem,
                ProtoGame::TexasHoldEm,
                Holdem::RULES_VERSION,
                3,
                seed,
            );
            let (seen, _) = walk(run, u64::from(seed));
            assert!(
                seen.played.is_empty(),
                "seed {seed}: Hold'em plays no cards"
            );
            assert!(seen.board.len() <= 5, "seed {seed}");
            let distinct: BTreeSet<Card> = seen.board.iter().copied().collect();
            assert_eq!(distinct.len(), seen.board.len(), "seed {seed}");
            for (_, cards) in &seen.revealed {
                assert_eq!(cards.len(), 2, "seed {seed}: two hole cards");
            }
            if !seen.revealed.is_empty() {
                showdowns += 1;
                assert_eq!(
                    seen.board.len(),
                    5,
                    "seed {seed}: a showdown has a full board"
                );
            }
        }
        assert!(showdowns > 0, "some walk reaches a showdown");
    }

    #[test]
    fn a_folded_hand_is_never_revealed() {
        // Everyone folds to the big blind: the hand ends with no board
        // and no reveal.
        let mut run = deal(
            Game::Holdem,
            ProtoGame::TexasHoldEm,
            Holdem::RULES_VERSION,
            3,
            7,
        );
        while let Some(seat) = run.acting_seat() {
            let step = run
                .apply_game(
                    seat,
                    &TurnAction::Holdem(HoldemAction::Fold),
                    &mut RequestEntropy::from_seed([0; 32]),
                )
                .expect("folding is legal");
            assert!(step.public.is_empty());
            run = step.run;
        }
    }

    #[test]
    fn computer_seats_play_a_whole_big_two_hand_through_apply_game() {
        // #1564: every seat a computer; driving only computer_action +
        // apply_game completes the hand legally (apply_game refuses an
        // illegal move) with no stall, across seeded deals.
        let computers = [Seat(1), Seat(2), Seat(3), Seat(4)];
        for seed in 0..16u8 {
            let mut run = deal(
                Game::BigTwo,
                ProtoGame::BigTwo,
                BigTwo::RULES_VERSION,
                4,
                seed,
            );
            // Deterministic: same state, same choice.
            assert_eq!(
                run.computer_action(&computers),
                run.computer_action(&computers)
            );
            let mut steps = 0;
            while let Some((seat, action)) = run.computer_action(&computers) {
                assert_eq!(Some(seat), run.acting_seat());
                run = run
                    .apply_game(seat, &action, &mut RequestEntropy::from_seed([0; 32]))
                    .expect("the computer move is legal")
                    .run;
                steps += 1;
                assert!(steps < 500, "seed {seed}: hand stalls");
            }
            assert!(run.is_complete(), "seed {seed}: hand completes");
            assert!(run.winner().is_some(), "seed {seed}: a winner");
        }
    }

    #[test]
    fn computer_action_stops_at_a_human_seat_and_other_games() {
        // #1564: a mixed table drives computers until the human's turn,
        // then offers nothing; no hand and other games offer nothing.
        let rules = GameRules {
            game: ProtoGame::BigTwo as i32,
            rules_version: BigTwo::RULES_VERSION.to_string(),
            settings: None,
        };
        let run = GameRun::new(Game::BigTwo, &rules).expect("Big Two rules");
        assert_eq!(run.computer_action(&[Seat(1)]), None, "no hand dealt");

        let mut run = deal(Game::BigTwo, ProtoGame::BigTwo, BigTwo::RULES_VERSION, 4, 3);
        let human = run.acting_seat().expect("a seat acts");
        let computers: Vec<Seat> = (1..=4u8).map(Seat).filter(|s| *s != human).collect();
        assert_eq!(run.computer_action(&computers), None, "human to act");
        // The human plays the computer's would-be move; then computers
        // drive until the human is to act again or the hand completes.
        let (_, action) = run
            .computer_action(&[human])
            .expect("the acting seat as computer");
        run = run
            .apply_game(human, &action, &mut RequestEntropy::from_seed([0; 32]))
            .expect("legal")
            .run;
        while let Some((seat, action)) = run.computer_action(&computers) {
            assert_ne!(seat, human);
            run = run
                .apply_game(seat, &action, &mut RequestEntropy::from_seed([0; 32]))
                .expect("legal")
                .run;
        }
        assert!(
            run.is_complete() || run.acting_seat() == Some(human),
            "stops only at the human or completion"
        );

        // Hearts is wired (#1563): all-computer offers a move, and a
        // human acting seat offers none.
        let hearts = deal(Game::Hearts, ProtoGame::Hearts, Hearts::RULES_VERSION, 4, 3);
        let acting = hearts.acting_seat().expect("a Hearts seat acts");
        let (seat, _) = hearts
            .computer_action(&[Seat(1), Seat(2), Seat(3), Seat(4)])
            .expect("Hearts computer move");
        assert_eq!(seat, acting);
        let others: Vec<Seat> = (1..=4u8).map(Seat).filter(|s| *s != acting).collect();
        assert_eq!(hearts.computer_action(&others), None, "human to act");
    }

    #[test]
    fn computer_seats_play_a_whole_hearts_hand_through_apply_game() {
        // #1563: every seat a computer; driving only computer_action +
        // apply_game completes the hand legally (passing included)
        // with no stall, across seeded deals.
        let computers = [Seat(1), Seat(2), Seat(3), Seat(4)];
        for seed in 0..16u8 {
            let mut run = deal(
                Game::Hearts,
                ProtoGame::Hearts,
                Hearts::RULES_VERSION,
                4,
                seed,
            );
            assert_eq!(
                run.computer_action(&computers),
                run.computer_action(&computers),
                "seed {seed}: deterministic"
            );
            let mut steps = 0;
            while let Some((seat, action)) = run.computer_action(&computers) {
                assert_eq!(Some(seat), run.acting_seat(), "seed {seed}");
                run = run
                    .apply_game(seat, &action, &mut RequestEntropy::from_seed([0; 32]))
                    .expect("the computer move is legal")
                    .run;
                steps += 1;
                assert!(steps < 200, "seed {seed}: hand stalls");
            }
            assert!(run.is_complete(), "seed {seed}: hand completes");
            assert!(run.winner().is_some(), "seed {seed}: a winner");
        }
    }

    #[test]
    fn flow_state_derives_computer_seats_and_drives_a_solo_hand() {
        // #1564: hand_members carries reserved computer ids naming
        // table seats (here 3, 5, 9 — gaps); the derived seats are the
        // compacted flow seats, and a solo 1-human + 3-computer Big Two
        // hand completes driving computers via FlowState and the human
        // (via the would-be computer move) on their turns.
        use dekki_table::seating::computer_member;
        for seed in 0..8u8 {
            let mut flow = FlowState {
                run: deal(
                    Game::BigTwo,
                    ProtoGame::BigTwo,
                    BigTwo::RULES_VERSION,
                    4,
                    seed,
                ),
                hand_members: vec![
                    MemberId(10),
                    computer_member(3),
                    computer_member(5),
                    computer_member(9),
                ],
                hand_id: "hand-1".to_owned(),
            };
            assert_eq!(flow.computer_seats(), [Seat(2), Seat(3), Seat(4)]);
            let mut steps = 0;
            while !flow.run.is_complete() {
                let acting = flow.run.acting_seat().expect("a seat acts");
                // The hand view names a computer actor's table seat
                // (3, 5, 9 — not the compacted flow seat) so clients
                // can ring that chip (#1564); a member actor's table
                // seat is the session projection's to fill.
                let rules = GameRules {
                    game: ProtoGame::BigTwo as i32,
                    rules_version: BigTwo::RULES_VERSION.to_string(),
                    settings: None,
                };
                assert_eq!(
                    flow.hand_view(MemberId(10), &rules, "run-1")
                        .expect("a hand is dealt")
                        .acting_seat_number,
                    match acting {
                        Seat(1) => None,
                        Seat(2) => Some(3),
                        Seat(3) => Some(5),
                        _ => Some(9),
                    },
                    "seed {seed}"
                );
                let (seat, action) = match flow.computer_action() {
                    Some(pair) => {
                        assert_ne!(pair.0, Seat(1), "never drives the human");
                        pair
                    }
                    None => {
                        assert_eq!(acting, Seat(1), "stops only at the human");
                        flow.run
                            .computer_action(&[Seat(1)])
                            .expect("human has a legal move")
                    }
                };
                assert_eq!(seat, acting);
                flow.run = flow
                    .run
                    .apply_game(seat, &action, &mut RequestEntropy::from_seed([0; 32]))
                    .expect("legal")
                    .run;
                steps += 1;
                assert!(steps < 500, "seed {seed}: hand stalls");
            }
            assert_eq!(flow.computer_action(), None, "complete hand");
        }
        // All-human offers nothing.
        let flow = FlowState {
            run: deal(Game::BigTwo, ProtoGame::BigTwo, BigTwo::RULES_VERSION, 4, 3),
            hand_members: vec![MemberId(10), MemberId(20), MemberId(30), MemberId(40)],
            hand_id: "hand-1".to_owned(),
        };
        assert!(flow.computer_seats().is_empty());
        assert_eq!(flow.computer_action(), None);
    }
}
