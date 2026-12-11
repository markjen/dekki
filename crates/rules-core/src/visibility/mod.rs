//! Visibility projections, participant replay, and log redaction (#55).
//!
//! One authorization and visibility function produces both live views and
//! participant replays (`docs/architecture.md`, commands and audit):
//! [`project`] turns the authoritative hand state into the [`View`] one
//! viewer may see, and [`replay`] rebuilds the hand step by step from the
//! recorded [`CardMoved`] records and runs the same [`project`] at each
//! step. Game modules supply only their per-game visibility rules through
//! [`GameModule::card_visible`]; everything else -- which zones exist, how
//! hidden cards are represented, what a replay may show -- is decided
//! here, once.
//!
//! The design is modeled in `spec/Visibility.tla`: two runs that differ
//! only in cards a viewer may not see (another seat's hole cards, burns,
//! folded cards, undealt stock) yield identical projections for that
//! viewer, with the single rule-authorized exception of cards a module
//! reveals at showdown. The `VisibilityLeakBurn` alternative puts the
//! burn in the projection and breaks that invariant; the tests replay
//! its counterexample against this code.
//!
//! Two representation choices keep the projection noninterfering:
//!
//! * A zone reports its visible faces and a hidden *count*, never a list
//!   with face-down placeholders interleaved. A placeholder's position
//!   among visible cards would leak how the hidden cards sort against
//!   them. Card counts per zone are public table information -- anyone
//!   can count the cards in a hand, the burn pile and the stock.
//! * Visible faces and zones are reported in canonical (card, zone)
//!   order, never deck or deal order, so the undealt order cannot leak
//!   through ordering. A client that needs board order reads it from
//!   the public event stream.
//!
//! Authoritative state ([`HandCards`], [`crate::DeckShuffled`],
//! [`CardMoved`]) may contain hidden card identifiers. Its `Debug`
//! output is already redacted, but its serialized form is for restricted
//! storage, never for logs: wrap anything that may carry hidden cards
//! in [`Redacted`] before logging it, in `Debug` or serialized form.

use std::collections::BTreeMap;
use std::fmt;

use crate::game::Viewer;
use crate::zones::{CardError, CardMoved, HandCards, Zone};
use crate::{Card, GameModule};

#[cfg(test)]
mod tests;

/// A value that must never reach a log: its `Debug`, `Display` and
/// serialized forms are all the fixed string `<redacted>`, whatever the
/// wrapped value holds.
///
/// Wrap authoritative state that may contain hidden card identifiers --
/// a [`HandCards`], a deck order, a [`CardMoved`] for a burn -- before
/// putting it in a log line, a crash payload or an export. The wrapped
/// value stays available to the program through [`Redacted::expose`];
/// only its textual and serialized forms are suppressed. There is
/// deliberately no `Deserialize`: a redacted value cannot be read back.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Redacted<T>(T);

impl<T> Redacted<T> {
    /// Wrap `value` so its logged and serialized forms are redacted.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// The wrapped value, for program use. Logging the result of this
    /// call defeats the wrapper; log the wrapper instead.
    pub const fn expose(&self) -> &T {
        &self.0
    }

    /// Unwrap the value.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> fmt::Debug for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Redacted(<redacted>)")
    }
}

impl<T> fmt::Display for Redacted<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<redacted>")
    }
}

impl<T> serde::Serialize for Redacted<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str("<redacted>")
    }
}

/// One zone as a viewer may see it: the faces they are authorized to
/// see, in canonical card order, and how many cards in the zone are
/// hidden from them.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ZoneView {
    /// The zone.
    pub zone: Zone,
    /// Faces visible to the viewer, sorted by card.
    pub visible: Vec<Card>,
    /// Cards in the zone whose faces the viewer may not see.
    pub hidden: usize,
}

impl ZoneView {
    /// Cards in the zone, visible and hidden. Counts are public.
    #[must_use]
    pub const fn total(&self) -> usize {
        self.visible.len() + self.hidden
    }
}

/// One viewer's projection of a hand: every non-empty zone, in zone
/// order. This is the only card information a live view or a
/// participant replay may carry for that viewer.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct View {
    /// Who this projection is for.
    pub viewer: Viewer,
    /// Non-empty zones, in [`Zone`] order. A zone absent from the list
    /// is empty.
    pub zones: Vec<ZoneView>,
}

impl View {
    /// The view of `zone`, or `None` when the zone is empty.
    #[must_use]
    pub fn zone(&self, zone: Zone) -> Option<&ZoneView> {
        self.zones.iter().find(|z| z.zone == zone)
    }

    /// Every face visible to the viewer, zone by zone.
    pub fn visible_cards(&self) -> impl Iterator<Item = Card> + '_ {
        self.zones.iter().flat_map(|z| z.visible.iter().copied())
    }
}

// `Viewer` is defined with the game interface; its serialized form is
// part of the projection's, so it is defined here, beside `View`.
impl serde::Serialize for Viewer {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(None)?;
        match self {
            Viewer::Seat(seat) => {
                map.serialize_entry("kind", "seat")?;
                map.serialize_entry("seat", &seat.0)?;
            }
            Viewer::Rail => {
                map.serialize_entry("kind", "rail")?;
            }
        }
        map.end()
    }
}

/// Project the authoritative hand state to what `viewer` may see.
///
/// The module's [`GameModule::card_visible`] is the only per-game
/// input: the default shows a seat its own hand and everyone the
/// face-up zones (board, trick, public), and keeps stock, burn, kitty
/// and discard hidden from everyone; a module overrides it for
/// rule-authorized reveals such as a Hold'em showdown. Folded cards,
/// burns and undealt order therefore stay restricted after the hand
/// ends, in live views and replays alike, because both go through
/// this function.
pub fn project<M: GameModule + ?Sized>(
    module: &M,
    state: &M::State,
    cards: &HandCards,
    viewer: Viewer,
) -> View {
    let mut zones: BTreeMap<Zone, ZoneView> = BTreeMap::new();
    // The deck order is read only to enumerate the hand's cards; the
    // projection is canonicalized below, so no order leaks through it.
    for &card in cards.order() {
        let Some(zone) = cards.zone_of(card) else {
            continue;
        };
        let entry = zones.entry(zone).or_insert_with(|| ZoneView {
            zone,
            visible: Vec::new(),
            hidden: 0,
        });
        if module.card_visible(state, cards, card, viewer) {
            entry.visible.push(card);
        } else {
            entry.hidden += 1;
        }
    }
    let mut zones: Vec<ZoneView> = zones.into_values().collect();
    for zone in &mut zones {
        zone.visible.sort_unstable();
    }
    View { viewer, zones }
}

/// One replay step: the module state after the step and the card
/// movements the step recorded, in order. A deal is one step; each
/// action that moves cards is one step.
#[derive(Clone, Copy, Debug)]
pub struct ReplayStep<'a, S> {
    /// Module state after this step. The projection of the step uses
    /// it, so a showdown reveal appears in the step that authorizes
    /// it and no earlier.
    pub state: &'a S,
    /// The step's [`CardMoved`] records, in sequence order.
    pub moves: &'a [CardMoved],
}

/// Why a replay was refused. A refusal produces no views: a partial
/// replay of a corrupt log could show cards the log does not justify.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ReplayError {
    /// A recorded movement is not legal from the rebuilt state.
    #[error(transparent)]
    Card(#[from] CardError),
    /// A recorded draw names a different card than the deck order
    /// deals at that point: the log and the recorded order disagree.
    #[error("recorded draw of {recorded} does not match the deck order ({dealt})")]
    DrawMismatch {
        /// The card the deck order deals.
        dealt: Card,
        /// The card the record names.
        recorded: Card,
    },
    /// Movement sequence numbers must increase by one per record, so a
    /// gap or duplicate in the log is refused rather than replayed.
    #[error("movement sequence {recorded} does not follow {previous}")]
    Sequence {
        /// The previous record's sequence number.
        previous: u32,
        /// The offending record's sequence number.
        recorded: u32,
    },
}

/// Replay a hand for `viewer`: rebuild the cards from `initial` (the
/// hand before the first step, typically freshly rebuilt from the
/// recorded deck order) by applying each step's recorded movements,
/// and [`project`] after every step.
///
/// The result has one [`View`] per step, in step order -- the same
/// views the viewer would have been shown live at those points, so a
/// participant replay exposes exactly what the live view did, no
/// more after the hand ends than during it.
///
/// # Errors
///
/// [`ReplayError`] when the records do not rebuild a legal hand from
/// `initial`: a sequence gap, a draw that disagrees with the deck
/// order, or a movement from a zone the card is not in.
pub fn replay<M: GameModule + ?Sized>(
    module: &M,
    initial: &HandCards,
    steps: &[ReplayStep<'_, M::State>],
    viewer: Viewer,
) -> Result<Vec<View>, ReplayError> {
    let mut cards = initial.clone();
    let mut previous_seq: Option<u32> = None;
    let mut views = Vec::with_capacity(steps.len());
    for step in steps {
        for moved in step.moves {
            if let Some(previous) = previous_seq
                && moved.seq != previous + 1
            {
                return Err(ReplayError::Sequence {
                    previous,
                    recorded: moved.seq,
                });
            }
            previous_seq = Some(moved.seq);
            if moved.from == Zone::Stock {
                // Draws go through `draw` so the deck order decides
                // which card moves; the record must agree with it.
                let dealt = cards.draw(moved.to)?;
                if dealt.card != moved.card {
                    return Err(ReplayError::DrawMismatch {
                        dealt: dealt.card,
                        recorded: moved.card,
                    });
                }
            } else {
                cards.move_card(moved.card, moved.from, moved.to)?;
            }
        }
        views.push(project(module, step.state, &cards, viewer));
    }
    Ok(views)
}
