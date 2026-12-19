//! Texas Hold'em game module (`holdem` v1).
//!
//! No-limit Hold'em per `docs/rules/holdem.md`, modeled in
//! `spec/HoldemBetting.tla` (betting, streets, reopening, uncalled-excess
//! return, fold wins), `spec/HoldemPots.tla` (pot decomposition, odd
//! chips) and `spec/SettlementIntegration.tla` (settlement through the
//! ledger). The models already cover this behaviour — #40 landed and
//! checked them — so no model change was needed for this module; the code
//! follows the models action for action (see the model-to-code mapping in
//! `docs/rules/holdem.md` §6).
//!
//! The pure rules live in [`pots`] (decomposition) and [`showdown`]
//! (evaluation, show order, reveal / muck); this module is the
//! [`GameModule`] state machine over them, one hand at a time.
//!
//! # Scope notes
//!
//! * **Owner decision #161 is confirmed** (2026-11-29). The blind
//!   structure (fixed host-set blinds, no escalation), the dead-button
//!   rule, and the standard TDA raise sizing are implemented here exactly
//!   as pinned in `docs/rules/holdem.md` and the merged models. Their
//!   code lives in [`Config`] / [`Holdem::deal_with_button`], the run
//!   layer's button advance (this module deals one hand for an explicit
//!   button and refuses a dead button; see
//!   [`Error::DeadButtonUnsupported`]), and [`State::may_raise`] /
//!   [`Holdem::legal_options`].
//! * **Visibility / replay (#55) is still open.** This module implements
//!   the [`GameModule::card_visible`] hook #55 consumes (rule-authorized
//!   showdown reveals, folded and mucked hands hidden); the projections
//!   and replay machinery themselves belong to #55.
//! * **Verus pot proof (#79 acceptance) covers the payout split.**
//!   [`pots::credits`] splits each pot through the Verus-proved
//!   `dekki_ledger::split_pot` (`crates/ledger/src/verified/pots.rs`):
//!   total shares equal the pot amount and tied shares differ by at
//!   most one chip, by contract. Pot decomposition in [`pots`] remains
//!   a pure function with proptest checks of the model invariants (the
//!   proptest-only fallback from #46); proving the decomposition
//!   itself remains open on #79. Settlement executes inside this module's state
//!   (awards credited to stacks, escrow emptied); the ledger write-through
//!   belongs to the table / service layer.
//! * **Run-layer wiring.** The run layer (`dekki-table`, #64) deals
//!   through [`GameModule::deal_with_dealer`]: the hand's pinned
//!   starting stacks (the table's real chips, #288) and the flow's
//!   rotating dealer as the button, via [`Holdem::deal_with_button`].
//!   [`GameModule::deal`] and [`GameModule::deal_with_stacks`] remain
//!   the no-dealer conveniences (equal or given stacks, entropy-drawn
//!   button). What is still open is the proper dead-button advance
//!   (`docs/rules/holdem.md` §2.3) when seats bust or join: the flow
//!   rotates the dealer by seat number and carries no big-blind
//!   tracking, so a button seat holding no chips refuses
//!   ([`Error::DeadButtonUnsupported`]) for the leader to move the
//!   deal, instead of the module guessing the advance. Seat counts are
//!   2–10 in a hand; the host configures tables at 6, 9 or 10 seats
//!   (`docs/rules/holdem.md` §1).

pub mod pots;
pub mod showdown;

use dekki_holdem_eval::HandRank;
use dekki_rules_core::{
    Card, CardError, Dealt, Entropy, GameModule, HandCards, Seat, Transition, Viewer, Zone,
    uniform_below,
};
use pots::{Pot, PotsError};
use showdown::evaluate_showdown;

/// Maximum seats in a Hold'em hand.
pub const MAX_SEATS: usize = 10;

/// A list length, occurrence count, or list index as the `u64`
/// the Verus-proved predicates in `dekki_ledger` take (#79),
/// saturating at `u64::MAX` instead of wrapping: a count too
/// large for `u64` is still at least one, so every `>= 1`
/// membership predicate and every exact-count refusal keeps its
/// answer, and a winner index that large is past every
/// remainder, so it earns no odd chip.
pub(crate) fn count_u64(count: usize) -> u64 {
    u64::try_from(count).unwrap_or(u64::MAX)
}

/// A seat number, seat count, or seat distance from a
/// Verus-proved `dekki_ledger` helper, a seat index, or a
/// drawn button as the `u8` seats are stored in (#79),
/// saturating at `u8::MAX` instead of truncating: the
/// proved results and the deal-path seats already fit (a
/// capped count is at most `MAX_SEATS`, a clockwise
/// successor and an odd-chip distance lie within the seat
/// count, eligible indices are below the validated seat
/// count, and a drawn button is below it too), so this is
/// exact there, and a value too large for `u8` stays past
/// every real seat rather than wrapping onto one.
pub(crate) fn seat_u8(seat: u64) -> u8 {
    // The cap is the Verus-proved `capped_seat_value`
    // (#79): exact at or below the `u8` ceiling, and
    // saturating at it above, so the conversion below
    // always fits and never wraps onto a real seat.
    u8::try_from(dekki_ledger::capped_seat_value(seat)).unwrap_or(u8::MAX)
}

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_game_holdem::crate_name(), "dekki-game-holdem");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-game-holdem"
}

/// The module: a unit struct; all state lives in [`State`] and
/// [`HandCards`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Holdem;

/// Variant options chosen with the game run.
///
/// The blinds follow the confirmed #161 structure (fixed host-set
/// blinds, no automatic escalation in MVP); they are parameters here, not
/// inventions — the host sets them per game run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Config {
    /// Small blind in chips, set by the host (#161).
    pub small_blind: u64,
    /// Big blind in chips, set by the host (#161).
    pub big_blind: u64,
    /// Per-seat stack for a hand dealt through [`GameModule::deal`]
    /// (equal stacks). The run layer passes real per-seat stacks via
    /// [`Holdem::deal_with_button`].
    pub starting_stack: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            small_blind: 1,
            big_blind: 2,
            starting_stack: 100,
        }
    }
}

impl Config {
    /// Check the config before dealing.
    ///
    /// # Errors
    ///
    /// The blinds break `0 < small_blind <= big_blind`, or the starting
    /// stack is zero.
    pub const fn validate(self) -> Result<(), Error> {
        // Dealable blinds are the Verus-proved
        // `blinds_are_valid` (#79): exactly
        // `0 < small_blind <= big_blind`, the ordering
        // `blind_raise_consistent` assumes once dealt.
        // A dealable starting stack is the Verus-proved
        // `starting_stack_is_valid` (#79): at least one
        // chip per seat, so the blinds can be posted.
        // Both halves together are the Verus-proved
        // `config_is_valid` (#79): the config validates
        // only when the blinds and the starting stack
        // are both valid, and never otherwise. The
        // blinds error still reports first, so a config
        // failing both halves keeps the existing error
        // precedence. The inner precedence
        // selection is likewise Verus-proved
        // (#79): the invalid-blinds refusal
        // `config_invalid_blinds_refusal_is_chosen`
        // heads it, chosen exactly when the
        // blinds are not valid, and the
        // invalid-starting-stack refusal
        // `invalid_starting_stack_refusal_is_chosen`
        // follows, chosen exactly for valid
        // blinds with an invalid starting
        // stack. In their branches the earlier
        // half is fixed by the refusal above
        // and cannot reject there, so each
        // later half decides its branch; the
        // predicates name and prove the
        // combined decisions while error
        // precedence is preserved. The final
        // `else` keeps the
        // invalid-starting-stack refusal as
        // the safe fallback for any shape the
        // outer gate rejects that no earlier
        // branch names; the proved gates make
        // it unreachable, which the debug
        // assertion there pins.
        let blinds_ok = dekki_ledger::blinds_are_valid(self.small_blind, self.big_blind);
        let starting_stack_ok = dekki_ledger::starting_stack_is_valid(self.starting_stack);
        // The outer refusal decision itself is the
        // Verus-proved `config_refusal_is_chosen`
        // (#79): chosen exactly when the config is
        // not valid, and never otherwise. The absent
        // config-refusal branch is likewise the
        // Verus-proved
        // `config_refusal_absent_is_chosen` (#79):
        // chosen exactly when the config is valid,
        // and never otherwise, so validation
        // succeeding below keys on the proved
        // predicate rather than the bare fallthrough
        // after the refusal branch. In its `else if`
        // the valid half is therefore always true —
        // determined by the refusal branch above it —
        // so no other combination reaches it; it is
        // kept as the proved, named decision, and
        // the trailing `else` is unreachable and
        // likewise succeeds defensively.
        let config_valid = dekki_ledger::config_is_valid(blinds_ok, starting_stack_ok);
        if dekki_ledger::config_refusal_is_chosen(config_valid) {
            return Err(
                if dekki_ledger::config_invalid_blinds_refusal_is_chosen(blinds_ok) {
                    Error::InvalidBlinds
                } else if dekki_ledger::invalid_starting_stack_refusal_is_chosen(
                    blinds_ok,
                    starting_stack_ok,
                ) {
                    Error::InvalidStartingStack
                } else {
                    debug_assert!(false, "config refusal fell through");
                    Error::InvalidStartingStack
                },
            );
        } else if dekki_ledger::config_refusal_absent_is_chosen(config_valid) {
            // Valid config: validation succeeds below.
        } else {
            // Unreachable: the refusal branch above
            // determines the valid half true here.
            debug_assert!(false, "config refusal branch choice fell through");
        }
        Ok(())
    }
}

/// A betting street.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Street {
    /// Blinds, hole cards, preflop betting.
    Preflop,
    /// Burn 1, deal 3 to the board.
    Flop,
    /// Burn 1, deal 1 to the board.
    Turn,
    /// Burn 1, deal 1 to the board.
    River,
}

/// Which part of a hand the state machine is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Phase {
    /// A betting street is in progress.
    Betting,
    /// The hand is over: fold win or showdown.
    Complete,
}

/// What a completed hand settled to.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Outcome {
    /// All opponents folded: the sole remaining contender takes the pot.
    /// No hole cards are revealed.
    FoldWin {
        /// The sole remaining contender.
        winner: Seat,
        /// Chips awarded (the whole pot after the uncalled-excess return).
        amount: u64,
    },
    /// The hand went to showdown.
    Showdown(Showdown),
}

/// Showdown details, stored on the completed state for views and replays.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Showdown {
    /// Main and side pots, in contribution order.
    pub pots: Vec<Pot>,
    /// Credits per seat: `(seat, chips)`, seats ascending, zero-credit
    /// seats omitted.
    pub awards: Vec<(Seat, u64)>,
    /// Contenders in show order.
    pub order: Vec<Seat>,
    /// Contenders whose hole cards are revealed.
    pub shown: Vec<Seat>,
    /// Contenders whose hole cards stay hidden (mucked).
    pub mucked: Vec<Seat>,
    /// Best hand per contender, in show order (same order as `order`).
    pub ranks: Vec<(Seat, HandRank)>,
}

/// Per-hand game state. Cards live in [`HandCards`].
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    /// The variant options pinned for this hand.
    pub config: Config,
    /// Seats in this hand, `2..=10`.
    pub seat_count: u8,
    /// The button seat for this hand.
    pub button: Seat,
    /// The current betting street.
    pub street: Street,
    /// Betting or complete.
    pub phase: Phase,
    /// Chips behind per seat: `stacks[i]` is seat `i + 1`'s stack.
    pub stacks: [u64; MAX_SEATS],
    /// Cumulative commitment on the current street per seat.
    pub street_bet: [u64; MAX_SEATS],
    /// Cumulative hand contribution (escrow) per seat.
    pub contribution: [u64; MAX_SEATS],
    /// Seats that folded.
    pub folded: [bool; MAX_SEATS],
    /// Highest `street_bet` on the current street.
    pub current_bet: u64,
    /// Size of the last full bet or raise; `big_blind` at the start of
    /// every street.
    pub last_full_raise: u64,
    /// `street_bet` level at which each seat last voluntarily acted on
    /// the current street, or `None` if it has not yet acted (posting a
    /// blind does not count).
    pub last_acted_bet: [Option<u64>; MAX_SEATS],
    /// Seat that made the last bet or raise on the current street, if any.
    pub last_aggressor: Option<Seat>,
    /// Seat that made the last bet or raise on the river, if any (drives
    /// showdown order). Survives the river street close so showdown can
    /// read it; reset when the next street starts, and at every deal.
    pub river_aggressor: Option<Seat>,
    /// The seat whose action the hand waits for, or `None` while a street
    /// is closing or the hand is complete.
    pub turn: Option<Seat>,
    /// How the hand ended, once complete.
    pub outcome: Option<Outcome>,
    /// Initial sum of stacks, for the conservation invariant: at every
    /// step, `sum(stacks) + sum(contribution) == issued`.
    pub issued: u64,
}

impl State {
    /// Array index for `seat`: the Verus-proved
    /// `seat_index_from_number` (#79), one below the
    /// one-based seat number, so seat 1 is index 0.
    /// Seats in a hand are within the validated seat
    /// count, where this is exact; seat zero maps past
    /// every per-seat array instead of wrapping onto a
    /// real seat.
    fn idx(seat: Seat) -> usize {
        usize::try_from(dekki_ledger::seat_index_from_number(u64::from(seat.0)))
            .unwrap_or(usize::MAX)
    }

    /// Effective seat count for indexing the per-seat arrays: the
    /// engine only deals `2..=MAX_SEATS`, but `State` is public and
    /// deserializable, so a restored or hand-built state may carry a
    /// larger `seat_count`. Capping keeps every helper inside the
    /// fixed-size arrays instead of panicking past them.
    fn seats(&self) -> u8 {
        // The cap is the Verus-proved `capped_seat_count`
        // (#79): the effective count never exceeds the
        // per-seat array capacity, and a count within
        // capacity passes through unchanged.
        seat_u8(dekki_ledger::capped_seat_count(
            u64::from(self.seat_count),
            count_u64(MAX_SEATS),
        ))
    }

    /// Seats that have not folded.
    #[must_use]
    pub fn contenders(&self) -> Vec<Seat> {
        // Each seat's membership is the Verus-proved
        // `seat_is_contender` (#79): the per-seat half of the
        // model's `Contenders` (`spec/HoldemBetting.tla`) — a seat
        // that has not folded, all-in seats included.
        (1..=self.seats())
            .map(Seat)
            .filter(|seat| dekki_ledger::seat_is_contender(self.folded[Self::idx(*seat)]))
            .collect()
    }

    /// Contenders that still hold chips (model `CanAct`).
    #[must_use]
    pub fn can_act(&self) -> Vec<Seat> {
        // Each seat's membership is the Verus-proved `seat_can_act`
        // (#79): the per-seat half of the model's `CanAct`
        // (`spec/HoldemBetting.tla`) — not folded and holding chips.
        (1..=self.seats())
            .map(Seat)
            .filter(|seat| {
                let i = Self::idx(*seat);
                dekki_ledger::seat_can_act(self.folded[i], self.stacks[i])
            })
            .collect()
    }

    /// Seats that still need to act on the current street (model
    /// `NeedsAction`): when at most one contender holds chips, only a
    /// seat that still owes chips to match `current_bet`; otherwise every
    /// contender with chips that has not yet acted or still owes chips.
    #[must_use]
    pub fn needs_action(&self) -> Vec<Seat> {
        // Each seat's membership is the Verus-proved
        // `seat_needs_action` (#79): the per-seat half of the
        // model's `NeedsAction` (`spec/HoldemBetting.tla`),
        // including the at-most-one-contender-with-chips case.
        let can_act_count = count_u64(self.can_act().len());
        (1..=self.seats())
            .map(Seat)
            .filter(|seat| {
                let i = Self::idx(*seat);
                dekki_ledger::seat_needs_action(
                    self.folded[i],
                    self.stacks[i],
                    self.street_bet[i],
                    self.current_bet,
                    self.last_acted_bet[i],
                    can_act_count,
                )
            })
            .collect()
    }

    /// Whether the current street is ready to close (model
    /// `StreetReadyToClose`): one contender left, or nobody needs to act.
    #[must_use]
    pub fn street_ready(&self) -> bool {
        // The close decision is the Verus-proved
        // `street_ready_to_close` (#79): the model's
        // `StreetReadyToClose` (`spec/HoldemBetting.tla`) over the
        // contender and needs-action cardinalities.
        let contender_count = count_u64(self.contenders().len());
        let needs_action_count = count_u64(self.needs_action().len());
        dekki_ledger::street_ready_to_close(contender_count, needs_action_count)
    }

    /// Whether `seat` (assumed in `1..=seats()`) can be the live turn:
    /// it needs to act and at least two contenders remain, so the
    /// street is not already ready to close. Engine states always
    /// satisfy this for their turn seat; a restored or hand-built
    /// state may name a folded, all-in, or already-acted seat, or the
    /// sole contender, none of which may act again. The same states
    /// may also break the betting invariant
    /// `current_bet == max(street_bet)` (the deal sets it from the
    /// blinds, a wager sets both together, a street close resets
    /// both): below the highest street bet the turn seat could check
    /// against chips already wagered above it, and above every
    /// street bet seats would call chips nobody wagered, so such a
    /// street admits no action at all. The same states may break the
    /// escrow invariant `contribution >= street_bet` for a seated
    /// seat (every chip wagered on the street is already in that
    /// seat's cumulative contribution): acting on such a street would
    /// close or settle from escrow missing chips already wagered, so
    /// it also admits no action. The same states may carry an
    /// `outcome` while still betting (the engine sets an outcome only
    /// together with `Phase::Complete` at settlement): acting would
    /// continue, and eventually re-settle, a hand already recorded as
    /// settled, so that admits no action either. The same states may
    /// break chip conservation (model `ChipConservation`, documented
    /// on `issued`): `sum(stacks) + sum(contribution) == issued` at
    /// every step, so a state with minted or burned chips — including
    /// chips parked on an unseated seat, or sums that overflow —
    /// admits no action either, lest chips no one was issued be
    /// wagered and settled into stacks. The same states may carry a
    /// `last_full_raise` below the big blind (model `TypeOK`:
    /// `lastFullRaise >= BigBlind`; the deal and every street close
    /// set it to the big blind and a full raise only grows it):
    /// acting would offer a minimum wager below a full raise, count
    /// a sub-big-blind raise as full, and reopen raising for seats
    /// that already acted, so that admits no action either. The same
    /// states may pin blinds no deal would accept (`Config::validate`
    /// enforces `0 < small_blind <= big_blind` only at deal time):
    /// zero blinds pass the `last_full_raise >= big_blind` check
    /// above and the next street close resets `last_full_raise` to
    /// the zero big blind, collapsing the minimum bet/raise to
    /// zero, so invalid pinned blinds admit no action either. The
    /// same states may carry a button off the table (model `TypeOK`
    /// in HoldemPots and SettlementIntegration: `button \in Seats`;
    /// the deal enforces it): the button anchors the odd-chip and
    /// showdown orders and the first postflop actor, and pot
    /// decomposition refuses an unseated button, so such a hand
    /// could keep betting into a pot it could not settle and admits
    /// no action either. Only the range is checked: a button that
    /// folded or went all-in during the hand is a legitimate engine
    /// state. The same states may carry a `last_acted_bet` marker
    /// that differs from the seat's own `street_bet`: every action
    /// writer sets the marker to that seat's street total at action
    /// time (or to the wager target that becomes its street bet),
    /// and `street_bet` only grows through that seat's own wager —
    /// which rewrites the marker — until both reset together at
    /// street close, so a `Some` marker always equals the street
    /// bet. Above it, `may_raise` would compute reopening from the
    /// inflated level, wrongly denying a raise the reopening rules
    /// allow, and `needs_action` would treat the seat as already
    /// acted; below it, `may_raise` would compute reopening from
    /// the deflated level, wrongly granting a raise after a short
    /// all-in raise. Either way the marker admits no action. The
    /// same states may carry a
    /// `last_full_raise` above every size the engine can leave
    /// behind: the deal and every street close set it to the big
    /// blind, and a full raise sets it to `target - current_bet`
    /// while `current_bet` becomes `target`, so it never exceeds
    /// `max(big_blind, current_bet)` (the big-blind term covers a
    /// short all-in big blind and a fresh street, where it sits
    /// above `current_bet`). An inflated size would raise the
    /// minimum wager above the legal full raise and make
    /// `may_raise` compute reopening against a raise nobody made,
    /// wrongly denying raises the reopening rules allow, so that
    /// admits no action either. The same states may park chips on a
    /// seat past the seat count (the deal zeroes every per-seat
    /// array past it and actions only touch seated seats):
    /// conservation counts those arrays, so unseated chips with a
    /// matching inflated `issued` pass it, while fold-win settlement
    /// sums all contribution — the winner would collect escrow no
    /// seated player posted — and showdown decomposes only seated
    /// contributions before zeroing the rest, burning unseated
    /// escrow and stranding an unseated stack, so chips on an
    /// unseated seat admit no action either. The same states may
    /// carry preflop escrow above the street bet: the deal zeroes
    /// both arrays and every preflop chip moves through
    /// `move_to_pot`, which increments `contribution` and
    /// `street_bet` together (blinds included), so the two are
    /// equal for every seated seat while preflop betting runs —
    /// there is no earlier street whose escrow could explain a
    /// difference. Phantom preflop escrow with a matching inflated
    /// `issued` passes conservation and the existing
    /// `contribution >= street_bet` check, while settlement
    /// sums contribution, so the winner would collect chips no one
    /// wagered on any street; that admits no action either. Only
    /// preflop is checked: once a street closes, contribution
    /// legitimately sits above the reset street bet. The same states
    /// may name an aggressor no wager produced: `apply_wager` is the
    /// only writer of `last_aggressor` and `river_aggressor`, setting
    /// them to the wagering seat with its `street_bet` and
    /// `last_acted_bet` marker at the new `current_bet`, while the
    /// deal and every street close reset `last_aggressor` and
    /// `river_aggressor` is set only by a river wager and cleared
    /// before any later street starts. So during betting the river
    /// aggressor is `None` before the river and equals the last
    /// aggressor on it, a named aggressor is a seated non-folded seat
    /// matched at a positive `current_bet` (it cannot have folded
    /// since: folding needs a higher bet, and the raise that made it
    /// would have replaced the aggressor), and a postflop
    /// `current_bet` above zero implies someone wagered — preflop
    /// blinds are the exception, posted with no aggressor. A bogus
    /// river aggressor would start showdown order — hence which hole
    /// cards are shown or mucked — at a seat that never bet, so an
    /// aggressor that does not match the betting admits no action
    /// either. The same states may carry postflop chips wagered on
    /// the street with no `last_acted_bet` marker: street close
    /// resets `street_bet` and the markers together, and every
    /// postflop chip moves through an action writer that sets the
    /// marker (wager target, call, fold, all-in call) — the blinds,
    /// the only markerless chips, are preflop-only — so postflop a
    /// positive `street_bet` implies a `Some` marker. A markerless
    /// postflop contributor would be counted by `needs_action` as
    /// still to act and get a second action on the street after
    /// already matching the bet, so that admits no action either.
    /// Only postflop is checked: preflop blinds legitimately sit
    /// markerless until their seat acts. The same states may name an
    /// aggressor below the big blind who still holds chips:
    /// `check_wager` admits a wager below the minimum full size
    /// (`current_bet + last_full_raise`, with `last_full_raise` at
    /// least the big blind) only as an all-in, so an aggressor at a
    /// `current_bet` below the big blind wagered its whole stack, and
    /// no chips return to it until street close resets the aggressor.
    /// Acting against a sub-big-blind bet from an aggressor with chips
    /// behind would settle a bet size the engine cannot produce, so
    /// that admits no action either.
    fn is_live_turn(&self, seat: Seat) -> bool {
        let i = Self::idx(seat);
        // Live betting is checked by the Verus-proved
        // `betting_is_live` (#79): the model's active outcome
        // with at least two contenders (`spec/HoldemBetting.tla`)
        // — a recorded outcome or a sole contender means the
        // hand is already decided. The turn seat itself is
        // checked by the Verus-proved `seat_can_act` (#79): the
        // model's `CanAct` membership, not folded and holding
        // chips. The pinned blinds and raise size are checked
        // by the Verus-proved `blind_raise_consistent` (#79):
        // the model's `SmallBlind`/`BigBlind`/`lastFullRaise`
        // invariant (`spec/HoldemBetting.tla`) — positive
        // ordered blinds, and the last full raise between the
        // big blind and `max(big_blind, current_bet)`. The
        // button's seat membership is the Verus-proved
        // `is_seated` (#79): the model's `button \in Seats`
        // (`spec/HoldemPots.tla`), which pot decomposition
        // already refuses to settle without.
        // Both halves together are the Verus-proved
        // `betting_turn_is_live` (#79): the live turn
        // proceeds only when betting is live and the turn
        // seat can act, and either failing refuses it.
        // That with the seated button is the Verus-proved
        // `live_turn_is_admissible` (#79): the turn is
        // admissible only when it is live and the button
        // is seated, and either failing refuses it.
        // That with the consistent blinds and raise size
        // is the Verus-proved `live_turn_is_consistent`
        // (#79): the turn is consistent only when it is
        // admissible and the blind/raise check passes,
        // and either failing refuses it.
        // The current bet is checked by the Verus-proved
        // `current_bet_consistent` (#79): the model's
        // `currentBet` invariant (`spec/HoldemBetting.tla`) —
        // the current bet is the highest street bet on the
        // street. That with the consistent turn is the
        // Verus-proved `live_turn_bet_is_consistent`
        // (#79): the turn's bet is consistent only when
        // the turn is consistent and the current-bet
        // check passes, and either failing refuses it.
        // Each seat's contribution is checked by the
        // Verus-proved `contribution_consistent` (#79): the
        // model's `contribution`/`streetBet` invariant
        // (`spec/HoldemBetting.tla`) — the contribution covers
        // the street bet, and preflop the two are equal.
        // That with the bet-consistent turn is the
        // Verus-proved
        // `live_turn_contributions_are_consistent` (#79):
        // the turn's contributions are consistent only
        // when the bet-consistent turn and every seat's
        // contribution check pass, and either failing
        // refuses it.
        // Each seat's marker is checked by the Verus-proved
        // `last_acted_marker_consistent` (#79): the model's
        // `lastActedBet` invariant (`spec/HoldemBetting.tla`) — a
        // present marker equals the seat's street bet, and a
        // missing marker only preflop (blinds) or with nothing
        // wagered this street.
        // That with the contributions-consistent turn is
        // the Verus-proved
        // `live_turn_markers_are_consistent` (#79): the
        // turn's markers are consistent only when the
        // contributions-consistent turn and every seat's
        // marker check pass, and either failing refuses it.
        // Each seat past the count is checked by the
        // Verus-proved `unseated_seat_is_empty` (#79): the
        // deal zeroes every per-seat array past the seat
        // count and actions only touch seated seats, so an
        // unseated seat holds no stack, street bet, or
        // contribution. That with the markers-consistent
        // turn is the Verus-proved
        // `live_turn_unseated_are_consistent` (#79): the
        // turn's unseated seats are consistent only when
        // the markers-consistent turn and every unseated
        // seat's emptiness check pass, and either failing
        // refuses it. That with both aggressor invariants
        // below is the Verus-proved
        // `live_turn_aggressors_are_consistent` (#79):
        // the turn's aggressors are consistent only when
        // the unseated-consistent turn and the aggressor
        // checks pass, and either failing refuses it.
        let contender_count = count_u64(self.contenders().len());
        let highest = (1..=self.seats())
            .map(|n| self.street_bet[Self::idx(Seat(n))])
            .max()
            .unwrap_or(0);
        let contributions_ok = (1..=self.seats()).all(|n| {
            let j = Self::idx(Seat(n));
            dekki_ledger::contribution_consistent(
                self.contribution[j],
                self.street_bet[j],
                dekki_ledger::street_is_preflop(self.street == Street::Preflop),
            )
        });
        let markers_ok = (1..=self.seats()).all(|n| {
            let j = Self::idx(Seat(n));
            dekki_ledger::last_acted_marker_consistent(
                self.last_acted_bet[j],
                self.street_bet[j],
                dekki_ledger::street_is_preflop(self.street == Street::Preflop),
            )
        });
        let unseated_ok = (usize::from(self.seats())..MAX_SEATS).all(|j| {
            dekki_ledger::unseated_seat_is_empty(
                self.stacks[j],
                self.street_bet[j],
                self.contribution[j],
            )
        });
        let turn_unseated_consistent = dekki_ledger::live_turn_unseated_are_consistent(
            dekki_ledger::live_turn_markers_are_consistent(
                dekki_ledger::live_turn_contributions_are_consistent(
                    dekki_ledger::live_turn_bet_is_consistent(
                        dekki_ledger::live_turn_is_consistent(
                            dekki_ledger::live_turn_is_admissible(
                                dekki_ledger::betting_turn_is_live(
                                    dekki_ledger::betting_is_live(
                                        self.outcome.is_some(),
                                        contender_count,
                                    ),
                                    dekki_ledger::seat_can_act(self.folded[i], self.stacks[i]),
                                ),
                                dekki_ledger::is_seated(
                                    u64::from(self.button.0),
                                    u64::from(self.seats()),
                                ),
                            ),
                            dekki_ledger::blind_raise_consistent(
                                self.config.small_blind,
                                self.config.big_blind,
                                self.last_full_raise,
                                self.current_bet,
                            ),
                        ),
                        dekki_ledger::current_bet_consistent(self.current_bet, highest),
                    ),
                    contributions_ok,
                ),
                markers_ok,
            ),
            unseated_ok,
        );
        // The river aggressor is checked by the Verus-proved
        // `river_aggressor_consistent` (#79): `apply_wager` is
        // the only writer of either aggressor, setting both on
        // a river wager and only the last aggressor earlier,
        // while the deal resets both and the river aggressor
        // is cleared before any later street starts — so on
        // the river the two agree and before it the river
        // aggressor is absent.
        let river_aggressor_ok = dekki_ledger::river_aggressor_consistent(
            self.street == Street::River,
            self.river_aggressor.map(|seat| u64::from(seat.0)),
            self.last_aggressor.map(|seat| u64::from(seat.0)),
        );
        // The last aggressor is checked by the Verus-proved
        // `aggressor_consistent` (#79): `apply_wager` is the
        // only writer, setting it to the wagering seat matched
        // at the new `current_bet` (all-in when below the big
        // blind), while the deal and every street close reset
        // it — so a named aggressor is seated, non-folded, and
        // matched at a positive bet, and an absent one only
        // preflop or at a zero bet. The per-seat values are
        // read only for a seated aggressor; the predicate
        // refuses an off-table seat on the range alone.
        let seated_aggressor = self.last_aggressor.filter(|aggressor| {
            dekki_ledger::is_seated(u64::from(aggressor.0), u64::from(self.seats()))
        });
        let aggressor_ok = dekki_ledger::aggressor_consistent(
            dekki_ledger::street_is_preflop(self.street == Street::Preflop),
            self.last_aggressor.map(|seat| u64::from(seat.0)),
            u64::from(self.seats()),
            seated_aggressor.is_some_and(|aggressor| self.folded[Self::idx(aggressor)]),
            self.current_bet,
            seated_aggressor.map_or(0, |aggressor| self.street_bet[Self::idx(aggressor)]),
            seated_aggressor.and_then(|aggressor| self.last_acted_bet[Self::idx(aggressor)]),
            self.config.big_blind,
            seated_aggressor.map_or(0, |aggressor| self.stacks[Self::idx(aggressor)]),
        );
        // Both aggressor invariants together are the
        // Verus-proved `aggressors_are_consistent` (#79):
        // the live turn proceeds only when the
        // river-aggressor and last-aggressor checks both
        // pass, and either failing refuses the state.
        // That with the unseated-consistent turn above is
        // the Verus-proved
        // `live_turn_aggressors_are_consistent` (#79):
        // the turn's aggressors are consistent only when
        // the unseated-consistent turn and the aggressor
        // checks pass, and either failing refuses it.
        // That with chip conservation below is the
        // Verus-proved `live_turn_chips_are_consistent`
        // (#79): the turn's chips are consistent only
        // when the aggressor-consistent turn and the
        // conservation check pass, and either failing
        // refuses it. That with the needs-action check
        // below is the Verus-proved
        // `live_turn_action_is_consistent` (#79): the
        // turn's action is consistent only when the
        // chip-consistent turn and the needs-action
        // check pass, and either failing refuses it.
        let turn_aggressors_consistent = dekki_ledger::live_turn_aggressors_are_consistent(
            turn_unseated_consistent,
            dekki_ledger::aggressors_are_consistent(river_aggressor_ok, aggressor_ok),
        );
        // Chip conservation is checked by the Verus-proved
        // `chips_conserved` (#79): the model's `LC!Conserved`
        // invariant (`spec/LedgerCore.tla`, via
        // `spec/HoldemBetting.tla`) — the checked sum of stacks
        // and contributions equals the issued total, and an
        // overflowing sum is never conserved. The sum itself is
        // accumulated through the Verus-proved
        // `conserved_total_after_chips` (#79): each step adds
        // exactly one stack or contribution amount, exact
        // within the chips issued at the deal and refused for a
        // restored state whose amounts sum past `u64`, so a
        // non-conserved state cannot wrap into looking
        // conserved. That with the aggressor-consistent
        // turn above is the Verus-proved
        // `live_turn_chips_are_consistent` (#79).
        let checked_total = self
            .stacks
            .iter()
            .chain(self.contribution.iter())
            .try_fold(0u64, |sum, &chips| {
                dekki_ledger::conserved_total_after_chips(sum, chips)
            });
        let turn_chips_consistent = dekki_ledger::live_turn_chips_are_consistent(
            turn_aggressors_consistent,
            dekki_ledger::chips_conserved(checked_total, self.issued),
        );
        // The same Verus-proved `seat_needs_action` (#79) that
        // `needs_action` filters by: the guards above already
        // refused a folded or all-in turn seat, so this is exactly
        // the model's `NeedsAction` membership for it. That with
        // the chip-consistent turn above is the Verus-proved
        // `live_turn_action_is_consistent` (#79): the turn's
        // action is consistent only when the chip-consistent
        // turn and the needs-action check pass, and either
        // failing refuses it.
        let can_act_count = count_u64(self.can_act().len());
        dekki_ledger::live_turn_action_is_consistent(
            turn_chips_consistent,
            dekki_ledger::seat_needs_action(
                self.folded[i],
                self.stacks[i],
                self.street_bet[i],
                self.current_bet,
                self.last_acted_bet[i],
                can_act_count,
            ),
        )
    }

    /// Whether `seat` may bet or raise (model `MayRaise`, standard TDA
    /// per-player reopening, confirmed in #161): it has not
    /// yet voluntarily acted on this street, or `current_bet` has risen
    /// by at least `last_full_raise` since it last acted.
    #[must_use]
    pub fn may_raise(&self, seat: Seat) -> bool {
        // Seat membership is the Verus-proved
        // `is_seated` (#79). The reopening decision
        // is the Verus-proved `may_raise_after`
        // (#79): the model's `MayRaise`. Both
        // together are the Verus-proved
        // `may_raise_is_admissible` (#79): a seat
        // may raise only when it is seated and
        // action has reopened for it, and an
        // unseated seat or one for whom action has
        // not reopened may not. The reopening half
        // still short-circuits on the seated half,
        // so an unseated seat never indexes
        // per-seat state. That gating is itself
        // the Verus-proved
        // `may_raise_reopening_scan_is_chosen`
        // (#79): chosen exactly when the seat is
        // seated, and never otherwise, so the
        // reopening half below is computed only
        // for a seated seat, keying on the proved
        // predicate rather than the bare seated
        // half, whose exact value it is.
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(self.seats()));
        dekki_ledger::may_raise_is_admissible(
            seated,
            dekki_ledger::may_raise_reopening_scan_is_chosen(seated)
                && dekki_ledger::may_raise_after(
                    self.last_acted_bet[Self::idx(seat)],
                    self.current_bet,
                    self.last_full_raise,
                ),
        )
    }

    /// Any uncalled excess on the current street (model `UncalledInfo`):
    /// a single seat strictly above every other seat's `street_bet`
    /// holds the difference above the second-highest `street_bet`.
    #[must_use]
    pub fn uncalled_excess(&self) -> Option<(Seat, u64)> {
        let mut top: u64 = 0;
        let mut top_seat: Option<Seat> = None;
        let mut tied = false;
        let mut second: u64 = 0;
        for seat in (1..=self.seats()).map(Seat) {
            let bet = self.street_bet[Self::idx(seat)];
            // Each seat folds in through the Verus-proved
            // `uncalled_scan_step` (#79): the scan half of the
            // model's `UncalledInfo` — a bet above the running
            // top takes it outright and demotes the old top to
            // second, a matching bet ties the top, and a bet
            // below it only raises the second-highest.
            let (new_top, new_second, new_tied, is_new_top) =
                dekki_ledger::uncalled_scan_step(top, second, tied, bet);
            top = new_top;
            second = new_second;
            tied = new_tied;
            // The top-seat update decision itself is the
            // Verus-proved `top_seat_update_is_chosen`
            // (#79): chosen exactly when this seat's bet
            // is a new top, and never otherwise, so
            // recording the top seat keys on the proved
            // predicate rather than the bare `is_new_top`
            // flag, and a bet that is not a new top
            // leaves the recorded top seat exactly as
            // before. The absent top-seat update
            // branch is likewise the Verus-proved
            // `top_seat_update_absent_is_chosen`
            // (#79): chosen exactly when this seat's
            // bet is not a new top, and never
            // otherwise, so leaving the recorded top
            // seat unchanged keys on the proved
            // predicate rather than the bare
            // fallthrough after the top-seat update
            // branch. In its `else if` the new-top
            // half is therefore always false —
            // determined by the top-seat update
            // branch above it — so no other
            // combination reaches it; it is kept as
            // the proved, named decision, and the
            // trailing `else` is unreachable and
            // leaves the recorded top seat unchanged
            // defensively.
            if dekki_ledger::top_seat_update_is_chosen(is_new_top) {
                top_seat = Some(seat);
            } else if dekki_ledger::top_seat_update_absent_is_chosen(is_new_top) {
                // Not a new top: recorded top seat left unchanged.
            } else {
                // Unreachable: the top-seat update branch above
                // determines the new-top half false here.
                debug_assert!(
                    false,
                    "top-seat update branch choice fell through: \
                     is_new_top={is_new_top}"
                );
            }
        }
        // The return decision is the Verus-proved
        // `uncalled_excess_amount` (#79): the model's
        // `UncalledInfo` hasExcess/excess.
        top_seat.and_then(|seat| {
            dekki_ledger::uncalled_excess_amount(top, second, tied).map(|excess| (seat, excess))
        })
    }

    /// The next seat clockwise from `seat` (wrapping within the hand).
    fn next_clockwise(&self, seat: Seat) -> Seat {
        // The successor is the Verus-proved `next_clockwise_seat`
        // (#79): the model's `NextCW`, wrapping from the last seat
        // to seat 1 and staying seated.
        Seat(seat_u8(dekki_ledger::next_clockwise_seat(
            u64::from(seat.0),
            u64::from(self.seats()),
        )))
    }

    /// The first seat clockwise from `start` (inclusive) among
    /// `candidates`.
    fn first_clockwise_from(&self, start: Seat, candidates: &[Seat]) -> Option<Seat> {
        let mut seat = start;
        for _ in 0..self.seats() {
            // Candidate membership is the Verus-proved
            // `seat_is_candidate` (#79): the clockwise
            // search for the next turn stops only at a
            // seat listed among the candidates (the
            // needs-action seats), so a folded, all-in,
            // or already-matched seat is never given
            // the turn. The candidate-seat return
            // branch itself is likewise the
            // Verus-proved
            // `candidate_seat_return_is_chosen` (#79):
            // chosen exactly when the seat is a
            // candidate, and never otherwise, so
            // returning this seat keys on the proved
            // predicate rather than the bare
            // candidate flag. The absent
            // candidate-seat-return branch is
            // likewise the Verus-proved
            // `candidate_seat_return_absent_is_chosen`
            // (#79): chosen exactly when the seat
            // is not a candidate, and never
            // otherwise, so advancing the search
            // below keys on the proved predicate
            // rather than the bare fallthrough
            // after the return branch. In its
            // `else if` the candidate half is
            // therefore always false — determined
            // by the return branch above it — so
            // no other combination reaches it; it
            // is kept as the proved, named
            // decision, and the trailing `else`
            // is unreachable and likewise advances
            // defensively.
            let is_candidate = dekki_ledger::seat_is_candidate(count_u64(
                candidates
                    .iter()
                    .filter(|&candidate| candidate == &seat)
                    .count(),
            ));
            if dekki_ledger::candidate_seat_return_is_chosen(is_candidate) {
                return Some(seat);
            } else if dekki_ledger::candidate_seat_return_absent_is_chosen(is_candidate) {
                // Non-candidate seat: the search
                // advances clockwise below.
            } else {
                // Unreachable: the return branch above
                // determines the candidate half false
                // here.
                debug_assert!(false, "candidate seat return branch choice fell through");
            }
            seat = self.next_clockwise(seat);
        }
        None
    }
}

/// The exact legal options for the turn seat, with the ranges the proto
/// view carries (`holdem.proto`: `CallOption`, `WagerOption`,
/// `AllInOption`). All amounts are cumulative street totals or additional
/// chips, in integral chips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LegalOptions {
    /// Check is free: `street_bet == current_bet`.
    pub check: bool,
    /// Additional chips to call, if the seat owes chips. An all-in call
    /// for less pays `min(stack, owed)`.
    pub call_amount: Option<u64>,
    /// Fold is legal exactly when a call is owed.
    pub fold: bool,
    /// `(min_target, max_target)` cumulative street totals for a bet or
    /// raise, if one is legal. `min_target` is the minimum full bet or
    /// raise, or the all-in total when only a short all-in raise is
    /// possible.
    pub wager: Option<(u64, u64)>,
    /// Cumulative street total for going all-in, if the seat can put
    /// chips in.
    pub all_in_total: Option<u64>,
}

/// A player command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Check: only when the seat has matched `current_bet`.
    Check,
    /// Call `current_bet` (all-in for less when short).
    Call,
    /// Bet or raise to the cumulative street total `0`.
    WagerTo(u64),
    /// Fold: only when the seat owes chips.
    Fold,
    /// Commit the whole remaining stack: an all-in call when the total
    /// does not exceed `current_bet`, otherwise an all-in bet or raise.
    AllIn,
}

/// A typed game event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A hand was dealt: `button` deals, blinds posted.
    Dealt {
        /// The button seat.
        button: Seat,
        /// The small-blind seat.
        small_blind: Seat,
        /// The big-blind seat.
        big_blind: Seat,
    },
    /// `seat` posted a blind of `amount` chips.
    BlindPosted {
        /// The seat posting.
        seat: Seat,
        /// Chips posted (the whole stack when short).
        amount: u64,
    },
    /// `seat` checked.
    Checked {
        /// The checking seat.
        seat: Seat,
    },
    /// `seat` called `amount` chips, reaching `street_total` on the
    /// street.
    Called {
        /// The calling seat.
        seat: Seat,
        /// Additional chips paid.
        amount: u64,
        /// Cumulative street commitment after the call.
        street_total: u64,
        /// The call put the seat all-in.
        all_in: bool,
    },
    /// `seat` bet or raised `amount` chips, reaching `street_total`.
    Wagered {
        /// The betting seat.
        seat: Seat,
        /// Additional chips paid.
        amount: u64,
        /// Cumulative street commitment after the wager.
        street_total: u64,
        /// The wager was a full bet or raise (not a short all-in).
        full_raise: bool,
        /// The wager put the seat all-in.
        all_in: bool,
    },
    /// `seat` folded.
    Folded {
        /// The folding seat.
        seat: Seat,
    },
    /// A street closed: the next street was dealt, the hand ran out, or
    /// the hand ended. `uncalled_return` is the excess returned to its
    /// owner at the close, if any.
    StreetClosed {
        /// The street that closed.
        street: Street,
        /// `(seat, chips)` returned, if any.
        uncalled_return: Option<(Seat, u64)>,
    },
    /// The board was dealt for `street` (burn + community cards).
    BoardDealt {
        /// The street dealt.
        street: Street,
    },
    /// The hand ended by fold win: `winner` takes `amount`.
    FoldWin {
        /// The sole remaining contender.
        winner: Seat,
        /// Chips awarded.
        amount: u64,
    },
    /// The hand went to showdown.
    Showdown {
        /// Main and side pots, in contribution order.
        pots: Vec<Pot>,
        /// Credits per seat: `(seat, chips)`.
        awards: Vec<(Seat, u64)>,
        /// Contenders whose hole cards are revealed.
        shown: Vec<Seat>,
        /// Contenders whose hole cards stay hidden (mucked).
        mucked: Vec<Seat>,
    },
}

/// Why a deal or an action was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// The blinds break `0 < small_blind <= big_blind`.
    #[error("blinds must satisfy 0 < small_blind <= big_blind")]
    InvalidBlinds,
    /// The starting stack is zero.
    #[error("the starting stack must be positive")]
    InvalidStartingStack,
    /// The seat count is outside `2..=10`.
    #[error("hold'em needs 2 to 10 seats")]
    WrongSeatCount,
    /// Fewer than two seats hold chips.
    #[error("at least two seats must hold chips")]
    TooFewPlayers,
    /// The stacks do not match the seats, or their sum overflows `u64`.
    #[error("bad starting stacks")]
    BadStacks,
    /// The button seat holds no chips. The inter-hand dead-button advance
    /// (which seat the button lands on when seats bust or leave) is the
    /// owner decision in #161; this module deals one hand for an explicit
    /// live button and refuses to guess the advance.
    #[error("the button seat holds no chips (dead-button advance is #161)")]
    DeadButtonUnsupported,
    /// The seat is not in this hand.
    #[error("seat {0:?} is not in this hand")]
    NotSeated(Seat),
    /// It is not this seat's turn.
    #[error("it is not {0:?}'s turn")]
    NotYourTurn(Seat),
    /// That action is not legal now.
    #[error("that action is not legal now")]
    IllegalAction,
    /// The hand is complete.
    #[error("the hand is complete")]
    HandComplete,
    /// Checked chip arithmetic overflowed.
    #[error("chip arithmetic overflowed")]
    Overflow,
    /// Pot decomposition failed.
    #[error("pot decomposition failed")]
    Pots(#[from] PotsError),
    /// Hand evaluation failed (unreachable: the engine only evaluates
    /// distinct cards).
    #[error("hand evaluation failed")]
    Eval(#[from] dekki_holdem_eval::EvalError),
    /// A card operation failed.
    #[error(transparent)]
    Card(#[from] CardError),
}

/// Next seat clockwise from `seat` among `1..=seat_count` that is in
/// `seats` (all seats are in `seats` at least once: `seat` itself when
/// eligible).
fn next_in(seat: Seat, seats: &[Seat], seat_count: u8) -> Seat {
    // Each step is the Verus-proved `next_clockwise_seat` (#79):
    // the model's `NextCW`, wrapping from the last seat to seat 1.
    let step = |seat: Seat| {
        Seat(seat_u8(dekki_ledger::next_clockwise_seat(
            u64::from(seat.0),
            u64::from(seat_count),
        )))
    };
    let mut next = step(seat);
    // Bounded: an eligible set with no seat in `1..=seat_count` is a
    // caller bug, and must fail loudly instead of cycling forever.
    for _ in 0..seat_count {
        // Listed-eligible membership is the Verus-proved
        // `seat_is_listed_eligible` (#79): only a seat
        // listed among the eligible seats may be picked
        // as the next eligible seat clockwise, so a seat
        // holding no chips is skipped exactly as the
        // inline membership check skipped it. The
        // listed-eligible seat return branch itself is
        // likewise the Verus-proved
        // `listed_eligible_seat_return_is_chosen` (#79):
        // chosen exactly when the seat is listed
        // eligible, and never otherwise, so returning
        // this seat keys on the proved predicate rather
        // than the bare listed-eligible flag. The absent
        // listed-eligible-seat-return branch is
        // likewise the Verus-proved
        // `listed_eligible_seat_return_absent_is_chosen`
        // (#79): chosen exactly when the seat is not
        // listed eligible, and never otherwise, so
        // advancing the search below keys on the proved
        // predicate rather than the bare fallthrough
        // after the return branch. In its `else if` the
        // listed-eligible half is therefore always
        // false — determined by the return branch above
        // it — so no other combination reaches it; it is
        // kept as the proved, named decision, and the
        // trailing `else` is unreachable and likewise
        // advances defensively.
        let is_listed_eligible = dekki_ledger::seat_is_listed_eligible(count_u64(
            seats.iter().filter(|&listed| listed == &next).count(),
        ));
        if dekki_ledger::listed_eligible_seat_return_is_chosen(is_listed_eligible) {
            return next;
        } else if dekki_ledger::listed_eligible_seat_return_absent_is_chosen(is_listed_eligible) {
            // Seat not listed eligible: the search
            // advances clockwise below.
        } else {
            // Unreachable: the return branch above
            // determines the listed-eligible half false
            // here.
            debug_assert!(
                false,
                "listed eligible seat return branch choice fell through"
            );
        }
        next = step(next);
    }
    panic!("blind_seats needs at least two eligible seats in 1..={seat_count}");
}

impl Holdem {
    /// The blind seats for a hand with `button` (`docs/rules/holdem.md`
    /// §2.2): heads-up the button posts the small blind and the other
    /// eligible seat posts the big blind; otherwise the small blind is the
    /// first eligible seat clockwise from the button and the big blind the
    /// next eligible seat clockwise after it. Seats with no chips are
    /// skipped. The caller guarantees `button` is eligible; the inter-hand
    /// advance that picks the next button is the #161 remainder (see
    /// [`Error::DeadButtonUnsupported`]).
    ///
    /// # Panics
    ///
    /// Fewer than two eligible seats, `button` not among them, or an
    /// eligible seat duplicated or outside `1..=seat_count`: a caller
    /// bug, refused loudly instead of cycling the table forever or
    /// returning an invalid blind seat.
    #[must_use]
    pub fn blind_seats(button: Seat, eligible: &[Seat], seat_count: u8) -> (Seat, Seat) {
        // The per-seat state arrays hold only MAX_SEATS seats, so a
        // larger seat count cannot make Seat(11+) a blind seat.
        // The cap is the Verus-proved `capped_seat_count` (#79).
        let seat_count = seat_u8(dekki_ledger::capped_seat_count(
            u64::from(seat_count),
            count_u64(MAX_SEATS),
        ));
        // Enough players is the Verus-proved
        // `has_enough_players` (#79): at least two eligible
        // seats, so the blinds have a pair to post them.
        // Button listing is the Verus-proved
        // `seat_is_listed_eligible` (#79): the button must
        // be listed among the eligible seats, so a seat
        // holding no chips can never hold the button.
        // Both together are the Verus-proved
        // `blind_seats_are_ready` (#79): the selection
        // proceeds only with enough eligible players and
        // the button listed among them. Every eligible
        // seat seated with none duplicated is the
        // Verus-proved `eligible_seats_are_valid` (#79).
        // Both halves together are the Verus-proved
        // `blind_seats_are_selectable` (#79): the
        // selection proceeds only when it is ready and
        // the eligible seats are valid.
        assert!(
            dekki_ledger::blind_seats_are_selectable(
                dekki_ledger::blind_seats_are_ready(
                    dekki_ledger::has_enough_players(count_u64(eligible.len())),
                    dekki_ledger::seat_is_listed_eligible(count_u64(
                        eligible.iter().filter(|&listed| listed == &button).count(),
                    )),
                ),
                dekki_ledger::eligible_seats_are_valid(
                    eligible.iter().all(|seat| {
                        dekki_ledger::is_seated(u64::from(seat.0), u64::from(seat_count))
                    }),
                    eligible.iter().enumerate().any(|(index, seat)| {
                        // Duplicate-seat is the Verus-proved
                        // `seat_is_duplicate` (#79): a seat listed
                        // twice among the eligible could be picked
                        // for both blinds, so the repeat refuses.
                        dekki_ledger::seat_is_duplicate(count_u64(
                            eligible[..index]
                                .iter()
                                .filter(|&prior| prior == seat)
                                .count(),
                        ))
                    }),
                ),
            ),
            "blind_seats needs at least two eligible seats including the button"
        );
        // Heads-up is the Verus-proved `is_heads_up` (#79):
        // exactly two eligible seats, so the button posts
        // the small blind instead of the next seat. The
        // heads-up blind-seats branch itself is likewise
        // the Verus-proved `heads_up_blind_seats_is_chosen`
        // (#79): chosen exactly when the hand is heads-up,
        // and never otherwise, so seating the button as
        // the small blind keys on the proved predicate
        // rather than the bare heads-up flag. The multiway
        // blind-seats branch is likewise the Verus-proved
        // `multiway_blind_seats_is_chosen` (#79): chosen
        // exactly when the hand is not heads-up, and never
        // otherwise, so seating the blinds clockwise from
        // the button keys on the proved predicate rather
        // than the bare `else` after the heads-up branch.
        // In its `else if` the heads-up half is therefore
        // always false — fixed by the heads-up branch above
        // it — so no other combination reaches it; it is
        // kept as the proved, named decision, and the
        // trailing `else` is unreachable and seats the same
        // clockwise blinds defensively.
        let heads_up = dekki_ledger::is_heads_up(count_u64(eligible.len()));
        if dekki_ledger::heads_up_blind_seats_is_chosen(heads_up) {
            // The big blind is the other eligible seat: distinct
            // from the button by the Verus-proved `seat_is_other`
            // (#79).
            let big = eligible
                .iter()
                .copied()
                .find(|seat| dekki_ledger::seat_is_other(u64::from(seat.0), u64::from(button.0)))
                .expect("button is eligible");
            (button, big)
        } else if dekki_ledger::multiway_blind_seats_is_chosen(heads_up) {
            let small = next_in(button, eligible, seat_count);
            let big = next_in(small, eligible, seat_count);
            (small, big)
        } else {
            // Unreachable: the heads-up branch above fixes
            // the heads-up half false here.
            debug_assert!(
                false,
                "blind-seats branch choice fell through: heads_up={heads_up}"
            );
            let small = next_in(button, eligible, seat_count);
            let big = next_in(small, eligible, seat_count);
            (small, big)
        }
    }

    /// Deal a hand with an explicit `button` and per-seat `stacks`. The run
    /// layer calls this with the stacks it carries between hands and the
    /// button it advanced; [`GameModule::deal`] is the equal-stacks,
    /// entropy-drawn-button convenience over it.
    ///
    /// Seats with zero chips sit out (they are not dealt and never act);
    /// at least two seats must hold chips. The hand runs out at once when
    /// the blinds put everyone all-in.
    ///
    /// # Errors
    ///
    /// Bad config, seat count, stacks, too few players with chips, or a
    /// button seat that holds no chips.
    pub fn deal_with_button(
        &self,
        config: &Config,
        seats: u8,
        button: Seat,
        stacks: &[u64],
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<State, Event>, Error> {
        // Config validity is `Config::validate`, keyed
        // on the Verus-proved `config_is_valid` (#79):
        // valid blinds and a nonzero starting stack.
        // The blinds half is recomputed through the
        // Verus-proved `blinds_are_valid` (#79) so the
        // combined gate below can still report
        // `InvalidBlinds` before
        // `InvalidStartingStack`. Neither half has side
        // effects and no entropy is drawn before the
        // gate, so joining them with the deal halves
        // below changes no behavior.
        let blinds_ok = dekki_ledger::blinds_are_valid(config.small_blind, config.big_blind);
        let config_ok = config.validate().is_ok();
        // Seat-count validity is the Verus-proved
        // `seat_count_is_valid` (#79): exactly 2..=10 seats,
        // refused before any per-seat state is indexed.
        // One stack entry per seat is the Verus-proved
        // `stacks_match_seats` (#79): a short or long list
        // refuses before any per-seat state is indexed.
        // Both halves together are the Verus-proved
        // `table_shape_is_valid` (#79): the deal proceeds
        // only when the seat count is valid and the stacks
        // match the seats, and never otherwise. The
        // seat-count error still reports first, so a table
        // failing both halves keeps the existing error
        // precedence.
        let seat_count_ok = dekki_ledger::seat_count_is_valid(u64::from(seats));
        let stacks_ok = dekki_ledger::stacks_match_seats(count_u64(stacks.len()), u64::from(seats));
        let table_shape_ok = dekki_ledger::table_shape_is_valid(seat_count_ok, stacks_ok);
        // Eligibility is the Verus-proved `seat_is_eligible`
        // (#79): a seat is dealt in exactly when it holds
        // chips; a chipless seat sits out. The seat number
        // for each stack index is the Verus-proved
        // `seat_number_from_index` (#79): seats are
        // one-based, so index zero is seat 1. The scan is
        // pure and indexes no per-seat state, so it runs
        // before the admission gate below even on a
        // malformed table, which is still refused before
        // any cards are dealt.
        let eligible: Vec<Seat> = stacks
            .iter()
            .enumerate()
            .filter(|&(_, &stack)| dekki_ledger::seat_is_eligible(stack))
            .map(|(index, _)| {
                Seat(seat_u8(dekki_ledger::seat_number_from_index(count_u64(
                    index,
                ))))
            })
            .collect();
        // Enough players is the Verus-proved
        // `has_enough_players` (#79): at least two seats
        // hold chips, so the hand has an opponent and a
        // blind pair. Table shape and enough players
        // together are the Verus-proved
        // `deal_is_admissible` (#79): the deal proceeds
        // only when the table shape is valid and enough
        // players hold chips, and never otherwise. The
        // errors still report seat count before stacks
        // before player count, so a table failing
        // several halves keeps the existing error
        // precedence.
        let players_ok = dekki_ledger::has_enough_players(count_u64(eligible.len()));
        let deal_ok = dekki_ledger::deal_is_admissible(table_shape_ok, players_ok);
        // Button membership is the Verus-proved `is_seated`
        // (#79) and button eligibility the Verus-proved
        // `seat_is_eligible` (#79): only a seated button
        // holding chips can hold the deal, so an off-table
        // or chipless button is refused rather than dealt
        // around. Both halves together are the
        // Verus-proved `button_is_dealable` (#79): the deal
        // proceeds only when the button is seated and
        // eligible, and never otherwise. The stack read
        // is bounds-checked, so an off-table button or a
        // mismatched stack list never indexes past the
        // stacks even though this scan runs before the
        // admission gate below. Deal admissibility and
        // button dealability together are the
        // Verus-proved `button_deal_is_admissible` (#79):
        // the deal proceeds only when both pass, and
        // never otherwise. The errors still report seat
        // count before stacks before player count before
        // the dead button, so a deal failing several
        // halves keeps the existing error precedence.
        let button_is_seated = dekki_ledger::is_seated(u64::from(button.0), u64::from(seats));
        let button_ok = dekki_ledger::button_is_dealable(
            button_is_seated,
            stacks
                .get(State::idx(button))
                .is_some_and(|&stack| dekki_ledger::seat_is_eligible(stack)),
        );
        // Config validity and button-deal admissibility
        // together are the Verus-proved
        // `configured_button_deal_is_admissible` (#79):
        // the deal proceeds only when both pass, and
        // never otherwise. The errors still report
        // invalid blinds before an invalid starting
        // stack before seat count before stacks before
        // player count before the dead button, so a
        // deal failing several halves keeps the
        // existing error precedence. The
        // wrong-seat-count refusal below is likewise
        // the Verus-proved
        // `wrong_seat_count_refusal_is_chosen` (#79):
        // chosen exactly when the blinds and the
        // config are valid and the seat count is
        // not, and never otherwise. In its
        // `else if` the blinds and config halves are
        // fixed by the refusals above it and cannot
        // reject there, so the seat-count half
        // decides the branch; the predicate names
        // and proves the combined decision while
        // error precedence is preserved. The
        // bad-stacks refusal below is likewise
        // the Verus-proved
        // `bad_stacks_refusal_is_chosen` (#79):
        // chosen exactly when the blinds, the
        // config, and the seat count are valid
        // and the stacks do not match the
        // seats, and never otherwise. In its
        // `else if` the first three halves are
        // fixed by the refusals above it and
        // cannot reject there, so the stacks
        // half decides the branch; the
        // predicate names and proves the
        // combined decision while error
        // precedence is preserved. The
        // too-few-players refusal below is
        // likewise the Verus-proved
        // `too_few_players_refusal_is_chosen`
        // (#79): chosen exactly when the
        // blinds, the config, the seat count,
        // and the stacks are valid and fewer
        // than two seats hold chips, and
        // never otherwise. In its `else if`
        // the first four halves are fixed by
        // the refusals above it and cannot
        // reject there, so the player-count
        // half decides the branch; the
        // predicate names and proves the
        // combined decision while error
        // precedence is preserved. The
        // dead-button refusal below is
        // likewise the Verus-proved
        // `dead_button_refusal_is_chosen`
        // (#79): chosen exactly when the
        // blinds, the config, the seat
        // count, the stacks, and the player
        // count are valid and the button
        // cannot hold the deal, and never
        // otherwise. In its `else if` the
        // first five halves are fixed by
        // the refusals above it and cannot
        // reject there, so the button half
        // decides the branch; the
        // predicate names and proves the
        // combined decision while error
        // precedence is preserved. The
        // invalid-blinds refusal below is
        // likewise the Verus-proved
        // `invalid_blinds_refusal_is_chosen`
        // (#79): chosen exactly when the
        // blinds are invalid, and never
        // otherwise. It heads the chain, so
        // no earlier refusal can pre-empt it
        // and no later half can change it;
        // the predicate names and proves the
        // decision while error precedence
        // is preserved. The
        // invalid-starting-stack refusal
        // below is likewise the
        // Verus-proved
        // `deal_invalid_starting_stack_refusal_is_chosen`
        // (#79): chosen exactly when the
        // blinds are valid and the config
        // is not, and never otherwise. In
        // its `else if` the blinds half is
        // fixed by the invalid-blinds
        // refusal above it and cannot
        // reject there, so the config half
        // decides the branch; the
        // predicate names and proves the
        // combined decision while error
        // precedence is preserved. The
        // final `else` keeps the same
        // refusal as the safe fallback for
        // any shape the outer gate rejects
        // that no earlier branch names;
        // the proved gates make it
        // unreachable, which the debug
        // assertion there pins.
        // The outer refusal decision itself is the
        // Verus-proved
        // `configured_button_deal_refusal_is_chosen`
        // (#79): chosen exactly when the configured
        // button deal is not admissible, and never
        // otherwise. The absent
        // configured-button-deal-refusal branch is
        // likewise the Verus-proved
        // `configured_button_deal_refusal_absent_is_chosen`
        // (#79): chosen exactly when the configured
        // button deal is admissible, and never
        // otherwise, so dealing proceeding below
        // keys on the proved predicate rather than
        // the bare fallthrough after the refusal
        // branch. In its `else if` the admissible
        // half is therefore always true —
        // determined by the refusal branch above
        // it — so no other combination reaches
        // it; it is kept as the proved, named
        // decision, and the trailing `else` is
        // unreachable and likewise proceeds
        // defensively.
        let configured_button_deal_admissible = dekki_ledger::configured_button_deal_is_admissible(
            config_ok,
            dekki_ledger::button_deal_is_admissible(deal_ok, button_ok),
        );
        if dekki_ledger::configured_button_deal_refusal_is_chosen(configured_button_deal_admissible)
        {
            return Err(
                if dekki_ledger::invalid_blinds_refusal_is_chosen(blinds_ok) {
                    Error::InvalidBlinds
                } else if dekki_ledger::deal_invalid_starting_stack_refusal_is_chosen(
                    blinds_ok, config_ok,
                ) {
                    Error::InvalidStartingStack
                } else if dekki_ledger::wrong_seat_count_refusal_is_chosen(
                    blinds_ok,
                    config_ok,
                    seat_count_ok,
                ) {
                    Error::WrongSeatCount
                } else if dekki_ledger::bad_stacks_refusal_is_chosen(
                    blinds_ok,
                    config_ok,
                    seat_count_ok,
                    stacks_ok,
                ) {
                    Error::BadStacks
                } else if dekki_ledger::too_few_players_refusal_is_chosen(
                    blinds_ok,
                    config_ok,
                    seat_count_ok,
                    stacks_ok,
                    players_ok,
                ) {
                    Error::TooFewPlayers
                } else if dekki_ledger::dead_button_refusal_is_chosen(
                    blinds_ok,
                    config_ok,
                    seat_count_ok,
                    stacks_ok,
                    players_ok,
                    button_ok,
                ) {
                    Error::DeadButtonUnsupported
                } else {
                    debug_assert!(false, "outer gate rejected a deal no refusal branch names");
                    Error::DeadButtonUnsupported
                },
            );
        } else if dekki_ledger::configured_button_deal_refusal_absent_is_chosen(
            configured_button_deal_admissible,
        ) {
            // Admissible configured button deal:
            // dealing proceeds below.
        } else {
            // Unreachable: the refusal branch above
            // determines the admissible half true
            // here.
            debug_assert!(
                false,
                "configured button deal refusal branch choice fell through"
            );
        }
        // The issued total is the Verus-proved
        // `issued_total_after_stack` (#79): each step adds
        // exactly one starting stack, and a deal whose stacks
        // sum past `u64` is refused instead of wrapping into
        // a smaller issued total.
        let issued = stacks
            .iter()
            .try_fold(0u64, |sum, &stack| {
                dekki_ledger::issued_total_after_stack(sum, stack)
            })
            .ok_or(Error::BadStacks)?;

        let (mut cards, record) = HandCards::shuffle(&self.composition(config), entropy)?;
        // Two hole cards each, one at a time clockwise starting left of
        // the button (rules §3). The rotation start is the first
        // eligible seat after the button, keyed on the
        // Verus-proved `seat_is_after_button` (#79); when no
        // eligible seat follows the button it wraps to the
        // first eligible seat, so the button is never dealt
        // to first unless it is the only eligible seat left
        // in the rotation.
        let mut deal_order = eligible.clone();
        let deal_start = deal_order
            .iter()
            .position(|&seat| {
                dekki_ledger::seat_is_after_button(u64::from(seat.0), u64::from(button.0))
            })
            .unwrap_or(0);
        deal_order.rotate_left(deal_start);
        // The hole card count is the Verus-proved
        // `hole_card_count` (#79): exactly two private cards
        // per active seat, dealt one at a time in rounds, so
        // every dealt hand holds the two-card hand showdown
        // evaluation reads beside the five board cards.
        for _ in 0..dekki_ledger::hole_card_count() {
            for &seat in &deal_order {
                cards.draw(Zone::Hand(seat))?;
            }
        }

        let mut state = State {
            config: *config,
            seat_count: seats,
            button,
            street: Street::Preflop,
            phase: Phase::Betting,
            stacks: [0; MAX_SEATS],
            street_bet: [0; MAX_SEATS],
            contribution: [0; MAX_SEATS],
            folded: [false; MAX_SEATS],
            current_bet: 0,
            last_full_raise: config.big_blind,
            last_acted_bet: [None; MAX_SEATS],
            last_aggressor: None,
            river_aggressor: None,
            turn: None,
            outcome: None,
            issued,
        };
        for (index, &stack) in stacks.iter().enumerate() {
            state.stacks[index] = stack;
            // A seat with no chips sits out: mark it folded so it is not
            // a contender for the pot or showdown (it holds no cards).
            // The absent eligible-seat branch is the Verus-proved
            // `eligible_seat_absent_is_chosen` (#79): chosen exactly
            // when the seat holds no chips, and never otherwise, so
            // the sit-out marking keys on the proved predicate rather
            // than the bare negation of `seat_is_eligible`, whose
            // exact negation over the same stack it is.
            state.folded[index] = dekki_ledger::eligible_seat_absent_is_chosen(stack);
        }

        let (small_seat, big_seat) = Self::blind_seats(button, &eligible, seats);
        let mut events = vec![Event::Dealt {
            button,
            small_blind: small_seat,
            big_blind: big_seat,
        }];
        let mut posted = [0u64; 2];
        for (index, (seat, blind)) in [
            (small_seat, config.small_blind),
            (big_seat, config.big_blind),
        ]
        .into_iter()
        .enumerate()
        {
            // The posted blind is the Verus-proved `blind_payment`
            // (#79): the model's `Min(initStack, blind)` at the deal
            // (`spec/HoldemBetting.tla`), so a short stack posts
            // all-in for less instead of overposting.
            let amount = dekki_ledger::blind_payment(state.stacks[State::idx(seat)], blind);
            posted[index] = amount;
            self.move_to_pot(&mut state, seat, amount)?;
            events.push(Event::BlindPosted { seat, amount });
        }
        // The opening current bet is the Verus-proved
        // `opening_current_bet` (#79): the model's
        // `cur == MaxOf(1..nSeats, sb)` in `Init`
        // (`spec/HoldemBetting.tla`), where the two posted blinds
        // on distinct seats are the only nonzero street bets, so
        // the maximum over every seat is the larger posting.
        state.current_bet = dekki_ledger::opening_current_bet(posted[0], posted[1]);

        // Preflop action starts with the button heads-up, otherwise the
        // first active seat clockwise from the big blind (model
        // `PreflopFirstStart`). Heads-up is the Verus-proved
        // `is_heads_up` (#79): exactly two eligible seats. The
        // heads-up first-actor branch itself is likewise the
        // Verus-proved `heads_up_first_actor_is_chosen` (#79):
        // chosen exactly when the hand is heads-up, and never
        // otherwise, so seating the button first keys on the
        // proved predicate rather than the bare heads-up flag.
        // The multiway first-actor branch is likewise the
        // Verus-proved `multiway_first_actor_is_chosen` (#79):
        // chosen exactly when the hand is not heads-up, and
        // never otherwise, so seating the seat clockwise from
        // the big blind first keys on the proved predicate
        // rather than the bare `else` after the heads-up
        // branch. In its `else if` the heads-up half is
        // therefore always false — fixed by the heads-up
        // branch above it — so no other combination reaches
        // it; it is kept as the proved, named decision, and
        // the trailing `else` is unreachable and seats the
        // same clockwise seat defensively.
        let heads_up = dekki_ledger::is_heads_up(count_u64(eligible.len()));
        let first = if dekki_ledger::heads_up_first_actor_is_chosen(heads_up) {
            button
        } else if dekki_ledger::multiway_first_actor_is_chosen(heads_up) {
            state.next_clockwise(big_seat)
        } else {
            // Unreachable: the heads-up branch above fixes
            // the heads-up half false here.
            debug_assert!(
                false,
                "first-actor branch choice fell through: heads_up={heads_up}"
            );
            state.next_clockwise(big_seat)
        };
        state.turn = state.first_clockwise_from(first, &state.needs_action());
        // An absent turn is the Verus-proved `turn_is_absent`
        // (#79): no seat needs action, so nobody can act. The
        // absent-turn runout branch itself is likewise the
        // Verus-proved `absent_turn_runout_is_chosen` (#79):
        // chosen exactly when the turn is absent, and never
        // otherwise, so running the hand out at once keys on
        // the proved predicate rather than the bare
        // absent-turn flag. The absent absent-turn-runout
        // branch is likewise the Verus-proved
        // `absent_turn_runout_absent_is_chosen` (#79): chosen
        // exactly when the turn is not absent, and never
        // otherwise, so proceeding to betting with the seat
        // holding the turn keys on the proved predicate
        // rather than the bare fallthrough after the runout
        // branch. In its `else if` the absent half is
        // therefore always false — determined by the runout
        // branch above it — so no other combination reaches
        // it; it is kept as the proved, named decision, and
        // the trailing `else` is unreachable and likewise
        // proceeds to betting defensively.
        let is_absent = dekki_ledger::turn_is_absent(state.turn.map(|turn| u64::from(turn.0)));
        if dekki_ledger::absent_turn_runout_is_chosen(is_absent) {
            // Everyone is all-in from the blinds: run the hand out at once.
            self.close_streets(&mut state, &mut cards, &mut events)?;
        } else if dekki_ledger::absent_turn_runout_absent_is_chosen(is_absent) {
            // A seat holds the turn: betting proceeds with
            // that seat below.
        } else {
            // Unreachable: the runout branch above
            // determines the absent half false here.
            debug_assert!(false, "absent turn runout branch choice fell through");
        }
        Ok(Dealt {
            transition: Transition {
                state,
                cards,
                events,
            },
            record,
        })
    }

    /// The exact legal options for `seat` (see [`LegalOptions`]).
    #[must_use]
    pub fn legal_options(&self, state: &State, seat: Seat) -> LegalOptions {
        // Seat membership is the Verus-proved `is_seated`
        // (#79). A complete hand offers no legal options:
        // the Verus-proved `hand_is_complete` (#79), the
        // phase half of the model's betting guards
        // (`spec/HoldemBetting.tla`). Turn ownership is
        // the Verus-proved `seat_holds_turn` (#79): the
        // model's `p = turn` guard shared by every
        // betting action; a missing turn offers no seat
        // legal options. All three together are the
        // Verus-proved `legal_options_are_admissible`
        // (#79): the listing proceeds only for a seated
        // turn holder in an incomplete hand, and an
        // unseated seat, a complete hand, or a seat not
        // holding the turn is offered no options. That
        // with the live-turn check is the Verus-proved
        // `live_legal_options_are_admissible` (#79):
        // options are listed only for an admissible
        // listing on a live turn — a restored turn
        // naming a seat that needs no action (folded,
        // all-in, already acted and matched, or sole
        // contender) has no legal options, and engine
        // turns always need action. The live-turn half
        // still short-circuits on the admissible half,
        // so it runs only for a seated turn holder in
        // an incomplete hand, and either failing still
        // offers the same empty options. That gating
        // is itself the Verus-proved
        // `live_legal_options_live_turn_scan_is_chosen`
        // (#79): chosen exactly when the listing is
        // admissible, and never otherwise, so the
        // live-turn half below is computed only for
        // an admissible listing, keying on the proved
        // predicate rather than the bare admissible
        // half, whose exact value it is. The
        // empty-options refusal itself is the
        // Verus-proved
        // `live_legal_options_refusal_is_chosen`
        // (#79): chosen exactly when the live
        // legal-options listing is not admissible.
        // The absent
        // live-legal-options-refusal branch is
        // likewise the Verus-proved
        // `live_legal_options_refusal_absent_is_chosen`
        // (#79): chosen exactly when the live
        // legal-options listing is admissible, and
        // never otherwise, so listing the seat's
        // exact options below keys on the proved
        // predicate rather than the bare
        // fallthrough after the refusal branch. In
        // its `else if` the admissible half is
        // therefore always true — determined by
        // the refusal branch above it — so no
        // other combination reaches it; it is kept
        // as the proved, named decision, and the
        // trailing `else` is unreachable and
        // likewise proceeds defensively.
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(state.seats()));
        let hand_complete = dekki_ledger::hand_is_complete(state.phase == Phase::Complete);
        let holds_turn = dekki_ledger::seat_holds_turn(
            state.turn.map(|turn| u64::from(turn.0)),
            u64::from(seat.0),
        );
        let options_admissible =
            dekki_ledger::legal_options_are_admissible(seated, hand_complete, holds_turn);
        let live_legal_options_admissible = dekki_ledger::live_legal_options_are_admissible(
            options_admissible,
            dekki_ledger::live_legal_options_live_turn_scan_is_chosen(options_admissible)
                && state.is_live_turn(seat),
        );
        if dekki_ledger::live_legal_options_refusal_is_chosen(live_legal_options_admissible) {
            return LegalOptions::default();
        } else if dekki_ledger::live_legal_options_refusal_absent_is_chosen(
            live_legal_options_admissible,
        ) {
            // Admissible live legal-options
            // listing: computing the seat's
            // exact options proceeds below.
        } else {
            // Unreachable: the refusal branch above
            // determines the admissible half true
            // here.
            debug_assert!(
                false,
                "live legal options refusal branch choice fell through"
            );
        }
        let i = State::idx(seat);
        let street_bet = state.street_bet[i];
        let stack = state.stacks[i];
        // The offered check is the Verus-proved `check_is_free`
        // (#79): the model's `streetBet[p] = currentBet` guard in
        // `Check(p)` (`spec/HoldemBetting.tla`).
        let check = dekki_ledger::check_is_free(street_bet, state.current_bet);
        // The exact call amount is the Verus-proved `call_payment`
        // (#79): the model's `Min(stack[p], owed)` in `Call(p)`
        // (`spec/HoldemBetting.tla`), `None` when nothing is owed.
        let call_amount = dekki_ledger::call_payment(stack, state.current_bet, street_bet);
        // The offered fold is the Verus-proved `seat_owes_chips`
        // (#79): the model's `streetBet[p] < currentBet` guard in
        // `Fold(p)` (`spec/HoldemBetting.tla`) — fold is offered
        // exactly while the seat still owes chips, which is also
        // exactly when `call_payment` above returns an amount.
        let fold = dekki_ledger::seat_owes_chips(street_bet, state.current_bet);
        // The all-in total is the Verus-proved `max_wager_target`
        // (#79): the model's `maxTarget == streetBet[p] + stack[p]`
        // in `WagerTo(p, target)` (`spec/HoldemBetting.tla`). A
        // restored state may carry a street bet and stack whose
        // total overflows `u64`; no wager or all-in total is
        // representable then, so offer neither instead of
        // panicking. Engine states cannot overflow: the deal-time
        // stack sum is checked.
        let max_target = dekki_ledger::max_wager_target(street_bet, stack);
        // The offered range is the Verus-proved `wager_range` (#79):
        // `(min(minFullTarget, maxTarget), maxTarget)` in
        // `WagerTo(p, target)` (`spec/HoldemBetting.tla`), present
        // exactly when the all-in total fits and exceeds the
        // current bet. The reopening and other-contender guards are
        // the model's remaining `WagerTo` conditions.
        // Whether any wager may be offered is the Verus-proved
        // `wager_may_be_offered` (#79): the model's `MayRaise`
        // and other-`CanAct` guards in `WagerTo(p, target)`
        // (`spec/HoldemBetting.tla`) — action reopened for the
        // seat and another contender still holding chips, with
        // distinctness from the seat itself decided by the
        // Verus-proved `seat_is_other` (#79), the model's
        // `q # p`.
        let may_be_offered = dekki_ledger::wager_may_be_offered(
            state.may_raise(seat),
            state
                .can_act()
                .iter()
                .any(|&other| dekki_ledger::seat_is_other(u64::from(other.0), u64::from(seat.0))),
        );
        // The wager-range computation decision
        // itself is likewise the Verus-proved
        // `wager_range_is_chosen` (#79): chosen
        // exactly when a wager may be offered, and
        // never otherwise, so computing the offered
        // range keys on the proved predicate rather
        // than the bare may-be-offered flag. The
        // absent-range branch is likewise the
        // Verus-proved
        // `wager_range_absent_is_chosen` (#79):
        // chosen exactly when no wager may be
        // offered, and never otherwise, so offering
        // no range keys on the proved predicate
        // rather than the bare `else` after the
        // wager-range branch. In its `else if` the
        // may-be-offered half is therefore always
        // false — fixed by the wager-range branch
        // above it — so no other combination
        // reaches it; it is kept as the proved,
        // named decision, and the trailing `else`
        // is unreachable and offers no range
        // defensively.
        let wager = if dekki_ledger::wager_range_is_chosen(may_be_offered) {
            dekki_ledger::wager_range(street_bet, stack, state.current_bet, state.last_full_raise)
        } else if dekki_ledger::wager_range_absent_is_chosen(may_be_offered) {
            None
        } else {
            // Unreachable: the wager-range branch above fixes
            // the may-be-offered half false here.
            debug_assert!(
                false,
                "wager-range branch choice fell through: may_be_offered={may_be_offered}"
            );
            None
        };
        // The offered all-in total is the Verus-proved
        // `offered_all_in_total` (#79): present exactly when
        // chips remain behind, the all-in total is
        // representable, and it is legal as a call that does
        // not exceed `current_bet` while chips are owed (the
        // model's `Call(p)` guard, the same `fold` predicate
        // above) or as a bet/raise exactly when a wager range
        // is offered (the model's `WagerTo(p, maxTarget)`).
        let all_in_total = dekki_ledger::offered_all_in_total(
            stack,
            max_target,
            state.current_bet,
            fold,
            wager.is_some(),
        );
        LegalOptions {
            check,
            call_amount,
            fold,
            wager,
            all_in_total,
        }
    }

    /// The main and side pots as they stand mid-hand, for the view:
    /// amounts and eligible seats only — no winners yet. The uncalled
    /// excess is returned first (virtually): the model decomposes *final*
    /// contributions, and mid-hand the top chip is not yet called, so it
    /// is not in any pot.
    #[must_use]
    pub fn current_pots(&self, state: &State) -> Vec<Pot> {
        let mut contributions: Vec<(Seat, u64)> = (1..=state.seats())
            .map(|n| (Seat(n), state.contribution[State::idx(Seat(n))]))
            .collect();
        // Contributor membership is the Verus-proved
        // `seat_is_contributor` (#79): only a seat with
        // a contribution entry has a contribution to
        // return the uncalled excess from, so a seat
        // with no entry is skipped exactly as the
        // inline lookup miss skipped it. The guard
        // mirrors the `find` below, which still does
        // the work of locating the entry: for engine
        // states the guard always holds (contributions
        // lists every seat), so it only names the
        // membership check on the proved predicate at
        // the cost of a second scan. Both halves
        // together are the Verus-proved
        // `excess_return_is_admissible` (#79): the
        // return is admissible exactly when an excess
        // is present and its owner is a contributor,
        // and never otherwise. The contributor half
        // still short-circuits on the excess half, so
        // its scan is computed only when an excess
        // exists. That gating is itself the
        // Verus-proved
        // `excess_contributor_scan_is_chosen`
        // (#79): chosen exactly when an excess
        // is present, and never otherwise, so
        // the contributor half below is
        // computed only when an excess exists,
        // keying on the proved predicate rather
        // than the bare excess half, whose
        // exact value it is. The
        // contribution-entry lookup scan in
        // the virtual excess-return
        // let-chain below is likewise gated
        // by the Verus-proved
        // `excess_entry_lookup_scan_is_chosen`
        // (#79): chosen exactly when an
        // excess is present, and never
        // otherwise, so the `find` scan over
        // the contributions is computed only
        // when an excess exists, keying on
        // the proved predicate rather than
        // the bare excess half, whose exact
        // value it is. The virtual
        // excess-return branch
        // itself is likewise the Verus-proved
        // `excess_virtual_return_is_chosen` (#79):
        // chosen exactly when the return is
        // admissible, and never otherwise, so
        // virtually returning the excess keys on
        // the proved predicate rather than the
        // bare excess-return-is-admissible flag. The
        // absent virtual excess-return branch is
        // likewise the Verus-proved
        // `excess_virtual_return_absent_is_chosen`
        // (#79): chosen exactly when the return is
        // not admissible, and never otherwise, so
        // leaving every contribution unchanged keys
        // on the proved predicate rather than the
        // bare fallthrough after the virtual-return
        // branch. The trailing `else` is reached
        // only if the return is admissible yet the
        // excess or its entry is missing, which
        // admissibility excludes, so it is
        // unreachable and likewise leaves the
        // contributions unchanged defensively.
        // The uncalled-excess
        // destructuring in the virtual
        // excess-return let-chain below is
        // likewise gated by the
        // Verus-proved
        // `excess_destructuring_is_chosen`
        // (#79): chosen exactly when an
        // excess is present, and never
        // otherwise, so destructuring the
        // excess into its seat and amount
        // is computed only when an excess
        // exists, keying on the proved
        // predicate rather than the bare
        // excess-presence half, whose
        // exact value it is. In the
        // let-chain that half is
        // necessarily true when reached —
        // the admissible conjunct above it
        // fixes the excess present — so
        // the destructuring decision is
        // unchanged. The contribution-entry
        // binding in the virtual
        // excess-return let-chain below is
        // likewise gated by the
        // Verus-proved
        // `excess_entry_binding_is_chosen`
        // (#79): chosen exactly when an
        // excess is present, and never
        // otherwise, so binding the located
        // contribution entry is computed
        // only when an excess exists,
        // keying on the proved predicate
        // rather than the bare
        // excess-presence half, whose exact
        // value it is. In the let-chain
        // that half is necessarily true
        // when reached — the admissible
        // conjunct above it fixes the
        // excess present — so the binding
        // decision is unchanged. The
        // contribution update in the
        // virtual excess-return branch
        // below is likewise gated by the
        // Verus-proved
        // `excess_contribution_update_is_chosen`
        // (#79): chosen exactly when an
        // excess is present, and never
        // otherwise, so updating the
        // located contribution entry with
        // the virtual return is computed
        // only when an excess exists,
        // keying on the proved predicate
        // rather than the bare
        // excess-presence half, whose exact
        // value it is. In the let-chain
        // that half is necessarily true
        // when reached — the admissible
        // conjunct above it fixes the
        // excess present — so the update
        // decision is unchanged. The
        // excess-return computation in
        // the virtual excess-return
        // branch below is likewise gated
        // by the Verus-proved
        // `excess_return_computation_is_chosen`
        // (#79): chosen exactly when an
        // excess is present, and never
        // otherwise, so computing
        // `contribution_after_excess_return`
        // for the located entry is
        // computed only when an excess
        // exists, keying on the proved
        // predicate rather than the bare
        // excess-presence half, whose
        // exact value it is. In the
        // let-chain that half is
        // necessarily true when reached
        // — the admissible conjunct
        // above it fixes the excess
        // present — so the computation
        // decision is unchanged. The
        // excess entry assignment in
        // the virtual excess-return
        // branch below is likewise gated
        // by the Verus-proved
        // `excess_entry_assignment_is_chosen`
        // (#79): chosen exactly when an
        // excess is present, and never
        // otherwise, so assigning the
        // computed virtual return into
        // the located entry is
        // assigned only when an excess
        // exists, keying on the proved
        // predicate rather than the bare
        // excess-presence half, whose
        // exact value it is. In the
        // let-chain that half is
        // necessarily true when reached
        // — the admissible conjunct
        // above it fixes the excess
        // present — so the assignment
        // decision is unchanged.
        let uncalled = state.uncalled_excess();
        let has_excess = uncalled.is_some();
        let is_contributor = dekki_ledger::excess_contributor_scan_is_chosen(has_excess)
            && uncalled.is_some_and(|(seat, _)| {
                dekki_ledger::seat_is_contributor(count_u64(
                    contributions
                        .iter()
                        .filter(|(holder, _)| *holder == seat)
                        .count(),
                ))
            });
        let admissible = dekki_ledger::excess_return_is_admissible(has_excess, is_contributor);
        if dekki_ledger::excess_virtual_return_is_chosen(admissible)
            && dekki_ledger::excess_destructuring_is_chosen(has_excess)
            && let Some((seat, excess)) = uncalled
            && dekki_ledger::excess_entry_lookup_scan_is_chosen(has_excess)
            && dekki_ledger::excess_entry_binding_is_chosen(has_excess)
            && let Some(entry) = contributions.iter_mut().find(|(holder, _)| *holder == seat)
            && dekki_ledger::excess_contribution_update_is_chosen(has_excess)
            && dekki_ledger::excess_return_computation_is_chosen(has_excess)
            && dekki_ledger::excess_entry_assignment_is_chosen(has_excess)
        {
            // The virtual return is the Verus-proved
            // `contribution_after_excess_return` (#79): exact
            // when the contribution covers the excess (engine
            // states, where contribution covers the street
            // bet), floored at zero for a restored state whose
            // street bet — and so excess — exceeds it.
            entry.1 = dekki_ledger::contribution_after_excess_return(entry.1, excess);
        } else if dekki_ledger::excess_virtual_return_absent_is_chosen(admissible) {
            // No admissible virtual return: every
            // contribution stays exactly as before
            // decomposition.
        } else {
            // Unreachable: the virtual-return branch
            // above determines the admissibility half
            // false here (an admissible return has an
            // excess whose owner is a contributor, so
            // its entry is present).
            debug_assert!(false, "virtual excess-return branch choice fell through");
        }
        // Folded membership is the Verus-proved
        // `contender_listing_absent_is_chosen` (#79): chosen
        // exactly when the seat has folded, and never
        // otherwise, so exactly the seated non-contenders are
        // listed and a folded contributor's chips stay in the
        // mid-hand pots while the seat itself is never
        // eligible to win them — keying on the proved
        // predicate rather than the bare negation of
        // `seat_is_contender`, whose exact negation it is.
        let folded: Vec<Seat> = (1..=state.seats())
            .map(Seat)
            .filter(|seat| {
                dekki_ledger::contender_listing_absent_is_chosen(state.folded[State::idx(*seat)])
            })
            .collect();
        // The decomposition branch itself is the
        // Verus-proved
        // `current_pots_decomposition_is_chosen`
        // (#79): chosen exactly when the
        // contributions decomposed, and never
        // otherwise, so returning the decomposed
        // pots keys on the proved predicate
        // rather than the bare success of the
        // decomposition. The empty-fallback branch
        // is likewise the Verus-proved
        // `current_pots_empty_fallback_is_chosen`
        // (#79): chosen exactly when the
        // contributions did not decompose, and
        // never otherwise, so returning no pots
        // keys on the proved predicate rather
        // than the bare `else` after the
        // decomposition branch. In its `else if`
        // the decomposed half is therefore always
        // false — fixed by the decomposition
        // branch above it — so no other
        // combination reaches it; it is kept as
        // the proved, named decision, and the
        // trailing `else` is unreachable and
        // returns no pots defensively. The
        // winners-clearing step inside the
        // decomposition branch below is
        // likewise gated by the Verus-proved
        // `current_pots_winners_clearing_is_chosen`
        // (#79): chosen exactly when the
        // contributions decomposed, and never
        // otherwise, so clearing the
        // decomposed pots' winners for the
        // mid-hand view keys on the proved
        // predicate rather than the bare
        // decomposed half, whose exact value
        // it is. Inside the decomposition
        // branch that half is necessarily
        // true when reached — the
        // decomposition conjunct above it
        // fixes the decomposition succeeded
        // — so the clearing decision is
        // unchanged. The decomposed-pots
        // return step inside the
        // decomposition branch below is
        // likewise gated by the Verus-proved
        // `current_pots_decomposed_return_is_chosen`
        // (#79): chosen exactly when the
        // contributions decomposed, and never
        // otherwise, so returning the
        // decomposed pots for the mid-hand
        // view keys on the proved
        // predicate rather than the bare
        // decomposed half, whose exact value
        // it is. Inside the decomposition
        // branch that half is necessarily
        // true when reached — the
        // decomposition conjunct above it
        // fixes the decomposition succeeded
        // — so the return decision is
        // unchanged, and the gate's
        // not-chosen arm returns no pots
        // defensively. The decomposed-pots
        // extraction step inside the
        // decomposition branch below is
        // likewise gated by the Verus-proved
        // `current_pots_decomposed_extraction_is_chosen`
        // (#79): chosen exactly when the
        // contributions decomposed, and never
        // otherwise, so extracting the
        // decomposed pots for the mid-hand
        // view keys on the proved
        // predicate rather than the bare
        // decomposed half, whose exact value
        // it is. Inside the decomposition
        // branch that half is necessarily
        // true when reached — the
        // decomposition conjunct above it
        // fixes the decomposition succeeded
        // — so the extraction decision is
        // unchanged, and the gate's
        // not-chosen arm is unreachable
        // inside this branch. The per-pot
        // winners-clear step inside the
        // winners-clearing loop below is
        // likewise gated by the Verus-proved
        // `current_pots_winners_clear_is_chosen`
        // (#79): chosen exactly when the
        // contributions decomposed, and never
        // otherwise, so clearing each
        // decomposed pot's winners for the
        // mid-hand view keys on the proved
        // predicate rather than the bare
        // decomposed half, whose exact value
        // it is. Inside the winners-clearing
        // branch that half is necessarily
        // true when reached — the
        // winners-clearing conjunct above it
        // fixes the decomposition succeeded
        // — so the per-pot clear decision is
        // unchanged, and the gate's
        // not-chosen arm is unreachable
        // inside this loop. The
        // winners-clearing iteration
        // step below is likewise
        // gated by the Verus-proved
        // `current_pots_winners_clearing_iteration_is_chosen`
        // (#79): chosen exactly when
        // the contributions
        // decomposed, and never
        // otherwise, so entering the
        // per-pot loop over the
        // decomposed pots keys on
        // the proved predicate rather
        // than the bare decomposed
        // half, whose exact value it
        // is. Inside the
        // winners-clearing branch
        // that half is necessarily
        // true when reached — the
        // winners-clearing conjunct
        // above it fixes the
        // decomposition succeeded —
        // so the iteration decision
        // is unchanged, and the
        // gate's not-chosen arm is
        // unreachable inside this
        // branch.
        let decomposed = pots::decompose(&contributions, &folded, &[], state.button, state.seats());
        let decomposed_ok = decomposed.is_ok();
        if dekki_ledger::current_pots_decomposition_is_chosen(decomposed_ok) {
            let mut pots =
                if dekki_ledger::current_pots_decomposed_extraction_is_chosen(decomposed_ok) {
                    decomposed.expect("decomposition chosen exactly when decomposition succeeded")
                } else {
                    unreachable!("extraction gate repeats the enclosing decomposition condition")
                };
            if dekki_ledger::current_pots_winners_clearing_is_chosen(decomposed_ok) {
                if dekki_ledger::current_pots_winners_clearing_iteration_is_chosen(decomposed_ok) {
                    for pot in &mut pots {
                        if dekki_ledger::current_pots_winners_clear_is_chosen(decomposed_ok) {
                            pot.winners.clear();
                        } else {
                            unreachable!(
                                "winners-clear gate repeats the enclosing clearing condition"
                            )
                        }
                    }
                } else {
                    unreachable!(
                        "winners-clearing iteration gate repeats the enclosing clearing condition"
                    )
                }
            }
            if dekki_ledger::current_pots_decomposed_return_is_chosen(decomposed_ok) {
                pots
            } else {
                Vec::new()
            }
        } else if dekki_ledger::current_pots_empty_fallback_is_chosen(decomposed_ok) {
            // Unreachable: the engine only passes in-range seats and
            // contributions bounded by the deal-time stack check.
            Vec::new()
        } else {
            // Unreachable: the decomposition branch above fixes
            // the decomposed half false here.
            debug_assert!(
                false,
                "current-pots branch choice fell through: decomposed={decomposed_ok}"
            );
            Vec::new()
        }
    }

    /// Move `amount` chips from `seat`'s stack into the hand escrow.
    fn move_to_pot(&self, state: &mut State, seat: Seat, amount: u64) -> Result<(), Error> {
        let i = State::idx(seat);
        // The stack debit step is gated by the
        // Verus-proved
        // `move_to_pot_stack_debit_is_chosen`
        // (#79): chosen exactly when the stack debit
        // succeeded, and never otherwise, so debiting
        // the stack keys on the proved predicate
        // rather than the bare stack-debited half, whose
        // exact value it is. A refused debit still
        // returns the same overflow error before any
        // credit below, so the debit decision is
        // unchanged. The stack debit itself is the
        // Verus-proved
        // `stack_after_moving_to_pot` (#79): exact when the
        // amount fits the stack behind (blinds, calls, and
        // wagers never move more), refused for a restored
        // state asking to escrow more than the seat holds,
        // so the debit neither wraps nor invents chips.
        let stack_after = dekki_ledger::stack_after_moving_to_pot(state.stacks[i], amount);
        let stack_debited = stack_after.is_some();
        if dekki_ledger::move_to_pot_stack_debit_is_chosen(stack_debited) {
            state.stacks[i] = stack_after.ok_or(Error::Overflow)?;
        } else {
            return Err(Error::Overflow);
        }
        // The street-bet credit step is gated by the
        // Verus-proved
        // `move_to_pot_street_bet_credit_is_chosen`
        // (#79): chosen exactly when the stack debit
        // succeeded, and never otherwise, so crediting
        // the street bet keys on the proved predicate
        // rather than the bare stack-debited half, whose
        // exact value it is. The debit above returns
        // early on refusal, so that half is necessarily
        // true when reached and the credit decision is
        // unchanged; the gate's not-chosen arm is
        // unreachable here. The street-bet credit itself
        // is the Verus-proved
        // `street_bet_after_moving_to_pot` (#79): exact when
        // the sum fits (engine states keep it within the
        // chips issued at the deal), refused for a restored
        // state whose street bet plus the amount moved
        // overflows, so the credit neither wraps nor invents
        // chips.
        if dekki_ledger::move_to_pot_street_bet_credit_is_chosen(stack_debited) {
            state.street_bet[i] =
                dekki_ledger::street_bet_after_moving_to_pot(state.street_bet[i], amount)
                    .ok_or(Error::Overflow)?;
        } else {
            unreachable!("street-bet credit gate repeats the successful stack debit above")
        }
        // The contribution credit step is gated by the
        // Verus-proved
        // `move_to_pot_contribution_credit_is_chosen`
        // (#79): chosen exactly when the stack debit
        // succeeded, and never otherwise, so crediting
        // the contribution keys on the proved predicate
        // rather than the bare stack-debited half, whose
        // exact value it is. The debit above returns
        // early on refusal, so that half is necessarily
        // true when reached and the credit decision is
        // unchanged; the gate's not-chosen arm is
        // unreachable here. The contribution credit
        // itself is the Verus-proved
        // `contribution_after_moving_to_pot` (#79): exact when
        // the sum fits (engine states keep it within the
        // chips issued at the deal), refused for a restored
        // state whose contribution plus the amount moved
        // overflows, so the credit neither wraps nor invents
        // chips for the pot decomposition.
        if dekki_ledger::move_to_pot_contribution_credit_is_chosen(stack_debited) {
            state.contribution[i] =
                dekki_ledger::contribution_after_moving_to_pot(state.contribution[i], amount)
                    .ok_or(Error::Overflow)?;
        } else {
            unreachable!("contribution credit gate repeats the successful stack debit above")
        }
        // The success return step is gated by the
        // Verus-proved
        // `move_to_pot_success_return_is_chosen`
        // (#79): chosen exactly when the stack debit
        // succeeded, and never otherwise, so returning
        // success keys on the proved predicate rather
        // than the bare stack-debited half, whose exact
        // value it is. The debit above returns early on
        // refusal, so that half is necessarily true when
        // reached and the return decision is unchanged;
        // the gate's not-chosen arm is unreachable here.
        if dekki_ledger::move_to_pot_success_return_is_chosen(stack_debited) {
            Ok(())
        } else {
            unreachable!("success return gate repeats the successful stack debit above")
        }
    }

    /// Check a bet/raise to `target` and return `(additional_chips,
    /// is_full_raise)`.
    fn check_wager(&self, state: &State, seat: Seat, target: u64) -> Result<(u64, bool), Error> {
        let i = State::idx(seat);
        // The same Verus-proved `wager_may_be_offered` (#79)
        // the legal options offer by: the model's `MayRaise`
        // and other-`CanAct` guards in `WagerTo(p, target)`
        // (`spec/HoldemBetting.tla`), with distinctness from
        // the seat itself decided by the same Verus-proved
        // `seat_is_other` (#79). That with the target guard
        // below is the Verus-proved `wager_is_admissible`
        // (#79): a wager is admitted only when it may be
        // offered to a legal target, and never otherwise.
        // The target half still short-circuits on the
        // offered half, so the ceiling below is only
        // computed for a wager that may be offered, and
        // the errors still report the not-offered refusal
        // before the ceiling's overflow refusal before
        // the illegal-target refusal, so a wager failing
        // several halves keeps the existing error
        // precedence.
        let may_be_offered = dekki_ledger::wager_may_be_offered(
            state.may_raise(seat),
            state
                .can_act()
                .iter()
                .any(|&other| dekki_ledger::seat_is_other(u64::from(other.0), u64::from(seat.0))),
        );
        // The ceiling is the same Verus-proved `max_wager_target`
        // (#79) the legal options offer: the model's
        // `maxTarget == streetBet[p] + stack[p]` in
        // `WagerTo(p, target)`. A restored street bet plus stack
        // may overflow `u64` (see `legal_options`); refuse with
        // the typed overflow error.
        // The wager-ceiling computation decision
        // itself is likewise the Verus-proved
        // `wager_ceiling_is_chosen` (#79): chosen
        // exactly when a wager may be offered, and
        // never otherwise, so computing the ceiling
        // keys on the proved predicate rather than
        // the bare may-be-offered flag. The
        // absent-ceiling branch is likewise the
        // Verus-proved
        // `wager_ceiling_absent_is_chosen` (#79):
        // chosen exactly when no wager may be
        // offered, and never otherwise, so
        // computing no ceiling keys on the proved
        // predicate rather than the bare `else`
        // after the wager-ceiling branch. In its
        // `else if` the may-be-offered half is
        // therefore always false — fixed by the
        // wager-ceiling branch above it — so no
        // other combination reaches it; it is
        // kept as the proved, named decision, and
        // the trailing `else` is unreachable and
        // computes no ceiling defensively.
        let max_target = if dekki_ledger::wager_ceiling_is_chosen(may_be_offered) {
            Some(
                dekki_ledger::max_wager_target(state.street_bet[i], state.stacks[i])
                    .ok_or(Error::Overflow)?,
            )
        } else if dekki_ledger::wager_ceiling_absent_is_chosen(may_be_offered) {
            None
        } else {
            // Unreachable: the wager-ceiling branch above fixes
            // the may-be-offered half false here.
            debug_assert!(
                false,
                "wager-ceiling branch choice fell through: may_be_offered={may_be_offered}"
            );
            None
        };
        // The minimum full target is the same Verus-proved
        // `min_full_wager_target` (#79) the legal range offers:
        // the model's `minFullTarget == currentBet +
        // lastFullRaise`. The full-raise classification against
        // it runs below, once the wager is admissible.
        let min_full =
            dekki_ledger::min_full_wager_target(state.current_bet, state.last_full_raise);
        // The applied target guard is the Verus-proved
        // `wager_target_is_legal` (#79): the model's
        // `WagerTo(p, target)` guards — above `currentBet`, at most
        // `maxTarget`, and full or all-in. A restored street bet
        // may sit above `current_bet`; a target between them would
        // underflow `target - street_bet` below, so the predicate
        // also floors the target above the street bet. Engine
        // states have `street_bet <= current_bet < target`.
        // The refusal itself is the Verus-proved
        // `wager_refusal_is_chosen` (#79): chosen exactly
        // when the wager is not admissible (not
        // may-be-offered, or target not legal). It still
        // follows the max-target overflow refusal above,
        // so overflow precedence is preserved. The absent
        // wager-refusal branch is likewise the
        // Verus-proved `wager_refusal_absent_is_chosen`
        // (#79): chosen exactly when the wager is
        // admissible, and never otherwise, so computing
        // the additional chips below keys on the proved
        // predicate rather than the bare fallthrough
        // after the refusal branch. In its `else if` the
        // admissibility half is therefore always true
        // — determined by the refusal branch above it —
        // so no other combination reaches it; it is kept
        // as the proved, named decision, and the trailing
        // `else` is unreachable and computes the
        // additional chips defensively.
        let is_admissible = dekki_ledger::wager_is_admissible(
            may_be_offered,
            max_target.is_some_and(|max_target| {
                dekki_ledger::wager_target_is_legal(
                    target,
                    state.current_bet,
                    state.street_bet[i],
                    max_target,
                    min_full,
                )
            }),
        );
        if dekki_ledger::wager_refusal_is_chosen(is_admissible) {
            return Err(Error::IllegalAction);
        } else if dekki_ledger::wager_refusal_absent_is_chosen(is_admissible) {
            // Admissible wager: proceed to additional chips below.
        } else {
            // Unreachable: the refusal branch above
            // determines the admissibility half true here.
            debug_assert!(
                false,
                "wager refusal branch choice fell through: is_admissible={is_admissible}"
            );
        }
        // The additional-chips computation step is gated by
        // the Verus-proved
        // `check_wager_additional_chips_is_chosen`
        // (#79): chosen exactly when the wager is
        // admissible, and never otherwise, so computing
        // the additional chips keys on the proved
        // predicate rather than the bare admissible
        // half, whose exact value it is. The refusal
        // above returns early when not admissible, so
        // that half is necessarily true when reached and
        // the computation decision is unchanged; the
        // gate's not-chosen arm is unreachable here. The
        // chips the wager moves are the Verus-proved
        // `wager_additional_chips` (#79): the model's
        // `delta == target - streetBet[p]` in `WagerTo(p, target)`
        // (`spec/HoldemBetting.tla`). The legality guard above
        // floors the target above the street bet, so the amount
        // is always present here; the refusal keeps a restored
        // state from underflowing instead of panicking.
        let additional = if dekki_ledger::check_wager_additional_chips_is_chosen(is_admissible) {
            dekki_ledger::wager_additional_chips(target, state.street_bet[i])
                .ok_or(Error::IllegalAction)?
        } else {
            unreachable!("additional-chips gate repeats the admissible wager above")
        };
        // The full-raise classification step is gated by the
        // Verus-proved
        // `check_wager_full_raise_classification_is_chosen`
        // (#79): chosen exactly when the wager is
        // admissible, and never otherwise, so classifying
        // the wager keys on the proved predicate rather
        // than the bare admissible half, whose exact value
        // it is. The refusal above returns early when not
        // admissible, so that half is necessarily true when
        // reached and the classification decision is
        // unchanged; the gate's not-chosen arm is
        // unreachable here. The classification itself is
        // the Verus-proved `wager_is_full` (#79): the
        // model's `isFull == target >= minFullTarget`.
        let is_full =
            if dekki_ledger::check_wager_full_raise_classification_is_chosen(is_admissible) {
                dekki_ledger::wager_is_full(target, min_full)
            } else {
                unreachable!("full-raise classification gate repeats the admissible wager above")
            };
        // The success return step is gated by the
        // Verus-proved
        // `check_wager_success_return_is_chosen`
        // (#79): chosen exactly when the wager is
        // admissible, and never otherwise, so
        // returning success keys on the proved
        // predicate rather than the bare admissible
        // half, whose exact value it is. The refusal
        // above returns early when not admissible, so
        // that half is necessarily true when reached
        // and the return decision is unchanged; the
        // gate's not-chosen arm is unreachable here.
        if dekki_ledger::check_wager_success_return_is_chosen(is_admissible) {
            Ok((additional, is_full))
        } else {
            unreachable!("success return gate repeats the admissible wager above")
        }
    }

    /// Record a legal wager: update `current_bet`, `last_full_raise` for a
    /// full raise, and the aggressor tracking.
    fn apply_wager(&self, state: &mut State, seat: Seat, target: u64, full_raise: bool) {
        let i = State::idx(seat);
        // The recorded raise size is the Verus-proved
        // `next_last_full_raise` (#79): the model's
        // `newFullRaise == IF isFull THEN target - currentBet
        // ELSE lastFullRaise` in `WagerTo(p, target)`
        // (`spec/HoldemBetting.tla`) — a full wager resizes
        // `lastFullRaise` to its size over the current bet, a
        // short all-in leaves it unchanged. Read before
        // `current_bet` moves to `target` below.
        // The last-full-raise resize step is gated by
        // the Verus-proved
        // `apply_wager_last_full_raise_resize_is_chosen`
        // (#79): chosen exactly when the wager is a
        // full raise, and never otherwise, so resizing
        // `last_full_raise` keys on the proved
        // predicate rather than the bare full-raise
        // flag, whose exact value it is. A short
        // all-in leaves `last_full_raise` unchanged —
        // exactly what `next_last_full_raise` returns
        // for that arm — so skipping the assignment
        // there keeps the recorded raise size
        // identical. The absent-resize branch is likewise
        // the Verus-proved
        // `apply_wager_last_full_raise_resize_absent_is_chosen`
        // (#79): chosen exactly when the wager is not a
        // full raise, and never otherwise, so leaving
        // `last_full_raise` unchanged keys on the proved
        // predicate rather than the bare fallthrough
        // after the resize branch. In its `else if` the
        // full-raise half is therefore always false —
        // fixed by the resize branch above it — so no
        // other combination reaches it; it is kept as
        // the proved, named decision, and the trailing
        // `else` is unreachable and leaves
        // `last_full_raise` unchanged defensively.
        if dekki_ledger::apply_wager_last_full_raise_resize_is_chosen(full_raise) {
            state.last_full_raise = dekki_ledger::next_last_full_raise(
                full_raise,
                target,
                state.current_bet,
                state.last_full_raise,
            );
        } else if dekki_ledger::apply_wager_last_full_raise_resize_absent_is_chosen(full_raise) {
            // Short all-in: `last_full_raise` unchanged.
        } else {
            // Unreachable: the resize branch above fixes
            // the full-raise half false here.
            debug_assert!(
                false,
                "last-full-raise resize branch choice fell through: full_raise={full_raise}"
            );
        }
        // The current-bet update step is gated by
        // the Verus-proved
        // `apply_wager_current_bet_update_is_chosen`
        // (#79): chosen exactly when the wager
        // target sits above the current bet, and
        // never otherwise, so moving
        // `current_bet` up to the target keys on
        // the proved predicate rather than the
        // bare target-above-current-bet half,
        // whose exact value it is. `check_wager`
        // admits only targets above the current
        // bet, so that half is necessarily true
        // when reached and the update decision
        // is unchanged; the gate's not-chosen
        // arm is unreachable here and moves
        // `current_bet` defensively.
        if dekki_ledger::apply_wager_current_bet_update_is_chosen(target > state.current_bet) {
            state.current_bet = target;
        } else {
            // Unreachable: `check_wager` admits only
            // targets above the current bet.
            debug_assert!(
                false,
                "current-bet update gate fell through: target={target} current_bet={}",
                state.current_bet
            );
            state.current_bet = target;
        }
        // The street-bet update step is gated by
        // the Verus-proved
        // `apply_wager_street_bet_update_is_chosen`
        // (#79): chosen exactly when the wager
        // target equals the seat's street bet,
        // and never otherwise, so recording
        // `street_bet` at the target keys on
        // the proved predicate rather than the
        // bare target-equals-street-bet half,
        // whose exact value it is. Both callers
        // call `move_to_pot` first with the
        // delta up to the target, and
        // `move_to_pot` credits `street_bet` by
        // that amount, so `street_bet` already
        // equals the target when reached and
        // this step confirms it; that half is
        // necessarily true here and the update
        // decision is unchanged. The gate's
        // not-chosen arm is unreachable here
        // and moves `street_bet` defensively.
        if dekki_ledger::apply_wager_street_bet_update_is_chosen(target == state.street_bet[i]) {
            state.street_bet[i] = target;
        } else {
            // Unreachable: `move_to_pot` has already
            // credited `street_bet` up to the target.
            debug_assert!(
                false,
                "street-bet update gate fell through: target={target} street_bet={}",
                state.street_bet[i]
            );
            state.street_bet[i] = target;
        }
        // The last-acted-bet update step is
        // gated by the Verus-proved
        // `apply_wager_last_acted_bet_update_is_chosen`
        // (#79): chosen exactly when the
        // wager target equals the seat's
        // street bet, and never otherwise,
        // so recording `last_acted_bet` at
        // the target keys on the proved
        // predicate rather than the bare
        // target-equals-street-bet half,
        // whose exact value it is. The
        // street-bet update step just
        // above records `street_bet` at
        // the target in both of its arms
        // (and both callers call
        // `move_to_pot` first, which
        // credits `street_bet` up to the
        // target), so that half is
        // necessarily true here, the
        // marker recorded equals the
        // street bet, and the update
        // decision is unchanged. The
        // gate's not-chosen arm is
        // unreachable here and records
        // `last_acted_bet` defensively.
        if dekki_ledger::apply_wager_last_acted_bet_update_is_chosen(target == state.street_bet[i])
        {
            state.last_acted_bet[i] = Some(target);
        } else {
            // Unreachable: the street-bet update
            // above records `street_bet` at the
            // target.
            debug_assert!(
                false,
                "last-acted-bet update gate fell through: target={target} street_bet={}",
                state.street_bet[i]
            );
            state.last_acted_bet[i] = Some(target);
        }
        // The last-aggressor update step is
        // gated by the Verus-proved
        // `apply_wager_last_aggressor_update_is_chosen`
        // (#79): chosen exactly when the
        // wager target equals the current
        // bet, and never otherwise, so
        // recording `last_aggressor` as the
        // wagering seat keys on the proved
        // predicate rather than the bare
        // target-equals-current-bet half,
        // whose exact value it is. The
        // current-bet update step above
        // records `current_bet` at the
        // target in both of its arms, so
        // that half is necessarily true
        // here and the update decision is
        // unchanged. The gate's not-chosen
        // arm is unreachable here and
        // records `last_aggressor`
        // defensively.
        if dekki_ledger::apply_wager_last_aggressor_update_is_chosen(target == state.current_bet) {
            state.last_aggressor = Some(seat);
        } else {
            // Unreachable: the current-bet update
            // above records `current_bet` at the
            // target.
            debug_assert!(
                false,
                "last-aggressor update gate fell through: target={target} current_bet={}",
                state.current_bet
            );
            state.last_aggressor = Some(seat);
        }
        // Only a river wager records the river aggressor:
        // the Verus-proved `street_is_river` (#79), the
        // river-street predicate the street close below
        // also keys on, so the two checks cannot drift.
        // The river-aggressor recording branch itself is
        // likewise the Verus-proved
        // `river_aggressor_record_is_chosen` (#79): chosen
        // exactly when the wager is on the river, and
        // never otherwise, so recording the river
        // aggressor keys on the proved predicate rather
        // than the bare street-is-river flag. The
        // absent-record branch is likewise the
        // Verus-proved
        // `river_aggressor_record_absent_is_chosen`
        // (#79): chosen exactly when the wager is
        // not on the river, and never otherwise, so
        // recording no river aggressor keys on the
        // proved predicate rather than the bare
        // fallthrough after the river-aggressor
        // record branch. In its `else if` the
        // street-is-river half is therefore always
        // false — fixed by the record branch above
        // it — so no other combination reaches it;
        // it is kept as the proved, named decision,
        // and the trailing `else` is unreachable and
        // records no river aggressor defensively.
        let is_river = dekki_ledger::street_is_river(state.street == Street::River);
        if dekki_ledger::river_aggressor_record_is_chosen(is_river) {
            state.river_aggressor = Some(seat);
        } else if dekki_ledger::river_aggressor_record_absent_is_chosen(is_river) {
            // Non-river wager: no river aggressor recorded.
        } else {
            // Unreachable: the record branch above fixes
            // the street-is-river half false here.
            debug_assert!(
                false,
                "river-aggressor record branch choice fell through: is_river={is_river}"
            );
        }
    }

    /// Deal the board cards for the current street: burn one, then three
    /// on the flop or one on the turn/river.
    fn deal_board(&self, state: &State, cards: &mut HandCards) -> Result<(), Error> {
        // The burn card count is the Verus-proved
        // `burn_card_count` (#79): exactly one card burned
        // before the board cards on each board street, so
        // three burn cards leave the stock across the flop,
        // turn, and river. This runs only after advancing to
        // a board street, so preflop burns no card here.
        for _ in 0..dekki_ledger::burn_card_count() {
            cards.draw(Zone::Burn)?;
        }
        // The board card count is the Verus-proved
        // `board_card_count` (#79): three on the flop, one on
        // the turn and river, so the board totals five cards
        // by showdown. This runs only after advancing to a
        // board street, so a non-flop street here is exactly
        // the one-card turn or river. The flop-street input
        // is the Verus-proved `street_is_flop` (#79).
        let count = dekki_ledger::board_card_count(dekki_ledger::street_is_flop(
            state.street == Street::Flop,
        ));
        for _ in 0..count {
            cards.draw(Zone::Board)?;
        }
        Ok(())
    }

    /// Close streets until betting resumes or the hand ends. Called only
    /// when the current street is ready to close (model `CloseStreet`,
    /// executed atomically at the end of the closing command transaction).
    fn close_streets(
        &self,
        state: &mut State,
        cards: &mut HandCards,
        events: &mut Vec<Event>,
    ) -> Result<(), Error> {
        loop {
            debug_assert!(state.street_ready());
            // Uncalled excess returns to its owner before anything else.
            let excess = state.uncalled_excess();
            // The excess-return decision itself is the
            // Verus-proved `excess_return_is_chosen`
            // (#79): chosen exactly when the scan
            // reports an excess, and never otherwise,
            // so returning the excess keys on the
            // proved predicate rather than the bare
            // presence of the scan result, and a
            // street with no excess leaves every
            // stack and contribution exactly as
            // before. The absent excess-return
            // branch is likewise the Verus-proved
            // `excess_return_absent_is_chosen`
            // (#79): chosen exactly when the scan
            // reports no excess, and never
            // otherwise, so returning nothing keys
            // on the proved predicate rather than
            // the bare fallthrough after the
            // excess-return branch. In its
            // `else if` the excess-presence half
            // is therefore always false — fixed by
            // the excess-return branch above it —
            // so no other combination reaches it;
            // it is kept as the proved, named
            // decision, and the trailing `else`
            // is unreachable and returns nothing
            // defensively.
            let has_excess = excess.is_some();
            if dekki_ledger::excess_return_is_chosen(has_excess) {
                let (seat, amount) =
                    excess.expect("excess return chosen exactly when excess present");
                let i = State::idx(seat);
                // The stack credit is the Verus-proved
                // `stack_after_excess_return` (#79): exact when
                // the sum fits (engine states keep it within
                // the chips issued at the deal), refused for a
                // restored state whose stack plus the excess
                // returned overflows, so the return neither
                // wraps nor invents chips.
                state.stacks[i] = dekki_ledger::stack_after_excess_return(state.stacks[i], amount)
                    .ok_or(Error::Overflow)?;
                // The contribution debit beside it is the
                // Verus-proved `contribution_after_excess_debit`
                // (#79): exact when the excess fits within the
                // contribution it was escrowed into (engine
                // states keep it there), refused for a restored
                // state whose excess exceeds the contribution,
                // so the return neither wraps nor destroys
                // chips the pot still counts.
                state.contribution[i] =
                    dekki_ledger::contribution_after_excess_debit(state.contribution[i], amount)
                        .ok_or(Error::Overflow)?;
            } else if dekki_ledger::excess_return_absent_is_chosen(has_excess) {
                // No excess: no stack or contribution touched.
            } else {
                // Unreachable: the excess-return branch above
                // fixes the excess-presence half false here.
                debug_assert!(
                    false,
                    "excess-return branch choice fell through: has_excess={has_excess}"
                );
            }
            events.push(Event::StreetClosed {
                street: state.street,
                uncalled_return: excess,
            });
            // The fold-win decision is the Verus-proved
            // `is_fold_win` (#79): the model's `isFoldWin ==
            // Cardinality(Contenders(folded)) = 1` in
            // `CloseStreet` (`spec/HoldemBetting.tla`).
            // The fold-win settlement branch itself is
            // likewise the Verus-proved
            // `fold_win_is_chosen` (#79): chosen exactly
            // when it is a fold win, and never otherwise,
            // so settling the sole contender keys on the
            // proved predicate rather than the bare
            // is-fold-win flag. The absent fold-win
            // branch is likewise the Verus-proved
            // `fold_win_absent_is_chosen` (#79): chosen
            // exactly when it is not a fold win, and
            // never otherwise, so proceeding to the
            // street reset with multiple contenders
            // keys on the proved predicate rather than
            // the bare fallthrough after the settlement
            // branch. In its `else if` the fold-win
            // half is therefore always false —
            // determined by the settlement branch above
            // it — so no other combination reaches it;
            // it is kept as the proved, named decision,
            // and the trailing `else` is unreachable
            // and likewise proceeds to the street reset
            // defensively.
            let is_fold_win = dekki_ledger::is_fold_win(count_u64(state.contenders().len()));
            if dekki_ledger::fold_win_is_chosen(is_fold_win) {
                self.fold_win(state, events)?;
                return Ok(());
            } else if dekki_ledger::fold_win_absent_is_chosen(is_fold_win) {
                // Multiple contenders remain: the street
                // reset proceeds below.
            } else {
                // Unreachable: the settlement branch above
                // determines the fold-win half false here.
                debug_assert!(false, "fold win branch choice fell through");
            }
            // Reset the street. The river aggressor is NOT reset here:
            // showdown (below) reads it to order the reveal, so it
            // survives the river close and is cleared when the next
            // street starts instead (it is only ever set during river
            // betting, and the next hand's deal resets it too).
            // The street-bet reset step is
            // gated by the Verus-proved
            // `close_streets_street_bet_reset_is_chosen`
            // (#79): chosen exactly when
            // multiple contenders remain,
            // and never otherwise, so
            // clearing every seat's
            // `street_bet` keys on the
            // proved predicate rather than
            // the bare
            // multiple-contenders-remain
            // half, whose exact value it
            // is. The fold-win branch
            // above returns when a sole
            // contender remains, so that
            // half is necessarily true
            // here and the reset decision
            // is unchanged. The gate's
            // not-chosen arm is
            // unreachable here and clears
            // `street_bet` defensively.
            if dekki_ledger::close_streets_street_bet_reset_is_chosen(!is_fold_win) {
                state.street_bet = [0; MAX_SEATS];
            } else {
                // Unreachable: the fold-win branch
                // above returns for a sole contender.
                debug_assert!(
                    false,
                    "street-bet reset gate fell through: is_fold_win={is_fold_win}"
                );
                state.street_bet = [0; MAX_SEATS];
            }
            // The current-bet reset step is
            // gated by the Verus-proved
            // `close_streets_current_bet_reset_is_chosen`
            // (#79): chosen exactly when
            // multiple contenders remain,
            // and never otherwise, so
            // clearing `current_bet` keys
            // on the proved predicate
            // rather than the bare
            // multiple-contenders-remain
            // half, whose exact value it
            // is. The fold-win branch
            // above returns when a sole
            // contender remains, so that
            // half is necessarily true
            // here and the reset decision
            // is unchanged. The gate's
            // not-chosen arm is
            // unreachable here and clears
            // `current_bet` defensively.
            if dekki_ledger::close_streets_current_bet_reset_is_chosen(!is_fold_win) {
                state.current_bet = 0;
            } else {
                // Unreachable: the fold-win branch
                // above returns for a sole contender.
                debug_assert!(
                    false,
                    "current-bet reset gate fell through: is_fold_win={is_fold_win}"
                );
                state.current_bet = 0;
            }
            // The last-full-raise reset step is
            // gated by the Verus-proved
            // `close_streets_last_full_raise_reset_is_chosen`
            // (#79): chosen exactly when
            // multiple contenders remain,
            // and never otherwise, so
            // restoring `last_full_raise`
            // to the big blind keys on
            // the proved predicate rather
            // than the bare
            // multiple-contenders-remain
            // half, whose exact value it
            // is. The fold-win branch
            // above returns when a sole
            // contender remains, so that
            // half is necessarily true
            // here and the reset decision
            // is unchanged. The gate's
            // not-chosen arm is
            // unreachable here and
            // restores `last_full_raise`
            // defensively.
            if dekki_ledger::close_streets_last_full_raise_reset_is_chosen(!is_fold_win) {
                state.last_full_raise = state.config.big_blind;
            } else {
                // Unreachable: the fold-win branch
                // above returns for a sole contender.
                debug_assert!(
                    false,
                    "last-full-raise reset gate fell through: is_fold_win={is_fold_win}"
                );
                state.last_full_raise = state.config.big_blind;
            }
            // The last-acted-bet reset step is
            // gated by the Verus-proved
            // `close_streets_last_acted_bet_reset_is_chosen`
            // (#79): chosen exactly when
            // multiple contenders remain,
            // and never otherwise, so
            // clearing every seat's
            // `last_acted_bet` keys on
            // the proved predicate
            // rather than the bare
            // multiple-contenders-remain
            // half, whose exact value it
            // is. The fold-win branch
            // above returns when a sole
            // contender remains, so that
            // half is necessarily true
            // here and the reset decision
            // is unchanged. The gate's
            // not-chosen arm is
            // unreachable here and clears
            // `last_acted_bet`
            // defensively.
            if dekki_ledger::close_streets_last_acted_bet_reset_is_chosen(!is_fold_win) {
                state.last_acted_bet = [None; MAX_SEATS];
            } else {
                // Unreachable: the fold-win branch
                // above returns for a sole contender.
                debug_assert!(
                    false,
                    "last-acted-bet reset gate fell through: is_fold_win={is_fold_win}"
                );
                state.last_acted_bet = [None; MAX_SEATS];
            }
            // The last-aggressor reset step is
            // gated by the Verus-proved
            // `close_streets_last_aggressor_reset_is_chosen`
            // (#79): chosen exactly when
            // multiple contenders remain,
            // and never otherwise, so
            // clearing `last_aggressor`
            // keys on the proved predicate
            // rather than the bare
            // multiple-contenders-remain
            // half, whose exact value it
            // is. The fold-win branch
            // above returns when a sole
            // contender remains, so that
            // half is necessarily true
            // here and the reset decision
            // is unchanged. The gate's
            // not-chosen arm is
            // unreachable here and clears
            // `last_aggressor`
            // defensively.
            if dekki_ledger::close_streets_last_aggressor_reset_is_chosen(!is_fold_win) {
                state.last_aggressor = None;
            } else {
                // Unreachable: the fold-win branch
                // above returns for a sole contender.
                debug_assert!(
                    false,
                    "last-aggressor reset gate fell through: is_fold_win={is_fold_win}"
                );
                state.last_aggressor = None;
            }
            // Only a river close goes to showdown instead
            // of advancing: the Verus-proved
            // `street_is_river` (#79), the same
            // river-street predicate `apply_wager` keys
            // the river-aggressor recording on. The
            // river-close showdown branch itself is
            // likewise the Verus-proved
            // `river_showdown_is_chosen` (#79): chosen
            // exactly when the closing street is the
            // river, and never otherwise, so going to
            // showdown keys on the proved predicate
            // rather than the bare street-is-river flag.
            // The absent river-showdown branch is
            // likewise the Verus-proved
            // `river_showdown_absent_is_chosen` (#79):
            // chosen exactly when the closing street
            // is not the river, and never otherwise, so
            // advancing to the next street keys on the
            // proved predicate rather than the bare
            // fallthrough after the showdown branch. In
            // its `else if` the street-is-river half is
            // therefore always false — determined by
            // the showdown branch above it — so no
            // other combination reaches it; it is kept
            // as the proved, named decision, and the
            // trailing `else` is unreachable and
            // likewise advances to the next street
            // defensively.
            let is_river = dekki_ledger::street_is_river(state.street == Street::River);
            if dekki_ledger::river_showdown_is_chosen(is_river) {
                self.showdown(state, cards, events)?;
                return Ok(());
            } else if dekki_ledger::river_showdown_absent_is_chosen(is_river) {
                // Non-river close: the next street is
                // dealt below.
            } else {
                // Unreachable: the showdown branch above
                // determines the street-is-river half
                // false here.
                debug_assert!(false, "river showdown branch choice fell through");
            }
            // The river-aggressor reset step is
            // gated by the Verus-proved
            // `close_streets_river_aggressor_reset_is_chosen`
            // (#79): chosen exactly when
            // the closing street is not
            // the river, and never
            // otherwise, so clearing
            // `river_aggressor` keys on
            // the proved predicate rather
            // than the bare
            // street-is-not-river half,
            // whose exact value it is.
            // The river-showdown branch
            // above returns for a river
            // close, so that half is
            // necessarily true here and
            // the reset decision is
            // unchanged. The gate's
            // not-chosen arm is
            // unreachable here and clears
            // `river_aggressor`
            // defensively.
            if dekki_ledger::close_streets_river_aggressor_reset_is_chosen(!is_river) {
                state.river_aggressor = None;
            } else {
                // Unreachable: the river-showdown branch
                // above returns for a river close.
                debug_assert!(
                    false,
                    "river-aggressor reset gate fell through: is_river={is_river}"
                );
                state.river_aggressor = None;
            }
            // The street-advance step is
            // gated by the Verus-proved
            // `close_streets_street_advance_is_chosen`
            // (#79): chosen exactly when
            // the closing street is not
            // the river, and never
            // otherwise, so advancing
            // `street` to the next
            // street keys on the proved
            // predicate rather than the
            // bare street-is-not-river
            // half, whose exact value it
            // is. The river-showdown
            // branch above returns for a
            // river close, so that half
            // is necessarily true here
            // and the advance decision is
            // unchanged. The gate's
            // not-chosen arm is
            // unreachable here and
            // advances `street`
            // defensively.
            let next_street = match state.street {
                Street::Preflop => Street::Flop,
                Street::Flop => Street::Turn,
                Street::Turn => Street::River,
                Street::River => unreachable!("river handled above"),
            };
            if dekki_ledger::close_streets_street_advance_is_chosen(!is_river) {
                state.street = next_street;
            } else {
                // Unreachable: the river-showdown branch
                // above returns for a river close.
                debug_assert!(
                    false,
                    "street-advance gate fell through: is_river={is_river}"
                );
                state.street = next_street;
            }
            // The board-deal step is
            // gated by the Verus-proved
            // `close_streets_board_deal_is_chosen`
            // (#79): chosen exactly when
            // the closing street is not
            // the river, and never
            // otherwise, so dealing the
            // board for the newly
            // advanced street keys on
            // the proved predicate
            // rather than the bare
            // street-is-not-river half,
            // whose exact value it is.
            // The river-showdown branch
            // above returns for a river
            // close, so that half is
            // necessarily true here and
            // the board-deal decision is
            // unchanged. The gate's
            // not-chosen arm is
            // unreachable here and
            // deals the board
            // defensively.
            if dekki_ledger::close_streets_board_deal_is_chosen(!is_river) {
                self.deal_board(state, cards)?;
            } else {
                // Unreachable: the river-showdown branch
                // above returns for a river close.
                debug_assert!(false, "board-deal gate fell through: is_river={is_river}");
                self.deal_board(state, cards)?;
            }
            // The BoardDealt event step is
            // gated by the Verus-proved
            // `close_streets_board_dealt_event_is_chosen`
            // (#79): chosen exactly when
            // the closing street is not
            // the river, and never
            // otherwise, so recording the
            // BoardDealt event for the
            // newly advanced street keys
            // on the proved predicate
            // rather than the bare
            // street-is-not-river half,
            // whose exact value it is.
            // The river-showdown branch
            // above returns for a river
            // close, so that half is
            // necessarily true here and
            // the BoardDealt-event
            // decision is unchanged. The
            // gate's not-chosen arm is
            // unreachable here and
            // records the event
            // defensively.
            if dekki_ledger::close_streets_board_dealt_event_is_chosen(!is_river) {
                events.push(Event::BoardDealt {
                    street: state.street,
                });
            } else {
                // Unreachable: the river-showdown branch
                // above returns for a river close.
                debug_assert!(
                    false,
                    "board-dealt-event gate fell through: is_river={is_river}"
                );
                events.push(Event::BoardDealt {
                    street: state.street,
                });
            }
            // The resume-versus-runout decision is the
            // Verus-proved `betting_resumes` (#79): the model's
            // `CloseStreet` next-street `NeedsAction` set
            // (`spec/HoldemBetting.tla`) is exactly the
            // `CanAct` seats when at least two contenders hold
            // chips, and empty — the all-in runout below —
            // otherwise. The betting-resumption branch
            // itself is likewise the Verus-proved
            // `betting_resumption_is_chosen` (#79):
            // chosen exactly when betting resumes, and
            // never otherwise, so seating the turn keys
            // on the proved predicate rather than the
            // bare betting-resumes flag.
            // The all-in runout branch is likewise the
            // Verus-proved `all_in_runout_is_chosen`
            // (#79): chosen exactly when betting does
            // not resume on the new street, and never
            // otherwise, so running the board out keys
            // on the proved predicate rather than the
            // bare fallthrough after the
            // betting-resumption branch. In its
            // `else if` the betting-resumes half is
            // therefore always false — fixed by the
            // betting-resumption branch above it — so
            // no other combination reaches it; it is
            // kept as the proved, named decision, and
            // the trailing `else` is unreachable and
            // falls through to the runout the same way
            // defensively.
            let resumes = dekki_ledger::betting_resumes(count_u64(state.can_act().len()));
            if dekki_ledger::betting_resumption_is_chosen(resumes) {
                // The turn-seating step is
                // gated by the Verus-proved
                // `close_streets_turn_seating_is_chosen`
                // (#79): chosen exactly when
                // betting resumes on the
                // newly advanced street,
                // and never otherwise, so
                // seating the turn at the
                // first seat needing action
                // clockwise from the button
                // keys on the proved
                // predicate rather than the
                // bare betting-resumes half,
                // whose exact value it is.
                // The betting-resumption
                // branch around it is only
                // entered when betting
                // resumes, so that half is
                // necessarily true here and
                // the turn-seating decision
                // is unchanged. The gate's
                // not-chosen arm is
                // unreachable here and
                // seats the turn
                // defensively.
                if dekki_ledger::close_streets_turn_seating_is_chosen(resumes) {
                    let first = state.next_clockwise(state.button);
                    state.turn = state.first_clockwise_from(first, &state.needs_action());
                } else {
                    // Unreachable: the betting-resumption
                    // branch is only entered when betting
                    // resumes.
                    debug_assert!(false, "turn-seating gate fell through: resumes={resumes}");
                    let first = state.next_clockwise(state.button);
                    state.turn = state.first_clockwise_from(first, &state.needs_action());
                }
                // The resumption-return step is
                // gated by the Verus-proved
                // `close_streets_resumption_return_is_chosen`
                // (#79): chosen exactly when
                // betting resumes on the
                // newly advanced street,
                // and never otherwise, so
                // returning success after
                // seating the turn keys on
                // the proved predicate
                // rather than the bare
                // betting-resumes half,
                // whose exact value it is.
                // The betting-resumption
                // branch around it is only
                // entered when betting
                // resumes, so that half is
                // necessarily true here and
                // the return decision is
                // unchanged. The gate's
                // not-chosen arm is
                // unreachable here and
                // returns success
                // defensively.
                if dekki_ledger::close_streets_resumption_return_is_chosen(resumes) {
                    return Ok(());
                } else {
                    // Unreachable: the betting-resumption
                    // branch is only entered when betting
                    // resumes.
                    debug_assert!(
                        false,
                        "resumption-return gate fell through: resumes={resumes}"
                    );
                    return Ok(());
                }
            } else if dekki_ledger::all_in_runout_is_chosen(resumes) {
                // The runout-continuation step is
                // gated by the Verus-proved
                // `close_streets_runout_continuation_is_chosen`
                // (#79): chosen exactly when
                // betting does not resume on
                // the newly advanced street,
                // and never otherwise, so
                // falling through to the next
                // loop iteration to close the
                // new street at once keys on
                // the proved predicate rather
                // than the bare
                // betting-does-not-resume half,
                // whose exact value it is.
                // The all-in runout branch
                // around it is only entered
                // when betting does not
                // resume, so that half is
                // necessarily true here and
                // the continuation decision is
                // unchanged. The gate's
                // not-chosen arm is
                // unreachable here and falls
                // through to the next loop
                // iteration defensively.
                if dekki_ledger::close_streets_runout_continuation_is_chosen(!resumes) {
                    // All-in runout: the new street closes at once.
                } else {
                    // Unreachable: the all-in runout
                    // branch is only entered when betting
                    // does not resume.
                    debug_assert!(
                        false,
                        "runout-continuation gate fell through: resumes={resumes}"
                    );
                }
            } else {
                // Unreachable: the betting-resumption
                // branch above fixes the betting-resumes
                // half false here.
                debug_assert!(
                    false,
                    "all-in runout branch choice fell through: resumes={resumes}"
                );
            }
        }
    }

    /// Settle a fold win: the sole contender takes the whole pot.
    fn fold_win(&self, state: &mut State, events: &mut Vec<Event>) -> Result<(), Error> {
        let contenders = state.contenders();
        // The fold-win half the
        // contribution-clearing gate
        // below keys on: the
        // Verus-proved `is_fold_win`
        // (#79) over the contender
        // count, exactly the
        // decision `close_streets`
        // made to call this
        // settlement, so it is
        // necessarily true here.
        let is_fold_win = dekki_ledger::is_fold_win(count_u64(contenders.len()));
        let winner = contenders
            .into_iter()
            .next()
            .expect("fold win has one contender");
        // The pot total is accumulated through the
        // Verus-proved `fold_win_pot_after_contribution`
        // (#79): each step adds exactly one seat's
        // contribution (folded seats' included), exact
        // within the chips issued at the deal and refused
        // for a restored state whose contributions sum past
        // `u64`, so the amount paid neither wraps nor
        // invents chips.
        let amount = state
            .contribution
            .iter()
            .try_fold(0u64, |sum, &chips| {
                dekki_ledger::fold_win_pot_after_contribution(sum, chips)
            })
            .ok_or(Error::Overflow)?;
        let i = State::idx(winner);
        // The whole-pot credit is the Verus-proved
        // `stack_after_fold_win` (#79): exact when the stack
        // plus the pot fits (engine states keep both within
        // the chips issued at the deal), refused for a
        // restored state whose sum overflows, so the payout
        // neither wraps nor invents chips.
        state.stacks[i] =
            dekki_ledger::stack_after_fold_win(state.stacks[i], amount).ok_or(Error::Overflow)?;
        // The contribution-clearing step is
        // gated by the Verus-proved
        // `fold_win_contribution_clear_is_chosen`
        // (#79): chosen exactly when
        // it is a fold win, and never
        // otherwise, so clearing every
        // seat's `contribution` after
        // the whole-pot credit keys on
        // the proved predicate rather
        // than the bare fold-win half,
        // whose exact value it is.
        // This settlement is only
        // called from the fold-win
        // branch in `close_streets`
        // when a sole contender
        // remains, so that half is
        // necessarily true here and
        // the clearing decision is
        // unchanged. The gate's
        // not-chosen arm is
        // unreachable here and clears
        // `contribution` defensively.
        if dekki_ledger::fold_win_contribution_clear_is_chosen(is_fold_win) {
            state.contribution = [0; MAX_SEATS];
        } else {
            // Unreachable: this settlement is
            // only called for a sole contender.
            debug_assert!(
                false,
                "contribution-clear gate fell through: is_fold_win={is_fold_win}"
            );
            state.contribution = [0; MAX_SEATS];
        }
        // The street-bet-clearing step is
        // gated by the Verus-proved
        // `fold_win_street_bet_clear_is_chosen`
        // (#79): chosen exactly when
        // it is a fold win, and never
        // otherwise, so clearing every
        // seat's `street_bet` after the
        // contribution clearing keys on
        // the proved predicate rather
        // than the bare fold-win half,
        // whose exact value it is.
        // This settlement is only
        // called from the fold-win
        // branch in `close_streets`
        // when a sole contender
        // remains, so that half is
        // necessarily true here and
        // the clearing decision is
        // unchanged. The gate's
        // not-chosen arm is
        // unreachable here and clears
        // `street_bet` defensively.
        if dekki_ledger::fold_win_street_bet_clear_is_chosen(is_fold_win) {
            state.street_bet = [0; MAX_SEATS];
        } else {
            // Unreachable: this settlement is
            // only called for a sole contender.
            debug_assert!(
                false,
                "street-bet-clear gate fell through: is_fold_win={is_fold_win}"
            );
            state.street_bet = [0; MAX_SEATS];
        }
        // The current-bet-clearing step is
        // gated by the Verus-proved
        // `fold_win_current_bet_clear_is_chosen`
        // (#79): chosen exactly when
        // it is a fold win, and never
        // otherwise, so clearing
        // `current_bet` after the
        // street-bet clearing keys on
        // the proved predicate rather
        // than the bare fold-win half,
        // whose exact value it is.
        // This settlement is only
        // called from the fold-win
        // branch in `close_streets`
        // when a sole contender
        // remains, so that half is
        // necessarily true here and
        // the clearing decision is
        // unchanged. The gate's
        // not-chosen arm is
        // unreachable here and clears
        // `current_bet` defensively.
        if dekki_ledger::fold_win_current_bet_clear_is_chosen(is_fold_win) {
            state.current_bet = 0;
        } else {
            // Unreachable: this settlement is
            // only called for a sole contender.
            debug_assert!(
                false,
                "current-bet-clear gate fell through: is_fold_win={is_fold_win}"
            );
            state.current_bet = 0;
        }
        // The turn-clearing step is
        // gated by the Verus-proved
        // `fold_win_turn_clear_is_chosen`
        // (#79): chosen exactly when
        // it is a fold win, and never
        // otherwise, so clearing
        // `turn` after the
        // current-bet clearing keys on
        // the proved predicate rather
        // than the bare fold-win half,
        // whose exact value it is.
        // This settlement is only
        // called from the fold-win
        // branch in `close_streets`
        // when a sole contender
        // remains, so that half is
        // necessarily true here and
        // the clearing decision is
        // unchanged. The gate's
        // not-chosen arm is
        // unreachable here and clears
        // `turn` defensively.
        if dekki_ledger::fold_win_turn_clear_is_chosen(is_fold_win) {
            state.turn = None;
        } else {
            // Unreachable: this settlement is
            // only called for a sole contender.
            debug_assert!(
                false,
                "turn-clear gate fell through: is_fold_win={is_fold_win}"
            );
            state.turn = None;
        }
        // The phase-completing step is
        // gated by the Verus-proved
        // `fold_win_phase_complete_is_chosen`
        // (#79): chosen exactly when
        // it is a fold win, and never
        // otherwise, so completing
        // `phase` after the
        // turn clearing keys on
        // the proved predicate rather
        // than the bare fold-win half,
        // whose exact value it is.
        // This settlement is only
        // called from the fold-win
        // branch in `close_streets`
        // when a sole contender
        // remains, so that half is
        // necessarily true here and
        // the completing decision is
        // unchanged. The gate's
        // not-chosen arm is
        // unreachable here and completes
        // `phase` defensively.
        if dekki_ledger::fold_win_phase_complete_is_chosen(is_fold_win) {
            state.phase = Phase::Complete;
        } else {
            // Unreachable: this settlement is
            // only called for a sole contender.
            debug_assert!(
                false,
                "phase-complete gate fell through: is_fold_win={is_fold_win}"
            );
            state.phase = Phase::Complete;
        }
        // The outcome-recording step is
        // gated by the Verus-proved
        // `fold_win_outcome_record_is_chosen`
        // (#79): chosen exactly when
        // it is a fold win, and never
        // otherwise, so recording
        // `outcome` after the
        // phase completing keys on
        // the proved predicate rather
        // than the bare fold-win half,
        // whose exact value it is.
        // This settlement is only
        // called from the fold-win
        // branch in `close_streets`
        // when a sole contender
        // remains, so that half is
        // necessarily true here and
        // the recording decision is
        // unchanged. The gate's
        // not-chosen arm is
        // unreachable here and records
        // `outcome` defensively.
        if dekki_ledger::fold_win_outcome_record_is_chosen(is_fold_win) {
            state.outcome = Some(Outcome::FoldWin { winner, amount });
        } else {
            // Unreachable: this settlement is
            // only called for a sole contender.
            debug_assert!(
                false,
                "outcome-record gate fell through: is_fold_win={is_fold_win}"
            );
            state.outcome = Some(Outcome::FoldWin { winner, amount });
        }
        // The event-recording step is
        // gated by the Verus-proved
        // `fold_win_event_record_is_chosen`
        // (#79): chosen exactly when
        // it is a fold win, and never
        // otherwise, so recording
        // the fold-win event after the
        // outcome recording keys on
        // the proved predicate rather
        // than the bare fold-win half,
        // whose exact value it is.
        // This settlement is only
        // called from the fold-win
        // branch in `close_streets`
        // when a sole contender
        // remains, so that half is
        // necessarily true here and
        // the recording decision is
        // unchanged. The gate's
        // not-chosen arm is
        // unreachable here and records
        // the event defensively.
        if dekki_ledger::fold_win_event_record_is_chosen(is_fold_win) {
            events.push(Event::FoldWin { winner, amount });
        } else {
            // Unreachable: this settlement is
            // only called for a sole contender.
            debug_assert!(
                false,
                "event-record gate fell through: is_fold_win={is_fold_win}"
            );
            events.push(Event::FoldWin { winner, amount });
        }
        // The success-return step is
        // gated by the Verus-proved
        // `fold_win_success_return_is_chosen`
        // (#79): chosen exactly when
        // it is a fold win, and never
        // otherwise, so returning
        // success after the
        // event recording keys on
        // the proved predicate rather
        // than the bare fold-win half,
        // whose exact value it is.
        // This settlement is only
        // called from the fold-win
        // branch in `close_streets`
        // when a sole contender
        // remains, so that half is
        // necessarily true here and
        // the return decision is
        // unchanged. The gate's
        // not-chosen arm is
        // unreachable here and returns
        // success defensively.
        if dekki_ledger::fold_win_success_return_is_chosen(is_fold_win) {
            Ok(())
        } else {
            // Unreachable: this settlement is
            // only called for a sole contender.
            debug_assert!(
                false,
                "success-return gate fell through: is_fold_win={is_fold_win}"
            );
            Ok(())
        }
    }

    /// Settle a showdown: evaluate, decompose pots, credit stacks.
    fn showdown(
        &self,
        state: &mut State,
        cards: &HandCards,
        events: &mut Vec<Event>,
    ) -> Result<(), Error> {
        let contenders = state.contenders();
        let board_cards = cards.cards_in(Zone::Board);
        // Board completeness is the Verus-proved
        // `board_is_complete` (#79): exactly five community
        // cards (flop 3 + turn 1 + river 1) before showdown
        // evaluation reads them, so a short or over-dealt
        // board refuses here rather than at the conversion.
        // The refusal is likewise the Verus-proved
        // `board_refusal_is_chosen` (#79): chosen exactly
        // when the board is not complete, and never
        // otherwise. It sits before the hole-hand checks
        // below, so a showdown failing several halves keeps
        // the existing error precedence. The absent
        // board-refusal branch is likewise the
        // Verus-proved `board_refusal_absent_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so converting
        // the board below keys on the proved predicate
        // rather than the bare fallthrough after the
        // refusal branch. In its `else if` the
        // board-complete half is therefore always true
        // — determined by the refusal branch above it —
        // so no other combination reaches it; it is kept
        // as the proved, named decision, and the trailing
        // `else` is unreachable and proceeds to the
        // conversion defensively.
        let board_complete = dekki_ledger::board_is_complete(count_u64(board_cards.len()));
        if dekki_ledger::board_refusal_is_chosen(board_complete) {
            return Err(Error::IllegalAction);
        } else if dekki_ledger::board_refusal_absent_is_chosen(board_complete) {
            // Complete board: proceed to conversion below.
        } else {
            // Unreachable: the refusal branch above
            // determines the board-complete half true here.
            debug_assert!(
                false,
                "board refusal branch choice fell through: board_complete={board_complete}"
            );
        }
        // The board-conversion step is gated by the
        // Verus-proved `showdown_board_conversion_is_chosen`
        // (#79): chosen exactly when the board is complete,
        // and never otherwise, so converting the five
        // community cards to the fixed board array keys on
        // the proved predicate rather than the bare
        // board-complete half, whose exact value it is.
        // The board-refusal branch above returns for an
        // incomplete board, so that half is necessarily
        // true here and the conversion decision is
        // unchanged. The gate's not-chosen arm is
        // unreachable here and converts defensively.
        let board: [Card; 5] = if dekki_ledger::showdown_board_conversion_is_chosen(board_complete)
        {
            board_cards.try_into().map_err(|_| Error::IllegalAction)?
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "board-conversion gate fell through: board_complete={board_complete}"
            );
            board_cards.try_into().map_err(|_| Error::IllegalAction)?
        };
        let mut hole = Vec::with_capacity(contenders.len());
        for &seat in &contenders {
            let hand = cards.cards_in(Zone::Hand(seat));
            // Hole-hand completeness is the Verus-proved
            // `hole_hand_is_complete` (#79): exactly two hole
            // cards per contender before showdown evaluation
            // reads them, so a short or over-dealt hand refuses
            // here rather than at the conversion — the
            // hole-card sibling of the board check above.
            // The refusal is likewise the Verus-proved
            // `hole_hand_refusal_is_chosen` (#79): chosen
            // exactly when the hole hand is not complete,
            // and never otherwise. It sits after the board
            // check above, so a showdown failing several
            // halves keeps the existing error precedence. The
            // absent hole-hand-refusal branch is likewise the
            // Verus-proved
            // `hole_hand_refusal_absent_is_chosen` (#79):
            // chosen exactly when the hole hand is complete,
            // and never otherwise, so converting the hand
            // below keys on the proved predicate rather than
            // the bare fallthrough after the refusal branch.
            // In its `else if` the hole-hand-complete half is
            // therefore always true — determined by the
            // refusal branch above it — so no other
            // combination reaches it; it is kept as the
            // proved, named decision, and the trailing `else`
            // is unreachable and proceeds to the conversion
            // defensively.
            let hole_hand_complete = dekki_ledger::hole_hand_is_complete(count_u64(hand.len()));
            if dekki_ledger::hole_hand_refusal_is_chosen(hole_hand_complete) {
                return Err(Error::IllegalAction);
            } else if dekki_ledger::hole_hand_refusal_absent_is_chosen(hole_hand_complete) {
                // Complete hole hand: proceed to conversion below.
            } else {
                // Unreachable: the refusal branch above
                // determines the hole-hand-complete half true here.
                debug_assert!(
                    false,
                    "hole hand refusal branch choice fell through: hole_hand_complete={hole_hand_complete}"
                );
            }
            // The hole-hand conversion step is gated by
            // the Verus-proved
            // `showdown_hole_hand_conversion_is_chosen`
            // (#79): chosen exactly when the hole hand is
            // complete, and never otherwise, so converting
            // the two hole cards to the fixed pair array
            // keys on the proved predicate rather than the
            // bare hole-hand-complete half, whose exact
            // value it is. The hole-hand-refusal branch
            // above returns for an incomplete hand, so that
            // half is necessarily true here and the
            // conversion decision is unchanged. The gate's
            // not-chosen arm is unreachable here and
            // converts defensively.
            let pair: [Card; 2] =
                if dekki_ledger::showdown_hole_hand_conversion_is_chosen(hole_hand_complete) {
                    hand.try_into().map_err(|_| Error::IllegalAction)?
                } else {
                    // Unreachable: the hole-hand-refusal branch
                    // above returns for an incomplete hand.
                    debug_assert!(
                        false,
                        "hole-hand-conversion gate fell through: \
                         hole_hand_complete={hole_hand_complete}"
                    );
                    hand.try_into().map_err(|_| Error::IllegalAction)?
                };
            // The hole-hand record step is gated by the
            // Verus-proved
            // `showdown_hole_hand_record_is_chosen`
            // (#79): chosen exactly when the hole hand is
            // complete, and never otherwise, so recording
            // the converted pair among the hole hands
            // evaluation reads keys on the proved
            // predicate rather than the bare
            // hole-hand-complete half, whose exact value
            // it is. The hole-hand-refusal branch above
            // returns for an incomplete hand, so that
            // half is necessarily true here and the record
            // decision is unchanged. The gate's
            // not-chosen arm is unreachable here and
            // records defensively.
            if dekki_ledger::showdown_hole_hand_record_is_chosen(hole_hand_complete) {
                hole.push((seat, pair));
            } else {
                // Unreachable: the hole-hand-refusal branch
                // above returns for an incomplete hand.
                debug_assert!(
                    false,
                    "hole-hand-record gate fell through: \
                     hole_hand_complete={hole_hand_complete}"
                );
                hole.push((seat, pair));
            }
        }
        // The all-in showdown decision is the Verus-proved
        // `showdown_is_all_in` (#79): no contender holds
        // chips (the model's `CanAct` set,
        // `spec/HoldemBetting.tla`, is empty), so every
        // contender reveals and none may muck
        // (`docs/rules/holdem.md` section 5). `can_act`
        // counts exactly the contenders holding chips, so
        // this matches the previous all-stacks-zero scan,
        // folded seats' chips excluded either way.
        let all_in = dekki_ledger::showdown_is_all_in(count_u64(state.can_act().len()));
        // The showdown evaluation step is gated by the
        // Verus-proved `showdown_evaluation_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so evaluating
        // the contenders' hole hands against the board
        // keys on the proved predicate rather than the
        // bare board-complete half, whose exact value
        // it is. The board-refusal branch above returns
        // for an incomplete board, so that half is
        // necessarily true here and the evaluation
        // decision is unchanged. The gate's not-chosen
        // arm is unreachable here and evaluates
        // defensively.
        let result = if dekki_ledger::showdown_evaluation_is_chosen(board_complete) {
            evaluate_showdown(
                &contenders,
                &hole,
                &board,
                state.button,
                state.river_aggressor,
                all_in,
                state.seats(),
            )?
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "showdown-evaluation gate fell through: \
                 board_complete={board_complete}"
            );
            evaluate_showdown(
                &contenders,
                &hole,
                &board,
                state.button,
                state.river_aggressor,
                all_in,
                state.seats(),
            )?
        };
        // The contributions-listing step is gated by the
        // Verus-proved
        // `showdown_contributions_listing_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so listing each
        // seat's contribution for pot decomposition keys
        // on the proved predicate rather than the bare
        // board-complete half, whose exact value it is.
        // The board-refusal branch above returns for an
        // incomplete board, so that half is necessarily
        // true here and the listing decision is
        // unchanged. The gate's not-chosen arm is
        // unreachable here and lists defensively.
        let contributions: Vec<(Seat, u64)> =
            if dekki_ledger::showdown_contributions_listing_is_chosen(board_complete) {
                (1..=state.seats())
                    .map(|n| (Seat(n), state.contribution[State::idx(Seat(n))]))
                    .collect()
            } else {
                // Unreachable: the board-refusal branch above
                // returns for an incomplete board.
                debug_assert!(
                    false,
                    "contributions-listing gate fell through: \
                     board_complete={board_complete}"
                );
                (1..=state.seats())
                    .map(|n| (Seat(n), state.contribution[State::idx(Seat(n))]))
                    .collect()
            };
        // Folded membership is the same Verus-proved
        // `contender_listing_absent_is_chosen` (#79)
        // `current_pots` keys on: chosen exactly when the
        // seat has folded, so exactly the seated
        // non-contenders are listed and decomposition
        // excludes folded contributors from eligibility at
        // settlement exactly as mid-hand.
        let folded: Vec<Seat> = (1..=state.seats())
            .map(Seat)
            .filter(|seat| {
                dekki_ledger::contender_listing_absent_is_chosen(state.folded[State::idx(*seat)])
            })
            .collect();
        // The pot-decomposition step is gated by the
        // Verus-proved
        // `showdown_pot_decomposition_is_chosen` (#79):
        // chosen exactly when the board is complete,
        // and never otherwise, so decomposing the
        // listed contributions into main and side pots
        // keys on the proved predicate rather than the
        // bare board-complete half, whose exact value
        // it is. The board-refusal branch above returns
        // for an incomplete board, so that half is
        // necessarily true here and the decomposition
        // decision is unchanged. The gate's not-chosen
        // arm is unreachable here and decomposes
        // defensively.
        let pot_list = if dekki_ledger::showdown_pot_decomposition_is_chosen(board_complete) {
            pots::decompose(
                &contributions,
                &folded,
                &result.ranks,
                state.button,
                state.seats(),
            )?
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "pot-decomposition gate fell through: \
                 board_complete={board_complete}"
            );
            pots::decompose(
                &contributions,
                &folded,
                &result.ranks,
                state.button,
                state.seats(),
            )?
        };
        // The awards-credits step is gated by the
        // Verus-proved
        // `showdown_awards_credits_is_chosen` (#79):
        // chosen exactly when the board is complete,
        // and never otherwise, so crediting the
        // decomposed pots as awards keys on the proved
        // predicate rather than the bare
        // board-complete half, whose exact value it
        // is. The board-refusal branch above returns
        // for an incomplete board, so that half is
        // necessarily true here and the awards-credits
        // decision is unchanged. The gate's not-chosen
        // arm is unreachable here and credits
        // defensively.
        let awards = if dekki_ledger::showdown_awards_credits_is_chosen(board_complete) {
            pots::credits(&pot_list)?
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "awards-credits gate fell through: \
                 board_complete={board_complete}"
            );
            pots::credits(&pot_list)?
        };
        // The awards-application step is gated by the
        // Verus-proved
        // `showdown_awards_application_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so applying
        // each credited award to its seat's stack keys
        // on the proved predicate rather than the bare
        // board-complete half, whose exact value it
        // is. The board-refusal branch above returns
        // for an incomplete board, so that half is
        // necessarily true here and the application
        // decision is unchanged. The gate's not-chosen
        // arm is unreachable here and applies
        // defensively.
        if dekki_ledger::showdown_awards_application_is_chosen(board_complete) {
            for (seat, amount) in &awards {
                let i = State::idx(*seat);
                // Each award credit is the Verus-proved
                // `stack_after_showdown_award` (#79): exact when
                // the stack plus the award fits (engine states
                // keep both within the chips issued at the deal),
                // refused for a restored state whose sum
                // overflows, so the payout neither wraps nor
                // invents chips — the showdown sibling of the
                // fold-win credit.
                state.stacks[i] =
                    dekki_ledger::stack_after_showdown_award(state.stacks[i], *amount)
                        .ok_or(Error::Overflow)?;
            }
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "awards-application gate fell through: \
                 board_complete={board_complete}"
            );
            for (seat, amount) in &awards {
                let i = State::idx(*seat);
                state.stacks[i] =
                    dekki_ledger::stack_after_showdown_award(state.stacks[i], *amount)
                        .ok_or(Error::Overflow)?;
            }
        }
        // The contribution-clear step is gated by the
        // Verus-proved
        // `showdown_contribution_clear_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so clearing
        // every seat's `contribution` after the awards
        // are applied keys on the proved predicate
        // rather than the bare board-complete half,
        // whose exact value it is. The board-refusal
        // branch above returns for an incomplete
        // board, so that half is necessarily true here
        // and the clearing decision is unchanged. The
        // gate's not-chosen arm is unreachable here
        // and clears defensively.
        if dekki_ledger::showdown_contribution_clear_is_chosen(board_complete) {
            state.contribution = [0; MAX_SEATS];
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "contribution-clear gate fell through: \
                 board_complete={board_complete}"
            );
            state.contribution = [0; MAX_SEATS];
        }
        // The street-bet-clear step is gated by the
        // Verus-proved
        // `showdown_street_bet_clear_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so clearing
        // every seat's `street_bet` after the
        // contributions are cleared keys on the proved
        // predicate rather than the bare board-complete
        // half, whose exact value it is. The
        // board-refusal branch above returns for an
        // incomplete board, so that half is
        // necessarily true here and the clearing
        // decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // clears defensively.
        if dekki_ledger::showdown_street_bet_clear_is_chosen(board_complete) {
            state.street_bet = [0; MAX_SEATS];
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "street-bet-clear gate fell through: \
                 board_complete={board_complete}"
            );
            state.street_bet = [0; MAX_SEATS];
        }
        // The current-bet-clear step is gated by the
        // Verus-proved
        // `showdown_current_bet_clear_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so clearing
        // `current_bet` after the street bets are
        // cleared keys on the proved predicate rather
        // than the bare board-complete half, whose
        // exact value it is. The board-refusal branch
        // above returns for an incomplete board, so
        // that half is necessarily true here and the
        // clearing decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // clears defensively.
        if dekki_ledger::showdown_current_bet_clear_is_chosen(board_complete) {
            state.current_bet = 0;
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "current-bet-clear gate fell through: \
                 board_complete={board_complete}"
            );
            state.current_bet = 0;
        }
        // The turn-clear step is gated by the
        // Verus-proved
        // `showdown_turn_clear_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so clearing
        // `turn` after the current bet is
        // cleared keys on the proved predicate rather
        // than the bare board-complete half, whose
        // exact value it is. The board-refusal branch
        // above returns for an incomplete board, so
        // that half is necessarily true here and the
        // clearing decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // clears defensively.
        if dekki_ledger::showdown_turn_clear_is_chosen(board_complete) {
            state.turn = None;
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "turn-clear gate fell through: \
                 board_complete={board_complete}"
            );
            state.turn = None;
        }
        // The phase-complete step is gated by the
        // Verus-proved
        // `showdown_phase_complete_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so completing
        // `phase` after the turn is
        // cleared keys on the proved predicate rather
        // than the bare board-complete half, whose
        // exact value it is. The board-refusal branch
        // above returns for an incomplete board, so
        // that half is necessarily true here and the
        // completing decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // completes defensively.
        if dekki_ledger::showdown_phase_complete_is_chosen(board_complete) {
            state.phase = Phase::Complete;
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "phase-complete gate fell through: \
                 board_complete={board_complete}"
            );
            state.phase = Phase::Complete;
        }
        // The outcome-record step is gated by the
        // Verus-proved
        // `showdown_outcome_record_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so recording
        // `outcome` after the phase is
        // completed keys on the proved predicate rather
        // than the bare board-complete half, whose
        // exact value it is. The board-refusal branch
        // above returns for an incomplete board, so
        // that half is necessarily true here and the
        // recording decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // records defensively.
        if dekki_ledger::showdown_outcome_record_is_chosen(board_complete) {
            state.outcome = Some(Outcome::Showdown(Showdown {
                pots: pot_list.clone(),
                awards: awards.clone(),
                order: result.order,
                shown: result.shown.clone(),
                mucked: result.mucked.clone(),
                ranks: result.ranks,
            }));
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "outcome-record gate fell through: \
                 board_complete={board_complete}"
            );
            state.outcome = Some(Outcome::Showdown(Showdown {
                pots: pot_list.clone(),
                awards: awards.clone(),
                order: result.order,
                shown: result.shown.clone(),
                mucked: result.mucked.clone(),
                ranks: result.ranks,
            }));
        }
        // The event-push step is gated by the
        // Verus-proved
        // `showdown_event_push_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so pushing
        // the showdown event after the outcome is
        // recorded keys on the proved predicate rather
        // than the bare board-complete half, whose
        // exact value it is. The board-refusal branch
        // above returns for an incomplete board, so
        // that half is necessarily true here and the
        // pushing decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // pushes defensively.
        if dekki_ledger::showdown_event_push_is_chosen(board_complete) {
            events.push(Event::Showdown {
                pots: pot_list,
                awards,
                shown: result.shown,
                mucked: result.mucked,
            });
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "event-push gate fell through: \
                 board_complete={board_complete}"
            );
            events.push(Event::Showdown {
                pots: pot_list,
                awards,
                shown: result.shown,
                mucked: result.mucked,
            });
        }
        // The success-return step is gated by the
        // Verus-proved
        // `showdown_success_return_is_chosen`
        // (#79): chosen exactly when the board is
        // complete, and never otherwise, so returning
        // success after the showdown event is pushed
        // keys on the proved predicate rather
        // than the bare board-complete half, whose
        // exact value it is. The board-refusal branch
        // above returns for an incomplete board, so
        // that half is necessarily true here and the
        // returning decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // returns success defensively.
        if dekki_ledger::showdown_success_return_is_chosen(board_complete) {
            Ok(())
        } else {
            // Unreachable: the board-refusal branch above
            // returns for an incomplete board.
            debug_assert!(
                false,
                "success-return gate fell through: \
                 board_complete={board_complete}"
            );
            Ok(())
        }
    }
}

impl GameModule for Holdem {
    type Config = Config;
    type State = State;
    type Action = Action;
    type Event = Event;
    type Error = Error;

    const NAME: &'static str = "holdem";
    const RULES_VERSION: u32 = 1;

    fn composition(&self, _config: &Self::Config) -> Vec<Card> {
        // The standard-deck step is gated by the
        // Verus-proved
        // `composition_standard_deck_is_chosen`
        // (#79): chosen exactly when the deck
        // holds the standard 52 cards, and never
        // otherwise, so returning the standard
        // deck as the hand's composition keys on
        // the proved predicate rather than the
        // bare deck count. `Card::standard_deck`
        // builds exactly the 52-card deck, so
        // that count is necessarily 52 here and
        // the returning decision is unchanged.
        // The gate's not-chosen arm is
        // unreachable here and returns the deck
        // defensively.
        let deck = Card::standard_deck();
        if dekki_ledger::composition_standard_deck_is_chosen(count_u64(deck.len())) {
            deck
        } else {
            // Unreachable: `Card::standard_deck`
            // builds exactly the 52-card deck.
            debug_assert!(
                false,
                "standard-deck gate fell through: deck_count={}",
                deck.len()
            );
            deck
        }
    }

    fn deal(
        &self,
        config: &Self::Config,
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        config.validate()?;
        // Seat-count validity is the Verus-proved
        // `seat_count_is_valid` (#79): exactly 2..=10 seats,
        // refused before any per-seat state is indexed.
        // The refusal is likewise the Verus-proved
        // `deal_wrong_seat_count_refusal_is_chosen` (#79):
        // chosen exactly when the seat count is not
        // valid, and never otherwise. It sits after
        // config validation above, so a deal failing
        // several halves keeps the existing error
        // precedence. The absent
        // deal wrong-seat-count-refusal branch is
        // likewise the Verus-proved
        // `deal_wrong_seat_count_refusal_absent_is_chosen`
        // (#79): chosen exactly when the seat count is
        // valid, and never otherwise, so drawing the
        // button below keys on the proved predicate
        // rather than the bare fallthrough after the
        // refusal branch. In its `else if` the validity
        // half is therefore always true — determined by
        // the refusal branch above it — so no other
        // combination reaches it; it is kept as the
        // proved, named decision, and the trailing
        // `else` is unreachable and likewise proceeds
        // defensively.
        let seat_count_valid = dekki_ledger::seat_count_is_valid(u64::from(seats));
        if dekki_ledger::deal_wrong_seat_count_refusal_is_chosen(seat_count_valid) {
            return Err(Error::WrongSeatCount);
        } else if dekki_ledger::deal_wrong_seat_count_refusal_absent_is_chosen(seat_count_valid) {
            // Valid seat count: drawing the
            // button proceeds below.
        } else {
            // Unreachable: the refusal branch above
            // determines the validity half true
            // here.
            debug_assert!(
                false,
                "deal wrong seat count refusal branch choice fell through"
            );
        }
        // The equal-stacks step is gated by the
        // Verus-proved `deal_equal_stacks_is_chosen`
        // (#79): chosen exactly when the seat count
        // is valid, and never otherwise, so building
        // one starting stack per seat keys on the
        // proved predicate rather than the bare
        // seat-count-valid half, whose exact value
        // it is. The wrong-seat-count refusal branch
        // above returns for an invalid seat count,
        // so that half is necessarily true here and
        // the building decision is unchanged. The
        // gate's not-chosen arm is unreachable here
        // and builds the stacks defensively.
        let stacks = if dekki_ledger::deal_equal_stacks_is_chosen(seat_count_valid) {
            vec![config.starting_stack; usize::from(seats)]
        } else {
            // Unreachable: the wrong-seat-count
            // refusal branch above returns for an
            // invalid seat count.
            debug_assert!(
                false,
                "equal-stacks gate fell through: \
                 seat_count_valid={seat_count_valid}"
            );
            vec![config.starting_stack; usize::from(seats)]
        };
        // The button-draw step is gated by the
        // Verus-proved `deal_button_draw_is_chosen`
        // (#79): chosen exactly when the seat count
        // is valid, and never otherwise, so drawing
        // the button seat keys on the proved
        // predicate rather than the bare
        // seat-count-valid half, whose exact value
        // it is. The wrong-seat-count refusal branch
        // above returns for an invalid seat count,
        // so that half is necessarily true here and
        // the drawing decision is unchanged. The
        // gate's not-chosen arm is unreachable here
        // and draws the button defensively, so
        // exactly one entropy draw happens either
        // way.
        // The drawn offset becomes a seat number through
        // the Verus-proved `seat_number_from_index`
        // (#79): seats are one-based, so offset zero is
        // seat 1 and the draw below the seat count lands
        // on a seated button.
        // A missing draw falls back through the
        // Verus-proved `drawn_offset_or_first` (#79) to
        // offset zero, the first seat.
        let button = if dekki_ledger::deal_button_draw_is_chosen(seat_count_valid) {
            Seat(seat_u8(dekki_ledger::seat_number_from_index(
                dekki_ledger::drawn_offset_or_first(uniform_below(entropy, u64::from(seats))),
            )))
        } else {
            // Unreachable: the wrong-seat-count
            // refusal branch above returns for an
            // invalid seat count.
            debug_assert!(
                false,
                "button-draw gate fell through: \
                 seat_count_valid={seat_count_valid}"
            );
            Seat(seat_u8(dekki_ledger::seat_number_from_index(
                dekki_ledger::drawn_offset_or_first(uniform_below(entropy, u64::from(seats))),
            )))
        };
        // The deal-with-button handoff step is
        // gated by the Verus-proved
        // `deal_with_button_handoff_is_chosen`
        // (#79): chosen exactly when the seat
        // count is valid, and never otherwise, so
        // handing the drawn button and equal
        // stacks to `deal_with_button` keys on
        // the proved predicate rather than the
        // bare seat-count-valid half, whose exact
        // value it is. The wrong-seat-count
        // refusal branch above returns for an
        // invalid seat count, so that half is
        // necessarily true here and the handoff
        // decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // hands off defensively, so the same
        // result is returned either way.
        if dekki_ledger::deal_with_button_handoff_is_chosen(seat_count_valid) {
            self.deal_with_button(config, seats, button, &stacks, entropy)
        } else {
            // Unreachable: the wrong-seat-count
            // refusal branch above returns for an
            // invalid seat count.
            debug_assert!(
                false,
                "deal-with-button handoff gate fell through: \
                 seat_count_valid={seat_count_valid}"
            );
            self.deal_with_button(config, seats, button, &stacks, entropy)
        }
    }

    /// Deal with the table's real starting stacks (#288): the hand's
    /// escrow is the members' chips, so the ledger can commit the blinds
    /// and wagers the deal posts. Seats with zero chips sit out, as in
    /// [`Self::deal_with_button`]; with no dealer supplied the button is
    /// drawn among the seats that hold chips, so a broke seat can never
    /// be dealt the button. The run layer supplies its rotating dealer
    /// through [`GameModule::deal_with_dealer`] instead.
    fn deal_with_stacks(
        &self,
        config: &Self::Config,
        seats: u8,
        stacks: &[u64],
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        // Config validity is `Config::validate`, keyed
        // on the Verus-proved `config_is_valid` (#79):
        // valid blinds and a nonzero starting stack.
        // The blinds half is recomputed through the
        // Verus-proved `blinds_are_valid` (#79) so the
        // combined gate below can still report
        // `InvalidBlinds` before
        // `InvalidStartingStack`. Neither half has side
        // effects and no entropy is drawn before the
        // gate, so joining them with the deal halves
        // below changes no behavior.
        let blinds_ok = dekki_ledger::blinds_are_valid(config.small_blind, config.big_blind);
        let config_ok = config.validate().is_ok();
        // Seat-count validity is the Verus-proved
        // `seat_count_is_valid` (#79): exactly 2..=10 seats,
        // refused before any per-seat state is indexed.
        // One stack entry per seat is the Verus-proved
        // `stacks_match_seats` (#79): a short or long list
        // refuses before any per-seat state is indexed.
        // Both halves together are the Verus-proved
        // `table_shape_is_valid` (#79): the deal proceeds
        // only when the seat count is valid and the stacks
        // match the seats, and never otherwise. The
        // seat-count error still reports first, so a table
        // failing both halves keeps the existing error
        // precedence.
        let seat_count_ok = dekki_ledger::seat_count_is_valid(u64::from(seats));
        let stacks_ok = dekki_ledger::stacks_match_seats(count_u64(stacks.len()), u64::from(seats));
        let table_shape_ok = dekki_ledger::table_shape_is_valid(seat_count_ok, stacks_ok);
        // Eligibility is the Verus-proved `seat_is_eligible`
        // (#79): a seat is dealt in exactly when it holds
        // chips; a chipless seat sits out. The seat number
        // for each stack index is the Verus-proved
        // `seat_number_from_index` (#79): seats are
        // one-based, so index zero is seat 1. The scan is
        // pure and indexes no per-seat state, so it runs
        // before the admission gate below even on a
        // malformed table, which is still refused before
        // any cards are dealt.
        let eligible: Vec<Seat> = stacks
            .iter()
            .enumerate()
            .filter(|&(_, &stack)| dekki_ledger::seat_is_eligible(stack))
            .map(|(index, _)| {
                Seat(seat_u8(dekki_ledger::seat_number_from_index(count_u64(
                    index,
                ))))
            })
            .collect();
        // Enough players is the Verus-proved
        // `has_enough_players` (#79): at least two seats
        // hold chips, so the hand has an opponent and a
        // blind pair. Table shape and enough players
        // together are the Verus-proved
        // `deal_is_admissible` (#79): the deal proceeds
        // only when the table shape is valid and enough
        // players hold chips, and never otherwise. The
        // errors still report seat count before stacks
        // before player count, so a table failing
        // several halves keeps the existing error
        // precedence.
        let players_ok = dekki_ledger::has_enough_players(count_u64(eligible.len()));
        let deal_ok = dekki_ledger::deal_is_admissible(table_shape_ok, players_ok);
        // Config validity and deal admissibility
        // together are the Verus-proved
        // `configured_deal_is_admissible` (#79): the
        // button draw below proceeds only when both
        // pass, and never otherwise. The errors still
        // report invalid blinds before an invalid
        // starting stack before seat count before
        // stacks before player count, so a deal
        // failing several halves keeps the existing
        // error precedence. The refusal is
        // likewise the Verus-proved
        // `configured_deal_refusal_is_chosen`
        // (#79): chosen exactly when the
        // configured deal is not admissible,
        // and never otherwise, before the
        // button draw below. Each inner
        // refusal branch is likewise the
        // Verus-proved gate `deal_with_button`
        // already keys on (#79):
        // `invalid_blinds_refusal_is_chosen`,
        // `deal_invalid_starting_stack_refusal_is_chosen`,
        // `wrong_seat_count_refusal_is_chosen`,
        // `bad_stacks_refusal_is_chosen`, and
        // `too_few_players_refusal_is_chosen`,
        // each chosen exactly when every
        // earlier half passes and its own
        // half fails, so the precedence above
        // keys on the proved predicates
        // rather than bare negations. The
        // final fallback names the error no
        // earlier branch names; the proved
        // gates make it unreachable, which
        // the debug assertion there pins.
        // The absent
        // configured-deal-refusal branch is
        // likewise the Verus-proved
        // `configured_deal_refusal_absent_is_chosen`
        // (#79): chosen exactly when the configured
        // deal is admissible, and never
        // otherwise, so the button draw below
        // keys on the proved predicate rather than
        // the bare fallthrough after the refusal
        // branch. In its `else if` the admissible
        // half is therefore always true —
        // determined by the refusal branch above
        // it — so no other combination reaches
        // it; it is kept as the proved, named
        // decision, and the trailing `else` is
        // unreachable and likewise proceeds
        // defensively.
        let configured_deal_admissible =
            dekki_ledger::configured_deal_is_admissible(config_ok, deal_ok);
        if dekki_ledger::configured_deal_refusal_is_chosen(configured_deal_admissible) {
            return Err(
                if dekki_ledger::invalid_blinds_refusal_is_chosen(blinds_ok) {
                    Error::InvalidBlinds
                } else if dekki_ledger::deal_invalid_starting_stack_refusal_is_chosen(
                    blinds_ok, config_ok,
                ) {
                    Error::InvalidStartingStack
                } else if dekki_ledger::wrong_seat_count_refusal_is_chosen(
                    blinds_ok,
                    config_ok,
                    seat_count_ok,
                ) {
                    Error::WrongSeatCount
                } else if dekki_ledger::bad_stacks_refusal_is_chosen(
                    blinds_ok,
                    config_ok,
                    seat_count_ok,
                    stacks_ok,
                ) {
                    Error::BadStacks
                } else if dekki_ledger::too_few_players_refusal_is_chosen(
                    blinds_ok,
                    config_ok,
                    seat_count_ok,
                    stacks_ok,
                    players_ok,
                ) {
                    Error::TooFewPlayers
                } else {
                    debug_assert!(false, "outer gate rejected a deal no refusal branch names");
                    Error::TooFewPlayers
                },
            );
        } else if dekki_ledger::configured_deal_refusal_absent_is_chosen(configured_deal_admissible)
        {
            // Admissible configured deal: the
            // button draw proceeds below.
        } else {
            // Unreachable: the refusal branch above
            // determines the admissible half true
            // here.
            debug_assert!(false, "configured deal refusal branch choice fell through");
        }
        // The button-draw step is gated by the
        // Verus-proved
        // `deal_with_stacks_button_draw_is_chosen`
        // (#79): chosen exactly when the
        // configured deal is admissible, and
        // never otherwise, so drawing the
        // button seat among the eligible seats
        // keys on the proved predicate rather
        // than the bare
        // configured-deal-admissible half,
        // whose exact value it is. The
        // configured-deal refusal branch above
        // returns for an inadmissible
        // configured deal, so that half is
        // necessarily true here and the drawing
        // decision is unchanged. The gate's
        // not-chosen arm is unreachable here
        // and draws the button defensively, so
        // exactly one entropy draw happens
        // either way.
        // A missing draw falls back through the
        // Verus-proved `drawn_offset_or_first` (#79) to
        // offset zero, the first eligible seat.
        let button =
            if dekki_ledger::deal_with_stacks_button_draw_is_chosen(configured_deal_admissible) {
                eligible[usize::try_from(dekki_ledger::drawn_offset_or_first(uniform_below(
                    entropy,
                    count_u64(eligible.len()),
                )))
                .unwrap_or(0)]
            } else {
                // Unreachable: the configured-deal
                // refusal branch above returns for
                // an inadmissible configured deal.
                debug_assert!(
                    false,
                    "deal-with-stacks button-draw gate fell through: \
                     configured_deal_admissible={configured_deal_admissible}"
                );
                eligible[usize::try_from(dekki_ledger::drawn_offset_or_first(uniform_below(
                    entropy,
                    count_u64(eligible.len()),
                )))
                .unwrap_or(0)]
            };
        // The deal-with-stacks handoff step is
        // gated by the Verus-proved
        // `deal_with_stacks_handoff_is_chosen`
        // (#79): chosen exactly when the
        // configured deal is admissible, and
        // never otherwise, so handing the drawn
        // button and the real stacks to
        // `deal_with_button` keys on the proved
        // predicate rather than the bare
        // configured-deal-admissible half,
        // whose exact value it is. The
        // configured-deal refusal branch above
        // returns for an inadmissible
        // configured deal, so that half is
        // necessarily true here and the handoff
        // decision is unchanged. The gate's
        // not-chosen arm is unreachable here and
        // hands off defensively, so the same
        // result is returned either way.
        if dekki_ledger::deal_with_stacks_handoff_is_chosen(configured_deal_admissible) {
            self.deal_with_button(config, seats, button, stacks, entropy)
        } else {
            // Unreachable: the configured-deal
            // refusal branch above returns for
            // an inadmissible configured deal.
            debug_assert!(
                false,
                "deal-with-stacks handoff gate fell through: \
                 configured_deal_admissible={configured_deal_admissible}"
            );
            self.deal_with_button(config, seats, button, stacks, entropy)
        }
    }

    /// Deal with the table's real starting stacks and the run's
    /// rotating dealer as the button (#79): the blinds hang off the
    /// seat the flow's dealer rotation (or a leader's move-deal) names,
    /// not an entropy draw. A dealer seat holding no chips is a dead
    /// button and refuses ([`Error::DeadButtonUnsupported`]); the
    /// proper §2.3 advance needs big-blind tracking the flow does not
    /// carry yet (see the module docs).
    fn deal_with_dealer(
        &self,
        config: &Self::Config,
        seats: u8,
        stacks: &[u64],
        dealer: Seat,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        // Seat-count validity is the Verus-proved
        // `seat_count_is_valid` (#79): exactly 2..=10
        // seats. The deal-with-dealer handoff step is
        // gated by the Verus-proved
        // `deal_with_dealer_handoff_is_chosen` (#79):
        // chosen exactly when the seat count is valid,
        // and never otherwise, so handing the run's
        // dealer seat and the real stacks to
        // `deal_with_button` keys on the proved
        // predicate rather than the bare
        // seat-count-valid half, whose exact value it
        // is. No refusal branch sits above this step
        // in `deal_with_dealer`, so the not-chosen arm
        // is reachable for an invalid seat count and
        // hands off defensively, so `deal_with_button`
        // keeps its existing error precedence and the
        // same result is returned either way.
        let seat_count_valid = dekki_ledger::seat_count_is_valid(u64::from(seats));
        if dekki_ledger::deal_with_dealer_handoff_is_chosen(seat_count_valid) {
            self.deal_with_button(config, seats, dealer, stacks, entropy)
        } else {
            // Reachable only for an invalid seat
            // count: hand off defensively so
            // `deal_with_button` refuses with its
            // existing error precedence.
            self.deal_with_button(config, seats, dealer, stacks, entropy)
        }
    }

    /// The actions `seat` may take now. `WagerTo` carries the minimum
    /// wager target; [`Holdem::legal_options`] (and the proto
    /// `WagerOption`) carry the full range, and [`Self::apply`] accepts
    /// any legal target — the range is not enumerated one action per chip.
    fn legal_actions(
        &self,
        state: &Self::State,
        _cards: &HandCards,
        seat: Seat,
    ) -> Vec<Self::Action> {
        // Seat membership is the Verus-proved
        // `is_seated` (#79). The legal-actions
        // options-lookup step is gated by the
        // Verus-proved
        // `legal_actions_options_lookup_is_chosen`
        // (#79): chosen exactly when the seat is
        // seated, and never otherwise, so looking
        // up the seat's exact options through
        // `legal_options` keys on the proved
        // predicate rather than the bare seated
        // half, whose exact value it is. No
        // refusal branch sits above this step in
        // `legal_actions`, so the not-chosen arm
        // is reachable for an unseated seat and
        // looks up defensively, so
        // `legal_options` keeps its existing
        // empty-options refusal and the same
        // action list is returned either way.
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(state.seats()));
        let options = if dekki_ledger::legal_actions_options_lookup_is_chosen(seated) {
            self.legal_options(state, seat)
        } else {
            // Reachable only for an unseated
            // seat: look up defensively so
            // `legal_options` refuses with its
            // existing empty options.
            self.legal_options(state, seat)
        };
        // The actions-list creation step is
        // gated by the Verus-proved
        // `legal_actions_list_creation_is_chosen`
        // (#79): chosen exactly when the seat
        // is seated, and never otherwise, so
        // creating the empty actions list
        // keys on the proved predicate rather
        // than the bare seated half. No
        // refusal branch sits above this step
        // in `legal_actions`, so the
        // not-chosen arm is reachable for an
        // unseated seat and creates the list
        // defensively, so the empty options
        // still yield the same empty action
        // list either way.
        let mut actions = if dekki_ledger::legal_actions_list_creation_is_chosen(seated) {
            Vec::new()
        } else {
            // Reachable only for an unseated
            // seat: create defensively so the
            // empty options yield an empty list.
            Vec::new()
        };
        // The offered check is the Verus-proved
        // `check_is_offered` (#79): offered exactly when
        // `check_is_free` held for the turn seat, the
        // model's `streetBet[p] = currentBet` guard in
        // `Check(p)` (`spec/HoldemBetting.tla`). The
        // absent check-offer branch is likewise the
        // Verus-proved `check_offer_absent_is_chosen`
        // (#79): chosen exactly when the check is not
        // free, and never otherwise, so listing no
        // Check action keys on the proved predicate
        // rather than the bare fallthrough after the
        // offered-check branch. The trailing `else` is
        // reached only if the check is both offered
        // and not free, which `check_is_offered`
        // excludes, so it is unreachable and likewise
        // lists no Check action defensively.
        if dekki_ledger::check_is_offered(options.check) {
            actions.push(Action::Check);
        } else if dekki_ledger::check_offer_absent_is_chosen(options.check) {
            // No free check: no Check action is listed.
        } else {
            // Unreachable: the offered-check branch above
            // determines the check half true here.
            debug_assert!(false, "check-offer branch choice fell through");
        }
        // The offered call is the Verus-proved `call_is_offered`
        // (#79): offered exactly when `call_payment` returned an
        // amount, the model's `streetBet[p] < currentBet` guard
        // in `Call(p)` (`spec/HoldemBetting.tla`). The
        // absent call-offer branch is likewise the
        // Verus-proved `call_offer_absent_is_chosen`
        // (#79): chosen exactly when `call_payment`
        // returned no amount, and never otherwise, so
        // listing no Call action keys on the proved
        // predicate rather than the bare fallthrough
        // after the offered-call branch. The trailing
        // `else` is reached only if the call amount is
        // both present and absent, which
        // `call_is_offered` excludes, so it is
        // unreachable and likewise lists no Call action
        // defensively.
        if dekki_ledger::call_is_offered(options.call_amount) {
            actions.push(Action::Call);
        } else if dekki_ledger::call_offer_absent_is_chosen(options.call_amount) {
            // No call amount: no Call action is listed.
        } else {
            // Unreachable: the offered-call branch above
            // determines the call amount present here.
            debug_assert!(false, "call-offer branch choice fell through");
        }
        // The offered fold is the Verus-proved
        // `fold_is_offered` (#79): offered exactly when
        // the seat owes chips, the model's
        // `streetBet[p] < currentBet` guard in
        // `Fold(p)` (`spec/HoldemBetting.tla`). The
        // absent fold-offer branch is likewise the
        // Verus-proved `fold_offer_absent_is_chosen`
        // (#79): chosen exactly when the seat does not
        // owe chips, and never otherwise, so listing no
        // Fold action keys on the proved predicate
        // rather than the bare fallthrough after the
        // offered-fold branch. The trailing `else` is
        // reached only if the fold is both offered and
        // not owed, which `fold_is_offered` excludes, so
        // it is unreachable and likewise lists no Fold
        // action defensively.
        if dekki_ledger::fold_is_offered(options.fold) {
            actions.push(Action::Fold);
        } else if dekki_ledger::fold_offer_absent_is_chosen(options.fold) {
            // No fold offered: no Fold action is listed.
        } else {
            // Unreachable: the offered-fold branch above
            // determines the fold half true here.
            debug_assert!(false, "fold-offer branch choice fell through");
        }
        // The offered wager is the Verus-proved
        // `wager_is_offered` (#79): offered exactly when
        // `wager_range` returned a range, the model's
        // `WagerTo(p, target)` (`spec/HoldemBetting.tla`);
        // the action carries the range's minimum target.
        // The absent wager-offer branch is likewise the
        // Verus-proved `wager_offer_absent_is_chosen`
        // (#79): chosen exactly when `wager_range`
        // returned no range, and never otherwise, so
        // listing no WagerTo action keys on the proved
        // predicate rather than the bare fallthrough
        // after the offered-wager branch. The trailing
        // `else` is reached only if the wager range is
        // both present and absent, which
        // `wager_is_offered` excludes, so it is
        // unreachable and likewise lists no WagerTo
        // action defensively. The minimum-target
        // listing in the offered-wager let-chain
        // below is likewise gated by the
        // Verus-proved
        // `wager_min_target_listing_is_chosen`
        // (#79): chosen exactly when a wager
        // range is present, and never otherwise,
        // so destructuring the range for its
        // minimum target is computed only when a
        // wager is offered, keying on the proved
        // predicate rather than the bare
        // wager-presence half, whose exact value
        // it is. In the let-chain that half is
        // necessarily true when reached — the
        // offered-wager conjunct above it fixes
        // the range present — so the listing
        // decision is unchanged.
        if dekki_ledger::wager_is_offered(options.wager)
            && dekki_ledger::wager_min_target_listing_is_chosen(options.wager.is_some())
            && let Some((min_target, _)) = options.wager
        {
            actions.push(Action::WagerTo(min_target));
        } else if dekki_ledger::wager_offer_absent_is_chosen(options.wager) {
            // No wager range: no WagerTo action is listed.
        } else {
            // Unreachable: the offered-wager branch above
            // determines the wager range present here.
            debug_assert!(false, "wager-offer branch choice fell through");
        }
        // The offered all-in is the Verus-proved
        // `all_in_is_offered` (#79): offered exactly when
        // `offered_all_in_total` returned a total, the
        // model's all-in `Call(p)` / `WagerTo(p, maxTarget)`
        // (`spec/HoldemBetting.tla`). The absent
        // all-in-offer branch is likewise the
        // Verus-proved `all_in_offer_absent_is_chosen`
        // (#79): chosen exactly when
        // `offered_all_in_total` returned no total, and
        // never otherwise, so listing no AllIn action
        // keys on the proved predicate rather than the
        // bare fallthrough after the offered-all-in
        // branch. The trailing `else` is reached only
        // if the all-in total is both present and
        // absent, which `all_in_is_offered` excludes,
        // so it is unreachable and likewise lists no
        // AllIn action defensively.
        if dekki_ledger::all_in_is_offered(options.all_in_total) {
            actions.push(Action::AllIn);
        } else if dekki_ledger::all_in_offer_absent_is_chosen(options.all_in_total) {
            // No all-in total: no AllIn action is listed.
        } else {
            // Unreachable: the offered-all-in branch above
            // determines the all-in total present here.
            debug_assert!(false, "all-in-offer branch choice fell through");
        }
        // The actions-list return step is
        // gated by the Verus-proved
        // `legal_actions_return_is_chosen`
        // (#79): chosen exactly when the seat
        // is seated, and never otherwise, so
        // returning the filled actions list
        // keys on the proved predicate rather
        // than the bare seated half. No
        // refusal branch sits above this step
        // in `legal_actions`, so the
        // not-chosen arm is reachable for an
        // unseated seat and returns the list
        // defensively, so the empty options
        // still yield the same empty action
        // list either way.
        if dekki_ledger::legal_actions_return_is_chosen(seated) {
            actions
        } else {
            // Reachable only for an unseated
            // seat: return defensively so the
            // empty options yield an empty list.
            actions
        }
    }

    /// Pinned fallback (#75): check if free, else fold (rules §4.4).
    fn automatic_action(
        &self,
        state: &Self::State,
        _cards: &HandCards,
        seat: Seat,
    ) -> Option<Self::Action> {
        // Seat membership is the Verus-proved
        // `is_seated` (#79). The automatic-action
        // options-lookup step is gated by the
        // Verus-proved
        // `automatic_action_options_lookup_is_chosen`
        // (#79): chosen exactly when the seat is
        // seated, and never otherwise, so looking
        // up the seat's exact options through
        // `legal_options` keys on the proved
        // predicate rather than the bare seated
        // half, whose exact value it is. No
        // refusal branch sits above this step in
        // `automatic_action`, so the not-chosen
        // arm is reachable for an unseated seat
        // and looks up defensively, so
        // `legal_options` keeps its existing
        // empty-options refusal and the same
        // automatic action is returned either
        // way.
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(state.seats()));
        let options = if dekki_ledger::automatic_action_options_lookup_is_chosen(seated) {
            self.legal_options(state, seat)
        } else {
            // Reachable only for an unseated
            // seat: look up defensively so
            // `legal_options` refuses with its
            // existing empty options.
            self.legal_options(state, seat)
        };
        // The fallback priority is the Verus-proved
        // `automatic_check_is_chosen` /
        // `automatic_fold_is_chosen` (#79): check if free,
        // else fold (rules §4.4) — a seat that has matched
        // the current bet checks rather than folding. A
        // seat offered neither has no automatic action:
        // the Verus-proved
        // `automatic_action_is_unavailable` (#79), the
        // exact complement of
        // `automatic_action_is_available`.
        if dekki_ledger::automatic_action_is_unavailable(options.check, options.fold) {
            None
        } else if dekki_ledger::automatic_check_is_chosen(options.check, options.fold) {
            Some(Action::Check)
        } else if dekki_ledger::automatic_fold_is_chosen(options.check, options.fold) {
            Some(Action::Fold)
        } else {
            None
        }
    }

    fn apply(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<Transition<Self::State, Self::Event>, Self::Error> {
        // A complete hand admits no further action: the
        // Verus-proved `hand_is_complete` (#79). Seat
        // membership is the Verus-proved `is_seated`
        // (#79). Turn ownership is the Verus-proved
        // `seat_holds_turn` (#79): the model's
        // `p = turn` guard shared by every betting
        // action (`spec/HoldemBetting.tla`). All three
        // together are the Verus-proved
        // `action_is_admissible` (#79): the action
        // proceeds only when the hand is incomplete,
        // the seat is seated, and the seat holds the
        // turn, and never otherwise. That with the
        // live-turn check is the Verus-proved
        // `live_action_is_admissible` (#79): an
        // action is admitted only for an admissible
        // action on a live turn — a restored turn
        // naming a seat that needs no action (see
        // `legal_options`) is refused, so a folded
        // seat must not call and the sole contender
        // must not fold into a contender-less
        // runout. The live-turn half still
        // short-circuits on the admissible half, so
        // it runs only for a seated turn holder in
        // an incomplete hand, and the errors still
        // report hand-complete before not-seated
        // before not-your-turn before the
        // illegal-action refusal, so an action
        // failing several halves keeps the existing
        // error precedence. The final refusal is
        // likewise the Verus-proved
        // `illegal_action_refusal_is_chosen`
        // (#79): the illegal-action refusal is
        // chosen exactly when the hand is
        // incomplete, the seat is seated and
        // holds the turn, and the turn is not
        // live, and never otherwise. In the
        // final `else if` below every half is
        // therefore fixed by the outer gate and
        // the refusals above it, so no other
        // combination reaches it; it is kept as
        // the proved, named decision, and the
        // trailing `else` is unreachable and
        // refuses defensively with the same
        // error. The not-seated refusal above it
        // is likewise the Verus-proved
        // `not_seated_refusal_is_chosen` (#79):
        // chosen exactly when the hand is
        // incomplete and the seat is not seated,
        // and never otherwise. In its `else if`
        // the hand-complete half is fixed false
        // by the refusal above it and cannot
        // reject there, so the seated half
        // decides the branch; the predicate
        // names and proves the combined
        // decision while error precedence is
        // preserved. The not-your-turn refusal
        // below it is likewise the
        // Verus-proved
        // `not_your_turn_refusal_is_chosen`
        // (#79): chosen exactly when the hand
        // is incomplete, the seat is seated,
        // and the seat does not hold the turn,
        // and never otherwise. In its
        // `else if` the hand-complete and
        // seated halves are fixed by the
        // refusals above it and cannot reject
        // there, so the turn half decides the
        // branch; the predicate names and
        // proves the combined decision while
        // error precedence is preserved. The
        // outer refusal itself is likewise
        // the Verus-proved
        // `live_action_refusal_is_chosen`
        // (#79): chosen exactly when the
        // live action is not admissible,
        // and never otherwise, while the
        // chain below keeps the existing
        // error precedence. The
        // hand-complete refusal heading the
        // chain is likewise the Verus-proved
        // `hand_complete_refusal_is_chosen`
        // (#79): chosen exactly when the
        // hand is complete, and never
        // otherwise. It heads the chain, so
        // no earlier refusal can pre-empt it
        // and no later half can change it;
        // the predicate names and proves the
        // decision while error precedence
        // is preserved. The absent
        // live-action-refusal branch is
        // likewise the Verus-proved
        // `live_action_refusal_absent_is_chosen`
        // (#79): chosen exactly when the live
        // action is admissible, and never
        // otherwise, so applying the action
        // below keys on the proved predicate
        // rather than the bare fallthrough after
        // the refusal branch. In its `else if`
        // the admissible half is therefore
        // always true — determined by the
        // refusal branch above it — so no other
        // combination reaches it; it is kept as
        // the proved, named decision, and the
        // trailing `else` is unreachable and
        // likewise proceeds defensively. The
        // live-turn half still
        // short-circuits on the admissible
        // half, so it runs only for a
        // seated turn holder in an
        // incomplete hand. That gating is
        // itself the Verus-proved
        // `live_action_live_turn_scan_is_chosen`
        // (#79): chosen exactly when the
        // action is admissible, and never
        // otherwise, so the live-turn half
        // below is computed only for an
        // admissible action, keying on the
        // proved predicate rather than the
        // bare admissible half, whose exact
        // value it is.
        let hand_complete = dekki_ledger::hand_is_complete(state.phase == Phase::Complete);
        let seated = dekki_ledger::is_seated(u64::from(seat.0), u64::from(state.seats()));
        let holds_turn = dekki_ledger::seat_holds_turn(
            state.turn.map(|turn| u64::from(turn.0)),
            u64::from(seat.0),
        );
        let action_admissible =
            dekki_ledger::action_is_admissible(hand_complete, seated, holds_turn);
        let live_turn = dekki_ledger::live_action_live_turn_scan_is_chosen(action_admissible)
            && state.is_live_turn(seat);
        let live_action_admissible =
            dekki_ledger::live_action_is_admissible(action_admissible, live_turn);
        if dekki_ledger::live_action_refusal_is_chosen(live_action_admissible) {
            return Err(
                if dekki_ledger::hand_complete_refusal_is_chosen(hand_complete) {
                    Error::HandComplete
                } else if dekki_ledger::not_seated_refusal_is_chosen(hand_complete, seated) {
                    Error::NotSeated(seat)
                } else if dekki_ledger::not_your_turn_refusal_is_chosen(
                    hand_complete,
                    seated,
                    holds_turn,
                ) {
                    Error::NotYourTurn(seat)
                } else if dekki_ledger::illegal_action_refusal_is_chosen(
                    hand_complete,
                    seated,
                    holds_turn,
                    live_turn,
                ) {
                    Error::IllegalAction
                } else {
                    // Unreachable: the outer gate and the
                    // refusals above fix every half of
                    // `illegal_action_refusal_is_chosen`
                    // true.
                    debug_assert!(
                        false,
                        "action refusal fell through: hand_complete={hand_complete}, \
                     seated={seated}, holds_turn={holds_turn}, live_turn={live_turn}"
                    );
                    Error::IllegalAction
                },
            );
        } else if dekki_ledger::live_action_refusal_absent_is_chosen(live_action_admissible) {
            // Admissible live action: applying
            // the action proceeds below.
        } else {
            // Unreachable: the refusal branch above
            // determines the admissible half true
            // here.
            debug_assert!(false, "live action refusal branch choice fell through");
        }
        // The next-state clone step is gated by
        // the Verus-proved
        // `apply_next_state_clone_is_chosen`
        // (#79): chosen exactly when the live
        // action is admissible, and never
        // otherwise, so cloning the state to
        // apply the action into keys on the
        // proved predicate rather than the
        // bare fallthrough after the gated
        // admission chain above, whose exact
        // admissible half it is. In this
        // position the admissible half is
        // therefore always true — determined
        // by the refusal branch above it — so
        // no other combination reaches it; it
        // is kept as the proved, named
        // decision, and the not-chosen arm is
        // unreachable and clones defensively,
        // so the same next state is produced
        // either way.
        let mut next = if dekki_ledger::apply_next_state_clone_is_chosen(live_action_admissible) {
            state.clone()
        } else {
            // Unreachable: the admission chain
            // above determines the admissible
            // half true here; clone defensively.
            state.clone()
        };
        // The next-cards clone step is gated by
        // the Verus-proved
        // `apply_next_cards_clone_is_chosen`
        // (#79): chosen exactly when the live
        // action is admissible, and never
        // otherwise, so cloning the cards to
        // apply the action into keys on the
        // proved predicate rather than the
        // bare fallthrough after the gated
        // next-state clone above, whose exact
        // admissible half it is. In this
        // position the admissible half is
        // therefore always true — determined
        // by the refusal branch above it — so
        // no other combination reaches it; it
        // is kept as the proved, named
        // decision, and the not-chosen arm is
        // unreachable and clones defensively,
        // so the same next cards are produced
        // either way.
        let mut next_cards =
            if dekki_ledger::apply_next_cards_clone_is_chosen(live_action_admissible) {
                cards.clone()
            } else {
                // Unreachable: the admission chain
                // above determines the admissible
                // half true here; clone defensively.
                cards.clone()
            };
        // The events-vector creation step is gated by
        // the Verus-proved
        // `apply_events_vector_creation_is_chosen`
        // (#79): chosen exactly when the live
        // action is admissible, and never
        // otherwise, so creating the events
        // vector to collect this action's
        // events into keys on the proved
        // predicate rather than the bare
        // fallthrough after the gated
        // next-cards clone above, whose exact
        // admissible half it is. In this
        // position the admissible half is
        // therefore always true — determined
        // by the refusal branch above it — so
        // no other combination reaches it; it
        // is kept as the proved, named
        // decision, and the not-chosen arm is
        // unreachable and creates the vector
        // defensively, so the same empty
        // events vector is produced either way.
        let mut events =
            if dekki_ledger::apply_events_vector_creation_is_chosen(live_action_admissible) {
                Vec::new()
            } else {
                // Unreachable: the admission chain
                // above determines the admissible
                // half true here; create defensively.
                Vec::new()
            };
        // The seat-index lookup step is gated by
        // the Verus-proved
        // `apply_seat_index_lookup_is_chosen`
        // (#79): chosen exactly when the live
        // action is admissible, and never
        // otherwise, so looking up the acting
        // seat's index for the action dispatch
        // below keys on the proved predicate
        // rather than the bare fallthrough
        // after the gated events-vector
        // creation above, whose exact
        // admissible half it is. In this
        // position the admissible half is
        // therefore always true — determined
        // by the refusal branch above it — so
        // no other combination reaches it; it
        // is kept as the proved, named
        // decision, and the not-chosen arm is
        // unreachable and looks up the seat
        // index defensively, so the same seat
        // index is produced either way.
        let i = if dekki_ledger::apply_seat_index_lookup_is_chosen(live_action_admissible) {
            State::idx(seat)
        } else {
            // Unreachable: the admission chain
            // above determines the admissible
            // half true here; look up defensively.
            State::idx(seat)
        };
        // The action dispatch step is gated by
        // the Verus-proved
        // `apply_action_dispatch_is_chosen`
        // (#79): chosen exactly when the live
        // action is admissible, and never
        // otherwise, so selecting the action
        // reference the dispatch below matches
        // on keys on the proved predicate
        // rather than the bare fallthrough
        // after the gated seat-index lookup
        // above, whose exact admissible half
        // it is. In this position the
        // admissible half is therefore always
        // true — determined by the refusal
        // branch above it — so no other
        // combination reaches it; it is kept
        // as the proved, named decision, and
        // the not-chosen arm is unreachable
        // and selects the same action
        // reference defensively, so the same
        // action is dispatched either way.
        let dispatched_action =
            if dekki_ledger::apply_action_dispatch_is_chosen(live_action_admissible) {
                action
            } else {
                // Unreachable: the admission chain
                // above determines the admissible
                // half true here; select defensively.
                action
            };
        match dispatched_action {
            Action::Check => {
                // The same Verus-proved `check_is_free` (#79) the
                // legal options offer: the model's
                // `streetBet[p] = currentBet` guard in `Check(p)`.
                // The refusal is likewise the Verus-proved
                // `check_refusal_is_chosen` (#79): chosen exactly
                // when the check is not free, and never otherwise.
                // It sits after the admission chain above, so an
                // action failing several halves keeps the existing
                // error precedence. The absent check-refusal
                // branch is likewise the Verus-proved
                // `check_refusal_absent_is_chosen` (#79): chosen
                // exactly when the check is free, and never
                // otherwise, so recording the check below keys on
                // the proved predicate rather than the bare
                // fallthrough after the refusal branch. In its
                // `else if` the free-check half is therefore
                // always true — determined by the refusal branch
                // above it — so no other combination reaches it;
                // it is kept as the proved, named decision, and
                // the trailing `else` is unreachable and records
                // the check defensively.
                let check_free = dekki_ledger::check_is_free(next.street_bet[i], next.current_bet);
                if dekki_ledger::check_refusal_is_chosen(check_free) {
                    return Err(Error::IllegalAction);
                } else if dekki_ledger::check_refusal_absent_is_chosen(check_free) {
                    // Free check: proceed to recording below.
                } else {
                    // Unreachable: the refusal branch above
                    // determines the free-check half true here.
                    debug_assert!(
                        false,
                        "check refusal branch choice fell through: check_free={check_free}"
                    );
                }
                next.last_acted_bet[i] = Some(next.street_bet[i]);
                events.push(Event::Checked { seat });
            }
            Action::Call => {
                // The Verus-proved `call_payment` (#79) decides what
                // the call pays — the model's `Min(stack[p], owed)`
                // in `Call(p)` (`spec/HoldemBetting.tla`) — and
                // refuses (`None`) when nothing is owed. The
                // refusal is likewise the Verus-proved
                // `call_refusal_is_chosen` (#79): chosen exactly
                // when no call payment is present, and never
                // otherwise. It sits after the admission chain
                // above, so an action failing several halves keeps
                // the existing error precedence. The absent
                // call-refusal branch is likewise the
                // Verus-proved `call_refusal_absent_is_chosen`
                // (#79): chosen exactly when a call payment is
                // present, and never otherwise, so paying the
                // call below keys on the proved predicate
                // rather than the bare fallthrough after the
                // refusal branch. In its `else if` the
                // payment-present half is therefore always true
                // — determined by the refusal branch above it —
                // so no other combination reaches it; it is kept
                // as the proved, named decision, and the trailing
                // `else` is unreachable and pays the call
                // defensively.
                let payment = dekki_ledger::call_payment(
                    next.stacks[i],
                    next.current_bet,
                    next.street_bet[i],
                );
                let payment_present = payment.is_some();
                if dekki_ledger::call_refusal_is_chosen(payment_present) {
                    return Err(Error::IllegalAction);
                } else if dekki_ledger::call_refusal_absent_is_chosen(payment_present) {
                    // Payment present: proceed to paying below.
                } else {
                    // Unreachable: the refusal branch above
                    // determines the payment-present half true here.
                    debug_assert!(
                        false,
                        "call refusal branch choice fell through: payment_present={payment_present}"
                    );
                }
                let paid = payment.expect("call payment present past the refusal gate");
                self.move_to_pot(&mut next, seat, paid)?;
                next.last_acted_bet[i] = Some(next.street_bet[i]);
                events.push(Event::Called {
                    seat,
                    amount: paid,
                    street_total: next.street_bet[i],
                    // All-in is the Verus-proved
                    // `seat_is_all_in` (#79): no chips remain
                    // behind after the call.
                    all_in: dekki_ledger::seat_is_all_in(next.stacks[i]),
                });
            }
            Action::Fold => {
                // The same Verus-proved `seat_owes_chips` (#79) the
                // legal options offer: the model's
                // `streetBet[p] < currentBet` guard in `Fold(p)`.
                // The refusal is likewise the Verus-proved
                // `fold_refusal_is_chosen` (#79): chosen exactly
                // when the seat does not owe chips, and never
                // otherwise. It sits after the admission chain
                // above, so an action failing several halves
                // keeps the existing error precedence. The absent
                // fold-refusal branch is likewise the
                // Verus-proved `fold_refusal_absent_is_chosen`
                // (#79): chosen exactly when the seat owes
                // chips, and never otherwise, so recording the
                // fold below keys on the proved predicate
                // rather than the bare fallthrough after the
                // refusal branch. In its `else if` the
                // owes-chips half is therefore always true
                // — determined by the refusal branch above it —
                // so no other combination reaches it; it is kept
                // as the proved, named decision, and the trailing
                // `else` is unreachable and records the fold
                // defensively.
                let owes_chips =
                    dekki_ledger::seat_owes_chips(next.street_bet[i], next.current_bet);
                if dekki_ledger::fold_refusal_is_chosen(owes_chips) {
                    return Err(Error::IllegalAction);
                } else if dekki_ledger::fold_refusal_absent_is_chosen(owes_chips) {
                    // Seat owes chips: proceed to recording below.
                } else {
                    // Unreachable: the refusal branch above
                    // determines the owes-chips half true here.
                    debug_assert!(
                        false,
                        "fold refusal branch choice fell through: owes_chips={owes_chips}"
                    );
                }
                next.folded[i] = true;
                next.last_acted_bet[i] = Some(next.street_bet[i]);
                events.push(Event::Folded { seat });
            }
            Action::WagerTo(target) => {
                let (delta, full_raise) = self.check_wager(&next, seat, *target)?;
                self.move_to_pot(&mut next, seat, delta)?;
                self.apply_wager(&mut next, seat, *target, full_raise);
                events.push(Event::Wagered {
                    seat,
                    amount: delta,
                    street_total: *target,
                    full_raise,
                    // All-in is the Verus-proved
                    // `seat_is_all_in` (#79): the model's
                    // `isAllIn` at `target = maxTarget` leaves
                    // no chips behind.
                    all_in: dekki_ledger::seat_is_all_in(next.stacks[i]),
                });
            }
            Action::AllIn => {
                // The all-in wagers to the Verus-proved
                // `max_wager_target` (#79): the model's
                // `maxTarget == streetBet[p] + stack[p]` in
                // `WagerTo(p, target)`, where `isAllIn` holds
                // exactly at that target. A restored street bet
                // plus stack may overflow `u64` (see
                // `legal_options`); refuse with the typed
                // overflow error.
                let target = dekki_ledger::max_wager_target(next.street_bet[i], next.stacks[i])
                    .ok_or(Error::Overflow)?;
                // The call/wager split is the Verus-proved
                // `all_in_is_call` (#79): an all-in target not
                // exceeding the current bet is the model's
                // `Call(p)` case at `target = maxTarget`
                // (`spec/HoldemBetting.tla`); above it, the
                // `WagerTo(p, maxTarget)` case below. The
                // Verus-proved `seat_owes_chips` (#79) is the
                // model's `streetBet[p] < currentBet` guard in
                // `Call(p)`. Both together are the Verus-proved
                // `all_in_call_is_admissible` (#79): the all-in
                // proceeds as a call only when it is
                // call-shaped and the seat owes chips; a
                // call-shaped all-in owing nothing still
                // refuses below, and a wager-shaped all-in is
                // unchanged. That with the call shape is the
                // Verus-proved `all_in_is_admissible` (#79):
                // the all-in is admitted only as a
                // call-admissible call or as a wager-shaped
                // all-in (still subject to `check_wager`
                // below), and a call-shaped all-in owing
                // nothing is refused. The target above is
                // still computed first, so its overflow
                // refusal still precedes the illegal-action
                // refusal, keeping the existing error
                // precedence. Both halves together are
                // the Verus-proved `all_in_call_is_chosen`
                // (#79): the all-in proceeds as a call
                // exactly when it is admissible and
                // call-admissible, and never otherwise,
                // so an admissible wager-shaped all-in
                // still proceeds through `check_wager`
                // below and an inadmissible all-in keeps
                // its refusal above the branch choice.
                // In the `else if` below, `is_admissible`
                // is therefore always true — fixed by
                // that refusal — so the predicate's
                // first conjunct can never reject there
                // and `call_admissible` decides; it is
                // kept as the proved, named decision.
                // The wager path is likewise the
                // Verus-proved `all_in_wager_is_chosen`
                // (#79): the all-in proceeds through
                // `check_wager` exactly when it is
                // admissible and not call-admissible,
                // and never otherwise. In the final
                // `else if` below both halves are
                // therefore fixed by the refusal and
                // call branch above it, so no other
                // combination reaches it; it is kept
                // as the proved, named decision, and
                // the trailing `else` is unreachable
                // and refuses defensively.
                let all_in_is_call = dekki_ledger::all_in_is_call(target, next.current_bet);
                let owes_chips =
                    dekki_ledger::seat_owes_chips(next.street_bet[i], next.current_bet);
                let call_admissible =
                    dekki_ledger::all_in_call_is_admissible(all_in_is_call, owes_chips);
                let is_admissible =
                    dekki_ledger::all_in_is_admissible(call_admissible, all_in_is_call);
                // The refusal is likewise the Verus-proved
                // `all_in_refusal_is_chosen` (#79): chosen exactly
                // when the all-in is not admissible, and never
                // otherwise. It sits after the admission chain
                // above and after the max-target overflow refusal,
                // so an action failing several halves keeps the
                // existing error precedence. The absent
                // all-in-refusal branch is likewise the
                // Verus-proved
                // `all_in_refusal_absent_is_chosen` (#79):
                // chosen exactly when the all-in is
                // admissible, and never otherwise, so the
                // call/wager branch choice below keys on
                // the proved predicate rather than the
                // bare fallthrough after the refusal
                // branch. In its `else if` the
                // admissibility half is therefore always
                // true — determined by the refusal branch
                // above it — so no other combination
                // reaches it; it is kept as the proved,
                // named decision, and the trailing `else`
                // is unreachable and proceeds to the
                // branch choice defensively.
                if dekki_ledger::all_in_refusal_is_chosen(is_admissible) {
                    return Err(Error::IllegalAction);
                } else if dekki_ledger::all_in_refusal_absent_is_chosen(is_admissible) {
                    // Admissible all-in: proceed to branch choice below.
                } else {
                    // Unreachable: the refusal branch above
                    // determines the admissibility half true here.
                    debug_assert!(
                        false,
                        "all-in refusal branch choice fell through: is_admissible={is_admissible}"
                    );
                }
                if dekki_ledger::all_in_call_is_chosen(is_admissible, call_admissible) {
                    // All-in call (possibly short): the stack does not
                    // cover what is owed.
                    let paid = next.stacks[i];
                    self.move_to_pot(&mut next, seat, paid)?;
                    next.last_acted_bet[i] = Some(next.street_bet[i]);
                    events.push(Event::Called {
                        seat,
                        amount: paid,
                        street_total: next.street_bet[i],
                        all_in: true,
                    });
                } else if dekki_ledger::all_in_wager_is_chosen(is_admissible, call_admissible) {
                    let (delta, full_raise) = self.check_wager(&next, seat, target)?;
                    self.move_to_pot(&mut next, seat, delta)?;
                    self.apply_wager(&mut next, seat, target, full_raise);
                    events.push(Event::Wagered {
                        seat,
                        amount: delta,
                        street_total: target,
                        full_raise,
                        all_in: true,
                    });
                } else {
                    // Unreachable: the refusal and call
                    // branch above fix both halves of
                    // `all_in_wager_is_chosen` true.
                    debug_assert!(
                        false,
                        "all-in branch choice fell through: is_admissible={is_admissible}, \
                         call_admissible={call_admissible}"
                    );
                    return Err(Error::IllegalAction);
                }
            }
        }
        // Advance the turn, or close the street (and run out / settle)
        // when it is ready. The street-close decision itself is the
        // Verus-proved `street_close_is_chosen` (#79): chosen exactly
        // when the street is ready to close
        // (`street_ready_to_close` via `street_ready`), and never
        // otherwise, so closing the street keys on the proved
        // predicate rather than the bare `street_ready` flag, and a
        // street that is not ready advances the turn exactly as
        // before.
        // The turn-advance branch is likewise the
        // Verus-proved `turn_advance_is_chosen` (#79):
        // chosen exactly when the street is not ready
        // to close, and never otherwise, so advancing
        // the turn keys on the proved predicate rather
        // than the bare `else` after the street-close
        // branch. In its `else if` the street-ready
        // half is therefore always false — fixed by
        // the street-close branch above it — so no
        // other combination reaches it; it is kept as
        // the proved, named decision, and the trailing
        // `else` is unreachable and advances the turn
        // the same way defensively.
        // The street-ready computation step is
        // gated by the Verus-proved
        // `apply_street_ready_computation_is_chosen`
        // (#79): chosen exactly when the live
        // action is admissible, and never
        // otherwise, so computing whether the
        // street is ready keys on the proved
        // predicate rather than the bare
        // fallthrough after the gated action
        // dispatch above, whose exact admissible
        // half it is. In this position the
        // admissible half is therefore always
        // true — determined by the refusal
        // branch above it — so no other
        // combination reaches it; it is kept
        // as the proved, named decision, and
        // the not-chosen arm is unreachable
        // and computes `street_ready`
        // defensively, so the same value feeds
        // the street-close decision below
        // either way.
        let street_ready =
            if dekki_ledger::apply_street_ready_computation_is_chosen(live_action_admissible) {
                next.street_ready()
            } else {
                // Unreachable: the admission chain
                // above determines the admissible
                // half true here; compute defensively.
                next.street_ready()
            };
        if dekki_ledger::street_close_is_chosen(street_ready) {
            // The `close_streets` call step is
            // gated by the Verus-proved
            // `apply_close_streets_call_is_chosen`
            // (#79): chosen exactly when the live
            // action is admissible, and never
            // otherwise, so closing the street
            // keys on the proved predicate rather
            // than the bare fallthrough inside
            // the street-close branch, whose
            // exact admissible half it is. In
            // this position the admissible half
            // is therefore always true —
            // determined by the refusal branch
            // above it — so no other combination
            // reaches it; it is kept as the
            // proved, named decision, and the
            // not-chosen arm is unreachable and
            // calls `close_streets` defensively,
            // so the street closes the same way
            // either way.
            if dekki_ledger::apply_close_streets_call_is_chosen(live_action_admissible) {
                self.close_streets(&mut next, &mut next_cards, &mut events)?;
            } else {
                // Unreachable: the admission chain
                // above determines the admissible
                // half true here; close defensively.
                self.close_streets(&mut next, &mut next_cards, &mut events)?;
            }
        } else if dekki_ledger::turn_advance_is_chosen(street_ready) {
            // The turn-advance assignment step is
            // gated by the Verus-proved
            // `apply_turn_advance_assignment_is_chosen`
            // (#79): chosen exactly when the live
            // action is admissible, and never
            // otherwise, so assigning the next
            // turn keys on the proved predicate
            // rather than the bare fallthrough
            // inside the turn-advance branch,
            // whose exact admissible half it is.
            // In this position the admissible
            // half is therefore always true —
            // determined by the refusal branch
            // above it — so no other combination
            // reaches it; it is kept as the
            // proved, named decision, and the
            // not-chosen arm is unreachable and
            // performs the same assignment
            // defensively, so the turn advances
            // the same way either way.
            if dekki_ledger::apply_turn_advance_assignment_is_chosen(live_action_admissible) {
                next.turn =
                    next.first_clockwise_from(next.next_clockwise(seat), &next.needs_action());
            } else {
                // Unreachable: the admission chain
                // above determines the admissible
                // half true here; assign defensively.
                next.turn =
                    next.first_clockwise_from(next.next_clockwise(seat), &next.needs_action());
            }
        } else {
            // The trailing unreachable-else step
            // is gated by the Verus-proved
            // `apply_trailing_unreachable_else_is_chosen`
            // (#79): chosen exactly when the
            // live action is admissible, and
            // never otherwise, so this step
            // keys on the proved predicate
            // rather than the bare fallthrough
            // into the trailing else, whose
            // exact admissible half it is. In
            // this position the admissible
            // half is therefore always true —
            // determined by the refusal branch
            // above it — so no other
            // combination reaches it; it is
            // kept as the proved, named
            // decision, and the not-chosen arm
            // is unreachable and performs the
            // same `debug_assert` and turn
            // assignment defensively, so the
            // turn advances the same way
            // either way. This branch itself
            // remains unreachable: the
            // street-close branch above fixes
            // the street-ready half false here.
            if dekki_ledger::apply_trailing_unreachable_else_is_chosen(live_action_admissible) {
                debug_assert!(
                    false,
                    "turn-advance branch choice fell through: street_ready={street_ready}"
                );
                next.turn =
                    next.first_clockwise_from(next.next_clockwise(seat), &next.needs_action());
            } else {
                // Unreachable: the admission chain
                // above determines the admissible
                // half true here; assert and
                // assign defensively.
                debug_assert!(
                    false,
                    "turn-advance branch choice fell through: street_ready={street_ready}"
                );
                next.turn =
                    next.first_clockwise_from(next.next_clockwise(seat), &next.needs_action());
            }
        }
        // The `Ok(Transition { ... })`
        // construction step is gated by
        // the Verus-proved
        // `apply_ok_transition_construction_is_chosen`
        // (#79): chosen exactly when the
        // live action is admissible, and
        // never otherwise, so returning
        // the transition keys on the
        // proved predicate rather than
        // the bare fallthrough to the end
        // of `apply`, whose exact
        // admissible half it is. In this
        // position the admissible half is
        // therefore always true —
        // determined by the refusal branch
        // above it — so no other
        // combination reaches it; it is
        // kept as the proved, named
        // decision, and the not-chosen
        // arm is unreachable and returns
        // the same `Transition`
        // defensively, so `apply` returns
        // the same way either way.
        if dekki_ledger::apply_ok_transition_construction_is_chosen(live_action_admissible) {
            Ok(Transition {
                state: next,
                cards: next_cards,
                events,
            })
        } else {
            // Unreachable: the admission chain
            // above determines the admissible
            // half true here; return the same
            // transition defensively.
            Ok(Transition {
                state: next,
                cards: next_cards,
                events,
            })
        }
    }

    fn is_complete(&self, state: &Self::State) -> bool {
        // Completeness is the Verus-proved
        // `hand_is_complete` (#79): exactly the complete
        // phase, never a betting street.
        // The phase-complete check step is
        // gated by the Verus-proved
        // `is_complete_phase_complete_check_is_chosen`
        // (#79): chosen exactly when the
        // phase is complete, and never
        // otherwise, so computing the
        // check keys on the proved
        // predicate rather than the bare
        // phase comparison, whose exact
        // complete half it is. The
        // not-chosen arm still computes
        // the same check defensively, so
        // `is_complete` answers the same
        // way either way.
        let phase_is_complete = state.phase == Phase::Complete;
        if dekki_ledger::is_complete_phase_complete_check_is_chosen(phase_is_complete) {
            dekki_ledger::hand_is_complete(state.phase == Phase::Complete)
        } else {
            // Not chosen: the phase is not
            // complete; compute the same
            // check defensively.
            dekki_ledger::hand_is_complete(state.phase == Phase::Complete)
        }
    }

    /// Rule-authorized reveal: at showdown, hole cards in `shown` are
    /// visible to everyone; mucked and folded hands stay visible only to
    /// their owner. Everything else follows the default (own hand to its
    /// owner, board and public zones to all, burn and stock hidden). The
    /// projections and replays that consume this hook belong to #55.
    ///
    /// `State` is public and deserializable, so a restored or hand-built
    /// state can carry a `Showdown` outcome no engine state has: during
    /// betting, or with a folded (or unseated) seat in `shown`. The
    /// engine only sets an outcome on a complete hand and only lists
    /// non-folded contenders in `shown`, so the reveal is gated on that
    /// invariant instead of trusting the stored list alone.
    fn card_visible(
        &self,
        state: &Self::State,
        cards: &HandCards,
        card: Card,
        viewer: Viewer,
    ) -> bool {
        // Only a complete hand's showdown may reveal hole
        // cards: the Verus-proved `hand_is_complete` (#79)
        // gates the reveal, so a showdown outcome stored on
        // a betting state exposes nothing. That half is
        // joined with the contender reveal below in the
        // Verus-proved
        // `showdown_complete_contender_reveal_is_consistent`
        // (#79). This reveal half is joined with the
        // default visibility below in the Verus-proved
        // `card_is_visible_by_reveal_or_default` (#79):
        // the card is visible exactly when either half
        // holds, and hidden when neither does.
        // The showdown-hand match step is
        // gated by the Verus-proved
        // `card_visible_showdown_hand_match_is_chosen`
        // (#79): chosen exactly when the
        // outcome is a showdown and the
        // card sits in a hand zone, and
        // never otherwise, so entering
        // the reveal match keys on the
        // proved predicate rather than
        // the bare outcome/zone pattern,
        // whose exact match half it is.
        // The not-chosen arm still
        // evaluates the same match
        // defensively, so `card_visible`
        // answers the same way either
        // way.
        let showdown_hand_match = matches!(
            (&state.outcome, cards.zone_of(card)),
            (Some(Outcome::Showdown(_)), Some(Zone::Hand(_)))
        );
        let evaluate_showdown_reveal = || match (&state.outcome, cards.zone_of(card)) {
            (Some(Outcome::Showdown(showdown)), Some(Zone::Hand(owner))) => {
                // Seat membership is the Verus-proved `is_seated`
                // (#79): only a seat in `1..=seats()` can have its
                // hole cards revealed, so a restored or hand-built
                // state naming an unseated owner in `shown` never
                // exposes that hand (and never indexes the folded
                // array past the table).
                // The owner-seated check step is
                // gated by the Verus-proved
                // `card_visible_owner_seated_check_is_chosen`
                // (#79): chosen exactly when the
                // showdown-hand match holds, and
                // never otherwise, so computing
                // the check keys on the proved
                // predicate rather than the
                // bare match half, whose exact
                // value it is. The not-chosen
                // arm still computes the same
                // check defensively, so
                // `card_visible` answers the
                // same way either way.
                let owner_is_seated =
                    if dekki_ledger::card_visible_owner_seated_check_is_chosen(showdown_hand_match)
                    {
                        dekki_ledger::is_seated(u64::from(owner.0), u64::from(state.seats()))
                    } else {
                        // Not chosen: no showdown hand;
                        // compute the same check
                        // defensively.
                        dekki_ledger::is_seated(u64::from(owner.0), u64::from(state.seats()))
                    };
                // Contender membership is the Verus-proved
                // `seat_is_contender` (#79): only a non-folded
                // contender's hole cards can be rule-revealed, so
                // a folded seat named in a restored `shown` list
                // stays hidden exactly as the inline flag read
                // kept it.
                // Shown membership is the Verus-proved
                // `seat_is_shown` (#79): only a seat listed
                // among the shown seats has its hole cards
                // revealed to everyone, so a mucked or folded
                // hand absent from the list stays hidden.
                // Mucked membership is the Verus-proved
                // `seat_is_mucked` (#79): a seat listed among
                // the mucked seats keeps its hole cards hidden
                // even if a restored or hand-built state also
                // lists it among the shown seats, so the
                // mucking rule cannot be undone by the stored
                // lists alone. Engine states keep shown and
                // mucked disjoint, so this gate never fires
                // there. Both halves together are the
                // Verus-proved `showdown_reveal_is_consistent`
                // (#79): the reveal proceeds only when the
                // seat is shown and not mucked, and never
                // otherwise. Both halves together with
                // contender membership are the
                // Verus-proved
                // `showdown_contender_reveal_is_consistent`
                // (#79): the reveal proceeds only when
                // the seat is a contender and its
                // showdown reveal is consistent, and
                // never otherwise. Both halves together
                // with hand completeness are the
                // Verus-proved
                // `showdown_complete_contender_reveal_is_consistent`
                // (#79): the reveal proceeds only when
                // the hand is complete and the seat's
                // contender reveal is consistent, and
                // never otherwise. Both halves together
                // with seat membership are the
                // Verus-proved
                // `showdown_seated_complete_contender_reveal_is_consistent`
                // (#79): the reveal proceeds only when
                // the owner is seated and the seat's
                // complete-contender reveal is
                // consistent, and never otherwise. The
                // seated half still short-circuits
                // before the folded-array read below,
                // so an unseated owner never indexes
                // past the table. That gating is
                // itself the Verus-proved
                // `showdown_reveal_scan_is_chosen`
                // (#79): chosen exactly when the
                // owner is seated, and never
                // otherwise, so the reveal half
                // below is computed only for a
                // seated owner, keying on the
                // proved predicate rather than the
                // bare seated half, whose exact
                // value it is.
                // The reveal-consistency check
                // step is gated by the
                // Verus-proved
                // `card_visible_reveal_consistency_check_is_chosen`
                // (#79): chosen exactly when
                // the showdown-hand match
                // holds, and never otherwise,
                // so computing the
                // contender/shown/mucked
                // reveal-consistency value
                // keys on the proved
                // predicate rather than the
                // bare match half, whose
                // exact value it is. The
                // not-chosen arm still
                // computes the same value
                // defensively (through the
                // shared closure, preserving
                // the seated short-circuit
                // before the folded-array
                // read), so `card_visible`
                // answers the same way
                // either way.
                let compute_reveal_consistency = || {
                    dekki_ledger::showdown_seated_complete_contender_reveal_is_consistent(
                        owner_is_seated,
                        dekki_ledger::showdown_reveal_scan_is_chosen(owner_is_seated)
                            && dekki_ledger::showdown_complete_contender_reveal_is_consistent(
                                dekki_ledger::hand_is_complete(state.phase == Phase::Complete),
                                dekki_ledger::showdown_contender_reveal_is_consistent(
                                    dekki_ledger::seat_is_contender(
                                        state.folded[State::idx(owner)],
                                    ),
                                    dekki_ledger::showdown_reveal_is_consistent(
                                        dekki_ledger::seat_is_shown(count_u64(
                                            showdown
                                                .shown
                                                .iter()
                                                .filter(|&shown| shown == &owner)
                                                .count(),
                                        )),
                                        dekki_ledger::seat_is_mucked(count_u64(
                                            showdown
                                                .mucked
                                                .iter()
                                                .filter(|&mucked| mucked == &owner)
                                                .count(),
                                        )),
                                    ),
                                ),
                            ),
                    )
                };
                if dekki_ledger::card_visible_reveal_consistency_check_is_chosen(
                    showdown_hand_match,
                ) {
                    compute_reveal_consistency()
                } else {
                    // Not chosen: no showdown
                    // hand; compute the same
                    // value defensively.
                    compute_reveal_consistency()
                }
            }
            _ => false,
        };
        let showdown_reveal_authorized =
            if dekki_ledger::card_visible_showdown_hand_match_is_chosen(showdown_hand_match) {
                evaluate_showdown_reveal()
            } else {
                // Not chosen: no showdown hand;
                // evaluate the same match
                // defensively.
                evaluate_showdown_reveal()
            };
        // Default visibility is the Verus-proved
        // `default_card_is_visible` (#79): outside the
        // showdown reveal above, a hand zone is visible
        // exactly when the viewer's seat is its owner
        // (the Verus-proved `viewer_is_hand_owner`; a
        // rail viewer owns no hand), and any other zone
        // exactly when it is publicly visible (the
        // Verus-proved `zone_is_publicly_visible`:
        // board, trick, and public zones to everyone;
        // stock, burn, kitty, discard, and no zone
        // hidden). Neither half can make the other zone
        // kind visible.
        // The default-visibility check
        // step is gated by the
        // Verus-proved
        // `card_visible_default_visibility_check_is_chosen`
        // (#79): chosen exactly when
        // the showdown-hand match
        // holds, and never otherwise,
        // so computing the
        // default-visibility value
        // (the zone read joined
        // through
        // `default_card_is_visible`)
        // keys on the proved
        // predicate rather than the
        // bare match half, whose
        // exact value it is. The
        // not-chosen arm still
        // computes the same value
        // defensively (through the
        // shared closure), so
        // `card_visible` answers the
        // same way either way.
        let compute_default_visibility = || {
            let zone = cards.zone_of(card);
            dekki_ledger::default_card_is_visible(
                matches!(zone, Some(Zone::Hand(_))),
                match zone {
                    Some(Zone::Hand(owner)) => dekki_ledger::viewer_is_hand_owner(
                        match viewer {
                            Viewer::Seat(seat) => Some(u64::from(seat.0)),
                            Viewer::Rail => None,
                        },
                        u64::from(owner.0),
                    ),
                    _ => false,
                },
                dekki_ledger::zone_is_publicly_visible(
                    zone == Some(Zone::Board),
                    zone == Some(Zone::Trick),
                    zone == Some(Zone::Public),
                ),
            )
        };
        let default_visibility =
            if dekki_ledger::card_visible_default_visibility_check_is_chosen(showdown_hand_match) {
                compute_default_visibility()
            } else {
                // Not chosen: no showdown
                // hand; compute the same
                // value defensively.
                compute_default_visibility()
            };
        // The reveal-or-default join
        // step is gated by the
        // Verus-proved
        // `card_visible_reveal_or_default_join_is_chosen`
        // (#79): chosen exactly when
        // the showdown-hand match
        // holds, and never otherwise,
        // so joining the
        // showdown-reveal authorization
        // with the default-visibility
        // value through
        // `card_is_visible_by_reveal_or_default`
        // keys on the proved
        // predicate rather than the
        // bare match half, whose
        // exact value it is. The
        // not-chosen arm still
        // computes the same join
        // defensively (through the
        // shared closure), so
        // `card_visible` answers the
        // same way either way.
        let compute_reveal_or_default = || {
            dekki_ledger::card_is_visible_by_reveal_or_default(
                showdown_reveal_authorized,
                default_visibility,
            )
        };
        if dekki_ledger::card_visible_reveal_or_default_join_is_chosen(showdown_hand_match) {
            compute_reveal_or_default()
        } else {
            // Not chosen: no showdown
            // hand; compute the same
            // join defensively.
            compute_reveal_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_rules_core::DeterministicEntropy;

    fn config() -> Config {
        Config {
            small_blind: 1,
            big_blind: 2,
            starting_stack: 100,
        }
    }

    #[test]
    fn count_u64_is_exact_and_saturates_at_the_top() {
        // The conversion every count fed to a Verus-proved
        // predicate goes through (#79): exact for real counts,
        // and the largest count stays the largest `u64` rather
        // than wrapping to a small one a `>= 1` membership
        // predicate would misread.
        assert_eq!(count_u64(0), 0);
        assert_eq!(count_u64(1), 1);
        assert_eq!(count_u64(MAX_SEATS), 10);
        #[cfg(target_pointer_width = "64")]
        assert_eq!(count_u64(usize::MAX), u64::MAX);
    }

    #[test]
    fn seat_u8_is_exact_and_saturates_at_the_top() {
        // The conversion every proved seat/count/distance
        // result goes through (#79): exact for real seats,
        // and a value past `u8` stays past every real seat
        // rather than truncating onto one (256 would wrap
        // to the invalid seat 0).
        assert_eq!(seat_u8(0), 0);
        assert_eq!(seat_u8(1), 1);
        assert_eq!(seat_u8(count_u64(MAX_SEATS)), 10);
        assert_eq!(seat_u8(u64::from(u8::MAX)), u8::MAX);
        assert_eq!(seat_u8(u64::from(u8::MAX) + 1), u8::MAX);
        assert_eq!(seat_u8(u64::MAX), u8::MAX);
        // The deal paths build eligible seats from a stack
        // index through this composition: index i is seat
        // i + 1 for every seat at the table.
        for index in 0..MAX_SEATS {
            assert_eq!(seat_u8(count_u64(index) + 1), seat_u8(count_u64(index + 1)));
        }
        assert_eq!(seat_u8(count_u64(0) + 1), 1);
        assert_eq!(seat_u8(count_u64(MAX_SEATS - 1) + 1), 10);
    }

    fn dealt(seed: u64, seats: u8, stacks: &[u64], button: Seat) -> (State, HandCards) {
        let mut entropy = DeterministicEntropy::new(seed);
        let dealt = Holdem
            .deal_with_button(&config(), seats, button, stacks, &mut entropy)
            .expect("deal");
        (dealt.transition.state, dealt.transition.cards)
    }

    fn dealt_default(seed: u64, seats: u8) -> (State, HandCards) {
        let mut entropy = DeterministicEntropy::new(seed);
        let dealt = Holdem.deal(&config(), seats, &mut entropy).expect("deal");
        (dealt.transition.state, dealt.transition.cards)
    }

    fn apply(
        state: &State,
        cards: &HandCards,
        seat: Seat,
        action: Action,
    ) -> (State, HandCards, Vec<Event>) {
        let transition = Holdem.apply(state, cards, seat, &action).expect("apply");
        (transition.state, transition.cards, transition.events)
    }

    /// Model `ChipConservation`: stacks plus escrow equal the issued chips.
    fn assert_conservation(state: &State) {
        let stacks: u64 = state.stacks.iter().sum();
        let escrow: u64 = state.contribution.iter().sum();
        assert_eq!(
            stacks + escrow,
            state.issued,
            "chips conserved: stacks {stacks} + escrow {escrow} != issued {}",
            state.issued
        );
    }

    /// Model `NoOutOfTurnAction` + `StreetCloseValid`: when betting, the
    /// turn seat is one that needs to act.
    fn assert_turn_valid(state: &State) {
        if state.phase == Phase::Betting {
            if state.street_ready() {
                assert_eq!(state.turn, None, "ready street has no turn");
            } else {
                let turn = state.turn.expect("live street has a turn");
                assert!(
                    state.needs_action().contains(&turn),
                    "turn seat {turn:?} needs to act"
                );
            }
        } else {
            assert_eq!(state.turn, None, "complete hand has no turn");
            assert!(state.outcome.is_some(), "complete hand has an outcome");
        }
    }

    /// Play a hand to completion with a deterministic pseudo-random policy
    /// (check/call mostly, sometimes raise to the minimum or go all-in),
    /// checking the model invariants after every step. Returns the final
    /// state and cards.
    fn play_hand(seed: u64, seats: u8, stacks: &[u64], button: Seat) -> (State, HandCards) {
        play_hand_with(seed, seats, stacks, button, true)
    }

    /// [`play_hand`] with folding enabled or disabled. The showdown
    /// recomputation test disables folding so the hand reaches showdown.
    fn play_hand_with(
        seed: u64,
        seats: u8,
        stacks: &[u64],
        button: Seat,
        allow_fold: bool,
    ) -> (State, HandCards) {
        let (mut state, mut cards) = dealt(seed, seats, stacks, button);
        assert_conservation(&state);
        assert_turn_valid(&state);
        // Tiny LCG for action choices; the seed makes the walk repeatable.
        let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut next_rand = move || {
            rng = rng
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            rng
        };
        for _ in 0..500 {
            if state.phase == Phase::Complete {
                break;
            }
            let seat = state.turn.expect("live hand has a turn");
            // The automatic fallback must be legal whenever it exists.
            if let Some(fallback) = Holdem.automatic_action(&state, &cards, seat) {
                assert!(
                    Holdem
                        .legal_actions(&state, &cards, seat)
                        .contains(&fallback),
                    "automatic action {fallback:?} is legal"
                );
            }
            let options = Holdem.legal_options(&state, seat);
            let roll = next_rand() % 100;
            let action = if options.check && roll < 40 {
                Action::Check
            } else if let Some((min_target, max_target)) = options.wager
                && roll < 55
            {
                // Raise to the minimum, or sometimes to a random target in
                // range (exercising non-minimum raises and short all-ins).
                let span = max_target - min_target;
                let extra = if span == 0 {
                    0
                } else {
                    next_rand() % (span + 1)
                };
                Action::WagerTo(min_target + extra)
            } else if options.all_in_total.is_some() && roll < 60 {
                Action::AllIn
            } else if allow_fold && options.fold && roll >= 85 {
                Action::Fold
            } else if options.call_amount.is_some() {
                Action::Call
            } else if options.fold {
                Action::Fold
            } else if options.check {
                Action::Check
            } else {
                panic!("turn seat {seat:?} has no legal action: {options:?}");
            };
            let (next_state, next_cards, _) = apply(&state, &cards, seat, action);
            state = next_state;
            cards = next_cards;
            assert_conservation(&state);
            assert_turn_valid(&state);
        }
        assert_eq!(state.phase, Phase::Complete, "hand ends within 500 actions");
        assert!(state.contribution.iter().all(|&c| c == 0), "escrow emptied");
        assert_eq!(
            state.stacks.iter().sum::<u64>(),
            state.issued,
            "all chips back in stacks"
        );
        (state, cards)
    }

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-game-holdem");
    }

    #[test]
    fn deal_posts_blinds_three_handed() {
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.button, Seat(1));
        assert_eq!(state.street, Street::Preflop);
        assert_eq!(state.stacks[..3], [100, 99, 98]);
        assert_eq!(state.street_bet[..3], [0, 1, 2]);
        assert_eq!(state.contribution[..3], [0, 1, 2]);
        assert_eq!(state.current_bet, 2);
        assert_eq!(state.last_full_raise, 2);
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.issued, 300);
        for seat in [Seat(1), Seat(2), Seat(3)] {
            assert_eq!(cards.cards_in(Zone::Hand(seat)).len(), 2);
        }
        assert_eq!(cards.drawn(), 6);
        assert_eq!(
            Holdem.current_pots(&state),
            vec![Pot {
                // The big blind's second chip is uncalled, so it is not in
                // any pot yet (virtually returned first).
                amount: 2,
                eligible: vec![Seat(2), Seat(3)],
                winners: Vec::new(),
                refund_to: None,
            }]
        );
        assert_conservation(&state);
    }

    #[test]
    fn current_pots_exclude_a_folded_contributor_from_eligibility() {
        // The folded list `current_pots` hands decomposition is
        // the seated non-contenders (the negation of the proved
        // `seat_is_contender`, #79): a folded contributor's chips
        // stay in the pot, but the seat is never eligible.
        let (mut state, _cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        state.contribution[..3].copy_from_slice(&[10, 10, 10]);
        state.street_bet[..3].copy_from_slice(&[10, 10, 10]);
        state.folded[1] = true;
        assert_eq!(
            Holdem.current_pots(&state),
            vec![Pot {
                amount: 30,
                eligible: vec![Seat(1), Seat(3)],
                winners: Vec::new(),
                refund_to: None,
            }]
        );
    }

    #[test]
    fn deal_at_host_seat_counts_wraps_blinds_past_the_last_seat() {
        // #79 seat counts: hosts configure tables at 6, 9 or 10 seats
        // (docs/rules/holdem.md §1). With the button on the last seat,
        // the blinds and the first preflop actor wrap to seats 1, 2
        // and 3 at every host size.
        for seats in [6u8, 9, 10] {
            let stacks = vec![100u64; usize::from(seats)];
            let (state, cards) = dealt(7, seats, &stacks, Seat(seats));
            assert_eq!(state.seat_count, seats);
            assert_eq!(state.button, Seat(seats));
            assert_eq!(state.street, Street::Preflop);
            assert_eq!(state.street_bet[0], 1, "small blind wraps to seat 1");
            assert_eq!(state.street_bet[1], 2, "big blind wraps to seat 2");
            assert!(
                state.street_bet[2..usize::from(seats)]
                    .iter()
                    .all(|&bet| bet == 0),
                "only the blinds are committed at the deal"
            );
            assert_eq!(state.current_bet, 2);
            // Preflop action starts clockwise from the big blind.
            assert_eq!(state.turn, Some(Seat(3)));
            assert_eq!(state.issued, 100 * u64::from(seats));
            for seat in (1..=seats).map(Seat) {
                assert_eq!(cards.cards_in(Zone::Hand(seat)).len(), 2);
            }
            assert_eq!(cards.drawn(), 2 * usize::from(seats));
            assert_conservation(&state);
            assert_turn_valid(&state);
        }
    }

    #[test]
    fn deal_heads_up_button_posts_small_blind_and_acts_first() {
        let (state, cards) = dealt(7, 2, &[100, 100], Seat(1));
        assert_eq!(state.stacks[..2], [99, 98]);
        assert_eq!(state.street_bet[..2], [1, 2]);
        assert_eq!(state.current_bet, 2);
        // Heads-up preflop action starts with the button (the small blind).
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(cards.cards_in(Zone::Hand(Seat(1))).len(), 2);
        assert_eq!(cards.cards_in(Zone::Hand(Seat(2))).len(), 2);
        assert_conservation(&state);
    }

    #[test]
    fn deal_short_stack_blind_is_all_in_for_less() {
        let (state, _) = dealt(7, 3, &[100, 1, 100], Seat(1));
        assert_eq!(state.stacks[..3], [100, 0, 98]);
        assert_eq!(state.street_bet[..3], [0, 1, 2]);
        assert_eq!(state.current_bet, 2);
        assert_eq!(state.turn, Some(Seat(1)));
        assert_conservation(&state);
    }

    #[test]
    fn deal_runs_out_at_once_when_blinds_put_everyone_all_in() {
        let (state, cards) = dealt(7, 2, &[1, 2], Seat(1));
        assert_eq!(state.phase, Phase::Complete);
        assert!(matches!(state.outcome, Some(Outcome::Showdown(_))));
        assert_eq!(cards.cards_in(Zone::Board).len(), 5);
        assert_eq!(cards.cards_in(Zone::Burn).len(), 3);
        assert_eq!(cards.drawn(), 2 * 2 + 8);
        assert_conservation(&state);
    }

    #[test]
    fn deal_rejects_bad_configs_stacks_and_dead_button() {
        let mut entropy = DeterministicEntropy::new(1);
        let no_blind = Config {
            small_blind: 0,
            ..config()
        };
        assert_eq!(
            Holdem
                .deal_with_button(&no_blind, 3, Seat(1), &[100, 100, 100], &mut entropy)
                .unwrap_err(),
            Error::InvalidBlinds
        );
        let inverted = Config {
            small_blind: 5,
            big_blind: 2,
            ..config()
        };
        assert_eq!(
            Holdem
                .deal_with_button(&inverted, 3, Seat(1), &[100, 100, 100], &mut entropy)
                .unwrap_err(),
            Error::InvalidBlinds
        );
        assert_eq!(
            Holdem
                .deal_with_button(&config(), 1, Seat(1), &[100], &mut entropy)
                .unwrap_err(),
            Error::WrongSeatCount
        );
        assert_eq!(
            Holdem
                .deal_with_button(&config(), 3, Seat(1), &[100, 0, 0], &mut entropy)
                .unwrap_err(),
            Error::TooFewPlayers
        );
        assert_eq!(
            Holdem
                .deal_with_button(&config(), 3, Seat(2), &[100, 0, 100], &mut entropy)
                .unwrap_err(),
            Error::DeadButtonUnsupported
        );
        assert_eq!(
            Holdem
                .deal_with_button(&config(), 3, Seat(1), &[100, 100], &mut entropy)
                .unwrap_err(),
            Error::BadStacks
        );
        let zero_stack = Config {
            starting_stack: 0,
            ..config()
        };
        assert_eq!(
            Holdem.deal(&zero_stack, 3, &mut entropy).unwrap_err(),
            Error::InvalidStartingStack
        );
        // Combined-gate precedence (#79): config errors
        // report before table errors, and invalid
        // blinds before an invalid starting stack, so
        // a deal failing several halves keeps the
        // existing error.
        assert_eq!(
            Holdem
                .deal_with_button(&no_blind, 1, Seat(1), &[100], &mut entropy)
                .unwrap_err(),
            Error::InvalidBlinds
        );
        assert_eq!(
            Holdem
                .deal_with_button(&zero_stack, 3, Seat(2), &[100, 0, 100], &mut entropy)
                .unwrap_err(),
            Error::InvalidStartingStack
        );
        let no_blind_zero_stack = Config {
            small_blind: 0,
            starting_stack: 0,
            ..config()
        };
        assert_eq!(
            Holdem
                .deal_with_button(
                    &no_blind_zero_stack,
                    3,
                    Seat(1),
                    &[100, 100, 100],
                    &mut entropy
                )
                .unwrap_err(),
            Error::InvalidBlinds
        );
        // Configured-deal precedence at
        // `deal_with_stacks` (#79): config errors
        // report before table errors, invalid blinds
        // before an invalid starting stack, and seat
        // count before stacks before player count,
        // so a deal failing several halves keeps the
        // existing error and no button is drawn.
        assert_eq!(
            GameModule::deal_with_stacks(&Holdem, &no_blind, 1, &[100], &mut entropy).unwrap_err(),
            Error::InvalidBlinds
        );
        assert_eq!(
            GameModule::deal_with_stacks(&Holdem, &zero_stack, 3, &[100, 0, 0], &mut entropy)
                .unwrap_err(),
            Error::InvalidStartingStack
        );
        assert_eq!(
            GameModule::deal_with_stacks(
                &Holdem,
                &no_blind_zero_stack,
                3,
                &[100, 100, 100],
                &mut entropy
            )
            .unwrap_err(),
            Error::InvalidBlinds
        );
        assert_eq!(
            GameModule::deal_with_stacks(&Holdem, &config(), 1, &[100, 100], &mut entropy)
                .unwrap_err(),
            Error::WrongSeatCount
        );
        assert_eq!(
            GameModule::deal_with_stacks(&Holdem, &config(), 3, &[100, 0], &mut entropy)
                .unwrap_err(),
            Error::BadStacks
        );
        assert_eq!(
            GameModule::deal_with_stacks(&Holdem, &config(), 3, &[100, 0, 0], &mut entropy)
                .unwrap_err(),
            Error::TooFewPlayers
        );
    }

    #[test]
    fn deal_with_dealer_pins_the_button_and_blinds_to_the_run_dealer() {
        // #79 service-flow wiring: the trait path the table flow's Deal
        // step calls deals the run's rotating dealer as the button with
        // the table's real stacks, instead of drawing a button.
        let mut entropy = DeterministicEntropy::new(9);
        let dealt = GameModule::deal_with_dealer(
            &Holdem,
            &config(),
            6,
            &[100, 100, 100, 100, 100, 100],
            Seat(4),
            &mut entropy,
        )
        .expect("deal with dealer");
        let state = dealt.transition.state;
        assert_eq!(state.button, Seat(4));
        // Small blind seat 5, big blind seat 6, first to act wraps to 1.
        assert_eq!(state.street_bet[..6], [0, 0, 0, 0, 1, 2]);
        assert_eq!(state.turn, Some(Seat(1)));
        assert_conservation(&state);

        // A dealer seat holding no chips is a dead button: it refuses
        // rather than guessing the §2.3 advance (#161).
        assert_eq!(
            GameModule::deal_with_dealer(
                &Holdem,
                &config(),
                3,
                &[100, 0, 100],
                Seat(2),
                &mut entropy,
            )
            .unwrap_err(),
            Error::DeadButtonUnsupported
        );
        // A dealer outside the hand's seats refuses the same way.
        assert_eq!(
            GameModule::deal_with_dealer(
                &Holdem,
                &config(),
                3,
                &[100, 100, 100],
                Seat(4),
                &mut entropy,
            )
            .unwrap_err(),
            Error::DeadButtonUnsupported
        );
    }

    #[test]
    fn carried_stacks_and_a_busted_seat_deal_the_next_hand() {
        // Run-layer contract (#79): the run layer carries the finished
        // hand's stacks into the next `deal_with_button` and advances the
        // button itself. A seat that busted to zero sits out: it is not
        // dealt, the blinds skip it, and it never acts. (Which seat the
        // button advances to when seats bust is #161; here the run layer
        // passes a live button, as the module requires.)
        let (state, cards) = dealt(7, 4, &[100, 100, 0, 100], Seat(1));
        // Small blind seat 2, big blind skips busted seat 3 to seat 4.
        assert_eq!(state.street_bet[..4], [0, 1, 0, 2]);
        assert_eq!(state.turn, Some(Seat(1)));
        assert!(cards.cards_in(Zone::Hand(Seat(3))).is_empty());
        assert_eq!(cards.drawn(), 6);
        assert_conservation(&state);

        // Both live non-blind seats fold; seat 4 takes the pot. The big
        // blind's uncalled second chip returns first, so seat 4 nets the
        // small blind only.
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::Fold);
        assert_eq!(state.turn, Some(Seat(2)));
        let (state, _cards, _) = apply(&state, &cards, Seat(2), Action::Fold);
        assert_eq!(state.phase, Phase::Complete);
        assert!(matches!(
            state.outcome,
            Some(Outcome::FoldWin {
                winner: Seat(4),
                amount: 2
            })
        ));
        assert_eq!(state.stacks[..4], [100, 99, 0, 101]);
        assert_conservation(&state);

        // Next hand: carried stacks, button advanced to seat 2. The small
        // blind skips busted seat 3 to seat 4; the big blind wraps to
        // seat 1; action starts on the button.
        let carried = state.stacks[..4].to_vec();
        let (state, cards) = dealt(8, 4, &carried, Seat(2));
        assert_eq!(state.button, Seat(2));
        assert_eq!(state.street_bet[..4], [2, 0, 0, 1]);
        assert_eq!(state.stacks[..4], [98, 99, 0, 100]);
        assert_eq!(state.turn, Some(Seat(2)));
        assert_eq!(state.issued, 300);
        assert!(cards.cards_in(Zone::Hand(Seat(3))).is_empty());
        assert_eq!(cards.drawn(), 6);
        assert_conservation(&state);
        assert_turn_valid(&state);
    }

    #[test]
    fn check_through_preflop_deals_the_flop() {
        let (state, cards) = dealt(11, 3, &[100, 100, 100], Seat(1));
        // UTG (seat 1) calls 2.
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::Call);
        assert_eq!(state.turn, Some(Seat(2)));
        assert_eq!(state.street_bet[0], 2);
        // Small blind (seat 2) calls 1.
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Call);
        assert_eq!(state.turn, Some(Seat(3)));
        // Big blind (seat 3) checks: the street closes and the flop deals.
        let (state, cards, events) = apply(&state, &cards, Seat(3), Action::Check);
        assert_eq!(state.street, Street::Flop);
        assert_eq!(state.current_bet, 0);
        assert_eq!(state.last_full_raise, 2);
        assert!(state.last_acted_bet.iter().all(|lab| lab.is_none()));
        assert_eq!(cards.cards_in(Zone::Board).len(), 3);
        assert_eq!(cards.cards_in(Zone::Burn).len(), 1);
        // Postflop action starts left of the button.
        assert_eq!(state.turn, Some(Seat(2)));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::StreetClosed {
                street: Street::Preflop,
                uncalled_return: None
            }
        )));
        assert!(events.iter().any(|e| matches!(
            e,
            Event::BoardDealt {
                street: Street::Flop
            }
        )));
        assert_conservation(&state);
        assert_turn_valid(&state);
    }

    #[test]
    fn illegal_actions_are_refused() {
        let (state, cards) = dealt(13, 3, &[100, 100, 100], Seat(1));
        // Not your turn.
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(2), &Action::Call),
            Err(Error::NotYourTurn(Seat(2)))
        );
        // Check is not free preflop (UTG owes 2).
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(1), &Action::Check),
            Err(Error::IllegalAction)
        );
        // Raise below the minimum full raise and not all-in.
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(1), &Action::WagerTo(3)),
            Err(Error::IllegalAction)
        );
        // Raise above the stack.
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(1), &Action::WagerTo(101)),
            Err(Error::IllegalAction)
        );
        // A seat outside the hand.
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(4), &Action::Call),
            Err(Error::NotSeated(Seat(4)))
        );
        // Legal options for UTG: call 2, fold, wager 4..100, all-in 100.
        let options = Holdem.legal_options(&state, Seat(1));
        assert!(!options.check);
        assert_eq!(options.call_amount, Some(2));
        assert!(options.fold);
        assert_eq!(options.wager, Some((4, 100)));
        assert_eq!(options.all_in_total, Some(100));
        assert!(Holdem.legal_options(&state, Seat(2)).call_amount.is_none());
    }

    #[test]
    fn short_all_in_does_not_reopen_action_for_a_player_who_acted() {
        // Counterexample replay for spec/alternatives/
        // HoldemBettingShortAllInReopens.cfg (expects
        // ActionReopensOnlyOnFullRaise): blinds 1/2, A raises to 6, B goes
        // all-in for 8 (short — B holds 8 total, 7 behind after the small
        // blind), C calls 8. A faces only a short all-in since acting, so
        // A may call or fold — not raise.
        let (state, cards) = dealt(17, 3, &[100, 8, 100], Seat(1));
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::WagerTo(6));
        assert_eq!(state.current_bet, 6);
        assert_eq!(state.last_full_raise, 4);
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::WagerTo(8));
        assert_eq!(state.current_bet, 8);
        assert_eq!(state.last_full_raise, 4);
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Call);
        assert_eq!(state.turn, Some(Seat(1)));
        let options = Holdem.legal_options(&state, Seat(1));
        assert_eq!(options.call_amount, Some(2));
        assert!(options.fold);
        assert_eq!(options.wager, None);
        assert_eq!(options.all_in_total, None);
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(1), &Action::WagerTo(12)),
            Err(Error::IllegalAction)
        );
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(1), &Action::AllIn),
            Err(Error::IllegalAction)
        );
        assert_conservation(&state);
    }

    #[test]
    fn full_raise_after_a_short_all_in_reopens_and_sizes_from_current_bet() {
        // Worked example from docs/rules/holdem.md §4.2 (and #161): blinds
        // 1/2, A raises to 6, B goes all-in for 8 (B holds 8 total), C
        // raises to 12; C's raise size is 12 - 8 = 4, so the next minimum
        // raise is to 16.
        let (state, cards) = dealt(19, 3, &[100, 8, 100], Seat(1));
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::WagerTo(6));
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::WagerTo(8));
        let (state, _cards, _) = apply(&state, &cards, Seat(3), Action::WagerTo(12));
        assert_eq!(state.current_bet, 12);
        assert_eq!(state.last_full_raise, 4);
        assert_eq!(state.turn, Some(Seat(1)));
        let options = Holdem.legal_options(&state, Seat(1));
        assert_eq!(options.wager, Some((16, 100)));
        assert_conservation(&state);
    }

    #[test]
    fn uncalled_excess_returns_to_its_owner() {
        // Counterexample replay for spec/alternatives/
        // HoldemBettingNoUncalledReturn.cfg (expects
        // UncalledExcessReturned): A raises to 10, B and C fold. The 8
        // chips above the second-highest bet (2) return to A, and A wins
        // the remaining 5-chip pot.
        let (state, cards) = dealt(23, 3, &[100, 100, 100], Seat(1));
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::WagerTo(10));
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Fold);
        let (state, _cards, events) = apply(&state, &cards, Seat(3), Action::Fold);
        assert_eq!(state.phase, Phase::Complete);
        assert_eq!(
            state.outcome,
            Some(Outcome::FoldWin {
                winner: Seat(1),
                amount: 5
            })
        );
        assert_eq!(state.stacks[..3], [103, 99, 98]);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::StreetClosed {
                street: Street::Preflop,
                uncalled_return: Some((Seat(1), 8))
            }
        )));
        assert_conservation(&state);
    }

    #[test]
    fn fold_win_hides_the_winners_cards() {
        let (state, cards) = dealt(23, 3, &[100, 100, 100], Seat(1));
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::WagerTo(10));
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Fold);
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Fold);
        assert!(matches!(
            state.outcome,
            Some(Outcome::FoldWin {
                winner: Seat(1),
                ..
            })
        ));
        let hole = cards.cards_in(Zone::Hand(Seat(1)));
        assert_eq!(hole.len(), 2);
        for card in hole {
            assert!(!Holdem.card_visible(&state, &cards, card, Viewer::Rail));
            assert!(Holdem.card_visible(&state, &cards, card, Viewer::Seat(Seat(1))));
            assert!(!Holdem.card_visible(&state, &cards, card, Viewer::Seat(Seat(2))));
        }
        // Burn cards stay hidden from everyone.
        for card in cards.cards_in(Zone::Burn) {
            assert!(!Holdem.card_visible(&state, &cards, card, Viewer::Rail));
        }
    }

    #[test]
    fn all_in_preflop_runs_out_to_showdown() {
        let (state, cards) = dealt(29, 3, &[10, 10, 10], Seat(1));
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::WagerTo(10));
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Call);
        let (state, cards, events) = apply(&state, &cards, Seat(3), Action::Fold);
        assert_eq!(state.phase, Phase::Complete);
        assert!(matches!(state.outcome, Some(Outcome::Showdown(_))));
        assert_eq!(cards.cards_in(Zone::Board).len(), 5);
        assert_eq!(cards.cards_in(Zone::Burn).len(), 3);
        assert_eq!(cards.drawn(), 2 * 3 + 8);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::BoardDealt {
                street: Street::River
            }
        )));
        if let Some(Outcome::Showdown(showdown)) = &state.outcome {
            let awarded: u64 = showdown.awards.iter().map(|(_, amount)| amount).sum();
            assert_eq!(awarded, 22, "whole pot awarded");
            // Both contenders were all-in, so both hands show.
            assert_eq!(showdown.shown.len(), 2);
            assert!(showdown.mucked.is_empty());
        }
        assert_eq!(state.stacks[..3].iter().sum::<u64>(), 30);
        assert_conservation(&state);
    }

    #[test]
    fn short_all_in_creates_a_side_pot_the_short_stack_cannot_win() {
        // #79 main/side pots at the engine level (pots.rs pins the
        // decomposition in isolation): the short stack goes all-in
        // preflop, the two deep stacks keep betting on the flop, and
        // the flop money forms a side pot only they can win.
        let (state, cards) = dealt(31, 3, &[10, 100, 100], Seat(1));
        // Button (short stack) shoves 10; both blinds call.
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::AllIn);
        assert_eq!(state.street_bet[0], 10);
        assert_eq!(state.stacks[0], 0);
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Call);
        // The flop deals with the short stack all-in; action starts
        // with the small blind, the first seat that can still act.
        assert_eq!(state.street, Street::Flop);
        assert_eq!(state.turn, Some(Seat(2)));
        assert_eq!(state.contribution[..3], [10, 10, 10]);
        // Deep stacks bet and call 20 more on the flop.
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::WagerTo(20));
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Call);
        assert_eq!(state.contribution[..3], [10, 30, 30]);
        // Mid-hand pots: a 30-chip main pot everyone can win and a
        // 40-chip side pot the all-in short stack is not eligible for.
        assert_eq!(
            Holdem.current_pots(&state),
            vec![
                Pot {
                    amount: 30,
                    eligible: vec![Seat(1), Seat(2), Seat(3)],
                    winners: Vec::new(),
                    refund_to: None,
                },
                Pot {
                    amount: 40,
                    eligible: vec![Seat(2), Seat(3)],
                    winners: Vec::new(),
                    refund_to: None,
                },
            ]
        );
        // Check the turn and river through to showdown.
        let (mut state, mut cards) = (state, cards);
        for street in [Street::Turn, Street::River] {
            assert_eq!(state.street, street);
            assert_eq!(state.turn, Some(Seat(2)));
            let (next_state, next_cards, _) = apply(&state, &cards, Seat(2), Action::Check);
            let (next_state, next_cards, _) =
                apply(&next_state, &next_cards, Seat(3), Action::Check);
            state = next_state;
            cards = next_cards;
        }
        assert_eq!(state.phase, Phase::Complete);
        let Some(Outcome::Showdown(showdown)) = &state.outcome else {
            panic!("expected a showdown, got {:?}", state.outcome);
        };
        // The settled pots keep the same layers and eligibility.
        assert_eq!(showdown.pots.len(), 2);
        assert_eq!(showdown.pots[0].amount, 30);
        assert_eq!(showdown.pots[0].eligible, vec![Seat(1), Seat(2), Seat(3)]);
        assert_eq!(showdown.pots[1].amount, 40);
        assert_eq!(showdown.pots[1].eligible, vec![Seat(2), Seat(3)]);
        assert!(
            !showdown.pots[1].winners.contains(&Seat(1)),
            "the short stack cannot win the side pot"
        );
        // The short stack can take at most the main pot; every chip of
        // the 70-chip total is awarded exactly once.
        let short_award: u64 = showdown
            .awards
            .iter()
            .filter(|(seat, _)| *seat == Seat(1))
            .map(|(_, amount)| amount)
            .sum();
        assert!(
            short_award <= 30,
            "short stack award {short_award} > main pot"
        );
        let awarded: u64 = showdown.awards.iter().map(|(_, amount)| amount).sum();
        assert_eq!(awarded, 70);
        assert_eq!(state.stacks[..3].iter().sum::<u64>(), 210);
        assert_conservation(&state);
    }

    #[test]
    fn showdown_settlement_matches_an_independent_recomputation() {
        // Play a full hand, then recompute the showdown from the cards
        // with the `showdown` and `pots` modules and compare with the
        // engine's stored outcome.
        let (state, cards) = play_hand_with(41, 4, &[50, 80, 30, 100], Seat(2), false);
        let Some(Outcome::Showdown(showdown)) = &state.outcome else {
            panic!("expected a showdown, got {:?}", state.outcome);
        };
        // Recompute from the cards: every non-folded seat is a contender.
        let contenders: Vec<Seat> = (1..=state.seat_count)
            .map(Seat)
            .filter(|seat| !state.folded[State::idx(*seat)])
            .collect();
        let board_cards = cards.cards_in(Zone::Board);
        let board: [Card; 5] = board_cards.try_into().expect("five board cards");
        let hole: Vec<(Seat, [Card; 2])> = contenders
            .iter()
            .map(|&seat| {
                let hand = cards.cards_in(Zone::Hand(seat));
                (seat, [hand[0], hand[1]])
            })
            .collect();
        let all_in = contenders
            .iter()
            .all(|seat| state.stacks[State::idx(*seat)] == 0);
        let recomputed = evaluate_showdown(
            &contenders,
            &hole,
            &board,
            state.button,
            None,
            all_in,
            state.seat_count,
        )
        .expect("recompute showdown");
        // The stored ranks match the recomputation per seat (the river
        // aggressor is not needed to check the ranks themselves, but it
        // does set their order: stored ranks are in show order, while
        // this recomputation without the aggressor orders clockwise
        // from the button, so compare sorted by seat).
        let rank_seats: Vec<Seat> = showdown.ranks.iter().map(|(seat, _)| *seat).collect();
        assert_eq!(rank_seats, showdown.order);
        let mut stored_ranks = showdown.ranks.clone();
        stored_ranks.sort_by_key(|(seat, _)| *seat);
        let mut recomputed_ranks = recomputed.ranks.clone();
        recomputed_ranks.sort_by_key(|(seat, _)| *seat);
        assert_eq!(stored_ranks, recomputed_ranks);
        // Shown + mucked cover exactly the contenders.
        let mut revealed: Vec<Seat> = showdown.shown.clone();
        revealed.extend(showdown.mucked.iter().copied());
        revealed.sort();
        let mut expected = contenders.clone();
        expected.sort();
        assert_eq!(revealed, expected);
        // Revealed hole cards are visible to the rail; mucked ones are not.
        for seat in &showdown.shown {
            for card in cards.cards_in(Zone::Hand(*seat)) {
                assert!(Holdem.card_visible(&state, &cards, card, Viewer::Rail));
            }
        }
        for seat in &showdown.mucked {
            for card in cards.cards_in(Zone::Hand(*seat)) {
                assert!(!Holdem.card_visible(&state, &cards, card, Viewer::Rail));
                assert!(Holdem.card_visible(&state, &cards, card, Viewer::Seat(*seat)));
            }
        }
        // Awards sum to the pot and stacks are conserved.
        let awarded: u64 = showdown.awards.iter().map(|(_, amount)| amount).sum();
        let pot: u64 = showdown.pots.iter().map(|pot| pot.amount).sum();
        assert_eq!(awarded, pot);
        assert_conservation(&state);
    }

    #[test]
    fn river_aggressor_shows_first_at_engine_showdown() {
        // Regression test: the river aggressor must survive the river
        // street close so the engine showdown orders the reveal from
        // them (docs/rules/holdem.md §5), not clockwise from the
        // button. Button Seat(2), three-handed: Seat(3) is the small
        // blind, Seat(1) the big blind. Check through to the river,
        // Seat(1) bets, everyone calls.
        let (state, cards) = dealt(53, 3, &[100, 100, 100], Seat(2));
        // Preflop: button calls, small blind calls, big blind checks.
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::Check);
        assert_eq!(state.street, Street::Flop);
        // Flop and turn: check through (action starts Seat(3)).
        let (mut state, mut cards) = (state, cards);
        for _ in 0..2 {
            assert_eq!(state.turn, Some(Seat(3)));
            let (next_state, next_cards, _) = apply(&state, &cards, Seat(3), Action::Check);
            let (next_state, next_cards, _) =
                apply(&next_state, &next_cards, Seat(1), Action::Check);
            let (next_state, next_cards, _) =
                apply(&next_state, &next_cards, Seat(2), Action::Check);
            state = next_state;
            cards = next_cards;
        }
        assert_eq!(state.street, Street::River);
        // River: Seat(3) checks, Seat(1) bets the minimum, both call.
        assert_eq!(state.turn, Some(Seat(3)));
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Check);
        assert_eq!(state.turn, Some(Seat(1)));
        let options = Holdem.legal_options(&state, Seat(1));
        let (min_wager, _) = options.wager.expect("river bet is offered");
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::WagerTo(min_wager));
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Call);
        let (state, _cards, _) = apply(&state, &cards, Seat(3), Action::Call);
        assert_eq!(state.phase, Phase::Complete);
        let Some(Outcome::Showdown(showdown)) = &state.outcome else {
            panic!("expected a showdown, got {:?}", state.outcome);
        };
        assert_eq!(showdown.order, vec![Seat(1), Seat(2), Seat(3)]);
        assert_eq!(showdown.order[0], Seat(1), "river aggressor shows first");
        assert_conservation(&state);
    }

    #[test]
    fn automatic_action_is_check_when_free_and_fold_when_facing_a_bet() {
        let (state, cards) = dealt(43, 3, &[100, 100, 100], Seat(1));
        assert_eq!(
            Holdem.automatic_action(&state, &cards, Seat(1)),
            Some(Action::Fold)
        );
        // Check through preflop, then the flop turn seat checks for free.
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Check);
        assert_eq!(state.street, Street::Flop);
        assert_eq!(state.turn, Some(Seat(2)));
        assert_eq!(
            Holdem.automatic_action(&state, &cards, Seat(2)),
            Some(Action::Check)
        );
        // No automatic action for a seat that is not to act, or after the
        // hand is complete.
        assert_eq!(Holdem.automatic_action(&state, &cards, Seat(1)), None);
    }

    #[test]
    fn completed_hands_refuse_further_actions() {
        let (state, cards) = play_hand(47, 3, &[20, 20, 20], Seat(1));
        assert_eq!(state.phase, Phase::Complete);
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(1), &Action::Check),
            Err(Error::HandComplete)
        );
        // Action-admission precedence at `apply`
        // (#79): hand-complete reports before
        // not-seated before not-your-turn, so an
        // action failing several halves of
        // `action_is_admissible` keeps the existing
        // error.
        assert_eq!(
            Holdem.apply(&state, &cards, Seat(4), &Action::Check),
            Err(Error::HandComplete)
        );
        let (live, live_cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(live.turn, Some(Seat(1)));
        assert_eq!(
            Holdem.apply(&live, &live_cards, Seat(4), &Action::Check),
            Err(Error::NotSeated(Seat(4)))
        );
        assert_eq!(
            Holdem.apply(&live, &live_cards, Seat(2), &Action::Check),
            Err(Error::NotYourTurn(Seat(2)))
        );
        // Legal-options admission at `legal_options`
        // (#79): the same three halves as
        // `action_is_admissible`, joined by
        // `legal_options_are_admissible` — an unseated
        // seat, a complete hand, and a seated seat
        // without the turn are each offered no
        // options, while the live turn holder is.
        assert_eq!(
            Holdem.legal_options(&live, Seat(4)),
            LegalOptions::default()
        );
        assert_eq!(
            Holdem.legal_options(&state, Seat(1)),
            LegalOptions::default()
        );
        assert_eq!(
            Holdem.legal_options(&live, Seat(2)),
            LegalOptions::default()
        );
        assert_ne!(
            Holdem.legal_options(&live, Seat(1)),
            LegalOptions::default()
        );
        assert!(Holdem.legal_actions(&state, &cards, Seat(1)).is_empty());
        assert!(Holdem.is_complete(&state));
    }

    #[test]
    fn trait_deal_draws_button_and_deals_equal_stacks() {
        let (state, cards) = dealt_default(53, 6);
        assert_eq!(state.seat_count, 6);
        assert_eq!(state.issued, 600);
        // Exactly one seat posted the small blind and one the big blind.
        assert_eq!(state.street_bet.iter().filter(|&&bet| bet == 1).count(), 1);
        assert_eq!(state.street_bet.iter().filter(|&&bet| bet == 2).count(), 1);
        assert_eq!(state.contribution.iter().sum::<u64>(), 3);
        assert_eq!(cards.cards_in(Zone::Board).len(), 0);
        assert_conservation(&state);
        assert_turn_valid(&state);
    }

    #[test]
    fn invalid_seats_do_not_panic_or_hang() {
        // Regression: `may_raise` indexed `last_acted_bet[seat - 1]`
        // unguarded, so Seat(0) underflowed and a seat past the table
        // indexed out of bounds; `blind_seats` cycled forever when no
        // eligible seat lay clockwise within the seat count. Pots
        // already refuses bad seats with an error; these helpers must
        // at least terminate.
        let (state, _cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert!(!state.may_raise(Seat(0)));
        assert!(!state.may_raise(Seat(4)));
        assert!(!state.may_raise(Seat(11)));
        // May-raise admission at `may_raise` (#79):
        // the seated check and the reopening
        // decision joined by
        // `may_raise_is_admissible` — a seated seat
        // that has not yet acted may raise, while
        // the same seat, having acted at the
        // current bet with no full raise since, may
        // not.
        assert!(state.may_raise(Seat(1)));
        let mut acted = state.clone();
        acted.last_acted_bet[State::idx(Seat(1))] = Some(acted.current_bet);
        assert!(!acted.may_raise(Seat(1)));
        assert_eq!(
            Holdem.legal_options(&state, Seat(0)),
            LegalOptions::default()
        );
        assert_eq!(
            Holdem.legal_options(&state, Seat(11)),
            LegalOptions::default()
        );
    }

    #[test]
    fn restored_seat_count_past_max_seats_does_not_panic() {
        // Regression: `State` is public and deserializable, but its
        // per-seat arrays hold only MAX_SEATS entries. A restored or
        // hand-built state with `seat_count > MAX_SEATS` made the
        // helpers index past those arrays (contenders, uncalled
        // excess, legal options, current pots) and let `apply` admit
        // Seat(11). The effective seat count is capped at MAX_SEATS;
        // engine-produced states (2..=10) are unaffected.
        let (mut state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        state.seat_count = 11;
        assert!(state.contenders().iter().all(|seat| seat.0 <= 10));
        assert_eq!(state.can_act(), vec![Seat(1), Seat(2), Seat(3)]);
        assert_eq!(state.uncalled_excess(), Some((Seat(3), 1)));
        assert!(!state.may_raise(Seat(11)));
        assert_eq!(
            Holdem.legal_options(&state, Seat(11)),
            LegalOptions::default()
        );
        assert_eq!(
            Holdem.current_pots(&state),
            vec![Pot {
                amount: 2,
                eligible: vec![Seat(2), Seat(3)],
                winners: Vec::new(),
                refund_to: None,
            }]
        );
        // Seat(11) is not seated even if a restored turn names it.
        let mut bad_turn = state.clone();
        bad_turn.turn = Some(Seat(11));
        assert!(matches!(
            Holdem.apply(&bad_turn, &cards, Seat(11), &Action::Check),
            Err(Error::NotSeated(Seat(11)))
        ));
        // The real turn seat can still act.
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
    }

    #[test]
    fn restored_chip_arithmetic_does_not_panic() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry chip fields no engine state has:
        // a street bet above the seat's hand contribution, or a stack
        // whose street total overflows `u64`. `current_pots` subtracted
        // the uncalled excess from the contribution unchecked
        // (underflow), and `legal_options` / wager checking / all-in
        // added `street_bet + stack` unchecked (overflow). Restored
        // states must degrade to clamped pots and typed `Overflow`
        // instead of panicking; engine-produced states are unaffected
        // (contribution always covers the street bet, and the deal-time
        // stack sum is checked).
        let (mut state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));

        // Uncalled excess (49) above the seat's contribution (2).
        state.street_bet = [0, 1, 50, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(state.uncalled_excess(), Some((Seat(3), 49)));
        assert_eq!(
            Holdem.current_pots(&state),
            vec![Pot {
                amount: 1,
                eligible: vec![Seat(2)],
                winners: Vec::new(),
                refund_to: Some(Seat(2)),
            }]
        );

        // Street total past `u64::MAX` for the turn seat.
        // `current_bet` tracks the highest street bet and escrow
        // covers it, but the stack also breaks chip conservation
        // (`sum(stacks) + sum(contribution) != issued`), so the
        // conservation gate in `is_live_turn` now refuses the turn
        // before the overflow paths are reached. A conserved live
        // turn cannot overflow `street_bet + stack` at all:
        // `street_bet <= contribution` and
        // `stack + contribution <= issued <= u64::MAX`. The checked
        // arithmetic stays as defense in depth.
        state.street_bet = [10, 1, 2, 0, 0, 0, 0, 0, 0, 0];
        state.contribution[0] = 10;
        state.current_bet = 10;
        state.stacks[0] = u64::MAX;
        let options = Holdem.legal_options(&state, Seat(1));
        assert_eq!(options, LegalOptions::default());
        assert!(matches!(
            Holdem.apply(&state, &cards, Seat(1), &Action::AllIn),
            Err(Error::IllegalAction)
        ));
        assert!(matches!(
            Holdem.apply(&state, &cards, Seat(1), &Action::WagerTo(u64::MAX)),
            Err(Error::IllegalAction)
        ));

        // Street bet above `current_bet`, wager target between them:
        // `target - street_bet` must not underflow.
        state.street_bet = [50, 1, 2, 0, 0, 0, 0, 0, 0, 0];
        state.contribution[0] = 50;
        state.stacks[0] = 100;
        state.current_bet = 2;
        assert!(matches!(
            Holdem.apply(&state, &cards, Seat(1), &Action::WagerTo(10)),
            Err(Error::IllegalAction)
        ));
    }

    #[test]
    fn restored_turn_must_need_action_on_a_live_street() {
        // Regression: `State` is public and deserializable, so a
        // restored or hand-built state can name a turn seat no engine
        // state has: folded, all-in, already acted and matched while
        // others still need to act, or the sole contender on a street
        // already ready to close. `legal_options` offered such seats
        // actions and `apply` admitted them (a folded seat could call,
        // the sole contender could fold and send the hand into a
        // contender-less runout). Engine states always have the turn
        // in `needs_action` on a street that is not ready to close.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));

        let mut folded = state.clone();
        folded.folded[0] = true;
        let mut all_in = state.clone();
        all_in.stacks[0] = 0;
        let mut acted = state.clone();
        acted.street_bet[0] = 2;
        acted.contribution[0] = 2;
        acted.stacks[0] = 98;
        acted.last_acted_bet[0] = Some(2);
        let mut sole = state.clone();
        sole.folded[1] = true;
        sole.folded[2] = true;
        assert!(sole.street_ready());

        for bad in [&folded, &all_in, &acted, &sole] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [Action::Check, Action::Call, Action::Fold, Action::AllIn] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused for a restored turn that needs no action"
                );
            }
            assert!(matches!(
                Holdem.apply(bad, &cards, Seat(1), &Action::WagerTo(4)),
                Err(Error::IllegalAction)
            ));
        }

        // The real turn seat can still act.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
    }

    #[test]
    fn restored_current_bet_must_match_the_highest_street_bet() {
        // Regression: `State` is public and deserializable, so a
        // restored or hand-built state can carry a `current_bet` no
        // engine state has. The engine invariant is
        // `current_bet == max(street_bet)`: the deal sets it from the
        // blinds, a wager sets both together, and a street close
        // resets both. Below the highest street bet, the turn seat
        // could check against chips already wagered above it (or a
        // seat above `current_bet` had no check, call, or fold);
        // above every street bet, seats were made to call chips
        // nobody wagered.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.current_bet, 2);

        let mut below = state.clone();
        below.current_bet = 0;
        let mut above = state.clone();
        above.current_bet = 50;
        let mut turn_above = state.clone();
        turn_above.street_bet[0] = 10;
        turn_above.contribution[0] = 10;
        turn_above.stacks[0] = 90;

        for bad in [&below, &above, &turn_above] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(60),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when current_bet breaks the invariant"
                );
            }
        }

        // The consistent state still acts normally.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
    }

    #[test]
    fn restored_contribution_must_cover_the_street_bet() {
        // Regression: `State` is public and deserializable, so a
        // restored or hand-built state can carry escrow no engine
        // state has. Every chip wagered on the current street is
        // already in the seat's cumulative contribution, so the
        // engine invariant is `contribution >= street_bet` for every
        // seated seat. Below that, the turn seat could keep acting
        // and the street would close or settle from escrow missing
        // chips already wagered.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.street_bet[..3], [0, 1, 2]);
        assert_eq!(state.contribution[..3], [0, 1, 2]);

        let mut turn_short = state.clone();
        turn_short.street_bet[0] = 2;
        turn_short.contribution[0] = 1;
        turn_short.stacks[0] = 98;
        let mut contender_short = state.clone();
        contender_short.contribution[2] = 1;
        let mut folded_short = state.clone();
        folded_short.folded[1] = true;
        folded_short.contribution[1] = 0;

        for bad in [&turn_short, &contender_short, &folded_short] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when escrow does not cover the street bet"
                );
            }
        }

        // The consistent state still acts normally.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
    }

    #[test]
    fn restored_betting_state_must_not_carry_an_outcome() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry an outcome no engine state has.
        // The engine sets `outcome` only together with `Phase::Complete`
        // at fold-win or showdown settlement, so a betting hand has no
        // outcome yet. A restored betting state carrying one still
        // offered legal options and `apply` admitted actions, continuing
        // (and eventually re-settling) a hand already recorded as
        // settled.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.phase, Phase::Betting);
        assert!(state.outcome.is_none());

        let mut fold_win = state.clone();
        fold_win.outcome = Some(Outcome::FoldWin {
            winner: Seat(1),
            amount: 3,
        });
        let mut showdown = state.clone();
        showdown.outcome = Some(Outcome::Showdown(Showdown {
            pots: Vec::new(),
            awards: Vec::new(),
            order: Vec::new(),
            shown: Vec::new(),
            mucked: Vec::new(),
            ranks: Vec::new(),
        }));

        for bad in [&fold_win, &showdown] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when a betting state carries an outcome"
                );
            }
        }

        // The consistent state still acts normally.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
    }

    #[test]
    fn restored_chip_conservation_must_hold() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can mint or burn chips no engine state
        // has. The engine invariant (model `ChipConservation`,
        // documented on `issued`) is
        // `sum(stacks) + sum(contribution) == issued` at every step.
        // A restored state breaking it still offered legal options and
        // `apply` admitted actions, so chips no one was issued could
        // be wagered and settled into stacks, or issued chips could
        // silently vanish from the pot.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.issued, 300);
        assert_conservation(&state);

        let mut minted = state.clone();
        minted.stacks[0] += 50;
        let mut burned = state.clone();
        burned.stacks[0] -= 50;
        let mut issued_tampered = state.clone();
        issued_tampered.issued += 1;
        let mut unseated_mint = state.clone();
        unseated_mint.stacks[MAX_SEATS - 1] = 10;
        let mut overflowing = state.clone();
        overflowing.stacks[1] = u64::MAX;

        for bad in [
            &minted,
            &burned,
            &issued_tampered,
            &unseated_mint,
            &overflowing,
        ] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when chip conservation does not hold"
                );
            }
        }

        // The consistent state still acts normally.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
        assert_conservation(&transition.state);
    }

    #[test]
    fn restored_last_full_raise_must_cover_the_big_blind() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry a `last_full_raise` no engine
        // state has. The engine invariant (model `TypeOK`:
        // `lastFullRaise >= BigBlind`; the deal and every street close
        // set it to the big blind and a full raise only grows it) bounds
        // the minimum full bet/raise and the action-reopening rule. A
        // restored state below the big blind still offered legal options
        // and `apply` admitted actions, so a sub-big-blind raise counted
        // as full and raising reopened for seats that had already acted.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.config.big_blind, 2);
        assert_eq!(state.last_full_raise, 2);

        let mut zero = state.clone();
        zero.last_full_raise = 0;
        let mut below_big_blind = state.clone();
        below_big_blind.last_full_raise = 1;

        for bad in [&zero, &below_big_blind] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(3),
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when last_full_raise is below the big blind"
                );
            }
        }

        // The consistent state still acts normally, and a last full raise
        // above the big blind (as a full raise leaves it, with
        // `current_bet` risen to match) is not refused: it only raises
        // the minimum wager.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((4, 100)));
        let raised = Holdem
            .apply(&state, &cards, Seat(1), &Action::WagerTo(6))
            .expect("button raise to 6 is legal")
            .state;
        assert_eq!(raised.last_full_raise, 4);
        assert_eq!(raised.turn, Some(Seat(2)));
        assert_eq!(
            Holdem.legal_options(&raised, Seat(2)).wager,
            Some((10, 100))
        );
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
        assert_conservation(&transition.state);
    }

    #[test]
    fn restored_config_blinds_must_be_valid() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can pin a `Config` no deal would accept.
        // `Config::validate` enforces `0 < small_blind <= big_blind` at
        // deal time, but nothing re-checked it afterwards: zero blinds
        // pass the `last_full_raise >= big_blind` gate (0 >= 0), still
        // offer legal options and admit actions, and the next street
        // close resets `last_full_raise` to the zero big blind, so the
        // minimum bet/raise collapses to zero. A small blind above the
        // big blind is likewise no engine state.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!((state.config.small_blind, state.config.big_blind), (1, 2));

        let mut zero_blinds = state.clone();
        zero_blinds.config.small_blind = 0;
        zero_blinds.config.big_blind = 0;
        zero_blinds.last_full_raise = 0;
        let mut zero_small = state.clone();
        zero_small.config.small_blind = 0;
        let mut small_above_big = state.clone();
        small_above_big.config.small_blind = 3;

        for bad in [&zero_blinds, &zero_small, &small_above_big] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when the pinned blinds are invalid"
                );
            }
        }

        // The consistent state still acts normally.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((4, 100)));
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
        assert_conservation(&transition.state);
    }

    #[test]
    fn restored_button_must_be_seated() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry a button no engine state has.
        // The engine invariant (model `TypeOK` in HoldemPots and
        // SettlementIntegration: `button \in Seats`; the deal enforces
        // it) anchors the odd-chip order, the showdown order, and the
        // first postflop actor. A restored state with the button off
        // the table still offered legal options and `apply` admitted
        // actions, while `current_pots` silently returned no pots and
        // showdown settlement could never complete (`decompose`
        // refuses the button), so the hand could keep betting into a
        // pot it could not settle.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.button, Seat(1));
        assert!(!Holdem.current_pots(&state).is_empty());

        let mut zero = state.clone();
        zero.button = Seat(0);
        let mut past_seats = state.clone();
        past_seats.button = Seat(4);
        let mut past_max = state.clone();
        past_max.button = Seat(11);

        for bad in [&zero, &past_seats, &past_max] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when the button is not seated"
                );
            }
        }

        // The consistent state still acts normally, and a button on the
        // last seat (as a rotated deal leaves it) is not refused: only
        // the range is gated, since a button that folded or went
        // all-in during the hand is a legitimate engine state.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((4, 100)));
        let mut last_seat = state.clone();
        last_seat.button = Seat(3);
        assert_eq!(
            Holdem.legal_options(&last_seat, Seat(1)).call_amount,
            Some(2)
        );
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
        assert_conservation(&transition.state);
    }

    #[test]
    fn restored_last_acted_bet_must_not_exceed_the_street_bet() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry a `last_acted_bet` marker no
        // engine state has. The engine only ever sets a seat's marker to
        // that seat's own `street_bet` at action time, and `street_bet`
        // never decreases within a street (both reset together at street
        // close), so the marker never exceeds the seat's street bet. A
        // restored state with an inflated marker still offered legal
        // options and `apply` admitted actions, while `may_raise`
        // computed reopening from the inflated level — wrongly denying
        // a raise the reopening rules allow — and `needs_action`
        // treated the seat as already acted.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.street_bet, [0, 1, 2, 0, 0, 0, 0, 0, 0, 0]);
        assert!(state.last_acted_bet.iter().all(|marker| marker.is_none()));

        // Inflated marker on the turn seat (street bet 0) and on the
        // big blind (street bet 2), who is not the turn seat.
        let mut turn_inflated = state.clone();
        turn_inflated.last_acted_bet[0] = Some(50);
        let mut blind_inflated = state.clone();
        blind_inflated.last_acted_bet[2] = Some(50);

        for bad in [&turn_inflated, &blind_inflated] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when a last-acted marker is inflated"
                );
            }
        }

        // The consistent state still acts normally, and a marker at
        // exactly the seat's street bet (as an action leaves it) is not
        // refused: only a marker above the street bet is gated.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((4, 100)));
        let mut at_bet = state.clone();
        at_bet.last_acted_bet[2] = Some(2);
        assert_eq!(Holdem.legal_options(&at_bet, Seat(1)).call_amount, Some(2));
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
        assert_conservation(&transition.state);
    }

    #[test]
    fn restored_last_acted_bet_must_equal_the_street_bet() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry a `last_acted_bet` marker below
        // the seat's `street_bet`, which no engine state has. Every
        // action writer sets the marker to the seat's own street total
        // at action time (check, call, fold, all-in call) or to the
        // wager target that becomes its street bet, and `street_bet`
        // only grows through that seat's own wager — which rewrites
        // the marker — until both reset together at street close, so a
        // `Some` marker always equals the seat's street bet. The
        // existing gate only refused a marker above the street bet, so
        // a restored state with a deflated marker still offered legal
        // options and `apply` admitted actions, while `may_raise`
        // computed reopening from the deflated level — wrongly
        // granting a raise after a short all-in raise that the
        // reopening rules deny.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.street_bet, [0, 1, 2, 0, 0, 0, 0, 0, 0, 0]);
        assert!(state.last_acted_bet.iter().all(|marker| marker.is_none()));

        // Deflated marker on the small blind (street bet 1) and on the
        // big blind (street bet 2); neither is the turn seat.
        let mut small_deflated = state.clone();
        small_deflated.last_acted_bet[1] = Some(0);
        let mut big_deflated = state.clone();
        big_deflated.last_acted_bet[2] = Some(1);

        for bad in [&small_deflated, &big_deflated] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when a last-acted marker is deflated"
                );
            }
        }

        // The consistent state still acts normally, and a marker at
        // exactly the seat's street bet (as an action leaves it) is
        // not refused.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((4, 100)));
        let mut at_bet = state.clone();
        at_bet.last_acted_bet[2] = Some(2);
        assert_eq!(Holdem.legal_options(&at_bet, Seat(1)).call_amount, Some(2));
        let transition = Holdem
            .apply(&state, &cards, Seat(1), &Action::Call)
            .expect("button call is legal");
        assert_eq!(transition.state.turn, Some(Seat(2)));
        assert_conservation(&transition.state);
    }

    #[test]
    fn restored_last_full_raise_must_not_exceed_the_last_raise() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry a `last_full_raise` no engine
        // state has. The deal and every street close set it to the big
        // blind, and a full raise sets it to `target - current_bet`
        // while `current_bet` becomes `target`, so it never exceeds
        // `max(big_blind, current_bet)`. A restored state above that
        // bound still offered legal options and `apply` admitted
        // actions, while the minimum wager was computed from the
        // inflated size — refusing legal full raises below it — and
        // `may_raise` computed reopening against a raise nobody made.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.current_bet, 2);
        assert_eq!(state.last_full_raise, 2);

        // Just above the bound, and far above it.
        let mut above = state.clone();
        above.last_full_raise = 3;
        let mut inflated = state.clone();
        inflated.last_full_raise = 50;

        for bad in [&above, &inflated] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when last_full_raise is inflated"
                );
            }
        }

        // The consistent state still acts normally. A full raise leaves
        // `last_full_raise` at exactly the bound (`target - current_bet`
        // with `current_bet` now the target) and is not refused.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((4, 100)));
        let raised = Holdem
            .apply(&state, &cards, Seat(1), &Action::WagerTo(6))
            .expect("button raise to 6 is legal")
            .state;
        assert_eq!(raised.current_bet, 6);
        assert_eq!(raised.last_full_raise, 4);
        assert_eq!(raised.turn, Some(Seat(2)));
        assert_eq!(Holdem.legal_options(&raised, Seat(2)).call_amount, Some(5));
        assert_eq!(
            Holdem.legal_options(&raised, Seat(2)).wager,
            Some((10, 100))
        );

        // A short all-in big blind leaves `last_full_raise` at the big
        // blind, above `current_bet`: the big-blind term of the bound
        // keeps that engine state live.
        let (short, _short_cards) = dealt(7, 3, &[100, 100, 1], Seat(1));
        assert_eq!(short.turn, Some(Seat(1)));
        assert_eq!(short.current_bet, 1);
        assert_eq!(short.last_full_raise, 2);
        assert_eq!(Holdem.legal_options(&short, Seat(1)).call_amount, Some(1));
        assert_eq!(Holdem.legal_options(&short, Seat(1)).wager, Some((3, 100)));
    }

    #[test]
    fn restored_unseated_seats_must_hold_no_chips() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can park chips on a seat past `seat_count`,
        // which no engine state has: the deal zeroes every per-seat array
        // past the seat count and actions only touch seated seats. Chip
        // conservation counts those arrays, so unseated chips with a
        // matching inflated `issued` passed every existing gate, while
        // fold-win settlement sums ALL contribution (the winner collects
        // escrow no seated player posted) and showdown decomposes only
        // seated contributions, then zeroes the rest (unseated escrow
        // burned, an unseated stack stranded).
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.current_bet, 2);

        // Index 3 is Seat(4), past the 3-seat hand. Each chip array, with
        // `issued` inflated to keep conservation exact.
        let mut unseated_stack = state.clone();
        unseated_stack.stacks[3] = 50;
        unseated_stack.issued += 50;
        let mut unseated_contribution = state.clone();
        unseated_contribution.contribution[3] = 50;
        unseated_contribution.issued += 50;
        let mut unseated_street_bet = state.clone();
        unseated_street_bet.street_bet[3] = 50;
        unseated_street_bet.contribution[3] = 50;
        unseated_street_bet.issued += 50;

        for bad in [
            &unseated_stack,
            &unseated_contribution,
            &unseated_street_bet,
        ] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when an unseated seat holds chips"
                );
            }
        }

        // The consistent state still acts normally.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((4, 100)));
    }

    #[test]
    fn restored_preflop_contribution_must_equal_the_street_bet() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built preflop state can carry escrow above the street
        // bet, which no engine state has: the deal zeroes both arrays
        // and every preflop chip moves through `move_to_pot`, which
        // increments `contribution` and `street_bet` together (blinds
        // included), so the two are equal for every seated seat while
        // preflop betting runs — there is no earlier street whose
        // escrow could explain a difference. The existing gate only
        // checks `contribution >= street_bet`, so phantom preflop
        // escrow with a matching inflated `issued` passed conservation
        // and every other gate, while settlement sums contribution:
        // the winner would collect chips no one wagered on any street.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.street, Street::Preflop);
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.current_bet, 2);
        assert_eq!(state.contribution[..3], state.street_bet[..3]);

        // Phantom escrow on the turn seat, on a contender, and on a
        // folded seat, each with `issued` inflated to keep
        // conservation exact.
        let mut turn_phantom = state.clone();
        turn_phantom.contribution[0] += 50;
        turn_phantom.issued += 50;
        let mut contender_phantom = state.clone();
        contender_phantom.contribution[1] += 50;
        contender_phantom.issued += 50;
        let mut folded_phantom = state.clone();
        folded_phantom.folded[1] = true;
        folded_phantom.contribution[1] += 50;
        folded_phantom.issued += 50;

        for bad in [&turn_phantom, &contender_phantom, &folded_phantom] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when preflop escrow exceeds the street bet"
                );
            }
        }

        // The consistent preflop state still acts normally.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((4, 100)));

        // The same escrow above the street bet is legitimate once an
        // earlier street has closed: on the flop the blinds sit in
        // contribution with the street bet reset, and the hand acts.
        let mut flop = state;
        flop.street = Street::Flop;
        flop.street_bet = [0; MAX_SEATS];
        flop.current_bet = 0;
        assert!(flop.contribution[1] > flop.street_bet[1]);
        assert!(Holdem.legal_options(&flop, Seat(1)).check);
        assert_eq!(Holdem.legal_options(&flop, Seat(1)).wager, Some((2, 100)));
    }

    #[test]
    fn restored_aggressor_must_match_the_betting() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can name an aggressor no engine state has.
        // `apply_wager` is the only writer of `last_aggressor` and
        // `river_aggressor`: it sets them to the wagering seat with its
        // `street_bet` and `last_acted_bet` marker at the new
        // `current_bet`, the deal and every street close reset
        // `last_aggressor`, and `river_aggressor` is set only by a river
        // wager and cleared before any later street starts. So during
        // betting the river aggressor is `None` before the river and
        // equals the last aggressor on it, a named aggressor is a seated
        // non-folded seat matched at a positive `current_bet`, and a
        // postflop `current_bet` above zero implies someone wagered
        // (preflop blinds are the exception). Nothing re-checked it: a
        // restored river state naming a contender that never bet as the
        // river aggressor still offered options and admitted actions,
        // and showdown order — hence which hole cards are shown or
        // mucked — would start at that seat instead of the last bettor
        // or the first seat clockwise from the button.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.current_bet, 2);
        assert_eq!(state.last_aggressor, None);
        assert_eq!(state.river_aggressor, None);

        // A river aggressor before the river, a last aggressor whose
        // street bet is below `current_bet` (the small blind), and the
        // big blind named aggressor without ever wagering (its street
        // bet matches, but it has no acted marker).
        let mut early_river = state.clone();
        early_river.river_aggressor = Some(Seat(2));
        let mut short_aggressor = state.clone();
        short_aggressor.last_aggressor = Some(Seat(2));
        let mut blind_aggressor = state.clone();
        blind_aggressor.last_aggressor = Some(Seat(3));

        // A river state checked to the button with a contender that
        // never bet named as both aggressors, and the same river state
        // with a bet on the table but no aggressor recorded.
        let mut river = state.clone();
        river.street = Street::River;
        river.street_bet = [0; MAX_SEATS];
        river.current_bet = 0;
        let mut phantom_river = river.clone();
        phantom_river.last_aggressor = Some(Seat(2));
        phantom_river.river_aggressor = Some(Seat(2));
        let mut anonymous_bet = river.clone();
        anonymous_bet.street_bet[1] = 10;
        anonymous_bet.contribution[1] += 10;
        anonymous_bet.stacks[1] -= 10;
        anonymous_bet.current_bet = 10;
        anonymous_bet.last_full_raise = 10;
        anonymous_bet.last_acted_bet[1] = Some(10);

        for bad in [
            &early_river,
            &short_aggressor,
            &blind_aggressor,
            &phantom_river,
            &anonymous_bet,
        ] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when the aggressor does not match the betting"
                );
            }
        }

        // The consistent preflop state (blinds posted, no aggressor)
        // still acts, and a real raise records a consistent aggressor
        // the next seat can act against.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));
        let raised = Holdem
            .apply(&state, &cards, Seat(1), &Action::WagerTo(6))
            .expect("preflop raise is legal");
        assert_eq!(raised.state.last_aggressor, Some(Seat(1)));
        assert_eq!(raised.state.river_aggressor, None);
        assert_eq!(raised.state.turn, Some(Seat(2)));
        assert_eq!(
            Holdem.legal_options(&raised.state, Seat(2)).call_amount,
            Some(5)
        );

        // A real river bet records both aggressors consistently and
        // the next seat can act against it.
        let river_bet = Holdem
            .apply(&river, &cards, Seat(1), &Action::WagerTo(2))
            .expect("river bet is legal");
        assert_eq!(river_bet.state.last_aggressor, Some(Seat(1)));
        assert_eq!(river_bet.state.river_aggressor, Some(Seat(1)));
        assert_eq!(river_bet.state.turn, Some(Seat(2)));
        assert_eq!(
            Holdem.legal_options(&river_bet.state, Seat(2)).call_amount,
            Some(2)
        );
    }

    #[test]
    fn restored_postflop_street_bet_requires_an_acted_marker() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry a postflop seat with chips
        // wagered on the street but no `last_acted_bet` marker, which no
        // engine state has. Street close resets `street_bet` and the
        // markers together, and every postflop chip moves through an
        // action writer that sets the marker (wager target, call, fold,
        // all-in call); the blinds — the only markerless chips — are
        // preflop-only. The existing gates only checked that a `Some`
        // marker equals the street bet and that the aggressor has one,
        // so a restored flop state whose caller matched the bet with a
        // `None` marker still offered legal options and `apply` admitted
        // actions, while `needs_action` counted that caller as still to
        // act — it would get a second action on the street after
        // already matching the bet.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        // Preflop blinds are markerless chips and act normally.
        assert_eq!(state.street_bet[..3], [0, 1, 2]);
        assert!(state.last_acted_bet.iter().all(|marker| marker.is_none()));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(2));

        // Check through preflop to the flop, seat 2 bets 10, seat 3
        // calls; the button (seat 1) is to act facing 10.
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Check);
        assert_eq!(state.street, Street::Flop);
        assert_eq!(state.turn, Some(Seat(2)));
        // A fresh street: markerless seats with no chips wagered act.
        assert!(Holdem.legal_options(&state, Seat(2)).check);
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::WagerTo(10));
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Call);
        assert_eq!(state.turn, Some(Seat(1)));
        assert_eq!(state.street_bet[..3], [0, 10, 10]);
        assert_eq!(state.last_acted_bet[1], Some(10));
        assert_eq!(state.last_acted_bet[2], Some(10));

        // The caller with its marker erased, and the same contributor
        // folded with no marker; neither is the turn seat.
        let mut markerless_caller = state.clone();
        markerless_caller.last_acted_bet[2] = None;
        let mut markerless_folded = state.clone();
        markerless_folded.last_acted_bet[2] = None;
        markerless_folded.folded[2] = true;

        for bad in [&markerless_caller, &markerless_folded] {
            assert_eq!(Holdem.legal_options(bad, Seat(1)), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, &cards, Seat(1)).is_empty());
            assert_eq!(Holdem.automatic_action(bad, &cards, Seat(1)), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(20),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, &cards, Seat(1), &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused when a postflop street bet has no acted marker"
                );
            }
        }

        // The consistent flop state still acts normally.
        assert_eq!(Holdem.legal_options(&state, Seat(1)).call_amount, Some(10));
        assert_eq!(Holdem.legal_options(&state, Seat(1)).wager, Some((20, 98)));
        let (state, _cards, _) = apply(&state, &cards, Seat(1), Action::Call);
        assert_eq!(state.street, Street::Turn);
        assert_conservation(&state);
    }

    #[test]
    fn restored_sub_big_blind_aggressor_must_be_all_in() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can name an aggressor whose bet sits below
        // the big blind while it still holds chips, which no engine state
        // has. `check_wager` admits a wager below the minimum full size
        // (`current_bet + last_full_raise`, with `last_full_raise` at
        // least the big blind) only as an all-in, so an aggressor at a
        // `current_bet` below the big blind wagered its whole stack, and
        // no chips return to it until street close resets the aggressor.
        // The aggressor gate only checked that the named seat is matched
        // at a positive `current_bet`, so a restored flop state with a
        // 1-chip bet (big blind 2) from an aggressor still holding chips
        // offered legal options and `apply` admitted actions against a
        // bet size the engine cannot produce.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        let (state, cards, _) = apply(&state, &cards, Seat(1), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(2), Action::Call);
        let (state, cards, _) = apply(&state, &cards, Seat(3), Action::Check);
        assert_eq!(state.street, Street::Flop);
        assert_eq!(state.turn, Some(Seat(2)));
        assert_eq!(state.config.big_blind, 2);

        // Seat 2 named aggressor of a 1-chip flop bet while still
        // holding 97 chips; the same on the river (both aggressors), and
        // a preflop 1-chip aggressor with chips behind.
        let mut short_bet = state.clone();
        short_bet.street_bet[1] = 1;
        short_bet.contribution[1] += 1;
        short_bet.stacks[1] -= 1;
        short_bet.current_bet = 1;
        short_bet.last_acted_bet[1] = Some(1);
        short_bet.last_aggressor = Some(Seat(2));
        short_bet.turn = Some(Seat(3));
        let mut short_river_bet = short_bet.clone();
        short_river_bet.street = Street::River;
        short_river_bet.river_aggressor = Some(Seat(2));

        let (preflop, preflop_cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        let mut short_raise = preflop;
        short_raise.street_bet = [1, 1, 1, 0, 0, 0, 0, 0, 0, 0];
        short_raise.contribution = short_raise.street_bet;
        short_raise.stacks = [99, 99, 99, 0, 0, 0, 0, 0, 0, 0];
        short_raise.current_bet = 1;
        short_raise.last_acted_bet[0] = Some(1);
        short_raise.last_aggressor = Some(Seat(1));
        short_raise.turn = Some(Seat(2));

        for (bad, bad_cards, turn) in [
            (&short_bet, &cards, Seat(3)),
            (&short_river_bet, &cards, Seat(3)),
            (&short_raise, &preflop_cards, Seat(2)),
        ] {
            assert_eq!(Holdem.legal_options(bad, turn), LegalOptions::default());
            assert!(Holdem.legal_actions(bad, bad_cards, turn).is_empty());
            assert_eq!(Holdem.automatic_action(bad, bad_cards, turn), None);
            for action in [
                Action::Check,
                Action::Call,
                Action::Fold,
                Action::AllIn,
                Action::WagerTo(4),
            ] {
                assert!(
                    matches!(
                        Holdem.apply(bad, bad_cards, turn, &action),
                        Err(Error::IllegalAction)
                    ),
                    "{action:?} must be refused against a sub-big-blind aggressor with chips behind"
                );
            }
        }

        // A real short all-in bet below the big blind still acts: seat 2
        // wagered its last chip, so the next seat can call the 1.
        let mut all_in_bet = short_bet.clone();
        all_in_bet.issued -= all_in_bet.stacks[1];
        all_in_bet.stacks[1] = 0;
        assert_eq!(
            Holdem.legal_options(&all_in_bet, Seat(3)).call_amount,
            Some(1)
        );
        assert_eq!(
            Holdem.legal_options(&all_in_bet, Seat(3)).wager,
            Some((3, 98))
        );

        // A full-size bet from an aggressor with chips behind still acts.
        let (state, _cards, _) = apply(&state, &cards, Seat(2), Action::WagerTo(2));
        assert_eq!(state.last_aggressor, Some(Seat(2)));
        assert_eq!(state.turn, Some(Seat(3)));
        assert_eq!(Holdem.legal_options(&state, Seat(3)).call_amount, Some(2));
    }

    #[test]
    fn restored_showdown_outcome_does_not_reveal_hidden_cards() {
        // Regression: `State` is public and deserializable, so a restored
        // or hand-built state can carry a `Showdown` outcome no engine
        // state has. `card_visible` trusted the stored `shown` list
        // alone, so a betting state carrying a showdown outcome, or a
        // `shown` list naming a folded or unseated seat, exposed hole
        // cards the rules keep hidden. Engine states set an outcome only
        // on a complete hand and list only non-folded contenders in
        // `shown`; the reveal is gated on that invariant.
        let (state, cards) = dealt(7, 3, &[100, 100, 100], Seat(1));
        let hole = |seat: Seat| cards.cards_in(Zone::Hand(seat));
        let showdown = |shown: Vec<Seat>| {
            Some(Outcome::Showdown(Showdown {
                pots: Vec::new(),
                awards: Vec::new(),
                order: Vec::new(),
                shown,
                mucked: Vec::new(),
                ranks: Vec::new(),
            }))
        };

        // Betting phase carrying a showdown outcome: nothing reveals.
        let mut betting = state.clone();
        assert_eq!(betting.phase, Phase::Betting);
        betting.outcome = showdown(vec![Seat(1)]);
        for card in hole(Seat(1)) {
            assert!(!Holdem.card_visible(&betting, &cards, card, Viewer::Rail));
            assert!(!Holdem.card_visible(&betting, &cards, card, Viewer::Seat(Seat(2))));
            assert!(Holdem.card_visible(&betting, &cards, card, Viewer::Seat(Seat(1))));
        }

        // Complete hand whose `shown` names a folded seat: the folded
        // hand stays hidden; a shown contender still reveals.
        let mut complete = state.clone();
        complete.phase = Phase::Complete;
        complete.folded[1] = true;
        complete.outcome = showdown(vec![Seat(1), Seat(2)]);
        for card in hole(Seat(1)) {
            assert!(Holdem.card_visible(&complete, &cards, card, Viewer::Rail));
        }
        for card in hole(Seat(2)) {
            assert!(!Holdem.card_visible(&complete, &cards, card, Viewer::Rail));
            assert!(!Holdem.card_visible(&complete, &cards, card, Viewer::Seat(Seat(1))));
            assert!(Holdem.card_visible(&complete, &cards, card, Viewer::Seat(Seat(2))));
        }

        // Complete hand whose `shown` names a seat past the seat count.
        let mut unseated = state;
        unseated.phase = Phase::Complete;
        unseated.seat_count = 2;
        unseated.outcome = showdown(vec![Seat(3)]);
        for card in hole(Seat(3)) {
            assert!(!Holdem.card_visible(&unseated, &cards, card, Viewer::Rail));
            assert!(Holdem.card_visible(&unseated, &cards, card, Viewer::Seat(Seat(3))));
        }
    }

    #[test]
    #[should_panic(expected = "blind_seats needs at least two eligible seats")]
    fn blind_seats_refuses_a_seat_past_max_seats() {
        // A seat count past MAX_SEATS cannot make Seat(11) a blind:
        // the per-seat state arrays have no slot for it.
        let _ = Holdem::blind_seats(Seat(1), &[Seat(1), Seat(11)], 11);
    }

    #[test]
    #[should_panic(expected = "blind_seats needs at least two eligible seats")]
    fn blind_seats_refuses_an_empty_eligible_set() {
        let _ = Holdem::blind_seats(Seat(1), &[], 3);
    }

    #[test]
    #[should_panic(expected = "blind_seats needs at least two eligible seats")]
    fn blind_seats_refuses_a_single_eligible_seat() {
        let _ = Holdem::blind_seats(Seat(2), &[Seat(2)], 3);
    }

    #[test]
    #[should_panic(expected = "blind_seats needs at least two eligible seats")]
    fn blind_seats_refuses_an_out_of_range_eligible_seat() {
        // Regression: this returned Seat(9) as the big blind instead of
        // refusing the invalid eligible set.
        let _ = Holdem::blind_seats(Seat(1), &[Seat(1), Seat(9)], 3);
    }

    #[test]
    #[should_panic(expected = "blind_seats needs at least two eligible seats")]
    fn blind_seats_refuses_duplicate_eligible_seats() {
        // Regression: this returned Seat(2) for both blinds.
        let _ = Holdem::blind_seats(Seat(2), &[Seat(2), Seat(2), Seat(2)], 3);
    }

    #[test]
    fn random_walk_over_full_hands_with_random_stacks() {
        // Seeded random walk (model-first §6): random seats, stacks and
        // button, random legal actions, invariants after every step.
        // Seat counts cycle through the short-handed sizes and the
        // host table sizes 6, 9 and 10 (#79), so full-ring hands walk
        // the same invariants as heads-up ones.
        for hand in 0..200u64 {
            let seats = [2u8, 3, 4, 5, 6, 9, 10][usize::from(seat_u8(hand % 7))];
            let mut stacks = Vec::new();
            let mut rng = hand ^ 0x51AB_3C9D_77AA_11E5;
            for _ in 0..seats {
                rng = rng
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                stacks.push(1 + (rng % 50));
            }
            let button = Seat(seat_u8(hand % u64::from(seats) + 1));
            play_hand(1000 + hand, seats, &stacks, button);
        }
    }
}
