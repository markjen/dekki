//! History projections: read-time derivations of hand summaries, chip
//! ledger rows and page tokens from committed data.
//!
//! Projections are **published with settlement, not by a worker**: the
//! settlement chip rows commit in the same transaction as the hand's
//! end (#288), and the service derives summaries from them at read time
//! over the committed event log (`crates/service/src/history`). A
//! cursor-tracked idempotent worker is only justified if volume or
//! retention demands it. Nothing here invents data the log does not
//! hold: a hand whose rows prove no settlement is in progress, scores
//! and completion times stay unset until the log records them, and a
//! ledger with no chip events has no rows.

pub mod chips;
pub mod hands;
pub mod pages;

pub use chips::chip_entry;
pub use hands::{HandSettlement, HandStart, hand_id_for, summarize_hand};
pub use pages::{DEFAULT_HISTORY_PAGE_SIZE, MAX_HISTORY_PAGE_SIZE};
pub use pages::{clamp_page_size, decode_cursor_token, encode_cursor_token, page};
