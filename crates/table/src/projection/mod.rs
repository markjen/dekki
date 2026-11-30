//! History projections: read-time derivations of hand summaries, chip
//! ledger rows and page tokens from committed data.
//!
//! Projections are **published with settlement, not by a worker** — but
//! the service machine does not run game flow or chips yet (#73 slices
//! still to land), so there is no settlement transaction to publish them
//! in. Until then the service derives them at read time from the
//! committed event log (`crates/service/src/history`): the same pure
//! functions consume settlement events once they exist, and a
//! cursor-tracked idempotent worker is only justified if volume or
//! retention demands it. Nothing here invents data the log does not hold:
//! a hand with no settlement is in progress, and a ledger with no chip
//! events has no rows.

pub mod chips;
pub mod hands;
pub mod pages;

pub use chips::chip_entry;
pub use hands::{HandSettlement, HandStart, hand_id_for, summarize_hand};
pub use pages::{DEFAULT_HISTORY_PAGE_SIZE, MAX_HISTORY_PAGE_SIZE};
pub use pages::{clamp_page_size, decode_cursor_token, encode_cursor_token, page};
