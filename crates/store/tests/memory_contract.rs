//! The in-memory adapter passes the shared storage contract.

use dekki_store::MemoryStore;
use dekki_store::contract::{Event, run_all};

#[test]
fn memory_store_passes_the_contract() {
    run_all(MemoryStore::<u64, Event, u8>::default);
}
