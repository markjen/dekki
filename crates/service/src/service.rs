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
//! Slices still to land in #73: seating (`set_seat`, `set_ready`),
//! chips (`adjust_stack`, `set_default_stack`, `bulk_adjust_stack`), game
//! flow (`act`, hand views), and invites (`ResolveInvite`, `JoinSession`,
//! blocked on #60/#175). Those RPCs answer `UNIMPLEMENTED` until then.
//!
//! [`CardTableService`]: dekki_proto::v1

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use dekki_auth::{AuthError, Principal, Verifier};
use dekki_proto::{
    prost::Message,
    v1::{
        ApplyCommandRequest, ApplyCommandResponse, CreateSessionRequest, CreateSessionResponse,
        ErrorInfo, ErrorReason, EventView, GameSelected, GetSessionRequest, GetSessionResponse,
        HandStarted, MemberView, ReadEventsRequest, ReadEventsResponse, SessionView,
        apply_command_request, event_view,
    },
};
use dekki_store::{Outcome, Page, Store, StoreError, TableId, clamp_limit, execute};
use dekki_table::{
    StatusClass,
    command::{CommandError, Context, Head, PayloadDigest, ReceiptKey, Request, RequestId},
};
use rand::RngCore;
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::machine::{
    SessionState, TableCommand, TableError, TableEvent, TableMachine, wire_phase,
};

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

/// The table service: a store, a verifier and the command machine.
pub struct Service<St, V> {
    store: Arc<St>,
    verifier: Arc<V>,
    machine: TableMachine,
}

impl<St, V> Clone for Service<St, V> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            verifier: Arc::clone(&self.verifier),
            machine: self.machine,
        }
    }
}

impl<St, V> Service<St, V>
where
    St: Store<SessionState, TableEvent, Principal>,
    V: Verifier,
{
    /// Build a service over `store`, verifying credentials with `verifier`.
    #[must_use]
    pub fn new(store: St, verifier: V) -> Self {
        Self {
            store: Arc::new(store),
            verifier: Arc::new(verifier),
            machine: TableMachine,
        }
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

    /// Create a session. Retrying with the same request ID returns the
    /// same session: the session ID is derived from the creator and the
    /// request ID, and the store refuses the duplicate create.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a missing or malformed
    /// request ID, or [`ServiceError::Unavailable`] when the store fails.
    pub fn create_session(
        &self,
        principal: &Principal,
        request: &CreateSessionRequest,
    ) -> Result<CreateSessionResponse, ServiceError> {
        let _ = parse_request_id(&request.request_id)?;
        let table = session_id_for(principal, &request.request_id);
        let state = SessionState::create(
            request.title.clone(),
            principal.clone(),
            request.display_name.clone(),
        );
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
            // No join code until invites land (#60): the field stays empty.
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
        let receipt = match outcome {
            Outcome::Committed(commit) => commit.receipt,
            Outcome::Replayed(receipt) => receipt,
            Outcome::Refused(error) => return Err(ServiceError::Refused(error)),
        };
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
                        .map(|sequenced| event_view(sequenced, head_version))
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
    /// empty until invites land (#60).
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
                seat_number: None,
                // Stacks land with chips (#63); every member starts at 0.
                stack: 0,
                ready: false,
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
            active_hand: None,
            join_code: None,
            default_stack: state.default_stack,
            game_run_id: state.game_run_id.clone(),
            game_scores: vec![],
        })
    }
}

/// Parse a client request ID (a UUID) into its 128-bit value.
fn parse_request_id(raw: &str) -> Result<RequestId, ServiceError> {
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
fn new_context() -> Context {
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
        Some(Wire::RotateInvite(_)) => Ok(TableCommand::RotateInvite),
        Some(Wire::Archive(_)) => Ok(TableCommand::Archive),
        Some(Wire::Restore(_)) => Ok(TableCommand::Restore),
        Some(Wire::LeaveSession(_)) => Ok(TableCommand::Leave),
        Some(Wire::SetSeat(_)) => Err(unimplemented(
            "set_seat: seating lands in the next #73 slice",
        )),
        Some(Wire::SetReady(_)) => Err(unimplemented(
            "set_ready: seating lands in the next #73 slice",
        )),
        Some(Wire::AdjustStack(_)) => Err(unimplemented("adjust_stack: chips land with #63")),
        Some(Wire::Act(_)) => Err(unimplemented("act: game flow lands in the next #73 slice")),
        Some(Wire::SetDefaultStack(_)) => {
            Err(unimplemented("set_default_stack: chips land with #63"))
        }
        Some(Wire::BulkAdjustStack(_)) => {
            Err(unimplemented("bulk_adjust_stack: chips land with #63"))
        }
        None => Err(ServiceError::InvalidArgument("missing command".to_owned())),
    }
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
    };
    EventView {
        cursor: sequenced.cursor,
        state_version: head_version,
        hand_id: None,
        event: Some(event),
    }
}

/// A structured log line for one RPC: method, outcome, latency. Table IDs
/// are logged as a truncated hash, and tokens, codes and cards never are.
pub fn log_rpc(method: &'static str, table_id: Option<&str>, code: &str, latency_ms: u128) {
    let table = table_id.map(|id| {
        let digest = Sha256::digest(id.as_bytes());
        let mut hash = String::with_capacity(12);
        for byte in digest.iter().take(6) {
            hash.push_str(&format!("{byte:02x}"));
        }
        hash
    });
    let line = json!({
        "event": "rpc",
        "method": method,
        "table": table,
        "code": code,
        "latency_ms": latency_ms,
    });
    println!("{line}");
}

#[cfg(test)]
mod tests {
    use super::*;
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
}
