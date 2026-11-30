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
