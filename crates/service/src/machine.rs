//! The table-service machine: [`TableMachine`] implements
//! [`dekki_table::command::Machine`] over the session state the store keeps.
//!
//! The state is the lifecycle ([`TableLifecycle`] via [`Membership`], which
//! binds authenticated principals to stable member IDs) plus the
//! service-owned session data: title, display names, the selected rules and
//! game-run ID, the seat map and per-member ready flags, and the chip ledger
//! ([`Chips`]) with its default stack. Turn actions wire in as a later
//! slice; the machine refuses those commands until they land, and
//! [`TableMachine::turn_token`] stays `None` until a hand is in progress.
//!
//! Member IDs are allocated by the service: the creator is [`OWNER_ID`];
//! joins take the next ID from [`SessionState::next_member_id`].

use std::collections::{BTreeMap, BTreeSet};

use dekki_auth::Principal;
use dekki_ledger::{AdjustKind, Entry, Limits};
use dekki_proto::v1::GameRules;
use dekki_table::{
    StatusClass,
    account::delete::TOMBSTONE_NAME,
    chips::{Adjustment, ChipCommand, ChipError, ChipEvent, Chips},
    command::{Applied, Context, Machine},
    lifecycle::{
        DeleteOutcome, Game, LifecycleAction, LifecycleError, MemberId, Membership, Mode, Phase,
        TableLifecycle,
    },
    seating::{Seating, SeatingError},
};

/// The creator's member ID.
pub const OWNER_ID: MemberId = MemberId(1);

/// The service-owned state of one table session, stored as the store head.
#[derive(Clone, Debug, PartialEq)]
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
    pub selected_rules: Option<GameRules>,
    /// The current game run's ID, set when a game is selected.
    pub game_run_id: Option<String>,
    /// The seat map for the current game run, created on game selection
    /// with the game's maximum seat count (owner in seat one); `None`
    /// until a game is selected.
    pub seating: Option<Seating>,
    /// Ready flags per member. A member marks only themselves ready; the
    /// flag is a lobby signal shown in the member view and never gates a
    /// hand start. Cleared on game selection and on hand start.
    pub ready: BTreeMap<MemberId, bool>,
    /// The table's chips: member stacks, the default stack for newly funded
    /// players, and the append-only ledger history (#63). Keyed by the
    /// table ID, which the ledger stamps on every entry.
    pub chips: Chips<String>,
    /// Members whose account deletion is pending until the hand in
    /// progress settles (#97). Once game flow lands the `EndHand` arm,
    /// it drains the membership's completed deletions and tombstones
    /// their display names; until then a later deletion drive retries
    /// these tables under the same request ID.
    pub pending_deletion: BTreeSet<MemberId>,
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
        }
    }

    /// The lifecycle for this session.
    #[must_use]
    pub fn lifecycle(&self) -> &TableLifecycle {
        self.membership.table()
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
    /// given (leader only; `spec/TableSeating.tla`, `move` / `rail`).
    SetSeat {
        /// The member to move.
        member: MemberId,
        /// The one-based seat number, or `None` for the rail.
        seat: Option<u8>,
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
    /// Start a hand, pinning the selected game.
    BeginHand,
    /// Settle the hand in progress (current leader only, #58). Members
    /// who left mid-hand retire now: no seat, no live views, and their
    /// stacks stay frozen; rejoining needs a fresh invite and a new ID.
    EndHand,
    /// Invalidate the active invite and issue the next epoch (owner only).
    RotateInvite,
    /// Archive the table (owner only, between hands).
    Archive,
    /// Reopen an archived table with a fresh invite epoch (owner only).
    Restore,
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
}

/// One committed event, in store order.
#[derive(Clone, Debug, PartialEq)]
pub enum TableEvent {
    /// A lifecycle or membership change with no dedicated wire variant.
    SessionChanged,
    /// A game was selected; carries the run ID.
    GameSelected {
        /// The rules pinned for the run.
        rules: GameRules,
        /// The run ID.
        game_run_id: String,
    },
    /// A hand started under the selected rules.
    HandStarted {
        /// The rules pinned for the hand.
        rules: GameRules,
        /// The run ID.
        game_run_id: String,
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
    /// The authenticated principal is not a member of this table.
    #[error("not a member of this table")]
    NotMember,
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
                | SeatingError::NotEnoughSeated => StatusClass::FailedPrecondition,
            },
            Self::InvalidRules => StatusClass::InvalidArgument,
            Self::NotMember => StatusClass::PermissionDenied,
            Self::Chips(error) => error.clone().status(),
        }
    }
}

/// The command processor for table sessions.
#[derive(Clone, Copy, Debug, Default)]
pub struct TableMachine;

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

    fn turn_token(&self, _state: &Self::State) -> Option<u64> {
        // No hand is in progress until the game-flow slice lands; until
        // then no turn-token check applies.
        None
    }

    fn apply(
        &self,
        state: &Self::State,
        principal: &Self::Principal,
        command: &Self::Command,
        ctx: &Context,
    ) -> Result<Applied<Self::State, Self::Event>, Self::Error> {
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
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                // SelectGame never settles a hand, so nothing retires.
                next.membership
                    .apply(LifecycleAction::SelectGame { actor, game }, entropy(ctx))?;
                let run_id = Self::run_id(ctx);
                next.selected_rules = Some(rules.clone());
                next.game_run_id = Some(run_id.clone());
                // A new run starts from a fresh seat map at the game's
                // maximum seat count, owner in seat one; readiness is
                // per-run, so it resets too.
                next.seating = Some(Seating::new(next.lifecycle(), game.max_seats())?);
                next.ready.clear();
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
                    None => seating.move_to_rail(&lifecycle, actor, *member)?,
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
            TableCommand::BeginHand => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                // Seats gate the start: at least two seated, and no
                // connected rail member waiting for an open seat.
                if let Some(seating) = &state.seating {
                    seating.check_begin_hand(state.lifecycle(), actor)?;
                }
                let mut next = state.clone();
                next.membership
                    .apply(LifecycleAction::BeginHand { actor }, entropy(ctx))?;
                next.ready.clear();
                let rules = next
                    .selected_rules
                    .clone()
                    .expect("BeginHand requires a selected game");
                let run_id = next
                    .game_run_id
                    .clone()
                    .expect("BeginHand requires a game run");
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::HandStarted {
                        rules,
                        game_run_id: run_id,
                    }],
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
                let lifecycle = next.lifecycle().clone();
                for member in retired {
                    if let Some(seating) = next.seating.as_mut() {
                        let _ = seating.stand_up(&lifecycle, member);
                    }
                    next.ready.remove(&member);
                }
                Ok(Applied {
                    state: next,
                    events: vec![TableEvent::SessionChanged],
                })
            }
            TableCommand::RotateInvite => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                next.membership
                    .apply(LifecycleAction::RotateInvite { actor }, entropy(ctx))?;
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
            TableCommand::Restore => {
                let actor = state
                    .active_member(principal)
                    .ok_or(TableError::NotMember)?;
                let mut next = state.clone();
                next.membership
                    .apply(LifecycleAction::Restore { actor }, entropy(ctx))?;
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
                next.membership.leave(member, entropy(ctx))?;
                next.display_names.remove(&member);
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

    fn apply(
        machine: &TableMachine,
        state: &SessionState,
        who: &Principal,
        command: &TableCommand,
    ) -> Result<Applied<SessionState, TableEvent>, TableError> {
        machine.apply(state, who, command, &ctx())
    }

    #[test]
    fn create_join_select_begin() {
        let machine = TableMachine;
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
        let refused = apply(&machine, &state, &owner, &TableCommand::BeginHand)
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
            .expect("leader begins the hand");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
        assert!(matches!(begun.events[0], TableEvent::HandStarted { .. }));
    }

    #[test]
    fn begin_hand_needs_two_members() {
        let machine = TableMachine;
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
        let refused = apply(&machine, &state, &owner, &TableCommand::BeginHand)
            .expect_err("one member cannot start a hand");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
    }

    #[test]
    fn select_creates_seating_with_owner_in_seat_one() {
        let machine = TableMachine;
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
        let machine = TableMachine;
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
        // A non-leader cannot move seats, even their own.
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

    #[test]
    fn set_ready_is_per_member_and_resets_on_hand_start() {
        let machine = TableMachine;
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
            .expect("hand starts with two seated");
        assert!(begun.state.ready.is_empty(), "starting clears ready");
    }

    #[test]
    fn begin_hand_waits_for_the_rail() {
        let machine = TableMachine;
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
        let refused = apply(&machine, &state, &owner, &TableCommand::BeginHand)
            .expect_err("a waiting rail member blocks the start");
        assert_eq!(refused.status(), StatusClass::FailedPrecondition);
        let moved = apply(
            &machine,
            &state,
            &owner,
            &TableCommand::SetSeat {
                member: MemberId(3),
                seat: Some(3),
            },
        )
        .expect("leader seats the third member");
        state = moved.state;
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
            .expect("hand starts once the rail is seated");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
    }

    #[test]
    fn leave_frees_the_seat_between_hands() {
        let machine = TableMachine;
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
        let (machine, owner, guest, mut state) = two_member_state();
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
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
        let rotated =
            apply(&machine, &state, &owner, &TableCommand::RotateInvite).expect("owner rotates");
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
            .expect("the next hand starts with the retaken seat");
        assert_eq!(begun.state.lifecycle().phase(), Phase::Playing);
    }

    #[test]
    fn end_hand_is_leader_only_and_requires_a_hand() {
        let (machine, owner, guest, mut state) = two_member_state();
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
            .expect("hand starts with two seated");
        state = begun.state;
        let refused = apply(&machine, &state, &guest, &TableCommand::EndHand)
            .expect_err("a non-leader cannot settle the hand");
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn leave_mid_hand_keeps_the_seat_pinned() {
        let machine = TableMachine;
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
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
    }

    #[test]
    fn non_member_cannot_act() {
        let machine = TableMachine;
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
            &TableCommand::RotateInvite,
        )
        .expect_err("a stranger cannot rotate the invite");
        assert_eq!(refused, TableError::NotMember);
        assert_eq!(refused.status(), StatusClass::PermissionDenied);
    }

    #[test]
    fn select_game_rejects_unknown_rules() {
        let machine = TableMachine;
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
        let machine = TableMachine;
        let owner = principal("owner");
        let mut state = SessionState::create(
            "Table".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let rotated =
            apply(&machine, &state, &owner, &TableCommand::RotateInvite).expect("owner rotates");
        state = rotated.state;
        assert_eq!(state.lifecycle().invite_epoch(), 2);
        let archived =
            apply(&machine, &state, &owner, &TableCommand::Archive).expect("owner archives");
        state = archived.state;
        assert_eq!(state.lifecycle().phase(), Phase::Archived);
        let restored =
            apply(&machine, &state, &owner, &TableCommand::Restore).expect("owner restores");
        state = restored.state;
        assert_eq!(state.lifecycle().phase(), Phase::Idle);
        assert_eq!(state.lifecycle().invite_epoch(), 3);
    }

    #[test]
    fn leave_removes_member() {
        let machine = TableMachine;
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
        let machine = TableMachine;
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
        let refused = apply(&machine, &state, &guest, &TableCommand::RotateInvite)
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
        let rotated =
            apply(&machine, &state, &owner, &TableCommand::RotateInvite).expect("owner rotates");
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
        let refused = apply(&machine, &state, &guest, &TableCommand::RotateInvite)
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
        let (machine, owner, guest, mut state) = two_member_state();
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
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
        let (machine, owner, guest, mut state) = two_member_state();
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
        let rotated =
            apply(&machine, &state, &owner, &TableCommand::RotateInvite).expect("owner rotates");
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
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
        let (machine, owner, guest, mut state) = two_member_state();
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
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
        let (machine, owner, _guest, mut state) = two_member_state();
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
        let begun = apply(&machine, &state, &owner, &TableCommand::BeginHand)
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
}
