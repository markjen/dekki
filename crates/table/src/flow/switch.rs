//! Game switching: seat selection for a new game and stack preservation.
//!
//! Ported from `spec/TableSwitch.tla` (#84). Switching games on one
//! table reseats the players for the new game and starts a new run,
//! between hands only, on the current leader's confirmation.
//!
//! | TLA+ | Rust |
//! | --- | --- |
//! | `Prefill` / `NewSeatMap` | [`prefill_selection`] |
//! | `Draft` (switch) | the client builds the switch from its view; [`switch_game`] re-checks at commit |
//! | `Commit` (switch) | [`switch_game`]: one lifecycle `SelectGame` plus a reseat, committed together under the head version |
//! | `StacksPreservedBySwitch` | the switch takes no ledger: it cannot touch the stacks ([`SwitchPreview::stacks_unchanged`]) |
//! | `HistoryKeptOnSwitch` | [`RunHistory`]: the outgoing run's scores are saved under its game |
//! | `StaleDraftNeverApplies` | the version-conditioned commit in `dekki_table::command::process`: a start or switch drafted from a stale version is refused `ABORTED` |
//!
//! The seat-selection rule is the issue's default proposal: the leader
//! confirms the four players in the switch preview, pre-filled with
//! seats 1-4 in clockwise order from the button; everyone else goes to
//! the rail. The prefill *is* the selection: [`switch_game`] takes only
//! the target game, and the committed seats are exactly
//! [`prefill_selection`]. Switching to Hold'em keeps every seated
//! member (in prefill order) and leaves the rest of the larger seat
//! map open for the rail to fill.
//!
//! The model abstracts run scores to the run total; the engine keeps
//! the per-seat vector, whose sum is the model's total. The new run
//! starts at zero scores either way: the caller creates a fresh
//! [`crate::flow::GameFlow`] for the new module, and the old run's
//! scores live on in [`RunHistory`].
//!
//! Hearts (#224) and Euchre implement [`dekki_rules_core::GameModule`]
//! on main; Big Two (#222) and Hold'em (#79) are still in flight.
//! The switch is generic over the [`crate::lifecycle::Game`] enum and
//! the seat counts the seating layer already validates, so it depends
//! on no unlanded module. The new run's module and config come from
//! the caller (the table service, #73), which builds the new flow
//! from the catalog.

use std::collections::BTreeMap;

use dekki_rules_core::Seat;

use super::MAX_SEATS;
use crate::lifecycle::{Game, LifecycleAction, LifecycleError, MemberId, TableLifecycle};
use crate::seating::{Seating, SeatingError, valid_seat_count};
use crate::status::StatusClass;

/// The switch preview's seat selection: the seated members in
/// clockwise order from the button, up to `target_count` of them.
///
/// Seats are `seats[0]` (seat 1) through `seats[len - 1]`; the walk
/// starts at the button's seat and wraps, skipping empty seats, so
/// when the button's own seat is empty the first player is the next
/// occupied seat clockwise. An empty table selects nobody.
#[must_use]
pub fn prefill_selection(
    seats: &[Option<MemberId>],
    button: Seat,
    target_count: u8,
) -> Vec<MemberId> {
    let count = seats.len();
    if count == 0 || target_count == 0 {
        return Vec::new();
    }
    let start = if button.0 == 0 {
        0
    } else {
        usize::from(button.0 - 1) % count
    };
    let mut selected = Vec::new();
    for offset in 0..count {
        if selected.len() >= usize::from(target_count) {
            break;
        }
        if let Some(member) = seats[(start + offset) % count] {
            selected.push(member);
        }
    }
    selected
}

/// Each game's own score history: the most recent run's per-seat
/// scores, kept across switches so returning to a game finds its
/// last run's scores still there. The live run starts at zero.
/// Stored in the session head by the table service (#116), so it
/// carries the same serde bounds as the rest of the head.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RunHistory {
    saved: BTreeMap<Game, [u32; MAX_SEATS]>,
}

impl RunHistory {
    /// No run saved for any game yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The saved run's per-seat scores for `game`, or all zeros when
    /// the game has never run on this table.
    #[must_use]
    pub fn scores(&self, game: Game) -> [u32; MAX_SEATS] {
        self.saved.get(&game).copied().unwrap_or([0; MAX_SEATS])
    }

    /// Save the outgoing run's scores under its game, replacing any
    /// earlier saved run of that game.
    pub fn save(&mut self, game: Game, scores: [u32; MAX_SEATS]) {
        self.saved.insert(game, scores);
    }
}

/// What the switch preview shows: who plays the new game, who goes to
/// the rail, and that the stacks are untouched. The preview is
/// descriptive — it never refuses a shortfall, so the UI can show the
/// open seats — while [`switch_game`] refuses to commit one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchPreview {
    /// The game being switched to.
    pub game: Game,
    /// The new seat map in seat-number order: the selection first,
    /// then open seats.
    pub seats: Vec<Option<MemberId>>,
    /// The members who play the new game, in new-seat order.
    pub playing: Vec<MemberId>,
    /// The members on the rail after the switch, in member order:
    /// everyone not playing, including anyone the prefill bumped.
    pub rail: Vec<MemberId>,
    /// Always true: the switch never touches the chip ledger, so
    /// every stack is exactly what it was before the switch.
    pub stacks_unchanged: bool,
}

/// Build the switch preview for `target` from the current seat map and
/// button. Browsable between hands and during a hand alike: it reads
/// the view and writes nothing, so it checks neither the leader nor
/// the phase. A short selection (fewer seated than the new game
/// takes) comes back short, for the UI to show as open seats.
///
/// # Errors
///
/// [`SeatingError::InvalidSeatCount`] when `target_seats` does not fit
/// the target game.
pub fn preview(
    table: &TableLifecycle,
    seating: &Seating,
    button: Seat,
    target: Game,
    target_seats: u8,
) -> Result<SwitchPreview, SwitchError> {
    if !valid_seat_count(target, target_seats) {
        return Err(SeatingError::InvalidSeatCount.into());
    }
    let playing = prefill_selection(seating.seats(), button, target_seats);
    let mut seats = vec![None; usize::from(target_seats)];
    for (index, member) in playing.iter().enumerate() {
        seats[index] = Some(*member);
    }
    let rail = table
        .members()
        .iter()
        .copied()
        .filter(|member| !playing.contains(member))
        .collect();
    Ok(SwitchPreview {
        game: target,
        seats,
        playing,
        rail,
        stacks_unchanged: true,
    })
}

/// What one accepted switch produces. The caller commits the table,
/// seating and history together in one version-conditioned transaction
/// under the table's single writer, and resets the button to seat 1
/// after applying the switch (see [`switch_game`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitchOutcome {
    /// The table with the new game selected (version advanced by one).
    pub table: TableLifecycle,
    /// The reseated map for the new game.
    pub seating: Seating,
    /// The history with the outgoing run's scores saved.
    pub history: RunHistory,
    /// The preview that was applied.
    pub preview: SwitchPreview,
}

/// Why a switch was refused. A refused switch has no effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SwitchError {
    /// Lifecycle or authority check failed.
    #[error(transparent)]
    Lifecycle(#[from] LifecycleError),
    /// Seating check failed.
    #[error(transparent)]
    Seating(#[from] SeatingError),
}

impl SwitchError {
    /// The status class this refusal maps to on the wire. The
    /// seating arms match the service's `TableError` mapping
    /// (`crates/service/src/machine.rs`), so the same refusal reads
    /// the same on either path.
    #[must_use]
    pub const fn status(self) -> StatusClass {
        match self {
            Self::Lifecycle(error) => error.status(),
            Self::Seating(error) => match error {
                SeatingError::Lifecycle(error) => error.status(),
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
        }
    }
}

/// `Commit` (switch): change the game run and reseat the table in one
/// step, saving the outgoing run's scores under its game.
///
/// The leader's confirmation is the commit: [`TableLifecycle::apply`]
/// re-checks the leader, the idle phase and the game change, so a
/// draft from a deposed leader, or one that went stale when a hand
/// started, is refused. The caller commits the returned table,
/// seating and history as one version-conditioned write, so a
/// concurrent start or switch from the same version is refused
/// `ABORTED` by the command processor instead of applying second.
///
/// Stacks are preserved by construction: this takes no ledger and
/// performs no chip operation. The new run starts at zero scores; the
/// caller builds its fresh flow for the new module.
///
/// Button reset (caller's duty): the model (`spec/TableSwitch.tla`,
/// `Apply`) sets the button to seat 1 on a switch, but neither
/// `dekki-table` nor the service stores the button — it lives with
/// the caller (the table service, #73), which must reset it to seat 1
/// after applying a switch. A stale button cannot crash anything:
/// [`prefill_selection`] wraps via modulo, so the walk still lands on
/// seated members — but the next prefill would start from the old
/// button's seat and seat a different four than the model. The
/// proptest walk encodes the reset (`model.button = Seat(1)` after a
/// switch).
///
/// # Errors
///
/// Refuses a non-leader, a hand in progress, the current game, a seat
/// count that does not fit the target game, and a 4-seat game without
/// four seated members to fill it.
#[allow(clippy::too_many_arguments)]
pub fn switch_game(
    table: &TableLifecycle,
    seating: &Seating,
    button: Seat,
    actor: MemberId,
    target: Game,
    target_seats: u8,
    outgoing_scores: [u32; MAX_SEATS],
    history: &RunHistory,
) -> Result<SwitchOutcome, SwitchError> {
    let outgoing = table.game().ok_or(LifecycleError::NoGameSelected)?;
    let next_table = table.apply(LifecycleAction::SelectGame {
        actor,
        game: target,
    })?;
    let preview = preview(table, seating, button, target, target_seats)?;
    if matches!(target, Game::Hearts | Game::BigTwo | Game::Euchre)
        && preview.playing.len() < usize::from(target_seats)
    {
        return Err(SeatingError::NotEnoughSeated.into());
    }
    let next_seating =
        Seating::from_selection(&next_table, target, target_seats, &preview.playing)?;
    let mut next_history = history.clone();
    next_history.save(outgoing, outgoing_scores);
    Ok(SwitchOutcome {
        table: next_table,
        seating: next_seating,
        history: next_history,
        preview,
    })
}
