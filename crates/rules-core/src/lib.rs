//! Deterministic card-game core shared by every Dekki deployment.
//!
//! * [`Card`], [`Rank`], [`Suit`]: card identifiers.
//! * [`HandCards`]: one hand's deck order, draw cursor and card zones, ported
//!   from `spec/CardHandling.tla`, with [`CardMoved`] and [`DeckShuffled`]
//!   records.
//! * [`Entropy`], [`shuffle`]: injected randomness and an unbiased
//!   Fisher–Yates shuffle.
//! * [`commitment`]: the salted per-hand deck commitment.
//! * [`GameModule`]: the interface each game implements.
//! * [`visibility`]: the one projection function behind live views and
//!   participant replays, plus the [`Redacted`] log wrapper.
//!
//! The crate does no I/O and reads no clock or global RNG.

mod card;
pub mod commitment;
mod entropy;
mod game;
pub mod visibility;
mod zones;

pub use card::{Card, Rank, Suit};
pub use entropy::{DeterministicEntropy, Entropy, shuffle, uniform_below};
pub use game::{Dealt, GameModule, Transition, Viewer};
pub use visibility::{Redacted, ReplayError, ReplayStep, View, ZoneView, project, replay};
pub use zones::{CardError, CardMoved, DeckShuffled, HandCards, Seat, Zone};
