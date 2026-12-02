//! End to end: `dekki` drives a whole Hearts hand against the real service
//! running in-process over HTTP (#85).
//!
//! Guests join through the shared store, as the service tests do, because
//! `JoinSession` is not implemented over HTTP yet (#60, `docs/security.md`
//! F-01). Every other step goes through the CLI: create, game selection,
//! seating, the deal and all 56 moves (4 passes, then 52 cards).

use std::net::SocketAddr;
use std::sync::{Arc, mpsc};

use axum::http::HeaderValue;
use dekki_auth::{Principal, PrincipalKind, TestVerifier};
use dekki_cli::{Client, cli::run_script};
use dekki_service::{
    Service,
    http::service_router,
    machine::{SessionState, TableCommand, TableEvent, TableMachine},
};
use dekki_store::{IndexOp, MemoryStore, Outcome, Page, Store, StoreError, TableId, execute};
use dekki_table::command::{
    Commit, Context, Head, PayloadDigest, Receipt, ReceiptKey, Request, RequestId,
};
use serde_json::json;

type Memory = MemoryStore<SessionState, TableEvent, Principal>;

/// One memory store shared by the server and the test.
#[derive(Clone)]
struct Shared(Arc<Memory>);

impl Store<SessionState, TableEvent, Principal> for Shared {
    fn create(&self, table: &TableId, head: Head<SessionState>) -> Result<(), StoreError> {
        self.0.create(table, head)
    }
    fn head(&self, table: &TableId) -> Result<Head<SessionState>, StoreError> {
        self.0.head(table)
    }
    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<Principal>,
    ) -> Result<Option<Receipt<Principal>>, StoreError> {
        self.0.receipt(table, key)
    }
    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<SessionState, TableEvent, Principal>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.0.commit_indexed(table, read_version, commit, ops)
    }
    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        self.0.index_owner(index, key)
    }
    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError> {
        self.0.count(counter, window)
    }
    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.entry(index, key)
    }
    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.0.put_entry(index, key, value)
    }
    fn events_after(
        &self,
        table: &TableId,
        after: u64,
        limit: u32,
    ) -> Result<Page<TableEvent>, StoreError> {
        self.0.events_after(table, after, limit)
    }
}

/// Serve the table service on a free local port; returns its base URL.
fn serve(store: Shared) -> String {
    let (tx, rx) = mpsc::channel::<SocketAddr>();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
                .await
                .expect("a local port");
            tx.send(listener.local_addr().expect("an address"))
                .expect("the test waits for the address");
            let app = service_router(
                Service::new(store, TestVerifier),
                HeaderValue::from_static("http://localhost"),
            );
            axum::serve(listener, app).await.expect("the server runs");
        });
    });
    format!("http://{}", rx.recv().expect("the server starts"))
}

/// Join a test principal straight through the store, as the service tests do.
fn join(store: &Memory, table: &TableId, subject: &str, request: u128) {
    let who = Principal {
        issuer: "dekki-test".to_owned(),
        subject: subject.to_owned(),
        kind: PrincipalKind::Account {
            provider: "test".to_owned(),
        },
    };
    let head = store.head(table).expect("the table exists");
    let outcome = execute(
        store,
        &TableMachine,
        table,
        &Request {
            key: ReceiptKey {
                principal: who,
                request_id: RequestId(request),
            },
            digest: PayloadDigest([u8::try_from(request).unwrap_or(0); 32]),
            expected_version: head.version,
            expected_turn_token: 0,
            authority_epoch: 0,
            command: TableCommand::Join {
                invite_epoch: 1,
                display_name: subject.to_owned(),
            },
        },
        &Context {
            now_ms: 1_000,
            seed: [7; 32],
        },
    )
    .expect("the store answers");
    assert!(matches!(outcome, Outcome::Committed(_)), "{outcome:?}");
}

#[test]
fn a_scripted_hearts_hand_plays_end_to_end() {
    let store = Arc::new(Memory::default());
    let endpoint = serve(Shared(store.clone()));
    let base = Client::new(&endpoint, None);
    let players = ["test:owner", "test:bob", "test:carol", "test:dave"];

    // 1. The owner creates the table through the CLI.
    let mut lines = Vec::new();
    run_script(
        &base,
        &json!({
            "players": players,
            "steps": [{"as": 0, "create": {"title": "CLI smoke", "name": "Owner"}}]
        }),
        &mut |line| lines.push(line),
    )
    .expect("create runs");
    let session = lines[0]
        .rsplit(' ')
        .next()
        .expect("the create line names the session")
        .to_owned();

    // 2. Three guests join through the store (no JoinSession over HTTP yet).
    let table = TableId(session.clone());
    for (n, subject) in ["bob", "carol", "dave"].into_iter().enumerate() {
        join(&store, &table, subject, 10 + n as u128);
    }

    // 3. Everything else through the CLI: Hearts, seats, the deal and the hand.
    let seat = |member: u32| json!({"as": 0, "command": {"setSeat": {"memberId": member.to_string(), "seatNumber": member}}});
    let script = json!({
        "players": players,
        "session": session,
        "steps": [
            {"as": 0, "command": {"selectGame": {"game": "GAME_HEARTS", "rulesVersion": "1"}}},
            seat(2), seat(3), seat(4),
            {"as": 0, "command": {"startHand": {}}},
            {"auto_hand": true}
        ]
    });
    lines.clear();
    run_script(&base, &script, &mut |line| lines.push(line)).expect("the hand runs");

    assert_eq!(
        lines.last().map(String::as_str),
        Some("step 5: auto hand played 56 moves"),
        "four passes, then thirteen tricks of four cards: {lines:#?}"
    );
    let view = base
        .as_principal(players[0])
        .session(&session)
        .expect("the owner reads the table");
    let hand = view.active_hand.expect("the finished hand is still shown");
    assert!(
        hand.legal_actions.is_empty() && hand.acting_member_id.is_none(),
        "nobody can act once the hand is over: stage {}",
        hand.stage
    );
}
