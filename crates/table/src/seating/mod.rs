//! Seat assignments for one game run, following `spec/TableSeating.tla`.
//!
//! Join, presence and leadership belong to the lifecycle. Pass the current
//! lifecycle from the same version-conditioned transaction to each operation.
//! The caller stores seating changes under that transaction's head version.
//!
//! **Computer seats (#1564, `spec/ComputerSeats.tla`).** The host may
//! fill an empty seat with a computer player, or empty it again, only
//! between hands. A computer seat holds no member, but it counts as
//! occupied: no member moves into it, rail fill skips it, and it counts
//! toward the two-seat minimum. A hand still needs one seated member,
//! so a table of computers alone never starts. The service drives a
//! computer seat's turns; this module only records which seats are
//! computers.
//!
//! A hand names each seat's occupant by [`MemberId`]
//! ([`Seating::hand_occupants`]). A computer seat has no member, so it
//! takes the reserved id [`computer_member`] for its seat number, from
//! the top 256 ids. Members get ids counted up from zero, so a member
//! never holds a reserved id. Hold'em is played for chips, and a
//! computer seat holds none, so Hold'em refuses computer seats.

use std::collections::BTreeSet;

use crate::lifecycle::{
    Capability, Game, LifecycleAction, LifecycleError, MemberId, Phase, TableLifecycle, authorize,
};

/// Why a seat action was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SeatingError {
    /// Lifecycle or authority check failed.
    #[error(transparent)]
    Lifecycle(#[from] LifecycleError),
    /// The selected game does not support the requested seat count.
    #[error("invalid seat count for the selected game")]
    InvalidSeatCount,
    /// A seat map lists one member twice.
    #[error("a member is listed twice in the seat selection")]
    DuplicateMember,
    /// The seat map belongs to a different game run.
    #[error("seat map does not match the selected game")]
    WrongGame,
    /// Seat numbers are one-based and bounded by the game run.
    #[error("seat is out of range")]
    InvalidSeat,
    /// A seat move requires an empty destination.
    #[error("seat is occupied")]
    SeatOccupied,
    /// The member is on the rail.
    #[error("member is not seated")]
    NotSeated,
    /// No connected rail member can fill a seat.
    #[error("no connected rail member can fill an open seat")]
    NoFillAvailable,
    /// Connected rail members must fill open seats before the hand starts.
    #[error("a connected rail member is waiting for an open seat")]
    RailWaiting,
    /// The hand needs at least two occupied seats, members or computers.
    #[error("not enough occupied seats")]
    NotEnoughSeated,
    /// The seat does not hold a computer player.
    #[error("seat does not hold a computer player")]
    NotComputer,
    /// A hand needs at least one seated member, not computers alone.
    #[error("a hand needs at least one seated member")]
    NoHumanSeated,
    /// The game is played for chips, so it takes no computer seats.
    #[error("this game does not take computer players")]
    ComputerNotSupported,
}

/// The first of the 256 member ids reserved for computer seats.
const COMPUTER_MEMBER_BASE: u64 = u64::MAX - 255;

/// The reserved member id that names the computer player in one-based
/// seat `seat` of a hand. It is never a table member.
#[must_use]
pub const fn computer_member(seat: u8) -> MemberId {
    MemberId(COMPUTER_MEMBER_BASE + seat as u64)
}

/// The one-based seat number `member` names if it is a reserved
/// computer id from [`computer_member`], or `None` for a real member.
#[must_use]
pub const fn computer_seat(member: MemberId) -> Option<u8> {
    if member.0 >= COMPUTER_MEMBER_BASE {
        Some((member.0 - COMPUTER_MEMBER_BASE) as u8)
    } else {
        None
    }
}

/// Whether `game` can use `count` seats: the one rule behind
/// [`Seating::new`], [`Seating::from_selection`] and the switch
/// preview, so the three cannot drift (see
/// `valid_seat_count_agrees_with_seating` in
/// `crates/table/tests/switch.rs`).
pub(crate) const fn valid_seat_count(game: Game, count: u8) -> bool {
    match game {
        Game::Holdem => matches!(count, 6 | 9 | 10),
        Game::Hearts | Game::BigTwo | Game::Euchre => count == 4,
    }
}

/// The ordered, one-based seat map of a game run. Unseated members form the rail.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Seating {
    game: Game,
    seats: Vec<Option<MemberId>>,
    /// One-based seat numbers held by computer players. Each one is an
    /// empty entry in `seats`. Skipped when empty, so a seat map with no
    /// computer seats serializes exactly as it did before computer seats
    /// existed.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    computers: BTreeSet<u8>,
}

impl Seating {
    /// Create a seat map for the selected game, with the owner in seat one.
    /// # Errors
    /// Returns an error if the table is unavailable or the game cannot use `count` seats.
    pub fn new(table: &TableLifecycle, count: u8) -> Result<Self, SeatingError> {
        require_idle(table)?;
        let game = table.game().ok_or(LifecycleError::NoGameSelected)?;
        if !valid_seat_count(game, count) {
            return Err(SeatingError::InvalidSeatCount);
        }
        let mut seats = vec![None; usize::from(count)];
        seats[0] = Some(table.owner());
        Ok(Self {
            game,
            seats,
            computers: BTreeSet::new(),
        })
    }

    /// Build a seat map for `game` with exactly these members, in seat
    /// order; the remaining seats stay open. Used by game switching
    /// (`crate::flow::switch`): the new run seats the confirmed
    /// selection rather than the owner alone.
    /// # Errors
    /// Returns an error if the table is unavailable, the game is not
    /// selected, `count` does not fit the game, a member is not on the
    /// table, a member is listed twice, or the selection is larger
    /// than the seat map.
    pub fn from_selection(
        table: &TableLifecycle,
        game: Game,
        count: u8,
        members: &[MemberId],
    ) -> Result<Self, SeatingError> {
        require_idle(table)?;
        if table.game() != Some(game) {
            return Err(SeatingError::WrongGame);
        }
        if !valid_seat_count(game, count) || members.len() > usize::from(count) {
            return Err(SeatingError::InvalidSeatCount);
        }
        let mut seen = std::collections::BTreeSet::new();
        for member in members {
            if !table.members().contains(member) {
                return Err(LifecycleError::NotMember.into());
            }
            if !seen.insert(member) {
                return Err(SeatingError::DuplicateMember);
            }
        }
        let mut seats = vec![None; usize::from(count)];
        for (index, member) in members.iter().enumerate() {
            seats[index] = Some(*member);
        }
        Ok(Self {
            game,
            seats,
            computers: BTreeSet::new(),
        })
    }

    /// Seat occupancy in seat-number order.
    #[must_use]
    pub fn seats(&self) -> &[Option<MemberId>] {
        &self.seats
    }

    /// Whether one-based seat `seat` holds a computer player.
    #[must_use]
    pub fn is_computer(&self, seat: u8) -> bool {
        self.computers.contains(&seat)
    }

    /// How many seats hold computer players: the count a hand start
    /// passes to the lifecycle (#1582).
    #[must_use]
    pub fn computer_count(&self) -> u8 {
        u8::try_from(self.computers.len()).unwrap_or(u8::MAX)
    }

    /// The one-based seat numbers held by computer players, in order.
    pub fn computer_seats(&self) -> impl Iterator<Item = u8> + '_ {
        self.computers.iter().copied()
    }

    /// The occupants a hand deals to, in seat order: each seated
    /// member, and [`computer_member`] for each computer seat. Open
    /// seats are skipped, so the hand's seats are numbered from one with
    /// no gaps.
    #[must_use]
    pub fn hand_occupants(&self) -> Vec<MemberId> {
        self.seats
            .iter()
            .enumerate()
            .filter_map(|(index, seat)| {
                seat.or_else(|| {
                    u8::try_from(index + 1)
                        .ok()
                        .filter(|number| self.computers.contains(number))
                        .map(computer_member)
                })
            })
            .collect()
    }

    /// `AddComputer`: fill the empty seat `seat` with a computer player,
    /// between hands only.
    /// # Errors
    /// Refuses stale leaders, non-idle phases, a game played for chips
    /// (Hold'em), and invalid or occupied seats.
    pub fn add_computer(
        &mut self,
        table: &TableLifecycle,
        actor: MemberId,
        seat: u8,
    ) -> Result<(), SeatingError> {
        self.require_run_idle(table)?;
        authorize(table, actor, Capability::MoveSeat)?;
        if self.game == Game::Holdem {
            return Err(SeatingError::ComputerNotSupported);
        }
        let index = self.seat_index(seat)?;
        if !self.is_open(index) {
            return Err(SeatingError::SeatOccupied);
        }
        self.computers.insert(seat);
        Ok(())
    }

    /// `RemoveComputer`: empty the computer seat `seat`, between hands only.
    /// # Errors
    /// Refuses stale leaders, non-idle phases, invalid seats and seats
    /// that do not hold a computer player.
    pub fn remove_computer(
        &mut self,
        table: &TableLifecycle,
        actor: MemberId,
        seat: u8,
    ) -> Result<(), SeatingError> {
        self.require_run_idle(table)?;
        authorize(table, actor, Capability::MoveSeat)?;
        self.seat_index(seat)?;
        if !self.computers.remove(&seat) {
            return Err(SeatingError::NotComputer);
        }
        Ok(())
    }

    /// `Commit(move)`: move a member to a currently empty seat.
    /// # Errors
    /// Refuses stale leaders, nonmembers, non-idle phases and invalid or occupied seats.
    pub fn move_seat(
        &mut self,
        table: &TableLifecycle,
        actor: MemberId,
        member: MemberId,
        to: u8,
    ) -> Result<(), SeatingError> {
        self.require_run_idle(table)?;
        authorize(table, actor, Capability::MoveSeat)?;
        if !table.members().contains(&member) {
            return Err(LifecycleError::NotMember.into());
        }
        let index = self.seat_index(to)?;
        if !self.is_open(index) {
            return Err(SeatingError::SeatOccupied);
        }
        if let Some(previous) = self.seats.iter_mut().find(|seat| **seat == Some(member)) {
            *previous = None;
        }
        self.seats[index] = Some(member);
        Ok(())
    }

    /// `Commit(rail)`: move a seated member back to the rail.
    /// # Errors
    /// Refuses stale leaders, nonmembers, non-idle phases and members
    /// who are not seated. Follows `spec/TableSeating.tla` (`rail` request).
    pub fn move_to_rail(
        &mut self,
        table: &TableLifecycle,
        actor: MemberId,
        member: MemberId,
    ) -> Result<(), SeatingError> {
        self.require_run_idle(table)?;
        authorize(table, actor, Capability::MoveSeat)?;
        if !table.members().contains(&member) {
            return Err(LifecycleError::NotMember.into());
        }
        let seat = self
            .seats
            .iter_mut()
            .find(|seat| **seat == Some(member))
            .ok_or(SeatingError::NotSeated)?;
        *seat = None;
        Ok(())
    }

    /// `Stand`: return the seated actor to the rail between hands.
    /// # Errors
    /// Refuses a non-idle table or an actor with no seat.
    pub fn stand_up(
        &mut self,
        table: &TableLifecycle,
        actor: MemberId,
    ) -> Result<(), SeatingError> {
        self.require_run_idle(table)?;
        let seat = self.seats.iter_mut().find(|seat| **seat == Some(actor));
        *seat.ok_or(SeatingError::NotSeated)? = None;
        Ok(())
    }

    /// `FillFromRail`: fill the first open seat from the connected rail in member order.
    /// # Errors
    /// Refuses a non-idle table or a table without a valid member/seat pair.
    pub fn fill_from_rail(&mut self, table: &TableLifecycle) -> Result<MemberId, SeatingError> {
        self.require_run_idle(table)?;
        let member = self
            .connected_rail(table)
            .next()
            .ok_or(SeatingError::NoFillAvailable)?;
        let index = (0..self.seats.len())
            .find(|index| self.is_open(*index))
            .ok_or(SeatingError::NoFillAvailable)?;
        self.seats[index] = Some(member);
        Ok(member)
    }

    /// `Commit(start)`: apply lifecycle hand start after checking the seat map.
    /// # Errors
    /// Refuses stale leaders, non-idle tables and seats that are not ready.
    pub fn begin_hand(
        &self,
        table: &TableLifecycle,
        actor: MemberId,
    ) -> Result<TableLifecycle, SeatingError> {
        self.check_begin_hand(table, actor)?;
        Ok(table.apply(LifecycleAction::BeginHand {
            actor,
            computers: self.computer_count(),
        })?)
    }

    /// The seat-map half of [`Self::begin_hand`]: the start preconditions
    /// without applying the lifecycle step, so a caller that owns the
    /// lifecycle (the table service) can check seats first and commit the
    /// hand start through its own apply path.
    /// # Errors
    /// Refuses stale leaders, non-idle tables and seats that are not ready.
    pub fn check_begin_hand(
        &self,
        table: &TableLifecycle,
        actor: MemberId,
    ) -> Result<(), SeatingError> {
        self.require_run_idle(table)?;
        authorize(table, actor, Capability::StartHand)?;
        let humans = self.seats.iter().flatten().count();
        if humans + self.computers.len() < 2 {
            return Err(SeatingError::NotEnoughSeated);
        }
        if humans == 0 {
            return Err(SeatingError::NoHumanSeated);
        }
        let open = (0..self.seats.len()).any(|index| self.is_open(index));
        if open && self.connected_rail(table).next().is_some() {
            return Err(SeatingError::RailWaiting);
        }
        Ok(())
    }

    fn connected_rail<'a>(
        &'a self,
        table: &'a TableLifecycle,
    ) -> impl Iterator<Item = MemberId> + 'a {
        table
            .present()
            .iter()
            .copied()
            .filter(|member| !self.seats.contains(&Some(*member)))
    }

    /// The zero-based index of one-based seat `seat`, if it is in range.
    fn seat_index(&self, seat: u8) -> Result<usize, SeatingError> {
        let index = usize::from(seat.checked_sub(1).ok_or(SeatingError::InvalidSeat)?);
        if index < self.seats.len() {
            Ok(index)
        } else {
            Err(SeatingError::InvalidSeat)
        }
    }

    /// Whether the seat at zero-based `index` holds neither a member nor
    /// a computer player.
    fn is_open(&self, index: usize) -> bool {
        self.seats[index].is_none()
            && !u8::try_from(index + 1).is_ok_and(|seat| self.computers.contains(&seat))
    }

    fn require_run_idle(&self, table: &TableLifecycle) -> Result<(), SeatingError> {
        require_idle(table)?;
        if table.game() != Some(self.game) {
            return Err(SeatingError::WrongGame);
        }
        Ok(())
    }
}

fn require_idle(table: &TableLifecycle) -> Result<(), LifecycleError> {
    // Deliberately stricter than spec/TableSeating.tla: the model has no authority concept, so this also refuses while the host is offline.
    if !table.authority_online() {
        return Err(LifecycleError::HostUnavailable);
    }
    match table.phase() {
        Phase::Idle => Ok(()),
        Phase::Playing => Err(LifecycleError::HandInProgress),
        Phase::Archived => Err(LifecycleError::Archived),
    }
}
