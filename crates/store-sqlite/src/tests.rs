use std::cell::Cell;

use dekki_store::contract::{ContractStore, Counter, Event, run_all};
use dekki_store::{Fault, Outcome, execute};
use dekki_table::command::{Context, Request, RequestId};

use super::*;

type Adapter = SqliteStore<u64, Event, u8>;

impl ContractStore for Adapter {
    fn inject(&self, fault: Fault) {
        self.faults.lock().unwrap().push_back(fault);
    }

    fn trim_before(&self, table: &TableId, cursor: u64) {
        Self::trim_before(self, table, cursor).unwrap();
    }
}

#[test]
fn sqlite_satisfies_the_shared_contract() {
    let directory = tempfile::tempdir().unwrap();
    let sequence = Cell::new(0);
    run_all(|| {
        let index = sequence.get();
        sequence.set(index + 1);
        Adapter::open(directory.path().join(format!("case-{index}.sqlite"))).unwrap()
    });
}

#[test]
fn disk_reopen_preserves_receipt_and_unsigned_cursor_order() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("table.sqlite");
    let table = TableId("table".into());
    let initial_cursor = 1_u64 << 63;
    let mut head = Head::new(0, 1);
    head.next_cursor = initial_cursor - 1;
    let context = Context {
        now_ms: 1,
        seed: [0; 32],
    };
    let request = |version| Request {
        key: ReceiptKey {
            principal: 1,
            request_id: RequestId(u128::from(version)),
        },
        digest: PayloadDigest([0; 32]),
        expected_version: version,
        expected_turn_token: 0,
        authority_epoch: 1,
        command: 1,
    };
    {
        let store = Adapter::open(&path).unwrap();
        store.create(&table, head).unwrap();
        assert!(matches!(
            execute(&store, &Counter, &table, &request(0), &context),
            Ok(Outcome::Committed(_))
        ));
        assert!(matches!(
            execute(&store, &Counter, &table, &request(1), &context),
            Ok(Outcome::Committed(_))
        ));
    }
    let reopened = Adapter::open(&path).unwrap();
    assert_eq!(reopened.head(&table).unwrap().version, 2);
    assert!(matches!(
        execute(&reopened, &Counter, &table, &request(0), &context),
        Ok(Outcome::Replayed(_))
    ));
    let Page::Events {
        events,
        next_cursor,
        more,
    } = reopened
        .events_after(&table, initial_cursor - 2, 2)
        .unwrap()
    else {
        panic!("expected retained events");
    };
    assert_eq!(
        events.iter().map(|event| event.cursor).collect::<Vec<_>>(),
        [initial_cursor - 1, initial_cursor]
    );
    assert_eq!(next_cursor, initial_cursor);
    assert!(!more);
}

#[test]
fn unknown_schema_is_refused_without_downgrade() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("future.sqlite");
    let connection = Connection::open(&path).unwrap();
    connection.pragma_update(None, "user_version", 3).unwrap();
    assert!(matches!(
        Adapter::open(&path),
        Err(StoreError::Unavailable(_))
    ));
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 3);
}

/// The v1 schema (#387): the events table without its `version` column.
const V1_SCHEMA: &str = "
CREATE TABLE heads (
    table_id TEXT PRIMARY KEY NOT NULL,
    version BLOB NOT NULL CHECK(length(version) = 8),
    next_cursor BLOB NOT NULL CHECK(length(next_cursor) = 8),
    oldest_retained BLOB NOT NULL CHECK(length(oldest_retained) = 8),
    authority_epoch BLOB NOT NULL CHECK(length(authority_epoch) = 8),
    state BLOB NOT NULL
) STRICT;
CREATE TABLE events (
    table_id TEXT NOT NULL REFERENCES heads(table_id),
    cursor BLOB NOT NULL CHECK(length(cursor) = 8),
    body BLOB NOT NULL,
    PRIMARY KEY (table_id, cursor)
) STRICT, WITHOUT ROWID;
CREATE TABLE receipts (
    table_id TEXT NOT NULL REFERENCES heads(table_id),
    principal BLOB NOT NULL,
    request_id BLOB NOT NULL CHECK(length(request_id) = 16),
    body BLOB NOT NULL,
    PRIMARY KEY (table_id, principal, request_id)
) STRICT, WITHOUT ROWID;
";

fn v1_receipt(first_cursor: u64, end_cursor: u64, committed_version: u64) -> StoredReceipt {
    StoredReceipt {
        digest: [0; 32],
        expected_version: committed_version - 1,
        expected_turn_token: 0,
        authority_epoch: 1,
        committed_version,
        first_cursor,
        end_cursor,
        committed_at_ms: 1,
    }
}

/// A v1 database migrates on open: events are stamped from their covering
/// receipts, and the schema version advances to 2.
#[test]
fn v1_database_migrates_event_versions_from_receipts() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("v1.sqlite");
    {
        let connection = Connection::open(&path).unwrap();
        connection.execute_batch(V1_SCHEMA).unwrap();
        connection
            .execute(
                "INSERT INTO heads (table_id, version, next_cursor, oldest_retained, authority_epoch, state) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    "table",
                    SqlU64(2),
                    SqlU64(3),
                    SqlU64(1),
                    SqlU64(1),
                    encode(&2_u64).unwrap(),
                ],
            )
            .unwrap();
        for (cursor, event) in [(1_u64, (1_u8, 5_u64)), (2, (1, 6))] {
            connection
                .execute(
                    "INSERT INTO events (table_id, cursor, body) VALUES (?1, ?2, ?3)",
                    params!["table", SqlU64(cursor), encode(&event).unwrap()],
                )
                .unwrap();
        }
        for (request_id, receipt) in [(1_u128, v1_receipt(1, 2, 1)), (2_u128, v1_receipt(2, 3, 2))]
        {
            connection
                .execute(
                    "INSERT INTO receipts (table_id, principal, request_id, body) VALUES (?1, ?2, ?3, ?4)",
                    params![
                        "table",
                        encode(&1_u8).unwrap(),
                        request_id.to_be_bytes().as_slice(),
                        encode(&receipt).unwrap(),
                    ],
                )
                .unwrap();
        }
        connection.pragma_update(None, "user_version", 1).unwrap();
    }
    let store = Adapter::open(&path).unwrap();
    let version: u32 = Connection::open(&path)
        .unwrap()
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 2);
    let Page::Events { events, .. } = store.events_after(&TableId("table".into()), 0, 10).unwrap()
    else {
        panic!("events");
    };
    assert_eq!(
        events
            .iter()
            .map(|event| (event.cursor, event.version))
            .collect::<Vec<_>>(),
        [(1, 1), (2, 2)],
    );
}

/// A v1 event with no covering receipt is corrupt: open refuses loudly
/// rather than serve a wrong version.
#[test]
fn v1_database_with_an_uncovered_event_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("v1-orphan.sqlite");
    {
        let connection = Connection::open(&path).unwrap();
        connection.execute_batch(V1_SCHEMA).unwrap();
        connection
            .execute(
                "INSERT INTO heads (table_id, version, next_cursor, oldest_retained, authority_epoch, state) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    "table",
                    SqlU64(1),
                    SqlU64(2),
                    SqlU64(1),
                    SqlU64(1),
                    encode(&5_u64).unwrap(),
                ],
            )
            .unwrap();
        connection
            .execute(
                "INSERT INTO events (table_id, cursor, body) VALUES (?1, ?2, ?3)",
                params!["table", SqlU64(1), encode(&(1_u8, 5_u64)).unwrap()],
            )
            .unwrap();
        connection.pragma_update(None, "user_version", 1).unwrap();
    }
    assert!(matches!(
        Adapter::open(&path),
        Err(StoreError::Unavailable(_))
    ));
}

#[test]
fn killed_writer_is_replayed_after_reopen() {
    use std::process::{Command, Stdio};
    use std::time::Instant;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("crash.sqlite");
    let signal = directory.path().join("committed");
    let table = TableId("crash-table".into());
    {
        let store = Adapter::open(&path).unwrap();
        store.create(&table, Head::new(0, 1)).unwrap();
    }

    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "tests::crash_writer_child"])
        .env("DEKKI_SQLITE_CRASH_TEST_DB", &path)
        .env("DEKKI_SQLITE_CRASH_TEST_SIGNAL", &signal)
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let stop = Instant::now() + Duration::from_secs(10);
    while !signal.is_file() && Instant::now() < stop {
        assert!(
            child.try_wait().unwrap().is_none(),
            "writer exited before commit"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let committed = signal.is_file();
    child.kill().unwrap();
    assert!(!child.wait().unwrap().success());
    assert!(
        committed,
        "writer did not signal commit before the deadline"
    );

    let store = Adapter::open(&path).unwrap();
    assert_eq!(store.head(&table).unwrap().version, 1);
    let outcome = execute(&store, &Counter, &table, &crash_request(), &crash_context()).unwrap();
    assert!(matches!(outcome, Outcome::Replayed(_)));
    assert_eq!(store.head(&table).unwrap().version, 1);
    assert!(matches!(
        store.events_after(&table, 0, 10).unwrap(),
        Page::Events { events, next_cursor: 1, more: false } if events.len() == 1
    ));
}

#[test]
#[ignore = "launched as a child by killed_writer_is_replayed_after_reopen"]
fn crash_writer_child() {
    let Some(path) = std::env::var_os("DEKKI_SQLITE_CRASH_TEST_DB") else {
        return;
    };
    let signal = std::env::var_os("DEKKI_SQLITE_CRASH_TEST_SIGNAL").unwrap();
    let table = TableId("crash-table".into());
    let store = Adapter::open(path).unwrap();
    let outcome = execute(&store, &Counter, &table, &crash_request(), &crash_context()).unwrap();
    assert!(matches!(outcome, Outcome::Committed(_)));
    std::fs::write(signal, b"committed").unwrap();
    // Keep the SQLite connection open until the parent kills this process.
    std::thread::sleep(Duration::from_secs(30));
    drop(store);
}

fn crash_request() -> Request<u8, u64> {
    Request {
        key: ReceiptKey {
            principal: 1,
            request_id: RequestId(42),
        },
        digest: PayloadDigest([42; 32]),
        expected_version: 0,
        expected_turn_token: 0,
        authority_epoch: 1,
        command: 3,
    }
}

fn crash_context() -> Context {
    Context {
        now_ms: 1,
        seed: [0; 32],
    }
}
