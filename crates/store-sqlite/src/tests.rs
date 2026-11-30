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
    connection.pragma_update(None, "user_version", 2).unwrap();
    assert!(matches!(
        Adapter::open(&path),
        Err(StoreError::Unavailable(_))
    ));
    let version: u32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 2);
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
