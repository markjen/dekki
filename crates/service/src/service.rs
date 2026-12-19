//! The table service: authenticated [`CardTableService`] RPCs over the
//! store and the command processor.
//!
//! The service owns no durable state beyond the store (presence/Away
//! marks, #75, are per-process display state): every mutation goes
//! through [`dekki_store::execute`] against [`TableMachine`], so a lost
//! response is recovered by retrying the exact request (the receipt replays
//! it). Session IDs are derived deterministically from the creator and
//! their request ID, so retrying `CreateSession` with the same request ID
//! returns the same session instead of creating a duplicate.
//!
//! Slices still to land in #73: the SQLite serde leg (blocked on the
//! #276 codec decision) and the real `GetRuleCatalog` / entrypoint
//! (blocked on the game modules and #290). Seating (`set_seat`,
//! `set_ready`) landed in slice 2; chips (`adjust_stack`,
//! `set_default_stack`, `bulk_adjust_stack`, #63) landed in slice 3;
//! game flow (`act`, hand views, turn tokens) landed in the game-flow
//! slice: `BeginHand` starts the run's flow and deals, `Act` applies one
//! game action through the module, and `GetSession` / `ApplyCommand`
//! views carry the live hand. Invites landed in this slice:
//! `CreateSession` mints a real join code, `ResolveInvite` resolves it
//! without joining, and `JoinSession` admits a member under it
//! (`spec/InviteLimits.tla`, `spec/StoreIndexes.tla`).
//!
//! [`CardTableService`]: dekki_proto::v1

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use dekki_auth::{AuthError, Principal, Verifier};
use dekki_game_bigtwo::Action as BigTwoAction;
use dekki_game_euchre::Action as EuchreAction;
use dekki_game_hearts::Action as HeartsAction;
use dekki_game_holdem::Action as HoldemAction;
use dekki_invite::{
    Buckets, FAILURE_INDEX, FailureWindow, GuessDecision, INVITE_INDEX, InviteCode, InviteEnvelope,
    InviteGeneration, InviteIndexTags, Kms, KmsError, LocalKms, PresentedCode, ResolvedInvite,
    code_bucket_key, decide_guess, ip_bucket_key, reindex_ops, reserve_ops, tag_key,
};
use dekki_ledger::AdjustKind as LedgerAdjustKind;
use dekki_proto::{
    prost::Message,
    v1::{
        AdjustKind as ProtoAdjustKind, AdjustStack, ApplyCommandRequest, ApplyCommandResponse,
        Authority, BlockMemberRequest, BlockMemberResponse, CreateSessionRequest,
        CreateSessionResponse, ErrorInfo, ErrorReason, EventView, GameSelected, GetSessionRequest,
        GetSessionResponse, HandStarted, JoinSessionRequest, JoinSessionResponse, MemberView,
        ReadEventsRequest, ReadEventsResponse, ReportNameRequest, ReportNameResponse, ReportReason,
        ResolveInviteRequest, ResolveInviteResponse, SessionView, TurnCommand,
        UnblockMemberRequest, UnblockMemberResponse, apply_command_request, event_view,
    },
};
use dekki_rules_core::{Card, Seat};
use dekki_store::{
    IndexOp, MAX_CONFLICT_RETRIES, Outcome, Page, Store, StoreError, TableId, clamp_limit,
    execute_indexed,
};
use dekki_table::{
    StatusClass,
    chips::Adjustment,
    command::{
        CommandError, Context, Decision, Head, PayloadDigest, ReceiptKey, Request, RequestId,
        process,
    },
    lifecycle::{MemberId, Phase},
    projection::{chip_entry, hand_id_for},
    timer::presence::{PresenceSnapshot, PresenceTracker},
};
use rand::RngCore;
use serde_json::json;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::{
    account::deletion::IdentityDeleter,
    accounts::{AccountMembership, accounts_ops, put_op},
    flow::{TurnAction, card_from_proto, suit_from_proto},
    jwks_refresh::JwksRefresher,
    logging,
    machine::{
        ComputerTurn, MintedInvite, PresenceSync, SessionState, TableCommand, TableError,
        TableEvent, TableMachine, wire_phase,
    },
    safety::{
        blocks::{MAX_BLOCKS, blocked_principals, is_blocked, set_blocked},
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
    /// The presented invite code is not the session's active invite:
    /// wrong, malformed, rotated or expired. A counted failure
    /// presents the same way, so a guesser is never told the guess
    /// was charged.
    #[error("the invite is not active")]
    InviteInactive,
    /// A join was refused because a block stands between the joiner
    /// and a member of the table (#71). The direction is never
    /// revealed: the same error answers whether the joiner blocked a
    /// member or a member blocked the joiner.
    #[error("you can't join this table")]
    Blocked,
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
            Self::InviteInactive => wire("failed_precondition", 400, ErrorReason::InviteInactive),
            Self::Blocked => wire("permission_denied", 403, ErrorReason::BlockedMember),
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
        if let Self::Refused(CommandError::Domain(TableError::Flow(refusal))) = self {
            return ErrorInfo {
                reason: refusal.reason as i32,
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

impl From<KmsError> for ServiceError {
    fn from(_error: KmsError) -> Self {
        // `KmsError` carries no secrets, but the wire message stays
        // fixed: a caller cannot act on the distinction, and the
        // distinction is visible in the server log if the call site
        // records it.
        Self::Unavailable("invite cryptography failed".to_owned())
    }
}

/// An ephemeral `LocalKms` for `Service::new`: fresh random keys per
/// process, index version 1. See `Service::new` — production must
/// replace it with `with_invite_kms`.
fn ephemeral_invite_kms() -> LocalKms {
    let mut rng = rand::thread_rng();
    let mut index_key = Zeroizing::new([0; 32]);
    let mut wrapping_key = Zeroizing::new([0; 32]);
    rng.fill_bytes(index_key.as_mut());
    rng.fill_bytes(wrapping_key.as_mut());
    LocalKms::new([(1, index_key)], wrapping_key).expect("fresh random keys are valid")
}

/// A sized `Kms` over any boxed implementation. The invite crate's
/// functions take `&impl Kms` (sized), so a bare `Arc<dyn Kms>` cannot
/// be passed to them; this wrapper delegates and keeps the service
/// able to hold `LocalKms` now and `GcpKms` later (#74) behind one
/// field.
#[derive(Clone)]
struct DynKms(Arc<dyn Kms + Send + Sync>);

impl Kms for DynKms {
    fn index_tag(&self, version: u32, code: &InviteCode) -> Result<[u8; 32], KmsError> {
        self.0.index_tag(version, code)
    }

    fn wrap_key(&self, context: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, KmsError> {
        self.0.wrap_key(context, key)
    }

    fn unwrap_key(
        &self,
        context: &[u8],
        wrapped_key: &[u8],
    ) -> Result<Zeroizing<[u8; 32]>, KmsError> {
        self.0.unwrap_key(context, wrapped_key)
    }
}

/// A freshly minted code with the machine command that installs it.
/// The code itself is carried so the create can answer with it; the
/// machine command carries only the sealed envelope and tags.
struct MintedCode {
    /// The code, for the create response only — never logged.
    code: InviteCode,
    /// The installable mint: envelope, tags and creation time.
    invite: MintedInvite,
}

/// A fresh code minted for a rotation or restore, with the tags the
/// old code held so the service can reindex in the same commit.
struct RotationMint {
    /// The installable mint for the new epoch.
    invite: MintedInvite,
    /// The old code's tags, if the session had a code; `None` for a
    /// session created before invites, where there is nothing to release.
    old_tags: Option<InviteIndexTags>,
    /// The new code's tags.
    new_tags: InviteIndexTags,
}

/// The outcome of charging a guess against an unknown code.
enum UnknownCharge {
    /// The guess was counted in both buckets.
    Counted,
    /// A bucket refused the guess: the code or the IP is locked.
    RateLimited,
}

/// The counter read the readiness probe uses. The value is ignored: the
/// read itself is the probe — it exercises the backend path (one document
/// read on Firestore, one `SELECT` on SQLite), so a backend outage fails
/// it. The counter is never incremented by the probe.
const READINESS_COUNTER: &str = "readiness:probe";

/// Schedules the paced delivery of one computer-seat move (#1564).
/// The production implementation is the Cloud Tasks scheduler in
/// [`crate::timer_gcp`]; tests substitute a recording fake. Scheduling
/// is deterministic per computer turn, so scheduling the same turn
/// twice is a no-op success — the call sites below may therefore run
/// after every commit (and on receipt replay, which is how a lost
/// schedule is recovered) without coordinating.
pub trait ComputerMoveScheduler: Send + Sync {
    /// Schedule `turn` on `table` for paced delivery, gated on
    /// `authority_epoch` still being the head's epoch at delivery.
    /// Performs blocking I/O with the production implementation; call
    /// it from a non-async context.
    ///
    /// # Errors
    ///
    /// A scrubbed description when the delivery cannot be scheduled.
    /// The commit that prompted the call already stands either way:
    /// callers log and continue, and the next commit or replay on the
    /// table re-attempts the same deterministic schedule.
    fn schedule_computer_move(
        &self,
        table: &TableId,
        turn: &ComputerTurn,
        authority_epoch: u64,
    ) -> Result<(), String>;
}

/// The table service: a store, a verifier, the command machine and the
/// append-only report queue (#71).
pub struct Service<St, V> {
    store: Arc<St>,
    verifier: Arc<V>,
    machine: TableMachine,
    reports: Arc<dyn ReportStore>,
    key_refresher: Option<Arc<JwksRefresher>>,
    /// Deletes Identity Platform users after table-side retirement
    /// commits (#97). `None` until the admin client lands (human-gated):
    /// drives then retire tables but report the identity step as not
    /// yet run (phase `Retired`); the deletion completes on a later
    /// drive once a deleter is attached.
    deleter: Option<Arc<dyn IdentityDeleter + Send + Sync>>,
    /// The invite KMS: HMAC tags for the code index and envelope
    /// encryption for the recoverable code (#60/#73). A sized wrapper
    /// over any KMS implementation (`LocalKms` now, `GcpKms` with
    /// #74), so the service type never changes when the backend does.
    invite_kms: DynKms,
    /// The HMAC index key version new codes reserve under.
    invite_index_version: u32,
    /// The previous HMAC index key version, for lookups during a key
    /// rotation; `None` outside one.
    invite_index_previous_version: Option<u32>,
    /// A short-lived per-viewer cache of block lists, for the
    /// `blocked_by_viewer` view flag only (#71). Views are the hot
    /// polling path, so they must not scan the block index on every
    /// poll; the flag is a UI hint (which sheet entry to offer), and
    /// a block filed through another instance shows up within the
    /// TTL. Enforcement never reads this cache: join checks and
    /// Recent-tables hiding read the store directly.
    block_view_cache: BlockViewCache,
    /// Per-table presence trackers (#75 slice 2): last authenticated
    /// activity per member and the delivered Away marks
    /// (`spec/Presence.tla`). Held per process: a restart forgets it
    /// (never-seen members are not Away and keep their durable
    /// presence status) and each instance sees only the activity it
    /// served, so Away can lag or lead across instances. Since #87
    /// the snapshot also drives lifecycle presence
    /// (`spec/PresenceLeadership.tla`): views project the synced
    /// leader and commands fold the sync into their commit, so an
    /// instance that has not seen the owner for 60 seconds can seat
    /// an acting leader while the owner is active elsewhere — the
    /// owner reconnects and retakes the lead on their next activity
    /// any instance sees. Every authorized view and member command
    /// records the actor's activity and runs the sweep, so the poll
    /// cadence is the sweep cadence; no background task.
    presence: Arc<Mutex<HashMap<TableId, PresenceTracker>>>,
    /// Schedules paced computer-seat moves after commits (#1564).
    /// `None` when the timer config is absent (local runs, tests):
    /// computer turns then wait for a scheduler-equipped instance,
    /// exactly as turn deadlines do without the timer callback.
    computer_scheduler: Option<Arc<dyn ComputerMoveScheduler>>,
}

/// Per-viewer block lists with their load times; see the
/// `block_view_cache` field on [`Service`].
type BlockViewCache = Arc<Mutex<HashMap<Principal, (Instant, Vec<Principal>)>>>;

/// How long a viewer's block list may be served from the view cache.
/// A block or unblock through this instance invalidates the caller's
/// entry at once; the TTL bounds staleness from other instances.
const BLOCK_VIEW_CACHE_TTL: Duration = Duration::from_secs(30);

impl<St, V> Clone for Service<St, V> {
    fn clone(&self) -> Self {
        Self {
            store: Arc::clone(&self.store),
            verifier: Arc::clone(&self.verifier),
            machine: self.machine.clone(),
            reports: Arc::clone(&self.reports),
            key_refresher: self.key_refresher.clone(),
            deleter: self.deleter.clone(),
            invite_kms: self.invite_kms.clone(),
            invite_index_version: self.invite_index_version,
            invite_index_previous_version: self.invite_index_previous_version,
            block_view_cache: Arc::clone(&self.block_view_cache),
            presence: Arc::clone(&self.presence),
            computer_scheduler: self.computer_scheduler.clone(),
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
    ///
    /// The invite KMS is an ephemeral per-process `LocalKms`: invites
    /// work within the process, but envelopes sealed under it cannot be
    /// opened after a restart, so owners lose the displayed code (joins
    /// by holders of the code still work — the HMAC tags are stored).
    /// Production must call [`Service::with_invite_kms`] with keys from
    /// the environment; see `dekki-server.rs`.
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
            machine: TableMachine::default(),
            reports,
            key_refresher: None,
            deleter: None,
            invite_kms: DynKms(Arc::new(ephemeral_invite_kms())),
            invite_index_version: 1,
            invite_index_previous_version: None,
            block_view_cache: Arc::new(Mutex::new(HashMap::new())),
            presence: Arc::new(Mutex::new(HashMap::new())),
            computer_scheduler: None,
        }
    }

    /// Attach the Identity Platform deleter (#97). Without it, drives
    /// retire tables but the identity step stays pending: the response
    /// reports `Retired`, never `Complete`, and a later drive with a
    /// deleter attached completes the deletion.
    #[must_use]
    pub fn with_identity_deleter(self, deleter: Arc<dyn IdentityDeleter + Send + Sync>) -> Self {
        Self {
            deleter: Some(deleter),
            ..self
        }
    }

    /// Use `kms` for invite codes, reserving new codes under index key
    /// version `current` and resolving lookups against `previous` too
    /// during a key rotation. The binary builds the `LocalKms` from
    /// `DEKKI_INVITE_INDEX_KEYS` / `DEKKI_INVITE_WRAP_KEY`; `GcpKms`
    /// wiring stays with #74.
    #[must_use]
    pub fn with_invite_kms(
        self,
        kms: Arc<dyn Kms + Send + Sync>,
        current: u32,
        previous: Option<u32>,
    ) -> Self {
        Self {
            invite_kms: DynKms(kms),
            invite_index_version: current,
            invite_index_previous_version: previous,
            ..self
        }
    }

    /// Attach the refresher that keeps the verifier's signing keys
    /// current (#291). Without it, [`Service::authenticate_with_refresh`]
    /// behaves exactly like [`Service::authenticate`]: a token with an
    /// unknown `kid` fails instead of triggering a forced refresh.
    #[must_use]
    pub fn with_key_refresher(self, refresher: Arc<JwksRefresher>) -> Self {
        Self {
            key_refresher: Some(refresher),
            ..self
        }
    }

    /// Attach the scheduler that paces computer-seat moves (#1564).
    /// Without it, commits that leave a computer to act schedule
    /// nothing; the binary attaches the Cloud Tasks scheduler exactly
    /// when it serves the timer callback, so a scheduled move always
    /// has a delivery endpoint.
    #[must_use]
    pub fn with_computer_move_scheduler(self, scheduler: Arc<dyn ComputerMoveScheduler>) -> Self {
        Self {
            computer_scheduler: Some(scheduler),
            ..self
        }
    }

    /// Schedule the paced computer move the table's head is waiting
    /// on, if any (#1564): the call site after every commit that can
    /// leave a computer seat to act — a member command, a computer
    /// move delivery (chaining the next computer), a timeout. A
    /// human acting seat, no hand, and a missing scheduler all
    /// schedule nothing. Failure is logged, never returned: the
    /// prompting commit already stands, the schedule is deterministic
    /// per turn, and the next commit or replay on the table retries
    /// it, so a transient scheduling outage delays the computer
    /// instead of failing the human's already-committed command.
    pub(crate) fn schedule_next_computer_move(&self, table: &TableId) {
        if self.computer_scheduler.is_none() {
            return;
        }
        let head = match self.store.head(table) {
            Ok(head) => head,
            Err(error) => {
                logging::emit_warn(
                    "computer_move_schedule_failed",
                    &[
                        ("table", json!(logging::table_hash(&table.0))),
                        ("reason", json!(format!("head read failed: {error}"))),
                    ],
                );
                return;
            }
        };
        self.schedule_computer_move_for_head(table, &head);
    }

    /// [`Service::schedule_next_computer_move`] against a head the
    /// caller already read, so the command path pays no second read.
    fn schedule_computer_move_for_head(&self, table: &TableId, head: &Head<SessionState>) {
        let Some(scheduler) = &self.computer_scheduler else {
            return;
        };
        let Some(turn) = self.machine.computer_turn(&head.state) else {
            return;
        };
        if let Err(reason) = scheduler.schedule_computer_move(table, &turn, head.authority_epoch) {
            logging::emit_warn(
                "computer_move_schedule_failed",
                &[
                    ("table", json!(logging::table_hash(&table.0))),
                    ("reason", json!(reason)),
                ],
            );
        }
    }

    /// The attached Identity Platform deleter, if any (#97).
    pub(crate) fn identity_deleter(&self) -> Option<&dyn IdentityDeleter> {
        self.deleter
            .as_deref()
            .map(|deleter| deleter as &dyn IdentityDeleter)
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

    /// Verify a bearer credential, with one forced key refresh and
    /// retry when the token's `kid` is unknown (#291). The refresh
    /// runs only when a refresher was attached with
    /// [`Service::with_key_refresher`] and the spacing window allows
    /// it; without either, this behaves exactly like
    /// [`Service::authenticate`]. Verification itself never blocks
    /// on I/O: the fetch happens in the refresher, outside `verify`.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Unauthenticated`] when no credential was presented,
    /// it did not verify, or the retry after a refresh still fails.
    pub async fn authenticate_with_refresh(
        &self,
        credential: Option<&str>,
    ) -> Result<Principal, ServiceError> {
        match self.authenticate(credential) {
            Ok(principal) => Ok(principal),
            Err(error) => {
                let retryable = matches!(
                    &error,
                    ServiceError::Unauthenticated(inner) if inner.retry_after_key_refresh()
                );
                if retryable && let Some(refresher) = &self.key_refresher {
                    refresher.refresh_now().await;
                    return self.authenticate(credential);
                }
                Err(error)
            }
        }
    }

    /// The readiness probe: the store answers a read, so the binary is
    /// ready to serve. The probe read never writes: the counter value is
    /// ignored, and a backend outage surfaces as
    /// [`ServiceError::Unavailable`], which the `/readyz` route answers
    /// with 503.
    ///
    /// Readiness also requires the verifier's keys: a server whose
    /// signing keys have never loaded is not ready to serve, so the
    /// deploy does not send it traffic before its first JWKS fetch.
    /// Keys that are merely stale, or whose last refresh failed, are
    /// still ready — the last good keys keep verifying.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Unavailable`] when the store does not answer,
    /// or when no signing keys have ever loaded.
    pub fn ready(&self) -> Result<(), ServiceError> {
        if !self.verifier.keys_ready() {
            return Err(ServiceError::Unavailable(
                "signing keys have never loaded".to_owned(),
            ));
        }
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
    /// The response carries the session's real join code: the create
    /// mints one right after the head exists (`MintInvite`, with the
    /// HMAC-tag reservation in the same commit), and a retry returns
    /// the same code by opening the stored envelope instead of minting
    /// again. A session whose mint never landed (crash between the
    /// create and the mint) completes the mint on the retry.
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
        let request_id = parse_request_id(&request.request_id)?;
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
        let mut state =
            SessionState::create(title, principal.clone(), display_name, table.0.clone());
        state.last_activity_ms = new_context().now_ms;
        let head = Head::new(state, 0);
        // The creator's account entry lands in the same atomic step as
        // the head (#257): a table is never listed without its creator,
        // and a create that fails writes no entry.
        match self.store.create_indexed(
            &table,
            head,
            &[put_op(principal, &table, AccountMembership::Member)],
        ) {
            Ok(()) => {}
            Err(StoreError::AlreadyExists) => {
                // A retry of the same create: return the existing session.
            }
            Err(error) => return Err(error.into()),
        }
        let join_code = self.mint_invite_or_existing(&table, principal, request_id)?;
        let head = self.store.head(&table)?;
        Ok(CreateSessionResponse {
            session: Some(self.view(&table, &head, principal)?),
            join_code,
        })
    }

    /// Mint the session's invite, or return the existing code when the
    /// mint already landed. The mint is one machine commit
    /// (`MintInvite`) with the tag reservation riding it, so the code,
    /// its envelope and its index entry land together or not at all.
    /// A concurrent mint, a stale head, or a code collision retries
    /// here (fresh code on collision); a refusal after another mint
    /// landed returns that mint's code.
    fn mint_invite_or_existing(
        &self,
        table: &TableId,
        principal: &Principal,
        request_id: RequestId,
    ) -> Result<String, ServiceError> {
        for _ in 0..=MAX_CONFLICT_RETRIES {
            let head = self.store.head(table)?;
            if head.state.invite_envelope.is_some() {
                return Ok(self.open_join_code(table, &head.state));
            }
            let now_ms = now_ms();
            let minted = self.mint_invite(table, now_ms)?;
            let store_request = Request {
                key: ReceiptKey {
                    principal: principal.clone(),
                    request_id,
                },
                digest: mint_digest(table),
                expected_version: head.version,
                expected_turn_token: 0,
                authority_epoch: head.authority_epoch,
                command: TableCommand::MintInvite {
                    invite: minted.invite.clone(),
                },
            };
            let ctx = Context {
                now_ms,
                seed: new_seed(),
            };
            let ops = reserve_ops(&minted.invite.tags, table);
            match execute_indexed(
                &*self.store,
                &self.machine,
                table,
                &store_request,
                &ctx,
                |_| ops.clone(),
            ) {
                Ok(Outcome::Committed(_)) => return Ok(minted.code.for_sharing()),
                Ok(Outcome::Replayed(_)) => {
                    // The mint already committed under this request ID
                    // (a lost response, retried): the head holds its code.
                    let head = self.store.head(table)?;
                    return Ok(self.open_join_code(table, &head.state));
                }
                Ok(Outcome::Refused(error)) => {
                    // A refusal after another mint landed (a concurrent
                    // create, or a retry past the mint) returns that
                    // mint's code. A stale version — the head moved
                    // under a non-mint command — retries on the fresh
                    // head; anything else is the error.
                    let head = self.store.head(table)?;
                    if head.state.invite_envelope.is_some() {
                        return Ok(self.open_join_code(table, &head.state));
                    }
                    if matches!(error, CommandError::StaleVersion { .. }) {
                        continue;
                    }
                    return Err(ServiceError::Refused(error));
                }
                Err(StoreError::IndexConflict { .. }) => {
                    // Another table holds this code: draw a fresh one.
                    // The failed commit wrote nothing, so no receipt
                    // blocks the retry.
                    continue;
                }
                Err(error) => return Err(error.into()),
            }
        }
        Err(ServiceError::Unavailable(
            "too much contention; retry the exact request".to_owned(),
        ))
    }

    /// Draw a fresh code, seal its envelope and compute its HMAC tags
    /// under the current (and previous) index key versions. The code
    /// never leaves this value except through `for_sharing` on the
    /// response path.
    fn mint_invite(&self, table: &TableId, now_ms: u64) -> Result<MintedCode, ServiceError> {
        let mut entropy = [0; 5];
        rand::thread_rng().fill_bytes(&mut entropy);
        let code = InviteCode::from_entropy(entropy);
        let tags = InviteIndexTags::compute(
            &self.invite_kms,
            &code,
            self.invite_index_version,
            self.invite_index_previous_version,
        )?;
        let envelope = InviteEnvelope::seal(&self.invite_kms, table.0.as_bytes(), &code)?;
        Ok(MintedCode {
            code,
            invite: MintedInvite {
                envelope,
                tags,
                created_at_ms: now_ms,
            },
        })
    }

    /// The current join code for the owner, from the stored envelope.
    /// Empty when no code is minted yet, or when the envelope cannot be
    /// opened (the wrapping key changed): the owner rotates to mint a
    /// fresh code. Never fails the view: the code is a display value,
    /// not the session.
    fn open_join_code(&self, table: &TableId, state: &SessionState) -> String {
        state
            .invite_envelope
            .as_ref()
            .and_then(|envelope| envelope.open(&self.invite_kms, table.0.as_bytes()).ok())
            .map(|code| code.for_sharing())
            .unwrap_or_default()
    }

    /// Resolve a join code to the session it names: title and authority,
    /// without joining and without charging any bucket. Malformed,
    /// unknown, rotated or expired codes answer
    /// [`ServiceError::InviteInactive`]; a code whose tags resolve but
    /// whose session is gone answers [`ServiceError::NotFound`].
    ///
    /// # Errors
    ///
    /// [`ServiceError::InviteInactive`] for a code that is not the
    /// session's active invite, or [`ServiceError::NotFound`] when the
    /// resolved session does not exist.
    pub fn resolve_invite(
        &self,
        _principal: &Principal,
        request: &ResolveInviteRequest,
    ) -> Result<ResolveInviteResponse, ServiceError> {
        let code = InviteCode::parse(&request.join_code).ok_or(ServiceError::InviteInactive)?;
        let tags = self.invite_tags(&code)?;
        let table = self
            .resolve_tags(&tags)?
            .ok_or(ServiceError::InviteInactive)?;
        let head = self.store.head(&table)?;
        let generation = head.state.invite_generation();
        // The tags resolve only while the code is current, so the epoch
        // always matches; the check that bites is the 90-day expiry.
        if !generation.admits(generation.epoch, now_ms()) {
            return Err(ServiceError::InviteInactive);
        }
        Ok(ResolveInviteResponse {
            title: head.state.title.clone(),
            authority: Authority::Cloud as i32,
        })
    }

    /// Join a session with a join code. The session is found through
    /// the HMAC-tag index; the join itself is one machine commit
    /// (`Join` with the resolved epoch), so a concurrent rotation
    /// between the resolve and the commit re-decides instead of
    /// admitting under a dead code. Retrying with the same request ID
    /// replays the original receipt and returns the same session with
    /// no duplicate member.
    ///
    /// A guess against an unknown code charges both rolling buckets
    /// (per code and per client IP) and answers
    /// [`ServiceError::InviteInactive`]; a guess during a lockout
    /// answers [`ServiceError::RateLimited`]. See
    /// [`Service::join_session_at`] for the clock-injected form.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a malformed request ID,
    /// [`ServiceError::InvalidName`] for a rejected display name,
    /// [`ServiceError::InviteInactive`] for a code that is not the
    /// session's active invite, [`ServiceError::RateLimited`] during a
    /// lockout, or [`ServiceError::Unavailable`] when the store fails.
    pub fn join_session(
        &self,
        principal: &Principal,
        request: &JoinSessionRequest,
        client_ip: &str,
    ) -> Result<JoinSessionResponse, ServiceError> {
        self.join_session_at(principal, request, client_ip, now_ms())
    }

    /// [`Service::join_session`] with an explicit clock, for tests.
    pub(crate) fn join_session_at(
        &self,
        principal: &Principal,
        request: &JoinSessionRequest,
        client_ip: &str,
        now_ms: u64,
    ) -> Result<JoinSessionResponse, ServiceError> {
        let request_id = parse_request_id(&request.request_id)?;
        let display_name =
            validate_name(NameKind::DisplayName, &request.display_name).map_err(|reason| {
                ServiceError::InvalidName {
                    kind: NameKind::DisplayName,
                    reason,
                }
            })?;
        let code = InviteCode::parse(&request.join_code).ok_or(ServiceError::InviteInactive)?;
        let tags = self.invite_tags(&code)?;
        let Some(table) = self.resolve_tags(&tags)? else {
            // An unknown code has no session head to commit its charge
            // against: persist the bucket windows directly (see
            // `persist_bucket_puts`), then answer inactive. A rotated
            // code lands here too — its tags were released, so the
            // receipt of a join that committed under it is unreachable
            // and a retry after rotation is refused. The joiner is
            // already a member (their accounts entry landed with the
            // join), so they still see the table in `ListMySessions`;
            // replaying across a rotation would need the old tags kept
            // as tombstones, a StoreIndexes model change, so it stays
            // a documented limitation of this slice.
            return match self.charge_unknown_guess(&code, &tags, client_ip, now_ms)? {
                UnknownCharge::Counted => Err(ServiceError::InviteInactive),
                UnknownCharge::RateLimited => Err(ServiceError::RateLimited("invite".to_owned())),
            };
        };
        for _ in 0..=MAX_CONFLICT_RETRIES {
            let head = self.store.head(&table)?;
            let generation = head.state.invite_generation();
            // A retry whose first response was lost: the join already
            // committed under this request ID, so replay it before any
            // decision — a lockout in force, or a code that has since
            // expired, must not refuse a join that already landed. The
            // digest pins the payload (epoch + display name): a
            // different digest is a different join, not a replay, and
            // falls through to the decision below.
            let replay_digest = join_digest(
                u32::try_from(generation.epoch).unwrap_or(u32::MAX),
                &display_name,
            );
            if self
                .store
                .receipt(
                    &table,
                    &ReceiptKey {
                        principal: principal.clone(),
                        request_id,
                    },
                )?
                .is_some_and(|receipt| receipt.digest == replay_digest)
            {
                let head = self.store.head(&table)?;
                return Ok(JoinSessionResponse {
                    session: Some(self.view(&table, &head, principal)?),
                });
            }
            let (mut code_window, mut ip_window) = self.load_buckets(&tags, client_ip)?;
            let decision = decide_guess(
                Some(PresentedCode {
                    code: &code,
                    tags: &tags,
                }),
                Some(ResolvedInvite {
                    table: table.clone(),
                    epoch: generation.epoch,
                }),
                &table,
                generation,
                client_ip,
                &mut Buckets {
                    code: &mut code_window,
                    ip: &mut ip_window,
                },
                now_ms,
            );
            match decision {
                GuessDecision::Admit { epoch, .. } => {
                    // Blocking (#71, `spec/Membership.tla`
                    // `BlockingRefused`): the join is refused when a
                    // block stands between the joiner and any active
                    // member, in either direction. The check reads
                    // the block index against the head this attempt
                    // commits against, inside the conflict-retry
                    // loop, so a head that moved re-decides against
                    // the fresh member list. A block filed in the
                    // same instant as the commit can still slip past
                    // — the relation lives outside the head, so no
                    // commit can check it atomically — and then it
                    // bites on the next join, as the model pins for
                    // co-members. A replayed join never reaches here:
                    // the receipt check above returns it first, so a
                    // block filed after a join landed cannot refuse
                    // its retry.
                    if self.join_blocked(principal, &head.state)? {
                        return Err(ServiceError::Blocked);
                    }
                    let invite_epoch = u32::try_from(epoch).unwrap_or(u32::MAX);
                    let store_request = Request {
                        key: ReceiptKey {
                            principal: principal.clone(),
                            request_id,
                        },
                        digest: join_digest(invite_epoch, &display_name),
                        expected_version: head.version,
                        expected_turn_token: 0,
                        authority_epoch: head.authority_epoch,
                        command: TableCommand::Join {
                            invite_epoch,
                            display_name: display_name.clone(),
                        },
                    };
                    let ctx = Context {
                        now_ms,
                        seed: new_seed(),
                    };
                    let existing = self.store.receipt(&table, &store_request.key)?;
                    match process(
                        &self.machine,
                        &head,
                        existing.as_ref(),
                        &store_request,
                        &ctx,
                    ) {
                        Decision::Replay(_) => {
                            // A retry of a committed join: the member is
                            // already there; return the current view.
                            let head = self.store.head(&table)?;
                            return Ok(JoinSessionResponse {
                                session: Some(self.view(&table, &head, principal)?),
                            });
                        }
                        Decision::Refused(error) => {
                            // A retry of a committed join re-derives the
                            // expected version from the moved head, so
                            // `process` refuses it as reused even though
                            // the payload is identical. The digest pins
                            // the payload (epoch + display name, under
                            // this principal and request ID): a digest
                            // match is the same join, replayed. A
                            // different digest is a genuine reuse.
                            if matches!(error, CommandError::RequestReused)
                                && existing
                                    .as_ref()
                                    .is_some_and(|receipt| receipt.digest == store_request.digest)
                            {
                                let head = self.store.head(&table)?;
                                return Ok(JoinSessionResponse {
                                    session: Some(self.view(&table, &head, principal)?),
                                });
                            }
                            return Err(ServiceError::Refused(error));
                        }
                        Decision::Commit(commit) => {
                            // The accounts index is maintained with the
                            // head (#257): the joiner's entry lands in
                            // the same commit, so `ListMySessions` (#86)
                            // lists the table for them.
                            let ops =
                                accounts_ops(&table, &store_request.command, principal, &commit);
                            match self
                                .store
                                .commit_indexed(&table, head.version, &commit, &ops)
                            {
                                Ok(()) => {
                                    let head = self.store.head(&table)?;
                                    return Ok(JoinSessionResponse {
                                        session: Some(self.view(&table, &head, principal)?),
                                    });
                                }
                                Err(StoreError::Conflict) => continue,
                                Err(error) => return Err(error.into()),
                            }
                        }
                    }
                }
                GuessDecision::Inactive => return Err(ServiceError::InviteInactive),
                GuessDecision::Counted { ops } => {
                    // Unreachable for a resolved code: a current code
                    // admits and a stale one is inactive. Persist
                    // defensively and answer inactive.
                    self.persist_bucket_puts(&ops)?;
                    return Err(ServiceError::InviteInactive);
                }
                GuessDecision::RateLimited {
                    new_code_lock,
                    new_ip_lock,
                    ops,
                } => {
                    // A lockout already in force carries no ops; a newly
                    // started one persists its windows first, then the
                    // alert fires — only after the write commits.
                    self.persist_bucket_puts(&ops)?;
                    if new_code_lock {
                        self.emit_lockout("code", &code_bucket_key(&tags));
                    }
                    if new_ip_lock {
                        self.emit_lockout("ip", &ip_bucket_key(client_ip));
                    }
                    return Err(ServiceError::RateLimited("invite".to_owned()));
                }
            }
        }
        Err(ServiceError::Unavailable(
            "too much contention; retry the exact request".to_owned(),
        ))
    }

    /// Charge one guess against an unknown code: both buckets, decided
    /// by `decide_guess` with no session to resolve to (the dummy
    /// session and generation are unused when the code resolves
    /// nowhere). The windows persist through `put_entry`: there is no
    /// head for the `Count` backstops to ride on, so concurrent
    /// guesses against unknown codes can undercount — the backstop
    /// still protects every charge against a real code, which rides
    /// its session's head commit.
    fn charge_unknown_guess(
        &self,
        code: &InviteCode,
        tags: &InviteIndexTags,
        client_ip: &str,
        now_ms: u64,
    ) -> Result<UnknownCharge, ServiceError> {
        let (mut code_window, mut ip_window) = self.load_buckets(tags, client_ip)?;
        // The presented code is well-formed (parsed by the caller) but
        // resolves nowhere, so `decide_guess` can only count it or
        // rate-limit it; the session and generation it is handed are
        // never consulted on that path.
        let dummy_session = TableId(String::new());
        let dummy_generation = InviteGeneration {
            epoch: 0,
            created_at_ms: 0,
        };
        let decision = decide_guess(
            Some(PresentedCode { code, tags }),
            None,
            &dummy_session,
            dummy_generation,
            client_ip,
            &mut Buckets {
                code: &mut code_window,
                ip: &mut ip_window,
            },
            now_ms,
        );
        match decision {
            GuessDecision::Counted { ops } => {
                self.persist_bucket_puts(&ops)?;
                Ok(UnknownCharge::Counted)
            }
            GuessDecision::RateLimited {
                new_code_lock,
                new_ip_lock,
                ops,
            } => {
                self.persist_bucket_puts(&ops)?;
                if new_code_lock {
                    self.emit_lockout("code", &code_bucket_key(tags));
                }
                if new_ip_lock {
                    self.emit_lockout("ip", &ip_bucket_key(client_ip));
                }
                Ok(UnknownCharge::RateLimited)
            }
            // A well-formed unknown code is never inactive or admitted.
            GuessDecision::Inactive | GuessDecision::Admit { .. } => Ok(UnknownCharge::Counted),
        }
    }

    /// The HMAC tags for a presented code under the current and
    /// previous index key versions.
    fn invite_tags(&self, code: &InviteCode) -> Result<InviteIndexTags, ServiceError> {
        Ok(InviteIndexTags::compute(
            &self.invite_kms,
            code,
            self.invite_index_version,
            self.invite_index_previous_version,
        )?)
    }

    /// The table holding a code's tags, checking the current key
    /// version first and the previous version during a key rotation.
    fn resolve_tags(&self, tags: &InviteIndexTags) -> Result<Option<TableId>, ServiceError> {
        if let Some(table) = self
            .store
            .index_owner(INVITE_INDEX, &tag_key(&tags.current))?
        {
            return Ok(Some(table));
        }
        if let Some(previous) = tags.previous
            && let Some(table) = self.store.index_owner(INVITE_INDEX, &tag_key(&previous))?
        {
            return Ok(Some(table));
        }
        Ok(None)
    }

    /// Both rolling buckets for one attempt, freshly loaded from the
    /// durable keyed index. A missing or undecodable window starts
    /// empty: the encoding is written only by this service, so a bad
    /// value is a tampered bucket, and a tampered bucket only ever
    /// weakens rate limiting for the tamperer.
    fn load_buckets(
        &self,
        tags: &InviteIndexTags,
        client_ip: &str,
    ) -> Result<(FailureWindow, FailureWindow), ServiceError> {
        let code = self
            .store
            .entry(FAILURE_INDEX, &code_bucket_key(tags))?
            .and_then(|bytes| FailureWindow::decode(&bytes))
            .unwrap_or_default();
        let ip = self
            .store
            .entry(FAILURE_INDEX, &ip_bucket_key(client_ip))?
            .and_then(|bytes| FailureWindow::decode(&bytes))
            .unwrap_or_default();
        Ok((code, ip))
    }

    /// Persist the `Put` operations of a decided charge through
    /// `put_entry`, for attempts with no head commit to ride on. The
    /// `Count` backstops in the same decision have no standalone form
    /// and are skipped: they only apply inside a head commit, which is
    /// exactly what the unknown-code path has none of.
    fn persist_bucket_puts(&self, ops: &[IndexOp]) -> Result<(), ServiceError> {
        for op in ops {
            if let IndexOp::Put { index, key, value } = op {
                self.store.put_entry(index, key, value)?;
            }
        }
        Ok(())
    }

    /// The lockout alert, after the lockout write commits. The bucket
    /// is named by a truncated hash, never the raw key: the code tag
    /// and the client IP stay out of the log.
    fn emit_lockout(&self, scope: &str, bucket_key: &str) {
        logging::emit(
            "invite_lockout",
            &[
                ("scope", json!(scope)),
                ("bucket", json!(logging::table_hash(bucket_key))),
            ],
        );
    }

    /// Mint a fresh code for a rotation or restore, with the tags the
    /// old code held for the reindex. The mint reads the head the
    /// command will commit against; a head that moved before the
    /// commit re-decides in the machine, and the reindex releases
    /// tags the table no longer holds as a no-op.
    fn mint_for_rotation(&self, session_id: &str) -> Result<RotationMint, ServiceError> {
        let table = TableId(session_id.to_owned());
        let head = self.store.head(&table)?;
        let minted = self.mint_invite(&table, now_ms())?;
        let new_tags = minted.invite.tags;
        Ok(RotationMint {
            invite: minted.invite,
            old_tags: head.state.invite_tags,
            new_tags,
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
            reporter_issuer: principal.issuer.clone(),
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
            Err(ReportStoreError::Unavailable(message)) => Err(ServiceError::Unavailable(message)),
        }
    }

    /// Block a member (#71): record the caller's per-account block of
    /// the principal bound to `member_id` on this session. The target
    /// may already have left or been removed — blocking them is how a
    /// player refuses a shared new table with someone no longer here.
    /// Blocking never removes anyone already seated and is not visible
    /// to the blocked member. Re-blocking is a no-op.
    ///
    /// # Errors
    ///
    /// [`ServiceError::InvalidArgument`] for a malformed request or
    /// member ID, blocking oneself, or a deleted account;
    /// [`ServiceError::NotFound`] for an unknown session;
    /// `PERMISSION_DENIED` for a caller who is not an active member;
    /// [`ServiceError::RateLimited`] at the block-list cap.
    pub fn block_member(
        &self,
        principal: &Principal,
        request: &BlockMemberRequest,
    ) -> Result<BlockMemberResponse, ServiceError> {
        let blocked = self.set_member_blocked(
            principal,
            &request.request_id,
            &request.session_id,
            &request.member_id,
            true,
        )?;
        Ok(BlockMemberResponse { blocked })
    }

    /// Unblock a member the caller previously blocked (#71).
    /// Unblocking a member who is not blocked is a no-op.
    ///
    /// # Errors
    ///
    /// As [`Service::block_member`], minus the block-list cap.
    pub fn unblock_member(
        &self,
        principal: &Principal,
        request: &UnblockMemberRequest,
    ) -> Result<UnblockMemberResponse, ServiceError> {
        let blocked = self.set_member_blocked(
            principal,
            &request.request_id,
            &request.session_id,
            &request.member_id,
            false,
        )?;
        Ok(UnblockMemberResponse { blocked })
    }

    /// The shared `BlockMember` / `UnblockMember` body: resolve the
    /// target principal through the session's membership binding and
    /// record the caller's block state for it. Returns the resulting
    /// state. The operation is naturally idempotent, so `request_id`
    /// is validated for shape and a retry returns the same state
    /// instead of needing a receipt.
    fn set_member_blocked(
        &self,
        principal: &Principal,
        request_id: &str,
        session_id: &str,
        member_id: &str,
        blocked: bool,
    ) -> Result<bool, ServiceError> {
        let _ = parse_request_id(request_id)?;
        // A deleted account keeps no block list and cannot block or
        // unblock (`spec/Membership.tla` `Block` / `Unblock` are
        // disabled for a deleted principal; deletion cleared the
        // list). The identity step may still be pending, so the
        // deletion record is the check, not the credential.
        if self.account_deleted(principal)? {
            return Err(ServiceError::InvalidArgument(
                "a deleted account cannot block or unblock members".to_owned(),
            ));
        }
        let table = TableId(session_id.to_owned());
        let head = self.store.head(&table)?;
        let state = &head.state;
        let caller =
            state
                .active_member(principal)
                .ok_or(ServiceError::Refused(CommandError::Domain(
                    TableError::NotMember,
                )))?;
        let target_id: u64 = member_id.parse().map_err(|_| {
            ServiceError::InvalidArgument("member_id must be a member ID".to_owned())
        })?;
        if MemberId(target_id) == caller {
            return Err(ServiceError::InvalidArgument(
                "you cannot block yourself".to_owned(),
            ));
        }
        let target = state
            .membership
            .principal_for(MemberId(target_id))
            .ok_or_else(|| ServiceError::InvalidArgument("member is not on this table".to_owned()))?
            .clone();
        if target == *principal {
            return Err(ServiceError::InvalidArgument(
                "you cannot block yourself".to_owned(),
            ));
        }
        if blocked
            && !is_blocked(self.store.as_ref(), principal, &target)?
            && blocked_principals(self.store.as_ref(), principal)?.len() >= MAX_BLOCKS
        {
            return Err(ServiceError::RateLimited("blocks".to_owned()));
        }
        set_blocked(self.store.as_ref(), principal, &target, blocked, now_ms())?;
        self.invalidate_block_view_cache(principal);
        Ok(blocked)
    }

    /// The viewer's block list for the `blocked_by_viewer` flag,
    /// served from the short-lived view cache when fresh. See the
    /// `block_view_cache` field: enforcement never reads this.
    fn viewer_blocks(&self, viewer: &Principal) -> Result<Vec<Principal>, ServiceError> {
        if let Ok(cache) = self.block_view_cache.lock()
            && let Some((loaded_at, blocks)) = cache.get(viewer)
            && loaded_at.elapsed() < BLOCK_VIEW_CACHE_TTL
        {
            return Ok(blocks.clone());
        }
        let blocks = blocked_principals(self.store.as_ref(), viewer)?;
        if let Ok(mut cache) = self.block_view_cache.lock() {
            // Bound the cache: a full clear is cheaper than tracking
            // eviction for a 30-second hint.
            if cache.len() >= 1_024 {
                cache.clear();
            }
            cache.insert(viewer.clone(), (Instant::now(), blocks.clone()));
        }
        Ok(blocks)
    }

    /// Drop `principal`'s cached block list, after a block, unblock
    /// or deletion through this instance changes it.
    pub(crate) fn invalidate_block_view_cache(&self, principal: &Principal) {
        if let Ok(mut cache) = self.block_view_cache.lock() {
            cache.remove(principal);
        }
    }

    /// Whether a block stands between `joiner` and any active member
    /// of `state`, in either direction (`spec/Membership.tla`
    /// `BlockingRefused`). The joiner's own membership, if they are
    /// somehow already on the table, is not a block pair: the machine
    /// refuses that join as a duplicate membership instead.
    fn join_blocked(&self, joiner: &Principal, state: &SessionState) -> Result<bool, ServiceError> {
        for member in state.lifecycle().members() {
            let Some(member_principal) = state.membership.principal_for(*member) else {
                continue;
            };
            if member_principal == joiner {
                continue;
            }
            if is_blocked(self.store.as_ref(), joiner, member_principal)?
                || is_blocked(self.store.as_ref(), member_principal, joiner)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Apply one command to a session, with receipt replay on retry.
    ///
    /// A committed command always returns its receipt, even when the
    /// command retires the caller: `LeaveSession` between hands retires
    /// the member at once, so the response carries the receipt with no
    /// session payload instead of failing at the view step. A retired
    /// caller receives no session view; ordinary reads still refuse
    /// non-members, and a refused command still returns its refusal.
    /// The same holds for a retry of the committed leave (#354).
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
        // A hand start needs its hand ID before the commit: the ID is
        // the `HandStarted` event's cursor (`hand-<cursor>`), which is
        // the head's next cursor at read time. A concurrent commit
        // between this read and the store's own read only makes the
        // request stale (the expected version no longer matches), so a
        // wrong ID can never commit.
        let hand_id = match &request.command {
            Some(apply_command_request::Command::StartHand(_)) => {
                let table = TableId(request.session_id.clone());
                let head = self.store.head(&table)?;
                Some(hand_id_for(head.next_cursor))
            }
            _ => None,
        };
        // A rotation or restore mints its fresh code before the commit:
        // the machine installs the sealed envelope with the epoch bump,
        // and the reindex rides the same commit. A refused command
        // discards the mint; it is never returned or reserved.
        let minted = match &request.command {
            Some(apply_command_request::Command::RotateInvite(_))
            | Some(apply_command_request::Command::Restore(_)) => {
                Some(self.mint_for_rotation(&request.session_id)?)
            }
            _ => None,
        };
        let command = command_for(
            request,
            hand_id.as_deref(),
            minted.as_ref().map(|mint| &mint.invite),
        )?;
        // A committed hand start is the "hands" counter the cost
        // dashboard divides by (#101): replays do not count twice.
        let is_begin_hand = matches!(command, TableCommand::BeginHand { .. });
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
        // Presence (#87): this command is authenticated activity for
        // its actor. The machine's presence source resolves the actor
        // against the exact state being committed, records the
        // activity and sweeps, and the sync folds into the commit —
        // so an acting leader is authorized while the owner is Away,
        // a returning owner reconnects and retakes the lead in the
        // same step, and the seating rail check counts only non-Away
        // rail members, with no extra head read to resolve the actor
        // first. A non-member actor gets no snapshot: the command
        // refuses as before and records nothing.
        let machine = {
            let presence = Arc::clone(&self.presence);
            let table = table.clone();
            TableMachine::with_presence_source(Arc::new(move |state, principal| {
                let actor = state.active_member(principal)?;
                let snapshot =
                    presence_snapshot(&presence, &table, state.lifecycle().members(), actor);
                Some(PresenceSync {
                    entropy: presence_entropy(&table, &snapshot),
                    away: snapshot.away_members(),
                    seen: snapshot.seen,
                })
            }))
        };
        // The account table index is maintained with the head (#257),
        // and a rotation or restore reindexes the invite in the same
        // commit that bumps the epoch: release the old code's tags,
        // reserve the new code's. `accounts_ops` derives the membership
        // operations from each decided commit, so a retried command
        // re-derives them from the fresh commit and a replayed request
        // applies none.
        let outcome = execute_indexed(
            &*self.store,
            &machine,
            &table,
            &store_request,
            &ctx,
            |commit| {
                let mut ops = accounts_ops(&table, &store_request.command, principal, commit);
                if let Some(mint) = &minted {
                    match mint.old_tags {
                        Some(old) => ops.extend(reindex_ops(&old, &mint.new_tags, &table)),
                        None => ops.extend(reserve_ops(&mint.new_tags, &table)),
                    }
                }
                ops
            },
        )?;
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
        // A commit (or its replay) that leaves a computer seat to act
        // schedules that move's paced delivery (#1564). Replay is
        // included on purpose: it is the recovery path when the
        // original schedule was lost, and the deterministic schedule
        // makes the duplicate a no-op.
        self.schedule_computer_move_for_head(&table, &head);
        // The receipt is the response for a committed command, whether
        // fresh or replayed. The session view is present only while the
        // caller is still an active member: a leave that retires the
        // caller (or a concurrent removal) must not turn a committed
        // membership change into a NotMember failure. A retired caller
        // receives no session payload (#354).
        let session = if head.state.active_member(principal).is_some() {
            Some(self.view(&table, &head, principal)?)
        } else {
            None
        };
        Ok(ApplyCommandResponse {
            committed_state_version: receipt.committed_version,
            committed_event_cursor: receipt.end_cursor.saturating_sub(1),
            session,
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
                let reached_head = !more;
                Ok(ReadEventsResponse {
                    events: events
                        .iter()
                        .map(|sequenced| event_view(sequenced, &table.0))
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
    /// non-member. The join code is only visible to the owner: the
    /// service opens the stored envelope for them, and nobody else.
    /// A session with no minted code yet (or an unopenable envelope)
    /// shows no code.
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
        // The viewer's own blocks (#71), so the player details sheet
        // can offer Block or Unblock. Whether a member blocked the
        // viewer is never revealed.
        let viewer_blocks = self.viewer_blocks(viewer)?;
        // Presence (#75/#87): this authorized view is authenticated
        // activity for the viewer, so record it (clearing any Away
        // mark at once), sweep, and project the marks. The leader is
        // the synced leader for the same snapshot — an Away owner
        // projects the acting leader — computed on a membership clone
        // so the view writes nothing; the next committed command
        // folds the same sync into its head write.
        let snapshot = presence_snapshot(&self.presence, table, lifecycle.members(), viewer_member);
        let away = snapshot.away_members();
        let leader = {
            let mut membership = state.membership.clone();
            membership.sync_presence(&snapshot.seen, &away, presence_entropy(table, &snapshot));
            membership.table().leader()
        };
        // Table liveness (#101): this authorized view is a live client
        // watching the table, so report the phase it is live in. The
        // idle-phase rate is the cost-per-idle-table-hour denominator;
        // emission sits after the membership check and presence record
        // so a non-member probe never counts. Observability only: the
        // line carries the hashed table and the phase, nothing else.
        logging::log_table_liveness(&table.0, liveness_phase(lifecycle.phase()));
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
                blocked_by_viewer: state
                    .membership
                    .principal_for(*member)
                    .is_some_and(|principal| viewer_blocks.contains(principal)),
                away: away.contains(member),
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
            // The live hand view, when a hand is dealt. Its
            // `turn_deadline_unix_ms` stays absent: the field comes
            // from the machine's `active_deadline`
            // (crates/service/src/timer_gcp.rs), which reports no
            // active deadline until the host timer lands (#75) — so
            // the field stays absent, meaning "no timer", never an
            // invented deadline.
            active_hand: state.flow.as_ref().and_then(|flow| {
                let rules = state.selected_rules.as_ref()?;
                let run_id = state.game_run_id.as_ref()?;
                let mut hand = flow.hand_view(viewer_member, rules, run_id)?;
                // The flow names a computer actor's table seat from
                // its reserved id; a member actor's table seat comes
                // from the seat map (#1564), so clients can ring the
                // acting seat whichever kind of player holds it.
                if hand.acting_seat_number.is_none() {
                    hand.acting_seat_number = hand
                        .acting_member_id
                        .as_deref()
                        .and_then(|id| id.parse::<u64>().ok())
                        .and_then(|acting| {
                            state.seating.as_ref().and_then(|seating| {
                                seating
                                    .seats()
                                    .iter()
                                    .position(|seat| seat.is_some_and(|member| member.0 == acting))
                                    .map(|index| index as u32 + 1)
                            })
                        });
                }
                Some(hand)
            }),
            join_code: if viewer_member == lifecycle.owner() {
                let code = self.open_join_code(table, state);
                if code.is_empty() { None } else { Some(code) }
            } else {
                None
            },
            default_stack: state.chips.default_stack(),
            game_run_id: state.game_run_id.clone(),
            game_scores: state
                .flow
                .as_ref()
                .map(|flow| flow.game_scores())
                .unwrap_or_default(),
            // The current leader (#570/#87): the owner while
            // connected, otherwise the acting leader, absent when
            // nobody is connected. Presence maintenance syncs the
            // lifecycle from the Away snapshot, so this moves to the
            // acting leader while the owner is Away and back the
            // moment the owner acts; leader-only commands re-check
            // the same synced leader at commit.
            leader_member_id: leader.map(|member| member.0.to_string()),
            // Each game's saved run scores (#116), captured
            // member-keyed at the switch that left the game, so the
            // switch sheet can show the target game's kept scores.
            saved_run_scores: state.saved_scores.clone(),
            // The turn-timer table setting (#581), absent when off
            // (the default). The setting only: no deadline is
            // derived from it here — stored-deadline creation at
            // turn start is a later slice.
            turn_timer_seconds: state.turn_timer_seconds,
            // The chip limits and issued total (#100), so the host
            // chips sheet can explain an over-limit adjustment before
            // sending it. The ledger still enforces both at commit.
            chip_limits: {
                let limits = state.chips.limits();
                Some(dekki_proto::v1::ChipLimits {
                    table_maximum: limits.table_maximum,
                    ceiling: limits.ceiling,
                    issued: state.chips.ledger().issued(),
                })
            },
            // Computer seats (#1563/#1564): seat numbers held by
            // computer players, in seat order. They hold no member,
            // so they are absent from `members`; this list is how a
            // client marks those seats as computer players.
            computer_seats: state
                .seating
                .as_ref()
                .map(|seating| {
                    seating
                        .computer_seats()
                        .map(u32::from)
                        .collect::<Vec<u32>>()
                })
                .unwrap_or_default(),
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
/// reporter's canonical `(issuer, subject)` identity and request ID,
/// hex-encoded. Retries derive the same ID, so the queue's idempotency
/// key and the returned ID agree. The issuer is the Identity Platform
/// project, not the sign-in provider, so the same user keeps the same
/// ID however they sign in, while two issuers sharing a report store
/// never collide on one request ID.
fn report_id_for(principal: &Principal, request_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:report-name:v2");
    hasher.update([0]);
    hasher.update(principal.issuer.as_bytes());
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
    Context {
        now_ms: now_ms(),
        seed: new_seed(),
    }
}

/// Record `actor`'s authenticated activity, run one sweep at the
/// same instant (snapshot and delivery together under the lock,
/// with the delivery recheck — one sweep in flight, per
/// `spec/Presence.tla`), forget members the lifecycle no longer
/// lists (retirement), and return the snapshot the presence sync
/// acts on (#87). The actor is seen and never Away in their own
/// snapshot.
fn presence_snapshot(
    presence: &Mutex<HashMap<TableId, PresenceTracker>>,
    table: &TableId,
    members: &std::collections::BTreeSet<MemberId>,
    actor: MemberId,
) -> PresenceSnapshot {
    let now = now_ms();
    let mut presence = presence
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let tracker = presence.entry(table.clone()).or_default();
    tracker.record_activity(actor, now);
    let candidates = tracker.begin_sweep(now);
    tracker.deliver_sweep(&candidates, now);
    for member in tracker.seen_members().collect::<Vec<_>>() {
        if !members.contains(&member) {
            tracker.forget(member);
        }
    }
    tracker.snapshot()
}

/// Leader-pick entropy for one Away episode (#87): derived from the
/// table and the Away set with each member's last-seen time, so the
/// view projection and the command commit choose the same acting
/// leader for the same episode, the choice is arbitrary among the
/// connected members, and a later episode (a different last-seen)
/// re-draws. The durable leader sticks while present, so this only
/// decides when the previous leader is gone.
fn presence_entropy(table: &TableId, snapshot: &PresenceSnapshot) -> u64 {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:presence-leader:v1");
    hasher.update([0]);
    hasher.update(table.0.as_bytes());
    for (member, last_seen_ms) in &snapshot.away {
        hasher.update([0]);
        hasher.update(member.0.to_le_bytes());
        hasher.update(last_seen_ms.to_le_bytes());
    }
    let digest = hasher.finalize();
    u64::from_le_bytes(digest[..8].try_into().expect("digest is 32 bytes"))
}

/// Wall-clock time in milliseconds since the Unix epoch; 0 when the
/// clock is unavailable (tests inject their own time instead).
pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Fresh request entropy for one context.
fn new_seed() -> [u8; 32] {
    let mut seed = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut seed);
    seed
}

/// The receipt digest for a mint: SHA-256 over the mint's domain and
/// table. The envelope is drawn fresh per attempt and is not part of
/// it, so a retried mint replays the original receipt instead of
/// minting a second code.
fn mint_digest(table: &TableId) -> PayloadDigest {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:mint-invite:v1");
    hasher.update([0]);
    hasher.update(table.0.as_bytes());
    PayloadDigest(hasher.finalize().into())
}

/// The receipt digest for a join: SHA-256 over the join's domain, the
/// resolved invite epoch and the display name. A retry with a
/// different name or under a different epoch is an idempotency
/// conflict, not a second membership.
fn join_digest(invite_epoch: u32, display_name: &str) -> PayloadDigest {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:join-session:v1");
    hasher.update([0]);
    hasher.update(invite_epoch.to_le_bytes());
    hasher.update([0]);
    hasher.update(display_name.as_bytes());
    PayloadDigest(hasher.finalize().into())
}

/// A computer-seat command's seat number: 1-based and small enough to
/// name a seat. The seat map refuses a number past the game's seats.
fn computer_seat_number(seat_number: u32) -> Result<u8, ServiceError> {
    u8::try_from(seat_number)
        .ok()
        .filter(|seat| *seat >= 1)
        .ok_or_else(|| {
            ServiceError::InvalidArgument("seat_number must be a seat number (1-based)".to_owned())
        })
}

/// Map a wire command onto the machine command, or `UNIMPLEMENTED` for the
/// slices still to land.
///
/// `hand_id` is the new hand's ID, supplied by `apply_command` for a
/// `start_hand` (the `HandStarted` event's cursor) and `None` otherwise.
/// `invite` is the freshly minted code for a `rotate_invite` or
/// `restore`, supplied by `apply_command` for those commands and `None`
/// otherwise; the caller guarantees it is present for them.
fn command_for(
    request: &ApplyCommandRequest,
    hand_id: Option<&str>,
    invite: Option<&MintedInvite>,
) -> Result<TableCommand, ServiceError> {
    use apply_command_request::Command as Wire;
    match &request.command {
        Some(Wire::SelectGame(rules)) => Ok(TableCommand::SelectGame {
            rules: rules.clone(),
        }),
        Some(Wire::StartHand(_)) => Ok(TableCommand::BeginHand {
            hand_id: hand_id
                .expect("apply_command supplies the hand ID for start_hand")
                .to_owned(),
        }),
        Some(Wire::EndHand(_)) => Ok(TableCommand::EndHand),
        Some(Wire::RotateInvite(_)) => Ok(TableCommand::RotateInvite {
            invite: invite
                .expect("apply_command mints for rotate_invite")
                .clone(),
        }),
        Some(Wire::Archive(_)) => Ok(TableCommand::Archive),
        Some(Wire::Restore(_)) => Ok(TableCommand::Restore {
            invite: invite.expect("apply_command mints for restore").clone(),
        }),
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
        Some(Wire::Act(turn)) => {
            if turn.hand_id.is_empty() {
                return Err(ServiceError::InvalidArgument(
                    "hand_id is required".to_owned(),
                ));
            }
            Ok(TableCommand::Act {
                hand_id: turn.hand_id.clone(),
                action: turn_action(turn)?,
            })
        }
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
        Some(Wire::ResetChips(_)) => Ok(TableCommand::ResetChips),
        Some(Wire::MoveDeal(request)) => {
            let seat = u8::try_from(request.seat_number)
                .ok()
                .filter(|seat| *seat >= 1)
                .map(Seat)
                .ok_or_else(|| {
                    ServiceError::InvalidArgument(
                        "seat_number must be a seat number (1-based)".to_owned(),
                    )
                })?;
            Ok(TableCommand::MoveDeal { seat })
        }
        Some(Wire::SetEuchreConfig(request)) => Ok(TableCommand::SetEuchreConfig {
            stick_the_dealer: request.stick_the_dealer,
            allow_defend_alone: request.allow_defend_alone,
        }),
        Some(Wire::SetBigTwoConfig(request)) => Ok(TableCommand::SetBigTwoConfig {
            three_diamonds_every_hand: request.three_diamonds_every_hand,
            stop_on_first_out: request.stop_on_first_out,
        }),
        // Absent seconds is off; the machine validates the fixed
        // duration list and the owner/leader, between-hands rules
        // (#581), with the same refusals as `SetEuchreConfig`.
        Some(Wire::SetTurnTimer(request)) => Ok(TableCommand::SetTurnTimer {
            seconds: request.seconds,
        }),
        // Computer seats (#1563, #1564): the seat map enforces the
        // acting-leader, between-hands, game and occupancy rules;
        // here only the seat number's shape is checked, as for
        // `move_deal`.
        Some(Wire::AddComputerSeat(change)) => Ok(TableCommand::AddComputerSeat {
            seat: computer_seat_number(change.seat_number)?,
        }),
        Some(Wire::RemoveComputerSeat(change)) => Ok(TableCommand::RemoveComputerSeat {
            seat: computer_seat_number(change.seat_number)?,
        }),
        None => Err(ServiceError::InvalidArgument("missing command".to_owned())),
    }
}

/// Map one wire turn action onto the module's action. The slot must be
/// set, and every card in it must be a real card; the machine refuses a
/// slot that does not match the hand's game, and the module refuses an
/// illegal card or combination.
fn turn_action(turn: &TurnCommand) -> Result<TurnAction, ServiceError> {
    use dekki_proto::v1::turn_command::Action as Wire;
    let invalid = |message: &'static str| ServiceError::InvalidArgument(message.to_owned());
    let card = |wire: &dekki_proto::v1::Card| {
        card_from_proto(wire).ok_or_else(|| invalid("card rank or suit is not a real card"))
    };
    let cards = |list: &dekki_proto::v1::CardList| {
        list.cards
            .iter()
            .map(card)
            .collect::<Result<Vec<Card>, ServiceError>>()
    };
    match &turn.action {
        Some(Wire::Hearts(hearts)) => {
            use dekki_proto::v1::hearts_command::Action as HeartsWire;
            match &hearts.action {
                Some(HeartsWire::PassCards(list)) => {
                    let picks = cards(list)?;
                    let picks: [Card; 3] = picks
                        .try_into()
                        .map_err(|_| invalid("pass_cards needs exactly three cards"))?;
                    Ok(TurnAction::Hearts(HeartsAction::Pass(picks)))
                }
                Some(HeartsWire::PlayCard(wire)) => {
                    Ok(TurnAction::Hearts(HeartsAction::Play(card(wire)?)))
                }
                None => Err(invalid("missing hearts action")),
            }
        }
        Some(Wire::HoldEm(hold_em)) => {
            use dekki_proto::v1::hold_em_command::Action as HoldEmWire;
            match &hold_em.action {
                Some(HoldEmWire::Check(_)) => Ok(TurnAction::Holdem(HoldemAction::Check)),
                Some(HoldEmWire::Call(_)) => Ok(TurnAction::Holdem(HoldemAction::Call)),
                Some(HoldEmWire::WagerTo(total)) => {
                    Ok(TurnAction::Holdem(HoldemAction::WagerTo(*total)))
                }
                Some(HoldEmWire::Fold(_)) => Ok(TurnAction::Holdem(HoldemAction::Fold)),
                Some(HoldEmWire::AllIn(_)) => Ok(TurnAction::Holdem(HoldemAction::AllIn)),
                None => Err(invalid("missing hold'em action")),
            }
        }
        Some(Wire::BigTwo(big_two)) => {
            use dekki_proto::v1::big_two_command::Action as BigTwoWire;
            match &big_two.action {
                Some(BigTwoWire::PlayCards(list)) => {
                    Ok(TurnAction::BigTwo(BigTwoAction::Play(cards(list)?)))
                }
                Some(BigTwoWire::PassTurn(_)) => Ok(TurnAction::BigTwo(BigTwoAction::Pass)),
                None => Err(invalid("missing big two action")),
            }
        }
        Some(Wire::Euchre(euchre)) => {
            use dekki_proto::v1::euchre_command::Action as EuchreWire;
            match &euchre.action {
                Some(EuchreWire::OrderUp(_)) => Ok(TurnAction::Euchre(EuchreAction::OrderUp)),
                Some(EuchreWire::Pass(_)) => Ok(TurnAction::Euchre(EuchreAction::Pass)),
                Some(EuchreWire::Discard(wire)) => {
                    Ok(TurnAction::Euchre(EuchreAction::Discard(card(wire)?)))
                }
                Some(EuchreWire::PlayCard(wire)) => {
                    Ok(TurnAction::Euchre(EuchreAction::Play(card(wire)?)))
                }
                Some(EuchreWire::NameTrump(choice)) => {
                    let suit = suit_from_proto(choice.suit)
                        .ok_or_else(|| invalid("trump suit is not a real suit"))?;
                    Ok(TurnAction::Euchre(EuchreAction::NameTrump(suit)))
                }
                Some(EuchreWire::GoAlone(_)) => Ok(TurnAction::Euchre(EuchreAction::GoAlone)),
                None => Err(invalid("missing euchre action")),
            }
        }
        None => Err(invalid("missing turn action")),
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
/// The per-event state version is the version the event committed at
/// (#387): the store records it alongside each event, so a read reports
/// the documented value instead of the head version at read time.
fn event_view(
    sequenced: &dekki_table::command::Sequenced<TableEvent>,
    session_id: &str,
) -> EventView {
    use event_view::Event as Wire;
    // Public card events (#452) carry their hand; their faces are the
    // rail projection's, the same for every reader.
    if let Some((event, hand_id)) = sequenced.event.public_card_wire() {
        return EventView {
            cursor: sequenced.cursor,
            state_version: sequenced.version,
            hand_id: Some(hand_id.to_owned()),
            event: Some(event),
        };
    }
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
        // The completion record (#86) is a history projection input;
        // live readers get the settled session view, and `GetHand`
        // carries the summary. Projecting a summary here would need
        // the whole log the history read already folds.
        TableEvent::HandEnded { .. } => Wire::SessionChanged(dekki_proto::v1::SessionChanged {}),
        TableEvent::CardsPlayed { .. }
        | TableEvent::CardsRevealed { .. }
        | TableEvent::BoardRevealed { .. } => {
            unreachable!("public card events are projected above")
        }
    };
    EventView {
        cursor: sequenced.cursor,
        state_version: sequenced.version,
        hand_id: None,
        event: Some(event),
    }
}

/// The `table_liveness` phase label for one lifecycle phase (#101).
/// The log-based metrics filter on these exact strings
/// (`dekki_table_liveness_idle`, `dekki_table_liveness_playing`), so
/// renaming one is a dashboard change, not a refactor. Archived views
/// still emit — history stays readable — but no metric counts them:
/// an archived table is not live.
fn liveness_phase(phase: Phase) -> &'static str {
    match phase {
        Phase::Idle => "idle",
        Phase::Playing => "playing",
        Phase::Archived => "archived",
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
    // The reporter digest covers the canonical (issuer, subject)
    // identity, so two issuers' same-subject reporters do not share
    // one log digest.
    let mut reporter_hasher = Sha256::new();
    reporter_hasher.update(report.reporter_issuer.as_bytes());
    reporter_hasher.update([0]);
    reporter_hasher.update(report.reporter_subject.as_bytes());
    let reporter_digest = reporter_hasher.finalize();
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
    use dekki_store::execute;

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
    fn report_ids_are_per_canonical_identity() {
        let request_id = "123e4567-e89b-12d3-a456-426614174000";
        let alice = principal("alice");
        // A provider change keeps the identity: same issuer and
        // subject, different sign-in provider, same report ID.
        let alice_apple = Principal {
            issuer: alice.issuer.clone(),
            subject: alice.subject.clone(),
            kind: PrincipalKind::Account {
                provider: "apple.com".to_owned(),
            },
        };
        assert_eq!(
            report_id_for(&alice, request_id),
            report_id_for(&alice_apple, request_id)
        );
        // A guest with the same (issuer, subject) is the same
        // principal too: kind is a policy attribute, never identity.
        let alice_guest = Principal {
            issuer: alice.issuer.clone(),
            subject: alice.subject.clone(),
            kind: PrincipalKind::Guest,
        };
        assert_eq!(
            report_id_for(&alice, request_id),
            report_id_for(&alice_guest, request_id)
        );
        // The same subject under another issuer is another reporter:
        // a different report ID, so the two never share idempotency.
        let alice_other_issuer = Principal {
            issuer: "https://securetoken.google.com/dekki-staging".to_owned(),
            subject: alice.subject.clone(),
            kind: alice.kind.clone(),
        };
        assert_ne!(
            report_id_for(&alice, request_id),
            report_id_for(&alice_other_issuer, request_id)
        );
        // And a different subject under the same issuer differs too.
        assert_ne!(
            report_id_for(&alice, request_id),
            report_id_for(&principal("bob"), request_id)
        );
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
            command_for(&request, None, None).expect("end_hand maps"),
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
            command_for(&request, None, None).expect("remove_member maps"),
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
            command_for(&bad, None, None),
            Err(ServiceError::InvalidArgument(_))
        ));
    }

    #[test]
    fn set_turn_timer_wire_command_maps_to_machine_command() {
        // #581: absent seconds is off; a present duration passes
        // through for the machine to validate against the fixed list.
        let request = ApplyCommandRequest {
            session_id: "session".to_owned(),
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            expected_state_version: 3,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetTurnTimer(
                dekki_proto::v1::SetTurnTimer { seconds: Some(60) },
            )),
        };
        assert_eq!(
            command_for(&request, None, None).expect("set_turn_timer maps"),
            TableCommand::SetTurnTimer { seconds: Some(60) }
        );
        let off = ApplyCommandRequest {
            command: Some(apply_command_request::Command::SetTurnTimer(
                dekki_proto::v1::SetTurnTimer { seconds: None },
            )),
            ..request.clone()
        };
        assert_eq!(
            command_for(&off, None, None).expect("set_turn_timer off maps"),
            TableCommand::SetTurnTimer { seconds: None }
        );
    }

    #[test]
    fn computer_seat_wire_commands_map_to_machine_commands() {
        // #1563: add/remove carry the 1-based seat number through;
        // zero and numbers too large to name a seat are refused here,
        // the seat map refuses numbers past the game's seats.
        let request = ApplyCommandRequest {
            session_id: "session".to_owned(),
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            expected_state_version: 3,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::AddComputerSeat(
                dekki_proto::v1::ComputerSeatChange { seat_number: 2 },
            )),
        };
        assert_eq!(
            command_for(&request, None, None).expect("add_computer_seat maps"),
            TableCommand::AddComputerSeat { seat: 2 }
        );
        let remove = ApplyCommandRequest {
            command: Some(apply_command_request::Command::RemoveComputerSeat(
                dekki_proto::v1::ComputerSeatChange { seat_number: 2 },
            )),
            ..request.clone()
        };
        assert_eq!(
            command_for(&remove, None, None).expect("remove_computer_seat maps"),
            TableCommand::RemoveComputerSeat { seat: 2 }
        );
        for seat_number in [0, 256] {
            let bad = ApplyCommandRequest {
                command: Some(apply_command_request::Command::AddComputerSeat(
                    dekki_proto::v1::ComputerSeatChange { seat_number },
                )),
                ..request.clone()
            };
            assert!(matches!(
                command_for(&bad, None, None),
                Err(ServiceError::InvalidArgument(_))
            ));
        }
    }

    #[test]
    fn set_turn_timer_wire_command_reaches_the_session_view() {
        // #581: off by default on the view, the owner's wire command
        // stores the setting and the fresh view carries it, an
        // off-list duration is refused, and absent seconds turns it
        // back off.
        let service = Service::new(MemoryStore::default(), dekki_auth::TestVerifier);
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
        let view = created.session.expect("view");
        assert_eq!(view.turn_timer_seconds, None);
        let set_timer =
            |version: u64, request_id: &str, seconds: Option<u32>| ApplyCommandRequest {
                session_id: view.session_id.clone(),
                request_id: request_id.to_owned(),
                expected_state_version: version,
                authority_epoch: 0,
                expected_turn_token: 0,
                command: Some(apply_command_request::Command::SetTurnTimer(
                    dekki_proto::v1::SetTurnTimer { seconds },
                )),
            };
        let set = service
            .apply_command(
                &owner,
                &set_timer(1, "123e4567-e89b-12d3-a456-426614174001", Some(30)),
            )
            .expect("owner sets the timer");
        assert_eq!(
            set.session.expect("fresh view").turn_timer_seconds,
            Some(30)
        );
        assert!(
            service
                .apply_command(
                    &owner,
                    &set_timer(2, "123e4567-e89b-12d3-a456-426614174002", Some(45)),
                )
                .is_err(),
            "an off-list duration is refused"
        );
        let off = service
            .apply_command(
                &owner,
                &set_timer(2, "123e4567-e89b-12d3-a456-426614174003", None),
            )
            .expect("owner turns the timer off");
        assert_eq!(off.session.expect("fresh view").turn_timer_seconds, None);
    }

    #[test]
    fn session_view_lists_computer_seats() {
        // #1563: computer seats hold no member, so they never appear
        // in `members`; the view lists their seat numbers so clients
        // can mark them. No command adds a computer seat yet, so the
        // test fills them on the seat map directly, as the machine
        // tests do.
        use dekki_table::command::Machine as _;
        let service = Service::new(MemoryStore::default(), dekki_auth::TestVerifier);
        let owner = principal("owner");
        let machine = TableMachine::default();
        let state = SessionState::create(
            "Friday game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let ctx = Context {
            now_ms: 1_000,
            seed: [7; 32],
        };
        let mut state = machine
            .apply(
                &state,
                &owner,
                &TableCommand::SelectGame {
                    rules: dekki_proto::v1::GameRules {
                        game: dekki_proto::v1::Game::Hearts as i32,
                        rules_version: "1".to_owned(),
                        settings: None,
                    },
                },
                &ctx,
            )
            .expect("selecting Hearts succeeds")
            .state;
        let table = TableId("table-1".to_owned());
        let view = service
            .view(&table, &Head::new(state.clone(), 0), &owner)
            .expect("owner view");
        assert_eq!(view.computer_seats, Vec::<u32>::new());
        let lifecycle = state.lifecycle().clone();
        let seating = state
            .seating
            .as_mut()
            .expect("selecting a game seats the owner");
        for seat in [2, 4] {
            seating
                .add_computer(&lifecycle, crate::machine::OWNER_ID, seat)
                .expect("the host adds a computer");
        }
        let view = service
            .view(&table, &Head::new(state, 0), &owner)
            .expect("owner view");
        assert_eq!(view.computer_seats, vec![2, 4]);
        // The computer seats are not members and no member claims
        // their seat numbers.
        assert_eq!(view.members.len(), 1);
        assert_eq!(view.members[0].seat_number, Some(1));
    }

    /// A recording [`ComputerMoveScheduler`] for the scheduling
    /// call-site tests (#1564).
    #[derive(Default)]
    struct RecordingScheduler {
        calls: Mutex<Vec<(String, String, u64, u64)>>,
        fail: bool,
    }

    impl ComputerMoveScheduler for RecordingScheduler {
        fn schedule_computer_move(
            &self,
            table: &TableId,
            turn: &ComputerTurn,
            authority_epoch: u64,
        ) -> Result<(), String> {
            self.calls.lock().expect("lock").push((
                table.0.clone(),
                turn.hand_id.clone(),
                turn.token,
                authority_epoch,
            ));
            if self.fail {
                Err("queue unavailable".to_owned())
            } else {
                Ok(())
            }
        }
    }

    /// A solo Big Two table (owner plus three computers) whose head
    /// waits on a computer seat, as the timer tests build it.
    fn solo_computer_table(owner: &Principal) -> (TableId, SessionState, ComputerTurn) {
        use dekki_table::command::Machine as _;
        let machine = TableMachine::default();
        let ctx = Context {
            now_ms: 1_000,
            seed: [7; 32],
        };
        let state = SessionState::create(
            "Solo game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        let mut state = machine
            .apply(
                &state,
                owner,
                &TableCommand::SelectGame {
                    rules: dekki_proto::v1::GameRules {
                        game: dekki_proto::v1::Game::BigTwo as i32,
                        rules_version: "1".to_owned(),
                        settings: Some(dekki_proto::v1::game_rules::Settings::BigTwo(
                            dekki_proto::v1::BigTwoRules {
                                three_diamonds_every_hand: false,
                                stop_on_first_out: false,
                            },
                        )),
                    },
                },
                &ctx,
            )
            .expect("select succeeds")
            .state;
        let lifecycle = state.lifecycle().clone();
        let seating = state.seating.as_mut().expect("selecting seats the owner");
        for seat in 2..=4 {
            seating
                .add_computer(&lifecycle, crate::machine::OWNER_ID, seat)
                .expect("the host adds a computer");
        }
        state = machine
            .apply(
                &state,
                owner,
                &TableCommand::BeginHand {
                    hand_id: "hand-1".to_owned(),
                },
                &ctx,
            )
            .expect("the owner and three computers start a hand")
            .state;
        while machine.computer_turn(&state).is_none() {
            let (_seat, action) = state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .computer_action(&[dekki_rules_core::Seat(1)])
                .expect("the human has a move");
            state = machine
                .apply(
                    &state,
                    owner,
                    &TableCommand::Act {
                        hand_id: "hand-1".to_owned(),
                        action,
                    },
                    &ctx,
                )
                .expect("the owner moves")
                .state;
        }
        let turn = machine.computer_turn(&state).expect("a computer turn");
        (TableId("table-1".to_owned()), state, turn)
    }

    #[test]
    fn committed_command_schedules_the_waiting_computer_move() {
        // #1564: the scheduling call site. A committed member command
        // whose head waits on a computer seat schedules that exact
        // turn at the head's authority epoch; a replay re-attempts
        // the same deterministic schedule (the lost-schedule
        // recovery), and a failing scheduler never fails the commit.
        let owner = principal("owner");
        let (table, state, turn) = solo_computer_table(&owner);
        let store = MemoryStore::default();
        store.create(&table, Head::new(state, 3)).expect("create");
        let scheduler = Arc::new(RecordingScheduler::default());
        let service = Service::new(store, dekki_auth::TestVerifier)
            .with_computer_move_scheduler(scheduler.clone());
        let request = ApplyCommandRequest {
            session_id: table.0.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            expected_state_version: 0,
            authority_epoch: 3,
            expected_turn_token: 0,
            // SetReady commits mid-hand without moving the turn
            // (SetTurnTimer is between-hands only and would be
            // refused HandInProgress), leaving the same computer
            // turn waiting at the head.
            command: Some(apply_command_request::Command::SetReady(
                dekki_proto::v1::SetReady { ready: true },
            )),
        };
        service
            .apply_command(&owner, &request)
            .expect("the owner command commits");
        let expected = vec![(table.0.clone(), turn.hand_id.clone(), turn.token, 3)];
        assert_eq!(*scheduler.calls.lock().expect("lock"), expected);
        // Replay: same request, same schedule attempt, still Ok.
        service
            .apply_command(&owner, &request)
            .expect("the replay returns its receipt");
        assert_eq!(scheduler.calls.lock().expect("lock").len(), 2);

        // A failing scheduler is logged, not surfaced: the commit
        // stands and the next commit retries the schedule.
        let (table, state, _turn) = solo_computer_table(&owner);
        let store = MemoryStore::default();
        store.create(&table, Head::new(state, 3)).expect("create");
        let failing = Arc::new(RecordingScheduler {
            calls: Mutex::new(Vec::new()),
            fail: true,
        });
        let service = Service::new(store, dekki_auth::TestVerifier)
            .with_computer_move_scheduler(failing.clone());
        service
            .apply_command(&owner, &request)
            .expect("a scheduling failure does not fail the commit");
        assert_eq!(failing.calls.lock().expect("lock").len(), 1);

        // No scheduler attached: the same commit schedules nothing
        // and still succeeds (local runs without timer config).
        let (table, state, _turn) = solo_computer_table(&owner);
        let store = MemoryStore::default();
        store.create(&table, Head::new(state, 3)).expect("create");
        let service = Service::new(store, dekki_auth::TestVerifier);
        service
            .apply_command(&owner, &request)
            .expect("no scheduler, no failure");
        // And the direct hook is a no-op without a scheduler or a
        // waiting computer turn.
        service.schedule_next_computer_move(&table);
        service.schedule_next_computer_move(&TableId("missing".to_owned()));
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
    fn create_records_the_creator_and_archive_leaves_the_entry() {
        use crate::accounts::{ACCOUNTS_INDEX, account_key, account_key_prefix};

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
        let table = TableId(session_id.clone());
        let key = account_key(&owner, &table);
        // The creator's entry lands with the head, as a member.
        assert_eq!(
            service.store().entry(ACCOUNTS_INDEX, &key).unwrap(),
            Some(AccountMembership::Member.as_bytes().to_vec())
        );
        // It is enumerable under the owner's prefix.
        let page = service
            .store()
            .list_entries(ACCOUNTS_INDEX, &account_key_prefix(&owner), None, 0)
            .unwrap();
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.entries[0].0, key);
        // Archiving and restoring the table leave the entry alone: the
        // head's phase is what makes the table archived for the list.
        let archive = |version: u64, request_id: &str| ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: request_id.to_owned(),
            expected_state_version: version,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::Archive(
                dekki_proto::v1::Empty {},
            )),
        };
        service
            .apply_command(&owner, &archive(1, "123e4567-e89b-12d3-a456-426614174001"))
            .expect("owner archives");
        assert_eq!(
            service.store().entry(ACCOUNTS_INDEX, &key).unwrap(),
            Some(AccountMembership::Member.as_bytes().to_vec())
        );
        let restore = ApplyCommandRequest {
            command: Some(apply_command_request::Command::Restore(
                dekki_proto::v1::Empty {},
            )),
            ..archive(2, "123e4567-e89b-12d3-a456-426614174002")
        };
        service
            .apply_command(&owner, &restore)
            .expect("owner restores");
        assert_eq!(
            service.store().entry(ACCOUNTS_INDEX, &key).unwrap(),
            Some(AccountMembership::Member.as_bytes().to_vec())
        );
    }

    #[test]
    fn leave_marks_the_leaver_retired_but_keeps_the_entry_listed() {
        use crate::accounts::{ACCOUNTS_INDEX, account_key, account_key_prefix};

        let store = MemoryStore::default();
        let service = Service::new(store, dekki_auth::TestVerifier);
        let owner = principal("owner");
        let guest = principal("guest");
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
        let table = TableId(session_id.clone());
        // Seed the guest through the store's own execute path with the
        // same Put the service derives for Join; the leave below still
        // goes through the service and its `execute_indexed` wiring.
        let join = Request {
            key: ReceiptKey {
                principal: guest.clone(),
                request_id: RequestId(1),
            },
            digest: PayloadDigest([0; 32]),
            // The fresh session is version 1: the mint commit lands
            // with the create.
            expected_version: 1,
            expected_turn_token: 0,
            authority_epoch: 0,
            command: TableCommand::Join {
                invite_epoch: 1,
                display_name: "Guest".to_owned(),
            },
        };
        let joined = dekki_store::execute_indexed(
            service.store(),
            &TableMachine::default(),
            &table,
            &join,
            &new_context(),
            |_| vec![put_op(&guest, &table, AccountMembership::Member)],
        )
        .expect("guest joins");
        assert!(matches!(joined, Outcome::Committed(_)));
        let key = account_key(&guest, &table);
        assert_eq!(
            service.store().entry(ACCOUNTS_INDEX, &key).unwrap(),
            Some(AccountMembership::Member.as_bytes().to_vec()),
            "the seeded join put the guest's entry"
        );
        // Leaving between hands retires the member, and the entry flips
        // to `retired` instead of disappearing: the table stays listed
        // as history-only per #70.
        let leave = ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
            expected_state_version: 2,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::LeaveSession(
                dekki_proto::v1::Empty {},
            )),
        };
        // The leave commits and answers with its receipt: the retired
        // caller receives no session view, instead of the old NotMember
        // failure at the view step (#354). The entry below proves the
        // commit landed with its ops.
        let left = service
            .apply_command(&guest, &leave)
            .expect("the committed leave answers");
        assert_eq!(left.committed_state_version, 3);
        assert!(left.session.is_none(), "a retired caller gets no view");
        assert_eq!(
            service.store().entry(ACCOUNTS_INDEX, &key).unwrap(),
            Some(AccountMembership::Retired.as_bytes().to_vec())
        );
        let page = service
            .store()
            .list_entries(ACCOUNTS_INDEX, &account_key_prefix(&guest), None, 0)
            .unwrap();
        assert_eq!(
            page.entries,
            vec![(key, AccountMembership::Retired.as_bytes().to_vec())]
        );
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
    fn idle_leave_returns_the_receipt_without_a_session_view() {
        let store = MemoryStore::default();
        let service = Service::new(store, dekki_auth::TestVerifier);
        let owner = principal("owner");
        let guest = principal("guest");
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
        let table = TableId(session_id.clone());
        join_guest(&service, &table, &guest, "Guest", 1);
        let version = service
            .store()
            .head(&table)
            .expect("the table exists")
            .version;
        let leave = ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
            expected_state_version: version,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::LeaveSession(
                dekki_proto::v1::Empty {},
            )),
        };
        // The idle leave retires the guest at once, so the committed
        // response carries the receipt with no session payload — never
        // a NotMember failure for a membership change that landed.
        let left = service
            .apply_command(&guest, &leave)
            .expect("the committed leave answers");
        assert_eq!(left.committed_state_version, version + 1);
        assert!(left.session.is_none(), "a retired caller gets no view");
        // A retry with the same request ID replays the same receipt.
        let replayed = service
            .apply_command(&guest, &leave)
            .expect("a leave retry answers");
        assert_eq!(replayed.committed_state_version, version + 1);
        assert_eq!(replayed.committed_event_cursor, left.committed_event_cursor);
        assert!(replayed.session.is_none(), "a replay gets no view");
        // Membership state: the guest is gone from the owner's view,
        // and the guest's own reads stay refused.
        let after = service
            .get_session(
                &owner,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("the owner reads the session");
        let members = after.session.expect("view").members;
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].member_id, "1");
        let refused = service.get_session(&guest, &GetSessionRequest { session_id });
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

    #[test]
    fn report_name_is_per_canonical_identity() {
        let store = MemoryStore::default();
        let service = Service::new(store, dekki_auth::TestVerifier);
        let session_id = session_for_reporting(&service);
        let owner = principal("owner");
        // The same subject under another issuer is another reporter —
        // and another member of this table.
        let owner_other_issuer = Principal {
            issuer: "https://securetoken.google.com/dekki-staging".to_owned(),
            subject: owner.subject.clone(),
            kind: owner.kind.clone(),
        };
        let table = TableId(session_id.clone());
        join_guest(&service, &table, &owner_other_issuer, "Owner (staging)", 2);

        let request_id = "123e4567-e89b-12d3-a456-426614174100";
        let request = report_request(&session_id, request_id);
        let filed = service
            .report_name_at(&owner, &request, 1_000)
            .expect("report files");
        // Same subject, same request ID, other issuer: a second report,
        // not a replay of the first.
        let filed_other_issuer = service
            .report_name_at(&owner_other_issuer, &request, 1_000)
            .expect("other issuer's report files");
        assert_ne!(filed_other_issuer.report_id, filed.report_id);
        assert_eq!(service.report_store().list(10).len(), 2);
        let stored = service.report_store().list(10);
        assert!(
            stored
                .iter()
                .any(|r| r.reporter_issuer == owner.issuer && r.report_id == filed.report_id)
        );
        assert!(
            stored
                .iter()
                .any(|r| r.reporter_issuer == owner_other_issuer.issuer
                    && r.report_id == filed_other_issuer.report_id)
        );

        // A sign-in provider change keeps the identity: the same
        // issuer and subject retrying the same request ID replays the
        // original report, stores nothing new, and consumes no quota.
        let owner_apple = Principal {
            issuer: owner.issuer.clone(),
            subject: owner.subject.clone(),
            kind: PrincipalKind::Account {
                provider: "apple.com".to_owned(),
            },
        };
        let retried = service
            .report_name_at(&owner_apple, &request, 2_000)
            .expect("provider-change retry answers");
        assert_eq!(retried, filed);
        assert_eq!(service.report_store().list(10).len(), 2);

        // Exhaust the first issuer's quota; the second issuer still
        // has its own.
        for i in 1..MAX_REPORTS_PER_HOUR {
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
        let other_issuer = service.report_name_at(
            &owner_other_issuer,
            &report_request(&session_id, "123e4567-e89b-12d3-a456-426614175001"),
            1_001,
        );
        assert!(other_issuer.is_ok(), "other issuer has its own quota");
        assert_eq!(
            service.report_store().list(100).len(),
            MAX_REPORTS_PER_HOUR + 2
        );
    }

    /// Join a guest straight through the store: there is no Join wire
    /// command yet (invites are the open #73 remainder), so the test
    /// drives the machine the way `history`'s tests do.
    fn join_guest(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
        table: &TableId,
        who: &Principal,
        display_name: &str,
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
            command: TableCommand::Join {
                invite_epoch: 1,
                display_name: display_name.to_owned(),
            },
        };
        let outcome = execute(
            service.store(),
            &TableMachine::default(),
            table,
            &request,
            &Context {
                now_ms: 1_000,
                seed: [7; 32],
            },
        )
        .expect("the store answers");
        assert!(
            matches!(outcome, Outcome::Committed(_)),
            "join commits: {outcome:?}"
        );
    }

    /// Apply one wire command through the service and return the response.
    fn apply(
        service: &Service<
            MemoryStore<SessionState, TableEvent, Principal>,
            dekki_auth::TestVerifier,
        >,
        who: &Principal,
        session_id: &str,
        request_id: &str,
        version: u64,
        turn_token: u64,
        command: apply_command_request::Command,
    ) -> ApplyCommandResponse {
        service
            .apply_command(
                who,
                &ApplyCommandRequest {
                    session_id: session_id.to_owned(),
                    request_id: request_id.to_owned(),
                    expected_state_version: version,
                    authority_epoch: 0,
                    expected_turn_token: turn_token,
                    command: Some(command),
                },
            )
            .unwrap_or_else(|error| panic!("command applies: {error}"))
    }

    #[test]
    fn act_plays_a_hearts_pass_through_the_service() {
        let store = MemoryStore::default();
        let service = Service::new(store, dekki_auth::TestVerifier);
        let owner = principal("owner");
        let guests = ["guest", "third", "fourth"]
            .iter()
            .map(|subject| principal(subject))
            .collect::<Vec<_>>();
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174010".to_owned(),
                    title: "Friday".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("view").session_id;
        let table = TableId(session_id.clone());
        for (index, guest) in guests.iter().enumerate() {
            join_guest(
                &service,
                &table,
                guest,
                &format!("Guest {}", index + 1),
                u128::try_from(index + 1).expect("small number"),
            );
        }
        // Select Hearts (version 4: create is version 1 after the mint
        // commit, plus three joins), seat the three guests (5, 6, 7).
        let mut version = 4;
        let selected = apply(
            &service,
            &owner,
            &session_id,
            "123e4567-e89b-12d3-a456-426614174011",
            version,
            0,
            apply_command_request::Command::SelectGame(dekki_proto::v1::GameRules {
                game: dekki_proto::v1::Game::Hearts as i32,
                rules_version: "1".to_owned(),
                settings: None,
            }),
        );
        version = selected.committed_state_version;
        for (index, _) in guests.iter().enumerate() {
            let member = u64::try_from(index + 2).expect("small ID");
            let seated = apply(
                &service,
                &owner,
                &session_id,
                &format!("123e4567-e89b-12d3-a456-42661417401{}", index + 2),
                version,
                0,
                apply_command_request::Command::SetSeat(dekki_proto::v1::SeatChange {
                    member_id: member.to_string(),
                    seat_number: Some(u32::try_from(member).expect("small seat")),
                }),
            );
            version = seated.committed_state_version;
        }
        // Begin the hand: the view carries the dealt hand in the passing
        // phase, with the acting member holding thirteen cards.
        let begun = apply(
            &service,
            &owner,
            &session_id,
            "123e4567-e89b-12d3-a456-426614174015",
            version,
            0,
            apply_command_request::Command::StartHand(dekki_proto::v1::Empty {}),
        );
        version = begun.committed_state_version;
        let session = begun.session.expect("begin returns a session");
        let hand = session.active_hand.expect("a hand is dealt");
        assert_eq!(hand.stage, "passing");
        // The mint commit's SessionChanged event takes cursor 1, so the
        // three joins take 2–4, SelectGame 5, the seats 6–8, and the
        // hand starts at cursor 9.
        assert_eq!(hand.hand_id, "hand-9");
        let acting_id = hand.acting_member_id.expect("a member is to act");
        let acting: u64 = acting_id.parse().expect("a numeric member ID");
        // Members were seated at their own numbers above, so the
        // projection names the acting member's table seat (#1564).
        assert_eq!(
            hand.acting_seat_number,
            Some(u32::try_from(acting).expect("small seat"))
        );
        let actor = if acting == 1 {
            &owner
        } else {
            &guests[usize::try_from(acting - 2).expect("small ID")]
        };
        let fetched = service
            .get_session(
                actor,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("the acting member reads the session");
        let view = fetched
            .session
            .expect("view")
            .active_hand
            .expect("a hand is dealt");
        assert_eq!(view.own_cards.len(), 13);
        let pass = view
            .legal_actions
            .iter()
            .find_map(|legal| match &legal.action {
                Some(dekki_proto::v1::legal_action::Action::PassCards(selection)) => {
                    Some(selection.clone())
                }
                _ => None,
            })
            .expect("a pass is offered");
        assert_eq!(pass.eligible_cards.len(), 13);
        let picks: Vec<dekki_proto::v1::Card> =
            pass.eligible_cards.iter().take(3).cloned().collect();
        let act_request = ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174016".to_owned(),
            expected_state_version: version,
            authority_epoch: 0,
            expected_turn_token: 1,
            command: Some(apply_command_request::Command::Act(TurnCommand {
                hand_id: hand.hand_id.clone(),
                action: Some(dekki_proto::v1::turn_command::Action::Hearts(
                    dekki_proto::v1::HeartsCommand {
                        action: Some(dekki_proto::v1::hearts_command::Action::PassCards(
                            dekki_proto::v1::CardList { cards: picks },
                        )),
                    },
                )),
            })),
        };
        let acted = service
            .apply_command(actor, &act_request)
            .expect("the acting member's pass applies");
        assert_eq!(acted.committed_state_version, version + 1);
        // The turn moved on: another member is to act now.
        let after = acted.session.expect("act returns a session");
        let next = after
            .active_hand
            .expect("the hand continues")
            .acting_member_id
            .expect("another member is to act");
        assert_ne!(next, acting_id);
        // Replaying the same pass returns the original receipt.
        let replayed = service
            .apply_command(actor, &act_request)
            .expect("a replay answers");
        assert_eq!(replayed.committed_state_version, version + 1);
        // A stale turn token aborts instead of applying twice.
        let stale = service.apply_command(
            actor,
            &ApplyCommandRequest {
                request_id: "123e4567-e89b-12d3-a456-426614174017".to_owned(),
                expected_turn_token: 1,
                expected_state_version: version + 1,
                ..act_request.clone()
            },
        );
        assert!(matches!(
            stale,
            Err(ServiceError::Refused(CommandError::StaleTurn))
        ));
    }

    #[test]
    fn report_store_unavailable_is_a_retryable_503() {
        use crate::safety::reports::{Report, ReportStoreError, SubmitOutcome};

        /// A report store whose backend is down: every submit fails.
        struct DownStore;

        impl crate::safety::reports::ReportStore for DownStore {
            fn submit(
                &self,
                _report: Report,
                _request_id: &str,
                _now_ms: u64,
            ) -> Result<SubmitOutcome, ReportStoreError> {
                Err(ReportStoreError::Unavailable(
                    "Firestore operation failed: down".to_owned(),
                ))
            }

            fn list(&self, _limit: usize) -> Vec<Report> {
                Vec::new()
            }
        }

        let store = MemoryStore::default();
        let service = Service::with_report_store(
            store,
            dekki_auth::TestVerifier,
            std::sync::Arc::new(DownStore),
        );
        let session_id = session_for_reporting(&service);
        let owner = principal("owner");
        let failed = service.report_name_at(
            &owner,
            &report_request(&session_id, "123e4567-e89b-12d3-a456-426614176000"),
            1_000,
        );
        assert_eq!(
            failed,
            Err(ServiceError::Unavailable(
                "Firestore operation failed: down".to_owned()
            ))
        );
        assert_eq!(failed.expect_err("unavailable").wire().code, "unavailable");
    }

    // --- Invite slice (#73) ---

    type TestService =
        Service<MemoryStore<SessionState, TableEvent, Principal>, dekki_auth::TestVerifier>;

    fn test_service() -> TestService {
        Service::new(MemoryStore::default(), dekki_auth::TestVerifier)
    }

    /// Create a session and return its ID plus the owner's join code.
    fn create_owned_session(service: &TestService) -> (String, String) {
        let owner = principal("owner");
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday game".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let view = created.session.expect("create returns a view");
        let code = view.join_code.expect("the owner sees the code");
        (view.session_id, code)
    }

    fn join_request(request_id: &str, code: &str, display_name: &str) -> JoinSessionRequest {
        JoinSessionRequest {
            request_id: request_id.to_owned(),
            join_code: code.to_owned(),
            display_name: display_name.to_owned(),
        }
    }

    /// A fresh UUID-shaped request ID for the `n`th guess, so every
    /// attempt is a new receipt.
    fn guess_request_id(n: u32) -> String {
        format!("123e4567-e89b-12d3-a456-{n:012}")
    }

    #[test]
    fn create_mints_a_real_join_code_and_a_retry_returns_the_same_code() {
        let service = test_service();
        let owner = principal("owner");
        let (session_id, code) = create_owned_session(&service);
        assert_eq!(code.len(), 9, "an 8-char code with its dash");
        assert!(
            dekki_invite::InviteCode::parse(&code).is_some(),
            "the code parses: {code}"
        );
        // Retrying the create returns the same session and the same code.
        let retried = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                    title: "Friday game".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("a create retry succeeds");
        let view = retried.session.expect("a retry returns a view");
        assert_eq!(view.session_id, session_id);
        assert_eq!(view.join_code.as_deref(), Some(code.as_str()));
    }

    #[test]
    fn resolve_invite_answers_the_title_for_a_live_code() {
        let service = test_service();
        let (_, code) = create_owned_session(&service);
        let resolved = service
            .resolve_invite(
                &principal("guest"),
                &ResolveInviteRequest {
                    join_code: code.clone(),
                },
            )
            .expect("a live code resolves");
        assert_eq!(resolved.title, "Friday game");
        assert_eq!(resolved.authority, dekki_proto::v1::Authority::Cloud as i32);
    }

    #[test]
    fn resolve_rejects_unknown_malformed_and_rotated_codes() {
        let service = test_service();
        let owner = principal("owner");
        let (session_id, code) = create_owned_session(&service);
        for bad in ["ABCD-EFGH", "not a code!!", ""] {
            let refused = service.resolve_invite(
                &principal("guest"),
                &ResolveInviteRequest {
                    join_code: bad.to_owned(),
                },
            );
            assert!(
                matches!(refused, Err(ServiceError::InviteInactive)),
                "resolving {bad:?} is inactive: {refused:?}"
            );
        }
        // Rotate: the old code dies, the new code resolves.
        let rotated = apply(
            &service,
            &owner,
            &session_id,
            "123e4567-e89b-12d3-a456-426614174001",
            1,
            0,
            apply_command_request::Command::RotateInvite(dekki_proto::v1::Empty {}),
        );
        assert_eq!(rotated.committed_state_version, 2);
        let refused = service.resolve_invite(
            &principal("guest"),
            &ResolveInviteRequest {
                join_code: code.clone(),
            },
        );
        assert!(
            matches!(refused, Err(ServiceError::InviteInactive)),
            "the rotated code is inactive: {refused:?}"
        );
        let view = service
            .get_session(
                &owner,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("owner reads")
            .session
            .expect("view");
        let new_code = view.join_code.expect("the owner sees the new code");
        assert_ne!(new_code, code);
        service
            .resolve_invite(
                &principal("guest"),
                &ResolveInviteRequest {
                    join_code: new_code,
                },
            )
            .expect("the new code resolves");
    }

    #[test]
    fn join_admits_and_replays_idempotently() {
        let service = test_service();
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        let joined = service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("a live code admits");
        let view = joined.session.expect("join returns a view");
        assert_eq!(view.session_id, session_id);
        assert_eq!(view.members.len(), 2);
        // The new member's view carries no code: only the owner sees it.
        assert_eq!(view.join_code, None);
        // Retrying with the same request ID replays the original receipt.
        let replayed = service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("a join retry replays");
        let view = replayed.session.expect("a retry returns a view");
        assert_eq!(view.session_id, session_id);
        assert_eq!(view.members.len(), 2, "no duplicate member");
    }

    #[test]
    fn idle_member_is_projected_away_and_activity_clears_it() {
        // #75 slice 2: views record the viewer's authenticated
        // activity, sweep, and project MemberView.away.
        let service = test_service();
        let owner = principal("owner");
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        let joined = service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        let view = joined.session.expect("join returns a view");
        assert!(
            view.members.iter().all(|member| !member.away),
            "nobody is Away right after joining"
        );
        let guest_id: u64 = view.viewer_member_id.parse().expect("numeric member id");
        // Backdate the guest past the 60s threshold, as if their last
        // authenticated activity was then and they went silent.
        {
            let mut tracker = PresenceTracker::new();
            tracker.record_activity(
                MemberId(guest_id),
                now_ms() - dekki_table::timer::presence::AWAY_THRESHOLD_MS - 1_000,
            );
            service
                .presence
                .lock()
                .expect("presence lock")
                .insert(TableId(session_id.clone()), tracker);
        }
        let view = service
            .get_session(
                &owner,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("owner reads")
            .session
            .expect("view");
        let away_of = |view: &SessionView, member_id: &str| {
            view.members
                .iter()
                .find(|member| member.member_id == member_id)
                .expect("member listed")
                .away
        };
        assert!(away_of(&view, &guest_id.to_string()), "idle guest is Away");
        assert!(
            !away_of(&view, &view.viewer_member_id.clone()),
            "the viewing owner just acted, never Away"
        );
        // The guest's own next authenticated view clears Away at once.
        let view = service
            .get_session(&guest, &GetSessionRequest { session_id })
            .expect("guest reads")
            .session
            .expect("view");
        assert!(
            !away_of(&view, &guest_id.to_string()),
            "activity clears Away"
        );
    }

    #[test]
    fn away_owner_projects_the_acting_leader_until_they_return() {
        // #87: `leader_member_id` follows the Away snapshot — the
        // guest is the acting leader while the owner is Away, and
        // the owner's next authenticated view retakes the lead.
        let service = test_service();
        let owner = principal("owner");
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        let joined = service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        let view = joined.session.expect("join returns a view");
        let guest_id = view.viewer_member_id.clone();
        assert_eq!(view.leader_member_id.as_deref(), Some("1"));
        // Backdate the owner past the 60s threshold: seen, then idle.
        {
            let mut tracker = PresenceTracker::new();
            tracker.record_activity(
                MemberId(1),
                now_ms() - dekki_table::timer::presence::AWAY_THRESHOLD_MS - 1_000,
            );
            service
                .presence
                .lock()
                .expect("presence lock")
                .insert(TableId(session_id.clone()), tracker);
        }
        let view = service
            .get_session(
                &guest,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("guest reads")
            .session
            .expect("view");
        assert_eq!(
            view.leader_member_id.as_deref(),
            Some(guest_id.as_str()),
            "the guest is acting leader while the owner is Away"
        );
        // The owner's return is authenticated activity: Away clears
        // and the owner leads again in the same projection.
        let view = service
            .get_session(&owner, &GetSessionRequest { session_id })
            .expect("owner reads")
            .session
            .expect("view");
        assert_eq!(view.leader_member_id.as_deref(), Some("1"));
    }

    #[test]
    fn acting_leader_command_commits_while_the_owner_is_away() {
        // #87: the presence sync folds into the command commit, so
        // the guest's leader-only SelectGame authorizes while the
        // owner is Away — with no prior poll by the guest — and the
        // synced leader/presence persists in the head.
        let service = test_service();
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        let joined = service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        let view = joined.session.expect("join returns a view");
        let guest_id = view.viewer_member_id.clone();
        // Backdate the owner past the 60s threshold: seen, then idle.
        {
            let mut tracker = PresenceTracker::new();
            tracker.record_activity(
                MemberId(1),
                now_ms() - dekki_table::timer::presence::AWAY_THRESHOLD_MS - 1_000,
            );
            service
                .presence
                .lock()
                .expect("presence lock")
                .insert(TableId(session_id.clone()), tracker);
        }
        let selected = service
            .apply_command(
                &guest,
                &ApplyCommandRequest {
                    session_id: session_id.clone(),
                    request_id: "123e4567-e89b-12d3-a456-426614174002".to_owned(),
                    expected_state_version: view.state_version,
                    authority_epoch: view.authority_epoch,
                    expected_turn_token: 0,
                    command: Some(apply_command_request::Command::SelectGame(
                        dekki_proto::v1::GameRules {
                            game: dekki_proto::v1::Game::Hearts as i32,
                            rules_version: "1".to_owned(),
                            settings: None,
                        },
                    )),
                },
            )
            .expect("the acting leader selects while the owner is Away");
        let view = selected.session.expect("command returns a view");
        assert_eq!(view.leader_member_id.as_deref(), Some(guest_id.as_str()));
        let head = service
            .store()
            .head(&TableId(session_id))
            .expect("the table exists");
        assert_eq!(
            head.state.lifecycle().leader().map(|member| member.0),
            guest_id.parse::<u64>().ok(),
            "the acting leader persists in the head"
        );
        assert!(!head.state.lifecycle().present().contains(&MemberId(1)));
    }

    #[test]
    fn a_join_retry_with_a_different_name_is_a_genuine_reuse() {
        let service = test_service();
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        let request_id = "123e4567-e89b-12d3-a456-426614174001";
        service
            .join_session(
                &guest,
                &join_request(request_id, &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        // Same request ID, different display name: the digest differs,
        // so this is a genuine reuse, not a replay — refused, not
        // admitted under either name.
        let reused = service.join_session(
            &guest,
            &join_request(request_id, &code, "Someone Else"),
            "203.0.113.7",
        );
        assert!(
            matches!(
                reused,
                Err(ServiceError::Refused(CommandError::RequestReused))
            ),
            "a reused request ID with a different payload is refused: {reused:?}"
        );
        let view = service
            .get_session(&guest, &GetSessionRequest { session_id })
            .expect("guest reads")
            .session
            .expect("view");
        assert_eq!(view.members.len(), 2);
    }

    #[test]
    fn join_records_the_joiner_in_the_accounts_index() {
        use crate::accounts::{ACCOUNTS_INDEX, account_key, account_key_prefix};

        let service = test_service();
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        // The joiner's entry lands with the head, as a member (#257):
        // without it `ListMySessions` (#86) would never list the table
        // for them.
        let table = TableId(session_id);
        let key = account_key(&guest, &table);
        assert_eq!(
            service.store().entry(ACCOUNTS_INDEX, &key).unwrap(),
            Some(AccountMembership::Member.as_bytes().to_vec())
        );
        let page = service
            .store()
            .list_entries(ACCOUNTS_INDEX, &account_key_prefix(&guest), None, 0)
            .unwrap();
        assert_eq!(page.entries.len(), 1);
        assert_eq!(page.entries[0].0, key);
    }

    // --- Member blocking (#71) ---

    fn block_request(request_id: &str, session_id: &str, member_id: &str) -> BlockMemberRequest {
        BlockMemberRequest {
            request_id: request_id.to_owned(),
            session_id: session_id.to_owned(),
            member_id: member_id.to_owned(),
        }
    }

    fn unblock_request(
        request_id: &str,
        session_id: &str,
        member_id: &str,
    ) -> UnblockMemberRequest {
        UnblockMemberRequest {
            request_id: request_id.to_owned(),
            session_id: session_id.to_owned(),
            member_id: member_id.to_owned(),
        }
    }

    /// A second table for `owner`, with its join code.
    fn create_another_session(
        service: &TestService,
        owner: &Principal,
        request_id: &str,
        title: &str,
    ) -> (String, String) {
        let created = service
            .create_session(
                owner,
                &CreateSessionRequest {
                    request_id: request_id.to_owned(),
                    title: title.to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let view = created.session.expect("create returns a view");
        let code = view.join_code.expect("the owner sees the code");
        (view.session_id, code)
    }

    #[test]
    fn blocking_refuses_shared_new_tables_in_both_directions() {
        let service = test_service();
        let owner = principal("owner");
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");

        // The owner blocks the guest (member 2). Re-blocking is a no-op.
        for request_id in [
            "123e4567-e89b-12d3-a456-426614174002",
            "123e4567-e89b-12d3-a456-426614174003",
        ] {
            let blocked = service
                .block_member(&owner, &block_request(request_id, &session_id, "2"))
                .expect("block succeeds");
            assert!(blocked.blocked);
        }
        // The owner's view marks the guest; the guest's view reveals
        // nothing about being blocked.
        let owner_view = service
            .get_session(
                &owner,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("owner reads")
            .session
            .expect("view");
        assert!(
            owner_view
                .members
                .iter()
                .find(|member| member.member_id == "2")
                .expect("guest listed")
                .blocked_by_viewer
        );
        let guest_view = service
            .get_session(
                &guest,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("blocking never removes a co-member")
            .session
            .expect("view");
        assert!(
            guest_view
                .members
                .iter()
                .all(|member| !member.blocked_by_viewer),
            "the blocked member sees no block"
        );

        // Direction one: the blocked guest cannot join the owner's
        // new table.
        let (_second_id, second_code) = create_another_session(
            &service,
            &owner,
            "123e4567-e89b-12d3-a456-426614174004",
            "Saturday game",
        );
        let refused = service.join_session(
            &guest,
            &join_request(
                "123e4567-e89b-12d3-a456-426614174005",
                &second_code,
                "Guest",
            ),
            "203.0.113.7",
        );
        assert_eq!(refused, Err(ServiceError::Blocked));
        assert_eq!(
            refused.expect_err("blocked").wire().code,
            "permission_denied"
        );
        assert_eq!(
            ServiceError::Blocked.error_info("JoinSession").reason,
            ErrorReason::BlockedMember as i32
        );

        // Direction two: the owner cannot join a new table where the
        // guest they blocked is already a member. Same error, so the
        // direction is never revealed.
        let (_guest_id, guest_code) = create_another_session(
            &service,
            &guest,
            "123e4567-e89b-12d3-a456-426614174006",
            "Guest game",
        );
        let refused = service.join_session(
            &owner,
            &join_request("123e4567-e89b-12d3-a456-426614174007", &guest_code, "Owner"),
            "203.0.113.7",
        );
        assert_eq!(refused, Err(ServiceError::Blocked));

        // Unblocking readmits: the guest joins the second table.
        let unblocked = service
            .unblock_member(
                &owner,
                &unblock_request("123e4567-e89b-12d3-a456-426614174008", &session_id, "2"),
            )
            .expect("unblock succeeds");
        assert!(!unblocked.blocked);
        service
            .join_session(
                &guest,
                &join_request(
                    "123e4567-e89b-12d3-a456-426614174009",
                    &second_code,
                    "Guest",
                ),
                "203.0.113.7",
            )
            .expect("unblocked guest joins");
    }

    #[test]
    fn block_member_validates_caller_and_target() {
        let service = test_service();
        let owner = principal("owner");
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");

        // Blocking oneself is refused.
        assert!(matches!(
            service.block_member(
                &owner,
                &block_request("123e4567-e89b-12d3-a456-426614174002", &session_id, "1"),
            ),
            Err(ServiceError::InvalidArgument(_))
        ));
        // A stranger cannot block through a table they are not on.
        assert!(matches!(
            service.block_member(
                &principal("stranger"),
                &block_request("123e4567-e89b-12d3-a456-426614174003", &session_id, "2"),
            ),
            Err(ServiceError::Refused(CommandError::Domain(
                TableError::NotMember
            )))
        ));
        // Unknown and malformed member IDs are refused.
        for member_id in ["99", "guest", ""] {
            assert!(
                matches!(
                    service.block_member(
                        &owner,
                        &block_request(
                            "123e4567-e89b-12d3-a456-426614174004",
                            &session_id,
                            member_id,
                        ),
                    ),
                    Err(ServiceError::InvalidArgument(_))
                ),
                "member_id {member_id:?} is refused"
            );
        }
        // An unknown session is not found.
        assert!(matches!(
            service.block_member(
                &owner,
                &block_request("123e4567-e89b-12d3-a456-426614174005", "nope", "2"),
            ),
            Err(ServiceError::NotFound)
        ));
        // Unblocking someone never blocked is a no-op.
        let unblocked = service
            .unblock_member(
                &owner,
                &unblock_request("123e4567-e89b-12d3-a456-426614174006", &session_id, "2"),
            )
            .expect("unblock no-op succeeds");
        assert!(!unblocked.blocked);
    }

    #[test]
    fn a_removed_member_can_still_be_blocked() {
        let service = test_service();
        let owner = principal("owner");
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        // The owner removes the guest (#58), then blocks them: the
        // binding survives retirement, so the block still resolves.
        let view = service
            .get_session(
                &owner,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("owner reads")
            .session
            .expect("view");
        apply(
            &service,
            &owner,
            &session_id,
            "123e4567-e89b-12d3-a456-426614174002",
            view.state_version,
            0,
            apply_command_request::Command::RemoveMember(dekki_proto::v1::RemoveMember {
                member_id: "2".to_owned(),
            }),
        );
        let blocked = service
            .block_member(
                &owner,
                &block_request("123e4567-e89b-12d3-a456-426614174003", &session_id, "2"),
            )
            .expect("a removed member can be blocked");
        assert!(blocked.blocked);
        // And the block refuses the removed guest a shared new table.
        let (_second_id, second_code) = create_another_session(
            &service,
            &owner,
            "123e4567-e89b-12d3-a456-426614174004",
            "Saturday game",
        );
        assert_eq!(
            service.join_session(
                &guest,
                &join_request(
                    "123e4567-e89b-12d3-a456-426614174005",
                    &second_code,
                    "Guest",
                ),
                "203.0.113.7",
            ),
            Err(ServiceError::Blocked)
        );
    }

    #[test]
    fn blocking_at_the_cap_is_rate_limited_but_reblocking_succeeds() {
        let service = test_service();
        let owner = principal("owner");
        let guest = principal("guest");
        let third = principal("third");
        let (session_id, code) = create_owned_session(&service);
        service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        service
            .join_session(
                &third,
                &join_request("123e4567-e89b-12d3-a456-426614174002", &code, "Third"),
                "203.0.113.8",
            )
            .expect("third joins");
        // Seed the owner's list to the cap, the guest included.
        set_blocked(service.store(), &owner, &guest, true, 1_000).expect("seed guest");
        for index in 1..MAX_BLOCKS {
            set_blocked(
                service.store(),
                &owner,
                &principal(&format!("blocked-{index}")),
                true,
                1_000,
            )
            .expect("seed block list");
        }
        assert_eq!(
            blocked_principals(service.store(), &owner)
                .expect("list blocks")
                .len(),
            MAX_BLOCKS
        );
        // One more distinct member (the third, member 3) is refused.
        assert_eq!(
            service.block_member(
                &owner,
                &block_request("123e4567-e89b-12d3-a456-426614174003", &session_id, "3"),
            ),
            Err(ServiceError::RateLimited("blocks".to_owned()))
        );
        // Re-blocking an already-blocked member at the cap succeeds.
        let blocked = service
            .block_member(
                &owner,
                &block_request("123e4567-e89b-12d3-a456-426614174004", &session_id, "2"),
            )
            .expect("re-block at the cap succeeds");
        assert!(blocked.blocked);
    }

    #[test]
    fn a_join_retry_replays_while_the_ip_is_locked() {
        let service = test_service();
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        let request_id = "123e4567-e89b-12d3-a456-426614174001";
        service
            .join_session(
                &guest,
                &join_request(request_id, &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        // Lock the IP with bad guesses, as in
        // `a_valid_code_is_refused_while_the_ip_is_locked`.
        let table = TableId(session_id.clone());
        let head = service.store().head(&table).expect("the table exists");
        let now = head.state.invite_created_at_ms + 1_000;
        for n in 0..50 {
            let bad = format!("AAAA-{n:04}");
            service
                .join_session_at(
                    &guest,
                    &join_request(&guess_request_id(n), &bad, "Guest"),
                    "203.0.113.7",
                    now,
                )
                .expect_err("bad guesses answer inactive");
        }
        service
            .join_session_at(
                &guest,
                &join_request(&guess_request_id(50), "AAAA-0050", "Guest"),
                "203.0.113.7",
                now,
            )
            .expect_err("the fifty-first guess starts the lockout");
        // The retry carries the same request ID as the committed join:
        // the stored receipt replays it instead of the lockout
        // refusing it.
        let replayed = service
            .join_session_at(
                &guest,
                &join_request(request_id, &code, "Guest"),
                "203.0.113.7",
                now,
            )
            .expect("a join retry replays through the lockout");
        let view = replayed.session.expect("a retry returns a view");
        assert_eq!(view.session_id, session_id);
        assert_eq!(view.members.len(), 2, "no duplicate member");
    }

    #[test]
    fn a_join_retry_replays_after_the_code_expires() {
        let service = test_service();
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        let request_id = "123e4567-e89b-12d3-a456-426614174001";
        service
            .join_session(
                &guest,
                &join_request(request_id, &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        // Ninety-one days later the code is past its 90-day lifetime,
        // so a fresh guess would be inactive — but the stored receipt
        // replays the committed join.
        let table = TableId(session_id.clone());
        let head = service.store().head(&table).expect("the table exists");
        let now = head.state.invite_created_at_ms + 91 * 24 * 60 * 60 * 1_000;
        let replayed = service
            .join_session_at(
                &guest,
                &join_request(request_id, &code, "Guest"),
                "203.0.113.7",
                now,
            )
            .expect("a join retry replays after expiry");
        let view = replayed.session.expect("a retry returns a view");
        assert_eq!(view.session_id, session_id);
        assert_eq!(view.members.len(), 2, "no duplicate member");
    }

    #[test]
    fn owner_sees_the_join_code_and_other_members_do_not() {
        let service = test_service();
        let owner = principal("owner");
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        service
            .join_session(
                &guest,
                &join_request("123e4567-e89b-12d3-a456-426614174001", &code, "Guest"),
                "203.0.113.7",
            )
            .expect("guest joins");
        let owner_view = service
            .get_session(
                &owner,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("owner reads")
            .session
            .expect("view");
        assert_eq!(owner_view.join_code.as_deref(), Some(code.as_str()));
        let guest_view = service
            .get_session(&guest, &GetSessionRequest { session_id })
            .expect("guest reads")
            .session
            .expect("view");
        assert_eq!(guest_view.join_code, None);
    }

    #[test]
    fn unknown_code_guesses_rate_limit_after_ten() {
        let service = test_service();
        let guest = principal("guest");
        for n in 0..10 {
            let refused = service.join_session_at(
                &guest,
                &join_request(&guess_request_id(n), "ABCD-EFGH", "Guest"),
                "203.0.113.7",
                1_000,
            );
            assert!(
                matches!(refused, Err(ServiceError::InviteInactive)),
                "guess {n} is inactive: {refused:?}"
            );
        }
        let limited = service.join_session_at(
            &guest,
            &join_request(&guess_request_id(10), "ABCD-EFGH", "Guest"),
            "203.0.113.7",
            1_000,
        );
        assert!(
            matches!(limited, Err(ServiceError::RateLimited(_))),
            "the eleventh guess is rate-limited: {limited:?}"
        );
    }

    #[test]
    fn one_ip_rate_limits_after_fifty_unknown_guesses() {
        let service = test_service();
        let guest = principal("guest");
        // Each guess uses a fresh code, so only the IP bucket accumulates.
        for n in 0..50 {
            let code = format!("AAAA-{n:04}");
            let refused = service.join_session_at(
                &guest,
                &join_request(&guess_request_id(n), &code, "Guest"),
                "203.0.113.7",
                1_000,
            );
            assert!(
                matches!(refused, Err(ServiceError::InviteInactive)),
                "guess {n} is inactive: {refused:?}"
            );
        }
        let limited = service.join_session_at(
            &guest,
            &join_request(&guess_request_id(50), "AAAA-0050", "Guest"),
            "203.0.113.7",
            1_000,
        );
        assert!(
            matches!(limited, Err(ServiceError::RateLimited(_))),
            "the fifty-first guess from one IP is rate-limited: {limited:?}"
        );
    }

    #[test]
    fn a_valid_code_is_refused_while_the_ip_is_locked() {
        let service = test_service();
        let guest = principal("guest");
        let (session_id, code) = create_owned_session(&service);
        // The guesses run just after the mint: `admits` requires the
        // guess time to be at or after the code's creation, and the
        // lockout must still be in force at that time.
        let table = TableId(session_id.clone());
        let head = service.store().head(&table).expect("the table exists");
        let now = head.state.invite_created_at_ms + 1_000;
        for n in 0..50 {
            let bad = format!("AAAA-{n:04}");
            service
                .join_session_at(
                    &guest,
                    &join_request(&guess_request_id(n), &bad, "Guest"),
                    "203.0.113.7",
                    now,
                )
                .expect_err("bad guesses answer inactive");
        }
        // The fifty-first bad guess starts the IP lockout.
        let limited = service.join_session_at(
            &guest,
            &join_request(&guess_request_id(50), "AAAA-0050", "Guest"),
            "203.0.113.7",
            now,
        );
        assert!(
            matches!(limited, Err(ServiceError::RateLimited(_))),
            "the fifty-first guess starts the lockout: {limited:?}"
        );
        let refused = service.join_session_at(
            &guest,
            &join_request(&guess_request_id(51), &code, "Guest"),
            "203.0.113.7",
            now,
        );
        assert!(
            matches!(refused, Err(ServiceError::RateLimited(_))),
            "a valid code is refused while the IP is locked: {refused:?}"
        );
        // A different IP is unaffected: the lockout is per client.
        service
            .join_session_at(
                &guest,
                &join_request(&guess_request_id(52), &code, "Guest"),
                "203.0.113.8",
                now,
            )
            .expect("another IP joins with the live code");
    }

    /// The captured `invite_lockout` lines for one bucket hash. The
    /// capture sink is process-wide, so other tests' lines are filtered
    /// out by the bucket this test alone produces.
    fn captured_lockouts(capture: &logging::LogCapture, bucket: &str) -> Vec<serde_json::Value> {
        capture
            .lines()
            .iter()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|line| line["event"] == "invite_lockout" && line["bucket"] == bucket)
            .collect()
    }

    #[test]
    fn an_ip_lockout_emits_one_redacted_invite_lockout_event() {
        // Pins the alert contract (#101): the dekki_invite_lockouts
        // metric and the lockout-spike alert count event="invite_lockout"
        // lines, so emission, once-only, and redaction are all asserted.
        let service = test_service();
        let guest = principal("guest");
        let (session_id, _code) = create_owned_session(&service);
        let table = TableId(session_id);
        let head = service.store().head(&table).expect("the table exists");
        let now = head.state.invite_created_at_ms + 1_000;
        // A client IP no other test uses, so its bucket hash is unique
        // in the process-wide capture sink.
        let client_ip = "203.0.113.99";
        let bucket = logging::table_hash(&ip_bucket_key(client_ip));
        let capture = logging::capture_logs();
        for n in 0..50 {
            let bad = format!("AAAA-{n:04}");
            service
                .join_session_at(
                    &guest,
                    &join_request(&guess_request_id(n), &bad, "Guest"),
                    client_ip,
                    now,
                )
                .expect_err("bad guesses answer inactive");
        }
        assert!(
            captured_lockouts(&capture, &bucket).is_empty(),
            "no lockout event before the lockout starts"
        );
        service
            .join_session_at(
                &guest,
                &join_request(&guess_request_id(50), "AAAA-0050", "Guest"),
                client_ip,
                now,
            )
            .expect_err("the fifty-first guess starts the lockout");
        let lines = captured_lockouts(&capture, &bucket);
        assert_eq!(lines.len(), 1, "exactly one lockout event: {lines:?}");
        assert_eq!(
            lines[0],
            serde_json::json!({
                "severity": "INFO",
                "event": "invite_lockout",
                "scope": "ip",
                "bucket": bucket,
            })
        );
        assert!(
            !capture.lines().iter().any(|line| line.contains(client_ip)),
            "the raw client IP never reaches a log line"
        );
        assert!(
            !lines.iter().any(|line| line.to_string().contains("AAAA")),
            "no guessed code reaches the lockout line"
        );
        // A further guess during the lockout starts nothing new and
        // emits nothing new.
        service
            .join_session_at(
                &guest,
                &join_request(&guess_request_id(51), "AAAA-0051", "Guest"),
                client_ip,
                now,
            )
            .expect_err("the lockout is already in force");
        assert_eq!(
            captured_lockouts(&capture, &bucket).len(),
            1,
            "an in-force lockout does not re-emit"
        );
    }

    #[test]
    fn a_code_lockout_emits_one_redacted_invite_lockout_event() {
        let service = test_service();
        let guest = principal("guest");
        let (session_id, _code) = create_owned_session(&service);
        let table = TableId(session_id);
        let head = service.store().head(&table).expect("the table exists");
        let now = head.state.invite_created_at_ms + 1_000;
        // One unknown code guessed from a fresh IP each time, so only
        // the code bucket fills. The code is unique to this test, so
        // its bucket hash is unique in the capture sink.
        let bad_code = "ZZZZ-9999";
        let parsed = InviteCode::parse(bad_code).expect("the fixture code parses");
        let tags = service.invite_tags(&parsed).expect("tags compute");
        let bucket = logging::table_hash(&code_bucket_key(&tags));
        let capture = logging::capture_logs();
        for n in 0..10u32 {
            service
                .join_session_at(
                    &guest,
                    &join_request(&guess_request_id(n), bad_code, "Guest"),
                    &format!("198.51.100.{n}"),
                    now,
                )
                .expect_err("bad guesses answer inactive");
        }
        assert!(
            captured_lockouts(&capture, &bucket).is_empty(),
            "no lockout event before the lockout starts"
        );
        service
            .join_session_at(
                &guest,
                &join_request(&guess_request_id(10), bad_code, "Guest"),
                "198.51.100.10",
                now,
            )
            .expect_err("the eleventh guess starts the code lockout");
        let lines = captured_lockouts(&capture, &bucket);
        assert_eq!(lines.len(), 1, "exactly one lockout event: {lines:?}");
        assert_eq!(
            lines[0],
            serde_json::json!({
                "severity": "INFO",
                "event": "invite_lockout",
                "scope": "code",
                "bucket": bucket,
            })
        );
        assert!(
            !capture.lines().iter().any(|line| line.contains(bad_code)),
            "the guessed code never reaches a log line"
        );
    }

    #[test]
    fn liveness_phase_labels_match_the_metric_filters() {
        // The Terraform log-based metrics filter on these strings
        // (#101); pin them so a rename cannot silently zero the series.
        assert_eq!(liveness_phase(Phase::Idle), "idle");
        assert_eq!(liveness_phase(Phase::Playing), "playing");
        assert_eq!(liveness_phase(Phase::Archived), "archived");
    }

    #[test]
    fn an_authorized_view_emits_redacted_table_liveness() {
        // Pins the table-liveness contract (#101): one
        // event="table_liveness" line per authorized view, hashed
        // table plus phase only, and nothing for a non-member probe.
        let service = test_service();
        // A unique owner and request ID, so this table's hash is unique
        // in the process-wide capture sink.
        let owner = principal("liveness-owner");
        let capture = logging::capture_logs();
        let created = service
            .create_session(
                &owner,
                &CreateSessionRequest {
                    request_id: "123e4567-e89b-12d3-a456-426614175101".to_owned(),
                    title: "Liveness fixture".to_owned(),
                    display_name: "Owner".to_owned(),
                },
            )
            .expect("create succeeds");
        let session_id = created.session.expect("create returns a view").session_id;
        let table = logging::table_hash(&session_id);
        let captured = |capture: &logging::LogCapture| -> Vec<serde_json::Value> {
            capture
                .lines()
                .iter()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .filter(|line| line["event"] == "table_liveness" && line["table"] == table)
                .collect()
        };
        let lines = captured(&capture);
        assert_eq!(lines.len(), 1, "the create view emits once: {lines:?}");
        assert_eq!(
            lines[0],
            serde_json::json!({
                "severity": "INFO",
                "event": "table_liveness",
                "table": table,
                "phase": "idle",
            })
        );
        service
            .get_session(
                &owner,
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect("the owner view succeeds");
        assert_eq!(
            captured(&capture).len(),
            2,
            "each authorized poll view emits once"
        );
        service
            .get_session(
                &principal("liveness-stranger"),
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .expect_err("a non-member view is refused");
        assert_eq!(
            captured(&capture).len(),
            2,
            "a non-member probe emits no liveness"
        );
        assert!(
            !capture
                .lines()
                .iter()
                .any(|line| line.contains(&session_id)),
            "the raw session ID never reaches a log line"
        );
    }
}
