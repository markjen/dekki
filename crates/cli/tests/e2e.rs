//! End to end: `dekki` drives a whole Hearts hand against the real service
//! running in-process over HTTP (#85).
//!
//! Guests join through the shared store, as the service tests do, because
//! `JoinSession` is not implemented over HTTP yet (#60, `docs/security.md`
//! F-01). Every other step goes through the CLI: create, game selection,
//! seating, the deal and all 56 moves (4 passes, then 52 cards).

use std::net::SocketAddr;
use std::process::Command;
use std::sync::{Arc, mpsc};

use axum::http::HeaderValue;
use dekki_auth::{Principal, PrincipalKind, TestVerifier};
use dekki_cli::{
    Client,
    cli::{Step, run_script},
};
use dekki_service::{
    Service,
    http::service_router,
    machine::{SessionState, TableCommand, TableEvent, TableMachine},
};
use dekki_store::{
    IndexOp, IndexPage, MemoryStore, Outcome, Page, Store, StoreError, TableId, execute,
};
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
    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<SessionState>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.0.create_indexed(table, head, ops)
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

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        self.0.delete_entry(index, key)
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        self.0.list_entries(index, prefix, after, limit)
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
        &TableMachine::default(),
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
    let mut steps = Vec::new();
    run_script(
        &base,
        &json!({
            "players": players,
            "steps": [{"as": 0, "create": {"title": "CLI smoke", "name": "Owner"}}]
        }),
        &mut |step| steps.push(step),
    )
    .expect("create runs");
    let Some(Step::Created {
        session_id: session,
        ..
    }) = steps.pop()
    else {
        panic!("the create step names the session");
    };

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
    run_script(&base, &script, &mut |step| steps.push(step)).expect("the hand runs");

    assert_eq!(
        steps.last(),
        Some(&Step::AutoHand { step: 5, moves: 56 }),
        "four passes, then thirteen tricks of four cards: {steps:#?}"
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

/// Run the built `dekki` binary; returns stdout lines, failing on a nonzero exit.
fn dekki(endpoint: &str, args: &[&str]) -> Vec<String> {
    let output = Command::new(env!("CARGO_BIN_EXE_dekki"))
        .args(["--endpoint", endpoint, "--token", "test:owner"])
        .args(args)
        .output()
        .expect("the binary runs");
    assert!(
        output.status.success(),
        "dekki {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("utf-8 output")
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn json_scripts_and_paged_events_from_the_binary() {
    let store = Arc::new(Memory::default());
    let endpoint = serve(Shared(store));
    let dir = std::env::temp_dir().join(format!("dekki-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a temp dir");
    let path = dir.join("script.json");
    std::fs::write(
        &path,
        json!({
            "players": ["test:owner"],
            "steps": [
                {"as": 0, "create": {"title": "JSON", "name": "Owner"}},
                {"as": 0, "command": {"selectGame": {"game": "GAME_HEARTS", "rulesVersion": "1"}}},
                {"as": 0, "command": {"selectGame": {"game": "GAME_EUCHRE", "rulesVersion": "1"}}}
            ]
        })
        .to_string(),
    )
    .expect("the script is written");

    // `--json --script` prints one JSON object per step.
    let lines = dekki(
        &endpoint,
        &["--json", "--script", path.to_str().expect("a utf-8 path")],
    );
    let objects: Vec<serde_json::Value> = lines
        .iter()
        .map(|line| serde_json::from_str(line).expect("each line is JSON"))
        .collect();
    assert_eq!(objects.len(), 3, "{lines:#?}");
    assert_eq!(objects[1]["step"], 1);
    assert!(
        objects[1]["committedStateVersion"].is_string(),
        "{lines:#?}"
    );
    let session = objects[0]["created"]
        .as_str()
        .expect("the create step names the session")
        .to_owned();

    // A one-shot read drains every page, not just the first.
    let client = Client::new(&endpoint, Some("test:owner".into()));
    let mut total = 0;
    let mut after = 0;
    loop {
        let page = client.events(&session, after, 0).expect("events read");
        total += page.events.len();
        after = page.next_cursor;
        if !page.has_more {
            break;
        }
    }
    assert!(
        total >= 2,
        "two selections, so two pages at limit 1: {total}"
    );
    let lines = dekki(&endpoint, &["--json", "events", &session, "--limit", "1"]);
    assert_eq!(
        lines.len(),
        total,
        "one ProtoJSON event per line: {lines:#?}"
    );
    let lines = dekki(&endpoint, &["events", &session, "--limit", "1"]);
    assert_eq!(lines.last(), Some(&format!("cursor {after}")));
    std::fs::remove_dir_all(&dir).ok();
}
