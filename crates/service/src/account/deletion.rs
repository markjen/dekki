//! The `DeleteAccount` RPC and the cross-table retirement driver (#97,
//! `docs/privacy-data.md` §3–§5, `spec/PrivacyData.tla`).
//!
//! The driver retires one membership per table — at once on an idle
//! table, at settlement on a table with a hand in progress — and only
//! then deletes the account index entries and the Identity Platform user,
//! in that order. Each table-side retirement commits with the updated
//! deletion record in the same atomic step (`IndexOp::Put` on the
//! account index), so a retry or crash resumes from the committed
//! retirements instead of starting over, and no retry can retire twice:
//! the per-table retirement is one command-processor request under the
//! deletion's request ID, so a lost response replays its receipt.
//!
//! The Identity Platform user is deleted through [`IdentityDeleter`];
//! the real implementation is the Identity Toolkit admin client in
//! [`super::identity_deleter`], attached to the service with
//! [`Service::with_identity_deleter`] (the server binary attaches it
//! in identity-platform mode). It needs the `firebaseauth.users.delete`
//! permission on the runtime identity (#787, operator/IAM): until
//! that grant lands the admin call answers 403, the drive reports
//! `Unavailable` with the record standing at `Retired`, and the exact
//! retry re-attempts the identity step — never a faked `Complete`.
//! Without a deleter attached at all, a drive likewise retires tables
//! and reports `Retired`, and a later drive with a deleter completes
//! it. The `Complete` phase is reported by the drive that performed
//! the deletion; the stored record's terminal phase is `Retired`,
//! because the record is written with the last retirement, before
//! the identity deletion runs — a retry after the `Retired` commit
//! re-runs the idempotent Identity Platform delete, so nothing is
//! lost. A drive over no tables at all persists that same `Retired`
//! record with the store's standalone keyed-entry write before
//! deleting the identity, so status afterwards reports the deletion
//! instead of "no deletion ever requested".
//!
//! Enumeration landed with #279: the handler loads the account's
//! table list from the account table index (one entry per table,
//! maintained with the head) and drives; the driver takes the list
//! explicitly only for direct callers and tests.

use dekki_auth::{Principal, Verifier};
use dekki_proto::v1::{
    AccountDeletionPhase, AccountDeletionStatus, DeleteAccountRequest, DeleteAccountResponse,
    GetAccountDeletionStatusRequest, GetAccountDeletionStatusResponse,
};
use dekki_store::{IndexOp, MAX_PAGE_LIMIT, Outcome, Store, StoreError, TableId, execute_indexed};
use dekki_table::{
    account::delete::{DeletionPhase, DeletionRecord, plan_delete},
    command::{CommandError, PayloadDigest, ReceiptKey, Request, RequestId},
    lifecycle::{MemberState, Phase},
};
use sha2::{Digest, Sha256};

use crate::{
    Service, ServiceError,
    accounts::{account_key, account_key_prefix},
    machine::{SessionState, TableCommand, TableEvent},
    safety::blocks::clear_blocks,
    service::{new_context, now_ms, parse_request_id},
};

/// The keyed index holding per-user account records: the deletion
/// record, and one membership entry per table (maintained with the head
/// since #279).
pub const ACCOUNT_INDEX: &str = "accounts";

/// The keyed-index key for one principal's deletion record.
#[must_use]
pub fn deletion_key(principal: &Principal) -> String {
    format!("deletion:{}:{}", principal.issuer, principal.subject)
}

/// Deletes an Identity Platform user, after the table-side retirement
/// commits. Implementations must treat deleting an already-deleted user
/// as success, so a retry after a crash is safe.
pub trait IdentityDeleter {
    /// Delete the user with this subject.
    ///
    /// # Errors
    ///
    /// [`IdentityDeleteError::NotFound`] when the user is already gone
    /// (treated as success by the driver), or
    /// [`IdentityDeleteError::Unavailable`] when the outcome is unknown
    /// and the caller must retry.
    fn delete_user(&self, subject: &str) -> Result<(), IdentityDeleteError>;
}

/// Why an Identity Platform deletion failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum IdentityDeleteError {
    /// The user is already deleted.
    #[error("identity user not found")]
    NotFound,
    /// The admin call failed with an unknown outcome.
    #[error("identity service unavailable: {0}")]
    Unavailable(String),
}

/// What one drive of the deletion did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveOutcome {
    /// Tables whose retirement has committed.
    pub retired: Vec<TableId>,
    /// Tables still waiting for a hand to settle. A later drive (or
    /// the settlement path, once game flow lands the `EndHand` arm)
    /// retries them under the same request ID.
    pub pending: Vec<TableId>,
    /// Whether the Identity Platform user was deleted in this drive.
    pub identity_deleted: bool,
}

/// Whether one table still holds the principal's membership.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TableRetire {
    Retired,
    Pending,
}

/// Whether this head still holds the principal's live membership:
/// retired members, never-members and archived owned tables count as
/// retired; a member Away for the rest of a hand is pending.
fn table_retired(state: &SessionState, principal: &Principal) -> bool {
    let Some(member) = state.membership.member_for(principal) else {
        return true;
    };
    match state.membership.state(member) {
        Some(MemberState::Retired) | None => true,
        Some(MemberState::Leaving) => false,
        Some(MemberState::Active) => {
            state.lifecycle().owner() == member && state.lifecycle().phase() == Phase::Archived
        }
    }
}

impl<St, V> Service<St, V>
where
    St: Store<SessionState, TableEvent, Principal>,
    V: Verifier,
{
    /// Delete the authenticated principal's account.
    ///
    /// A first request loads the account's table list from the account
    /// table index (#279) and drives [`Self::drive_deletion`]: each
    /// table retires through the command processor under the deletion's
    /// request ID, and the Identity Platform user is deleted only after
    /// every retirement commits — when a deleter is attached to the
    /// service ([`Service::with_identity_deleter`]). Without one the
    /// drive still retires tables and reports `Retired`; the identity
    /// step stays pending for a later drive. An exact retry re-drives
    /// instead of retiring twice: a `Pending` record resumes its
    /// retirements (a hand that settled since completes), and a
    /// `Retired` record re-runs the idempotent identity delete, so a
    /// drive that stopped at `Retired` — no deleter attached yet, or
    /// the admin call refused (#787) — completes on the retry once a
    /// deleter can delete. A different request ID while a deletion is
    /// recorded is refused.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a malformed request ID, a
    /// guest principal (guests clear their data on the device,
    /// privacy-data.md §5), or a corrupt deletion record;
    /// [`ServiceError::Unavailable`] when the store fails.
    pub fn delete_account(
        &self,
        principal: &Principal,
        request: &DeleteAccountRequest,
    ) -> Result<DeleteAccountResponse, ServiceError> {
        if principal.is_guest() {
            return Err(ServiceError::InvalidArgument(
                "guests clear their data on the device instead of deleting an account".to_owned(),
            ));
        }
        let _request_id = parse_request_id(&request.request_id)?;
        // The table list for this drive: the account index scan, plus
        // — on an exact retry — the tables the recorded deletion
        // already retired. Their index entries were deleted with the
        // last retirement, so the scan alone would list nothing and
        // the re-drive would lose the retired count; the union keeps
        // the record's totals intact while the driver skips tables
        // already retired.
        let mut tables = self.tables_for_principal(principal)?;
        if let Some(record) = self.load_deletion_record(principal)? {
            // The retry is exact: a different request ID while a
            // deletion is recorded is refused, exactly as
            // `drive_deletion` refuses a second request while one
            // pends — replaying the old status for a new request
            // would hide that a deletion is already in progress.
            if record.request_id != request.request_id {
                return Err(ServiceError::InvalidArgument(
                    "another account deletion is already in progress".to_owned(),
                ));
            }
            // A drive that crashed after the last retirement
            // committed but before clearing the block list (#71) is
            // finished by the re-drive below (`finish_deletion`
            // clears idempotently) — except a stored `Complete`
            // record, which the driver answers without driving, so
            // clear here for that phase.
            if record.phase == DeletionPhase::Complete {
                clear_blocks(self.store(), principal, now_ms())?;
                self.invalidate_block_view_cache(principal);
            }
            for id in &record.retired_tables {
                let table = TableId(id.clone());
                if !tables.contains(&table) {
                    tables.push(table);
                }
            }
        }
        // First request and exact retry alike drive: the driver
        // resumes from the committed retirements, never retires
        // twice, and re-runs the idempotent identity delete once
        // every retirement stands — so a `Retired` record whose
        // identity step was refused (#787) or had no deleter attached
        // completes here, and a `Pending` record whose hand settled
        // since completes too.
        let outcome = self.drive_deletion(
            principal,
            &request.request_id,
            &tables,
            self.identity_deleter(),
        )?;
        // `Complete` is reported by the drive that performed the
        // identity deletion; the stored record's terminal phase is
        // `Retired`, so status reads keep reporting `Retired`.
        let status = AccountDeletionStatus {
            request_id: request.request_id.clone(),
            phase: if outcome.identity_deleted {
                AccountDeletionPhase::Complete as i32
            } else if outcome.pending.is_empty() {
                AccountDeletionPhase::Retired as i32
            } else {
                AccountDeletionPhase::Pending as i32
            },
            retired_tables: u32::try_from(outcome.retired.len()).unwrap_or(u32::MAX),
            pending_tables: u32::try_from(outcome.pending.len()).unwrap_or(u32::MAX),
        };
        Ok(DeleteAccountResponse {
            status: Some(status),
        })
    }

    /// The account's tables, from the account table index (#279): one
    /// entry per table under the principal's prefix, paged to the end.
    /// The scan is a point-in-time read; the driver verifies each entry
    /// against its table's head, so a stale entry cannot retire the
    /// wrong membership — and a table the scan missed (joined after the
    /// scan) is not part of this deletion.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Unavailable`] when the store fails.
    pub(crate) fn tables_for_principal(
        &self,
        principal: &Principal,
    ) -> Result<Vec<TableId>, ServiceError> {
        let prefix = account_key_prefix(principal);
        let mut tables = Vec::new();
        let mut after: Option<String> = None;
        loop {
            let page = self.store().list_entries(
                ACCOUNT_INDEX,
                &prefix,
                after.as_deref(),
                MAX_PAGE_LIMIT,
            )?;
            for (key, _) in &page.entries {
                let Some(table) = key.strip_prefix(&prefix) else {
                    // The scan is prefix-scoped, so every key carries
                    // it; a key without it would be a store bug, and
                    // skipping it is safer than failing the deletion.
                    continue;
                };
                if table.is_empty() {
                    continue;
                }
                tables.push(TableId(table.to_owned()));
            }
            match page.next_after {
                Some(next) => after = Some(next),
                None => break,
            }
        }
        Ok(tables)
    }

    /// The recorded deletion status for the authenticated principal, or
    /// an empty status when no deletion was ever requested.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a corrupt deletion record,
    /// or [`ServiceError::Unavailable`] when the store fails.
    pub fn get_account_deletion_status(
        &self,
        principal: &Principal,
        _request: &GetAccountDeletionStatusRequest,
    ) -> Result<GetAccountDeletionStatusResponse, ServiceError> {
        let status = self
            .load_deletion_record(principal)?
            .map_or_else(AccountDeletionStatus::default, |record| {
                status_from_record(&record)
            });
        Ok(GetAccountDeletionStatusResponse {
            status: Some(status),
        })
    }

    /// Drive one account deletion over an explicit table list: called by
    /// the `DeleteAccount` handler with the list from the account table
    /// index (#279), or directly with an explicit list.
    ///
    /// Each table retires through the command processor under the
    /// deletion's request ID, with the updated deletion record riding
    /// on the same commit; the account index entries are deleted and the
    /// record flips to `Retired` on the commit that retires the last
    /// table; the Identity Platform user is deleted only after that,
    /// when a deleter is attached (`None` leaves the identity step
    /// pending and reports `Retired`).
    /// A retirement that completes by settlement instead — the hand
    /// settled after the last drive, so `EndHand` retired the member —
    /// is observed on the next drive, which persists the updated record
    /// before the identity deletion runs (#293).
    /// A retry with the same request ID resumes from the committed
    /// retirements and never retires twice.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a malformed request ID, a
    /// guest principal, a second deletion while one is in progress, or
    /// a refusal the driver cannot resolve by re-reading the head;
    /// [`ServiceError::Unavailable`] when the store or the identity
    /// service fails with an unknown outcome.
    pub fn drive_deletion(
        &self,
        principal: &Principal,
        request_id: &str,
        tables: &[TableId],
        deleter: Option<&dyn IdentityDeleter>,
    ) -> Result<DriveOutcome, ServiceError> {
        if principal.is_guest() {
            return Err(ServiceError::InvalidArgument(
                "guests clear their data on the device instead of deleting an account".to_owned(),
            ));
        }
        let request_id_value = parse_request_id(request_id)?;
        let total = u32::try_from(tables.len()).map_err(|_| {
            ServiceError::InvalidArgument("too many tables in one deletion".to_owned())
        })?;
        let mut record = match self.load_deletion_record(principal)? {
            Some(record) => {
                if record.request_id != request_id {
                    return Err(ServiceError::InvalidArgument(
                        "another account deletion is already in progress".to_owned(),
                    ));
                }
                record
            }
            None => DeletionRecord::pending(request_id.to_owned(), total),
        };
        // The record as loaded, before this drive updates it: a
        // retirement the drive only observes — one that completed
        // outside the driver, because the hand settled (EndHand) after
        // the last drive — has no table commit for the updated record
        // to ride on, so the drive persists it directly below.
        let stored = record.clone();
        if record.phase == DeletionPhase::Complete {
            return Ok(DriveOutcome {
                retired: tables.to_vec(),
                pending: Vec::new(),
                identity_deleted: true,
            });
        }
        record.total_tables = total;
        // No tables at all: there is nothing to retire, so the only
        // remaining step is the credentials. There is no table commit
        // for the record to ride on, so persist it directly first:
        // the retirements are vacuously complete, so the stored
        // terminal phase is `Retired`, matching the last table's
        // commit in the non-empty drive. A retry after this write
        // re-runs the idempotent identity delete, so nothing is lost —
        // and status afterwards reports this deletion instead of "no
        // deletion ever requested".
        if tables.is_empty() {
            record.phase = DeletionPhase::Retired;
            self.save_deletion_record(principal, &record)?;
            return self.finish_deletion(principal, &record, Vec::new(), deleter);
        }
        let mut retired: Vec<TableId> = record
            .retired_tables
            .iter()
            .map(|id| TableId(id.clone()))
            .collect();
        let mut pending: Vec<TableId> = Vec::new();
        for table in tables {
            if retired.contains(table) {
                continue;
            }
            match self.retire_table(
                principal,
                request_id_value,
                request_id,
                table,
                &record,
                &retired,
                tables.len(),
            )? {
                TableRetire::Retired => retired.push(table.clone()),
                TableRetire::Pending => pending.push(table.clone()),
            }
            record.retired_tables = retired.iter().map(|t| t.0.clone()).collect();
        }
        // A retirement this drive only observed — the hand settled
        // after the last drive, so EndHand retired the member instead of
        // this driver — has no table commit for the updated record to
        // ride on. The retirement is already durable, so persist the
        // record before the identity deletion runs; otherwise the stored
        // record would keep reporting the table pending after its
        // retirement committed (#293). The standalone write mirrors the
        // no-tables drive, which likewise has no table commit to ride
        // on. When every retirement went through this drive's own
        // commits the same bytes were already persisted by those
        // commits, so this write is a redundant but idempotent rewrite.
        record.phase = if retired.len() == tables.len() {
            DeletionPhase::Retired
        } else {
            DeletionPhase::Pending
        };
        if record != stored {
            self.save_deletion_record(principal, &record)?;
        }
        self.finish_deletion(principal, &record, pending, deleter)
    }

    /// The final steps once every table is retired or pending: delete
    /// the per-table account index entries and the Identity Platform
    /// user when nothing pends (the user only when a deleter is
    /// attached), and report the outcome. Without a deleter the drive
    /// reports `Retired` with the identity step pending, never a faked
    /// `Complete`. The entries normally go on the last table's commit
    /// (see [`Self::retire_table`]); deleting them here as well covers
    /// a drive whose retirements were all only observed — already
    /// retired, settled at `EndHand`, table gone — where no commit
    /// exists to carry the deletes. It runs only once every retirement
    /// stands and the record is persisted, and each delete is
    /// idempotent, so a crash here leaves the exact retry able to
    /// re-drive from the record's retired list and finish the job.
    fn finish_deletion(
        &self,
        principal: &Principal,
        record: &DeletionRecord,
        pending: Vec<TableId>,
        deleter: Option<&dyn IdentityDeleter>,
    ) -> Result<DriveOutcome, ServiceError> {
        if !pending.is_empty() {
            return Ok(DriveOutcome {
                retired: record
                    .retired_tables
                    .iter()
                    .map(|id| TableId(id.clone()))
                    .collect(),
                pending,
                identity_deleted: false,
            });
        }
        // Every membership has retired: the per-table account index
        // entries go now, before the identity step (#70: index entry
        // and credentials deleted after the table-side retirement
        // commits, in that order). The last retirement's commit
        // already deleted them when this drive committed it; this
        // standalone pass is what removes them when the retirements
        // were only observed. Idempotent per entry, so the exact
        // retry after a crash or a refused identity delete (#787)
        // simply deletes again.
        for id in &record.retired_tables {
            self.store()
                .delete_entry(ACCOUNT_INDEX, &account_key(principal, &TableId(id.clone())))?;
        }
        // The account's own block list
        // goes with it (#71, `spec/Membership.tla` `CompleteDelete`
        // clears `blocked[p]`). Entries naming this principal in
        // other principals' lists are inert and left alone. Clearing
        // is idempotent, so a retry after a crash here — including
        // the `delete_account` replay of a `Retired` record — simply
        // clears again.
        clear_blocks(self.store(), principal, now_ms())?;
        self.invalidate_block_view_cache(principal);
        let Some(deleter) = deleter else {
            // No Identity Platform deleter is attached yet: the
            // retirements stand, the record stays `Retired`, and the
            // identity step waits for a later drive with a deleter.
            return Ok(DriveOutcome {
                retired: record
                    .retired_tables
                    .iter()
                    .map(|id| TableId(id.clone()))
                    .collect(),
                pending: Vec::new(),
                identity_deleted: false,
            });
        };
        match deleter.delete_user(&principal.subject) {
            Ok(()) | Err(IdentityDeleteError::NotFound) => Ok(DriveOutcome {
                retired: record
                    .retired_tables
                    .iter()
                    .map(|id| TableId(id.clone()))
                    .collect(),
                pending: Vec::new(),
                identity_deleted: true,
            }),
            Err(IdentityDeleteError::Unavailable(message)) => {
                Err(ServiceError::Unavailable(message))
            }
        }
    }

    /// Retire the principal's membership on one table, or record that
    /// it waits for a hand to settle. The updated deletion record
    /// rides on the same commit; when this is the last unretired
    /// table, the commit also deletes every per-table account index
    /// entry for this deletion and flips the record to `Retired`.
    #[allow(clippy::too_many_arguments)]
    fn retire_table(
        &self,
        principal: &Principal,
        request_id: RequestId,
        request_id_raw: &str,
        table: &TableId,
        record: &DeletionRecord,
        prior_retired: &[TableId],
        total_tables: usize,
    ) -> Result<TableRetire, ServiceError> {
        // Up to three attempts: a contended head re-reads and retries
        // with the fresh version.
        for _ in 0..3 {
            let head = match self.store().head(table) {
                Ok(head) => head,
                // The table is gone: nothing of the account's stands on it.
                Err(StoreError::NotFound) => return Ok(TableRetire::Retired),
                Err(error) => return Err(error.into()),
            };
            let state = &head.state;
            let Some(member) = state.membership.member_for(principal) else {
                return Ok(TableRetire::Retired);
            };
            match state.membership.state(member) {
                Some(MemberState::Retired) | None => return Ok(TableRetire::Retired),
                Some(MemberState::Leaving) => return Ok(TableRetire::Pending),
                Some(MemberState::Active) => {}
            }
            let lifecycle = state.lifecycle();
            let owns_table = lifecycle.owner() == member;
            let archived = lifecycle.phase() == Phase::Archived;
            let playing = lifecycle.phase() == Phase::Playing;
            let seated = state
                .seating
                .as_ref()
                .is_some_and(|seating| seating.seats().contains(&Some(member)));
            let command = match plan_delete(true, owns_table, archived, playing, seated) {
                dekki_table::account::delete::DeletePlan::OwnerMustArchive => TableCommand::Archive,
                dekki_table::account::delete::DeletePlan::CompleteNow
                | dekki_table::account::delete::DeletePlan::WaitForSettlement => {
                    TableCommand::RequestDelete
                }
                dekki_table::account::delete::DeletePlan::NoMembership => {
                    return Ok(TableRetire::Retired);
                }
            };
            let digest = PayloadDigest(
                Sha256::digest(
                    format!("dekki:delete-account:v1|{request_id_raw}|{}", table.0).into_bytes(),
                )
                .into(),
            );
            let store_request = Request {
                key: ReceiptKey {
                    principal: principal.clone(),
                    request_id,
                },
                digest,
                expected_version: head.version,
                expected_turn_token: 0,
                authority_epoch: head.authority_epoch,
                command,
            };
            let record_base = record.clone();
            let prior: Vec<String> = prior_retired.iter().map(|t| t.0.clone()).collect();
            let table_id = table.0.clone();
            let ops = move |commit: &dekki_table::command::Commit<
                SessionState,
                TableEvent,
                Principal,
            >| {
                let mut retired_tables = prior.clone();
                if table_retired(&commit.head.state, principal) {
                    retired_tables.push(table_id.clone());
                }
                let complete = retired_tables.len() == total_tables;
                let mut next = record_base.clone();
                next.retired_tables = retired_tables;
                next.phase = if complete {
                    DeletionPhase::Retired
                } else {
                    DeletionPhase::Pending
                };
                let mut ops = vec![IndexOp::Put {
                    index: ACCOUNT_INDEX.to_owned(),
                    key: deletion_key(principal),
                    value: next.encode(),
                }];
                if complete {
                    // The account itself is deleted here: every
                    // per-table account index entry goes with the last
                    // retirement, atomically with it (#70, #279). The
                    // entries are what the handler's scan lists, so a
                    // crash before this commit leaves them intact for
                    // a retry to find; a crash after it cannot leave
                    // tables pointing at a deleted account.
                    for id in &next.retired_tables {
                        ops.push(IndexOp::Delete {
                            index: ACCOUNT_INDEX.to_owned(),
                            key: account_key(principal, &TableId(id.clone())),
                        });
                    }
                }
                ops
            };
            let outcome = execute_indexed(
                self.store(),
                self.machine(),
                table,
                &store_request,
                &new_context(),
                ops,
            )?;
            match outcome {
                Outcome::Committed(commit) => {
                    return Ok(if table_retired(&commit.head.state, principal) {
                        TableRetire::Retired
                    } else {
                        TableRetire::Pending
                    });
                }
                Outcome::Replayed(_) => {
                    // Another drive committed this retirement; the head
                    // says whether it retired or still pends.
                    let head = self.store().head(table)?;
                    return Ok(if table_retired(&head.state, principal) {
                        TableRetire::Retired
                    } else {
                        TableRetire::Pending
                    });
                }
                Outcome::Refused(CommandError::StaleVersion { .. }) => {
                    // The head moved under us; re-read and retry.
                    continue;
                }
                Outcome::Refused(CommandError::RequestReused) => {
                    // A receipt exists under a different version: the
                    // head is the truth now.
                    let head = self.store().head(table)?;
                    return Ok(if table_retired(&head.state, principal) {
                        TableRetire::Retired
                    } else {
                        TableRetire::Pending
                    });
                }
                Outcome::Refused(error) => return Err(ServiceError::Refused(error)),
            }
        }
        Err(ServiceError::Unavailable(
            "too much contention retiring a table; retry the exact request".to_owned(),
        ))
    }

    /// Persist one principal's deletion record as a standalone keyed
    /// entry: the empty-tables drive has no table commit for the
    /// record to ride on.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Unavailable`] when the store fails.
    fn save_deletion_record(
        &self,
        principal: &Principal,
        record: &DeletionRecord,
    ) -> Result<(), ServiceError> {
        self.store()
            .put_entry(ACCOUNT_INDEX, &deletion_key(principal), &record.encode())?;
        Ok(())
    }

    /// The stored deletion record for one principal, if any.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a corrupt record, or
    /// [`ServiceError::Unavailable`] when the store fails.
    fn load_deletion_record(
        &self,
        principal: &Principal,
    ) -> Result<Option<DeletionRecord>, ServiceError> {
        match self
            .store()
            .entry(ACCOUNT_INDEX, &deletion_key(principal))?
        {
            Some(bytes) => DeletionRecord::decode(&bytes).map_or_else(
                || {
                    Err(ServiceError::InvalidArgument(
                        "the stored account-deletion record is corrupt".to_owned(),
                    ))
                },
                |record| Ok(Some(record)),
            ),
            None => Ok(None),
        }
    }

    /// Whether `principal`'s account deletion has completed its
    /// table-side retirement (`Retired` or `Complete`): the account
    /// is deleted for policy purposes even while the identity step
    /// is still pending. Member blocking reads this (#71): a deleted
    /// account keeps no block list and cannot block or unblock
    /// (`spec/Membership.tla` `Block` / `Unblock`).
    ///
    /// # Errors
    ///
    /// As [`Self::load_deletion_record`].
    pub(crate) fn account_deleted(&self, principal: &Principal) -> Result<bool, ServiceError> {
        Ok(self.load_deletion_record(principal)?.is_some_and(|record| {
            matches!(
                record.phase,
                DeletionPhase::Retired | DeletionPhase::Complete
            )
        }))
    }
}

/// Map a stored deletion record onto the wire status.
fn status_from_record(record: &DeletionRecord) -> AccountDeletionStatus {
    let phase = match record.phase {
        DeletionPhase::Pending => AccountDeletionPhase::Pending,
        DeletionPhase::Retired => AccountDeletionPhase::Retired,
        DeletionPhase::Complete => AccountDeletionPhase::Complete,
    };
    AccountDeletionStatus {
        request_id: record.request_id.clone(),
        phase: phase as i32,
        retired_tables: u32::try_from(record.retired_tables.len()).unwrap_or(u32::MAX),
        pending_tables: record
            .total_tables
            .saturating_sub(u32::try_from(record.retired_tables.len()).unwrap_or(u32::MAX)),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use dekki_auth::PrincipalKind;
    use dekki_proto::v1::{CreateSessionRequest, Game as ProtoGame, GameRules};
    use dekki_store::{MemoryStore, execute, execute_indexed};
    use dekki_table::{
        command::{Context, PayloadDigest, ReceiptKey, Request, RequestId},
        lifecycle::MemberId,
    };

    use super::*;
    use crate::{
        accounts::{AccountMembership, put_op},
        machine::{TableCommand, TableMachine},
    };

    const REQUEST_ID: &str = "123e4567-e89b-12d3-a456-426614174000";

    type TestService =
        Service<MemoryStore<SessionState, TableEvent, Principal>, dekki_auth::TestVerifier>;

    fn principal(subject: &str) -> Principal {
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind: PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        }
    }

    fn guest_principal(subject: &str) -> Principal {
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind: PrincipalKind::Guest,
        }
    }

    fn service() -> TestService {
        Service::new(MemoryStore::default(), dekki_auth::TestVerifier)
    }

    /// A service with a recording Identity Platform deleter attached,
    /// plus the recorder so tests can assert on the deletions.
    fn service_with_deleter() -> (TestService, Arc<RecordingDeleter>) {
        let deleter = Arc::new(RecordingDeleter::default());
        let service = Service::new(MemoryStore::default(), dekki_auth::TestVerifier)
            .with_identity_deleter(Arc::clone(&deleter) as Arc<dyn IdentityDeleter + Send + Sync>);
        (service, deleter)
    }

    fn ctx() -> Context {
        Context {
            now_ms: 1_000,
            seed: [7; 32],
        }
    }

    /// Run one machine command against the store, as `apply_command` does.
    fn execute_command(
        service: &TestService,
        table: &TableId,
        who: &Principal,
        command: TableCommand,
        request_number: u128,
    ) {
        let head = service.store().head(table).expect("the table exists");
        let request = Request {
            key: ReceiptKey {
                principal: who.clone(),
                request_id: RequestId(request_number),
            },
            digest: PayloadDigest([request_number as u8; 32]),
            expected_version: head.version,
            expected_turn_token: 0,
            authority_epoch: 0,
            command,
        };
        let outcome = execute(
            service.store(),
            &TableMachine::default(),
            table,
            &request,
            &ctx(),
        )
        .expect("the store answers");
        assert!(
            matches!(outcome, dekki_store::Outcome::Committed(_)),
            "command commits: {outcome:?}"
        );
    }

    /// Join `member` to `table` through `execute_indexed` with the same
    /// account-entry Put the service derives for Join (JoinSession is
    /// not wired in the service yet, so tests seed it this way): the
    /// raw `execute_command` path writes no index entry, so a table
    /// joined that way is invisible to the handler's scan.
    fn join_table(
        service: &TestService,
        table: &TableId,
        member: &Principal,
        display_name: &str,
        request_number: u128,
    ) {
        let head = service.store().head(table).expect("the table exists");
        let request = Request {
            key: ReceiptKey {
                principal: member.clone(),
                request_id: RequestId(request_number),
            },
            digest: PayloadDigest([request_number as u8; 32]),
            expected_version: head.version,
            expected_turn_token: 0,
            authority_epoch: 0,
            command: TableCommand::Join {
                invite_epoch: 1,
                display_name: display_name.to_owned(),
            },
        };
        let outcome = execute_indexed(
            service.store(),
            &TableMachine::default(),
            table,
            &request,
            &ctx(),
            |_| vec![put_op(member, table, AccountMembership::Member)],
        )
        .expect("the store answers");
        assert!(
            matches!(outcome, dekki_store::Outcome::Committed(_)),
            "join commits: {outcome:?}"
        );
    }

    fn holdem_rules() -> GameRules {
        GameRules {
            game: ProtoGame::TexasHoldEm as i32,
            rules_version: "1".to_owned(),
            settings: None,
        }
    }

    fn create_table(service: &TestService, owner: &Principal, request_id: &str) -> TableId {
        let created = service
            .create_session(
                owner,
                &CreateSessionRequest {
                    request_id: request_id.to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        TableId(created.session.expect("view").session_id)
    }

    /// A fake identity deleter that records every deletion.
    #[derive(Default)]
    struct RecordingDeleter {
        deleted: Mutex<Vec<String>>,
    }

    impl IdentityDeleter for RecordingDeleter {
        fn delete_user(&self, subject: &str) -> Result<(), IdentityDeleteError> {
            self.deleted
                .lock()
                .expect("deleter is not poisoned")
                .push(subject.to_owned());
            Ok(())
        }
    }

    /// A table where `member` is a guest and a hand is in progress.
    fn table_with_hand(service: &TestService, owner: &Principal, member: &Principal) -> TableId {
        let table = create_table(service, owner, "223e4567-e89b-12d3-a456-426614174000");
        join_table(service, &table, member, "Guest", 1);
        execute_command(
            service,
            &table,
            owner,
            TableCommand::SelectGame {
                rules: holdem_rules(),
            },
            2,
        );
        // Fund both members (#288): the hand deals the ledger's stacks.
        // High request numbers, so they cannot collide with the small
        // numbers the callers use after this helper returns.
        for (request_number, member) in [(100, MemberId(1)), (101, MemberId(2))] {
            execute_command(
                service,
                &table,
                owner,
                TableCommand::AdjustStack {
                    member,
                    kind: dekki_ledger::AdjustKind::Grant,
                    amount: 100,
                    note: "test funding".to_owned(),
                },
                request_number,
            );
        }
        execute_command(
            service,
            &table,
            owner,
            TableCommand::SetSeat {
                member: MemberId(2),
                seat: Some(2),
            },
            3,
        );
        execute_command(
            service,
            &table,
            owner,
            TableCommand::BeginHand {
                hand_id: "hand-1".to_owned(),
            },
            4,
        );
        table
    }

    #[test]
    fn delete_account_with_no_tables_completes() {
        let (service, deleter) = service_with_deleter();
        let member = principal("member");
        let status = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("the first request drives")
            .status
            .expect("status");
        assert_eq!(status.phase, AccountDeletionPhase::Complete as i32);
        assert_eq!(status.request_id, REQUEST_ID);
        assert_eq!(status.retired_tables, 0);
        assert_eq!(status.pending_tables, 0);
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .as_slice(),
            ["member"],
            "the Identity Platform user is deleted once"
        );
        // Status afterwards reports the deletion, and the exact retry
        // replays the stored `Retired` record.
        let stored = service
            .get_account_deletion_status(&member, &GetAccountDeletionStatusRequest {})
            .expect("status reads")
            .status
            .expect("status");
        assert_eq!(stored.phase, AccountDeletionPhase::Retired as i32);
        assert_eq!(stored.request_id, REQUEST_ID);
    }

    #[test]
    fn delete_account_drives_from_the_index() {
        let (service, deleter) = service_with_deleter();
        let owner = principal("owner");
        let member = principal("member");
        // The member owns one table (archive path) and is a guest on
        // another (retire path).
        let owned = create_table(&service, &member, "323e4567-e89b-12d3-a456-426614174000");
        let hosted = create_table(&service, &owner, "423e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &hosted, &member, "Member", 1);
        // Both tables are listed under the member's prefix before the
        // request; the handler finds them by scan, not by argument.
        let listed = service
            .tables_for_principal(&member)
            .expect("the scan reads");
        assert_eq!(listed.len(), 2);
        assert!(listed.contains(&owned) && listed.contains(&hosted));
        let status = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("the first request drives")
            .status
            .expect("status");
        assert_eq!(status.phase, AccountDeletionPhase::Complete as i32);
        assert_eq!(status.request_id, REQUEST_ID);
        assert_eq!(status.retired_tables, 2);
        assert_eq!(status.pending_tables, 0);
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .as_slice(),
            ["member"],
            "the Identity Platform user is deleted once, after the retirements"
        );
        // The owned table is archived; the guest table retired the member
        // and tombstoned the name.
        let owned_head = service.store().head(&owned).expect("owned table");
        assert_eq!(owned_head.state.lifecycle().phase(), Phase::Archived);
        let hosted_head = service.store().head(&hosted).expect("hosted table");
        assert_eq!(
            hosted_head.state.membership.state(MemberId(2)),
            Some(MemberState::Retired)
        );
        assert_eq!(
            hosted_head.state.display_names.get(&MemberId(2)),
            Some(&"Deleted player".to_owned())
        );
        // Every per-table account index entry is gone with the last
        // retirement, so a later scan lists nothing for the account.
        for table in [&owned, &hosted] {
            assert_eq!(
                service
                    .store()
                    .entry(ACCOUNT_INDEX, &account_key(&member, table))
                    .expect("index reads"),
                None,
                "the account index entry for {table:?} is deleted"
            );
        }
        assert!(
            service
                .tables_for_principal(&member)
                .expect("the scan reads")
                .is_empty(),
            "no tables remain listed for the deleted account"
        );
        // The exact retry re-drives instead of retiring twice: the
        // retirements stand, the idempotent identity delete runs
        // again (a no-op there), and the drive reports `Complete`
        // with the retired count intact even though the index scan
        // now lists nothing.
        let replay = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("exact retry re-drives")
            .status
            .expect("status");
        assert_eq!(replay.phase, AccountDeletionPhase::Complete as i32);
        assert_eq!(replay.retired_tables, 2);
        assert_eq!(replay.pending_tables, 0);
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .len(),
            2,
            "the retry re-runs the idempotent identity delete"
        );
    }

    #[test]
    fn delete_account_removes_entries_for_observed_retirements() {
        let (service, deleter) = service_with_deleter();
        let owner = principal("owner");
        let member = principal("member");
        let hosted = create_table(&service, &owner, "523e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &hosted, &member, "Member", 1);
        // The member already left before requesting deletion, so the
        // drive only observes the retirement: no table commit exists
        // to carry the account-index entry delete. (The raw command
        // path writes no index op, so the entry still stands, as it
        // does after a settlement retirement flips it to `retired`.)
        execute_command(&service, &hosted, &member, TableCommand::Leave, 2);
        let head = service.store().head(&hosted).expect("hosted table");
        assert_eq!(
            head.state.membership.state(MemberId(2)),
            Some(MemberState::Retired)
        );
        assert!(
            service
                .store()
                .entry(ACCOUNT_INDEX, &account_key(&member, &hosted))
                .expect("index reads")
                .is_some(),
            "the entry stands before the deletion drive"
        );
        let status = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("the first request drives")
            .status
            .expect("status");
        assert_eq!(status.phase, AccountDeletionPhase::Complete as i32);
        assert_eq!(status.retired_tables, 1);
        assert_eq!(status.pending_tables, 0);
        assert_eq!(
            service
                .store()
                .entry(ACCOUNT_INDEX, &account_key(&member, &hosted))
                .expect("index reads"),
            None,
            "the observed retirement's account index entry is deleted"
        );
        assert!(
            service
                .tables_for_principal(&member)
                .expect("the scan reads")
                .is_empty(),
            "no tables remain listed for the deleted account"
        );
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .as_slice(),
            ["member"],
            "the Identity Platform user is deleted once"
        );
    }

    /// A deleter that refuses the first call (the #787 shape: the
    /// admin call answers 403 until the IAM grant lands) and deletes
    /// from the second call on.
    #[derive(Default)]
    struct FlakyDeleter {
        calls: Mutex<usize>,
    }

    impl IdentityDeleter for FlakyDeleter {
        fn delete_user(&self, _subject: &str) -> Result<(), IdentityDeleteError> {
            let mut calls = self.calls.lock().expect("deleter is not poisoned");
            *calls += 1;
            if *calls == 1 {
                Err(IdentityDeleteError::Unavailable(
                    "identity service returned HTTP 403".to_owned(),
                ))
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn delete_account_retry_completes_after_identity_refusal() {
        let deleter = Arc::new(FlakyDeleter::default());
        let service = Service::new(MemoryStore::default(), dekki_auth::TestVerifier)
            .with_identity_deleter(Arc::clone(&deleter) as Arc<dyn IdentityDeleter + Send + Sync>);
        let owner = principal("owner");
        let member = principal("member");
        let hosted = create_table(&service, &owner, "823e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &hosted, &member, "Member", 1);
        // The retirement commits, then the identity step is refused:
        // the request fails retryable and the record stands Retired.
        let refused = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect_err("the identity refusal is retryable");
        assert!(matches!(refused, ServiceError::Unavailable(_)));
        let record = service
            .load_deletion_record(&member)
            .expect("record reads")
            .expect("a record was written");
        assert_eq!(record.phase, DeletionPhase::Retired);
        // The exact retry re-attempts the identity step and completes,
        // without retiring the table twice.
        let version = service.store().head(&hosted).expect("head").version;
        let status = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("the retry completes")
            .status
            .expect("status");
        assert_eq!(status.phase, AccountDeletionPhase::Complete as i32);
        assert_eq!(status.retired_tables, 1);
        assert_eq!(status.pending_tables, 0);
        assert_eq!(
            service.store().head(&hosted).expect("head").version,
            version,
            "the retry writes no new retirement"
        );
        assert_eq!(
            *deleter.calls.lock().expect("deleter is not poisoned"),
            2,
            "the identity delete ran once per drive"
        );
    }

    #[test]
    fn delete_account_without_a_deleter_reports_retired_and_resumes() {
        let service = service();
        let owner = principal("owner");
        let member = principal("member");
        let hosted = create_table(&service, &owner, "523e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &hosted, &member, "Member", 1);
        // No deleter is attached: the drive retires the table and
        // reports `Retired`, never a faked `Complete`.
        let status = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("the first request drives")
            .status
            .expect("status");
        assert_eq!(status.phase, AccountDeletionPhase::Retired as i32);
        assert_eq!(status.retired_tables, 1);
        assert_eq!(status.pending_tables, 0);
        let hosted_head = service.store().head(&hosted).expect("hosted table");
        assert_eq!(
            hosted_head.state.membership.state(MemberId(2)),
            Some(MemberState::Retired)
        );
        // A later drive with a deleter attached completes the deletion:
        // the identity delete runs once, and the record stays `Retired`.
        let deleter = RecordingDeleter::default();
        let outcome = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&hosted),
                Some(&deleter),
            )
            .expect("the resume completes");
        assert!(outcome.identity_deleted);
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .as_slice(),
            ["member"]
        );
    }

    #[test]
    fn delete_account_waits_for_a_hand_to_settle() {
        let (service, deleter) = service_with_deleter();
        let owner = principal("owner");
        let member = principal("member");
        let playing = table_with_hand(&service, &owner, &member);
        let status = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("the first request drives")
            .status
            .expect("status");
        assert_eq!(status.phase, AccountDeletionPhase::Pending as i32);
        assert_eq!(status.retired_tables, 0);
        assert_eq!(status.pending_tables, 1);
        assert!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .is_empty(),
            "no identity deletion while a hand is in progress"
        );
        // The exact retry replays the pending status.
        let replay = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("exact retry replays")
            .status
            .expect("status");
        assert_eq!(replay.phase, AccountDeletionPhase::Pending as i32);
        // The hand settles, and a re-drive under the same request ID
        // completes the deletion.
        execute_command(&service, &playing, &owner, TableCommand::EndHand, 5);
        let again = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&playing),
                Some(deleter.as_ref()),
            )
            .expect("the resume completes");
        assert_eq!(again.retired, vec![playing]);
        assert!(again.pending.is_empty());
        assert!(again.identity_deleted);
    }

    #[test]
    fn delete_account_refuses_guests() {
        let service = service();
        let refused = service
            .delete_account(
                &guest_principal("guest"),
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect_err("guests clear data on-device");
        assert!(matches!(refused, ServiceError::InvalidArgument(_)));
    }

    #[test]
    fn get_status_is_empty_without_a_record() {
        let service = service();
        let status = service
            .get_account_deletion_status(&principal("owner"), &GetAccountDeletionStatusRequest {})
            .expect("status reads")
            .status
            .expect("status");
        assert_eq!(status.phase, AccountDeletionPhase::Unspecified as i32);
        assert!(status.request_id.is_empty());
    }

    #[test]
    fn drive_deletion_retires_every_table_then_deletes_identity() {
        let service = service();
        let owner = principal("owner");
        let member = principal("member");
        // The member owns one table (archive path) and is a guest on
        // another (retire path).
        let owned = create_table(&service, &member, "323e4567-e89b-12d3-a456-426614174000");
        let hosted = create_table(&service, &owner, "423e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &hosted, &member, "Member", 1);
        // Fund the guest's stack: retirement must freeze it, not move it.
        execute_command(
            &service,
            &hosted,
            &owner,
            TableCommand::AdjustStack {
                member: MemberId(2),
                kind: dekki_ledger::AdjustKind::Grant,
                amount: 500,
                note: "starting stack".to_owned(),
            },
            2,
        );
        let deleter = RecordingDeleter::default();
        let outcome = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                &[owned.clone(), hosted.clone()],
                Some(&deleter),
            )
            .expect("the drive completes");
        assert_eq!(outcome.retired.len(), 2, "both tables retire");
        assert!(outcome.pending.is_empty());
        assert!(outcome.identity_deleted, "identity goes last");
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .as_slice(),
            ["member"],
            "the Identity Platform user is deleted once, after the retirements"
        );
        // The owned table is archived; the guest table retired the member
        // and tombstoned the name, freezing the stack.
        let owned_head = service.store().head(&owned).expect("owned table");
        assert_eq!(owned_head.state.lifecycle().phase(), Phase::Archived);
        let hosted_head = service.store().head(&hosted).expect("hosted table");
        assert_eq!(
            hosted_head.state.membership.state(MemberId(2)),
            Some(MemberState::Retired)
        );
        assert_eq!(
            hosted_head.state.display_names.get(&MemberId(2)),
            Some(&"Deleted player".to_owned())
        );
        assert_eq!(hosted_head.state.chips.stack(MemberId(2)), 500);
        // The record says Retired, and every per-table account index
        // entry is gone with the last retirement.
        let record = service
            .load_deletion_record(&member)
            .expect("record reads")
            .expect("a record was written");
        assert_eq!(record.phase, DeletionPhase::Retired);
        assert_eq!(record.retired_tables.len(), 2);
        for table in [&owned, &hosted] {
            assert_eq!(
                service
                    .store()
                    .entry(ACCOUNT_INDEX, &account_key(&member, table))
                    .expect("index reads"),
                None,
                "the account index entry for {table:?} is deleted with the last retirement"
            );
        }
        // A retry replays the recorded status instead of retiring twice.
        let replay = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("replay reads the record")
            .status
            .expect("status");
        assert_eq!(replay.phase, AccountDeletionPhase::Retired as i32);
        assert_eq!(replay.request_id, REQUEST_ID);
        assert_eq!(replay.retired_tables, 2);
        assert_eq!(replay.pending_tables, 0);
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .len(),
            1,
            "the replay does not delete the identity again"
        );
    }

    #[test]
    fn drive_deletion_is_idempotent_under_retry() {
        let service = service();
        let owner = principal("owner");
        let member = principal("member");
        let hosted = create_table(&service, &owner, "523e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &hosted, &member, "Member", 1);
        let deleter = RecordingDeleter::default();
        let first = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&hosted),
                Some(&deleter),
            )
            .expect("first drive completes");
        assert!(first.identity_deleted);
        let version_after_first = service.store().head(&hosted).expect("head").version;
        let second = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&hosted),
                Some(&deleter),
            )
            .expect("second drive replays");
        assert_eq!(second.retired, first.retired);
        assert!(second.identity_deleted);
        assert_eq!(
            service.store().head(&hosted).expect("head").version,
            version_after_first,
            "the retry writes nothing new"
        );
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .len(),
            2,
            "the idempotent identity delete may run again; it must be a no-op there"
        );
    }

    #[test]
    fn drive_deletion_waits_for_a_hand_to_settle() {
        let service = service();
        let owner = principal("owner");
        let member = principal("member");
        let playing = table_with_hand(&service, &owner, &member);
        let deleter = RecordingDeleter::default();
        let outcome = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&playing),
                Some(&deleter),
            )
            .expect("the drive records the wait");
        assert!(outcome.retired.is_empty());
        assert_eq!(outcome.pending, vec![playing.clone()]);
        assert!(
            !outcome.identity_deleted,
            "credentials stay until every retirement commits"
        );
        assert!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .is_empty(),
            "no identity deletion while a hand is in progress"
        );
        let head = service.store().head(&playing).expect("head");
        assert_eq!(
            head.state.membership.state(MemberId(2)),
            Some(MemberState::Leaving),
            "the member went Away for the rest of the hand"
        );
        assert_eq!(
            head.state.display_names.get(&MemberId(2)),
            Some(&"Guest".to_owned()),
            "the in-progress hand still names its participants"
        );
        // The record says Pending, and a second drive with the same
        // request ID resumes instead of retiring twice.
        let record = service
            .load_deletion_record(&member)
            .expect("record reads")
            .expect("a record was written");
        assert_eq!(record.phase, DeletionPhase::Pending);
        assert!(record.retired_tables.is_empty());
        assert_eq!(record.total_tables, 1);
        let again = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&playing),
                Some(&deleter),
            )
            .expect("the resume is safe");
        assert_eq!(again.pending, vec![playing]);
        assert!(!again.identity_deleted);
    }

    #[test]
    fn drive_deletion_completes_after_the_hand_settles() {
        let service = service();
        let owner = principal("owner");
        let member = principal("member");
        let playing = table_with_hand(&service, &owner, &member);
        let deleter = RecordingDeleter::default();
        let outcome = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&playing),
                Some(&deleter),
            )
            .expect("the drive records the wait");
        assert_eq!(outcome.pending, vec![playing.clone()]);
        // The leader settles the hand: the pending deletion completes
        // in that commit — the name is tombstoned and the seat frees.
        execute_command(&service, &playing, &owner, TableCommand::EndHand, 5);
        let head = service.store().head(&playing).expect("head");
        assert_eq!(
            head.state.display_names.get(&MemberId(2)),
            Some(&"Deleted player".to_owned()),
            "settlement tombstones the pending deletion"
        );
        assert!(
            head.state.pending_deletion.is_empty(),
            "settlement drains the pending deletion"
        );
        // A re-drive under the same request ID observes the committed
        // retirement, records the table, and deletes the identity.
        let again = service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&playing),
                Some(&deleter),
            )
            .expect("the resume completes");
        assert_eq!(again.retired, vec![playing.clone()]);
        assert!(again.pending.is_empty());
        assert!(again.identity_deleted);
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .as_slice(),
            ["member"],
            "the identity is deleted once every retirement commits"
        );
        let record = service
            .load_deletion_record(&member)
            .expect("record reads")
            .expect("a record was written");
        assert_eq!(
            record.phase,
            DeletionPhase::Retired,
            "the record flips once the last retirement commits"
        );
        assert_eq!(record.retired_tables, vec![playing.0.clone()]);
        assert_eq!(record.total_tables, 1);
    }

    #[test]
    fn drive_deletion_refuses_a_second_request_while_one_pends() {
        let service = service();
        let owner = principal("owner");
        let member = principal("member");
        let playing = table_with_hand(&service, &owner, &member);
        let deleter = RecordingDeleter::default();
        service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&playing),
                Some(&deleter),
            )
            .expect("first drive records the wait");
        let refused = service
            .drive_deletion(
                &member,
                "623e4567-e89b-12d3-a456-426614174000",
                &[playing],
                Some(&deleter),
            )
            .expect_err("one deletion at a time");
        assert!(matches!(refused, ServiceError::InvalidArgument(_)));
    }

    #[test]
    fn delete_account_refuses_a_different_request_while_one_pends() {
        let service = service();
        let owner = principal("owner");
        let member = principal("member");
        let playing = table_with_hand(&service, &owner, &member);
        let deleter = RecordingDeleter::default();
        service
            .drive_deletion(
                &member,
                REQUEST_ID,
                std::slice::from_ref(&playing),
                Some(&deleter),
            )
            .expect("first drive records the wait");
        // The exact retry replays the pending status.
        let replay = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("exact retry replays")
            .status
            .expect("status");
        assert_eq!(replay.phase, AccountDeletionPhase::Pending as i32);
        assert_eq!(replay.request_id, REQUEST_ID);
        // A different request ID is refused, exactly as drive_deletion
        // refuses a second request while one pends.
        let refused = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: "723e4567-e89b-12d3-a456-426614174000".to_owned(),
                },
            )
            .expect_err("one deletion at a time");
        assert!(matches!(refused, ServiceError::InvalidArgument(_)));
        assert!(
            format!("{refused}").contains("already in progress"),
            "the refusal names the guard: {refused}"
        );
    }

    #[test]
    fn drive_deletion_with_no_tables_persists_its_record() {
        let service = service();
        let member = principal("member");
        let deleter = RecordingDeleter::default();
        let outcome = service
            .drive_deletion(&member, REQUEST_ID, &[], Some(&deleter))
            .expect("the empty drive completes");
        assert!(outcome.retired.is_empty());
        assert!(outcome.pending.is_empty());
        assert!(outcome.identity_deleted, "identity goes last");
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .as_slice(),
            ["member"],
            "the Identity Platform user is deleted once"
        );
        // Status afterwards reports this deletion, not "no deletion
        // ever requested".
        let status = service
            .get_account_deletion_status(&member, &GetAccountDeletionStatusRequest {})
            .expect("status reads")
            .status
            .expect("status");
        assert_eq!(status.phase, AccountDeletionPhase::Retired as i32);
        assert_eq!(status.request_id, REQUEST_ID);
        assert_eq!(status.retired_tables, 0);
        assert_eq!(status.pending_tables, 0);
        // The exact retry replays the recorded status, and the
        // idempotent identity delete may run again.
        let replay = service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("replay reads the record")
            .status
            .expect("status");
        assert_eq!(replay.phase, AccountDeletionPhase::Retired as i32);
        assert_eq!(replay.request_id, REQUEST_ID);
        let again = service
            .drive_deletion(&member, REQUEST_ID, &[], Some(&deleter))
            .expect("the retry is safe");
        assert!(again.identity_deleted);
        assert_eq!(
            deleter
                .deleted
                .lock()
                .expect("deleter is not poisoned")
                .len(),
            2,
            "the idempotent identity delete may run again; it must be a no-op there"
        );
    }
    #[test]
    fn deletion_clears_the_own_block_list_and_refuses_new_blocks() {
        use crate::safety::blocks::{blocked_principals, is_blocked, set_blocked};

        let service = service();
        let member = principal("member");
        let other = principal("other");
        // The member blocks someone, and someone blocks the member.
        set_blocked(service.store(), &member, &other, true, 1_000).expect("block records");
        set_blocked(service.store(), &other, &member, true, 1_000).expect("block records");

        service
            .delete_account(
                &member,
                &DeleteAccountRequest {
                    request_id: REQUEST_ID.to_owned(),
                },
            )
            .expect("deletion drives");

        // The deleted account's own list is cleared (#71,
        // `CompleteDelete`); the entry naming them in the other
        // principal's list is inert and left alone.
        assert!(
            blocked_principals(service.store(), &member)
                .expect("list reads")
                .is_empty()
        );
        assert!(is_blocked(service.store(), &other, &member).expect("entry reads"));

        // And the deleted account cannot block again, even though
        // the identity step is still pending (no deleter attached).
        let table = create_table(&service, &other, "223e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &table, &principal("third"), "Third", 1);
        let refused = service.block_member(
            &member,
            &dekki_proto::v1::BlockMemberRequest {
                request_id: "323e4567-e89b-12d3-a456-426614174000".to_owned(),
                session_id: table.0.clone(),
                member_id: "2".to_owned(),
            },
        );
        assert!(
            matches!(refused, Err(ServiceError::InvalidArgument(_))),
            "a deleted account cannot block: {refused:?}"
        );
    }
}
