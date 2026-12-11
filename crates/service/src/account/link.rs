//! The `AccountLinkService` RPCs and the cross-table link driver (#66,
//! `spec/AccountLink.tla`).
//!
//! A link upgrades a guest to a verified account. The caller
//! authenticates as the guest with the normal bearer credential and
//! proves control of the account with a second identity token; the
//! service verifies both before anything is recorded, and neither token
//! is stored.
//!
//! The link record (`Link<String, Principal>`) lives in the account
//! index under [`link_key`]. The driver walks the guest's tables from
//! the account table index and runs [`TableCommand::LinkAccount`] on
//! each as one command-processor request, so the table-side rebind, the
//! account index moves (`accounts_ops`) and the updated link record land
//! in the same atomic commit (`AccountLink.tla` `Transfer` / `Resolve`).
//! A table where both identities hold a membership is held until the
//! account holder chooses which to keep; the choice applies only to the
//! exact pair shown, and a changed pair is recorded and returned for a
//! fresh choice instead of being applied (`HeldConflictUnchanged`).
//!
//! Every table step runs under a request ID derived from the link, the
//! step and the caller's request ID, so an exact retry replays the
//! committed receipt instead of transferring twice, and a request ID
//! from one identity can never collide with the other's.

use dekki_auth::{Principal, Verifier};
use dekki_proto::v1::{
    AccountLinkConflict, AccountLinkPhase, AccountLinkStatus, BeginAccountLinkRequest,
    BeginAccountLinkResponse, GetAccountLinkStatusRequest, GetAccountLinkStatusResponse,
    KeepAccountLinkMembership, ResolveAccountLinkConflictRequest,
    ResolveAccountLinkConflictResponse,
};
use dekki_store::{IndexOp, Outcome, Store, StoreError, TableId, execute_indexed};
use dekki_table::{
    account::{
        KeepMembership, LinkDecision, LinkMember,
        link::{Link, LinkError, LinkPhase, TableLinkStatus},
    },
    command::{CommandError, Commit, PayloadDigest, ReceiptKey, Request, RequestId},
    lifecycle::{MemberId, Phase},
};
use sha2::{Digest, Sha256};

use super::ACCOUNT_INDEX;
use crate::{
    Service, ServiceError,
    accounts::accounts_ops,
    machine::{SessionState, TableCommand, TableError, TableEvent},
    service::{new_context, parse_request_id},
};

/// The stored link: tables keyed by session ID, identities by principal.
pub type AccountLink = Link<String, Principal>;

/// The keyed-index key for one link record.
#[must_use]
pub fn link_key(link_id: &str) -> String {
    format!("link:{link_id}")
}

/// The link ID for a guest's request: the first 128 bits of a SHA-256
/// over the guest and the request ID, hex-encoded. An exact retry
/// derives the same ID, so it finds the same record.
#[must_use]
pub fn link_id_for(guest: &Principal, request_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:account-link:v1|");
    hasher.update(guest.issuer.as_bytes());
    hasher.update(b"|");
    hasher.update(guest.subject.as_bytes());
    hasher.update(b"|");
    hasher.update(request_id.as_bytes());
    let digest = hasher.finalize();
    digest[..16].iter().map(|b| format!("{b:02x}")).collect()
}

/// The command-processor request ID for one table step: scoped to the
/// link, the kind of step and the calling identity, so the guest's and
/// the account holder's client request IDs never share a receipt.
fn step_request_id(
    link_id: &str,
    step: &str,
    caller: &Principal,
    request_id: RequestId,
) -> RequestId {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:account-link-step:v1|");
    hasher.update(link_id.as_bytes());
    hasher.update(b"|");
    hasher.update(step.as_bytes());
    hasher.update(b"|");
    hasher.update(caller.issuer.as_bytes());
    hasher.update(b"|");
    hasher.update(caller.subject.as_bytes());
    hasher.update(b"|");
    hasher.update(request_id.0.to_be_bytes());
    let digest = hasher.finalize();
    let mut bytes = [0_u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    RequestId(u128::from_be_bytes(bytes))
}

/// One identity's live membership on a table, as the link planner sees it.
fn live_member(state: &SessionState, principal: &Principal) -> Option<LinkMember> {
    let owner = state.lifecycle().owner();
    state.active_member(principal).map(|id| LinkMember {
        id,
        owns_table: id == owner,
    })
}

fn hand_in_progress(state: &SessionState) -> bool {
    state.lifecycle().phase() == Phase::Playing
}

fn encode(link: &AccountLink) -> Vec<u8> {
    serde_json::to_vec(link).expect("a link record always serializes")
}

fn keep_from_wire(keep: i32) -> Result<KeepMembership, ServiceError> {
    match KeepAccountLinkMembership::try_from(keep) {
        Ok(KeepAccountLinkMembership::Guest) => Ok(KeepMembership::Guest),
        Ok(KeepAccountLinkMembership::Account) => Ok(KeepMembership::Account),
        _ => Err(ServiceError::InvalidArgument(
            "keep must name the guest or the account membership".to_owned(),
        )),
    }
}

fn keep_to_wire(keep: KeepMembership) -> i32 {
    match keep {
        KeepMembership::Guest => KeepAccountLinkMembership::Guest as i32,
        KeepMembership::Account => KeepAccountLinkMembership::Account as i32,
    }
}

fn parse_member(raw: &str, field: &str) -> Result<MemberId, ServiceError> {
    raw.parse::<u64>()
        .map(MemberId)
        .map_err(|_| ServiceError::InvalidArgument(format!("{field} must be a member ID")))
}

/// Map a link record onto the wire status.
#[must_use]
pub fn status_from_link(link: &AccountLink) -> AccountLinkStatus {
    let phase = match link.phase() {
        LinkPhase::Pending => AccountLinkPhase::Pending,
        LinkPhase::NeedsResolution => AccountLinkPhase::NeedsResolution,
        LinkPhase::Complete => AccountLinkPhase::Complete,
    };
    AccountLinkStatus {
        link_id: link.id().to_owned(),
        phase: phase as i32,
        conflicts: link
            .conflicts()
            .into_iter()
            .map(|(session, conflict, can_resolve)| AccountLinkConflict {
                session_id: session,
                guest_member_id: conflict.guest.0.to_string(),
                account_member_id: conflict.account.0.to_string(),
                can_resolve,
                required_choice: conflict.required_choice.map(keep_to_wire),
            })
            .collect(),
    }
}

/// What a table step asks of the table.
#[derive(Clone, Copy)]
enum Step {
    /// Transfer without a choice: applies when only the guest is a
    /// member, holds when both are.
    Transfer,
    /// Apply the explicit choice for exactly this held pair.
    Resolve(MemberId, MemberId, KeepMembership),
}

impl Step {
    const fn resolution(self) -> Option<(MemberId, MemberId, KeepMembership)> {
        match self {
            Self::Transfer => None,
            Self::Resolve(guest, account, keep) => Some((guest, account, keep)),
        }
    }

    /// Record this step's committed outcome against the pre-commit
    /// snapshot, exactly as the machine planned it.
    fn record(
        self,
        link: &mut AccountLink,
        session: &String,
        guest: Option<LinkMember>,
        account: Option<LinkMember>,
        hand: bool,
    ) -> Result<LinkDecision, LinkError> {
        match self {
            Self::Transfer => link.transfer(session, guest, account, hand),
            Self::Resolve(expected_guest, expected_account, keep) => {
                let (Some(guest), Some(account)) = (guest, account) else {
                    return Err(LinkError::NotHeld);
                };
                link.resolve(
                    session,
                    expected_guest,
                    expected_account,
                    keep,
                    guest,
                    account,
                    hand,
                )
            }
        }
    }
}

impl<St, V> Service<St, V>
where
    St: Store<SessionState, TableEvent, Principal>,
    V: Verifier,
{
    /// Begin linking the authenticated guest to the account proven by
    /// `target_identity_token`, then drive every table the guest belongs
    /// to. An exact retry finds the same link and drives it again, which
    /// replays committed tables and advances any that were waiting.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a non-guest caller, a
    /// malformed request ID, a guest or identical target, or a request ID
    /// already used for a link to another account;
    /// [`ServiceError::Unauthenticated`] for an invalid target token;
    /// [`ServiceError::Unavailable`] when the store fails.
    pub fn begin_account_link(
        &self,
        guest: &Principal,
        request: &BeginAccountLinkRequest,
    ) -> Result<BeginAccountLinkResponse, ServiceError> {
        if !guest.is_guest() {
            return Err(ServiceError::InvalidArgument(
                "only a guest can link to an account".to_owned(),
            ));
        }
        let request_id = parse_request_id(&request.request_id)?;
        let account = self.authenticate(Some(&request.target_identity_token))?;
        if account.is_guest() || account == *guest {
            return Err(ServiceError::InvalidArgument(
                "the target identity must be a different, verified account".to_owned(),
            ));
        }
        let link_id = link_id_for(guest, &request.request_id);
        let mut link = match self.load_link(&link_id)? {
            Some(link) if *link.account() == account => link,
            Some(_) => {
                return Err(ServiceError::InvalidArgument(
                    "request_id was already used to link another account".to_owned(),
                ));
            }
            None => {
                let sessions = self
                    .tables_for_principal(guest)?
                    .into_iter()
                    .map(|table| table.0);
                let link = Link::begin(
                    link_id.clone(),
                    request.request_id.clone(),
                    guest.clone(),
                    account,
                    sessions,
                );
                self.save_link(&link)?;
                link
            }
        };
        let step_id = step_request_id(&link_id, "transfer", guest, request_id);
        for session in link.sessions() {
            if link
                .table(&session)
                .is_some_and(|table| table.status == TableLinkStatus::Done)
            {
                continue;
            }
            // A refused step changes nothing: the table waits for a later
            // drive (settlement) or for the account holder's choice.
            let _ = self.link_step(&mut link, &session, step_id, guest, Step::Transfer)?;
        }
        self.save_link(&link)?;
        Ok(BeginAccountLinkResponse {
            status: Some(status_from_link(&link)),
        })
    }

    /// Apply the caller's explicit choice for one held table. Either
    /// identity bound to the link may choose. A pair that changed since
    /// the choice was shown is recorded and returned as the new conflict;
    /// it is never applied.
    ///
    /// # Errors
    ///
    /// [`ServiceError::NotFound`] for an unknown link or table, or a
    /// caller bound to neither identity; [`ServiceError::InvalidArgument`]
    /// for malformed fields; [`ServiceError::Refused`] with
    /// [`TableError::LinkNotApplied`] when the choice would retire the
    /// owner, a hand is in progress, or the account membership is gone;
    /// [`ServiceError::Unavailable`] when the store fails.
    pub fn resolve_account_link_conflict(
        &self,
        caller: &Principal,
        request: &ResolveAccountLinkConflictRequest,
    ) -> Result<ResolveAccountLinkConflictResponse, ServiceError> {
        let request_id = parse_request_id(&request.request_id)?;
        let expected_guest = parse_member(
            &request.expected_guest_member_id,
            "expected_guest_member_id",
        )?;
        let expected_account = parse_member(
            &request.expected_account_member_id,
            "expected_account_member_id",
        )?;
        let keep = keep_from_wire(request.keep)?;
        let mut link = self.visible_link(caller, &request.link_id)?;
        let Some(table) = link.table(&request.session_id) else {
            return Err(ServiceError::NotFound);
        };
        // A table already done answers with the status: an exact retry
        // after a successful resolve lands here.
        // A choice for a pair other than the recorded one is stale: the
        // caller gets the recorded conflict back and chooses again.
        let shown = table
            .conflict
            .is_some_and(|c| c.guest == expected_guest && c.account == expected_account);
        if table.status == TableLinkStatus::Held && shown {
            let guest = link.guest().clone();
            let step_id = step_request_id(link.id(), "resolve", caller, request_id);
            let decision = self.link_step(
                &mut link,
                &request.session_id,
                step_id,
                &guest,
                Step::Resolve(expected_guest, expected_account, keep),
            )?;
            self.save_link(&link)?;
            if let Some(
                decision @ (LinkDecision::WaitForSettlement
                | LinkDecision::OwnerMustRemain
                | LinkDecision::StaleResolution),
            ) = decision
            {
                return Err(ServiceError::Refused(CommandError::Domain(
                    TableError::LinkNotApplied(decision),
                )));
            }
        }
        Ok(ResolveAccountLinkConflictResponse {
            status: Some(status_from_link(&link)),
        })
    }

    /// The current status of a link bound to the caller.
    ///
    /// # Errors
    ///
    /// [`ServiceError::NotFound`] for an unknown link or a caller bound to
    /// neither identity; [`ServiceError::Unavailable`] when the store fails.
    pub fn get_account_link_status(
        &self,
        caller: &Principal,
        request: &GetAccountLinkStatusRequest,
    ) -> Result<GetAccountLinkStatusResponse, ServiceError> {
        let link = self.visible_link(caller, &request.link_id)?;
        Ok(GetAccountLinkStatusResponse {
            status: Some(status_from_link(&link)),
        })
    }

    /// Run one table step and fold its outcome into `link`. Returns the
    /// machine's refusal decision when the table refused the step, and
    /// `None` when the step committed, replayed or found nothing to do.
    fn link_step(
        &self,
        link: &mut AccountLink,
        session: &String,
        request_id: RequestId,
        guest: &Principal,
        step: Step,
    ) -> Result<Option<LinkDecision>, ServiceError> {
        let table = TableId(session.clone());
        let account = link.account().clone();
        // Up to three attempts: a contended head re-reads and retries.
        for _ in 0..3 {
            let head = match self.store().head(&table) {
                Ok(head) => head,
                Err(StoreError::NotFound) => {
                    // The table is gone: nothing is left to transfer.
                    let _ = link.transfer(session, None, None, false);
                    return Ok(None);
                }
                Err(error) => return Err(error.into()),
            };
            let guest_member = live_member(&head.state, guest);
            let account_member = live_member(&head.state, &account);
            let hand = hand_in_progress(&head.state);
            let command = TableCommand::LinkAccount {
                account: account.clone(),
                resolution: step.resolution(),
            };
            let digest = PayloadDigest(
                Sha256::digest(
                    format!(
                        "dekki:account-link:v1|{}|{session}|{:?}",
                        link.id(),
                        step.resolution()
                    )
                    .into_bytes(),
                )
                .into(),
            );
            let store_request = Request {
                key: ReceiptKey {
                    principal: guest.clone(),
                    request_id,
                },
                digest,
                expected_version: head.version,
                expected_turn_token: 0,
                authority_epoch: head.authority_epoch,
                command: command.clone(),
            };
            // The link record rides the table commit, so a crash after
            // the commit cannot lose the transfer's outcome.
            let base = link.clone();
            let ops = |commit: &Commit<SessionState, TableEvent, Principal>| {
                let mut ops = accounts_ops(&table, &command, guest, commit);
                let mut next = base.clone();
                if step
                    .record(&mut next, session, guest_member, account_member, hand)
                    .is_ok()
                {
                    ops.push(IndexOp::Put {
                        index: ACCOUNT_INDEX.to_owned(),
                        key: link_key(next.id()),
                        value: encode(&next),
                    });
                }
                ops
            };
            let outcome = execute_indexed(
                self.store(),
                self.machine(),
                &table,
                &store_request,
                &new_context(),
                ops,
            )?;
            return match outcome {
                Outcome::Committed(_) => {
                    let _ = step.record(link, session, guest_member, account_member, hand);
                    Ok(None)
                }
                Outcome::Replayed(_) | Outcome::Refused(CommandError::RequestReused) => {
                    // An earlier drive committed this step, and its commit
                    // carried the record: reload it.
                    if let Some(stored) = self.load_link(link.id())? {
                        *link = stored;
                    }
                    Ok(None)
                }
                Outcome::Refused(CommandError::StaleVersion { .. }) => continue,
                Outcome::Refused(CommandError::Domain(TableError::LinkNotApplied(decision))) => {
                    match decision {
                        // Hold (or re-hold a changed pair) and finish a
                        // table with no guest membership left. Neither
                        // decision can mark the table applied: a held
                        // snapshot has both members and a no-change one
                        // has no guest.
                        LinkDecision::Held { .. } | LinkDecision::NoChange => {
                            let _ = link.transfer(session, guest_member, account_member, hand);
                            Ok(None)
                        }
                        _ => Ok(Some(decision)),
                    }
                }
                Outcome::Refused(error) => Err(ServiceError::Refused(error)),
            };
        }
        Err(ServiceError::Unavailable(
            "too much contention linking a table; retry the exact request".to_owned(),
        ))
    }

    /// The link `link_id`, if `caller` is one of its two identities.
    fn visible_link(&self, caller: &Principal, link_id: &str) -> Result<AccountLink, ServiceError> {
        match self.load_link(link_id)? {
            Some(link) if link.guest() == caller || link.account() == caller => Ok(link),
            // Not revealing whether a link exists to an unrelated caller.
            _ => Err(ServiceError::NotFound),
        }
    }

    fn save_link(&self, link: &AccountLink) -> Result<(), ServiceError> {
        self.store()
            .put_entry(ACCOUNT_INDEX, &link_key(link.id()), &encode(link))?;
        Ok(())
    }

    fn load_link(&self, link_id: &str) -> Result<Option<AccountLink>, ServiceError> {
        match self.store().entry(ACCOUNT_INDEX, &link_key(link_id))? {
            Some(bytes) => serde_json::from_slice(&bytes).map(Some).map_err(|_| {
                ServiceError::InvalidArgument(
                    "the stored account-link record is corrupt".to_owned(),
                )
            }),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use dekki_auth::PrincipalKind;
    use dekki_proto::v1::CreateSessionRequest;
    use dekki_store::MemoryStore;
    use dekki_table::{
        command::{Context, PayloadDigest, ReceiptKey, Request, RequestId},
        lifecycle::MemberState,
    };

    use super::*;
    use crate::{
        accounts::{AccountMembership, account_key, put_op},
        machine::TableMachine,
    };

    const LINK_REQUEST: &str = "523e4567-e89b-12d3-a456-426614174000";
    const RESOLVE_REQUEST: &str = "623e4567-e89b-12d3-a456-426614174000";

    type TestService =
        Service<MemoryStore<SessionState, TableEvent, Principal>, dekki_auth::TestVerifier>;

    fn principal(subject: &str, kind: PrincipalKind) -> Principal {
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind,
        }
    }

    fn guest() -> Principal {
        principal("guest", PrincipalKind::Guest)
    }

    fn account() -> Principal {
        principal(
            "account",
            PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        )
    }

    fn owner() -> Principal {
        principal(
            "owner",
            PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        )
    }

    fn service() -> TestService {
        Service::new(MemoryStore::default(), dekki_auth::TestVerifier)
    }

    fn create_table(service: &TestService, creator: &Principal, request_id: &str) -> TableId {
        let created = service
            .create_session(
                creator,
                &CreateSessionRequest {
                    request_id: request_id.to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        TableId(created.session.expect("view").session_id)
    }

    /// Join through `execute_indexed` with the account entry the service
    /// derives for Join, so the link's index scan finds the table.
    fn join_table(service: &TestService, table: &TableId, member: &Principal, request: u128) {
        let head = service.store().head(table).expect("the table exists");
        let request = Request {
            key: ReceiptKey {
                principal: member.clone(),
                request_id: RequestId(request),
            },
            digest: PayloadDigest([request as u8; 32]),
            expected_version: head.version,
            expected_turn_token: 0,
            authority_epoch: 0,
            command: TableCommand::Join {
                invite_epoch: 1,
                display_name: member.subject.clone(),
            },
        };
        let ctx = Context {
            now_ms: 1_000,
            seed: [7; 32],
        };
        let outcome = execute_indexed(
            service.store(),
            &TableMachine::default(),
            table,
            &request,
            &ctx,
            |_| vec![put_op(member, table, AccountMembership::Member)],
        )
        .expect("the store answers");
        assert!(
            matches!(outcome, Outcome::Committed(_)),
            "join: {outcome:?}"
        );
    }

    fn begin(service: &TestService) -> Result<AccountLinkStatus, ServiceError> {
        service
            .begin_account_link(
                &guest(),
                &BeginAccountLinkRequest {
                    request_id: LINK_REQUEST.to_owned(),
                    target_identity_token: "test:account".to_owned(),
                },
            )
            .map(|response| response.status.expect("status"))
    }

    fn resolve(
        service: &TestService,
        caller: &Principal,
        link_id: &str,
        table: &TableId,
        pair: (u64, u64),
        keep: KeepAccountLinkMembership,
    ) -> Result<AccountLinkStatus, ServiceError> {
        service
            .resolve_account_link_conflict(
                caller,
                &ResolveAccountLinkConflictRequest {
                    link_id: link_id.to_owned(),
                    request_id: RESOLVE_REQUEST.to_owned(),
                    session_id: table.0.clone(),
                    expected_guest_member_id: pair.0.to_string(),
                    expected_account_member_id: pair.1.to_string(),
                    keep: keep as i32,
                },
            )
            .map(|response| response.status.expect("status"))
    }

    fn index_has(service: &TestService, who: &Principal, table: &TableId) -> bool {
        service
            .store()
            .entry(ACCOUNT_INDEX, &account_key(who, table))
            .expect("the store answers")
            .is_some()
    }

    #[test]
    fn begin_transfers_a_guest_only_table_and_moves_the_index() {
        let service = service();
        let table = create_table(&service, &guest(), "123e4567-e89b-12d3-a456-426614174000");
        let status = begin(&service).expect("begin succeeds");
        assert_eq!(status.phase, AccountLinkPhase::Complete as i32);
        assert!(status.conflicts.is_empty());
        let head = service.store().head(&table).expect("head");
        // The guest's member ID (the owner) is kept and now bound to the
        // account; the guest is bound to nothing.
        assert_eq!(head.state.active_member(&account()), Some(MemberId(1)));
        assert_eq!(head.state.active_member(&guest()), None);
        assert!(index_has(&service, &account(), &table));
        assert!(!index_has(&service, &guest(), &table));
    }

    #[test]
    fn an_exact_retry_replays_the_same_link() {
        let service = service();
        let table = create_table(&service, &guest(), "123e4567-e89b-12d3-a456-426614174000");
        let first = begin(&service).expect("begin succeeds");
        let version = service.store().head(&table).expect("head").version;
        let second = begin(&service).expect("retry succeeds");
        assert_eq!(first, second);
        assert_eq!(
            service.store().head(&table).expect("head").version,
            version,
            "a retry transfers nothing twice"
        );
    }

    #[test]
    fn both_memberships_hold_until_an_explicit_choice() {
        let service = service();
        let table = create_table(&service, &owner(), "123e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &table, &guest(), 1);
        join_table(&service, &table, &account(), 2);
        let status = begin(&service).expect("begin succeeds");
        assert_eq!(status.phase, AccountLinkPhase::NeedsResolution as i32);
        assert_eq!(
            status.conflicts,
            vec![AccountLinkConflict {
                session_id: table.0.clone(),
                guest_member_id: "2".to_owned(),
                account_member_id: "3".to_owned(),
                can_resolve: true,
                required_choice: None,
            }]
        );
        // The held table is untouched (`HeldConflictUnchanged`).
        let head = service.store().head(&table).expect("head");
        assert_eq!(head.state.active_member(&guest()), Some(MemberId(2)));
        assert_eq!(head.state.active_member(&account()), Some(MemberId(3)));

        // A choice for a pair that was never shown changes nothing.
        let stale = resolve(
            &service,
            &account(),
            &status.link_id,
            &table,
            (2, 9),
            KeepAccountLinkMembership::Guest,
        )
        .expect("a stale choice answers with the status");
        assert_eq!(stale, status);

        let done = resolve(
            &service,
            &account(),
            &status.link_id,
            &table,
            (2, 3),
            KeepAccountLinkMembership::Guest,
        )
        .expect("resolve succeeds");
        assert_eq!(done.phase, AccountLinkPhase::Complete as i32);
        assert!(done.conflicts.is_empty());
        let head = service.store().head(&table).expect("head");
        assert_eq!(head.state.active_member(&account()), Some(MemberId(2)));
        assert_eq!(
            head.state.membership.state(MemberId(3)),
            Some(MemberState::Retired)
        );
        assert!(!index_has(&service, &guest(), &table));

        // An exact retry of the resolve answers with the same status.
        let again = resolve(
            &service,
            &account(),
            &status.link_id,
            &table,
            (2, 3),
            KeepAccountLinkMembership::Guest,
        )
        .expect("retry succeeds");
        assert_eq!(again, done);
    }

    #[test]
    fn the_owner_membership_must_be_kept() {
        let service = service();
        let table = create_table(&service, &account(), "123e4567-e89b-12d3-a456-426614174000");
        join_table(&service, &table, &guest(), 1);
        let status = begin(&service).expect("begin succeeds");
        assert_eq!(
            status.conflicts[0].required_choice,
            Some(KeepAccountLinkMembership::Account as i32)
        );
        let refused = resolve(
            &service,
            &guest(),
            &status.link_id,
            &table,
            (2, 1),
            KeepAccountLinkMembership::Guest,
        );
        assert!(
            matches!(
                refused,
                Err(ServiceError::Refused(CommandError::Domain(
                    TableError::LinkNotApplied(LinkDecision::OwnerMustRemain)
                )))
            ),
            "{refused:?}"
        );
        let kept = resolve(
            &service,
            &guest(),
            &status.link_id,
            &table,
            (2, 1),
            KeepAccountLinkMembership::Account,
        )
        .expect("keeping the owner succeeds");
        assert_eq!(kept.phase, AccountLinkPhase::Complete as i32);
        let head = service.store().head(&table).expect("head");
        assert_eq!(head.state.active_member(&account()), Some(MemberId(1)));
        assert_eq!(
            head.state.membership.state(MemberId(2)),
            Some(MemberState::Retired)
        );
    }

    #[test]
    fn only_the_two_identities_can_read_or_resolve_a_link() {
        let service = service();
        create_table(&service, &guest(), "123e4567-e89b-12d3-a456-426614174000");
        let status = begin(&service).expect("begin succeeds");
        let read = |who: &Principal| {
            service.get_account_link_status(
                who,
                &GetAccountLinkStatusRequest {
                    link_id: status.link_id.clone(),
                },
            )
        };
        assert!(read(&guest()).is_ok());
        assert!(read(&account()).is_ok());
        assert!(matches!(read(&owner()), Err(ServiceError::NotFound)));
    }

    #[test]
    fn begin_refuses_a_non_guest_caller_or_target() {
        let service = service();
        let request = |token: &str| BeginAccountLinkRequest {
            request_id: LINK_REQUEST.to_owned(),
            target_identity_token: token.to_owned(),
        };
        assert!(matches!(
            service.begin_account_link(&owner(), &request("test:account")),
            Err(ServiceError::InvalidArgument(_))
        ));
        assert!(matches!(
            service.begin_account_link(&guest(), &request("test-guest:other")),
            Err(ServiceError::InvalidArgument(_))
        ));
        assert!(matches!(
            service.begin_account_link(&guest(), &request("bogus")),
            Err(ServiceError::Unauthenticated(_))
        ));
    }
}
