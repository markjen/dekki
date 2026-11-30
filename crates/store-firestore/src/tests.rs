//! The shared contract suite against the Firestore emulator.
//!
//! Run with the `emulator` feature and a running emulator:
//!
//! ```sh
//! JAVA_TOOL_OPTIONS=-Djava.net.preferIPv4Stack=true \
//!   gcloud emulators firestore start --host-port=127.0.0.1:8080 --project=dekki-test
//! FIRESTORE_EMULATOR_HOST=127.0.0.1:8080 \
//!   cargo test -p dekki-store-firestore --features emulator
//! ```
//!
//! `JAVA_TOOL_OPTIONS` is load-bearing, not cosmetic: the emulator's
//! frontend proxies to its internal datastore backend over `localhost`,
//! and on hosts where `localhost` resolves to ::1 first the proxy cannot
//! reach the IPv4 backend — every call then fails (REST 503 "Network
//! closed", gRPC h2 GoAway FRAME_SIZE_ERROR). The JVM reads
//! `JAVA_TOOL_OPTIONS` itself, which is how the flag reaches the
//! emulator when `gcloud` builds the java command line.
//!
//! Each case gets its own emulator project, so cases stay isolated
//! without clearing shared state.

use std::sync::atomic::{AtomicU64, Ordering};

use dekki_store::contract::{ContractStore, Counter, Event, run_all};
use dekki_store::{Fault, Outcome, execute};
use dekki_table::command::{Context, Head, Request};

use super::*;

type Adapter = FirestoreStore<u64, Event, u8>;

impl ContractStore for Adapter {
    fn inject(&self, fault: Fault) {
        self.faults.lock().unwrap().push_back(fault);
    }

    fn trim_before(&self, table: &TableId, cursor: u64) {
        Self::trim_before(self, table, cursor).unwrap();
    }
}

/// A store on a fresh emulator project. The emulator isolates data by
/// project, so every contract case starts empty.
fn store() -> Adapter {
    static CASE: AtomicU64 = AtomicU64::new(0);
    let host = std::env::var("FIRESTORE_EMULATOR_HOST")
        .expect("emulator tests need FIRESTORE_EMULATOR_HOST, e.g. 127.0.0.1:8080");
    let _ = host;
    let project = format!(
        "dekki-test-{}-{}",
        std::process::id(),
        CASE.fetch_add(1, Ordering::SeqCst)
    );
    Adapter::open(project).expect("open the emulator database")
}

#[test]
fn firestore_satisfies_the_shared_contract() {
    run_all(store);
}

/// Receipts carry the TTL field Terraform declares: `expiresAt` is the
/// commit time plus the 24-hour receipt retention, and no other document
/// in the commit carries one.
#[test]
fn receipts_carry_the_ttl_expiry() {
    let store = store();
    let table = TableId("ttl-table".into());
    store.create(&table, Head::new(0, 1)).unwrap();
    let request: Request<u8, u64> = dekki_store::contract::request(1, 1, 5, 0);
    let context = Context {
        now_ms: 1_000,
        seed: [0; 32],
    };
    let outcome = execute(&store, &Counter, &table, &request, &context);
    assert!(matches!(outcome, Ok(Outcome::Committed(_))));
    let id = receipt_doc_id(&request.key).unwrap();
    let doc: Option<ReceiptDoc> = block_on(
        &store.handle,
        store
            .db
            .fluent()
            .select()
            .by_id_in(RECEIPTS)
            .parent(table_parent(&store.db, &table))
            .obj()
            .one(id),
    )
    .unwrap();
    let doc = doc.expect("receipt stored");
    assert_eq!(doc.committed_at_ms, enc_u64(1_000));
    assert_eq!(
        doc.expires_at.0.as_second(),
        ((1_000 + RECEIPT_RETENTION_MS) / 1_000) as i64,
        "expiresAt is the commit time plus the 24-hour retention"
    );
    // The head and event documents of the same commit carry no TTL field:
    // their shapes have no `expires_at` at all, by construction.
    let head: Option<HeadDoc> = block_on(
        &store.handle,
        store
            .db
            .fluent()
            .select()
            .by_id_in(HEADS)
            .obj()
            .one(table_doc(&table)),
    )
    .unwrap();
    assert!(head.is_some(), "head stored");
}
