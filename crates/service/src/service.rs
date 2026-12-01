//! The table service: authenticated [`CardTableService`] RPCs over the
//! store and the command processor.
//!
//! The service owns no durable state beyond the store: every mutation goes
//! through [`dekki_store::execute`] against [`TableMachine`], so a lost
//! response is recovered by retrying the exact request (the receipt replays
//! it). Session IDs are derived deterministically from the creator and
//! their request ID, so retrying `CreateSession` with the same request ID
//! returns the same session instead of creating a duplicate.
//!
//! Slices still to land in #73: game flow (`act`, hand views — unblocked by
//! #229 now that #168 merged, but still a full slice) and invites (`ResolveInvite`, `JoinSession`: #60/#175 closed, but
//! the wiring — code minting, envelope storage, create-time index
//! reservation and KMS config — is still open). Those RPCs answer
//! `UNIMPLEMENTED` until then. Seating (`set_seat`, `set_ready`) landed in
//! slice 2; chips (`adjust_stack`, `set_default_stack`, `bulk_adjust_stack`,
//! #63) landed in slice 3.
//!
//! [`CardTableService`]: dekki_proto::v1

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use dekki_auth::{AuthError, Principal, Verifier};
use dekki_ledger::AdjustKind as LedgerAdjustKind;
use dekki_proto::{
    prost::Message,
    v1::{
        AdjustKind as ProtoAdjustKind, AdjustStack, ApplyCommandRequest, ApplyCommandResponse,
        CreateSessionRequest, CreateSessionResponse, ErrorInfo, ErrorReason, EventView,
        GameSelected, GetSessionRequest, GetSessionResponse, HandStarted, MemberView,
        ReadEventsRequest, ReadEventsResponse, ReportNameRequest, ReportNameResponse, ReportReason,
        SessionView, apply_command_request, event_view,
    },
};
use dekki_store::{Outcome, Page, Store, StoreError, TableId, clamp_limit, execute};
use dekki_table::{
    StatusClass,
    chips::Adjustment,
    command::{CommandError, Context, Head, PayloadDigest, ReceiptKey, Request, RequestId},
    lifecycle::MemberId,
    projection::chip_entry,
};
use rand::RngCore;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{
    logging,
    machine::{SessionState, TableCommand, TableError, TableEvent, TableMachine, wire_phase},
    safety::{
        names::{NameKind, NameRejection, validate_name},
        reports::{
            MAX_REPORT_DETAIL_CHARS, MemoryReportStore, Report, ReportStore, ReportStoreError,
            SubmitOutcome,
        },
    },
};

/// The RPC access log lives in [`crate::logging`]; re-exported here so
/// the HTTP and timer call sites keep their `crate::service::log_rpc`
/// path. The request-ID form and the line builder move with it (#73).
pub use crate::logging::{log_rpc, log_rpc_with_request, rpc_log_line};

/// How a refusal maps onto the wire: Connect code, HTTP status, reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WireError {
    /// The Connect/gRPC code, e.g. `invalid_argument`.
    pub code: &'static str,
    /// The HTTP status for the Connect unary mapping.
    pub http_status: u16,
    /// The domain reason carried in `ErrorInfo`.
    pub reason: ErrorReason,
}

const fn wire(code: &'static str, http_status: u16, reason: ErrorReason) -> WireError {
    WireError {
        code,
        http_status,
        reason,
    }
}

/// The wire mapping for a [`StatusClass`].
#[must_use]
pub const fn wire_for(class: StatusClass) -> WireError {
    use ErrorReason::Unspecified;
    match class {
        StatusClass::InvalidArgument => wire("invalid_argument", 400, Unspecified),
        StatusClass::FailedPrecondition => wire("failed_precondition", 400, Unspecified),
        StatusClass::NotFound => wire("not_found", 404, Unspecified),
        StatusClass::PermissionDenied => wire("permission_denied", 403, ErrorReason::NotAuthorized),
        StatusClass::Aborted => wire("aborted", 409, ErrorReason::StaleVersion),
        StatusClass::AlreadyExists => wire("already_exists", 409, ErrorReason::IdempotencyConflict),
        StatusClass::Unavailable => wire("unavailable", 503, ErrorReason::AuthorityUnavailable),
        StatusClass::OutOfRange => wire("out_of_range", 400, Unspecified),
    }
}

/// Why a service call failed.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ServiceError {
    /// The request itself is malformed.
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    /// No credential, or the credential did not verify.
    #[error("unauthenticated")]
    Unauthenticated(#[from] AuthError),
    /// The session does not exist.
    #[error("session not found")]
    NotFound,
    /// The command processor refused the request; nothing was written.
    #[error("{0}")]
    Refused(#[from] CommandError<TableError>),
    /// The store is unavailable, or contention exhausted the retries.
    #[error("store unavailable: {0}")]
    Unavailable(String),
    /// A unique secondary index key is already held by another table.
    #[error("index conflict on {0}")]
    IndexConflict(String),
    /// A rate-limit counter exceeded its window cap.
    #[error("rate limited on {0}")]
    RateLimited(String),
    /// A display name or table title failed name validation (#71).
    #[error("invalid {kind:?} name: {reason:?}")]
    InvalidName {
        /// Which kind of name was rejected.
        kind: NameKind,
        /// Why it was rejected.
        reason: NameRejection,
    },
    /// An RPC this slice does not implement yet.
    #[error("unimplemented: {0}")]
    Unimplemented(&'static str),
}

impl ServiceError {
    /// The wire mapping for this failure.
    #[must_use]
    pub fn wire(&self) -> WireError {
        match self {
            Self::InvalidArgument(_) => wire("invalid_argument", 400, ErrorReason::Unspecified),
            Self::Unauthenticated(_) => wire("unauthenticated", 401, ErrorReason::NotAuthorized),
            Self::NotFound => wire("not_found", 404, ErrorReason::Unspecified),
            Self::Refused(error) => wire_for(error.status(|domain| domain.status())),
            Self::Unavailable(_) => wire("unavailable", 503, ErrorReason::AuthorityUnavailable),
            Self::IndexConflict(_) => wire("already_exists", 409, ErrorReason::IdempotencyConflict),
            Self::RateLimited(_) => wire("resource_exhausted", 429, ErrorReason::RateLimited),
            Self::InvalidName { .. } => wire("invalid_argument", 400, ErrorReason::InvalidName),
            Self::Unimplemented(_) => wire("unimplemented", 501, ErrorReason::Unspecified),
        }
    }

    /// The `ErrorInfo` detail for this failure, with `method` metadata.
    #[must_use]
    pub fn error_info(&self, method: &'static str) -> ErrorInfo {
        let mut metadata = HashMap::new();
        metadata.insert("method".to_owned(), method.to_owned());
        if let Self::Refused(CommandError::StaleVersion { current }) = self {
            metadata.insert("current_version".to_owned(), current.to_string());
        }
        if let Self::Refused(CommandError::Domain(TableError::Lifecycle(error))) = self {
            let reason = match error {
                dekki_table::lifecycle::LifecycleError::InviteInactive => {
                    ErrorReason::InviteInactive
                }
                dekki_table::lifecycle::LifecycleError::HostUnavailable => {
                    ErrorReason::AuthorityUnavailable
                }
                dekki_table::lifecycle::LifecycleError::Archived
                | dekki_table::lifecycle::LifecycleError::NotArchived
                | dekki_table::lifecycle::LifecycleError::HandInProgress
                | dekki_table::lifecycle::LifecycleError::NoHandInProgress
                | dekki_table::lifecycle::LifecycleError::GameUnchanged
                | dekki_table::lifecycle::LifecycleError::NoGameSelected
                | dekki_table::lifecycle::LifecycleError::NotEnoughMembers => {
                    ErrorReason::InvalidPhase
                }
                _ => ErrorReason::Unspecified,
            };
            return ErrorInfo {
                reason: reason as i32,
                domain: "dekki.card.v1".to_owned(),
                metadata,
            };
        }
        if let Self::InvalidName { kind, reason } = self {
            metadata.insert("name_kind".to_owned(), kind.code().to_owned());
            metadata.insert("name_reason".to_owned(), reason.code().to_owned());
        }
        ErrorInfo {
            reason: self.wire().reason as i32,
            domain: "dekki.card.v1".to_owned(),
            metadata,
        }
    }
}

impl From<StoreError> for ServiceError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::NotFound => Self::NotFound,
            StoreError::AlreadyExists => {
                Self::InvalidArgument("a session with this request ID already exists".to_owned())
            }
            StoreError::Conflict => {
                Self::Unavailable("too much contention; retry the exact request".to_owned())
            }
            StoreError::IndexConflict { index, .. } => Self::IndexConflict(index),
            StoreError::LimitExceeded { counter } => Self::RateLimited(counter),
            StoreError::Unavailable(message) => Self::Unavailable(message),
        }
    }
}

/// The counter read the readiness probe uses. The value is ignored: the
/// read itself is the probe — it exercises the backend path (one document
/// read on Firestore, one `SELECT` on SQLite), so a backend outage fails
/// it. The counter is never incremented by the probe.
const READINESS_COUNTER: &str = "readiness:probe";

/// The table service: a store, a verifier, the command machine and the
/// append-only report queue (#71).
pub struct Service<St, V> {
    store: Arc<St>,
    verifier: Arc<V>,
    machine: TableMachine,
    reports: Arc<dyn ReportStore>,
}

impl<St, V> Clone for Service<St, V> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            verifier: Arc::clone(&self.verifier),
            machine: self.machine,
            reports: Arc::clone(&self.reports),
        }
    }
}

impl<St, V> Service<St, V>
where
    St: Store<SessionState, TableEvent, Principal>,
    V: Verifier,
{
    /// Build a service over `store`, verifying credentials with `verifier`.
    /// Reports go to a fresh in-memory queue; use
    /// [`Service::with_report_store`] to share or inspect one.
    #[must_use]
    pub fn new(store: St, verifier: V) -> Self {
        Self::with_report_store(store, verifier, Arc::new(MemoryReportStore::new()))
    }

    /// Build a service over `store` with an explicit report queue.
    #[must_use]
    pub fn with_report_store(store: St, verifier: V, reports: Arc<dyn ReportStore>) -> Self {
        Self {
            store: Arc::new(store),
            verifier: Arc::new(verifier),
            machine: TableMachine,
            reports,
        }
    }

    /// The append-only report queue (#71).
    #[must_use]
    pub fn report_store(&self) -> &dyn ReportStore {
        &*self.reports
    }

    /// The store, for the history reads in [`crate::history`].
    pub(crate) fn store(&self) -> &St {
        self.store.as_ref()
    }

    /// The table machine, for the account-deletion driver in
    /// [`crate::account`].
    pub(crate) fn machine(&self) -> &TableMachine {
        &self.machine
    }

    /// Verify a bearer credential into its principal.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Unauthenticated`] when no credential was presented
    /// or it did not verify.
    pub fn authenticate(&self, credential: Option<&str>) -> Result<Principal, ServiceError> {
        let credential = credential.ok_or(ServiceError::Unauthenticated(AuthError::Missing))?;
        let now_s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.verifier
            .verify(credential, now_s)
            .map_err(ServiceError::Unauthenticated)
    }

    /// The readiness probe: the store answers a read, so the binary is
    /// ready to serve. The probe read never writes: the counter value is
    /// ignored, and a backend outage surfaces as
    /// [`ServiceError::Unavailable`], which the `/readyz` route answers
    /// with 503.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Unavailable`] when the store does not answer.
    pub fn ready(&self) -> Result<(), ServiceError> {
        self.store.count(READINESS_COUNTER, 0)?;
        Ok(())
    }

    /// The store and machine, for the timer callback (`timer_gcp`).
    /// The callback runs system timeout commands against the same
    /// store the RPCs use; Rust privacy keeps those fields out of
    /// sibling modules, so this accessor is the one deliberate
    /// opening, and the only `service.rs` touch the timer work needs.
    pub(crate) fn timer_parts(&self) -> (&St, &TableMachine) {
        (&self.store, &self.machine)
    }

    /// Create a session. Retrying with the same request ID returns the
    /// same session: the session ID is derived from the creator and the
    /// request ID, and the store refuses the duplicate create.
    ///
    /// The title and display name go through name validation (#71); the
    /// canonicalized (trimmed, NFC-normalized) forms are stored.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a missing or malformed
    /// request ID, [`ServiceError::InvalidName`] for a rejected title or
    /// display name, or [`ServiceError::Unavailable`] when the store fails.
    pub fn create_session(
        &self,
        principal: &Principal,
        request: &CreateSessionRequest,
    ) -> Result<CreateSessionResponse, ServiceError> {
        let _ = parse_request_id(&request.request_id)?;
        let title = validate_name(NameKind::TableTitle, &request.title).map_err(|reason| {
            ServiceError::InvalidName {
                kind: NameKind::TableTitle,
                reason,
            }
        })?;
        let display_name =
            validate_name(NameKind::DisplayName, &request.display_name).map_err(|reason| {
                ServiceError::InvalidName {
                    kind: NameKind::DisplayName,
                    reason,
                }
            })?;
        let table = session_id_for(principal, &request.request_id);
        let state = SessionState::create(title, principal.clone(), display_name, table.0.clone());
        let head = Head::new(state, 0);
        match self.store.create(&table, head) {
            Ok(()) => {}
            Err(StoreError::AlreadyExists) => {
                // A retry of the same create: return the existing session.
            }
            Err(error) => return Err(error.into()),
        }
        let head = self.store.head(&table)?;
        Ok(CreateSessionResponse {
            session: Some(self.view(&table, &head, principal)?),
            // No join code until the #73 invites slice lands: the field stays empty.
            join_code: String::new(),
        })
    }

    /// The authorized view of one session.
    ///
    /// # Errors
    ///
    /// [`ServiceError::NotFound`] for an unknown session, or
    /// `PERMISSION_DENIED` for a non-member.
    pub fn get_session(
        &self,
        principal: &Principal,
        request: &GetSessionRequest,
    ) -> Result<GetSessionResponse, ServiceError> {
        let table = TableId(request.session_id.clone());
        let head = self.store.head(&table)?;
        Ok(GetSessionResponse {
            session: Some(self.view(&table, &head, principal)?),
        })
    }

    /// File a report about a member's display name or a table title (#71).
    /// The reporter must be a member of the session; the report carries no
    /// game state. Retrying with the same request ID returns the original
    /// report ID. At most ten reports per reporter per hour.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a malformed request ID,
    /// missing reason or over-long detail;
    /// [`ServiceError::NotFound`] for an unknown session;
    /// `PERMISSION_DENIED` for a non-member; [`ServiceError::RateLimited`]
    /// when the reporter is over quota.
    pub fn report_name(
        &self,
        principal: &Principal,
        request: &ReportNameRequest,
    ) -> Result<ReportNameResponse, ServiceError> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        self.report_name_at(principal, request, now_ms)
    }

    /// [`Service::report_name`] with an explicit clock, for tests.
    pub(crate) fn report_name_at(
        &self,
        principal: &Principal,
        request: &ReportNameRequest,
        now_ms: u64,
    ) -> Result<ReportNameResponse, ServiceError> {
        let _ = parse_request_id(&request.request_id)?;
        let reason = ReportReason::try_from(request.reason)
            .map_err(|_| ServiceError::InvalidArgument("report reason is required".to_owned()))?;
        if reason == ReportReason::Unspecified {
            return Err(ServiceError::InvalidArgument(
                "report reason is required".to_owned(),
            ));
        }
        if request.detail.chars().count() > MAX_REPORT_DETAIL_CHARS {
            return Err(ServiceError::InvalidArgument(format!(
                "detail is longer than {MAX_REPORT_DETAIL_CHARS} characters"
            )));
        }
        let table = TableId(request.session_id.clone());
        let head = self.store.head(&table)?;
        let state = &head.state;
        state
            .active_member(principal)
            .ok_or(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember,
            )))?;
        let (reported_member_id, reported_name) = if request.reported_member_id.is_empty() {
            (None, state.title.clone())
        } else {
            let member_id: u64 = request.reported_member_id.parse().map_err(|_| {
                ServiceError::InvalidArgument("reported_member_id must be a member ID".to_owned())
            })?;
            let name = state
                .display_names
                .get(&MemberId(member_id))
                .ok_or_else(|| {
                    ServiceError::InvalidArgument("reported member is not on this table".to_owned())
                })?;
            (Some(request.reported_member_id.clone()), name.clone())
        };
        let report = Report {
            report_id: report_id_for(principal, &request.request_id),
            reporter_subject: principal.subject.clone(),
            session_id: request.session_id.clone(),
            reported_member_id,
            reported_name,
            reason,
            detail: request.detail.clone(),
            created_ms: now_ms,
        };
        match self.reports.submit(report, &request.request_id, now_ms) {
            Ok(SubmitOutcome::Stored(report)) => {
                log_report(&report);
                Ok(ReportNameResponse {
                    report_id: report.report_id,
                })
            }
            Ok(SubmitOutcome::Duplicate { report_id }) => Ok(ReportNameResponse { report_id }),
            Err(ReportStoreError::RateLimited) => {
                Err(ServiceError::RateLimited("reports".to_owned()))
            }
        }
    }

    /// Apply one command to a session, with receipt replay on retry.
    ///
    /// # Errors
    ///
    /// [`ServiceError::NotFound`], a [`ServiceError::Refused`] refusal, or
    /// [`ServiceError::Unavailable`] when the store fails.
    pub fn apply_command(
        &self,
        principal: &Principal,
        request: &ApplyCommandRequest,
    ) -> Result<ApplyCommandResponse, ServiceError> {
        let request_id = parse_request_id(&request.request_id)?;
        let command = command_for(request)?;
        // A committed hand start is the "hands" counter the cost
        // dashboard divides by (#101): replays do not count twice.
        let is_begin_hand = matches!(command, TableCommand::BeginHand);
        let table = TableId(request.session_id.clone());
        let store_request = Request {
            key: ReceiptKey {
                principal: principal.clone(),
                request_id,
            },
            digest: command_digest(request),
            expected_version: request.expected_state_version,
            expected_turn_token: request.expected_turn_token,
            authority_epoch: request.authority_epoch,
            command,
        };
        let ctx = new_context();
        let outcome = execute(&*self.store, &self.machine, &table, &store_request, &ctx)?;
        let committed = matches!(outcome, Outcome::Committed(_));
        let receipt = match outcome {
            Outcome::Committed(commit) => commit.receipt,
            Outcome::Replayed(receipt) => receipt,
            Outcome::Refused(error) => return Err(ServiceError::Refused(error)),
        };
        if is_begin_hand && committed {
            logging::emit(
                "hand_started",
                &[("table", json!(logging::table_hash(&request.session_id)))],
            );
        }
        let head = self.store.head(&table)?;
        Ok(ApplyCommandResponse {
            committed_state_version: receipt.committed_version,
            committed_event_cursor: receipt.end_cursor.saturating_sub(1),
            session: Some(self.view(&table, &head, principal)?),
        })
    }

    /// Page events after a cursor, or a fresh snapshot when the cursor has
    /// fallen out of the retained log.
    ///
    /// # Errors
    ///
    /// [`ServiceError::NotFound`], or `PERMISSION_DENIED` for a non-member.
    pub fn read_events(
        &self,
        principal: &Principal,
        request: &ReadEventsRequest,
    ) -> Result<ReadEventsResponse, ServiceError> {
        let table = TableId(request.session_id.clone());
        let head = self.store.head(&table)?;
        let view = self.view(&table, &head, principal)?;
        let limit = clamp_limit(Some(request.limit));
        match self
            .store
            .events_after(&table, request.after_cursor, limit)?
        {
            Page::Events {
                events,
                next_cursor,
                more,
            } => {
                let head_version = head.version;
                let reached_head = !more;
                Ok(ReadEventsResponse {
                    events: events
                        .iter()
                        .map(|sequenced| event_view(sequenced, head_version, &table.0))
                        .collect(),
                    next_cursor,
                    has_more: more,
                    reset_snapshot: None,
                    head_view: reached_head.then_some(view),
                })
            }
            Page::Reset { .. } => Ok(ReadEventsResponse {
                events: vec![],
                next_cursor: head.next_cursor.saturating_sub(1),
                has_more: false,
                reset_snapshot: Some(view),
                head_view: None,
            }),
        }
    }

    /// The authorized view of `head`, or `PERMISSION_DENIED` for a
    /// non-member. The join code is only visible to the owner, and stays
    /// empty until the #73 invites slice lands.
    fn view(
        &self,
        table: &TableId,
        head: &Head<SessionState>,
        viewer: &Principal,
    ) -> Result<SessionView, ServiceError> {
        let state = &head.state;
        let lifecycle = state.lifecycle();
        let viewer_member =
            state
                .active_member(viewer)
                .ok_or(ServiceError::Refused(CommandError::Domain(
                    TableError::NotMember,
                )))?;
        let members = lifecycle
            .members()
            .iter()
            .map(|member| MemberView {
                member_id: member.0.to_string(),
                display_name: state.display_names.get(member).cloned().unwrap_or_default(),
                seat_number: state.seating.as_ref().and_then(|seating| {
                    seating
                        .seats()
                        .iter()
                        .position(|seat| seat == &Some(*member))
                        .map(|index| index as u32 + 1)
                }),
                // Stacks land with chips (#63): the ledger holds them.
                stack: state.chips.stack(*member),
                ready: state.ready.get(member).copied().unwrap_or(false),
            })
            .collect();
        Ok(SessionView {
            session_id: table.0.clone(),
            title: state.title.clone(),
            state_version: head.version,
            event_cursor: head.next_cursor.saturating_sub(1),
            authority_epoch: head.authority_epoch,
            authority: dekki_proto::v1::Authority::Cloud as i32,
            phase: wire_phase(lifecycle.phase()) as i32,
            owner_member_id: lifecycle.owner().0.to_string(),
            viewer_member_id: viewer_member.0.to_string(),
            members,
            selected_rules: state.selected_rules.clone(),
            // No live hand view exists yet (#73 game-flow slice): until it
            // lands there is no HandView to carry a turn deadline. When it
            // does, `turn_deadline_unix_ms` comes from the machine's
            // `active_deadline` (crates/service/src/timer_gcp.rs), which
            // reports no active deadline until the host timer lands (#75) —
            // so the field stays absent, meaning "no timer", never an
            // invented deadline.
            active_hand: None,
            join_code: None,
            default_stack: state.chips.default_stack(),
            game_run_id: state.game_run_id.clone(),
            game_scores: vec![],
        })
    }
}

/// Parse a client request ID (a UUID) into its 128-bit value.
pub(crate) fn parse_request_id(raw: &str) -> Result<RequestId, ServiceError> {
    let hex: String = raw.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ServiceError::InvalidArgument(
            "request_id must be a UUID".to_owned(),
        ));
    }
    u128::from_str_radix(&hex, 16)
        .map(RequestId)
        .map_err(|_| ServiceError::InvalidArgument("request_id must be a UUID".to_owned()))
}

/// The session ID for a create: the first 128 bits of the SHA-256 of the
/// creator's subject and request ID, hex-encoded. Retries derive the same
/// ID, so the store's duplicate-create refusal makes the create idempotent.
fn session_id_for(principal: &Principal, request_id: &str) -> TableId {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:create-session:v1");
    hasher.update([0]);
    hasher.update(principal.subject.as_bytes());
    hasher.update([0]);
    hasher.update(request_id.as_bytes());
    let digest = hasher.finalize();
    let mut id = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        id.push_str(&format!("{byte:02x}"));
    }
    TableId(id)
}

/// The report ID for a filing: the first 128 bits of the SHA-256 of the
/// reporter's subject and request ID, hex-encoded. Retries derive the same
/// ID, so the queue's idempotency key and the returned ID agree.
fn report_id_for(principal: &Principal, request_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:report-name:v1");
    hasher.update([0]);
    hasher.update(principal.subject.as_bytes());
    hasher.update([0]);
    hasher.update(request_id.as_bytes());
    let digest = hasher.finalize();
    let mut id = String::with_capacity(32);
    for byte in digest.iter().take(16) {
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

/// The payload digest for an apply: SHA-256 over the request re-encoded
/// with only the command `oneof` set, matching the processor's contract
/// that the digest covers the encoded command only.
fn command_digest(request: &ApplyCommandRequest) -> PayloadDigest {
    let bare = ApplyCommandRequest {
        session_id: String::new(),
        request_id: String::new(),
        expected_state_version: 0,
        authority_epoch: 0,
        expected_turn_token: 0,
        command: request.command.clone(),
    };
    PayloadDigest(Sha256::digest(bare.encode_to_vec()).into())
}

/// A fresh per-request context: wall-clock time and request entropy.
pub(crate) fn new_context() -> Context {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut seed = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut seed);
    Context { now_ms, seed }
}

/// Map a wire command onto the machine command, or `UNIMPLEMENTED` for the
/// slices still to land.
fn command_for(request: &ApplyCommandRequest) -> Result<TableCommand, ServiceError> {
    use apply_command_request::Command as Wire;
    let unimplemented = |name: &'static str| ServiceError::Unimplemented(name);
    match &request.command {
        Some(Wire::SelectGame(rules)) => Ok(TableCommand::SelectGame {
            rules: rules.clone(),
        }),
        Some(Wire::StartHand(_)) => Ok(TableCommand::BeginHand),
        Some(Wire::EndHand(_)) => Ok(TableCommand::EndHand),
        Some(Wire::RotateInvite(_)) => Ok(TableCommand::RotateInvite),
        Some(Wire::Archive(_)) => Ok(TableCommand::Archive),
        Some(Wire::Restore(_)) => Ok(TableCommand::Restore),
        Some(Wire::LeaveSession(_)) => Ok(TableCommand::Leave),
        Some(Wire::RemoveMember(request)) => {
            let member = request
                .member_id
                .parse::<u64>()
                .map(MemberId)
                .map_err(|_| {
                    ServiceError::InvalidArgument(
                        "member_id must be a numeric member ID".to_owned(),
                    )
                })?;
            Ok(TableCommand::RemoveMember { member })
        }
        Some(Wire::SetSeat(change)) => {
            let member = change.member_id.parse::<u64>().map(MemberId).map_err(|_| {
                ServiceError::InvalidArgument("member_id must be a numeric member ID".to_owned())
            })?;
            let seat = change
                .seat_number
                .map(|number| {
                    u8::try_from(number).map_err(|_| {
                        ServiceError::InvalidArgument("seat_number out of range".to_owned())
                    })
                })
                .transpose()?;
            Ok(TableCommand::SetSeat { member, seat })
        }
        Some(Wire::SetReady(ready)) => Ok(TableCommand::SetReady { ready: ready.ready }),
        Some(Wire::AdjustStack(change)) => {
            let adjustment = chip_adjustment(change)?;
            Ok(TableCommand::AdjustStack {
                member: adjustment.member,
                kind: adjustment.kind,
                amount: adjustment.amount,
                note: adjustment.note,
            })
        }
        Some(Wire::Act(_)) => Err(unimplemented("act: game flow lands in the next #73 slice")),
        Some(Wire::SetDefaultStack(amount)) => {
            Ok(TableCommand::SetDefaultStack { amount: *amount })
        }
        Some(Wire::BulkAdjustStack(batch)) => {
            let mut adjustments = Vec::with_capacity(batch.adjustments.len());
            for change in &batch.adjustments {
                adjustments.push(chip_adjustment(change)?);
            }
            Ok(TableCommand::BulkAdjustStack { adjustments })
        }
        None => Err(ServiceError::InvalidArgument("missing command".to_owned())),
    }
}

/// Map one wire stack adjustment onto the table crate's form: a numeric
/// member ID, a known kind, and the signed delta with the host's reason.
fn chip_adjustment(change: &AdjustStack) -> Result<Adjustment, ServiceError> {
    let member = change.member_id.parse::<u64>().map(MemberId).map_err(|_| {
        ServiceError::InvalidArgument("member_id must be a numeric member ID".to_owned())
    })?;
    let kind = match ProtoAdjustKind::try_from(change.kind) {
        Ok(ProtoAdjustKind::Grant) => LedgerAdjustKind::Grant,
        Ok(ProtoAdjustKind::Correction) => LedgerAdjustKind::Correction,
        Ok(ProtoAdjustKind::Removal) => LedgerAdjustKind::Removal,
        _ => {
            return Err(ServiceError::InvalidArgument(
                "kind must be grant, correction or removal".to_owned(),
            ));
        }
    };
    Ok(Adjustment {
        member,
        kind,
        amount: change.delta,
        note: change.reason.clone(),
    })
}

/// The wire event for one stored event.
///
/// The per-event state version is the head version at read time: the store
/// keeps cursors, not the version each event committed at. A follow-up can
/// record the committed version alongside each event if clients need it
/// exactly.
fn event_view(
    sequenced: &dekki_table::command::Sequenced<TableEvent>,
    head_version: u64,
    session_id: &str,
) -> EventView {
    use event_view::Event as Wire;
    let event = match &sequenced.event {
        TableEvent::SessionChanged => Wire::SessionChanged(dekki_proto::v1::SessionChanged {}),
        TableEvent::GameSelected { rules, game_run_id } => Wire::GameSelected(GameSelected {
            rules: Some(rules.clone()),
            game_run_id: game_run_id.clone(),
        }),
        TableEvent::HandStarted { rules, .. } => Wire::HandStarted(HandStarted {
            rules: Some(rules.clone()),
            shuffle_commitment: vec![],
        }),
        // A host adjustment between hands carries no hand: the ledger's
        // hand flag is unset until game flow drives it.
        TableEvent::ChipAdjusted { entry } => {
            Wire::ChipEntry(chip_entry(session_id, entry, None, sequenced.cursor))
        }
        // The default stack moves no chips; the session view carries it.
        TableEvent::DefaultStackSet { .. } => {
            Wire::SessionChanged(dekki_proto::v1::SessionChanged {})
        }
    };
    EventView {
        cursor: sequenced.cursor,
        state_version: head_version,
        hand_id: None,
        event: Some(event),
    }
}

/// A structured log line for a filed report: everything ops needs to
/// triage it — report ID, reported member, reported name, reason and
/// detail — plus truncated hashes of the session (the table) and
/// reporter for correlation with the RPC access logs. The raw session
/// ID never appears: it is the table ID, and table IDs appear only as
/// truncated hashes (see `logging.rs`). Tokens, invite codes and cards
/// are never logged: the free-text `detail` passes through the
/// redaction scrubber first. The reported name stays: the log line is
/// the ops queue for the MVP (see `docs/runbooks/reports.md`); the
/// in-memory queue behind it is what makes retries idempotent and
/// rate-limited.
fn log_report(report: &Report) {
    let digest = Sha256::digest(report.session_id.as_bytes());
    let mut table = String::with_capacity(12);
    for byte in digest.iter().take(6) {
        table.push_str(&format!("{byte:02x}"));
    }
    let reporter_digest = Sha256::digest(report.reporter_subject.as_bytes());
    let mut reporter = String::with_capacity(12);
    for byte in reporter_digest.iter().take(6) {
        reporter.push_str(&format!("{byte:02x}"));
    }
    logging::emit(
        "report_filed",
        &[
            ("report_id", json!(report.report_id)),
            ("table", json!(table)),
            ("reporter", json!(reporter)),
            ("reported_member_id", json!(report.reported_member_id)),
            ("reported_name", json!(report.reported_name)),
            ("reason", json!(report.reason.as_str_name())),
            ("detail", json!(logging::scrub_text(&report.detail))),
        ],
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::safety::reports::MAX_REPORTS_PER_HOUR;
    use dekki_auth::PrincipalKind;
    use dekki_store::MemoryStore;

    fn principal(subject: &str) -> Principal {
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind: PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        }
    }

    #[test]
    fn request_ids_parse_as_uuids() {
        let parsed =
            parse_request_id("123e4567-e89b-12d3-a456-426614174000").expect("a UUID parses");
        assert_eq!(parsed, RequestId(0x123e4567_e89b_12d3_a456_426614174000));
        assert!(parse_request_id("not-a-uuid").is_err());
        assert!(parse_request_id("").is_err());
    }

    #[test]
    fn session_ids_are_stable_for_a_create_retry() {
        let owner = principal("owner");
        let first = session_id_for(&owner, "123e4567-e89b-12d3-a456-426614174000");
        let second = session_id_for(&owner, "123e4567-e89b-12d3-a456-426614174000");
        assert_eq!(first, second);
        let other = session_id_for(
            &principal("someone-else"),
            "123e4567-e89b-12d3-a456-426614174000",
        );
        assert_ne!(first, other);
    }

    #[test]
    fn command_digests_cover_only_the_command() {
        let select = ApplyCommandRequest {
            session_id: "session".to_owned(),
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            expected_state_version: 3,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::StartHand(
                dekki_proto::v1::Empty {},
            )),
        };
        let mut other = select.clone();
        other.expected_state_version = 4;
        other.session_id = "other-session".to_owned();
        assert_eq!(command_digest(&select), command_digest(&other));
        let different = ApplyCommandRequest {
            command: Some(apply_command_request::Command::Archive(
                dekki_proto::v1::Empty {},
            )),
            ..select.clone()
        };
        assert_ne!(command_digest(&select), command_digest(&different));
    }

    #[test]
    fn end_hand_wire_command_maps_to_machine_command() {
        let request = ApplyCommandRequest {
            session_id: "session".to_owned(),
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            expected_state_version: 3,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::EndHand(
                dekki_proto::v1::Empty {},
            )),
        };
        assert_eq!(
            command_for(&request).expect("end_hand maps"),
            TableCommand::EndHand
        );
    }

    #[test]
    fn remove_member_wire_command_maps_to_machine_command() {
        let request = ApplyCommandRequest {
            session_id: "session".to_owned(),
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            expected_state_version: 3,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::RemoveMember(
                dekki_proto::v1::RemoveMember {
                    member_id: "2".to_owned(),
                },
            )),
        };
        assert_eq!(
            command_for(&request).expect("remove_member maps"),
            TableCommand::RemoveMember {
                member: MemberId(2),
            }
        );
        let bad = ApplyCommandRequest {
            command: Some(apply_command_request::Command::RemoveMember(
                dekki_proto::v1::RemoveMember {
                    member_id: "guest".to_owned(),
                },
            )),
            ..request.clone()
        };
        assert!(matches!(
            command_for(&bad),
            Err(ServiceError::InvalidArgument(_))
        ));
    }

    #[test]
    fn error_info_carries_stale_version() {
        let error = ServiceError::Refused(CommandError::StaleVersion { current: 5 });
        let info = error.error_info("ApplyCommand");
        assert_eq!(info.reason, ErrorReason::StaleVersion as i32);
        assert_eq!(info.metadata["current_version"], "5");
        assert_eq!(info.metadata["method"], "ApplyCommand");
    }

    #[test]
    fn create_is_idempotent_for_the_same_request() {
        let store = MemoryStore::default();
        let verifier = dekki_auth::TestVerifier;
        let service = Service::new(store, verifier);
        let owner = principal("owner");
        let request = CreateSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            title: "Friday".to_owned(),
            display_name: "Owner".to_owned(),
        };
        let first = service
            .create_session(&owner, &request)
            .expect("create succeeds");
        let second = service
            .create_session(&owner, &request)
            .expect("retry returns the same session");
        assert_eq!(first, second);
    }

    #[test]
    fn non_member_cannot_read_a_session() {
        let store = MemoryStore::default();
        let service = Service::new(store, dekki_auth::TestVerifier);
        let owner = principal("owner");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("view").session_id;
        let refused =
            service.get_session(&principal("stranger"), &GetSessionRequest { session_id });
        assert!(matches!(
            refused,
            Err(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember
            )))
        ));
    }

    #[test]
    fn create_rejects_invalid_names_with_a_reason() {
        let store = MemoryStore::default();
        let service = Service::new(store, dekki_auth::TestVerifier);
        let owner = principal("owner");
        let base = CreateSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            title: "Friday".to_owned(),
            display_name: "Owner".to_owned(),
        };
        let bad_name = CreateSessionRequest {
            display_name: "fuck".to_owned(),
            ..base.clone()
        };
        let refused = service
            .create_session(&owner, &bad_name)
            .expect_err("blocked display name");
        assert_eq!(
            refused,
            ServiceError::InvalidName {
                kind: NameKind::DisplayName,
                reason: NameRejection::BlockedWord,
            }
        );
        let info = refused.error_info("CreateSession");
        assert_eq!(info.reason, ErrorReason::InvalidName as i32);
        assert_eq!(info.metadata["name_kind"], "display_name");
        assert_eq!(info.metadata["name_reason"], "blocked_word");
        assert_eq!(info.metadata["method"], "CreateSession");

        let empty_title = CreateSessionRequest {
            title: "  ".to_owned(),
            ..base.clone()
        };
        assert_eq!(
            service
                .create_session(&owner, &empty_title)
                .expect_err("empty title"),
            ServiceError::InvalidName {
                kind: NameKind::TableTitle,
                reason: NameRejection::Empty,
            }
        );

        // A valid name is stored canonicalized (trimmed + NFC).
        let canonical = CreateSessionRequest {
            title: "  Friday  ".to_owned(),
            display_name: "Cafe\u{301}".to_owned(),
            ..base.clone()
        };
        let created = service
            .create_session(&owner, &canonical)
            .expect("canonical create");
        let view = created.session.expect("view");
        assert_eq!(view.title, "Friday");
        assert_eq!(view.members[0].display_name, "Café");
    }

    fn session_for_reporting(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
    ) -> String {
        let owner = principal("owner");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        created.session.expect("view").session_id
    }

    fn report_request(session_id: &str, request_id: &str) -> ReportNameRequest {
        ReportNameRequest {
            request_id: request_id.to_owned(),
            session_id: session_id.to_owned(),
            reported_member_id: String::new(),
            reason: ReportReason::OffensiveName as i32,
            detail: "rude title".to_owned(),
        }
    }

    #[test]
    fn report_name_files_and_replays() {
        let store = MemoryStore::default();
        let service = Service::new(store, dekki_auth::TestVerifier);
        let session_id = session_for_reporting(&service);
        let owner = principal("owner");

        // Reporting the table title snapshots the title.
        let request = report_request(&session_id, "123e4567-e89b-12d3-a456-426614174001");
        let filed = service
            .report_name_at(&owner, &request, 1_000)
            .expect("report files");
        assert!(!filed.report_id.is_empty());
        let retried = service
            .report_name_at(&owner, &request, 2_000)
            .expect("retry answers");
        assert_eq!(retried, filed);
        assert_eq!(service.report_store().list(10).len(), 1);
        let stored = &service.report_store().list(10)[0];
        assert_eq!(stored.reported_name, "Friday");
        assert_eq!(stored.reported_member_id, None);
        assert_eq!(stored.reason, ReportReason::OffensiveName);

        // Reporting a member snapshots their display name (owner is
        // member 1).
        let member_report = ReportNameRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174002".to_owned(),
            reported_member_id: "1".to_owned(),
            ..request.clone()
        };
        let filed_member = service
            .report_name_at(&owner, &member_report, 3_000)
            .expect("member report files");
        assert_ne!(filed_member.report_id, filed.report_id);
        assert_eq!(service.report_store().list(10)[0].reported_name, "Owner");

        // A non-member cannot report.
        let refused = service.report_name_at(
            &principal("stranger"),
            &report_request(&session_id, "123e4567-e89b-12d3-a456-426614174003"),
            4_000,
        );
        assert!(matches!(
            refused,
            Err(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember
            )))
        ));

        // Unknown session, unknown member, missing reason and over-long
        // detail are all refused before anything is stored.
        let queued = service.report_store().list(10).len();
        assert!(matches!(
            service.report_name_at(
                &owner,
                &report_request("no-such-session", "123e4567-e89b-12d3-a456-426614174004"),
                4_000,
            ),
            Err(ServiceError::NotFound)
        ));
        let unknown_member = ReportNameRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174005".to_owned(),
            reported_member_id: "99".to_owned(),
            ..request.clone()
        };
        assert!(matches!(
            service.report_name_at(&owner, &unknown_member, 4_000),
            Err(ServiceError::InvalidArgument(_))
        ));
        let no_reason = ReportNameRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174006".to_owned(),
            reason: ReportReason::Unspecified as i32,
            ..request.clone()
        };
        assert!(matches!(
            service.report_name_at(&owner, &no_reason, 4_000),
            Err(ServiceError::InvalidArgument(_))
        ));
        let long_detail = ReportNameRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174007".to_owned(),
            detail: "x".repeat(MAX_REPORT_DETAIL_CHARS + 1),
            ..request.clone()
        };
        assert!(matches!(
            service.report_name_at(&owner, &long_detail, 4_000),
            Err(ServiceError::InvalidArgument(_))
        ));
        assert_eq!(service.report_store().list(10).len(), queued);
    }

    #[test]
    fn rpc_log_line_carries_request_id_and_hashes_table_id() {
        let line = rpc_log_line(
            "CreateSession",
            Some("session-abc"),
            Some("123e4567-e89b-12d3-a456-426614174000"),
            "ok",
            7,
        );
        assert_eq!(line["event"], "rpc");
        assert_eq!(line["method"], "CreateSession");
        assert_eq!(line["request_id"], "123e4567-e89b-12d3-a456-426614174000");
        assert_eq!(line["code"], "ok");
        assert_eq!(line["latency_ms"], 7);
        // The table ID is a truncated hash, never the raw ID.
        let table = line["table"].as_str().expect("table hash");
        assert_eq!(table.len(), 12);
        assert!(table.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(!line.to_string().contains("session-abc"));
        // Reads carry no request ID.
        let read = rpc_log_line("GetSession", Some("session-abc"), None, "ok", 1);
        assert!(read["request_id"].is_null());
        assert_eq!(read["table"], line["table"], "same table, same hash");
        assert!(rpc_log_line("GetSession", None, None, "ok", 1)["table"].is_null());
    }

    #[test]
    fn rpc_log_line_never_carries_codes_tokens_or_cards() {
        // A join code as the table ID: the line must hold only the table hash
        // and the (UUID-shaped) request ID, never the raw code. The request
        // ID is echoed verbatim, so the field must hold exactly the UUID
        // passed — nothing smuggled alongside it — and callers must only
        // pass UUID-shaped IDs.
        let line = rpc_log_line(
            "ResolveInvite",
            Some("ABCD-EFGH"),
            Some("123e4567-e89b-12d3-a456-426614174000"),
            "ok",
            3,
        );
        let serialized = line.to_string();
        assert!(!serialized.contains("ABCD-EFGH"));
        assert!(!serialized.contains("Bearer"));
        assert_eq!(
            line["request_id"], "123e4567-e89b-12d3-a456-426614174000",
            "request ID echoed exactly, nothing else in the field"
        );
        assert!(serialized.contains("123e4567-e89b-12d3-a456-426614174000"));
    }

    #[test]
    fn report_rate_limit_is_per_reporter() {
        let store = MemoryStore::default();
        let service = Service::new(store, dekki_auth::TestVerifier);
        let session_id = session_for_reporting(&service);
        let owner = principal("owner");
        for i in 0..MAX_REPORTS_PER_HOUR {
            let request = report_request(
                &session_id,
                &format!("123e4567-e89b-12d3-a456-42661417{i:04}"),
            );
            service
                .report_name_at(&owner, &request, 1_000)
                .unwrap_or_else(|error| panic!("report {i} files: {error}"));
        }
        let over = service.report_name_at(
            &owner,
            &report_request(&session_id, "123e4567-e89b-12d3-a456-426614175000"),
            1_001,
        );
        assert_eq!(over, Err(ServiceError::RateLimited("reports".to_owned())));
        assert_eq!(
            over.expect_err("rate limited").wire().code,
            "resource_exhausted"
        );
    }
}
