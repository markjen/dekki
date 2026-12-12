//! The interface every versioned game module implements.
//!
//! A module supplies deck composition, the initial deal, legal actions, a
//! pure reducer, scoring, and visibility rules (`docs/architecture.md`,
//! portable backend). The table (`dekki-table`, #64) drives it: it pins the
//! module and rules version for each hand, passes in entropy, the seats, and
//! the authenticated seat for each action, and commits each [`Transition`]
//! atomically. Modules do no I/O and read no clock.

use crate::zones::{HandCards, Seat, Zone};
use crate::{Card, Entropy};

/// The result of a successful deal or action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Transition<S, E> {
    /// The game state after the step.
    pub state: S,
    /// The hand's cards after the step.
    pub cards: HandCards,
    /// Typed events in order.
    pub events: Vec<E>,
}

/// A freshly dealt hand: the first transition plus the private shuffle
/// record for audit storage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dealt<S, E> {
    /// State, cards and events after the deal.
    pub transition: Transition<S, E>,
    /// The `DeckShuffled` record. Audit storage only.
    pub record: crate::DeckShuffled,
}

/// Who is looking at a hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Viewer {
    /// A seated player.
    Seat(Seat),
    /// A member on the rail, or anyone else without a seat in this hand.
    Rail,
}

/// A versioned game ruleset.
pub trait GameModule {
    /// Variant options chosen with the game run, such as a score target or blinds.
    type Config;
    /// Per-hand game state (turn, trick, bets…). Cards live in [`HandCards`].
    type State;
    /// A player command.
    type Action;
    /// A typed game event.
    type Event;
    /// Why an action was refused.
    type Error: std::error::Error;

    /// Stable module name, such as `"hearts"`.
    const NAME: &'static str;
    /// Rules version pinned by every hand. Bump it on any rule change.
    const RULES_VERSION: u32;

    /// The cards this game deals with.
    fn composition(&self, config: &Self::Config) -> Vec<Card>;

    /// Shuffle and deal a new hand for `seats` seats.
    ///
    /// # Errors
    ///
    /// The seat count or config is invalid for this game.
    fn deal(
        &self,
        config: &Self::Config,
        seats: u8,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error>;

    /// Shuffle and deal a new hand for `seats` seats with these starting
    /// stacks, one per seat in seat order. A chip game deals the stacks
    /// its table actually holds, so the hand's escrow is the members'
    /// chips (#288); a score-only game has no stacks to carry and the
    /// default deals as [`Self::deal`] does, ignoring them. The table
    /// passes the hand's pinned starting stacks; a module that uses
    /// them must refuse a stack list of the wrong length.
    ///
    /// # Errors
    ///
    /// The seat count, the config, or the stack list is invalid for this
    /// game.
    fn deal_with_stacks(
        &self,
        config: &Self::Config,
        seats: u8,
        stacks: &[u64],
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        let _ = stacks;
        self.deal(config, seats, entropy)
    }

    /// Shuffle and deal a new hand for `seats` seats with these starting
    /// stacks and the run's rotating `dealer` (the flow's dealer seat,
    /// which rotates one seat clockwise each hand and which the leader
    /// may move between hands; `spec/GameFlow.tla` `DealerRotates` /
    /// `DealerSeated`). A module with a dealer or button seat deals
    /// that seat as its dealer/button instead of drawing one from
    /// entropy, so the button the blinds hang off is the seat the run
    /// says it is; it must refuse a dealer outside the hand's seats
    /// (and, for a chip game, a dealer seat that cannot play the hand,
    /// such as a Hold'em button holding no chips). A module with no
    /// dealer seat has nothing to pin and the default deals as
    /// [`Self::deal_with_stacks`] does, ignoring the dealer. The table
    /// flow's `Deal` step is the caller; it passes the hand's pinned
    /// dealer.
    ///
    /// # Errors
    ///
    /// The seat count, the config, the stack list, or the dealer is
    /// invalid for this game.
    fn deal_with_dealer(
        &self,
        config: &Self::Config,
        seats: u8,
        stacks: &[u64],
        dealer: Seat,
        entropy: &mut dyn Entropy,
    ) -> Result<Dealt<Self::State, Self::Event>, Self::Error> {
        let _ = dealer;
        self.deal_with_stacks(config, seats, stacks, entropy)
    }

    /// The actions `seat` may take now. Empty when it is not their turn.
    fn legal_actions(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
    ) -> Vec<Self::Action>;

    /// The action the table plays for `seat` when its turn timer expires.
    ///
    /// The scheduler delivers the deadline through the command processor
    /// (`spec/Timers.tla` proves at most one of {player move, timeout}
    /// applies per turn token); this chooses *which* action fires. The
    /// returned action must be one of [`Self::legal_actions`] for this
    /// state, or `None` when the seat has no automatic action — the
    /// delivery then has no effect. The default is `None`: a module opts
    /// in by overriding it. The table service calls this from
    /// `TimeoutMachine::automatic_action` (#73). Each module (#76–#79)
    /// must include a test, ideally a property test over reachable states,
    /// that `automatic_action` is `None` or a member of `legal_actions`,
    /// so the contract is checked rather than assumed: an illegal fallback
    /// is refused by [`Self::apply`], the delivery has no effect, and the
    /// turn never advances.
    ///
    /// Pinned per-game fallbacks (#75), covering play and bidding:
    /// - Hold'em: check if free, else fold.
    /// - Hearts and Big Two: lowest legal card when playing, or pass.
    /// - Euchre: pass when bidding, or the lowest legal card when playing.
    ///
    /// The Hearts three-card passing-phase fallback and the Euchre dealer
    /// discard after an order-up are pinned with their modules (#76, #78).
    fn automatic_action(
        &self,
        _state: &Self::State,
        _cards: &HandCards,
        _seat: Seat,
    ) -> Option<Self::Action> {
        None
    }

    /// Apply `action` by `seat`.
    ///
    /// # Errors
    ///
    /// The action is not legal now; the state is unchanged.
    fn apply(
        &self,
        state: &Self::State,
        cards: &HandCards,
        seat: Seat,
        action: &Self::Action,
    ) -> Result<Transition<Self::State, Self::Event>, Self::Error>;

    /// Whether the hand is over.
    fn is_complete(&self, state: &Self::State) -> bool;

    /// Whether `viewer` may see `card`'s face right now. The default shows a
    /// seat its own hand and everyone the face-up zones; burn, kitty and the
    /// stock stay hidden. Modules override it for rule-authorized reveals,
    /// such as a Hold'em showdown or Euchre's upcard. Projections and replays
    /// (#55) use this one function.
    fn card_visible(
        &self,
        _state: &Self::State,
        cards: &HandCards,
        card: Card,
        viewer: Viewer,
    ) -> bool {
        match cards.zone_of(card) {
            Some(Zone::Hand(owner)) => viewer == Viewer::Seat(owner),
            Some(Zone::Board | Zone::Trick | Zone::Public) => true,
            Some(Zone::Stock | Zone::Burn | Zone::Kitty | Zone::Discard) | None => false,
        }
    }
}
