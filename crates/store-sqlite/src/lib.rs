//! SQLite implementation of the table command store.

use std::marker::PhantomData;
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use dekki_store::{IndexOp, IndexPage, Page, Store, StoreError, TableId, clamp_limit, prefix_end};
use dekki_table::command::{Commit, Head, PayloadDigest, Receipt, ReceiptKey, Sequenced};
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSqlOutput, ValueRef};
use rusqlite::{Connection, OptionalExtension, ToSql, TransactionBehavior, params};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

const SCHEMA_VERSION: u32 = 2;

/// Stores serializable state, event and principal values. The principal
/// encoding must be canonical so its bytes remain a stable receipt key.
pub struct SqliteStore<S, E, P> {
    connection: Mutex<Connection>,
    types: PhantomData<(S, E, P)>,
    #[cfg(test)]
    faults: Mutex<std::collections::VecDeque<dekki_store::Fault>>,
}

impl<S, E, P> SqliteStore<S, E, P> {
    /// Open or create a database and apply pending schema migrations.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be opened or its schema is unsupported.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let mut connection = Connection::open(path).map_err(unavailable)?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(unavailable)?;
        let mode: String = connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
            .map_err(unavailable)?;
        if !mode.eq_ignore_ascii_case("wal") {
            return Err(StoreError::Unavailable("SQLite WAL is unavailable".into()));
        }
        connection
            .execute_batch("PRAGMA synchronous = FULL; PRAGMA foreign_keys = ON;")
            .map_err(unavailable)?;
        let migration = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let version: u32 = migration
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(unavailable)?;
        match version {
            0 => {
                migration
                    .execute_batch(include_str!("schema.sql"))
                    .map_err(unavailable)?;
                migration
                    .pragma_update(None, "user_version", SCHEMA_VERSION)
                    .map_err(unavailable)?;
            }
            1 => {
                migrate_events_to_v2(&migration)?;
                migration
                    .pragma_update(None, "user_version", SCHEMA_VERSION)
                    .map_err(unavailable)?;
            }
            SCHEMA_VERSION => {}
            _ => {
                return Err(StoreError::Unavailable(
                    "unsupported SQLite schema version".into(),
                ));
            }
        }
        migration.commit().map_err(unavailable)?;
        Ok(Self {
            connection: Mutex::new(connection),
            types: PhantomData,
            #[cfg(test)]
            faults: Mutex::default(),
        })
    }

    /// Remove hot events before a cursor without moving the retention
    /// boundary past the current head.
    ///
    /// # Errors
    ///
    /// The table is unknown or the database is unavailable.
    pub fn trim_before(&self, table: &TableId, requested: u64) -> Result<(), StoreError> {
        let mut connection = self.lock()?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let (next, oldest): (SqlU64, SqlU64) = tx
            .query_row(
                "SELECT next_cursor, oldest_retained FROM heads WHERE table_id = ?1",
                [&table.0],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(unavailable)?
            .ok_or(StoreError::NotFound)?;
        let boundary = SqlU64(requested.min(next.0).max(oldest.0));
        tx.execute(
            "DELETE FROM events WHERE table_id = ?1 AND cursor < ?2",
            params![table.0, boundary],
        )
        .map_err(unavailable)?;
        tx.execute(
            "UPDATE heads SET oldest_retained = ?2 WHERE table_id = ?1",
            params![table.0, boundary],
        )
        .map_err(unavailable)?;
        tx.commit().map_err(unavailable)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, StoreError> {
        self.connection
            .lock()
            .map_err(|_| StoreError::Unavailable("SQLite connection lock poisoned".into()))
    }
}

// Sort fixed-width unsigned integers lexicographically without truncating to
// SQLite's signed 64-bit INTEGER domain.
#[derive(Clone, Copy)]
struct SqlU64(u64);

impl ToSql for SqlU64 {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(self.0.to_be_bytes().to_vec().into())
    }
}

impl FromSql for SqlU64 {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        let bytes = value
            .as_blob()?
            .try_into()
            .map_err(|error| FromSqlError::Other(Box::new(error)))?;
        Ok(Self(u64::from_be_bytes(bytes)))
    }
}

#[derive(Deserialize, Serialize)]
struct StoredReceipt {
    digest: [u8; 32],
    expected_version: u64,
    expected_turn_token: u64,
    authority_epoch: u64,
    committed_version: u64,
    first_cursor: u64,
    end_cursor: u64,
    committed_at_ms: u64,
}

impl<P> From<&Receipt<P>> for StoredReceipt {
    fn from(receipt: &Receipt<P>) -> Self {
        Self {
            digest: receipt.digest.0,
            expected_version: receipt.expected_version,
            expected_turn_token: receipt.expected_turn_token,
            authority_epoch: receipt.authority_epoch,
            committed_version: receipt.committed_version,
            first_cursor: receipt.first_cursor,
            end_cursor: receipt.end_cursor,
            committed_at_ms: receipt.committed_at_ms,
        }
    }
}

impl StoredReceipt {
    fn with_key<P>(self, key: ReceiptKey<P>) -> Receipt<P> {
        Receipt {
            key,
            digest: PayloadDigest(self.digest),
            expected_version: self.expected_version,
            expected_turn_token: self.expected_turn_token,
            authority_epoch: self.authority_epoch,
            committed_version: self.committed_version,
            first_cursor: self.first_cursor,
            end_cursor: self.end_cursor,
            committed_at_ms: self.committed_at_ms,
        }
    }
}

fn unavailable(_: rusqlite::Error) -> StoreError {
    StoreError::Unavailable("SQLite operation failed".into())
}

/// Backfill the per-event commit version (#387) for a v1 database: add
/// the `version` column, then stamp every event from the receipt whose
/// cursor range covers it. Receipts are never deleted, so every committed
/// event has one; an event with no covering receipt means the log is
/// inconsistent, and opening refuses loudly rather than serve a wrong
/// version.
fn migrate_events_to_v2(tx: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    tx.execute_batch(
        "ALTER TABLE events ADD COLUMN version BLOB NOT NULL \
         DEFAULT x'0000000000000000' CHECK(length(version) = 8)",
    )
    .map_err(unavailable)?;
    let mut receipts = tx
        .prepare("SELECT table_id, body FROM receipts")
        .map_err(unavailable)?;
    let bodies: Vec<(String, Vec<u8>)> = receipts
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(unavailable)?
        .collect::<Result<_, _>>()
        .map_err(unavailable)?;
    for (table_id, body) in &bodies {
        let receipt: StoredReceipt = decode(body)?;
        tx.execute(
            "UPDATE events SET version = ?1 \
             WHERE table_id = ?2 AND cursor >= ?3 AND cursor < ?4",
            params![
                SqlU64(receipt.committed_version),
                table_id,
                SqlU64(receipt.first_cursor),
                SqlU64(receipt.end_cursor),
            ],
        )
        .map_err(unavailable)?;
    }
    // Version 0 is the migration default, never a real commit version:
    // a leftover 0 has no covering receipt.
    let uncovered: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM events WHERE version = ?1",
            [SqlU64(0)],
            |row| row.get(0),
        )
        .map_err(unavailable)?;
    if uncovered > 0 {
        return Err(StoreError::Unavailable(
            "SQLite event log predates per-event versions and its receipts are gone; delete the database to recreate it"
                .into(),
        ));
    }
    Ok(())
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>, StoreError> {
    serde_json::to_vec(value)
        .map_err(|_| StoreError::Unavailable("SQLite record encoding failed".into()))
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, StoreError> {
    serde_json::from_slice(bytes)
        .map_err(|_| StoreError::Unavailable("SQLite record decoding failed".into()))
}

fn apply_index_op(tx: &rusqlite::Transaction<'_>, op: &IndexOp) -> Result<(), StoreError> {
    match op {
        IndexOp::Reserve {
            index,
            key,
            aliases,
            owner,
        } => {
            for candidate in std::iter::once(key).chain(aliases) {
                let holder: Option<String> = tx
                    .query_row(
                        "SELECT owner FROM unique_indexes WHERE index_name = ?1 AND key = ?2",
                        params![index, candidate],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(unavailable)?;
                if holder.is_some_and(|existing| existing != owner.0) {
                    return Err(StoreError::IndexConflict {
                        index: index.clone(),
                        key: candidate.clone(),
                    });
                }
            }
            tx.execute(
                "INSERT INTO unique_indexes (index_name, key, owner) VALUES (?1, ?2, ?3)
                 ON CONFLICT(index_name, key) DO UPDATE SET owner = excluded.owner",
                params![index, key, owner.0],
            )
            .map_err(unavailable)?;
        }
        IndexOp::Release { index, key, owner } => {
            tx.execute(
                "DELETE FROM unique_indexes WHERE index_name = ?1 AND key = ?2 AND owner = ?3",
                params![index, key, owner.0],
            )
            .map_err(unavailable)?;
        }
        IndexOp::Count {
            counter,
            window,
            limit,
        } => {
            let raw: Option<i64> = tx
                .query_row(
                    "SELECT count FROM counters WHERE counter_name = ?1 AND window = ?2",
                    params![counter, SqlU64(*window)],
                    |row| row.get(0),
                )
                .optional()
                .map_err(unavailable)?;
            let current = match raw {
                None => 0u32,
                Some(n) => u32::try_from(n)
                    .map_err(|_| StoreError::Unavailable("corrupt counter".into()))?,
            };
            if current >= *limit {
                return Err(StoreError::LimitExceeded {
                    counter: counter.clone(),
                });
            }
            tx.execute(
                "INSERT INTO counters (counter_name, window, count) VALUES (?1, ?2, ?3)
                 ON CONFLICT(counter_name, window) DO UPDATE SET count = excluded.count",
                params![counter, SqlU64(*window), i64::from(current + 1)],
            )
            .map_err(unavailable)?;
        }
        IndexOp::Put { index, key, value } => {
            tx.execute(
                "INSERT INTO keyed_entries (index_name, key, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT(index_name, key) DO UPDATE SET value = excluded.value",
                params![index, key, value],
            )
            .map_err(unavailable)?;
        }
        IndexOp::Delete { index, key } => {
            tx.execute(
                "DELETE FROM keyed_entries WHERE index_name = ?1 AND key = ?2",
                params![index, key],
            )
            .map_err(unavailable)?;
        }
    }
    Ok(())
}

impl<S, E, P> Store<S, E, P> for SqliteStore<S, E, P>
where
    S: Serialize + DeserializeOwned,
    E: Serialize + DeserializeOwned,
    P: Serialize + Clone,
{
    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<S>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        let mut connection = self.lock()?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let changed = tx
            .execute(
                "INSERT INTO heads (table_id, version, next_cursor, oldest_retained, authority_epoch, state)
                 VALUES (?1, ?2, ?3, ?3, ?4, ?5) ON CONFLICT(table_id) DO NOTHING",
                params![table.0, SqlU64(head.version), SqlU64(head.next_cursor),
                        SqlU64(head.authority_epoch), encode(&head.state)?],
            )
            .map_err(unavailable)?;
        if changed == 0 {
            return Err(StoreError::AlreadyExists);
        }
        // A refused operation rolls the whole create back with it: the
        // table does not exist afterwards.
        for op in ops {
            apply_index_op(&tx, op)?;
        }
        tx.commit().map_err(unavailable)?;
        Ok(())
    }

    fn head(&self, table: &TableId) -> Result<Head<S>, StoreError> {
        let (version, next_cursor, authority_epoch, state): (SqlU64, SqlU64, SqlU64, Vec<u8>) =
            self.lock()?.query_row(
                "SELECT version, next_cursor, authority_epoch, state FROM heads WHERE table_id = ?1",
                [&table.0],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            ).optional().map_err(unavailable)?.ok_or(StoreError::NotFound)?;
        Ok(Head {
            state: decode(&state)?,
            version: version.0,
            next_cursor: next_cursor.0,
            authority_epoch: authority_epoch.0,
        })
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<P>,
    ) -> Result<Option<Receipt<P>>, StoreError> {
        let bytes: Option<Vec<u8>> = self.lock()?.query_row(
            "SELECT body FROM receipts WHERE table_id = ?1 AND principal = ?2 AND request_id = ?3",
            params![table.0, encode(&key.principal)?, key.request_id.0.to_be_bytes().as_slice()],
            |row| row.get(0),
        ).optional().map_err(unavailable)?;
        bytes
            .map(|body| decode::<StoredReceipt>(&body).map(|record| record.with_key(key.clone())))
            .transpose()
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<S, E, P>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        let mut connection = self.lock()?;
        let tx = connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(unavailable)?;
        let version: SqlU64 = tx
            .query_row(
                "SELECT version FROM heads WHERE table_id = ?1",
                [&table.0],
                |row| row.get(0),
            )
            .optional()
            .map_err(unavailable)?
            .ok_or(StoreError::NotFound)?;

        #[cfg(test)]
        let fault = self.faults.lock().unwrap().pop_front();
        #[cfg(test)]
        if let Some(fault) = fault {
            use dekki_store::Fault;
            match fault {
                Fault::BeforeCommit | Fault::AfterCommit => {}
                Fault::Contend => {
                    let advanced = version.0.checked_add(1).ok_or(StoreError::Conflict)?;
                    tx.execute(
                        "UPDATE heads SET version = ?2 WHERE table_id = ?1",
                        params![table.0, SqlU64(advanced)],
                    )
                    .map_err(unavailable)?;
                    tx.commit().map_err(unavailable)?;
                    return Err(StoreError::Conflict);
                }
            }
        }

        if version.0 != read_version {
            return Err(StoreError::Conflict);
        }
        for op in ops {
            apply_index_op(&tx, op)?;
        }
        tx.execute(
            "UPDATE heads SET version = ?2, next_cursor = ?3, authority_epoch = ?4, state = ?5 WHERE table_id = ?1",
            params![table.0, SqlU64(commit.head.version), SqlU64(commit.head.next_cursor),
                    SqlU64(commit.head.authority_epoch), encode(&commit.head.state)?],
        ).map_err(unavailable)?;
        for event in &commit.events {
            tx.execute(
                "INSERT INTO events (table_id, cursor, version, body) VALUES (?1, ?2, ?3, ?4)",
                params![
                    table.0,
                    SqlU64(event.cursor),
                    SqlU64(event.version),
                    encode(&event.event)?
                ],
            )
            .map_err(unavailable)?;
        }
        tx.execute(
            "INSERT INTO receipts (table_id, principal, request_id, body) VALUES (?1, ?2, ?3, ?4)",
            params![
                table.0,
                encode(&commit.receipt.key.principal)?,
                commit.receipt.key.request_id.0.to_be_bytes().as_slice(),
                encode(&StoredReceipt::from(&commit.receipt))?
            ],
        )
        .map_err(unavailable)?;
        #[cfg(test)]
        if fault == Some(dekki_store::Fault::BeforeCommit) {
            return Err(StoreError::Unavailable("injected before commit".into()));
        }
        tx.commit().map_err(unavailable)?;
        #[cfg(test)]
        if fault == Some(dekki_store::Fault::AfterCommit) {
            return Err(StoreError::Unavailable("injected after commit".into()));
        }
        Ok(())
    }

    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        self.lock()?
            .query_row(
                "SELECT owner FROM unique_indexes WHERE index_name = ?1 AND key = ?2",
                params![index, key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(unavailable)
            .map(|owner| owner.map(TableId))
    }

    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError> {
        let raw: Option<i64> = self
            .lock()?
            .query_row(
                "SELECT count FROM counters WHERE counter_name = ?1 AND window = ?2",
                params![counter, SqlU64(window)],
                |row| row.get(0),
            )
            .optional()
            .map_err(unavailable)?;
        match raw {
            None => Ok(0),
            Some(n) => {
                u32::try_from(n).map_err(|_| StoreError::Unavailable("corrupt counter".into()))
            }
        }
    }

    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.lock()?
            .query_row(
                "SELECT value FROM keyed_entries WHERE index_name = ?1 AND key = ?2",
                params![index, key],
                |row| row.get(0),
            )
            .optional()
            .map_err(unavailable)
    }

    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.lock()?
            .execute(
                "INSERT INTO keyed_entries (index_name, key, value) VALUES (?1, ?2, ?3)
                 ON CONFLICT(index_name, key) DO UPDATE SET value = excluded.value",
                params![index, key, value],
            )
            .map_err(unavailable)?;
        Ok(())
    }

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        self.lock()?
            .execute(
                "DELETE FROM keyed_entries WHERE index_name = ?1 AND key = ?2",
                params![index, key],
            )
            .map_err(unavailable)?;
        Ok(())
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        let limit = clamp_limit(Some(limit));
        let upper = prefix_end(prefix);
        // The lower bound is exclusive past a cursor, inclusive at the
        // prefix; the scan never goes below the prefix, so a cursor from
        // another scan cannot widen it. The upper bound is the prefix
        // successor, when one exists.
        let (comparison, lower) = match after {
            Some(after) => (">", after),
            None => (">=", prefix),
        };
        let sql = format!(
            "SELECT key, value FROM keyed_entries WHERE index_name = ?1 AND key >= ?5 \
             AND key {comparison} ?2 AND (?3 IS NULL OR key < ?3) ORDER BY key LIMIT ?4"
        );
        let connection = self.lock()?;
        let mut statement = connection.prepare_cached(&sql).map_err(unavailable)?;
        let mut rows = statement
            .query(params![index, lower, upper, i64::from(limit) + 1, prefix])
            .map_err(unavailable)?;
        let mut entries = Vec::new();
        while let Some(row) = rows.next().map_err(unavailable)? {
            let key: String = row.get(0).map_err(unavailable)?;
            let value: Vec<u8> = row.get(1).map_err(unavailable)?;
            entries.push((key, value));
        }
        let more = entries.len() > limit as usize;
        if more {
            entries.pop();
        }
        let next_after = if more {
            entries.last().map(|(key, _)| key.clone())
        } else {
            None
        };
        Ok(IndexPage {
            entries,
            next_after,
        })
    }

    fn events_after(&self, table: &TableId, after: u64, limit: u32) -> Result<Page<E>, StoreError> {
        let mut connection = self.lock()?;
        let tx = connection.transaction().map_err(unavailable)?;
        let oldest_retained: SqlU64 = tx
            .query_row(
                "SELECT oldest_retained FROM heads WHERE table_id = ?1",
                [&table.0],
                |row| row.get(0),
            )
            .optional()
            .map_err(unavailable)?
            .ok_or(StoreError::NotFound)?;
        if after.saturating_add(1) < oldest_retained.0 {
            return Ok(Page::Reset {
                oldest_retained: oldest_retained.0,
            });
        }
        let limit = clamp_limit(Some(limit));
        let mut query = tx.prepare_cached(
            "SELECT cursor, version, body FROM events WHERE table_id = ?1 AND cursor > ?2 ORDER BY cursor LIMIT ?3"
        ).map_err(unavailable)?;
        let mut rows = query
            .query(params![table.0, SqlU64(after), limit + 1])
            .map_err(unavailable)?;
        let mut events = Vec::new();
        while events.len() < limit as usize {
            let Some(row) = rows.next().map_err(unavailable)? else {
                break;
            };
            let cursor: SqlU64 = row.get(0).map_err(unavailable)?;
            let version: SqlU64 = row.get(1).map_err(unavailable)?;
            let bytes: Vec<u8> = row.get(2).map_err(unavailable)?;
            events.push(Sequenced {
                cursor: cursor.0,
                version: version.0,
                event: decode(&bytes)?,
            });
        }
        let more = rows.next().map_err(unavailable)?.is_some();
        let next_cursor = events.last().map_or(after, |event| event.cursor);
        Ok(Page::Events {
            events,
            next_cursor,
            more,
        })
    }
}

/// Name of this adapter crate.
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-store-sqlite"
}

#[cfg(test)]
mod tests;
