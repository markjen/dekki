//! The invite side of the store's secondary indexes (#60, #175,
//! `spec/StoreIndexes.tla` and `spec/InviteLimits.tla`).
//!
//! The caller commits these operations with the session head through
//! [`Store::commit_indexed`](dekki_store::Store::commit_indexed), so the
//! head, its events, its receipt and every index operation land together
//! or not at all. Two mechanisms share the rate-limit job:
//!
//! * the rolling [`FailureWindow`](crate::FailureWindow)s, encoded and
//!   persisted in the [`FAILURE_INDEX`] keyed index, carry the exact
//!   rolling-hour counts and the one-hour lockout deadlines;
//! * the [`IndexOp::Count`](dekki_store::IndexOp::Count) operations are
//!   the cross-table backstop: the store checks them against the live
//!   counters inside the commit, so a second guess drafted from a stale
//!   bucket is refused with [`StoreError::LimitExceeded`](dekki_store::StoreError::LimitExceeded)
//!   instead of pushing the window past its limit, and the caller retries
//!   on freshly loaded buckets.
//!
//! The code bucket is keyed by the code's HMAC tag under the current key
//! version, never by the code itself, so the store never holds a code in
//! the clear. Rotating the HMAC key therefore starts the code under a
//! fresh bucket, while the IP bucket is unaffected -- exactly the
//! `Rotate` step of `spec/InviteLimits.tla`.

use dekki_store::{IndexOp, TableId};

use crate::{
    CODE_FAILURE_LIMIT, FailureWindow, HOUR_MS, IP_FAILURE_LIMIT, IndexTag, InviteIndexTags,
};

/// The unique index holding one invite code's HMAC tags per table.
pub const INVITE_INDEX: &str = "invites";
/// The keyed index holding encoded rolling failure windows.
pub const FAILURE_INDEX: &str = "invite-failures";

/// The key for one HMAC tag: `v{version}:{lowercase hex}`.
#[must_use]
pub fn tag_key(tag: &IndexTag) -> String {
    let mut key = String::with_capacity(3 + 64);
    key.push('v');
    key.push_str(&tag.version.to_string());
    key.push(':');
    for byte in tag.tag {
        key.push_str(&format!("{byte:02x}"));
    }
    key
}

/// Reserve the code's tags for `owner`: the current tag, with the
/// previous tag as an alias, so a second table cannot hold the same code
/// under either key version during rotation.
#[must_use]
pub fn reserve_ops(tags: &InviteIndexTags, owner: &TableId) -> Vec<IndexOp> {
    vec![IndexOp::Reserve {
        index: INVITE_INDEX.to_owned(),
        key: tag_key(&tags.current),
        aliases: tags.previous.iter().map(tag_key).collect(),
        owner: owner.clone(),
    }]
}

/// Release both tags held by `owner`. Releasing a tag it does not hold is
/// a no-op in the store.
#[must_use]
pub fn release_ops(tags: &InviteIndexTags, owner: &TableId) -> Vec<IndexOp> {
    let mut ops = vec![IndexOp::Release {
        index: INVITE_INDEX.to_owned(),
        key: tag_key(&tags.current),
        owner: owner.clone(),
    }];
    if let Some(previous) = tags.previous {
        ops.push(IndexOp::Release {
            index: INVITE_INDEX.to_owned(),
            key: tag_key(&previous),
            owner: owner.clone(),
        });
    }
    ops
}

/// Move an invite from `old` tags to `new` tags in one commit: release the
/// old keys, then reserve the new ones. The store applies the operations
/// in order, so the release frees the old version's tag before the reserve
/// checks it as an alias.
#[must_use]
pub fn reindex_ops(old: &InviteIndexTags, new: &InviteIndexTags, owner: &TableId) -> Vec<IndexOp> {
    let mut ops = release_ops(old, owner);
    ops.extend(reserve_ops(new, owner));
    ops
}

/// The durable counter for failed guesses against one code, keyed by its
/// current HMAC tag. A new key version starts a fresh bucket.
#[must_use]
pub fn code_counter(tags: &InviteIndexTags) -> String {
    format!("guesses:code:{}", tag_key(&tags.current))
}

/// The durable counter for failed guesses from one client IP.
#[must_use]
pub fn ip_counter(client_ip: &str) -> String {
    format!("guesses:ip:{client_ip}")
}

/// The fixed hour window containing `now_ms`, for the `Count` backstop.
#[must_use]
pub const fn hour_window(now_ms: u64) -> u64 {
    now_ms / HOUR_MS
}

/// Count one failed guess in both buckets for this fixed hour window.
/// The store refuses the commit with `LimitExceeded` when either window
/// is already at its limit.
#[must_use]
pub fn count_ops(tags: &InviteIndexTags, client_ip: &str, now_ms: u64) -> Vec<IndexOp> {
    let window = hour_window(now_ms);
    vec![
        IndexOp::Count {
            counter: code_counter(tags),
            window,
            limit: CODE_FAILURE_LIMIT as u32,
        },
        IndexOp::Count {
            counter: ip_counter(client_ip),
            window,
            limit: IP_FAILURE_LIMIT as u32,
        },
    ]
}

/// The keyed-index key for a code bucket, under the code's current tag.
#[must_use]
pub fn code_bucket_key(tags: &InviteIndexTags) -> String {
    format!("code:{}", tag_key(&tags.current))
}

/// The keyed-index key for an IP bucket.
#[must_use]
pub fn ip_bucket_key(client_ip: &str) -> String {
    format!("ip:{client_ip}")
}

/// Persist both updated rolling windows in the keyed index, so the
/// rolling counts and lockout deadlines survive a restart.
#[must_use]
pub fn persist_ops(
    tags: &InviteIndexTags,
    code: &FailureWindow,
    client_ip: &str,
    ip: &FailureWindow,
) -> Vec<IndexOp> {
    vec![
        IndexOp::Put {
            index: FAILURE_INDEX.to_owned(),
            key: code_bucket_key(tags),
            value: code.encode(),
        },
        IndexOp::Put {
            index: FAILURE_INDEX.to_owned(),
            key: ip_bucket_key(client_ip),
            value: ip.encode(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{InviteCode, Kms, LocalKms};
    use dekki_store::{MemoryStore, Store, StoreError};
    use dekki_table::command::{Commit, Head, PayloadDigest, Receipt, ReceiptKey, RequestId};
    use zeroize::Zeroizing;

    fn kms() -> LocalKms {
        LocalKms::new(
            [(1, Zeroizing::new([1; 32])), (2, Zeroizing::new([2; 32]))],
            Zeroizing::new([3; 32]),
        )
        .unwrap()
    }

    fn tags(
        kms: &impl Kms,
        code: &InviteCode,
        current: u32,
        previous: Option<u32>,
    ) -> InviteIndexTags {
        InviteIndexTags::compute(kms, code, current, previous).unwrap()
    }

    fn table(id: &str) -> TableId {
        TableId(id.to_owned())
    }

    #[test]
    fn reserve_release_and_reindex_ops_carry_both_key_versions() {
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let first = tags(&kms, &code, 1, None);
        let rotated = tags(&kms, &code, 2, Some(1));
        let owner = table("table-a");

        let reserve = reserve_ops(&rotated, &owner);
        assert_eq!(reserve.len(), 1);
        assert_eq!(
            reserve[0],
            IndexOp::Reserve {
                index: INVITE_INDEX.to_owned(),
                key: tag_key(&rotated.current),
                aliases: vec![tag_key(&rotated.previous.unwrap())],
                owner: owner.clone(),
            }
        );
        assert_eq!(tag_key(&rotated.previous.unwrap()), tag_key(&first.current));

        assert_eq!(release_ops(&first, &owner).len(), 1);
        assert_eq!(release_ops(&rotated, &owner).len(), 2);

        let reindex = reindex_ops(&first, &rotated, &owner);
        assert_eq!(
            reindex,
            [
                IndexOp::Release {
                    index: INVITE_INDEX.to_owned(),
                    key: tag_key(&first.current),
                    owner: owner.clone(),
                },
                IndexOp::Reserve {
                    index: INVITE_INDEX.to_owned(),
                    key: tag_key(&rotated.current),
                    aliases: vec![tag_key(&first.current)],
                    owner: owner.clone(),
                },
            ]
        );
    }

    #[test]
    fn counter_and_bucket_names_never_carry_the_code() {
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let first = tags(&kms, &code, 1, None);
        let rotated = tags(&kms, &code, 2, Some(1));
        for name in [
            code_counter(&first),
            code_counter(&rotated),
            code_bucket_key(&first),
            code_bucket_key(&rotated),
            ip_counter("203.0.113.7"),
            ip_bucket_key("203.0.113.7"),
        ] {
            assert!(!name.contains("ABCD-EFGH"), "{name}");
            assert!(!name.contains("ABCDEFGH"), "{name}");
        }
        // Rotating the HMAC key starts a fresh code bucket; the IP bucket
        // is unaffected.
        assert_ne!(code_counter(&first), code_counter(&rotated));
        assert_ne!(code_bucket_key(&first), code_bucket_key(&rotated));
        assert_eq!(ip_counter("203.0.113.7"), "guesses:ip:203.0.113.7");
        assert_eq!(tag_key(&first.current).len(), 2 + 1 + 64);
        assert!(tag_key(&first.current).starts_with("v1:"));
    }

    #[test]
    fn count_ops_use_the_hour_window_and_both_limits() {
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let tags = tags(&kms, &code, 1, None);
        let ops = count_ops(&tags, "203.0.113.7", 90 * 60 * 1_000);
        assert_eq!(
            ops,
            [
                IndexOp::Count {
                    counter: code_counter(&tags),
                    window: 1,
                    limit: CODE_FAILURE_LIMIT as u32,
                },
                IndexOp::Count {
                    counter: ip_counter("203.0.113.7"),
                    window: 1,
                    limit: IP_FAILURE_LIMIT as u32,
                },
            ]
        );
        assert_eq!(hour_window(0), 0);
        assert_eq!(hour_window(HOUR_MS - 1), 0);
        assert_eq!(hour_window(HOUR_MS), 1);
    }

    #[test]
    fn persist_ops_round_trip_the_windows() {
        use crate::limits::record_failure;
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let tags = tags(&kms, &code, 1, None);
        let (mut code_window, mut ip_window) = (FailureWindow::default(), FailureWindow::default());
        assert_eq!(
            record_failure(&mut code_window, &mut ip_window, 5),
            crate::FailureOutcome::Counted
        );
        let ops = persist_ops(&tags, &code_window, "203.0.113.7", &ip_window);
        assert_eq!(ops.len(), 2);
        for (op, window) in ops.iter().zip([&code_window, &ip_window]) {
            let IndexOp::Put { index, value, .. } = op else {
                panic!("persist produces Put ops");
            };
            assert_eq!(index, FAILURE_INDEX);
            assert_eq!(FailureWindow::decode(value).as_ref(), Some(window));
        }
    }

    /// One commit against `store`, with a fresh receipt each time.
    fn commit(
        store: &MemoryStore<(), (), u8>,
        table: &TableId,
        version: u64,
        request: u128,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        let head = Head {
            state: (),
            version: version + 1,
            next_cursor: version + 2,
            authority_epoch: 0,
        };
        store.commit_indexed(
            table,
            version,
            &Commit {
                head,
                events: Vec::new(),
                receipt: Receipt {
                    key: ReceiptKey {
                        principal: 0,
                        request_id: RequestId(request),
                    },
                    digest: PayloadDigest([0; 32]),
                    expected_version: version,
                    expected_turn_token: 0,
                    authority_epoch: 0,
                    committed_version: version + 1,
                    first_cursor: version + 1,
                    end_cursor: version + 1,
                    committed_at_ms: 0,
                },
            },
            ops,
        )
    }

    #[test]
    fn rotation_keeps_codes_unique_across_both_key_versions() {
        let store = MemoryStore::default();
        let a = table("table-a");
        let b = table("table-b");
        for t in [&a, &b] {
            store.create(t, Head::new((), 0)).unwrap();
        }
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let first = tags(&kms, &code, 1, None);
        let rotated = tags(&kms, &code, 2, Some(1));

        // Table A holds the code under key version 1.
        commit(&store, &a, 0, 1, &reserve_ops(&first, &a)).unwrap();
        // Table B cannot take the same code under version 2: the alias
        // under version 1 is still held.
        assert_eq!(
            commit(&store, &b, 0, 2, &reserve_ops(&rotated, &b)),
            Err(StoreError::IndexConflict {
                index: INVITE_INDEX.to_owned(),
                key: tag_key(&first.current),
            })
        );
        assert_eq!(store.head(&b).unwrap().version, 0, "nothing was written");
        // A reindexes to version 2 in one commit.
        commit(&store, &a, 1, 3, &reindex_ops(&first, &rotated, &a)).unwrap();
        assert_eq!(
            store
                .index_owner(INVITE_INDEX, &tag_key(&first.current))
                .unwrap(),
            None
        );
        assert_eq!(
            store
                .index_owner(INVITE_INDEX, &tag_key(&rotated.current))
                .unwrap(),
            Some(a.clone())
        );
        // After the reindex, the old-version key still conflicts when
        // claimed with the new version as its alias.
        let back = tags(&kms, &code, 1, Some(2));
        assert!(matches!(
            commit(&store, &b, 0, 4, &reserve_ops(&back, &b)),
            Err(StoreError::IndexConflict { .. })
        ));
        // Releasing frees both versions.
        commit(&store, &a, 2, 5, &release_ops(&rotated, &a)).unwrap();
        commit(&store, &b, 0, 6, &reserve_ops(&rotated, &b)).unwrap();
        assert_eq!(
            store
                .index_owner(INVITE_INDEX, &tag_key(&rotated.current))
                .unwrap(),
            Some(b)
        );
    }

    #[test]
    fn counters_stop_at_the_limit_from_two_tables() {
        let store = MemoryStore::default();
        let a = table("table-a");
        let b = table("table-b");
        for t in [&a, &b] {
            store.create(t, Head::new((), 0)).unwrap();
        }
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let tags = tags(&kms, &code, 1, None);
        let ip = "203.0.113.7";
        for n in 0..CODE_FAILURE_LIMIT {
            commit(
                &store,
                &a,
                n as u64,
                100 + n as u128,
                &count_ops(&tags, ip, 0),
            )
            .unwrap();
        }
        assert_eq!(
            store.count(&code_counter(&tags), 0).unwrap(),
            CODE_FAILURE_LIMIT as u32
        );
        // The eleventh guess in the window is refused, from any table, and
        // writes nothing.
        assert_eq!(
            commit(&store, &b, 0, 200, &count_ops(&tags, ip, 0)),
            Err(StoreError::LimitExceeded {
                counter: code_counter(&tags),
            })
        );
        assert_eq!(store.head(&b).unwrap().version, 0);
        // A new window starts over.
        commit(&store, &b, 0, 201, &count_ops(&tags, ip, HOUR_MS)).unwrap();
    }
}
