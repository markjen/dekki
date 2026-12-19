//! The table-service machine: [`TableMachine`] implements
//! [`dekki_table::command::Machine`] over the session state the store keeps.
//!
//! The state is the lifecycle ([`TableLifecycle`] via [`Membership`], which
//! binds authenticated principals to stable member IDs) plus the
//! service-owned session data: title, display names, the selected rules and
//! game-run ID, the seat map and per-member ready flags, the turn-timer
//! table setting (#581), the chip ledger ([`Chips`]) with its default
//! stack, and the game flow ([`FlowState`]:
//! the run for the selected game, the hand's seat map and the hand ID).
//! Game flow landed in the #73 game-flow slice: `BeginHand` starts the
//! run's flow and deals, `Act` applies one game action through the
//! module, and [`TableMachine::turn_token`] reports the flow's token
//! while a hand is in progress.
//!
//! Member IDs are allocated by the service: the creator is [`OWNER_ID`];
//! joins take the next ID from [`SessionState::next_member_id`].

use std::collections::{BTreeMap, BTreeSet};

use dekki_auth::{Principal, PrincipalKind};
use dekki_game_euchre::Config as EuchreConfig;
use dekki_ledger::{AdjustKind, Entry, Limits, RequestId};
use dekki_proto::v1::{
    BigTwoRules, CardList, CardsRevealed, EuchreRules, GameRules, GameScore, PlayedCards,
    SavedRunScore, event_view, game_rules::Settings as WireSettings,
};
use dekki_rules_core::{Card, Seat};
use dekki_table::{
    StatusClass,
    account::{KeepMembership, LinkDecision, delete::TOMBSTONE_NAME},
    chips::{Adjustment, ChipCommand, ChipError, ChipEvent, Chips},
    command::{Applied, Context, Machine},
    flow::{
        FlowPhase,
        switch::{RunHistory, SwitchError, preview as switch_preview},
    },
    lifecycle::{
        Capability, DeleteOutcome, Game, LifecycleAction, LifecycleError, MemberId, MemberState,
        Membership, Mode, Phase, TableLifecycle, authorize,
    },
    seating::{Seating, SeatingError},
};
use serde::{Deserialize, Serialize};

use crate::flow::{
    ChipMovement, FlowRefusal, FlowState, GameRun, PublicCards, RequestEntropy, TurnAction,
    card_to_proto,
};

/// The creator's member ID.
pub const OWNER_ID: MemberId = MemberId(1);

/// The stable principal system commands commit under: timer timeouts
/// and computer-seat moves (`spec/ComputerSeats.tla`
/// `ComputerMovesByService`). It is never a credential: no token
/// verifies to it, it only keys the receipt so a duplicate delivery
/// replays instead of re-applying. The issuer is distinct from every
/// real issuer, so it cannot collide with a user principal.
#[must_use]
pub fn system_principal() -> Principal {
    Principal {
        issuer: "dekki-system".to_owned(),
        subject: "timer".to_owned(),
        kind: PrincipalKind::Guest,
    }
}

/// A computer seat's turn, as the pacing scheduler reads it (#1564,
/// `spec/ComputerSeats.tla` `ComputerMove`): the hand and the turn
/// token the delivery must carry as its expected turn token, so a
/// retried or duplicated delivery applies at most once, and the flow
/// seat to move. The scheduler waits out the pacing delay, then
/// delivers [`TableCommand::ComputerAct`] for `hand_id` under
/// [`system_principal`] with `token` as the expected turn token; if
/// the turn has moved on, the processor refuses the stale token
/// before the machine sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputerTurn {
    /// The hand the computer seat is to move in.
    pub hand_id: String,
    /// The computer flow seat to move.
    pub seat: Seat,
    /// The turn token of this turn.
    pub token: u64,
}

/// The turn-timer durations the host may pick, in seconds (#581).
/// `None` (off) is the default; any other duration is refused, so the
/// stored setting is always one of these or off.
pub const TURN_TIMER_SECONDS: [u32; 4] = [15, 30, 60, 120];

/// The service-owned state of one table session, stored as the store head.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SessionState {
    /// Lifecycle plus the principal-to-member binding.
    pub membership: Membership<Principal>,
    /// The session title, from `CreateSessionRequest`.
    pub title: String,
    /// Display name per member.
    pub display_names: BTreeMap<MemberId, String>,
    /// The next member ID to allocate on join.
    pub next_member_id: u64,
    /// The rules selected by the leader, if any.
    #[serde(with = "crate::storage::proto_bytes::option")]
    pub selected_rules: Option<GameRules>,
    /// The current game run's ID, set when a game is selected.
    pub game_run_id: Option<String>,
    /// The seat map for the current game run: created on first game
    /// selection with the run's seat count (owner in seat one), and
    /// reseated by the #84 prefill on a switch (#116); `None` until
    /// a game is selected.
    pub seating: Option<Seating>,
    /// Ready flags per member. A member marks only themselves ready; the
    /// flag is a lobby signal shown in the member view and never gates a
    /// hand start. Cleared on game selection and on hand start.
    pub ready: BTreeMap<MemberId, bool>,
    /// The table's chips: member stacks and the default stack for newly
    /// funded players (#63). The head keeps no ledger history (#294) — each
    /// operation returns its entries and the service appends them to the
    /// event log. Keyed by the table ID, which the ledger stamps on every
    /// entry.
    pub chips: Chips<String>,
    /// Members whose account deletion is pending until the hand in
    /// progress settles (#97). The `EndHand` arm drains this set at
    /// settlement: each completed deletion is tombstoned (its display
    /// name becomes [`TOMBSTONE_NAME`]) in the same commit that retires
    /// the member and frees the seat. Until then a later deletion drive
    /// retries these tables under the same request ID; the drive
    /// observes the committed retirement and updates the deletion
    /// record (`crates/service/src/account/deletion.rs`).
    pub pending_deletion: BTreeSet<MemberId>,
    /// The game flow for the current run, if a hand has begun: the run's
    /// flow for the selected game, the hand's seat map and the hand ID.
    /// `None` until the first hand of a run begins; cleared on game
    /// selection, so a new run starts from a fresh flow.
    pub flow: Option<FlowState>,
    /// The host turn-timer table setting (#581): the per-turn deadline
    /// in seconds, one of [`TURN_TIMER_SECONDS`], or `None` when the
    /// timer is off. Off by default, and `serde(default)` so heads
    /// stored before this field existed load with it off. It is a
    /// table setting, not a game setting: it survives game selection
    /// and applies to every game. It only changes between hands
    /// (`spec/GameFlow.tla` `SetTurnTimer` / `TimerPinned`), so the
    /// hand in progress keeps the timer it was dealt under; stored
    /// deadline creation at turn start reads it in a later slice.
    #[serde(default)]
    pub turn_timer_seconds: Option<u32>,
    /// Each game's most recent run scores, saved when a switch leaves
    /// that game (#84 `HistoryKeptOnSwitch`, wired at the service
    /// commit boundary in #116). The live run's scores live on
    /// [`Self::flow`]; this keeps the outgoing run's per-seat scores
    /// under its game so returning to it finds them still there.
    /// `serde(default)` so heads stored before this field existed
    /// load with an empty history.
    #[serde(default)]
    pub run_history: RunHistory,
    /// The same saved runs as [`Self::run_history`], keyed by member
    /// instead of seat: one [`SavedRunScore`] per game that has run
    /// and been switched away from, captured from the outgoing flow's
    /// `game_scores()` at the switch. This is what the session view
    /// projects (`saved_run_scores`, #116) so the switch sheet can
    /// name who kept which score after the table reseats — the
    /// per-seat history cannot, because the seats move. Stored as
    /// protobuf bytes like [`Self::selected_rules`]; `serde(default)`
    /// so heads stored before this field existed load with none.
    #[serde(default, with = "crate::storage::proto_bytes::vec")]
    pub saved_scores: Vec<SavedRunScore>,
    /// When the table last changed, as Unix milliseconds (#359): the
    /// larger of the stored time and the committing instance's clock,
    /// written in the same commit as every command (`spec/TableActivity.tla`).
    /// Instance clocks can disagree, so a plain overwrite could move it
    /// backwards; 0 means a table created before this field existed.
    pub last_activity_ms: u64,
    /// The sealed current invite code, if one has been minted (#73
    /// invites slice). The envelope is the recoverable code under the
    /// service KMS wrapping key, bound to the table ID; the service
    /// opens it only to show the code to the owner. `None` until the
    /// mint commit lands (and for sessions created before invites).
    pub invite_envelope: Option<dekki_invite::InviteEnvelope>,
    /// The current code's HMAC tags under the current and previous
    /// index key versions, if minted. Stored so a rotation can release
    /// them without opening the envelope; the index itself maps each
    /// tag back to this table.
    pub invite_tags: Option<dekki_invite::InviteIndexTags>,
    /// When the current invite epoch's code was created, in Unix
    /// milliseconds; 0 until minted. The 90-day expiry reads this
    /// (`InviteGeneration::admits`).
    pub invite_created_at_ms: u64,
}

/// One freshly minted invite, carried by the machine commands that
/// install it (`MintInvite`, `RotateInvite`, `Restore`). The service
/// draws the code and seals the envelope before the commit; the
/// machine only stores it, so a refused command never leaks a code
/// into the head.
#[derive(Clone, Debug, PartialEq)]
pub struct MintedInvite {
    /// The sealed code, bound to the table ID.
    pub envelope: dekki_invite::InviteEnvelope,
    /// The code's HMAC tags, for the index reservation/reindex.
    pub tags: dekki_invite::InviteIndexTags,
    /// When this code was created, in Unix milliseconds.
    pub created_at_ms: u64,
}

impl SessionState {
    /// A new session with `creator` as owner and only member.
    ///
    /// The chip ledger starts empty with the default limits and no default
    /// stack: no member is funded until the host grants chips or sets one.
    #[must_use]
    pub fn create(
        title: String,
        creator: Principal,
        display_name: String,
        session_id: String,
    ) -> Self {
        Self {
            membership: Membership::create(Mode::Cloud, OWNER_ID, creator),
            title,
            display_names: BTreeMap::from([(OWNER_ID, display_name)]),
            next_member_id: 2,
            selected_rules: None,
            game_run_id: None,
            seating: None,
            ready: BTreeMap::new(),
            // The default limits never fail validation.
            chips: Chips::new(session_id, Limits::default())
                .expect("default chip limits are valid"),
            pending_deletion: BTreeSet::new(),
            flow: None,
            turn_timer_seconds: None,
            run_history: RunHistory::new(),
            saved_scores: Vec::new(),
            last_activity_ms: 0,
            // No invite until the mint commit lands: `create_session`
            // mints it right after the create, and a retry returns the
            // minted code instead of minting again.
            invite_envelope: None,
            invite_tags: None,
            invite_created_at_ms: 0,
        }
    }

    /// The lifecycle for this session.
    #[must_use]
    pub fn lifecycle(&self) -> &TableLifecycle {
        self.membership.table()
    }

    /// The current invite generation for the admission decision: the
    /// lifecycle's epoch with the creation time of the code minted for
    /// it (`InviteGeneration::admits`). Before the mint the epoch is 1
    /// with creation time 0, so nothing admits until a code exists.
    #[must_use]
    pub fn invite_generation(&self) -> dekki_invite::InviteGeneration {
        dekki_invite::InviteGeneration {
            epoch: u64::from(self.lifecycle().invite_epoch()),
            created_at_ms: self.invite_created_at_ms,
        }
    }

    /// Install a minted invite as the session's current code: the sealed
    /// envelope, its HMAC tags and the creation time, together. Called
    /// by the `MintInvite`, `RotateInvite` and `Restore` arms, which
    /// own the epoch change the code belongs to.
    fn install_invite(&mut self, invite: &MintedInvite) {
        self.invite_envelope = Some(invite.envelope.clone());
        self.invite_tags = Some(invite.tags);
        self.invite_created_at_ms = invite.created_at_ms;
    }

    /// The live member ID for `principal`, if they are a member.
    #[must_use]
    pub fn active_member(&self, principal: &Principal) -> Option<MemberId> {
        self.membership.active_member(principal)
    }
}

/// One service-level command. The machine resolves the actor from the
/// authenticated principal, so a client can never act as another member;
/// [`TableCommand::SetSeat`] and [`TableCommand::RemoveMember`] name the
/// *target* member the leader moves or the owner removes, which are the
/// two variants that carry a member ID.
#[derive(Clone, Debug, PartialEq)]
pub enum TableCommand {
    /// Admit the authenticated principal under an active invite.
    Join {
        /// The invite epoch the presented code resolved to (#60).
        invite_epoch: u32,
        /// The joiner's display name.
        display_name: String,
    },
    /// Choose the game run between hands.
    SelectGame {
        /// The rules to pin for the run.
        rules: GameRules,
    },
    /// Move a member to a seat, or back to the rail when no seat is
    /// given. Moving a member to a seat, or another member to the
    /// rail, is leader only (`spec/TableSeating.tla`, `move` /
    /// `rail`); a member naming themselves with no seat stands up
    /// to the rail, which any seated member may do between hands
    /// (`Stand`, #569).
    SetSeat {
        /// The member to move.
        member: MemberId,
        /// The one-based seat number, or `None` for the rail.
        seat: Option<u8>,
    },
    /// Fill an empty seat with a computer player (#1563, #1564,
    /// `spec/ComputerSeats.tla` `AddComputer`). Acting leader only,
    /// between hands only; `Seating::add_computer` refuses a game
    /// played for chips and an occupied or out-of-range seat.
    AddComputerSeat {
        /// The one-based seat number to fill.
        seat: u8,
    },
    /// Empty a seat held by a computer player (#1563, #1564,
    /// `spec/ComputerSeats.tla` `RemoveComputer`). Acting leader
    /// only, between hands only.
    RemoveComputerSeat {
        /// The one-based seat number to empty.
        seat: u8,
    },
    /// Mark the actor ready (or not) for the next hand. A lobby signal
    /// only; it never gates a hand start.
    SetReady {
        /// The actor's new ready flag.
        ready: bool,
    },
    /// Grant chips, correct a mistake, or remove chips from one member
    /// (#63). Leader only, between hands; the note is the ledger reason.
    AdjustStack {
        /// The member whose stack changes.
        member: MemberId,
        /// Grant, correction or removal; the sign of `amount` must match.
        kind: AdjustKind,
        /// Signed change in chips.
        amount: i64,
        /// The host's note; required, non-empty.
        note: String,
    },
    /// Set the default stack for newly funded players (#63). Leader only,
    /// between hands; moves no chips.
    SetDefaultStack {
        /// The new default, in chips. Must be non-zero and within the
        /// table maximum and the ceiling.
        amount: u64,
    },
    /// Apply several host adjustments atomically (#63). Leader only,
    /// between hands; any one failing refuses the whole batch.
    BulkAdjustStack {
        /// The adjustments, in order. Must be non-empty.
        adjustments: Vec<Adjustment>,
    },
    /// Restore every funded member's stack to the table's default stack
    /// (#73, admin action). Leader only, between hands: a reset during a
    /// hand is refused since #288, because the hand's starting stacks
    /// are already pinned (see `Chips::apply`).
    ResetChips,
    /// Move the dealer button to another seat (#73, admin action).
    /// Leader only, always available in any phase. The seat is the flow
    /// seat (1-based, in hand order). The moved seat is the rotation
    /// origin: it deals the next hand when the table is between hands,
    /// and the seat after it deals when a hand is in progress or just
    /// settled.
    MoveDeal {
        /// The seat the dealer button moves to.
        seat: Seat,
    },
    /// Set the Euchre variant options for the next hand (#42, admin
    /// action). Owner or current leader, between hands only: the hand
    /// in progress keeps the config it was dealt under, and the next
    /// hand deals under the new config. Defending alone is refused
    /// (the v1 module has no defend-alone flow).
    SetEuchreConfig {
        /// When the second trump round passes out, the dealer must name
        /// trump. When false, the hand is thrown in and redealt instead.
        stick_the_dealer: bool,
        /// Whether a defending player may also go alone. Always refused
        /// for now — carried so the admin UI can offer the option once
        /// a defend-alone flow is pinned.
        allow_defend_alone: bool,
    },
    /// Set the Big Two variant options for the next hand (#550, admin
    /// action). Owner or current leader, between hands only: the hand
    /// in progress keeps the config it was dealt under, and the next
    /// hand deals under the new config.
    SetBigTwoConfig {
        /// When true, 3♦ opens every hand instead of the previous hand's
        /// 1st-place finisher leading hands 2 and later.
        three_diamonds_every_hand: bool,
        /// When true, the hand ends as soon as the first player goes out
        /// and the remaining three players are ranked by cards left.
        stop_on_first_out: bool,
    },
    /// Set the turn-timer table setting (#581, admin action). Owner or
    /// current leader, between hands only: the hand in progress keeps
    /// the timer it was dealt under, and the new setting takes effect
    /// at the next deal. Off by default.
    SetTurnTimer {
        /// The per-turn deadline in seconds, one of
        /// [`TURN_TIMER_SECONDS`], or `None` for off.
        seconds: Option<u32>,
    },
    /// Start a hand, pinning the selected game. The hand ID is the
    /// `HandStarted` event's cursor (`hand-<cursor>`, matching the
    /// history projection); the service computes it from the head it
    /// reads before the commit, so the live view and `ListHands` agree
    /// on the ID.
    BeginHand {
        /// The new hand's ID.
        hand_id: String,
    },
    /// Settle the hand in progress (current leader only, #58). Members
    /// who left mid-hand retire now: no seat, no live views, and their
    /// stacks stay frozen; rejoining needs a fresh invite and a new ID.
    EndHand,
    /// Apply one turn action inside the active hand: the `PlayStep` of
    /// `spec/GameFlow.tla`. The actor must hold a seat in the hand, the
    /// hand ID must be the current hand's, and the action's game slot
    /// must match the hand's game; the module then enforces the turn
    /// and the legality.
    Act {
        /// The hand the action belongs to.
        hand_id: String,
        /// The per-game action, decoded from the wire slot.
        action: TurnAction,
    },
    /// Apply the acting computer seat's move (#1564,
    /// `spec/ComputerSeats.tla` `ComputerMove`): the service, and
    /// only the service, moves for a computer seat, so the principal
    /// must be [`system_principal`] and no wire command maps to this
    /// variant. The move itself is chosen inside the machine from
    /// that seat's view alone (`FlowState::computer_action`), never
    /// supplied by the caller, and applies through the same path as
    /// [`TableCommand::Act`]. The pacing scheduler delivers it after
    /// the pacing delay with the turn's token as the expected turn
    /// token (see [`ComputerTurn`]); a delivery for a hand or turn
    /// that has moved on refuses and changes nothing.
    ComputerAct {
        /// The hand the computer move belongs to.
        hand_id: String,
    },
    /// Invalidate the active invite and issue the next epoch (owner only).
    /// The command carries the freshly minted code for the new epoch:
    /// the machine stores its envelope with the epoch bump, and the
    /// service reindexes the HMAC tags in the same commit, so the old
    /// code dies at once and the new code is live from the same step.
    RotateInvite {
        /// The minted code for the new epoch.
        invite: MintedInvite,
    },
    /// Archive the table (owner only, between hands).
    Archive,
    /// Reopen an archived table with a fresh invite epoch (owner only).
    /// Like `RotateInvite`, the command carries the minted code for the
    /// new epoch, installed with the epoch bump in one commit.
    Restore {
        /// The minted code for the new epoch.
        invite: MintedInvite,
    },
    /// Leave now if idle, or retire when the current hand ends.
    Leave,
    /// Remove another member between hands (owner only, #58). The
    /// removed member becomes retired: no seat, no live views, and its
    /// stack is frozen; rejoining needs a fresh invite and a new ID.
    RemoveMember {
        /// The member to remove.
        member: MemberId,
    },
    /// Delete the actor's own account on this table (#97): retire now
    /// if idle, or go Away and retire when the current hand settles.
    /// A completed deletion tombstones the display name instead of
    /// removing it, so other players' history still renders the member
    /// as "Deleted player". The owner is refused: deleting an owner's
    /// account archives the table instead (privacy-data.md §3).
    RequestDelete,
    /// Link the actor's guest membership to a verified account (#66,
    /// `spec/AccountLink.tla`). Only the account-link driver issues this,
    /// after verifying control of both identities: no wire command maps
    /// to it. The actor is the guest principal; `account` is the verified
    /// account principal; `resolution` is the account holder's explicit
    /// choice for a held pair. Only an applied decision commits; any other
    /// decision refuses with [`TableError::LinkNotApplied`] and writes
    /// nothing.
    LinkAccount {
        /// The verified account principal.
        account: Principal,
        /// The explicit choice for exactly this (guest, account) pair.
        resolution: Option<(MemberId, MemberId, KeepMembership)>,
    },
    /// Mint the session's first invite (creator only, #73 invites
    /// slice). `CreateSession` creates the head without a code and
    /// mints right after, so the HMAC-tag reservation lands with this
    /// head commit (`StoreIndexes` reserve) instead of beside the
    /// create, which carries no index operations. Refused once an
    /// invite exists: the mint is once per session, and rotations use
    /// `RotateInvite`.
    MintInvite {
        /// The minted code for the session's first epoch.
        invite: MintedInvite,
    },
}

/// One committed event, in store order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TableEvent {
    /// A lifecycle or membership change with no dedicated wire variant.
    SessionChanged,
    /// A game was selected; carries the run ID.
    GameSelected {
        /// The rules pinned for the run.
        #[serde(with = "crate::storage::proto_bytes")]
        rules: GameRules,
        /// The run ID.
        game_run_id: String,
    },
    /// A hand started under the selected rules.
    HandStarted {
        /// The rules pinned for the hand.
        #[serde(with = "crate::storage::proto_bytes")]
        rules: GameRules,
        /// The run ID.
        game_run_id: String,
        /// The seated members dealt into the hand, in compacted seat
        /// order (#86, `spec/Membership.tla`
        /// `RecordedParticipantsMatchSeats`): recorded in the same
        /// commit that starts the hand so history reads can scope a
        /// retired member to the hands they took part in. Empty only
        /// in log rows written before participants were recorded;
        /// history treats those hands as unscoped rather than guess.
        #[serde(default)]
        participants: Vec<MemberId>,
    },
    /// One chip ledger entry was appended (#63). One event per entry, so a
    /// bulk adjustment commits one event per adjustment and each entry
    /// keeps its own cursor for the history projection.
    ChipAdjusted {
        /// The ledger entry, stamped with the table ID.
        entry: Entry<String, MemberId>,
    },
    /// The default stack changed (#63). Moves no chips; the session view
    /// carries the new default.
    DefaultStackSet {
        /// The previous default (0 when none was set).
        previous: u64,
        /// The new default.
        amount: u64,
    },
    /// A member played cards face up (#452). Only faces the rail
    /// projection (#55) shows everyone are stored, so the event is the
    /// same for every reader.
    CardsPlayed {
        /// The hand the play belongs to.
        hand_id: String,
        /// The member who played.
        member: MemberId,
        /// The faces played, in play order.
        cards: Vec<Card>,
    },
    /// Cards still in a member's hand became public: a showdown (#452).
    CardsRevealed {
        /// The hand the reveal belongs to.
        hand_id: String,
        /// The member whose cards were revealed.
        member: MemberId,
        /// The revealed faces, in card order.
        cards: Vec<Card>,
    },
    /// A hand ended (#86, `spec/GameFlow.tla` `HistoryRecorded`):
    /// appended in the same commit that settles or voids the hand, so
    /// history reads the outcome, per-hand scores and completion time
    /// from the log instead of deriving them from chip rows — a
    /// score-only hand (Hearts, Euchre, Big Two) settles with no chip
    /// awards and was indistinguishable from one still in progress.
    /// Exactly one per ended hand; a repeated `EndHand` between hands
    /// records nothing. Scores are empty for a void hand.
    HandEnded {
        /// The client-supplied `BeginHand` ID of the hand that ended.
        /// History does not key by this ID (its hand IDs are derived
        /// from the `HandStarted` cursor); it attributes the record to
        /// the hand in progress at this point in the log.
        hand_id: String,
        /// Whether the hand played to a result (`true`) or was voided.
        played: bool,
        /// The hand's scores, grouped as the wire summary carries them.
        #[serde(default, with = "crate::storage::proto_bytes::vec")]
        scores: Vec<GameScore>,
        /// When the hand ended, as Unix milliseconds (the commit clock).
        completed_at_unix_ms: u64,
    },
    /// Community cards were dealt face up (#452).
    BoardRevealed {
        /// The hand the board belongs to.
        hand_id: String,
        /// The new board faces, in deal order.
        cards: Vec<Card>,
    },
}

impl TableEvent {
    /// The wire payload and hand ID of a public card event (#452), or
    /// `None` for every other kind. The live event read projects card
    /// events through this function; the hand replay instead runs the
    /// stored events through the visibility function (#55, see
    /// `history::project_hand_events`). Either way the faces were
    /// already limited to the rail projection when the event was
    /// committed, so no viewer sees more here than the public view.
    #[must_use]
    pub fn public_card_wire(&self) -> Option<(event_view::Event, &str)> {
        let faces = |cards: &[Card]| cards.iter().copied().map(card_to_proto).collect();
        match self {
            Self::CardsPlayed {
                hand_id,
                member,
                cards,
            } => Some((
                event_view::Event::CardsPlayed(PlayedCards {
                    member_id: member.0.to_string(),
                    cards: faces(cards),
                }),
                hand_id,
            )),
            Self::CardsRevealed {
                hand_id,
                member,
                cards,
            } => Some((
                event_view::Event::CardsRevealed(CardsRevealed {
                    member_id: member.0.to_string(),
                    cards: faces(cards),
                }),
                hand_id,
            )),
            Self::BoardRevealed { hand_id, cards } => Some((
                event_view::Event::BoardRevealed(CardList {
                    cards: faces(cards),
                }),
                hand_id,
            )),
            Self::SessionChanged
            | Self::GameSelected { .. }
            | Self::HandStarted { .. }
            | Self::ChipAdjusted { .. }
            | Self::DefaultStackSet { .. }
            | Self::HandEnded { .. } => None,
        }
    }
}

/// The stored events for a game step's public card actions (#452):
/// seats map to the hand's members. A seat with no member (never the
/// case for a dealt hand) drops its event rather than guess one.
fn public_card_events(flow: &FlowState, public: Vec<PublicCards>) -> Vec<TableEvent> {
    let hand_id = &flow.hand_id;
    public
        .into_iter()
        .filter_map(|action| match action {
            PublicCards::Played { seat, cards } => {
                flow.member_at(seat).map(|member| TableEvent::CardsPlayed {
                    hand_id: hand_id.clone(),
                    member,
                    cards,
                })
            }
            PublicCards::Revealed { seat, cards } => {
                flow.member_at(seat)
                    .map(|member| TableEvent::CardsRevealed {
                        hand_id: hand_id.clone(),
                        member,
                        cards,
                    })
            }
            PublicCards::Board { cards } => Some(TableEvent::BoardRevealed {
                hand_id: hand_id.clone(),
                cards,
            }),
        })
        .collect()
}

/// Why the machine refused a command.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TableError {
    /// A lifecycle or membership refusal.
    #[error(transparent)]
    Lifecycle(#[from] LifecycleError),
    /// A seating refusal.
    #[error(transparent)]
    Seating(#[from] SeatingError),
    /// A chip command refusal (#63): authority, phase, bounds, reason or
    /// sign. A refused command changes nothing.
    #[error(transparent)]
    Chips(#[from] ChipError),
    /// The selected rules are not a known game or have no version.
    #[error("unknown or versionless game rules")]
    InvalidRules,
    /// The turn-timer duration is not one of [`TURN_TIMER_SECONDS`]
    /// (#581). Off (`None`) is always valid.
    #[error("turn timer must be off or one of the fixed durations")]
    InvalidTurnTimer,
    /// A game-flow refusal: the flow carries the wire status, the
    /// machine-readable reason and a card-free message (module errors
    /// can name card faces, so they are never surfaced).
    #[error("{0}")]
    Flow(#[from] FlowRefusal),
    /// The authenticated principal is not a member of this table.
    #[error("not a member of this table")]
    NotMember,
    /// A computer-seat move was attempted by a principal other than
    /// the system principal (#1564): only the service moves for a
    /// computer seat, never a member's client.
    #[error("only the service moves for a computer seat")]
    NotSystemPrincipal,
    /// A computer-seat move was delivered when no computer seat is
    /// to act: a human's turn, no hand, or a complete hand. The
    /// delivery is stale; nothing changes.
    #[error("no computer seat is to act")]
    NoComputerTurn,
    /// The session already has a minted invite (#73 invites slice):
    /// `MintInvite` runs once per session, and rotations use
    /// `RotateInvite`.
    #[error("the invite is already minted")]
    InviteAlreadyMinted,
    /// An account link decided something other than an applied transfer
    /// (#66): nothing to transfer, a held pair, a stale choice, a
    /// retirement waiting for settlement, or a choice that would retire
    /// the owner. Nothing commits; the link driver records the decision.
    #[error("account link not applied: {0:?}")]
    LinkNotApplied(LinkDecision),
}

/// Apply one flow step's chip movements to the ledger, in event order
/// (#288): commits move chips from the member's stack into the hand's
/// escrow, refunds return uncalled excess to the stack. The `request`
/// identifies the game action that moved the chips (the flow's turn
/// token after the step), so a retried commit returns its original
/// entry. Returns the ledger entries the movements appended, for the
/// history projection.
///
/// # Errors
///
/// The [`ChipError`] for the first ledger refusal: no hand is in play,
/// a stack that cannot cover its commit, or an escrow that cannot cover
/// its refund. A refusal changes nothing: the machine drops the whole
/// cloned state.
fn apply_movements(
    chips: &mut Chips<String>,
    flow_state: &FlowState,
    movements: &[ChipMovement],
    request: RequestId,
) -> Result<Vec<Entry<String, MemberId>>, ChipError> {
    let mut entries = Vec::new();
    for movement in movements {
        match *movement {
            ChipMovement::Commit { seat, amount } => {
                let member = flow_state
                    .member_at(seat)
                    .expect("a movement names a seat in the hand");
                entries.push(
                    chips
                        .commit(member, amount, request)
                        .map_err(ChipError::Ledger)?,
                );
            }
            ChipMovement::Refund { seat, amount } => {
                let member = flow_state
                    .member_at(seat)
                    .expect("a movement names a seat in the hand");
                entries.push(chips.refund(member, amount).map_err(ChipError::Ledger)?);
            }
        }
    }
    Ok(entries)
}

/// Settle the ledger hand `flow_state` just ended (#288): a finished
/// Hold'em hand pays the module's outcome awards from escrow; anything
/// else (an aborted hand, or a score-only game) refunds every escrowed
/// chip and settles with no awards, which closes the hand with nothing
/// left to pay. Returns the ledger entries the settle appended, for the
/// history projection.
///
/// # Errors
///
/// The [`ChipError`] for the first ledger refusal: the awards do not pay
/// out exactly the pot, or the escrow cannot be refunded. A refusal
/// changes nothing: the machine drops the whole cloned state.
fn settle_hand(
    chips: &mut Chips<String>,
    flow_state: &FlowState,
) -> Result<Vec<Entry<String, MemberId>>, ChipError> {
    let mut entries = Vec::new();
    if let Some(awards) = flow_state.run.settlement_awards() {
        let mut by_member = BTreeMap::new();
        for (seat, amount) in awards {
            if amount > 0 {
                let member = flow_state
                    .member_at(seat)
                    .expect("an award names a seat in the hand");
                by_member.insert(member, amount);
            }
        }
        entries.extend(chips.settle(&by_member).map_err(ChipError::Ledger)?);
    } else {
        // No awards to pay: refund every escrowed chip to its stack,
        // then settle with no awards to close the hand.
        for member in flow_state.hand_members.iter().copied() {
            let held = chips.escrow(member);
            if held > 0 {
                entries.push(chips.refund(member, held).map_err(ChipError::Ledger)?);
            }
        }
        entries.extend(chips.settle(&BTreeMap::new()).map_err(ChipError::Ledger)?);
    }
    Ok(entries)
}

impl TableError {
    /// The wire status class for this refusal.
    ///
    /// Not `const`: the chip refusal clones its [`ChipError`] to map it.
    #[must_use]
    pub fn status(&self) -> StatusClass {
        match self {
            Self::Lifecycle(error) => error.status(),
            Self::Seating(error) => match error {
                SeatingError::Lifecycle(inner) => inner.status(),
                SeatingError::InvalidSeatCount
                | SeatingError::WrongGame
                | SeatingError::DuplicateMember
                | SeatingError::InvalidSeat => StatusClass::InvalidArgument,
                SeatingError::SeatOccupied
                | SeatingError::NotSeated
                | SeatingError::NoFillAvailable
                | SeatingError::RailWaiting
                | SeatingError::NotEnoughSeated
                | SeatingError::NotComputer
                | SeatingError::NoHumanSeated
                | SeatingError::ComputerNotSupported => StatusClass::FailedPrecondition,
            },
            Self::InvalidRules | Self::InvalidTurnTimer => StatusClass::InvalidArgument,
            Self::NotMember | Self::NotSystemPrincipal => StatusClass::PermissionDenied,
            Self::NoComputerTurn => StatusClass::FailedPrecondition,
            // Already in the requested state, like `GameUnchanged`.
            Self::InviteAlreadyMinted => StatusClass::FailedPrecondition,
            Self::Chips(error) => error.clone().status(),
            Self::Flow(refusal) => refusal.status,
            // The link driver reads the decision; a client never sees it.
            Self::LinkNotApplied(_) => StatusClass::FailedPrecondition,
        }
    }
}

/// One presence sync to fold into a command commit (#87,
/// `spec/PresenceLeadership.tla`): the service tracker's snapshot plus
/// the leader-pick entropy derived from the Away episode, so the pick
/// matches the view projection for the same episode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresenceSync {
    /// Members with recorded authenticated activity.
    pub seen: BTreeSet<MemberId>,
    /// Members currently Away.
    pub away: BTreeSet<MemberId>,
    /// Leader-selection entropy for this Away episode.
    pub entropy: u64,
}

/// Where a machine gets its [`PresenceSync`] (#87): called with the
/// exact state being committed against and the command's principal,
/// so the service resolves the actor, records their authenticated
/// activity and sweeps for Away against that state — no extra head
/// read to resolve the actor before the commit. `None` (a non-member
/// actor) leaves presence as stored. The source may be called again
/// on a conflict retry, against the fresh head; recording activity
/// and sweeping are idempotent at a given instant.
pub type PresenceSource =
    std::sync::Arc<dyn Fn(&SessionState, &Principal) -> Option<PresenceSync> + Send + Sync>;

/// The command processor for table sessions. The default machine
/// carries no presence source and leaves lifecycle presence as
/// stored (system drivers, timers, tests); the service attaches one
/// per member command with [`TableMachine::with_presence_source`],
/// and the sync folds into that command's commit before
/// authorization and the seating check read the leader or the
/// connected rail.
#[derive(Clone, Default)]
pub struct TableMachine {
    presence: Option<PresenceSource>,
}

impl std::fmt::Debug for TableMachine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TableMachine")
            .field("presence", &self.presence.as_ref().map(|_| "<source>"))
            .finish()
    }
}

impl TableMachine {
    /// A machine that syncs lifecycle presence from the fixed
    /// snapshot `presence` before applying the command, persisting
    /// the synced presence in the same commit. A refused command
    /// writes nothing, so the sync lands with the next committed
    /// command; views project the same sync without writing.
    #[must_use]
    pub fn with_presence(presence: PresenceSync) -> Self {
        Self::with_presence_source(std::sync::Arc::new(move |_, _| Some(presence.clone())))
    }

    /// A machine that syncs lifecycle presence from `source`, called
    /// against the state being committed (see [`PresenceSource`]).
    #[must_use]
    pub fn with_presence_source(source: PresenceSource) -> Self {
        Self {
            presence: Some(source),
        }
    }

    /// The computer turn awaiting its paced delivery, if the acting
    /// seat is a computer seat (#1564): the scheduler reads this
    /// after every commit, waits out the pacing delay, and delivers
    /// [`TableCommand::ComputerAct`] against [`ComputerTurn::token`].
    /// `None` for a human acting seat, no hand, a complete hand, or
    /// a game with no computer strategy yet.
    #[must_use]
    pub fn computer_turn(&self, state: &SessionState) -> Option<ComputerTurn> {
        let flow = state.flow.as_ref()?;
        let (seat, _action) = flow.computer_action()?;
        let token = flow.run.turn_token();
        if token == 0 {
            return None;
        }
        Some(ComputerTurn {
            hand_id: flow.hand_id.clone(),
            seat,
            token,
        })
    }
}

impl TableMachine {
    /// The lifecycle game for proto `rules`, or [`TableError::InvalidRules`].
    fn game_for(rules: &GameRules) -> Result<Game, TableError> {
        use dekki_proto::v1::Game as ProtoGame;
        if rules.rules_version.is_empty() {
            return Err(TableError::InvalidRules);
        }
        match ProtoGame::try_from(rules.game) {
            Ok(ProtoGame::TexasHoldEm) => Ok(Game::Holdem),
            Ok(ProtoGame::Hearts) => Ok(Game::Hearts),
            Ok(ProtoGame::BigTwo) => Ok(Game::BigTwo),
            Ok(ProtoGame::Euchre) => Ok(Game::Euchre),
            _ => Err(TableError::InvalidRules),
        }
    }

    /// The wire game for a lifecycle game: the inverse of
    /// [`Self::game_for`], for the saved-scores projection (#116).
    fn wire_game(game: Game) -> i32 {
        use dekki_proto::v1::Game as ProtoGame;
        (match game {
            Game::Holdem => ProtoGame::TexasHoldEm,
            Game::Hearts => ProtoGame::Hearts,
            Game::BigTwo => ProtoGame::BigTwo,
            Game::Euchre => ProtoGame::Euchre,
        }) as i32
    }

    /// The seat count the selected run uses: the host's `max_seats`
    /// choice for Hold'em (6, 9 or 10; 0 means the 10-seat default, so
    /// older clients that omit the field keep the full table), else the
    /// game's maximum. An out-of-range Hold'em seat count refuses the
    /// selection with [`TableError::InvalidRules`]; the seat map itself
    /// (`Seating::new`) re-checks the count, so no seat beyond the map
    /// can ever be taken.
    fn seat_count_for(rules: &GameRules, game: Game) -> Result<u8, TableError> {
        if game != Game::Holdem {
            return Ok(game.max_seats());
        }
        let max_seats = match &rules.settings {
            Some(WireSettings::HoldEm(settings)) => settings.max_seats,
            _ => 0,
        };
        match max_seats {
            0 => Ok(game.max_seats()),
            6 | 9 | 10 => Ok(u8::try_from(max_seats).expect("6, 9 and 10 fit in u8")),
            _ => Err(TableError::InvalidRules),
        }
    }

    /// A run ID drawn from the request entropy: `run-` plus 16 hex chars.
    fn run_id(ctx: &Context) -> String {
        let mut id = String::with_capacity(20);
        id.push_str("run-");
        for byte in ctx.seed.iter().take(8) {
            id.push_str(&format!("{byte:02x}"));
        }
        id
    }
}

impl Machine for TableMachine {
    type State = SessionState;
    type Principal = Principal;
    type Command = TableCommand;
    type Event = TableEvent;
    type Error = TableError;

    fn turn_token(&self, state: &Self::State) -> Option<u64> {
        // The flow's token while a hand is in progress: 0 between hands
        // (no check applies), 1 from the deal, then one higher per game
        // action. The command processor refuses an `act` whose expected
        // token does not match, so a stale turn is ABORTED before the
        // machine sees it.
        state.flow.as_ref().and_then(|flow| {
            let token = flow.run.turn_token();
            if token == 0 { None } else { Some(token) }
        })
    }

    fn apply(
        &self,
        state: &Self::State,
        principal: &Self::Principal,
        command: &Self::Command,
        ctx: &Context,
    ) -> Result<Applied<Self::State, Self::Event>, Self::Error> {
        // Presence sync (#87): fold the tracker's snapshot into this
        // commit first, so authorize and the seating connected-rail
        // check read the synced leader/present set and the synced
        // presence persists in the same head write. No source (a
        // system driver or timer), or no snapshot for this actor (a
        // non-member), leaves presence as stored. The source records
        // the actor's activity even when the command then refuses in
        // the domain; a replay or a stale-version refusal never
        // reaches `apply`, and the view that follows records it.
        let synced;
        let state = match self
            .presence
            .as_ref()
            .and_then(|source| source(state, principal))
        {
            Some(sync) => {
                synced = {
                    let mut next = state.clone();
                    next.membership
                        .sync_presence(&sync.seen, &sync.away, sync.entropy);
                    next
                };
                &synced
            }
            None => state,
        };
        // `Commit` in spec/TableActivity.tla: every committed command
        // stamps the activity time in the same head write, keeping the
        // larger of the stored time and this instance's clock.
        let mut applied = self.apply_command(state, principal, command, ctx)?;
        applied.state.last_activity_ms = state.last_activity_ms.max(ctx.now_ms);
        Ok(applied)
    }
}

impl TableMachine {
    /// Apply one turn action for `seat` in the current hand: the
    /// shared tail of `Act` (a member's move) and `ComputerAct`
    /// (the service's move for a computer seat), so both commit the
    /// same chip movements and public card events and advance the
    /// turn token by the same step. The caller has already checked
    /// the hand and resolved the seat.
    fn apply_turn(
        state: &SessionState,
        seat: Seat,
        action: &TurnAction,
        ctx: &Context,
    ) -> Result<Applied<SessionState, TableEvent>, TableError> {
        let mut next = state.clone();
        let mut flow_state = next.flow.take().expect("a flow exists");
        let mut entropy = RequestEntropy::from_seed(ctx.seed);
        let step = flow_state.run.apply_game(seat, action, &mut entropy)?;
        flow_state.run = step.run;
        let movements = step.movements;
        // Settlement write-through (#288): commit the call or wager
        // the action posted, and refund any uncalled excess the
        // street close returned, in event order.
        let request = RequestId(flow_state.run.turn_token());
        let entries = apply_movements(&mut next.chips, &flow_state, &movements, request)?;
        // Public card actions (#452) follow the chips, in the order
        // the step produced them: the call that closed a street
        // precedes the board it dealt and the showdown.
        let public = public_card_events(&flow_state, step.public);
        next.flow = Some(flow_state);
        let mut events = vec![TableEvent::SessionChanged];
        events.extend(
            entries
                .into_iter()
                .map(|entry| TableEvent::ChipAdjusted { entry }),
        );
        events.extend(public);
        Ok(Applied {
            state: next,
            events,
        })
    }

    /// The command's own transition, before the activity stamp.
    fn apply_command(
        &self,
        state: &SessionState,
        principal: &Principal,
        command: &TableCommand,
        ctx: &Context,
    ) -> Result<Applied<SessionState, TableEvent>, TableError> {
        match command {
            TableCommand::Join {
                invite_epoch,
                display_name,
            } => {
                let mut next = state.clone();
                let member = MemberId(next.next_member_id);
                next.membership
                    .join(principal.clone(), member, *invite_epoch)?;
                next.display_names.insert(member, display_name.clone());
                next.next_member_id = next
                    .next_member_id
                    .checked_add(1)
                    .ok_or(TableError::Lifecycle(LifecycleError::Overflow))?;
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::SelectGame { rules } => {
                let game = Self::game_for(rules)?;
                let seat_count = Self::seat_count_for(rules, game)?;
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let outgoing = state.lifecycle().game();
                let mut next = state.clone();
                // SelectGame never settles a hand, so nothing retires.
                // The lifecycle re-checks the leader, the idle phase
                // and the game change at commit (#84 `Commit`): a
                // switch drafted mid-hand or by a deposed leader is
                // refused here, however the preview was browsed.
                next.membership
                    .apply(LifecycleAction::SelectGame { actor, game }, entropy(ctx))?;
                let run_id = Self::run_id(ctx);
                next.selected_rules = Some(rules.clone());
                next.game_run_id = Some(run_id.clone());
                // A switch on a table that already has a game reseats
                // by the #84 prefill (#116): seated members in
                // clockwise order from the button fill the new seat
                // map, everyone else goes to the rail, and switching
                // to Hold'em keeps every seated member with the rest
                // of the larger map open. The service stores no
                // button seat (the projection carries none either),
                // so the walk starts at seat 1 — the same default
                // the switch sheet previews from. A first selection
                // starts from a fresh seat map at the run's seat
                // count — the host's `max_seats` choice for Hold'em,
                // else the game's maximum — owner in seat one.
                //
                // Unlike `switch_game`'s commit, a short four-seat
                // lineup does not refuse here: this same command is
                // the lobby's choose-game path, where the leader
                // picks the game before seating is complete and then
                // fills the open seats from the rail. The switch
                // sheet's confirm gate explains the shortfall; the
                // committed seats are still exactly the preview's.
                next.seating = Some(match (outgoing, state.seating.as_ref()) {
                    (Some(_), Some(seating)) => {
                        let preview =
                            switch_preview(state.lifecycle(), seating, Seat(1), game, seat_count)
                                .map_err(|error| match error {
                                SwitchError::Lifecycle(error) => TableError::Lifecycle(error),
                                SwitchError::Seating(error) => TableError::Seating(error),
                            })?;
                        Seating::from_selection(
                            next.lifecycle(),
                            game,
                            seat_count,
                            &preview.playing,
                        )?
                    }
                    _ => Seating::new(next.lifecycle(), seat_count)?,
                });
                // The outgoing run's scores are kept under its game
                // (#84 `HistoryKeptOnSwitch`); the new run starts at
                // zero. Only a run that actually began (a flow
                // exists) saves: switching away from a game nobody
                // played must not overwrite its earlier saved run
                // with zeros. Stacks are untouched — the switch
                // performs no chip operation.
                if let (Some(outgoing), Some(flow)) = (outgoing, state.flow.as_ref()) {
                    next.run_history.save(outgoing, flow.run.scores());
                    // The member-keyed copy the session view projects
                    // (#116): replace any earlier saved run of the
                    // outgoing game, keeping one entry per game.
                    let wire_game = Self::wire_game(outgoing);
                    next.saved_scores.retain(|saved| saved.game != wire_game);
                    next.saved_scores.push(SavedRunScore {
                        game: wire_game,
                        scores: flow.game_scores(),
                    });
                }
                // Readiness is per-run, so it resets; the flow resets
                // as well, so the new run starts from a fresh flow.
                next.ready.clear();
                next.flow = None;
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::GameSelected {
                        rules: rules.clone(),
                        game_run_id: run_id,
                    }],
                })
            }
            TableCommand::SetSeat { member, seat } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                let lifecycle = next.lifecycle().clone();
                let seating =
                    next.seating
                        .as_mut()
                        .ok_or(TableError::Seating(SeatingError::Lifecycle(
                            LifecycleError::NoGameSelected,
                        )))?;
                match seat {
                    Some(to) => seating.move_seat(&lifecycle, actor, *member, *to)?,
                    // Self-stand-up (#569): the model's `Stand` action
                    // lets any seated member free their own seat
                    // between hands, so a rail move naming the actor
                    // routes through `stand_up`, not the leader-only
                    // `move_to_rail`. Railing anyone else stays
                    // leader-only, as does every move to a seat.
                    None if *member == actor => seating.stand_up(&lifecycle, actor)?,
                    None => seating.move_to_rail(&lifecycle, actor, *member)?,
                }
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::AddComputerSeat { seat } | TableCommand::RemoveComputerSeat { seat } => {
                // spec/ComputerSeats.tla AddComputer / RemoveComputer
                // (#1563, #1564): the seat map enforces acting-leader,
                // between-hands, game and occupancy rules; the fresh
                // view then lists the seat in `computer_seats`.
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                let lifecycle = next.lifecycle().clone();
                let seating =
                    next.seating
                        .as_mut()
                        .ok_or(TableError::Seating(SeatingError::Lifecycle(
                            LifecycleError::NoGameSelected,
                        )))?;
                if matches!(command, TableCommand::AddComputerSeat { .. }) {
                    seating.add_computer(&lifecycle, actor, *seat)?;
                } else {
                    seating.remove_computer(&lifecycle, actor, *seat)?;
                }
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::SetReady { ready } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                next.ready.insert(actor, *ready);
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::AdjustStack {
                member,
                kind,
                amount,
                note,
            } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let (chips, events) = state.chips.apply(
                    state.lifecycle(),
                    actor,
                    &ChipCommand::Adjust {
                        member: *member,
                        kind: *kind,
                        amount: *amount,
                        note: note.clone(),
                    },
                )?;
                let mut next = state.clone();
                next.chips = chips;
                Ok(Applied {
                    state: next,
                    events: chip_events(events),
                })
            }
            TableCommand::SetDefaultStack { amount } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let (chips, events) = state.chips.apply(
                    state.lifecycle(),
                    actor,
                    &ChipCommand::SetDefaultStack { amount: *amount },
                )?;
                let mut next = state.clone();
                next.chips = chips;
                Ok(Applied {
                    state: next,
                    events: chip_events(events),
                })
            }
            TableCommand::BulkAdjustStack { adjustments } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let (chips, events) = state.chips.apply(
                    state.lifecycle(),
                    actor,
                    &ChipCommand::BulkAdjust {
                        adjustments: adjustments.clone(),
                    },
                )?;
                let mut next = state.clone();
                next.chips = chips;
                Ok(Applied {
                    state: next,
                    events: chip_events(events),
                })
            }
            TableCommand::ResetChips => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let (chips, events) =
                    state
                        .chips
                        .apply(state.lifecycle(), actor, &ChipCommand::Reset)?;
                let mut next = state.clone();
                next.chips = chips;
                Ok(Applied {
                    state: next,
                    events: chip_events(events),
                })
            }
            TableCommand::MoveDeal { seat } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                authorize(state.lifecycle(), actor, Capability::MoveDeal)?;
                let mut next = state.clone();
                // No run yet: a game is selected but no hand has begun.
                // Start a fresh run so the move has somewhere to land;
                // the next `BeginHand` reuses it (same game) and deals
                // from the moved dealer. With no game selected there is
                // no run to move.
                let mut flow_state = match next.flow.take() {
                    Some(flow_state) => flow_state,
                    None => {
                        let rules = next
                            .selected_rules
                            .clone()
                            .ok_or(TableError::Lifecycle(LifecycleError::NoGameSelected))?;
                        let game = next
                            .lifecycle()
                            .game()
                            .ok_or(TableError::Lifecycle(LifecycleError::NoGameSelected))?;
                        FlowState {
                            run: GameRun::new(game, &rules)?,
                            hand_members: Vec::new(),
                            hand_id: String::new(),
                        }
                    }
                };
                let mut entropy = RequestEntropy::from_seed(ctx.seed);
                flow_state.run = flow_state.run.move_dealer(*seat, &mut entropy)?;
                next.flow = Some(flow_state);
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::SetEuchreConfig {
                stick_the_dealer,
                allow_defend_alone,
            } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                authorize(state.lifecycle(), actor, Capability::SetEuchreConfig)?;
                // Between hands only: the hand in progress keeps the
                // config it was dealt under, and an archived table takes
                // no host actions.
                match state.lifecycle().phase() {
                    Phase::Playing => {
                        return Err(TableError::Lifecycle(LifecycleError::HandInProgress));
                    }
                    Phase::Archived => {
                        return Err(TableError::Lifecycle(LifecycleError::Archived));
                    }
                    Phase::Idle => {}
                }
                // The selected game must be Euchre: there is no Euchre
                // config to flip on any other run.
                let game = state
                    .lifecycle()
                    .game()
                    .ok_or(TableError::Lifecycle(LifecycleError::NoGameSelected))?;
                if game != Game::Euchre {
                    return Err(TableError::InvalidRules);
                }
                let mut next = state.clone();
                // Preserve the match target from the selected rules; a
                // missing settings block means the official defaults.
                // An out-of-range stored target is refused, like a fresh
                // `SelectGame` with the same rules would be.
                let mut rules = next
                    .selected_rules
                    .clone()
                    .ok_or(TableError::Lifecycle(LifecycleError::NoGameSelected))?;
                let defaults = EuchreConfig::default();
                let target_score = match &rules.settings {
                    Some(WireSettings::Euchre(settings)) if settings.target_score != 0 => {
                        u8::try_from(settings.target_score)
                            .map_err(|_| TableError::Flow(FlowRefusal::invalid_rules()))?
                    }
                    _ => defaults.target_score,
                };
                let config = EuchreConfig {
                    target_score,
                    stick_the_dealer: *stick_the_dealer,
                    allow_defend_alone: *allow_defend_alone,
                };
                // Refuses a zero target.
                config
                    .validate()
                    .map_err(|_| TableError::Flow(FlowRefusal::invalid_rules()))?;
                rules.settings = Some(WireSettings::Euchre(EuchreRules {
                    target_score: u32::from(target_score),
                    stick_the_dealer: *stick_the_dealer,
                    allow_defend_alone: *allow_defend_alone,
                }));
                next.selected_rules = Some(rules);
                // Retarget the live run, if one exists, so the next hand
                // deals under the new config. With no run yet the next
                // `BeginHand` builds it from the selected rules.
                if let Some(flow_state) = next.flow.as_mut() {
                    flow_state.run.set_euchre_config(config)?;
                }
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::SetBigTwoConfig {
                three_diamonds_every_hand,
                stop_on_first_out,
            } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                authorize(state.lifecycle(), actor, Capability::SetBigTwoConfig)?;
                // Between hands only: the hand in progress keeps the
                // config it was dealt under, and an archived table takes
                // no host actions.
                match state.lifecycle().phase() {
                    Phase::Playing => {
                        return Err(TableError::Lifecycle(LifecycleError::HandInProgress));
                    }
                    Phase::Archived => {
                        return Err(TableError::Lifecycle(LifecycleError::Archived));
                    }
                    Phase::Idle => {}
                }
                // The selected game must be Big Two: there is no Big Two
                // config to flip on any other run.
                let game = state
                    .lifecycle()
                    .game()
                    .ok_or(TableError::Lifecycle(LifecycleError::NoGameSelected))?;
                if game != Game::BigTwo {
                    return Err(TableError::InvalidRules);
                }
                let mut next = state.clone();
                let mut rules = next
                    .selected_rules
                    .clone()
                    .ok_or(TableError::Lifecycle(LifecycleError::NoGameSelected))?;
                rules.settings = Some(WireSettings::BigTwo(BigTwoRules {
                    three_diamonds_every_hand: *three_diamonds_every_hand,
                    stop_on_first_out: *stop_on_first_out,
                }));
                next.selected_rules = Some(rules);
                // Retarget the live run, if one exists, so the next hand
                // deals under the new config. With no run yet the next
                // `BeginHand` builds it from the selected rules.
                if let Some(flow_state) = next.flow.as_mut() {
                    flow_state
                        .run
                        .set_big_two_config(*three_diamonds_every_hand, *stop_on_first_out)?;
                }
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::SetTurnTimer { seconds } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                authorize(state.lifecycle(), actor, Capability::SetTurnTimer)?;
                // Between hands only: the hand in progress keeps the
                // timer it was dealt under (`TimerPinned` in
                // `spec/GameFlow.tla`), and an archived table takes no
                // host actions. The same refusal mapping as
                // `SetEuchreConfig`.
                match state.lifecycle().phase() {
                    Phase::Playing => {
                        return Err(TableError::Lifecycle(LifecycleError::HandInProgress));
                    }
                    Phase::Archived => {
                        return Err(TableError::Lifecycle(LifecycleError::Archived));
                    }
                    Phase::Idle => {}
                }
                // Off, or one of the fixed durations: anything else is
                // refused and changes nothing.
                match seconds {
                    None => {}
                    Some(seconds) if TURN_TIMER_SECONDS.contains(seconds) => {}
                    Some(_) => return Err(TableError::InvalidTurnTimer),
                }
                // A table setting, not a game setting: no game need be
                // selected, and it survives game selection. Stored
                // deadline creation at turn start reads it in a later
                // slice (#581); this arm only stores the setting.
                let mut next = state.clone();
                next.turn_timer_seconds = *seconds;
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::BeginHand { hand_id } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                // Seats gate the start: at least two seated, and no
                // connected rail member waiting for an open seat.
                if let Some(seating) = &state.seating {
                    seating.check_begin_hand(state.lifecycle(), actor)?;
                }
                let mut next = state.clone();
                // The hand's computer seats count as occupants
                // (#1582, spec/TableLifecycle.tla `begin`).
                let computers = state
                    .seating
                    .as_ref()
                    .map_or(0, dekki_table::seating::Seating::computer_count);
                next.membership.apply(
                    LifecycleAction::BeginHand { actor, computers },
                    entropy(ctx),
                )?;
                next.ready.clear();
                let rules = next
                    .selected_rules
                    .clone()
                    .expect("BeginHand requires a selected game");
                let run_id = next
                    .game_run_id
                    .clone()
                    .expect("BeginHand requires a game run");
                let game = next
                    .lifecycle()
                    .game()
                    .expect("BeginHand requires a selected game");
                // The flow's seats are compacted `1..=seat_count` in
                // table-seat order: the table seat map can have gaps
                // (a member in seat 3 with seat 2 open), and the flow
                // deals by contiguous seat count. The compacted order
                // is the hand's seat map, kept on the flow state for
                // acting-member lookups and views. Starting stacks come
                // from the ledger: the hand records what each seat
                // started with, for the settlement the end-hand slice
                // drives.
                // Computer seats (#1564) deal too: each takes its
                // reserved `computer_member` id, so every per-seat list
                // stays aligned with the hand's seats.
                let seated: Vec<MemberId> = next
                    .seating
                    .as_ref()
                    .map(dekki_table::seating::Seating::hand_occupants)
                    .unwrap_or_default();
                let seat_count =
                    u8::try_from(seated.len()).expect("the seat map caps at ten seats");
                let mut starting_stacks = std::collections::BTreeMap::new();
                for (index, member) in seated.iter().enumerate() {
                    starting_stacks.insert(
                        Seat(u8::try_from(index + 1).expect("the seat map caps at ten seats")),
                        next.chips.stack(*member),
                    );
                }
                // A fresh run starts a fresh flow; a later hand of the
                // same run reuses it (scores and dealer carry over).
                // A flow for another game cannot survive `SelectGame`
                // (which clears it), so a mismatch here rebuilds.
                let run = match next.flow.take() {
                    Some(existing) if existing.run.game() == game => existing.run,
                    _ => GameRun::new(game, &rules)?,
                };
                let mut deal_entropy = RequestEntropy::from_seed(ctx.seed);
                let (run, movements) =
                    run.start_hand(seat_count, starting_stacks, &mut deal_entropy)?;
                let participants = seated.clone();
                let flow_state = FlowState {
                    run,
                    hand_members: seated,
                    hand_id: hand_id.clone(),
                };
                // Settlement write-through (#288): open the ledger hand
                // in the same transaction, then commit the blinds the
                // deal posted (and refund any uncalled excess a run-out
                // at deal time returned). The ledger hand flag and the
                // lifecycle phase stay in step: both open here and both
                // close at `EndHand`.
                next.chips.begin_hand().map_err(ChipError::Ledger)?;
                let request = RequestId(flow_state.run.turn_token());
                let entries = apply_movements(&mut next.chips, &flow_state, &movements, request)?;
                next.flow = Some(flow_state);
                let mut events = vec![TableEvent::HandStarted {
                    rules,
                    game_run_id: run_id,
                    participants,
                }];
                events.extend(
                    entries
                        .into_iter()
                        .map(|entry| TableEvent::ChipAdjusted { entry }),
                );
                Ok(Applied {
                    state: next,
                    events,
                })
            }
            TableCommand::EndHand => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                // Settlement: the leader ends the hand, and members who
                // left mid-hand retire now. Their seats free in the same
                // commit, and their ready flags drop with them (#58).
                let retired = next
                    .membership
                    .apply(LifecycleAction::EndHand { actor }, entropy(ctx))?;
                // A pending deletion completes in the same commit that
                // retires the member: the name becomes the tombstone
                // (privacy-data.md §3 step 2, `Membership.tla` `End`),
                // the member leaves `pending_deletion`, and the next
                // deletion drive observes the committed retirement and
                // updates the deletion record. A plain leaver's name is
                // removed instead: it was kept only so the in-progress
                // hand still named its participants.
                let completed = next.membership.take_completed_deletions();
                for member in &completed {
                    next.display_names
                        .insert(*member, TOMBSTONE_NAME.to_owned());
                    next.pending_deletion.remove(member);
                }
                // Settlement write-through (#288): a finished hand settles
                // the module's awards from escrow; an unfinished hand
                // refunds every escrowed chip and closes with no awards.
                // The ledger hand opened at `BeginHand` closes here, in
                // the same transaction as the flow and the seat releases
                // below. When no hand is in progress (the flow is already
                // settled or in the lobby) the ledger hand is already
                // closed and there is nothing to settle.
                let mut entries = Vec::new();
                let mut hand_ended = None;
                if let Some(mut flow_state) = next.flow.take() {
                    let phase_before = flow_state.run.phase();
                    // Record the completion (#86) from the pre-settle
                    // flow: settling clears the module state the scores
                    // come from. Only a hand in progress ends here; a
                    // repeated EndHand between hands records nothing.
                    if matches!(phase_before, FlowPhase::Playing | FlowPhase::Dealing) {
                        let played = flow_state.run.is_complete();
                        hand_ended = Some(TableEvent::HandEnded {
                            hand_id: flow_state.hand_id.clone(),
                            played,
                            scores: if played {
                                flow_state.hand_game_scores()
                            } else {
                                Vec::new()
                            },
                            completed_at_unix_ms: ctx.now_ms,
                        });
                    }
                    let mut deal_entropy = RequestEntropy::from_seed(ctx.seed);
                    flow_state.run = flow_state.run.end_hand(&mut deal_entropy)?;
                    if matches!(phase_before, FlowPhase::Playing | FlowPhase::Dealing) {
                        entries = settle_hand(&mut next.chips, &flow_state)?;
                    }
                    next.flow = Some(flow_state);
                }
                let lifecycle = next.lifecycle().clone();
                for member in retired {
                    if let Some(seating) = next.seating.as_mut() {
                        let _ = seating.stand_up(&lifecycle, member);
                    }
                    next.ready.remove(&member);
                    if !completed.contains(&member) {
                        next.display_names.remove(&member);
                    }
                }
                let mut events = vec![TableEvent::SessionChanged];
                events.extend(
                    entries
                        .into_iter()
                        .map(|entry| TableEvent::ChipAdjusted { entry }),
                );
                // The completion record closes the commit, after the
                // settlement rows it summarizes.
                events.extend(hand_ended);
                Ok(Applied {
                    state: next,
                    events,
                })
            }
            TableCommand::Act { hand_id, action } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let flow_state = state
                    .flow
                    .as_ref()
                    .ok_or(TableError::Flow(FlowRefusal::no_hand()))?;
                if flow_state.hand_id != *hand_id {
                    return Err(TableError::Flow(FlowRefusal::wrong_hand()));
                }
                let seat = flow_state
                    .seat_of(actor)
                    .ok_or(TableError::Flow(FlowRefusal::not_seated()))?;
                Self::apply_turn(state, seat, action, ctx)
            }
            TableCommand::ComputerAct { hand_id } => {
                // Only the service moves for a computer seat
                // (`ComputerMovesByService`): a member's client can
                // never deliver this, however it is constructed.
                if *principal != system_principal() {
                    return Err(TableError::NotSystemPrincipal);
                }
                let flow_state = state
                    .flow
                    .as_ref()
                    .ok_or(TableError::Flow(FlowRefusal::no_hand()))?;
                if flow_state.hand_id != *hand_id {
                    return Err(TableError::Flow(FlowRefusal::wrong_hand()));
                }
                // The move is chosen here, from the acting computer
                // seat's view alone; the caller supplies no action.
                // No computer seat to act means the delivery is
                // stale (the turn moved on) and changes nothing.
                let (seat, action) = flow_state
                    .computer_action()
                    .ok_or(TableError::NoComputerTurn)?;
                Self::apply_turn(state, seat, &action, ctx)
            }
            TableCommand::RotateInvite { invite } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                next.membership
                    .apply(LifecycleAction::RotateInvite { actor }, entropy(ctx))?;
                next.install_invite(invite);
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::Archive => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                next.membership
                    .apply(LifecycleAction::Archive { actor }, entropy(ctx))?;
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::Restore { invite } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                next.membership
                    .apply(LifecycleAction::Restore { actor }, entropy(ctx))?;
                next.install_invite(invite);
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::MintInvite { invite } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                if state.lifecycle().owner() != actor {
                    return Err(TableError::Lifecycle(LifecycleError::PermissionDenied));
                }
                if state.invite_envelope.is_some() {
                    return Err(TableError::InviteAlreadyMinted);
                }
                let mut next = state.clone();
                next.install_invite(invite);
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::Leave => {
                let member = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                // A mid-hand leave goes Away: the name stays until
                // EndHand retires the member at settlement, matching
                // RequestDelete's deliberate design (privacy-data.md §4)
                // so live views keep naming the hand's participants. A
                // leave between hands retires at once and drops the name
                // with it.
                if next.membership.leave(member, entropy(ctx))? == MemberState::Retired {
                    next.display_names.remove(&member);
                }
                // Between hands the leaver's seat frees at once; during a
                // hand the seat stays pinned until EndHand retires them at
                // settlement (which frees the seat in the same commit).
                let lifecycle = next.lifecycle().clone();
                if lifecycle.phase() == Phase::Idle
                    && let Some(seating) = next.seating.as_mut()
                {
                    let _ = seating.stand_up(&lifecycle, member);
                }
                next.ready.remove(&member);
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::RemoveMember { member } => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                next.membership.remove(actor, *member, entropy(ctx))?;
                // Seat release mirrors the Leave arm: removal is refused
                // during a hand, so between hands the seat frees at once
                // and the ready flag drops with it.
                next.display_names.remove(member);
                let lifecycle = next.lifecycle().clone();
                if lifecycle.phase() == Phase::Idle
                    && let Some(seating) = next.seating.as_mut()
                {
                    let _ = seating.stand_up(&lifecycle, *member);
                }
                next.ready.remove(member);
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::RequestDelete => {
                let member = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                match next.membership.request_delete(member, entropy(ctx))? {
                    DeleteOutcome::Completed => {
                        // The name becomes the tombstone instead of being
                        // removed, so other players' history still renders
                        // the member (privacy-data.md §3 step 2). The
                        // ledger entries keep referring to the retired
                        // member ID, and the frozen stack never moves.
                        next.display_names.insert(member, TOMBSTONE_NAME.to_owned());
                        next.pending_deletion.remove(&member);
                        let lifecycle = next.lifecycle().clone();
                        if lifecycle.phase() == Phase::Idle
                            && let Some(seating) = next.seating.as_mut()
                        {
                            let _ = seating.stand_up(&lifecycle, member);
                        }
                    }
                    DeleteOutcome::PendingUntilSettlement => {
                        // The member went Away for the rest of this hand
                        // and cannot act; the name stays as-is until the
                        // hand settles, so the in-progress hand still
                        // names its participants. The seat stays pinned
                        // until settlement retires the member.
                        next.pending_deletion.insert(member);
                    }
                }
                next.ready.remove(&member);
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::LinkAccount {
                account,
                resolution,
            } => {
                let mut next = state.clone();
                let decision = next.membership.link_account(
                    principal,
                    account.clone(),
                    *resolution,
                    entropy(ctx),
                )?;
                let LinkDecision::Apply { retire, .. } = decision else {
                    return Err(TableError::LinkNotApplied(decision));
                };
                // The kept ID keeps its name, seat, stack and history. A
                // retired one leaves like a removed member: retirement
                // only happens between hands, so its seat frees at once.
                if let Some(retired) = retire {
                    next.display_names.remove(&retired);
                    let lifecycle = next.lifecycle().clone();
                    if let Some(seating) = next.seating.as_mut() {
                        let _ = seating.stand_up(&lifecycle, retired);
                    }
                    next.ready.remove(&retired);
                }
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
        }
    }
}

/// Map chip-command events onto table events: one event per ledger entry,
/// so each entry keeps its own cursor for the history projection.
fn chip_events(events: Vec<ChipEvent<String>>) -> Vec<TableEvent> {
    events
        .into_iter()
        .map(|event| match event {
            ChipEvent::Adjusted(entry) => TableEvent::ChipAdjusted { entry },
            ChipEvent::DefaultStackSet { previous, amount } => {
                TableEvent::DefaultStackSet { previous, amount }
            }
        })
        .collect()
}

/// Leader-selection entropy from the request context.
fn entropy(ctx: &Context) -> u64 {
    u64::from_le_bytes(ctx.seed[..8].try_into().expect("seed is 32 bytes"))
}

/// The lifecycle phase as a wire [`Phase`].
#[must_use]
pub fn wire_phase(phase: Phase) -> dekki_proto::v1::Phase {
    use dekki_proto::v1::Phase as Wire;
    match phase {
        Phase::Idle => Wire::BetweenHands,
        Phase::Playing => Wire::Playing,
        Phase::Archived => Wire::Archived,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_auth::PrincipalKind;
    use dekki_proto::v1::Game as ProtoGame;
    use dekki_rules_core::Card;
    use dekki_table::flow::FlowPhase;
    use dekki_table::lifecycle::MemberState;

    fn principal(subject: &str) -> Principal {
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind: PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        }
    }

    fn ctx() -> Context {
        Context {
            now_ms: 1_000,
            seed: [7; 32],
        }
    }

    fn holdem_rules() -> GameRules {
        GameRules {
            game: ProtoGame::TexasHoldEm as i32,
            rules_version: "1".to_owned(),
            settings: None,
        }
    }

    /// Euchre with the official defaults (#42): stick-the-dealer, no
    /// defending alone, target 10.
    fn euchre_rules() -> GameRules {
        GameRules {
            game: ProtoGame::Euchre as i32,
            rules_version: "1".to_owned(),
            settings: Some(WireSettings::Euchre(EuchreRules {
                target_score: 10,
                stick_the_dealer: true,
                allow_defend_alone: false,
            })),
        }
    }

    /// Big Two with the official defaults (#550): previous winner leads
    /// hands 2+ and full finishing order.
    fn big_two_rules() -> GameRules {
        GameRules {
            game: ProtoGame::BigTwo as i32,
            rules_version: "1".to_owned(),
            settings: Some(WireSettings::BigTwo(BigTwoRules {
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
            })),
        }
    }

    fn apply(
        machine: &TableMachine,
        state: &SessionState,
        who: &Principal,
        command: &TableCommand,
    ) -> Result<Applied<SessionState, TableEvent>, TableError> {
        machine.apply(state, who, command, &ctx())
    }

    /// `spec/TableActivity.tla`: the alternative
    /// `spec/alternatives/TableActivityOverwrite.cfg` violates
    /// `CoversEveryCommit` when a commit from an instance whose clock is
    /// behind lands after a later one. Replay that order: instance A
    /// commits at 3, then instance B, whose clock reads 1, commits.
    #[test]
    fn activity_time_keeps_the_latest_commit_across_skewed_clocks() {
        let machine = TableMachine::default();
        let state = SessionState::create(
            "Friday".to_owned(),
            principal("owner"),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        assert_eq!(state.last_activity_ms, 0, "set by the service at create");
        let join = |who: &str| TableCommand::Join {
            invite_epoch: 1,
            display_name: who.to_owned(),
        };
        let at = |now_ms| Context {
            now_ms,
            seed: [7; 32],
        };
        let ahead = machine
            .apply(&state, &principal("a"), &join("A"), &at(3_000))
            .expect("join succeeds")
            .state;
        assert_eq!(ahead.last_activity_ms, 3_000);
        let behind = machine
            .apply(&ahead, &principal("b"), &join("B"), &at(1_000))
            .expect("join succeeds")
            .state;
        assert_eq!(
            behind.last_activity_ms, 3_000,
            "a lagging clock never moves the activity time back"
        );
        let later = machine
            .apply(&behind, &principal("c"), &join("C"), &at(5_000))
            .expect("join succeeds")
            .state;
        assert_eq!(later.last_activity_ms, 5_000);

        // A refused command commits nothing, so it stamps nothing.
        assert!(
            machine
                .apply(&later, &principal("a"), &join("A again"), &at(9_000))
                .is_err()
        );
    }

    /// A minted invite for command tests: the machine never opens the
    /// envelope, so placeholder bytes stand in for a sealed code.
    fn minted_invite() -> MintedInvite {
        MintedInvite {
            envelope: dekki_invite::InviteEnvelope {
                wrapped_key: vec![1; 48],
                ciphertext: vec![2; 28],
            },
            tags: dekki_invite::InviteIndexTags {
                current: dekki_invite::IndexTag {
                    version: 1,
                    tag: [3; 32],
                },
                previous: None,
            },
            created_at_ms: 1_000,
        }
    }

    /// A minted invite stamped at the given time, with placeholder
    /// bytes derived from the stamp so a rotation visibly replaces
    /// the envelope and tags.
    fn minted_invite_at(created_at_ms: u64) -> MintedInvite {
        let byte = u8::try_from(created_at_ms % 251).expect("a byte fits");
        MintedInvite {
            envelope: dekki_invite::InviteEnvelope {
                wrapped_key: vec![byte; 48],
                ciphertext: vec![byte; 28],
            },
            tags: dekki_invite::InviteIndexTags {
                current: dekki_invite::IndexTag {
                    version: 1,
                    tag: [byte; 32],
                },
                previous: None,
            },
            created_at_ms,
        }
    }

    fn fresh_state() -> (Principal, SessionState) {
        let owner = principal("owner");
        let state = SessionState::create(
            "Friday game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        (owner, state)
    }

    #[test]
    fn mint_invite_installs_the_envelope_and_tags() {
        let machine = TableMachine::default();
        let (owner, state) = fresh_state();
        assert!(state.invite_envelope.is_none());
        assert!(state.invite_tags.is_none());
        assert_eq!(state.invite_created_at_ms, 0);
        let minted = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::MintInvite {
                invite: minted_invite(),
            },
        )
        .expect("owner mints");
        assert!(minted.state.invite_envelope.is_some());
        assert!(minted.state.invite_tags.is_some());
        assert_eq!(minted.state.invite_created_at_ms, 1_000);
        assert_eq!(
            minted.state.invite_generation(),
            dekki_invite::InviteGeneration {
                epoch: 1,
                created_at_ms: 1_000,
            }
        );
        assert_eq!(minted.events, vec![TableEvent::SessionChanged]);
    }

    #[test]
    fn second_mint_is_refused_and_a_member_non_owner_cannot_mint() {
        let machine = TableMachine::default();
        let (owner, state) = fresh_state();
        let minted = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::MintInvite {
                invite: minted_invite(),
            },
        )
        .expect("owner mints");
        let refused = apply(
            &machine,
            &minted.state,
            &owner,
            &TableCommand::MintInvite {
                invite: minted_invite_at(2_000),
            },
        )
        .expect_err("a second mint is refused");
        assert_eq!(refused, TableError::InviteAlreadyMinted);
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        // A non-member cannot mint at all.
        let refused = apply(
            &machine,
            &state,
            &principal("guest"),
            &TableCommand::MintInvite {
                invite: minted_invite(),
            },
        )
        .expect_err("a non-member cannot mint");
        assert_eq!(refused, TableError::NotMember);
        // A member who is not the owner is refused by the lifecycle.
        let joined = apply(
            &machine,
            &minted.state,
            &principal("guest"),
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("guest joins");
        let refused = apply(
            &machine,
            &joined.state,
            &principal("guest"),
            &TableCommand::MintInvite {
                invite: minted_invite_at(2_000),
            },
        )
        .expect_err("a non-owner member cannot mint");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn rotate_replaces_the_envelope_and_bumps_the_epoch() {
        let machine = TableMachine::default();
        let (owner, state) = fresh_state();
        let minted = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::MintInvite {
                invite: minted_invite(),
            },
        )
        .expect("owner mints");
        let rotated = apply(
            &machine,
            &minted.state,
            &owner,
            &TableCommand::RotateInvite {
                invite: minted_invite_at(2_000),
            },
        )
        .expect("owner rotates");
        assert_eq!(rotated.state.invite_created_at_ms, 2_000);
        assert_eq!(
            rotated
                .state
                .invite_tags
                .expect("tags installed")
                .current
                .tag,
            [u8::try_from(2_000 % 251).expect("a byte fits"); 32]
        );
        assert_eq!(rotated.state.invite_generation().epoch, 2);
    }

    #[test]
    fn restore_replaces_the_envelope_after_archive() {
        let machine = TableMachine::default();
        let (owner, state) = fresh_state();
        let minted = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::MintInvite {
                invite: minted_invite(),
            },
        )
        .expect("owner mints");
        let archived =
            apply(&machine, &minted.state, &owner, &TableCommand::Archive).expect("owner archives");
        let restored = apply(
            &machine,
            &archived.state,
            &owner,
            &TableCommand::Restore {
                invite: minted_invite_at(3_000),
            },
        )
        .expect("owner restores");
        assert_eq!(restored.state.invite_created_at_ms, 3_000);
        assert_eq!(restored.state.invite_generation().epoch, 2);
    }

    #[test]
    fn create_join_select_begin() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut state = SessionState::create(
            "Friday game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &principal("guest"),
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        state = joined.state;
        assert_eq!(state.lifecycle().members().len(), 2);
        assert_eq!(state.next_member_id, 3);
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("owner selects a game");
        state = selected.state;
        assert_eq!(state.lifecycle().game(), Some(Game::Holdem));
        assert!(
            state
                .game_run_id
                .as_ref()
                .is_some_and(|id| id.starts_with("run-"))
        );
        // The guest waits on the rail: the hand cannot start until the
        // leader seats them.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect_err("a waiting rail member blocks the start");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        let seated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = seated.state;
        // Fund both members (#288): the hand deals the ledger's stacks.
        state = fund_both(&machine, &state, &owner);
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("leader begins the hand");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
        // The start records exactly the seated members as participants
        // (#86, `spec/Membership.tla` `RecordedParticipantsMatchSeats`),
        // so history can scope a retired member to hands they played.
        match &begun.events[0] {
            TableEvent::HandStarted { participants, .. } => {
                assert_eq!(participants, &vec![MemberId(1), MemberId(2)]);
            }
            other => panic!("first event is the hand start: {other:?}"),
        }
    }

    #[test]
    fn hand_started_rows_without_participants_still_decode() {
        // Log rows written before participants were recorded (#86)
        // carry no `participants` field; they decode with an empty
        // list, which history treats as unscoped.
        let rules = dekki_proto::v1::GameRules {
            game: dekki_proto::v1::Game::TexasHoldEm as i32,
            rules_version: "1".to_owned(),
            settings: None,
        };
        let mut value = serde_json::to_value(TableEvent::HandStarted {
            rules,
            game_run_id: "run-a".to_owned(),
            participants: vec![MemberId(1)],
        })
        .expect("event serializes");
        value
            .get_mut("HandStarted")
            .and_then(serde_json::Value::as_object_mut)
            .expect("variant object")
            .remove("participants");
        let decoded: TableEvent = serde_json::from_value(value).expect("legacy row decodes");
        match decoded {
            TableEvent::HandStarted { participants, .. } => {
                assert!(participants.is_empty());
            }
            other => panic!("hand start expected: {other:?}"),
        }
    }

    /// The same user (same `iss` + `sub`) keeps their membership when
    /// they upgrade from guest to account (#292): the guest join
    /// resolves under the account provider, and the account principal
    /// can act — no `PERMISSION_DENIED`, no second membership.
    #[test]
    fn guest_upgrade_keeps_membership_across_providers() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut state = SessionState::create(
            "Friday game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let guest = Principal {
            issuer: "dekki-test".to_owned(),
            subject: "guest".to_owned(),
            kind: PrincipalKind::Guest,
        };
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("guest joins");
        state = joined.state;
        assert_eq!(state.membership.active_member(&guest), Some(MemberId(2)));

        // The same user after linking a Google credential: same subject,
        // provider `google.com` instead of anonymous.
        let account = Principal {
            issuer: "dekki-test".to_owned(),
            subject: "guest".to_owned(),
            kind: PrincipalKind::Account {
                provider: "google.com".to_owned(),
            },
        };
        assert_eq!(
            state.membership.active_member(&account),
            Some(MemberId(2)),
            "one member across providers"
        );
        let ready = apply(
            &machine,
            &state,
            &account,
            &TableCommand::SetReady { ready: true },
        )
        .expect("the upgraded account can act as the same member");
        state = ready.state;
        assert_eq!(state.membership.active_member(&account), Some(MemberId(2)));

        // And the upgraded account cannot join a second time.
        assert_eq!(
            apply(
                &machine,
                &state,
                &account,
                &TableCommand::Join {
                    invite_epoch: 1,
                    display_name: "Guest".to_owned(),
                },
            )
            .expect_err("already a member")
            .status(),
            StatusClass::AlreadyExists
        );
    }

    #[test]
    fn begin_hand_needs_two_members() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut state = SessionState::create(
            "Solo".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect_err("one member cannot start a hand");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn select_creates_seating_with_owner_in_seat_one() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        let seating = selected.state.seating.as_ref().expect("seating exists");
        assert_eq!(seating.seats().len(), 10);
        assert_eq!(seating.seats()[0], Some(OWNER_ID));
        assert!(seating.seats()[1..].iter().all(Option::is_none));
        // Hearts seats four.
        let hearts = GameRules {
            game: ProtoGame::Hearts as i32,
            rules_version: "1".to_owned(),
            settings: None,
        };
        let reselected = apply(
            &machine,
            &selected.state,
            &owner,
            &TableCommand::SelectGame { rules: hearts },
        )
        .expect("reselect succeeds");
        let seating = reselected.state.seating.as_ref().expect("seating exists");
        assert_eq!(seating.seats().len(), 4);
    }

    #[test]
    fn set_seat_moves_and_rails_leader_only() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        state = joined.state;
        // No game selected yet: no seat map to move in.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect_err("no game means no seats");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        // A non-leader cannot move to a seat, even their own seat.
        // Standing up to the rail is the one exception (#569, below).
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect_err("only the leader moves seats");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        // Leader seats the guest in seat two.
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        assert_eq!(
            state.seating.as_ref().unwrap().seats()[1],
            Some(MemberId(2))
        );
        // Seat two is now occupied.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: OWNER_ID,
                seat: Some(2),
            },
        )
        .expect_err("occupied seat is refused");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        // Seat eleven does not exist on a ten-seat map.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(11),
            },
        )
        .expect_err("seat out of range is refused");
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
        // The leader rails the guest again.
        let railed = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: None,
            },
        )
        .expect("leader rails the guest");
        assert!(
            railed
                .state
                .seating
                .as_ref()
                .unwrap()
                .seats()
                .iter()
                .all(|seat| *seat != Some(MemberId(2)))
        );
    }

    /// #569: `Stand` in `spec/TableSeating.tla` — a seated non-leader
    /// moves themselves to the rail between hands, while every other
    /// seat move stays leader-only.
    #[test]
    fn non_leader_stands_up_but_cannot_move_other_seats() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        state = joined.state;
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        // The leader seats the guest in seat two.
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        // A non-leader cannot rail another member, not even the owner.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetSeat {
                member: OWNER_ID,
                seat: None,
            },
        )
        .expect_err("only the leader rails another member");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        // A non-leader cannot move their own seat either.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(3),
            },
        )
        .expect_err("only the leader moves a member to a seat");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        // But the guest can stand up to the rail themselves.
        let stood = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: None,
            },
        )
        .expect("non-leader stands up");
        state = stood.state;
        assert!(
            state
                .seating
                .as_ref()
                .unwrap()
                .seats()
                .iter()
                .all(|seat| *seat != Some(MemberId(2))),
            "standing up frees the guest's seat"
        );
        assert_eq!(
            state.seating.as_ref().unwrap().seats()[0],
            Some(OWNER_ID),
            "the owner's seat is untouched"
        );
        // Standing up again from the rail is refused: no seat to free.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: None,
            },
        )
        .expect_err("already on the rail");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        // The leader standing up themselves still works, through the
        // same self-rail route.
        let stood = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: OWNER_ID,
                seat: None,
            },
        )
        .expect("leader stands up");
        assert!(
            stood
                .state
                .seating
                .as_ref()
                .unwrap()
                .seats()
                .iter()
                .all(Option::is_none)
        );
    }

    #[test]
    fn set_ready_is_per_member_and_resets_on_hand_start() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        state = joined.state;
        let ready = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetReady { ready: true },
        )
        .expect("guest marks ready");
        state = ready.state;
        assert_eq!(state.ready.get(&MemberId(2)), Some(&true));
        assert_eq!(state.ready.get(&OWNER_ID), None);
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        assert!(state.ready.is_empty(), "selecting a game clears ready");
        // Seat the guest, mark ready, start the hand: ready clears again.
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let ready = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetReady { ready: true },
        )
        .expect("guest marks ready");
        state = ready.state;
        // Fund both members (#288): the hand deals the ledger's stacks.
        state = fund_both(&machine, &state, &owner);
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        assert!(begun.state.ready.is_empty(), "starting clears ready");
    }

    #[test]
    fn begin_hand_waits_for_the_rail() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let third = principal("third");
        let fourth = principal("fourth");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        for (who, name) in [(&guest, "Guest"), (&third, "Third"), (&fourth, "Fourth")] {
            let joined = apply(
                &machine,
                &state,
                who,
                &TableCommand::Join {
                    invite_epoch: 1,
                    display_name: name.to_owned(),
                },
            )
            .expect("join succeeds");
            state = joined.state;
        }
        let hearts = GameRules {
            game: ProtoGame::Hearts as i32,
            rules_version: "1".to_owned(),
            settings: None,
        };
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame { rules: hearts },
        )
        .expect("select succeeds");
        state = selected.state;
        // Two seated, but the third member waits on the rail with an open seat.
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect_err("a waiting rail member blocks the start");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        // Hearts deals four seats, so the rail must fill completely.
        for member in [MemberId(3), MemberId(4)] {
            let seat = u8::try_from(member.0).expect("member IDs fit in a seat");
            let moved = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::SetSeat {
                    member,
                    seat: Some(seat),
                },
            )
            .expect("leader seats the rail");
            state = moved.state;
        }
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts once the rail is seated");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
    }

    #[test]
    fn away_owner_moves_leadership_to_the_acting_leader() {
        // #87 (`spec/PresenceLeadership.tla`): a delivered Away sweep
        // disconnects the owner in the same commit, so the connected
        // guest is authorized as acting leader; the owner's return
        // reconnects and retakes the lead at once.
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        state = joined.state;
        assert_eq!(state.lifecycle().leader(), Some(OWNER_ID));
        // Without the sync the guest is not the leader and cannot
        // select the game.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect_err("a non-leader cannot select the game");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        // Owner seen then Away, guest active: the sync folds into the
        // guest's command, which now authorizes as acting leader.
        let away_owner = TableMachine::with_presence(PresenceSync {
            seen: BTreeSet::from([OWNER_ID, MemberId(2)]),
            away: BTreeSet::from([OWNER_ID]),
            entropy: 0,
        });
        let selected = apply(
            &away_owner,
            &state,
            &guest,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("the acting leader selects while the owner is Away");
        state = selected.state;
        assert_eq!(state.lifecycle().leader(), Some(MemberId(2)));
        assert!(!state.lifecycle().present().contains(&OWNER_ID));
        assert!(state.lifecycle().present().contains(&MemberId(2)));
        // Owner activity reconnects: the next committed command
        // carries the sync and the owner leads again.
        let owner_back = TableMachine::with_presence(PresenceSync {
            seen: BTreeSet::from([OWNER_ID, MemberId(2)]),
            away: BTreeSet::new(),
            entropy: 0,
        });
        let ready = apply(
            &owner_back,
            &state,
            &owner,
            &TableCommand::SetReady { ready: true },
        )
        .expect("the returning owner acts");
        assert_eq!(ready.state.lifecycle().leader(), Some(OWNER_ID));
        assert!(ready.state.lifecycle().present().contains(&OWNER_ID));
    }

    #[test]
    fn begin_hand_ignores_an_away_rail_member() {
        // #87: the seating connected-rail check follows Away — a
        // waiting rail member holds the start, an Away one does not.
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let third = principal("third");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        for (who, name) in [(&guest, "Guest"), (&third, "Third")] {
            let joined = apply(
                &machine,
                &state,
                who,
                &TableCommand::Join {
                    invite_epoch: 1,
                    display_name: name.to_owned(),
                },
            )
            .expect("join succeeds");
            state = joined.state;
        }
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = fund_both(&machine, &moved.state, &owner);
        // Third member on the rail with open seats: waiting holds it.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect_err("a waiting rail member blocks the start");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        // The same rail member Away: the sync disconnects them in
        // this commit and the hand starts without them.
        let away_rail = TableMachine::with_presence(PresenceSync {
            seen: BTreeSet::from([OWNER_ID, MemberId(2), MemberId(3)]),
            away: BTreeSet::from([MemberId(3)]),
            entropy: 0,
        });
        let begun = apply(
            &away_rail,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("an Away rail member does not hold the start");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
        assert!(!begun.state.lifecycle().present().contains(&MemberId(3)));
    }

    #[test]
    fn leave_frees_the_seat_between_hands() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        state = joined.state;
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let ready = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetReady { ready: true },
        )
        .expect("guest marks ready");
        state = ready.state;
        let left = apply(&machine, &state, &guest, &TableCommand::Leave).expect("leave succeeds");
        let seating = left.state.seating.as_ref().expect("seating exists");
        assert!(
            seating
                .seats()
                .iter()
                .all(|seat| *seat != Some(MemberId(2))),
            "the leaver's seat is free"
        );
        assert!(!left.state.ready.contains_key(&MemberId(2)));
    }

    #[test]
    fn end_hand_settles_a_mid_hand_leave() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
        state = begun.state;
        let ready = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetReady { ready: true },
        )
        .expect("guest marks ready");
        state = ready.state;
        let left = apply(&machine, &state, &guest, &TableCommand::Leave).expect("leave succeeds");
        assert_eq!(
            left.state.membership.state(MemberId(2)),
            Some(MemberState::Leaving),
            "a mid-hand leave goes Away, not retired yet"
        );
        let seating = left.state.seating.as_ref().expect("seating exists");
        assert!(
            seating.seats().contains(&Some(MemberId(2))),
            "the leaver's seat stays pinned mid-hand"
        );
        state = left.state;
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader settles the hand");
        assert_eq!(ended.state.lifecycle().phase(), Phase::Idle);
        assert_eq!(
            ended.state.membership.state(MemberId(2)),
            Some(MemberState::Retired),
            "settlement retires the Away member"
        );
        let seating = ended.state.seating.as_ref().expect("seating exists");
        assert!(
            seating
                .seats()
                .iter()
                .all(|seat| *seat != Some(MemberId(2))),
            "the retired member's seat is free"
        );
        assert!(!ended.state.ready.contains_key(&MemberId(2)));
        let refused = apply(&machine, &ended.state, &guest, &TableCommand::Leave)
            .expect_err("a retired member cannot act");
        assert_eq!(refused, TableError::NotMember);
        // The freed seat can be retaken: the guest rejoins under a fresh
        // invite, takes seat 2 again, and the next hand starts.
        state = ended.state;
        let rotated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RotateInvite {
                invite: minted_invite(),
            },
        )
        .expect("owner rotates");
        state = rotated.state;
        let rejoined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 2,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("a fresh invite admits a new membership");
        state = rejoined.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(3),
                seat: Some(2),
            },
        )
        .expect("leader seats the rejoined guest");
        state = moved.state;
        // The rejoined member is a new membership with no chips (#288):
        // fund them before the next hand.
        let granted = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AdjustStack {
                member: MemberId(3),
                kind: AdjustKind::Grant,
                amount: 100,
                note: "test funding".to_owned(),
            },
        )
        .expect("host grants the rejoined guest");
        state = granted.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("the next hand starts with the retaken seat");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
    }

    #[test]
    fn end_hand_is_leader_only_and_requires_a_hand() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        let refused = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect_err("ending a hand between hands is refused");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        state = begun.state;
        let refused = apply(&machine, &state, &guest, &TableCommand::EndHand)
            .expect_err("a non-leader cannot settle the hand");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn end_hand_settles_a_finished_hand_and_credits_the_winner() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        state = begun.state;
        // The button (the acting member) folds; the other seat wins by
        // fold and the hand completes.
        let acting_id = hand_view(&state, MemberId(1))
            .acting_member_id
            .expect("a member is to act");
        let acting: usize = acting_id.parse().expect("a numeric member ID");
        let acting_principal = if acting == 1 { &owner } else { &guest };
        let folded = apply(
            &machine,
            &state,
            acting_principal,
            &TableCommand::Act {
                hand_id: "hand-1".to_owned(),
                action: TurnAction::Holdem(dekki_game_holdem::Action::Fold),
            },
        )
        .expect("the button folds");
        state = folded.state;
        assert!(
            state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete(),
            "the fold win completes the hand"
        );
        let module_stacks = state
            .flow
            .as_ref()
            .expect("a flow exists")
            .run
            .holdem_stacks()
            .expect("Hold'em stacks");
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader settles the hand");
        let flow = ended.state.flow.as_ref().expect("a flow exists");
        assert_eq!(flow.run.phase(), FlowPhase::Settled);
        assert_eq!(
            flow.run.scores().iter().sum::<u32>(),
            1,
            "exactly one run point is credited"
        );
        let winner_seat = if acting == 1 { 2 } else { 1 };
        assert_eq!(
            flow.run.scores()[winner_seat - 1],
            1,
            "the fold-win seat is credited"
        );
        // The winner's ledger stack is the module's final stack.
        let winner_member = flow
            .member_at(Seat(u8::try_from(winner_seat).expect("seat fits")))
            .expect("the winner's seat");
        assert_eq!(
            ended.state.chips.stack(winner_member),
            module_stacks[winner_seat - 1],
            "the fold-win winner settles to the module's stack"
        );
        // The next hand starts.
        let begun = apply(
            &machine,
            &ended.state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-2".to_owned(),
            },
        )
        .expect("the next hand starts");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
    }

    #[test]
    fn end_hand_settles_holdem_chips_to_the_ledger() {
        // #288: a Hold'em hand settles its chips — the blinds, the calls
        // and the showdown awards move through the ledger, so the stacks
        // after the hand are the module's final stacks and the total is
        // conserved.
        let (machine, owner, guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        // The deal posts the blinds: 3 chips leave the stacks for the
        // pot. Which seat posts which blind depends on the drawn button,
        // so only the totals are pinned.
        assert_eq!(
            begun.state.chips.stack(MemberId(1)) + begun.state.chips.stack(MemberId(2)),
            197,
            "the blinds leave the stacks"
        );
        assert_eq!(
            begun.state.chips.escrow(MemberId(1)) + begun.state.chips.escrow(MemberId(2)),
            3,
            "the blinds are in escrow"
        );
        assert!(begun.state.chips.ledger().is_conserved());
        assert!(
            begun
                .events
                .iter()
                .any(|event| matches!(event, TableEvent::ChipAdjusted { .. })),
            "the deal's blinds append ledger entries"
        );
        state = begun.state;
        // Play to the showdown without folding: check when it is offered,
        // call otherwise. No raises, so the pot stays the blinds plus
        // the calls that close each street.
        let mut steps = 0;
        while !state
            .flow
            .as_ref()
            .expect("a flow exists")
            .run
            .is_complete()
        {
            assert!(steps < 40, "the hand completes within forty actions");
            steps += 1;
            let acting_id = hand_view(&state, MemberId(1))
                .acting_member_id
                .expect("a member is to act");
            let acting: u64 = acting_id.parse().expect("a numeric member ID");
            let view = hand_view(&state, MemberId(acting));
            let action = {
                use dekki_proto::v1::legal_action::Action as WireLegalAction;
                if view
                    .legal_actions
                    .iter()
                    .any(|legal| matches!(legal.action, Some(WireLegalAction::Check(_))))
                {
                    TurnAction::Holdem(dekki_game_holdem::Action::Check)
                } else {
                    TurnAction::Holdem(dekki_game_holdem::Action::Call)
                }
            };
            let who = if acting == 1 { &owner } else { &guest };
            let applied = apply(
                &machine,
                &state,
                who,
                &TableCommand::Act {
                    hand_id: "hand-1".to_owned(),
                    action,
                },
            )
            .expect("check-or-call applies");
            state = applied.state;
            assert!(
                state.chips.ledger().is_conserved(),
                "conserved after every action"
            );
        }
        // The hand completed without a fold: a showdown with awards.
        let flow = state.flow.as_ref().expect("a flow exists");
        let awards = flow.run.settlement_awards().expect("a showdown has awards");
        assert!(!awards.is_empty(), "the showdown pays at least one award");
        let module_stacks = flow.run.holdem_stacks().expect("Hold'em stacks");
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader settles the hand");
        // The settlement appended award entries, and the run point went
        // to the showdown winner.
        assert!(
            ended.events.iter().any(|event| matches!(
                event,
                TableEvent::ChipAdjusted { entry }
                    if entry.reason == dekki_ledger::Reason::Award
            )),
            "the settlement appends award entries"
        );
        assert_eq!(
            ended
                .state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .scores()
                .iter()
                .sum::<u32>(),
            1,
            "exactly one run point is credited"
        );
        state = ended.state;
        // The ledger stacks are the module's final stacks, the pot is
        // empty, and the total is conserved.
        for (seat, expected) in module_stacks.iter().enumerate() {
            let member = state
                .flow
                .as_ref()
                .expect("a flow exists")
                .member_at(Seat(u8::try_from(seat + 1).expect("seat fits")))
                .expect("a seat in the hand");
            assert_eq!(
                state.chips.stack(member),
                *expected,
                "seat {} settles to the module's stack",
                seat + 1
            );
        }
        assert_eq!(
            state.chips.stack(MemberId(1)) + state.chips.stack(MemberId(2)),
            200,
            "the pot is paid out in full"
        );
        assert_eq!(
            state.chips.escrow(MemberId(1)) + state.chips.escrow(MemberId(2)),
            0,
            "the pot is empty"
        );
        assert!(state.chips.ledger().is_conserved());
    }

    #[test]
    fn end_hand_aborts_an_unfinished_hand_and_redeals() {
        let (machine, owner, _guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        state = begun.state;
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader ends the unfinished hand");
        assert_eq!(ended.state.lifecycle().phase(), Phase::Idle);
        let flow = ended.state.flow.as_ref().expect("a flow exists");
        assert_eq!(flow.run.phase(), FlowPhase::Lobby);
        assert_eq!(
            flow.run.scores().iter().sum::<u32>(),
            0,
            "no winner is credited"
        );
        assert_eq!(flow.run.hand_no(), 1, "the aborted hand does not count");
        assert_eq!(
            flow.run.dealer(),
            Seat(1),
            "the dealer stays for the redeal"
        );
        let begun = apply(
            &machine,
            &ended.state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-2".to_owned(),
            },
        )
        .expect("the next hand starts");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
        assert_eq!(
            begun
                .state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .dealer(),
            Seat(1)
        );
    }

    #[test]
    fn a_holdem_showdown_commits_the_board_and_the_shown_hands() {
        // #452: check-or-call to a showdown. The flop, turn and river
        // commit as public board events, in deal order, after the chips
        // of the call that closed the street; the showdown commits each
        // shown hand as a reveal naming its member. Nothing else carries
        // a face: hole cards stay private until the showdown.
        let (machine, owner, guest, mut state) = funded_two_member_state();
        for command in [
            TableCommand::SelectGame {
                rules: holdem_rules(),
            },
            TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
            TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        ] {
            state = apply(&machine, &state, &owner, &command)
                .expect("setup applies")
                .state;
        }
        let hole = |state: &SessionState, member: u64| -> Vec<dekki_proto::v1::Card> {
            let mut cards = hand_view(state, MemberId(member)).own_cards;
            cards.sort_by_key(|card| (card.suit, card.rank));
            cards
        };
        let holes = [hole(&state, 1), hole(&state, 2)];
        let mut board_chunks = Vec::new();
        let mut reveals = Vec::new();
        let mut steps = 0;
        while !state
            .flow
            .as_ref()
            .expect("a flow exists")
            .run
            .is_complete()
        {
            assert!(steps < 40, "the hand completes within forty actions");
            steps += 1;
            let acting: u64 = hand_view(&state, MemberId(1))
                .acting_member_id
                .expect("a member is to act")
                .parse()
                .expect("a numeric member ID");
            let check = hand_view(&state, MemberId(acting))
                .legal_actions
                .iter()
                .any(|legal| {
                    matches!(
                        legal.action,
                        Some(dekki_proto::v1::legal_action::Action::Check(_))
                    )
                });
            let action = TurnAction::Holdem(if check {
                dekki_game_holdem::Action::Check
            } else {
                dekki_game_holdem::Action::Call
            });
            let who = if acting == 1 { &owner } else { &guest };
            let applied = apply(
                &machine,
                &state,
                who,
                &TableCommand::Act {
                    hand_id: "hand-1".to_owned(),
                    action,
                },
            )
            .expect("check-or-call applies");
            // Card events follow the step's chip entries.
            let first_card = applied
                .events
                .iter()
                .position(|event| event.public_card_wire().is_some());
            if let Some(first_card) = first_card {
                assert!(
                    applied.events[first_card..]
                        .iter()
                        .all(|event| event.public_card_wire().is_some()),
                    "card events come last: {:?}",
                    applied.events
                );
            }
            for event in &applied.events {
                match event {
                    TableEvent::BoardRevealed { hand_id, cards } => {
                        assert_eq!(hand_id, "hand-1");
                        board_chunks.push(cards.clone());
                    }
                    TableEvent::CardsRevealed {
                        hand_id,
                        member,
                        cards,
                    } => {
                        assert_eq!(hand_id, "hand-1");
                        reveals.push((*member, cards.clone()));
                    }
                    TableEvent::CardsPlayed { .. } => panic!("Hold'em plays no cards"),
                    _ => {}
                }
            }
            state = applied.state;
        }
        // Flop, turn, river: three, one and one card, in the order the
        // board shows them.
        let sizes: Vec<usize> = board_chunks.iter().map(Vec::len).collect();
        assert_eq!(sizes, vec![3, 1, 1]);
        let board: Vec<dekki_proto::v1::Card> = board_chunks
            .concat()
            .into_iter()
            .map(card_to_proto)
            .collect();
        let mut shown_board = hand_view(&state, MemberId(1)).board;
        let mut sorted_board = board.clone();
        shown_board.sort_by_key(|card| (card.suit, card.rank));
        sorted_board.sort_by_key(|card| (card.suit, card.rank));
        assert_eq!(sorted_board, shown_board, "the events carry the board");
        // The showdown shows at least the first hand (a strictly worse
        // hand may be mucked), each with exactly its owner's hole cards.
        assert!(!reveals.is_empty(), "the showdown shows a hand");
        for (member, cards) in &reveals {
            let mut faces: Vec<dekki_proto::v1::Card> =
                cards.iter().copied().map(card_to_proto).collect();
            faces.sort_by_key(|card| (card.suit, card.rank));
            let index = usize::try_from(member.0 - 1).expect("member 1 or 2");
            assert_eq!(
                faces, holes[index],
                "member {member:?} shows their own hand"
            );
        }
        // The wire form names the member and the hand.
        let wire = TableEvent::CardsRevealed {
            hand_id: "hand-1".to_owned(),
            member: reveals[0].0,
            cards: reveals[0].1.clone(),
        };
        let (event, hand_id) = wire.public_card_wire().expect("a card event");
        assert_eq!(hand_id, "hand-1");
        match event {
            event_view::Event::CardsRevealed(revealed) => {
                assert_eq!(revealed.member_id, reveals[0].0.0.to_string());
                assert_eq!(revealed.cards.len(), 2);
            }
            other => panic!("not a reveal: {other:?}"),
        }
    }

    #[test]
    fn end_hand_refunds_an_aborted_holdem_hand() {
        // #288: an aborted hand refunds every escrowed chip — the blinds
        // come back and the stacks are whole again, so the next hand
        // starts from the same stacks.
        let (machine, owner, _guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        state = begun.state;
        assert_eq!(
            state.chips.stack(MemberId(1)) + state.chips.stack(MemberId(2)),
            197,
            "the blinds are committed"
        );
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader ends the unfinished hand");
        state = ended.state;
        assert_eq!(state.chips.stack(MemberId(1)), 100, "the blinds come back");
        assert_eq!(state.chips.stack(MemberId(2)), 100, "the blinds come back");
        assert_eq!(
            state.chips.escrow(MemberId(1)) + state.chips.escrow(MemberId(2)),
            0,
            "the pot is empty"
        );
        assert!(state.chips.ledger().is_conserved());
        assert!(
            ended.events.iter().any(|event| matches!(
                event,
                TableEvent::ChipAdjusted { entry }
                    if matches!(entry.reason, dekki_ledger::Reason::Refund)
            )),
            "the abort appends refund entries"
        );
    }

    #[test]
    fn reset_chips_is_refused_mid_hand() {
        // Counterexample replay for
        // spec/alternatives/SettlementIntegrationMidHandReset.cfg (expects
        // SettledStacksReflectAwards): a reset in the middle of a hand
        // would rewrite the stacks under the hand's pinned starting
        // stacks, so the settled stacks would no longer match the
        // module's awards. The reset is refused mid-hand; it works
        // between hands.
        let (machine, owner, guest, mut state) = funded_two_member_state();
        // No default stack is set yet: a reset is refused.
        let refused = apply(&machine, &state, &owner, &TableCommand::ResetChips)
            .expect_err("a reset needs a default stack");
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
        let set = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetDefaultStack { amount: 500 },
        )
        .expect("the leader sets a default stack");
        state = set.state;
        // A non-leader cannot reset.
        let refused = apply(&machine, &state, &guest, &TableCommand::ResetChips)
            .expect_err("a non-leader cannot reset chips");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        state = begun.state;
        // Mid-hand: the reset is refused, and the blinds stay committed
        // (which seat posts which blind depends on the drawn button, so
        // only the totals are pinned). AdjustStack is refused here too.
        let refused = apply(&machine, &state, &owner, &TableCommand::ResetChips)
            .expect_err("a mid-hand reset is refused");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        assert_eq!(
            state.chips.stack(MemberId(1)) + state.chips.stack(MemberId(2)),
            197,
            "the blinds are committed"
        );
        assert_eq!(
            state.chips.escrow(MemberId(1)) + state.chips.escrow(MemberId(2)),
            3,
            "the blinds are in escrow"
        );
        assert!(state.chips.ledger().is_conserved());
        // After the hand ends (aborted: the blinds are refunded), the
        // reset works and both members restore to the default.
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader ends the hand");
        state = ended.state;
        assert_eq!(state.chips.stack(MemberId(1)), 100);
        assert_eq!(state.chips.stack(MemberId(2)), 100);
        let reset = apply(&machine, &state, &owner, &TableCommand::ResetChips)
            .expect("the leader resets between hands");
        assert_eq!(reset.state.chips.stack(MemberId(1)), 500);
        assert_eq!(reset.state.chips.stack(MemberId(2)), 500);
        assert!(
            reset
                .events
                .iter()
                .any(|event| matches!(event, TableEvent::ChipAdjusted { .. })),
            "the reset appends a ledger entry"
        );
    }

    #[test]
    fn move_deal_moves_the_dealer_and_is_leader_only() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        // With no game selected there is no run to move.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::MoveDeal { seat: Seat(2) },
        )
        .expect_err("no game is selected");
        assert!(matches!(
            refused,
            TableError::Lifecycle(LifecycleError::NoGameSelected)
        ));
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        // A non-leader cannot move the deal.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::MoveDeal { seat: Seat(2) },
        )
        .expect_err("a non-leader cannot move the deal");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::MoveDeal { seat: Seat(2) },
        )
        .expect("the leader moves the deal");
        state = moved.state;
        assert_eq!(
            state.flow.as_ref().expect("a run exists").run.dealer(),
            Seat(2)
        );
        let seated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = seated.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        state = begun.state;
        assert_eq!(
            state.flow.as_ref().expect("a flow exists").run.dealer(),
            Seat(2),
            "the moved seat deals the first hand"
        );
        // A seat outside the hand cannot take the deal.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::MoveDeal { seat: Seat(3) },
        )
        .expect_err("seat 3 is not in this 2-seat hand");
        assert!(matches!(refused, TableError::Flow(_)));
    }

    #[test]
    fn set_euchre_config_flips_stick_and_retargets_the_run() {
        let (machine, owner, guests, mut state) = euchre_four_member_state();
        let guest = &guests[0];
        // A non-leader, non-owner cannot flip the config.
        let refused = apply(
            &machine,
            &state,
            guest,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: false,
                allow_defend_alone: false,
            },
        )
        .expect_err("a non-leader cannot flip the Euchre config");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        // The leader flips to redeal: the selected rules carry the new
        // config and the match target is preserved. No run exists yet
        // (`SelectGame` clears the flow), so there is nothing to retarget;
        // the next `BeginHand` builds the run from the selected rules.
        let flipped = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: false,
                allow_defend_alone: false,
            },
        )
        .expect("the leader flips to redeal");
        assert!(
            flipped
                .events
                .iter()
                .any(|event| matches!(event, TableEvent::SessionChanged)),
            "the flip appends a session-changed event"
        );
        assert!(flipped.state.flow.is_none(), "no run exists yet");
        let rules = flipped
            .state
            .selected_rules
            .as_ref()
            .expect("rules are selected");
        match &rules.settings {
            Some(WireSettings::Euchre(settings)) => {
                assert!(!settings.stick_the_dealer, "the flip sticks");
                assert_eq!(settings.target_score, 10, "the target is kept");
                assert!(!settings.allow_defend_alone);
            }
            other => panic!("expected Euchre settings, got {other:?}"),
        }
        state = flipped.state;
        // The next hand deals under the flipped config.
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with four seated");
        state = begun.state;
        let GameRun::Euchre(flow) = &state.flow.as_ref().expect("a run exists").run else {
            panic!("expected a Euchre run");
        };
        assert!(
            !flow.config().stick_the_dealer,
            "the hand deals under the flipped config"
        );
        assert_eq!(flow.config().target_score, 10);
        // After the hand ends, flipping back retargets the live run.
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader ends the hand");
        state = ended.state;
        let restored = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: true,
                allow_defend_alone: false,
            },
        )
        .expect("the leader flips back to stick-the-dealer");
        let GameRun::Euchre(flow) = &restored.state.flow.as_ref().expect("a run exists").run else {
            panic!("expected a Euchre run");
        };
        assert!(flow.config().stick_the_dealer, "the default is restored");
    }
    #[test]
    fn set_euchre_config_is_refused_with_no_game() {
        let (machine, owner, _guest, state) = funded_two_member_state();
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: false,
                allow_defend_alone: false,
            },
        )
        .expect_err("no game is selected");
        assert!(matches!(
            refused,
            TableError::Lifecycle(LifecycleError::NoGameSelected)
        ));
    }

    #[test]
    fn set_euchre_config_is_refused_mid_hand() {
        let (machine, owner, _guests, mut state) = euchre_four_member_state();
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with four seated");
        state = begun.state;
        // Mid-hand the config is pinned: the hand in progress keeps the
        // config it was dealt under.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: false,
                allow_defend_alone: false,
            },
        )
        .expect_err("a mid-hand flip is refused");
        assert!(matches!(
            refused,
            TableError::Lifecycle(LifecycleError::HandInProgress)
        ));
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        // After the hand ends (aborted), the flip works.
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader ends the hand");
        state = ended.state;
        let flipped = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: false,
                allow_defend_alone: false,
            },
        )
        .expect("the leader flips between hands");
        let GameRun::Euchre(flow) = &flipped.state.flow.as_ref().expect("a run exists").run else {
            panic!("expected a Euchre run");
        };
        assert!(!flow.config().stick_the_dealer);
    }

    #[test]
    fn set_euchre_config_is_refused_when_archived() {
        let (machine, owner, _guests, state) = euchre_four_member_state();
        let archived = apply(&machine, &state, &owner, &TableCommand::Archive)
            .expect("owner archives between hands");
        let refused = apply(
            &machine,
            &archived.state,
            &owner,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: false,
                allow_defend_alone: false,
            },
        )
        .expect_err("an archived table takes no host actions");
        assert!(matches!(
            refused,
            TableError::Lifecycle(LifecycleError::Archived)
        ));
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn set_euchre_config_is_refused_for_non_euchre() {
        let (machine, owner, _guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: false,
                allow_defend_alone: false,
            },
        )
        .expect_err("Hold'em has no Euchre config to flip");
        assert_eq!(refused, TableError::InvalidRules);
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
    }

    #[test]
    fn set_euchre_config_turns_on_defend_alone() {
        let (machine, owner, _guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: euchre_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        // The defend-alone flip is pinned (#42): the owner turns it on
        // between hands, and the selected rules carry it.
        let flipped = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetEuchreConfig {
                stick_the_dealer: true,
                allow_defend_alone: true,
            },
        )
        .expect("defending alone can be turned on");
        let rules = flipped
            .state
            .selected_rules
            .as_ref()
            .expect("rules are selected");
        match &rules.settings {
            Some(WireSettings::Euchre(settings)) => {
                assert!(settings.allow_defend_alone, "the flip sticks");
                assert!(settings.stick_the_dealer);
                assert_eq!(settings.target_score, 10, "the target is kept");
            }
            other => panic!("expected Euchre settings, got {other:?}"),
        }
    }

    #[test]
    fn set_big_two_config_flips_options_and_retargets_the_run() {
        let (machine, owner, guests, mut state) = euchre_four_member_state();
        let guest = &guests[0];
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: big_two_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        // The switch prefills the Big Two seats from the Euchre lineup
        // (#116), so all four members are already seated in order; no
        // manual reseating is needed (or possible) before the hand.
        assert_eq!(
            state.seating.as_ref().expect("seating exists").seats(),
            &[
                Some(MemberId(1)),
                Some(MemberId(2)),
                Some(MemberId(3)),
                Some(MemberId(4)),
            ]
        );

        // A non-owner, non-leader member is refused.
        let denied = apply(
            &machine,
            &state,
            guest,
            &TableCommand::SetBigTwoConfig {
                three_diamonds_every_hand: true,
                stop_on_first_out: true,
            },
        )
        .expect_err("non-leader guest cannot flip Big Two config");
        assert!(matches!(
            denied,
            TableError::Lifecycle(LifecycleError::PermissionDenied)
        ));

        // The owner flips both options before any hand has started.
        let flipped = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetBigTwoConfig {
                three_diamonds_every_hand: true,
                stop_on_first_out: true,
            },
        )
        .expect("owner flips Big Two config");
        assert_eq!(flipped.events, vec![TableEvent::SessionChanged]);
        state = flipped.state;
        assert_eq!(
            state
                .selected_rules
                .as_ref()
                .and_then(|r| r.settings.as_ref()),
            Some(&WireSettings::BigTwo(BigTwoRules {
                three_diamonds_every_hand: true,
                stop_on_first_out: true,
            }))
        );

        // Start hand 1 and verify the live run carries both flipped options.
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand 1 begins")
        .state;
        let GameRun::BigTwo(flow) = &state.flow.as_ref().expect("a run exists").run else {
            panic!("expected Big Two run");
        };
        assert!(flow.config().three_diamonds_every_hand);
        assert!(flow.config().stop_on_first_out);

        // Mid-hand flip is refused.
        let mid_hand = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetBigTwoConfig {
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
            },
        )
        .expect_err("mid-hand flip must be refused");
        assert!(matches!(
            mid_hand,
            TableError::Lifecycle(LifecycleError::HandInProgress)
        ));

        // End hand, then flip back to official defaults and verify the live run
        // updates without needing a fresh SelectGame.
        state = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("end hand")
            .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetBigTwoConfig {
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
            },
        )
        .expect("between-hands flip succeeds")
        .state;
        let GameRun::BigTwo(flow) = &state.flow.as_ref().expect("a run exists").run else {
            panic!("expected Big Two run");
        };
        assert!(!flow.config().three_diamonds_every_hand);
        assert!(!flow.config().stop_on_first_out);
        assert_eq!(
            state
                .selected_rules
                .as_ref()
                .and_then(|r| r.settings.as_ref()),
            Some(&WireSettings::BigTwo(BigTwoRules {
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
            }))
        );
    }

    #[test]
    fn set_big_two_config_is_refused_with_no_game_when_archived_and_for_non_big_two() {
        let (machine, owner, _guest, state) = funded_two_member_state();
        let no_game = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetBigTwoConfig {
                three_diamonds_every_hand: true,
                stop_on_first_out: false,
            },
        )
        .expect_err("no game selected");
        assert!(matches!(
            no_game,
            TableError::Lifecycle(LifecycleError::NoGameSelected)
        ));

        let holdem_state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select holdem")
        .state;
        let wrong_game = apply(
            &machine,
            &holdem_state,
            &owner,
            &TableCommand::SetBigTwoConfig {
                three_diamonds_every_hand: true,
                stop_on_first_out: false,
            },
        )
        .expect_err("Hold'em has no Big Two config");
        assert_eq!(wrong_game, TableError::InvalidRules);

        let archived = apply(&machine, &state, &owner, &TableCommand::Archive)
            .expect("archive")
            .state;
        let on_archived = apply(
            &machine,
            &archived,
            &owner,
            &TableCommand::SetBigTwoConfig {
                three_diamonds_every_hand: true,
                stop_on_first_out: false,
            },
        )
        .expect_err("archived table refuses config flip");
        assert!(matches!(
            on_archived,
            TableError::Lifecycle(LifecycleError::Archived)
        ));
    }

    #[test]
    fn set_turn_timer_is_off_by_default_and_stores_fixed_durations() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        // Off by default (#581): a fresh table has no turn timer.
        assert_eq!(state.turn_timer_seconds, None);
        // A non-owner, non-leader member cannot set it, the same
        // refusal as `SetEuchreConfig`.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetTurnTimer { seconds: Some(30) },
        )
        .expect_err("a non-leader cannot set the turn timer");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        // The owner sets it before any game is selected: it is a table
        // setting, not a game setting.
        let set = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetTurnTimer { seconds: Some(30) },
        )
        .expect("the owner sets the turn timer");
        assert_eq!(set.events, vec![TableEvent::SessionChanged]);
        assert_eq!(set.state.turn_timer_seconds, Some(30));
        state = set.state;
        // Every fixed duration is accepted.
        for seconds in TURN_TIMER_SECONDS {
            let set = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::SetTurnTimer {
                    seconds: Some(seconds),
                },
            )
            .expect("a fixed duration is accepted");
            assert_eq!(set.state.turn_timer_seconds, Some(seconds));
            state = set.state;
        }
        // Anything else is refused and changes nothing.
        for seconds in [0, 1, 45, 3_600] {
            let refused = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::SetTurnTimer {
                    seconds: Some(seconds),
                },
            )
            .expect_err("a non-fixed duration is refused");
            assert_eq!(refused, TableError::InvalidTurnTimer);
            assert_eq!(refused.status(), StatusClass::InvalidArgument);
        }
        assert_eq!(
            state.turn_timer_seconds,
            Some(120),
            "a refused duration leaves the setting unchanged"
        );
        // It survives game selection, and off is always valid.
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        assert_eq!(selected.state.turn_timer_seconds, Some(120));
        let off = apply(
            &machine,
            &selected.state,
            &owner,
            &TableCommand::SetTurnTimer { seconds: None },
        )
        .expect("the owner turns the timer off");
        assert_eq!(off.state.turn_timer_seconds, None);
    }

    #[test]
    fn set_turn_timer_is_refused_mid_hand_and_when_archived() {
        // The `GameFlowTimerMidHand` counterexample, replayed: a change
        // drafted between hands must not land mid-hand, or the hand in
        // progress would lose the timer it was dealt under
        // (`TimerPinned` in `spec/GameFlow.tla`).
        let (machine, owner, _guests, mut state) = euchre_four_member_state();
        let set = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetTurnTimer { seconds: Some(60) },
        )
        .expect("the owner sets the turn timer between hands");
        state = set.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with four seated");
        state = begun.state;
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetTurnTimer { seconds: None },
        )
        .expect_err("a mid-hand change is refused");
        assert!(matches!(
            refused,
            TableError::Lifecycle(LifecycleError::HandInProgress)
        ));
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        assert_eq!(
            state.turn_timer_seconds,
            Some(60),
            "the hand keeps the timer it was dealt under"
        );
        // After the hand ends, the change works and takes effect at
        // the next deal.
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader ends the hand");
        let changed = apply(
            &machine,
            &ended.state,
            &owner,
            &TableCommand::SetTurnTimer { seconds: Some(15) },
        )
        .expect("the owner changes the timer between hands");
        assert_eq!(changed.state.turn_timer_seconds, Some(15));
        // An archived table takes no host actions.
        let archived = apply(&machine, &changed.state, &owner, &TableCommand::Archive)
            .expect("owner archives between hands");
        let refused = apply(
            &machine,
            &archived.state,
            &owner,
            &TableCommand::SetTurnTimer { seconds: None },
        )
        .expect_err("an archived table takes no host actions");
        assert!(matches!(
            refused,
            TableError::Lifecycle(LifecycleError::Archived)
        ));
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn a_head_stored_before_the_turn_timer_loads_with_it_off() {
        let (_machine, _owner, _guest, state) = funded_two_member_state();
        // A head stored before #581 has no `turn_timer_seconds` field;
        // it loads with the timer off, the default.
        let mut json = serde_json::to_value(&state).expect("encodes");
        json.as_object_mut()
            .expect("a session object")
            .remove("turn_timer_seconds");
        let loaded: SessionState = serde_json::from_value(json).expect("an old head loads");
        assert_eq!(loaded.turn_timer_seconds, None);
    }

    #[test]
    fn leave_mid_hand_keeps_the_seat_pinned() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        state = joined.state;
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        // Fund both members (#288): the hand deals the ledger's stacks.
        state = fund_both(&machine, &state, &owner);
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
        state = begun.state;
        let ready = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetReady { ready: true },
        )
        .expect("guest marks ready");
        state = ready.state;
        let left = apply(&machine, &state, &guest, &TableCommand::Leave).expect("leave succeeds");
        let seating = left.state.seating.as_ref().expect("seating exists");
        assert!(
            seating.seats().contains(&Some(MemberId(2))),
            "the leaver's seat stays pinned mid-hand"
        );
        assert!(!left.state.ready.contains_key(&MemberId(2)));
        assert_eq!(
            left.state.display_names.get(&MemberId(2)),
            Some(&"Guest".to_owned()),
            "a mid-hand leave keeps the name until settlement, matching RequestDelete"
        );
        // Settlement retires the leaver and drops the name with them —
        // a plain leaver is not tombstoned, only a deleting member is.
        let ended = apply(&machine, &left.state, &owner, &TableCommand::EndHand)
            .expect("the leader settles the hand");
        assert_eq!(
            ended.state.membership.state(MemberId(2)),
            Some(MemberState::Retired),
            "settlement retires the Away leaver"
        );
        assert!(
            !ended.state.display_names.contains_key(&MemberId(2)),
            "the retired leaver's name drops at settlement"
        );
        assert!(
            ended
                .state
                .seating
                .as_ref()
                .unwrap()
                .seats()
                .iter()
                .all(|seat| *seat != Some(MemberId(2))),
            "the retired leaver's seat is free"
        );
    }

    #[test]
    fn non_member_cannot_act() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let state = SessionState::create(
            "Table".to_owned(),
            owner,
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let refused = apply(
            &machine,
            &state,
            &principal("stranger"),
            &TableCommand::RotateInvite {
                invite: minted_invite(),
            },
        )
        .expect_err("a stranger cannot rotate the invite");
        assert_eq!(refused, TableError::NotMember);
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn select_game_rejects_unknown_rules() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let bad = GameRules {
            game: ProtoGame::Unspecified as i32,
            rules_version: "1".to_owned(),
            settings: None,
        };
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame { rules: bad },
        )
        .expect_err("unspecified game is refused");
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
        let unversioned = GameRules {
            game: ProtoGame::Hearts as i32,
            rules_version: String::new(),
            settings: None,
        };
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame { rules: unversioned },
        )
        .expect_err("versionless rules are refused");
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
    }

    #[test]
    fn archive_restore_rotate() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let rotated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RotateInvite {
                invite: minted_invite(),
            },
        )
        .expect("owner rotates");
        state = rotated.state;
        assert_eq!(state.lifecycle().invite_epoch(), 2);
        let archived =
            apply(&machine, &state, &owner, &TableCommand::Archive).expect("owner archives");
        state = archived.state;
        assert_eq!(state.lifecycle().phase(), Phase::Archived);
        let restored = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::Restore {
                invite: minted_invite(),
            },
        )
        .expect("owner restores");
        state = restored.state;
        assert_eq!(state.lifecycle().phase(), Phase::Idle);
        assert_eq!(state.lifecycle().invite_epoch(), 3);
    }

    #[test]
    fn leave_removes_member() {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        state = joined.state;
        let left = apply(&machine, &state, &guest, &TableCommand::Leave).expect("leave succeeds");
        state = left.state;
        assert_eq!(state.lifecycle().members().len(), 1);
        assert!(!state.display_names.contains_key(&MemberId(2)));
    }
    fn two_member_state() -> (TableMachine, Principal, Principal, SessionState) {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let joined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds");
        (machine, owner, guest, joined.state)
    }

    /// Grant both members the default 100-chip stack each (#288): a
    /// Hold'em hand deals the ledger's stacks, so the members need chips
    /// before `BeginHand`. The grant is the host funding the test table.
    fn fund_both(machine: &TableMachine, state: &SessionState, owner: &Principal) -> SessionState {
        let mut state = state.clone();
        for member in [MemberId(1), MemberId(2)] {
            let granted = apply(
                machine,
                &state,
                owner,
                &TableCommand::AdjustStack {
                    member,
                    kind: AdjustKind::Grant,
                    amount: 100,
                    note: "test funding".to_owned(),
                },
            )
            .expect("host grants the test stack");
            state = granted.state;
        }
        state
    }

    /// Two members with the default 100-chip stack each (#288): a
    /// Hold'em hand deals the ledger's stacks, so the members need chips
    /// before `BeginHand`. The stacks persist across the test's hands.
    fn funded_two_member_state() -> (TableMachine, Principal, Principal, SessionState) {
        let (machine, owner, guest, state) = two_member_state();
        let state = fund_both(&machine, &state, &owner);
        (machine, owner, guest, state)
    }

    /// Four members, funded and seated, with Euchre selected (#42): a
    /// Euchre hand needs four seated. Returns the machine, the owner
    /// (leader, seat 1), and the three guests (seats 2–4).
    fn euchre_four_member_state() -> (TableMachine, Principal, Vec<Principal>, SessionState) {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut guests = Vec::new();
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        for name in ["guest", "guest2", "guest3"] {
            let guest = principal(name);
            let joined = apply(
                &machine,
                &state,
                &guest,
                &TableCommand::Join {
                    invite_epoch: 1,
                    display_name: format!("Guest {}", guests.len() + 2),
                },
            )
            .expect("join succeeds");
            state = joined.state;
            guests.push(guest);
        }
        for member in [MemberId(1), MemberId(2), MemberId(3), MemberId(4)] {
            let granted = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::AdjustStack {
                    member,
                    kind: AdjustKind::Grant,
                    amount: 100,
                    note: "test funding".to_owned(),
                },
            )
            .expect("host grants the test stack");
            state = granted.state;
        }
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: euchre_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        for (seat, member) in [(2, MemberId(2)), (3, MemberId(3)), (4, MemberId(4))] {
            let seated = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::SetSeat {
                    member,
                    seat: Some(seat),
                },
            )
            .expect("leader seats a guest");
            state = seated.state;
        }
        (machine, owner, guests, state)
    }

    #[test]
    fn owner_removes_member_between_hands() {
        let (machine, owner, guest, mut state) = two_member_state();
        let removed = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RemoveMember {
                member: MemberId(2),
            },
        )
        .expect("owner removes between hands");
        state = removed.state;
        assert_eq!(state.lifecycle().members().len(), 1);
        assert!(!state.display_names.contains_key(&MemberId(2)));
        // The retired member can no longer act or read the table.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::RotateInvite {
                invite: minted_invite(),
            },
        )
        .expect_err("a retired member cannot act");
        assert_eq!(refused, TableError::NotMember);
        // Rejoining needs a fresh invite and takes a new member ID.
        let stale = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect_err("the pre-retirement invite is stale");
        assert_eq!(stale.status(), StatusClass::FailedPrecondition);
        let rotated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RotateInvite {
                invite: minted_invite(),
            },
        )
        .expect("owner rotates");
        state = rotated.state;
        let rejoined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 2,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("a fresh invite admits a new membership");
        assert_eq!(rejoined.state.lifecycle().members().len(), 2);
        assert_eq!(rejoined.state.next_member_id, 4);
    }

    #[test]
    fn request_delete_retires_and_tombstones_between_hands() {
        let (machine, owner, guest, mut state) = two_member_state();
        let granted = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AdjustStack {
                member: MemberId(2),
                kind: AdjustKind::Grant,
                amount: 500,
                note: "starting stack".to_owned(),
            },
        )
        .expect("leader grants chips");
        state = granted.state;
        let deleted = apply(&machine, &state, &guest, &TableCommand::RequestDelete)
            .expect("deletion completes between hands");
        state = deleted.state;
        assert_eq!(state.lifecycle().members().len(), 1);
        assert_eq!(
            state.display_names.get(&MemberId(2)),
            Some(&TOMBSTONE_NAME.to_owned()),
            "the name becomes the tombstone, not a blank"
        );
        assert!(
            state.pending_deletion.is_empty(),
            "nothing pends when the table is idle"
        );
        assert_eq!(
            state.chips.stack(MemberId(2)),
            500,
            "retirement freezes the stack; it is not deleted"
        );
        // The deleted member can no longer act, and rejoining needs a
        // fresh invite and a new member ID.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::RotateInvite {
                invite: minted_invite(),
            },
        )
        .expect_err("a deleted member cannot act");
        assert_eq!(refused, TableError::NotMember);
        let stale = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect_err("the pre-retirement invite is stale");
        assert_eq!(stale.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn request_delete_waits_for_settlement_mid_hand() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with two seated");
        state = begun.state;
        let deleted = apply(&machine, &state, &guest, &TableCommand::RequestDelete)
            .expect("deletion is recorded mid-hand");
        state = deleted.state;
        assert!(
            state.lifecycle().members().contains(&MemberId(2)),
            "the membership stays until the hand settles"
        );
        assert_eq!(
            state.membership.state(MemberId(2)),
            Some(MemberState::Leaving),
            "the member goes Away and cannot act"
        );
        assert_eq!(
            state.display_names.get(&MemberId(2)),
            Some(&"Guest".to_owned()),
            "the in-progress hand still names its participants"
        );
        assert!(
            state.pending_deletion.contains(&MemberId(2)),
            "settlement completes the deletion"
        );
        assert!(
            state
                .seating
                .as_ref()
                .unwrap()
                .seats()
                .contains(&Some(MemberId(2))),
            "the seat stays pinned until settlement"
        );
        // The member cannot act while Away.
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetReady { ready: true },
        )
        .expect_err("an Away member cannot act");
        assert_eq!(refused, TableError::NotMember);
        // Settlement completes the deletion in the same commit: the
        // name becomes the tombstone, the member retires, the seat
        // frees, and nothing pends any more (#293).
        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the leader settles the hand");
        state = ended.state;
        assert_eq!(
            state.display_names.get(&MemberId(2)),
            Some(&TOMBSTONE_NAME.to_owned()),
            "settlement tombstones the pending deletion"
        );
        assert_eq!(
            state.membership.state(MemberId(2)),
            Some(MemberState::Retired),
            "settlement retires the deleting member"
        );
        assert!(
            state.pending_deletion.is_empty(),
            "the pending deletion drains at settlement"
        );
        assert!(
            state
                .seating
                .as_ref()
                .unwrap()
                .seats()
                .iter()
                .all(|seat| *seat != Some(MemberId(2))),
            "the retired member's seat is free"
        );
    }

    #[test]
    fn request_delete_refuses_the_owner() {
        let (machine, owner, _guest, state) = two_member_state();
        let refused = apply(&machine, &state, &owner, &TableCommand::RequestDelete)
            .expect_err("the owner keeps the table until it is archived");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn host_adjust_grants_chips_and_emits_entry() {
        let (machine, owner, _guest, state) = two_member_state();
        let granted = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AdjustStack {
                member: MemberId(2),
                kind: AdjustKind::Grant,
                amount: 500,
                note: "starting stack".to_owned(),
            },
        )
        .expect("leader grants chips");
        assert_eq!(granted.state.chips.stack(MemberId(2)), 500);
        assert_eq!(granted.state.chips.stack(MemberId(1)), 0);
        assert_eq!(granted.events.len(), 1);
        match &granted.events[0] {
            TableEvent::ChipAdjusted { entry } => {
                assert_eq!(entry.session, "table-1");
                assert_eq!(entry.member, MemberId(2));
                assert_eq!(entry.actor, Some(MemberId(1)));
                assert_eq!(entry.amount, 500);
                assert_eq!(entry.balance, 500);
            }
            other => panic!("expected a chip entry, got {other:?}"),
        }
    }

    #[test]
    fn remove_member_frees_the_seat_between_hands() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = moved.state;
        let ready = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::SetReady { ready: true },
        )
        .expect("guest marks ready");
        state = ready.state;
        let removed = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RemoveMember {
                member: MemberId(2),
            },
        )
        .expect("owner removes between hands");
        let seating = removed.state.seating.as_ref().expect("seating exists");
        assert!(
            seating
                .seats()
                .iter()
                .all(|seat| *seat != Some(MemberId(2))),
            "the removed member's seat is free"
        );
        assert!(!removed.state.ready.contains_key(&MemberId(2)));
        // The freed seat can be retaken: the guest rejoins under a fresh
        // invite, takes seat 2 again, and the hand starts.
        state = removed.state;
        let rotated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RotateInvite {
                invite: minted_invite(),
            },
        )
        .expect("owner rotates");
        state = rotated.state;
        let rejoined = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 2,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("a fresh invite admits a new membership");
        state = rejoined.state;
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(3),
                seat: Some(2),
            },
        )
        .expect("leader seats the rejoined guest");
        state = moved.state;
        // The rejoined member is a new membership with no chips (#288):
        // fund them before the hand.
        let granted = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AdjustStack {
                member: MemberId(3),
                kind: AdjustKind::Grant,
                amount: 100,
                note: "test funding".to_owned(),
            },
        )
        .expect("host grants the rejoined guest");
        state = granted.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand starts with the retaken seat");
        state = begun.state;
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RemoveMember {
                member: MemberId(3),
            },
        )
        .expect_err("removal is refused during a hand");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        // Removal never drops a name mid-hand: the command is refused,
        // so the in-progress hand still names its participants.
        assert_eq!(
            state.display_names.get(&MemberId(3)),
            Some(&"Guest".to_owned()),
            "a refused mid-hand removal keeps the name"
        );
    }

    #[test]
    fn non_leader_cannot_adjust_chips() {
        let (machine, _owner, guest, state) = two_member_state();
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::AdjustStack {
                member: MemberId(2),
                kind: AdjustKind::Grant,
                amount: 500,
                note: "starting stack".to_owned(),
            },
        )
        .expect_err("a non-leader cannot grant chips");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn adjust_refuses_bad_sign_and_missing_reason() {
        let (machine, owner, _guest, state) = two_member_state();
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AdjustStack {
                member: MemberId(2),
                kind: AdjustKind::Grant,
                amount: -100,
                note: "starting stack".to_owned(),
            },
        )
        .expect_err("a grant with a negative amount is refused");
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AdjustStack {
                member: MemberId(2),
                kind: AdjustKind::Grant,
                amount: 100,
                note: "   ".to_owned(),
            },
        )
        .expect_err("an adjustment without a reason is refused");
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
        // Nothing was applied.
        assert_eq!(state.chips.stack(MemberId(2)), 0);
    }

    #[test]
    fn set_default_stack_moves_no_chips() {
        let (machine, owner, _guest, state) = two_member_state();
        let set = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetDefaultStack { amount: 1_000 },
        )
        .expect("leader sets the default stack");
        assert_eq!(set.state.chips.default_stack(), 1_000);
        assert_eq!(set.state.chips.stack(MemberId(1)), 0);
        assert_eq!(set.state.chips.stack(MemberId(2)), 0);
        assert_eq!(
            set.events,
            vec![TableEvent::DefaultStackSet {
                previous: 0,
                amount: 1_000,
            }]
        );
        let refused = apply(
            &machine,
            &set.state,
            &owner,
            &TableCommand::SetDefaultStack { amount: 0 },
        )
        .expect_err("a zero default stack is refused");
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
    }

    #[test]
    fn bulk_adjust_applies_atomically() {
        let (machine, owner, _guest, state) = two_member_state();
        let bulk = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BulkAdjustStack {
                adjustments: vec![
                    Adjustment {
                        member: MemberId(1),
                        kind: AdjustKind::Grant,
                        amount: 1_000,
                        note: "owner stack".to_owned(),
                    },
                    Adjustment {
                        member: MemberId(2),
                        kind: AdjustKind::Grant,
                        amount: 500,
                        note: "guest stack".to_owned(),
                    },
                ],
            },
        )
        .expect("leader bulk-grants chips");
        assert_eq!(bulk.state.chips.stack(MemberId(1)), 1_000);
        assert_eq!(bulk.state.chips.stack(MemberId(2)), 500);
        assert_eq!(bulk.events.len(), 2);
        assert!(
            bulk.events
                .iter()
                .all(|event| matches!(event, TableEvent::ChipAdjusted { .. }))
        );
        // One bad adjustment refuses the whole batch, with nothing applied.
        let refused = apply(
            &machine,
            &bulk.state,
            &owner,
            &TableCommand::BulkAdjustStack {
                adjustments: vec![
                    Adjustment {
                        member: MemberId(1),
                        kind: AdjustKind::Grant,
                        amount: 100,
                        note: "top up".to_owned(),
                    },
                    Adjustment {
                        member: MemberId(99),
                        kind: AdjustKind::Grant,
                        amount: 100,
                        note: "not a member".to_owned(),
                    },
                ],
            },
        )
        .expect_err("a batch naming a non-member is refused");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        assert_eq!(bulk.state.chips.stack(MemberId(1)), 1_000);
    }

    #[test]
    fn only_owner_can_remove_and_not_during_a_hand() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        let refused = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::RemoveMember { member: OWNER_ID },
        )
        .expect_err("a non-owner cannot remove");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RemoveMember { member: OWNER_ID },
        )
        .expect_err("the owner cannot remove themself");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let seated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = seated.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("leader begins the hand");
        state = begun.state;
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RemoveMember {
                member: MemberId(2),
            },
        )
        .expect_err("removal is refused during a hand");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn adjust_refused_during_hand() {
        let (machine, owner, _guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let seated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = seated.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("leader begins the hand");
        state = begun.state;
        assert_eq!(state.lifecycle().phase(), Phase::Playing);
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AdjustStack {
                member: MemberId(2),
                kind: AdjustKind::Grant,
                amount: 500,
                note: "too late".to_owned(),
            },
        )
        .expect_err("grants are refused during a hand");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    }

    fn hearts_rules() -> GameRules {
        GameRules {
            game: ProtoGame::Hearts as i32,
            rules_version: "1".to_owned(),
            settings: None,
        }
    }

    /// Owner + three guests, Hearts selected, all four seated, hand
    /// begun. Returns the machine, the four principals in seat order,
    /// and the state.
    fn begun_hearts_hand() -> (TableMachine, Vec<Principal>, SessionState) {
        let machine = TableMachine::default();
        let principals = ["owner", "guest", "third", "fourth"]
            .iter()
            .map(|subject| principal(subject))
            .collect::<Vec<_>>();
        let mut state = SessionState::create(
            "Friday game".to_owned(),
            principals[0].clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        for (index, who) in principals.iter().enumerate().skip(1) {
            let joined = apply(
                &machine,
                &state,
                who,
                &TableCommand::Join {
                    invite_epoch: 1,
                    display_name: format!("Member {}", index + 1),
                },
            )
            .expect("join succeeds");
            state = joined.state;
        }
        let selected = apply(
            &machine,
            &state,
            &principals[0],
            &TableCommand::SelectGame {
                rules: hearts_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        for member in [MemberId(2), MemberId(3), MemberId(4)] {
            let seated = apply(
                &machine,
                &state,
                &principals[0],
                &TableCommand::SetSeat {
                    member,
                    seat: Some(u8::try_from(member.0).expect("member IDs fit in a seat")),
                },
            )
            .expect("leader seats the member");
            state = seated.state;
        }
        let begun = apply(
            &machine,
            &state,
            &principals[0],
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("hand begins with four seated");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
        (machine, principals, begun.state)
    }

    /// The hand view for `viewer`, as a client would read it.
    fn hand_view(state: &SessionState, viewer: MemberId) -> dekki_proto::v1::HandView {
        let flow = state.flow.as_ref().expect("a flow exists");
        flow.hand_view(
            viewer,
            state.selected_rules.as_ref().expect("rules selected"),
            state.game_run_id.as_ref().expect("run exists"),
        )
        .expect("a hand is dealt")
    }

    /// A pass of the first three cards the view offers the viewer.
    fn pass_from(view: &dekki_proto::v1::HandView) -> TurnAction {
        use dekki_proto::v1::legal_action::Action as WireLegalAction;
        let pass = view
            .legal_actions
            .iter()
            .find_map(|legal| match &legal.action {
                Some(WireLegalAction::PassCards(selection)) => Some(selection),
                _ => None,
            })
            .expect("a pass is offered");
        let picks: [Card; 3] = pass
            .eligible_cards
            .iter()
            .take(3)
            .map(|wire| crate::flow::card_from_proto(wire).expect("the view carries real cards"))
            .collect::<Vec<_>>()
            .try_into()
            .expect("three cards");
        TurnAction::Hearts(dekki_game_hearts::Action::Pass(picks))
    }

    #[test]
    fn one_member_and_three_computer_seats_start_a_big_two_hand() {
        // #1582, spec/TableLifecycle.tla `begin`: computer seats count
        // as occupants, so the owner alone with three computers plays.
        use dekki_table::seating::computer_member;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut state = SessionState::create(
            "Solo game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: big_two_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        // Alone with no computer seats, the hand is refused.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect_err("one occupant cannot start a hand");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        let lifecycle = state.lifecycle().clone();
        let seating = state
            .seating
            .as_mut()
            .expect("selecting a game seats the owner");
        for seat in 2..=4 {
            seating
                .add_computer(&lifecycle, OWNER_ID, seat)
                .expect("the host adds a computer");
        }
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("the owner and three computers start a hand");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
        let flow = begun.state.flow.as_ref().expect("a flow exists");
        assert_eq!(
            flow.hand_members,
            [
                OWNER_ID,
                computer_member(2),
                computer_member(3),
                computer_member(4)
            ]
        );
        assert_eq!(hand_view(&begun.state, OWNER_ID).own_cards.len(), 13);
    }

    #[test]
    fn add_and_remove_computer_seat_commands_fill_and_empty_a_seat() {
        // #1563: the host fills and empties computer seats through
        // table commands (spec/ComputerSeats.tla AddComputer /
        // RemoveComputer); an occupied seat and an empty removal
        // are refused and change nothing.
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut state = SessionState::create(
            "Solo game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: hearts_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        assert!(
            apply(
                &machine,
                &state,
                &owner,
                &TableCommand::AddComputerSeat { seat: 1 },
            )
            .is_err()
        );
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AddComputerSeat { seat: 2 },
        )
        .expect("the host adds a computer")
        .state;
        assert_eq!(
            state
                .seating
                .as_ref()
                .expect("seating")
                .computer_seats()
                .collect::<Vec<_>>(),
            [2]
        );
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::RemoveComputerSeat { seat: 2 },
        )
        .expect("the host removes the computer")
        .state;
        assert!(
            state
                .seating
                .as_ref()
                .expect("seating")
                .computer_seats()
                .next()
                .is_none()
        );
        assert!(
            apply(
                &machine,
                &state,
                &owner,
                &TableCommand::RemoveComputerSeat { seat: 2 },
            )
            .is_err()
        );
    }

    /// A begun solo Big Two hand: the owner in seat 1, computers in
    /// seats 2-4 (#1564).
    fn solo_big_two_hand() -> (TableMachine, Principal, SessionState) {
        let machine = TableMachine::default();
        let owner = principal("owner");
        let mut state = SessionState::create(
            "Solo game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: big_two_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        let lifecycle = state.lifecycle().clone();
        let seating = state
            .seating
            .as_mut()
            .expect("selecting a game seats the owner");
        for seat in 2..=4 {
            seating
                .add_computer(&lifecycle, OWNER_ID, seat)
                .expect("the host adds a computer");
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("the owner and three computers start a hand")
        .state;
        (machine, owner, state)
    }

    #[test]
    fn computer_act_drives_a_solo_hand_to_completion() {
        // spec/ComputerSeats.tla ComputerMove (#1564): the service
        // applies each computer seat's move through ComputerAct, one
        // turn token per move, and the human moves through Act. The
        // whole hand completes that way, and every public play by a
        // computer seat is recorded under its reserved member id.
        use dekki_table::seating::computer_seat;
        let (machine, owner, mut state) = solo_big_two_hand();
        let system = system_principal();
        let mut computer_plays = 0;
        for _ in 0..500 {
            if state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete()
            {
                break;
            }
            if let Some(turn) = machine.computer_turn(&state) {
                assert_eq!(turn.hand_id, "hand-1");
                assert!((2..=4).contains(&turn.seat.0), "a computer seat moves");
                assert_eq!(machine.turn_token(&state), Some(turn.token));
                let applied = apply(
                    &machine,
                    &state,
                    &system,
                    &TableCommand::ComputerAct {
                        hand_id: turn.hand_id.clone(),
                    },
                )
                .expect("the service moves for the computer seat");
                for event in &applied.events {
                    if let TableEvent::CardsPlayed { member, .. } = event {
                        assert!(
                            computer_seat(*member).is_some(),
                            "computer plays record the reserved id"
                        );
                        computer_plays += 1;
                    }
                }
                state = applied.state;
                assert_eq!(
                    machine.turn_token(&state),
                    Some(turn.token + 1),
                    "one move per turn token"
                );
            } else {
                // The human's turn: no computer turn is offered, and
                // the owner moves through Act. The strategy entry
                // point restricted to seat 1 picks a legal move.
                let (_seat, action) = state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .computer_action(&[Seat(1)])
                    .expect("the human has a move");
                state = apply(
                    &machine,
                    &state,
                    &owner,
                    &TableCommand::Act {
                        hand_id: "hand-1".to_owned(),
                        action,
                    },
                )
                .expect("the owner moves")
                .state;
            }
        }
        assert!(
            state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete(),
            "the solo hand completes"
        );
        assert!(computer_plays > 0, "computers played cards");
        assert_eq!(machine.computer_turn(&state), None, "complete hand");
    }

    #[test]
    fn computer_act_drives_a_solo_hearts_hand_to_completion() {
        // #1563 acceptance at the table-command level: a lone host
        // fills the other three seats with computers through
        // AddComputerSeat, begins a Hearts hand, and the hand runs to
        // completion with the human moving through Act and the
        // service moving each computer seat through ComputerAct —
        // the pass and all thirteen tricks (spec/ComputerSeats.tla
        // AddComputer / Start / ComputerMove). The solo-completion
        // test above covers Big Two only.
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let system = system_principal();
        let mut state = SessionState::create(
            "Solo game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: hearts_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        for seat in 2..=4 {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::AddComputerSeat { seat },
            )
            .expect("the host fills a seat with a computer")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("the owner and three computers start a hand")
        .state;
        assert_eq!(state.lifecycle().phase(), Phase::Playing);
        let flow = state.flow.as_ref().expect("a flow exists");
        assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
        assert_eq!(
            flow.hand_members
                .iter()
                .filter(|member| computer_seat(**member).is_some())
                .count(),
            3,
            "three of the dealt seats are computers"
        );
        assert_eq!(hand_view(&state, OWNER_ID).own_cards.len(), 13);

        let mut computer_moves = 0;
        let mut computer_plays = 0;
        let mut human_moves = 0;
        for _ in 0..500 {
            if state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete()
            {
                break;
            }
            if let Some(turn) = machine.computer_turn(&state) {
                assert_eq!(turn.hand_id, "hand-1");
                assert!((2..=4).contains(&turn.seat.0), "a computer seat moves");
                assert_eq!(machine.turn_token(&state), Some(turn.token));
                let applied = apply(
                    &machine,
                    &state,
                    &system,
                    &TableCommand::ComputerAct {
                        hand_id: turn.hand_id.clone(),
                    },
                )
                .expect("the service moves for the computer seat");
                for event in &applied.events {
                    if let TableEvent::CardsPlayed { member, .. } = event {
                        assert!(
                            computer_seat(*member).is_some(),
                            "computer plays record the reserved id"
                        );
                        computer_plays += 1;
                    }
                }
                state = applied.state;
                computer_moves += 1;
                assert_eq!(
                    machine.turn_token(&state),
                    Some(turn.token + 1),
                    "one move per turn token"
                );
            } else {
                // The human's turn: no computer turn is offered, and
                // the owner moves through Act. The strategy entry
                // point restricted to seat 1 picks a legal move
                // (the pass first, then each trick play).
                let (_seat, action) = state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .computer_action(&[Seat(1)])
                    .expect("the human has a move");
                state = apply(
                    &machine,
                    &state,
                    &owner,
                    &TableCommand::Act {
                        hand_id: "hand-1".to_owned(),
                        action,
                    },
                )
                .expect("the owner moves")
                .state;
                human_moves += 1;
            }
        }
        assert!(
            state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete(),
            "the solo Hearts hand completes"
        );
        // Each seat passes once and plays thirteen cards; only the
        // plays are public CardsPlayed events.
        assert_eq!(computer_moves, 42, "three passes and 39 plays");
        assert_eq!(computer_plays, 39, "computers played every trick");
        assert_eq!(human_moves, 14, "the human passed and played too");
        assert_eq!(machine.computer_turn(&state), None, "complete hand");

        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the host ends the hand");
        assert!(
            ended.events.iter().any(|event| matches!(
                event,
                TableEvent::HandEnded {
                    hand_id,
                    played: true,
                    scores,
                    ..
                } if hand_id == "hand-1" && scores.len() == 4
            )),
            "the solo Hearts hand records a played result with four scores"
        );
        assert_eq!(
            ended
                .state
                .seating
                .as_ref()
                .expect("seating")
                .computer_seats()
                .collect::<Vec<_>>(),
            [2, 3, 4],
            "the computers stay seated between hands"
        );
    }

    #[test]
    fn solo_host_plays_two_consecutive_hearts_hands_against_three_computers() {
        // #1563 acceptance: a lone human who fills the other three
        // Hearts seats with computers is not stranded after one
        // hand. The solo single hand is pinned above and the
        // two-consecutive-hands shape is pinned for mixed 2H+2C
        // Hearts and solo Big Two; here the solo host plays two
        // full Hearts hands back to back — the pass and all
        // thirteen tricks each — through exactly the commands the
        // app sends: AddComputerSeat, BeginHand, Act for the human,
        // ComputerAct for each computer turn, EndHand, then
        // BeginHand again from the between-hands state
        // (spec/ComputerSeats.tla AddComputer / Start /
        // ComputerMove, spec/TableLifecycle.tla begin/end).
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let system = system_principal();
        let mut state = SessionState::create(
            "Solo game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: hearts_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        for seat in 2..=4 {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::AddComputerSeat { seat },
            )
            .expect("the host fills a seat with a computer")
            .state;
        }

        // Play one begun hand to completion: the service moves for
        // each computer seat, the human moves through Act. Returns
        // the settled state plus (computer moves, computer plays,
        // human moves).
        fn drive_hand(
            machine: &TableMachine,
            owner: &Principal,
            system: &Principal,
            mut state: SessionState,
            hand_id: &str,
        ) -> (SessionState, usize, usize, usize) {
            let mut computer_moves = 0;
            let mut computer_plays = 0;
            let mut human_moves = 0;
            for _ in 0..500 {
                if state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .is_complete()
                {
                    break;
                }
                if let Some(turn) = machine.computer_turn(&state) {
                    assert_eq!(turn.hand_id, hand_id);
                    assert!((2..=4).contains(&turn.seat.0), "a computer seat moves");
                    assert_eq!(machine.turn_token(&state), Some(turn.token));
                    let applied = apply(
                        machine,
                        &state,
                        system,
                        &TableCommand::ComputerAct {
                            hand_id: turn.hand_id.clone(),
                        },
                    )
                    .expect("the service moves for the computer seat");
                    for event in &applied.events {
                        if let TableEvent::CardsPlayed { member, .. } = event {
                            assert!(
                                computer_seat(*member).is_some(),
                                "computer plays record the reserved id"
                            );
                            computer_plays += 1;
                        }
                    }
                    state = applied.state;
                    computer_moves += 1;
                    assert_eq!(
                        machine.turn_token(&state),
                        Some(turn.token + 1),
                        "one move per turn token"
                    );
                } else {
                    // The human's turn: no computer turn is offered,
                    // and the owner moves through Act. The strategy
                    // entry point restricted to seat 1 picks a legal
                    // move (the pass first, then each trick play).
                    let (_seat, action) = state
                        .flow
                        .as_ref()
                        .expect("a flow exists")
                        .run
                        .computer_action(&[Seat(1)])
                        .expect("the human has a move");
                    state = apply(
                        machine,
                        &state,
                        owner,
                        &TableCommand::Act {
                            hand_id: hand_id.to_owned(),
                            action,
                        },
                    )
                    .expect("the owner moves")
                    .state;
                    human_moves += 1;
                }
            }
            assert!(
                state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .is_complete(),
                "{hand_id} completes"
            );
            assert_eq!(machine.computer_turn(&state), None, "{hand_id} is done");
            (state, computer_moves, computer_plays, human_moves)
        }

        for (hand, seed) in [("hand-1", 7u8), ("hand-2", 19u8)] {
            // A fresh deal seed per hand, as the service draws one
            // per request; the fixed test context would redeal
            // hand 1.
            let begun = machine
                .apply(
                    &state,
                    &owner,
                    &TableCommand::BeginHand {
                        hand_id: hand.to_owned(),
                    },
                    &Context {
                        now_ms: 1_000,
                        seed: [seed; 32],
                    },
                )
                .expect("the owner and three computers start the hand");
            state = begun.state;
            assert_eq!(state.lifecycle().phase(), Phase::Playing);
            let flow = state.flow.as_ref().expect("a flow exists");
            assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
            assert_eq!(
                flow.hand_members
                    .iter()
                    .filter(|member| computer_seat(**member).is_some())
                    .count(),
                3,
                "three of the dealt seats are computers"
            );
            assert_eq!(hand_view(&state, OWNER_ID).own_cards.len(), 13);

            let (settled, computer_moves, computer_plays, human_moves) =
                drive_hand(&machine, &owner, &system, state, hand);
            state = settled;
            // Each seat passes once and plays thirteen cards; only
            // the plays are public CardsPlayed events.
            assert_eq!(computer_moves, 42, "{hand}: three passes and 39 plays");
            assert_eq!(computer_plays, 39, "{hand}: computers played every trick");
            assert_eq!(human_moves, 14, "{hand}: the human passed and played");

            let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
                .expect("the host ends the hand");
            assert!(
                ended.events.iter().any(|event| matches!(
                    event,
                    TableEvent::HandEnded {
                        hand_id,
                        played: true,
                        scores,
                        ..
                    } if hand_id == hand && scores.len() == 4
                )),
                "{hand} records a played result with four scores"
            );
            state = ended.state;
            assert_eq!(state.lifecycle().phase(), Phase::Idle);
            assert_eq!(
                state
                    .seating
                    .as_ref()
                    .expect("seating")
                    .computer_seats()
                    .collect::<Vec<_>>(),
                [2, 3, 4],
                "the computers stay seated between hands"
            );
        }
    }

    #[test]
    fn mixed_two_humans_and_two_computers_play_a_full_hearts_hand() {
        // #1563 acceptance: mixed human/AI tables work too. The solo
        // Hearts shape (one human, three computers) is pinned above
        // and the mixed two-and-two shape is pinned for Big Two
        // below; here two humans share a Hearts table with two
        // computer seats and play one full hand — the pass and all
        // thirteen tricks — through exactly the commands the app
        // sends: Join, SetSeat, AddComputerSeat, BeginHand, Act for
        // each human, ComputerAct for each computer turn, EndHand
        // (spec/ComputerSeats.tla AddComputer / Start /
        // ComputerMove).
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let system = system_principal();
        let mut state = SessionState::create(
            "Mixed game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("guest joins")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: hearts_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest")
        .state;
        for seat in 3..=4 {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::AddComputerSeat { seat },
            )
            .expect("the host fills a seat with a computer")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("two humans and two computers start a hand")
        .state;
        assert_eq!(state.lifecycle().phase(), Phase::Playing);
        let flow = state.flow.as_ref().expect("a flow exists");
        assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
        assert_eq!(
            flow.hand_members
                .iter()
                .filter(|member| computer_seat(**member).is_some())
                .count(),
            2,
            "two of the dealt seats are computers"
        );
        assert_eq!(hand_view(&state, OWNER_ID).own_cards.len(), 13);
        assert_eq!(hand_view(&state, MemberId(2)).own_cards.len(), 13);

        let mut computer_moves = 0;
        let mut computer_plays = 0;
        let mut human_moves = [0usize; 2];
        for _ in 0..500 {
            if state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete()
            {
                break;
            }
            if let Some(turn) = machine.computer_turn(&state) {
                assert_eq!(turn.hand_id, "hand-1");
                assert!((3..=4).contains(&turn.seat.0), "a computer seat moves");
                assert_eq!(machine.turn_token(&state), Some(turn.token));
                let applied = apply(
                    &machine,
                    &state,
                    &system,
                    &TableCommand::ComputerAct {
                        hand_id: turn.hand_id.clone(),
                    },
                )
                .expect("the service moves for the computer seat");
                for event in &applied.events {
                    if let TableEvent::CardsPlayed { member, .. } = event {
                        assert!(
                            computer_seat(*member).is_some(),
                            "computer plays record the reserved id"
                        );
                        computer_plays += 1;
                    }
                }
                state = applied.state;
                computer_moves += 1;
                assert_eq!(
                    machine.turn_token(&state),
                    Some(turn.token + 1),
                    "one move per turn token"
                );
            } else {
                // A human's turn: no computer turn is offered. The
                // strategy entry point restricted to the two human
                // seats picks that seat's legal move (the pass
                // first, then each trick play), and that human
                // delivers it through Act.
                let (seat, action) = state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .computer_action(&[Seat(1), Seat(2)])
                    .expect("a human has a move");
                let (who, index) = match seat {
                    Seat(1) => (&owner, 0),
                    Seat(2) => (&guest, 1),
                    other => panic!("human turn names a human seat, got {other:?}"),
                };
                state = apply(
                    &machine,
                    &state,
                    who,
                    &TableCommand::Act {
                        hand_id: "hand-1".to_owned(),
                        action,
                    },
                )
                .expect("the acting human moves")
                .state;
                human_moves[index] += 1;
            }
        }
        assert!(
            state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete(),
            "the mixed Hearts hand completes"
        );
        // Each seat passes once and plays thirteen cards; only the
        // plays are public CardsPlayed events.
        assert_eq!(computer_moves, 28, "two passes and 26 plays");
        assert_eq!(computer_plays, 26, "computers played every trick");
        assert_eq!(human_moves, [14, 14], "each human passed and played");
        assert_eq!(machine.computer_turn(&state), None, "complete hand");

        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the host ends the hand");
        assert!(
            ended.events.iter().any(|event| matches!(
                event,
                TableEvent::HandEnded {
                    hand_id,
                    played: true,
                    scores,
                    ..
                } if hand_id == "hand-1" && scores.len() == 4
            )),
            "the mixed Hearts hand records a played result with four scores"
        );
        assert_eq!(
            ended
                .state
                .seating
                .as_ref()
                .expect("seating")
                .computer_seats()
                .collect::<Vec<_>>(),
            [3, 4],
            "the computers stay seated between hands"
        );
    }

    #[test]
    fn mixed_two_humans_and_two_computers_play_two_consecutive_hearts_hands() {
        // #1563 acceptance: a mixed Hearts table is not stranded
        // after one hand. The 1/2/3-human single-hand matrix is
        // pinned above and the two-consecutive-hands shape is pinned
        // for solo Big Two below; here two humans and two computer
        // seats play two full Hearts hands back to back — the pass
        // and all thirteen tricks each — through exactly the
        // commands the app sends: Join, SetSeat, AddComputerSeat,
        // BeginHand, Act for each human, ComputerAct for each
        // computer turn, EndHand, then BeginHand again from the
        // between-hands state (spec/ComputerSeats.tla AddComputer /
        // Start / ComputerMove, spec/TableLifecycle.tla begin/end).
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let system = system_principal();
        let mut state = SessionState::create(
            "Mixed game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("guest joins")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: hearts_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest")
        .state;
        for seat in 3..=4 {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::AddComputerSeat { seat },
            )
            .expect("the host fills a seat with a computer")
            .state;
        }

        // Play one begun hand to completion: the service moves for
        // each computer seat, each human moves through Act. Returns
        // the settled state plus (computer moves, computer plays,
        // human moves per human).
        fn drive_hand(
            machine: &TableMachine,
            owner: &Principal,
            guest: &Principal,
            system: &Principal,
            mut state: SessionState,
            hand_id: &str,
        ) -> (SessionState, usize, usize, [usize; 2]) {
            let mut computer_moves = 0;
            let mut computer_plays = 0;
            let mut human_moves = [0usize; 2];
            for _ in 0..500 {
                if state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .is_complete()
                {
                    break;
                }
                if let Some(turn) = machine.computer_turn(&state) {
                    assert_eq!(turn.hand_id, hand_id);
                    assert!((3..=4).contains(&turn.seat.0), "a computer seat moves");
                    assert_eq!(machine.turn_token(&state), Some(turn.token));
                    let applied = apply(
                        machine,
                        &state,
                        system,
                        &TableCommand::ComputerAct {
                            hand_id: turn.hand_id.clone(),
                        },
                    )
                    .expect("the service moves for the computer seat");
                    for event in &applied.events {
                        if let TableEvent::CardsPlayed { member, .. } = event {
                            assert!(
                                computer_seat(*member).is_some(),
                                "computer plays record the reserved id"
                            );
                            computer_plays += 1;
                        }
                    }
                    state = applied.state;
                    computer_moves += 1;
                    assert_eq!(
                        machine.turn_token(&state),
                        Some(turn.token + 1),
                        "one move per turn token"
                    );
                } else {
                    // A human's turn: no computer turn is offered.
                    // The strategy entry point restricted to the two
                    // human seats picks that seat's legal move (the
                    // pass first, then each trick play), and that
                    // human delivers it through Act.
                    let (seat, action) = state
                        .flow
                        .as_ref()
                        .expect("a flow exists")
                        .run
                        .computer_action(&[Seat(1), Seat(2)])
                        .expect("a human has a move");
                    let (who, index) = match seat {
                        Seat(1) => (owner, 0),
                        Seat(2) => (guest, 1),
                        other => panic!("human turn names a human seat, got {other:?}"),
                    };
                    state = apply(
                        machine,
                        &state,
                        who,
                        &TableCommand::Act {
                            hand_id: hand_id.to_owned(),
                            action,
                        },
                    )
                    .expect("the acting human moves")
                    .state;
                    human_moves[index] += 1;
                }
            }
            assert!(
                state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .is_complete(),
                "{hand_id} completes"
            );
            assert_eq!(machine.computer_turn(&state), None, "{hand_id} is done");
            (state, computer_moves, computer_plays, human_moves)
        }

        for (hand, seed) in [("hand-1", 7u8), ("hand-2", 19u8)] {
            // A fresh deal seed per hand, as the service draws one
            // per request; the fixed test context would redeal
            // hand 1.
            let begun = machine
                .apply(
                    &state,
                    &owner,
                    &TableCommand::BeginHand {
                        hand_id: hand.to_owned(),
                    },
                    &Context {
                        now_ms: 1_000,
                        seed: [seed; 32],
                    },
                )
                .expect("two humans and two computers start the hand");
            state = begun.state;
            assert_eq!(state.lifecycle().phase(), Phase::Playing);
            let flow = state.flow.as_ref().expect("a flow exists");
            assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
            assert_eq!(
                flow.hand_members
                    .iter()
                    .filter(|member| computer_seat(**member).is_some())
                    .count(),
                2,
                "two of the dealt seats are computers"
            );
            assert_eq!(hand_view(&state, OWNER_ID).own_cards.len(), 13);
            assert_eq!(hand_view(&state, MemberId(2)).own_cards.len(), 13);

            let (settled, computer_moves, computer_plays, human_moves) =
                drive_hand(&machine, &owner, &guest, &system, state, hand);
            state = settled;
            // Each seat passes once and plays thirteen cards; only
            // the plays are public CardsPlayed events.
            assert_eq!(computer_moves, 28, "{hand}: two passes and 26 plays");
            assert_eq!(computer_plays, 26, "{hand}: computers played every trick");
            assert_eq!(
                human_moves,
                [14, 14],
                "{hand}: each human passed and played"
            );

            let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
                .expect("the host ends the hand");
            assert!(
                ended.events.iter().any(|event| matches!(
                    event,
                    TableEvent::HandEnded {
                        hand_id,
                        played: true,
                        scores,
                        ..
                    } if hand_id == hand && scores.len() == 4
                )),
                "{hand} records a played result with four scores"
            );
            state = ended.state;
            assert_eq!(state.lifecycle().phase(), Phase::Idle);
            assert_eq!(
                state
                    .seating
                    .as_ref()
                    .expect("seating")
                    .computer_seats()
                    .collect::<Vec<_>>(),
                [3, 4],
                "the computers stay seated between hands"
            );
        }
    }

    #[test]
    fn three_humans_and_one_computer_play_a_full_hearts_hand() {
        // #1563 acceptance: one to three humans can play Hearts
        // without waiting for a fourth person. Solo Hearts (one
        // human, three computers) and mixed two-and-two are pinned
        // above; here three humans share a Hearts table with one
        // computer seat and play one full hand — the pass and all
        // thirteen tricks — through exactly the commands the app
        // sends: Join, SetSeat, AddComputerSeat, BeginHand, Act for
        // each human, ComputerAct for each computer turn, EndHand
        // (spec/ComputerSeats.tla AddComputer / Start /
        // ComputerMove).
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guests = [principal("guest-a"), principal("guest-b")];
        let system = system_principal();
        let mut state = SessionState::create(
            "Three humans Hearts game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        for (guest, name) in guests.iter().zip(["Guest A", "Guest B"]) {
            state = apply(
                &machine,
                &state,
                guest,
                &TableCommand::Join {
                    invite_epoch: 1,
                    display_name: name.to_owned(),
                },
            )
            .expect("guest joins")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: hearts_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        for (member, seat) in [(MemberId(2), 2), (MemberId(3), 3)] {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::SetSeat {
                    member,
                    seat: Some(seat),
                },
            )
            .expect("leader seats a guest")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AddComputerSeat { seat: 4 },
        )
        .expect("the host fills the last seat with a computer")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("three humans and one computer start a Hearts hand")
        .state;
        assert_eq!(state.lifecycle().phase(), Phase::Playing);
        let flow = state.flow.as_ref().expect("a flow exists");
        assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
        assert_eq!(
            flow.hand_members
                .iter()
                .filter(|member| computer_seat(**member).is_some())
                .count(),
            1,
            "one of the dealt seats is a computer"
        );
        assert_eq!(hand_view(&state, OWNER_ID).own_cards.len(), 13);
        assert_eq!(hand_view(&state, MemberId(2)).own_cards.len(), 13);
        assert_eq!(hand_view(&state, MemberId(3)).own_cards.len(), 13);

        let mut computer_moves = 0;
        let mut computer_plays = 0;
        let mut human_moves = [0usize; 3];
        for _ in 0..500 {
            if state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete()
            {
                break;
            }
            if let Some(turn) = machine.computer_turn(&state) {
                assert_eq!(turn.hand_id, "hand-1");
                assert_eq!(turn.seat, Seat(4), "the computer seat moves");
                assert_eq!(machine.turn_token(&state), Some(turn.token));
                let applied = apply(
                    &machine,
                    &state,
                    &system,
                    &TableCommand::ComputerAct {
                        hand_id: turn.hand_id.clone(),
                    },
                )
                .expect("the service moves for the computer seat");
                for event in &applied.events {
                    if let TableEvent::CardsPlayed { member, .. } = event {
                        assert!(
                            computer_seat(*member).is_some(),
                            "computer plays record the reserved id"
                        );
                        computer_plays += 1;
                    }
                }
                state = applied.state;
                computer_moves += 1;
                assert_eq!(
                    machine.turn_token(&state),
                    Some(turn.token + 1),
                    "one move per turn token"
                );
            } else {
                // A human's turn: no computer turn is offered. The
                // strategy entry point restricted to the three human
                // seats picks that seat's legal move (the pass
                // first, then each trick play), and that human
                // delivers it through Act.
                let (seat, action) = state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .computer_action(&[Seat(1), Seat(2), Seat(3)])
                    .expect("a human has a move");
                let (who, index) = match seat {
                    Seat(1) => (&owner, 0),
                    Seat(2) => (&guests[0], 1),
                    Seat(3) => (&guests[1], 2),
                    other => panic!("human turn names a human seat, got {other:?}"),
                };
                state = apply(
                    &machine,
                    &state,
                    who,
                    &TableCommand::Act {
                        hand_id: "hand-1".to_owned(),
                        action,
                    },
                )
                .expect("the acting human moves")
                .state;
                human_moves[index] += 1;
            }
        }
        assert!(
            state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete(),
            "the three-humans Hearts hand completes"
        );
        // Each seat passes once and plays thirteen cards; only the
        // plays are public CardsPlayed events.
        assert_eq!(computer_moves, 14, "one pass and 13 plays");
        assert_eq!(computer_plays, 13, "the computer played every trick");
        assert_eq!(human_moves, [14, 14, 14], "each human passed and played");
        assert_eq!(machine.computer_turn(&state), None, "complete hand");

        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the host ends the hand");
        assert!(
            ended.events.iter().any(|event| matches!(
                event,
                TableEvent::HandEnded {
                    hand_id,
                    played: true,
                    scores,
                    ..
                } if hand_id == "hand-1" && scores.len() == 4
            )),
            "the three-humans Hearts hand records a played result with four scores"
        );
        assert_eq!(
            ended
                .state
                .seating
                .as_ref()
                .expect("seating")
                .computer_seats()
                .collect::<Vec<_>>(),
            [4],
            "the computer stays seated between hands"
        );
    }

    #[test]
    fn three_humans_and_one_computer_play_two_consecutive_hearts_hands() {
        // #1563 acceptance: a three-human Hearts table is not
        // stranded after one hand. Solo 1H+3C and mixed 2H+2C
        // two-consecutive-hands shapes and the 3H+1C single hand are
        // pinned above; here three humans and one computer seat play
        // two full Hearts hands back to back — the pass and all
        // thirteen tricks each — through exactly the commands the
        // app sends: Join, SetSeat, AddComputerSeat, BeginHand, Act
        // for each human, ComputerAct for each computer turn,
        // EndHand, then BeginHand again from the between-hands state
        // (spec/ComputerSeats.tla AddComputer / Start /
        // ComputerMove, spec/TableLifecycle.tla begin/end).
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guests = [principal("guest-a"), principal("guest-b")];
        let system = system_principal();
        let mut state = SessionState::create(
            "Three humans Hearts game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        for (guest, name) in guests.iter().zip(["Guest A", "Guest B"]) {
            state = apply(
                &machine,
                &state,
                guest,
                &TableCommand::Join {
                    invite_epoch: 1,
                    display_name: name.to_owned(),
                },
            )
            .expect("guest joins")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: hearts_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        for (member, seat) in [(MemberId(2), 2), (MemberId(3), 3)] {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::SetSeat {
                    member,
                    seat: Some(seat),
                },
            )
            .expect("leader seats a guest")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AddComputerSeat { seat: 4 },
        )
        .expect("the host fills the last seat with a computer")
        .state;

        // Play one begun hand to completion: the service moves for
        // the computer seat, each human moves through Act. Returns
        // the settled state plus (computer moves, computer plays,
        // human moves per human).
        fn drive_hand(
            machine: &TableMachine,
            owner: &Principal,
            guests: &[Principal; 2],
            system: &Principal,
            mut state: SessionState,
            hand_id: &str,
        ) -> (SessionState, usize, usize, [usize; 3]) {
            let mut computer_moves = 0;
            let mut computer_plays = 0;
            let mut human_moves = [0usize; 3];
            for _ in 0..500 {
                if state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .is_complete()
                {
                    break;
                }
                if let Some(turn) = machine.computer_turn(&state) {
                    assert_eq!(turn.hand_id, hand_id);
                    assert_eq!(turn.seat, Seat(4), "the computer seat moves");
                    assert_eq!(machine.turn_token(&state), Some(turn.token));
                    let applied = apply(
                        machine,
                        &state,
                        system,
                        &TableCommand::ComputerAct {
                            hand_id: turn.hand_id.clone(),
                        },
                    )
                    .expect("the service moves for the computer seat");
                    for event in &applied.events {
                        if let TableEvent::CardsPlayed { member, .. } = event {
                            assert!(
                                computer_seat(*member).is_some(),
                                "computer plays record the reserved id"
                            );
                            computer_plays += 1;
                        }
                    }
                    state = applied.state;
                    computer_moves += 1;
                    assert_eq!(
                        machine.turn_token(&state),
                        Some(turn.token + 1),
                        "one move per turn token"
                    );
                } else {
                    // A human's turn: no computer turn is offered.
                    // The strategy entry point restricted to the
                    // three human seats picks that seat's legal move
                    // (the pass first, then each trick play), and
                    // that human delivers it through Act.
                    let (seat, action) = state
                        .flow
                        .as_ref()
                        .expect("a flow exists")
                        .run
                        .computer_action(&[Seat(1), Seat(2), Seat(3)])
                        .expect("a human has a move");
                    let (who, index) = match seat {
                        Seat(1) => (owner, 0),
                        Seat(2) => (&guests[0], 1),
                        Seat(3) => (&guests[1], 2),
                        other => panic!("human turn names a human seat, got {other:?}"),
                    };
                    state = apply(
                        machine,
                        &state,
                        who,
                        &TableCommand::Act {
                            hand_id: hand_id.to_owned(),
                            action,
                        },
                    )
                    .expect("the acting human moves")
                    .state;
                    human_moves[index] += 1;
                }
            }
            assert!(
                state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .is_complete(),
                "{hand_id} completes"
            );
            assert_eq!(machine.computer_turn(&state), None, "{hand_id} is done");
            (state, computer_moves, computer_plays, human_moves)
        }

        for (hand, seed) in [("hand-1", 7u8), ("hand-2", 19u8)] {
            // A fresh deal seed per hand, as the service draws one
            // per request; the fixed test context would redeal
            // hand 1.
            let begun = machine
                .apply(
                    &state,
                    &owner,
                    &TableCommand::BeginHand {
                        hand_id: hand.to_owned(),
                    },
                    &Context {
                        now_ms: 1_000,
                        seed: [seed; 32],
                    },
                )
                .expect("three humans and one computer start the hand");
            state = begun.state;
            assert_eq!(state.lifecycle().phase(), Phase::Playing);
            let flow = state.flow.as_ref().expect("a flow exists");
            assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
            assert_eq!(
                flow.hand_members
                    .iter()
                    .filter(|member| computer_seat(**member).is_some())
                    .count(),
                1,
                "one of the dealt seats is a computer"
            );
            assert_eq!(hand_view(&state, OWNER_ID).own_cards.len(), 13);
            assert_eq!(hand_view(&state, MemberId(2)).own_cards.len(), 13);
            assert_eq!(hand_view(&state, MemberId(3)).own_cards.len(), 13);

            let (settled, computer_moves, computer_plays, human_moves) =
                drive_hand(&machine, &owner, &guests, &system, state, hand);
            state = settled;
            // Each seat passes once and plays thirteen cards; only
            // the plays are public CardsPlayed events.
            assert_eq!(computer_moves, 14, "{hand}: one pass and 13 plays");
            assert_eq!(
                computer_plays, 13,
                "{hand}: the computer played every trick"
            );
            assert_eq!(
                human_moves,
                [14, 14, 14],
                "{hand}: each human passed and played"
            );

            let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
                .expect("the host ends the hand");
            assert!(
                ended.events.iter().any(|event| matches!(
                    event,
                    TableEvent::HandEnded {
                        hand_id,
                        played: true,
                        scores,
                        ..
                    } if hand_id == hand && scores.len() == 4
                )),
                "{hand} records a played result with four scores"
            );
            state = ended.state;
            assert_eq!(state.lifecycle().phase(), Phase::Idle);
            assert_eq!(
                state
                    .seating
                    .as_ref()
                    .expect("seating")
                    .computer_seats()
                    .collect::<Vec<_>>(),
                [4],
                "the computer stays seated between hands"
            );
        }
    }

    #[test]
    fn solo_host_plays_two_full_hands_against_three_computers() {
        // #1564 acceptance: a human can start a Big Two table alone,
        // fill the other three seats with computers, and play a
        // complete run. Drive exactly the commands the app sends —
        // AddComputerSeat, BeginHand, Act for the human, ComputerAct
        // for each computer turn, EndHand — across the between-hands
        // boundary into a second hand, so the solo host is never
        // stranded after hand 1 (spec/ComputerSeats.tla AddComputer /
        // Start / ComputerMove, spec/TableLifecycle.tla begin/end).
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let system = system_principal();
        let mut state = SessionState::create(
            "Solo game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: big_two_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        for seat in 2..=4 {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::AddComputerSeat { seat },
            )
            .expect("the host fills a seat with a computer")
            .state;
        }
        assert_eq!(
            state
                .seating
                .as_ref()
                .expect("seating")
                .computer_seats()
                .collect::<Vec<_>>(),
            [2, 3, 4],
            "three computer seats are filled"
        );

        // Play one begun hand to completion: the service moves for
        // each computer seat, the owner moves through Act. Returns
        // the settled state plus (computer plays, human moves).
        fn drive_hand(
            machine: &TableMachine,
            owner: &Principal,
            system: &Principal,
            mut state: SessionState,
            hand_id: &str,
        ) -> (SessionState, usize, usize) {
            let mut computer_plays = 0;
            let mut human_moves = 0;
            for _ in 0..500 {
                if state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .is_complete()
                {
                    break;
                }
                if let Some(turn) = machine.computer_turn(&state) {
                    assert_eq!(turn.hand_id, hand_id);
                    let applied = apply(
                        machine,
                        &state,
                        system,
                        &TableCommand::ComputerAct {
                            hand_id: turn.hand_id.clone(),
                        },
                    )
                    .expect("the service moves for the computer seat");
                    computer_plays += applied
                        .events
                        .iter()
                        .filter(|event| {
                            matches!(
                                event,
                                TableEvent::CardsPlayed { member, .. }
                                    if computer_seat(*member).is_some()
                            )
                        })
                        .count();
                    state = applied.state;
                } else {
                    let (_seat, action) = state
                        .flow
                        .as_ref()
                        .expect("a flow exists")
                        .run
                        .computer_action(&[Seat(1)])
                        .expect("the human has a move");
                    state = apply(
                        machine,
                        &state,
                        owner,
                        &TableCommand::Act {
                            hand_id: hand_id.to_owned(),
                            action,
                        },
                    )
                    .expect("the owner moves")
                    .state;
                    human_moves += 1;
                }
            }
            assert!(
                state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .is_complete(),
                "{hand_id} completes"
            );
            assert_eq!(machine.computer_turn(&state), None, "{hand_id} is done");
            (state, computer_plays, human_moves)
        }

        for (hand, seed) in [("hand-1", 7u8), ("hand-2", 19u8)] {
            // A fresh deal seed per hand, as the service draws one per
            // request; the fixed test context would redeal hand 1.
            let begun = machine
                .apply(
                    &state,
                    &owner,
                    &TableCommand::BeginHand {
                        hand_id: hand.to_owned(),
                    },
                    &Context {
                        now_ms: 1_000,
                        seed: [seed; 32],
                    },
                )
                .expect("the solo host starts the hand");
            state = begun.state;
            assert_eq!(state.lifecycle().phase(), Phase::Playing);
            let flow = state.flow.as_ref().expect("a flow exists");
            assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
            assert_eq!(
                flow.hand_members
                    .iter()
                    .filter(|member| computer_seat(**member).is_some())
                    .count(),
                3,
                "three of the dealt seats are computers"
            );
            assert_eq!(hand_view(&state, OWNER_ID).own_cards.len(), 13);

            let (settled, computer_plays, human_moves) =
                drive_hand(&machine, &owner, &system, state, hand);
            state = settled;
            assert!(computer_plays > 0, "{hand}: computers played cards");
            assert!(human_moves > 0, "{hand}: the human played too");

            let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
                .expect("the host ends the hand");
            assert!(
                ended.events.iter().any(|event| matches!(
                    event,
                    TableEvent::HandEnded {
                        hand_id,
                        played: true,
                        scores,
                        ..
                    } if hand_id == hand && scores.len() == 4
                )),
                "{hand} records a played result with four scores"
            );
            state = ended.state;
            assert_eq!(state.lifecycle().phase(), Phase::Idle);
            assert_eq!(
                state
                    .seating
                    .as_ref()
                    .expect("seating")
                    .computer_seats()
                    .collect::<Vec<_>>(),
                [2, 3, 4],
                "the computers stay seated between hands"
            );
        }
    }

    #[test]
    fn mixed_two_humans_and_two_computers_play_a_full_hand() {
        // #1564 acceptance: mixed human/AI tables work too. The solo
        // shape (one human, three computers) is pinned above; here two
        // humans share the table with two computer seats and play one
        // full hand through exactly the commands the app sends — Join,
        // SetSeat, AddComputerSeat, BeginHand, Act for each human,
        // ComputerAct for each computer turn, EndHand
        // (spec/ComputerSeats.tla AddComputer / Start / ComputerMove).
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let system = system_principal();
        let mut state = SessionState::create(
            "Mixed game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("guest joins")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: big_two_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest")
        .state;
        for seat in 3..=4 {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::AddComputerSeat { seat },
            )
            .expect("the host fills a seat with a computer")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("two humans and two computers start a hand")
        .state;
        let flow = state.flow.as_ref().expect("a flow exists");
        assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
        assert_eq!(
            flow.hand_members
                .iter()
                .filter(|member| computer_seat(**member).is_some())
                .count(),
            2,
            "two of the dealt seats are computers"
        );

        let mut computer_plays = 0;
        let mut human_moves = [0usize; 2];
        for _ in 0..500 {
            if state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete()
            {
                break;
            }
            if let Some(turn) = machine.computer_turn(&state) {
                assert!((3..=4).contains(&turn.seat.0), "a computer seat moves");
                let applied = apply(
                    &machine,
                    &state,
                    &system,
                    &TableCommand::ComputerAct {
                        hand_id: turn.hand_id.clone(),
                    },
                )
                .expect("the service moves for the computer seat");
                computer_plays += applied
                    .events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            TableEvent::CardsPlayed { member, .. }
                                if computer_seat(*member).is_some()
                        )
                    })
                    .count();
                state = applied.state;
            } else {
                // A human's turn: the strategy entry point restricted
                // to the two human seats picks that seat's legal move,
                // and that human delivers it through Act.
                let (seat, action) = state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .computer_action(&[Seat(1), Seat(2)])
                    .expect("a human has a move");
                let (who, index) = match seat {
                    Seat(1) => (&owner, 0),
                    Seat(2) => (&guest, 1),
                    other => panic!("human turn names a human seat, got {other:?}"),
                };
                state = apply(
                    &machine,
                    &state,
                    who,
                    &TableCommand::Act {
                        hand_id: "hand-1".to_owned(),
                        action,
                    },
                )
                .expect("the acting human moves")
                .state;
                human_moves[index] += 1;
            }
        }
        assert!(
            state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete(),
            "the mixed hand completes"
        );
        assert!(computer_plays > 0, "computers played cards");
        assert!(human_moves[0] > 0, "the owner played too");
        assert!(human_moves[1] > 0, "the guest played too");
        assert_eq!(machine.computer_turn(&state), None, "complete hand");

        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the host ends the hand");
        assert!(
            ended.events.iter().any(|event| matches!(
                event,
                TableEvent::HandEnded {
                    hand_id,
                    played: true,
                    scores,
                    ..
                } if hand_id == "hand-1" && scores.len() == 4
            )),
            "the mixed hand records a played result with four scores"
        );
        assert_eq!(
            ended
                .state
                .seating
                .as_ref()
                .expect("seating")
                .computer_seats()
                .collect::<Vec<_>>(),
            [3, 4],
            "the computers stay seated between hands"
        );
    }

    #[test]
    fn three_humans_and_one_computer_play_a_full_hand() {
        // #1564 acceptance: one to three humans can play without
        // waiting for a fourth person. Solo (one human, three
        // computers) and mixed two-and-two are pinned above; here
        // three humans share the table with one computer seat and
        // play one full hand through exactly the commands the app
        // sends — Join, SetSeat, AddComputerSeat, BeginHand, Act for
        // each human, ComputerAct for each computer turn, EndHand
        // (spec/ComputerSeats.tla AddComputer / Start / ComputerMove).
        use dekki_table::seating::computer_seat;
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guests = [principal("guest-a"), principal("guest-b")];
        let system = system_principal();
        let mut state = SessionState::create(
            "Three humans game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        for (guest, name) in guests.iter().zip(["Guest A", "Guest B"]) {
            state = apply(
                &machine,
                &state,
                guest,
                &TableCommand::Join {
                    invite_epoch: 1,
                    display_name: name.to_owned(),
                },
            )
            .expect("guest joins")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: big_two_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        for (member, seat) in [(MemberId(2), 2), (MemberId(3), 3)] {
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::SetSeat {
                    member,
                    seat: Some(seat),
                },
            )
            .expect("leader seats a guest")
            .state;
        }
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::AddComputerSeat { seat: 4 },
        )
        .expect("the host fills the last seat with a computer")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("three humans and one computer start a hand")
        .state;
        let flow = state.flow.as_ref().expect("a flow exists");
        assert_eq!(flow.hand_members.len(), 4, "four seats are dealt in");
        assert_eq!(
            flow.hand_members
                .iter()
                .filter(|member| computer_seat(**member).is_some())
                .count(),
            1,
            "one of the dealt seats is a computer"
        );

        let mut computer_plays = 0;
        let mut human_moves = [0usize; 3];
        for _ in 0..500 {
            if state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete()
            {
                break;
            }
            if let Some(turn) = machine.computer_turn(&state) {
                assert_eq!(turn.seat, Seat(4), "the computer seat moves");
                let applied = apply(
                    &machine,
                    &state,
                    &system,
                    &TableCommand::ComputerAct {
                        hand_id: turn.hand_id.clone(),
                    },
                )
                .expect("the service moves for the computer seat");
                computer_plays += applied
                    .events
                    .iter()
                    .filter(|event| {
                        matches!(
                            event,
                            TableEvent::CardsPlayed { member, .. }
                                if computer_seat(*member).is_some()
                        )
                    })
                    .count();
                state = applied.state;
            } else {
                // A human's turn: the strategy entry point restricted
                // to the three human seats picks that seat's legal
                // move, and that human delivers it through Act.
                let (seat, action) = state
                    .flow
                    .as_ref()
                    .expect("a flow exists")
                    .run
                    .computer_action(&[Seat(1), Seat(2), Seat(3)])
                    .expect("a human has a move");
                let (who, index) = match seat {
                    Seat(1) => (&owner, 0),
                    Seat(2) => (&guests[0], 1),
                    Seat(3) => (&guests[1], 2),
                    other => panic!("human turn names a human seat, got {other:?}"),
                };
                state = apply(
                    &machine,
                    &state,
                    who,
                    &TableCommand::Act {
                        hand_id: "hand-1".to_owned(),
                        action,
                    },
                )
                .expect("the acting human moves")
                .state;
                human_moves[index] += 1;
            }
        }
        assert!(
            state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete(),
            "the three-humans hand completes"
        );
        assert!(computer_plays > 0, "the computer played cards");
        assert!(human_moves[0] > 0, "the owner played too");
        assert!(human_moves[1] > 0, "the first guest played too");
        assert!(human_moves[2] > 0, "the second guest played too");
        assert_eq!(machine.computer_turn(&state), None, "complete hand");

        let ended = apply(&machine, &state, &owner, &TableCommand::EndHand)
            .expect("the host ends the hand");
        assert!(
            ended.events.iter().any(|event| matches!(
                event,
                TableEvent::HandEnded {
                    hand_id,
                    played: true,
                    scores,
                    ..
                } if hand_id == "hand-1" && scores.len() == 4
            )),
            "the hand records a played result with four scores"
        );
        assert_eq!(
            ended
                .state
                .seating
                .as_ref()
                .expect("seating")
                .computer_seats()
                .collect::<Vec<_>>(),
            [4],
            "the computer stays seated between hands"
        );
    }

    #[test]
    fn computer_act_refuses_members_stale_and_wrong_hand() {
        // ComputerMovesByService: a member can never deliver a
        // computer move. A delivery naming another hand, or arriving
        // on a human's turn, is stale and changes nothing.
        let (machine, owner, mut state) = solo_big_two_hand();
        let system = system_principal();
        // Drive to the first computer turn.
        while machine.computer_turn(&state).is_none() {
            let (_seat, action) = state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .computer_action(&[Seat(1)])
                .expect("the human has a move");
            state = apply(
                &machine,
                &state,
                &owner,
                &TableCommand::Act {
                    hand_id: "hand-1".to_owned(),
                    action,
                },
            )
            .expect("the owner moves")
            .state;
        }
        let token = machine.turn_token(&state);
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::ComputerAct {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect_err("a member cannot move for a computer seat");
        assert_eq!(refused, TableError::NotSystemPrincipal);
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
        let refused = apply(
            &machine,
            &state,
            &system,
            &TableCommand::ComputerAct {
                hand_id: "hand-99".to_owned(),
            },
        )
        .expect_err("a delivery for another hand refuses");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        assert_eq!(machine.turn_token(&state), token, "refusals change nothing");
        // Drive the computers until the human is to act, then a
        // further delivery is stale.
        while machine.computer_turn(&state).is_some() {
            state = apply(
                &machine,
                &state,
                &system,
                &TableCommand::ComputerAct {
                    hand_id: "hand-1".to_owned(),
                },
            )
            .expect("the service moves for the computer seat")
            .state;
        }
        assert!(
            !state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .is_complete(),
            "the human still has a turn"
        );
        let token = machine.turn_token(&state);
        let refused = apply(
            &machine,
            &state,
            &system,
            &TableCommand::ComputerAct {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect_err("no computer seat is to act on the human's turn");
        assert_eq!(refused, TableError::NoComputerTurn);
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        assert_eq!(machine.turn_token(&state), token, "refusals change nothing");
    }

    #[test]
    fn begin_hand_deals_computer_seats_their_reserved_ids() {
        // spec/ComputerSeats.tla Start (#1564): two members and two
        // computer seats make a Big Two hand. Each computer seat takes
        // its reserved id, so the hand's seat list stays aligned with
        // its four seats. No command adds a computer seat yet, so the
        // test fills them on the seat map directly.
        use dekki_table::seating::{computer_member, computer_seat};
        let machine = TableMachine::default();
        let owner = principal("owner");
        let guest = principal("guest");
        let mut state = SessionState::create(
            "Friday game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = apply(
            &machine,
            &state,
            &guest,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        )
        .expect("join succeeds")
        .state;
        let guest_id = state.active_member(&guest).expect("guest joined");
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: big_two_rules(),
            },
        )
        .expect("select succeeds")
        .state;
        state = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: guest_id,
                seat: Some(3),
            },
        )
        .expect("leader seats the guest")
        .state;
        let lifecycle = state.lifecycle().clone();
        let seating = state
            .seating
            .as_mut()
            .expect("selecting a game seats the owner");
        for seat in [2, 4] {
            seating
                .add_computer(&lifecycle, OWNER_ID, seat)
                .expect("the host adds a computer");
        }
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("two members and two computers start a hand");
        let flow = begun.state.flow.as_ref().expect("a flow exists");
        assert_eq!(
            flow.hand_members,
            [OWNER_ID, computer_member(2), guest_id, computer_member(4)]
        );
        assert_eq!(flow.member_at(Seat(2)), Some(computer_member(2)));
        assert_eq!(computer_seat(flow.hand_members[3]), Some(4));
        assert_eq!(computer_seat(OWNER_ID), None);
        assert_eq!(computer_seat(guest_id), None);
        // Both members are dealt a full Big Two hand.
        assert_eq!(hand_view(&begun.state, OWNER_ID).own_cards.len(), 13);
        assert_eq!(hand_view(&begun.state, guest_id).own_cards.len(), 13);
    }

    #[test]
    fn begin_hand_deals_and_reports_the_turn_token() {
        let (machine, principals, state) = begun_hearts_hand();
        assert_eq!(machine.turn_token(&state), Some(1));
        let flow = state.flow.as_ref().expect("a flow exists");
        assert_eq!(flow.hand_id, "hand-1");
        assert_eq!(flow.hand_members.len(), 4);
        // The acting member sees their thirteen cards and a pass; the
        // deal is already over, so the stage is the passing phase.
        let acting = state
            .active_member(&principals[0])
            .expect("owner is a member");
        let view = hand_view(&state, acting);
        assert_eq!(view.stage, "passing");
        assert_eq!(view.own_cards.len(), 13);
        assert!(view.acting_member_id.is_some());
    }

    #[test]
    fn act_plays_a_hearts_pass_and_advances_the_turn() {
        let (machine, principals, mut state) = begun_hearts_hand();
        assert_eq!(machine.turn_token(&state), Some(1));
        let acting_id = hand_view(&state, MemberId(1))
            .acting_member_id
            .expect("a member is to act");
        let acting: usize = acting_id.parse().expect("a numeric member ID");
        let view = hand_view(&state, MemberId(u64::try_from(acting).expect("small ID")));
        let action = pass_from(&view);
        let applied = apply(
            &machine,
            &state,
            &principals[acting - 1],
            &TableCommand::Act {
                hand_id: "hand-1".to_owned(),
                action,
            },
        )
        .expect("the acting member passes");
        state = applied.state;
        assert_eq!(machine.turn_token(&state), Some(2));
        // The turn moves to the next seat to pass.
        let next = hand_view(&state, MemberId(1))
            .acting_member_id
            .expect("another member is to act");
        assert_ne!(next, acting_id);
        assert!(
            applied
                .events
                .iter()
                .any(|event| matches!(event, TableEvent::SessionChanged))
        );
    }

    #[test]
    fn act_refuses_the_wrong_turn() {
        let (machine, principals, state) = begun_hearts_hand();
        let acting_id = hand_view(&state, MemberId(1))
            .acting_member_id
            .expect("a member is to act");
        let acting: usize = acting_id.parse().expect("a numeric member ID");
        // Any other member's pass is refused before the cards are even
        // looked at: the module checks the turn first.
        let other = (acting % 4) + 1;
        let view = hand_view(&state, MemberId(u64::try_from(acting).expect("small ID")));
        let refused = apply(
            &machine,
            &state,
            &principals[other - 1],
            &TableCommand::Act {
                hand_id: "hand-1".to_owned(),
                action: pass_from(&view),
            },
        )
        .expect_err("only the acting member may act");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        assert!(matches!(
            refused,
            TableError::Flow(refusal)
                if refusal.reason == dekki_proto::v1::ErrorReason::NotYourTurn
        ));
    }

    #[test]
    fn act_refuses_a_stale_hand_id() {
        let (machine, principals, state) = begun_hearts_hand();
        let view = hand_view(&state, MemberId(1));
        let refused = apply(
            &machine,
            &state,
            &principals[0],
            &TableCommand::Act {
                hand_id: "hand-999".to_owned(),
                action: pass_from(&view),
            },
        )
        .expect_err("a stale hand ID is refused");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn act_refuses_the_wrong_game_slot() {
        let (machine, owner, _guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let seated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = seated.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("leader begins the hand");
        state = begun.state;
        // A Hearts action on a Hold'em hand: the slot does not match the
        // hand's game, so the machine refuses before the module sees it.
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::Act {
                hand_id: "hand-1".to_owned(),
                action: TurnAction::Hearts(dekki_game_hearts::Action::Pass(
                    [Card::new(dekki_rules_core::Rank::Two, dekki_rules_core::Suit::Clubs); 3],
                )),
            },
        )
        .expect_err("a Hearts action cannot apply to a Hold'em hand");
        assert_eq!(refused.status(), StatusClass::InvalidArgument);
    }

    #[test]
    fn act_refuses_a_rail_member() {
        let (machine, owner, _guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let seated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = seated.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("leader begins the hand");
        state = begun.state;
        // A third member joins mid-hand onto the rail: they hold no seat
        // in this hand, so they cannot act — and they see no cards.
        let third = principal("third");
        let joined = apply(
            &machine,
            &state,
            &third,
            &TableCommand::Join {
                invite_epoch: 1,
                display_name: "Third".to_owned(),
            },
        )
        .expect("join succeeds mid-hand");
        state = joined.state;
        let view = hand_view(&state, MemberId(3));
        assert!(view.own_cards.is_empty(), "the rail sees no cards");
        let refused = apply(
            &machine,
            &state,
            &third,
            &TableCommand::Act {
                hand_id: "hand-1".to_owned(),
                action: TurnAction::Holdem(dekki_game_holdem::Action::Check),
            },
        )
        .expect_err("the rail cannot act");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn act_refuses_without_a_hand() {
        let (machine, owner, _guest, mut state) = two_member_state();
        assert_eq!(machine.turn_token(&state), None);
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let refused = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::Act {
                hand_id: "hand-1".to_owned(),
                action: TurnAction::Holdem(dekki_game_holdem::Action::Check),
            },
        )
        .expect_err("no hand is in progress");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn act_plays_a_holdem_action_and_advances_the_turn() {
        let (machine, owner, guest, mut state) = funded_two_member_state();
        let selected = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SelectGame {
                rules: holdem_rules(),
            },
        )
        .expect("select succeeds");
        state = selected.state;
        let seated = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
        )
        .expect("leader seats the guest");
        state = seated.state;
        let begun = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
        )
        .expect("leader begins the hand");
        state = begun.state;
        assert_eq!(machine.turn_token(&state), Some(1));
        // The acting member's view carries their betting options with
        // ranges; the first one is a legal action through the module.
        let acting_id = hand_view(&state, MemberId(1))
            .acting_member_id
            .expect("a member is to act");
        let acting: u64 = acting_id.parse().expect("a numeric member ID");
        let view = hand_view(&state, MemberId(acting));
        assert_eq!(view.stage, "preflop");
        assert_eq!(view.own_cards.len(), 2);
        assert!(!view.legal_actions.is_empty());
        let action = {
            use dekki_proto::v1::legal_action::Action as WireLegalAction;
            match view.legal_actions[0].action.as_ref().expect("an action") {
                WireLegalAction::Check(_) => TurnAction::Holdem(dekki_game_holdem::Action::Check),
                WireLegalAction::Call(_) => TurnAction::Holdem(dekki_game_holdem::Action::Call),
                WireLegalAction::Wager(option) => {
                    TurnAction::Holdem(dekki_game_holdem::Action::WagerTo(option.min_street_total))
                }
                WireLegalAction::Fold(_) => TurnAction::Holdem(dekki_game_holdem::Action::Fold),
                WireLegalAction::AllIn(_) => TurnAction::Holdem(dekki_game_holdem::Action::AllIn),
                _ => panic!("unexpected legal action in a Hold'em view"),
            }
        };
        let who = if acting == 1 { &owner } else { &guest };
        let applied = apply(
            &machine,
            &state,
            who,
            &TableCommand::Act {
                hand_id: "hand-1".to_owned(),
                action,
            },
        )
        .expect("the acting member's legal action applies");
        assert_eq!(machine.turn_token(&applied.state), Some(2));
    }

    /// `spec/AccountLink.tla` through the machine (#66): a plain transfer
    /// rebinds the guest's established ID to the account; a held pair
    /// refuses and commits nothing; an explicit choice retires the other
    /// ID and frees its name; the guest keeps no live membership.
    #[test]
    fn link_account_transfers_holds_and_resolves() {
        use dekki_table::account::{KeepMembership, LinkDecision};
        let machine = TableMachine::default();
        let (owner, guest, account) =
            (principal("owner"), principal("guest"), principal("account"));
        let join = |name: &str| TableCommand::Join {
            invite_epoch: 1,
            display_name: name.to_owned(),
        };
        let state = SessionState::create(
            "Friday".to_owned(),
            owner,
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let state = apply(&machine, &state, &guest, &join("Guest"))
            .expect("guest joins")
            .state;
        let guest_id = state.active_member(&guest).expect("guest member");

        // Transfer: no account membership on this table.
        let link = TableCommand::LinkAccount {
            account: account.clone(),
            resolution: None,
        };
        let linked = apply(&machine, &state, &guest, &link)
            .expect("transfer applies")
            .state;
        assert_eq!(linked.active_member(&account), Some(guest_id));
        assert_eq!(linked.active_member(&guest), None);
        assert_eq!(
            linked.display_names.get(&guest_id).map(String::as_str),
            Some("Guest")
        );
        let replay = apply(&machine, &linked, &guest, &link).expect_err("nothing left to transfer");
        assert_eq!(replay, TableError::LinkNotApplied(LinkDecision::NoChange));

        // Held: both principals are members.
        let both = apply(&machine, &state, &account, &join("Account"))
            .expect("account joins")
            .state;
        let account_id = both.active_member(&account).expect("account member");
        let held = apply(&machine, &both, &guest, &link).expect_err("pair is held");
        assert_eq!(
            held,
            TableError::LinkNotApplied(LinkDecision::Held {
                guest: guest_id,
                account: account_id
            })
        );
        assert_eq!(held.status(), StatusClass::FailedPrecondition);

        // Resolve: keep the account's ID, retire the guest's.
        let resolve = TableCommand::LinkAccount {
            account: account.clone(),
            resolution: Some((guest_id, account_id, KeepMembership::Account)),
        };
        let resolved = apply(&machine, &both, &guest, &resolve)
            .expect("resolution applies")
            .state;
        assert_eq!(resolved.active_member(&account), Some(account_id));
        assert_eq!(resolved.active_member(&guest), None);
        assert_eq!(
            resolved.membership.state(guest_id),
            Some(MemberState::Retired)
        );
        assert!(!resolved.display_names.contains_key(&guest_id));
        assert_eq!(
            resolved.lifecycle().members().len(),
            both.lifecycle().members().len() - 1
        );
    }
}
