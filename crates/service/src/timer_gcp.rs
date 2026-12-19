//! Cloud Tasks timer scheduler for turn deadlines (`#94`).
//!
//! The cloud implementation of the [`TimerScheduler`] trait from #75.
//! Turn deadlines become Cloud Tasks with deterministic names, which
//! dedupe scheduling, and an OIDC-authenticated callback to this service.
//! Delivering one runs the system timeout command with its stable ID and
//! turn token, through the same transaction rules as every other command
//! (`spec/Timers.tla`): late and duplicate deliveries have no effect.
//!
//! The pieces, in dependency order:
//!
//! * [`TimerConfig`] — project, location, queue, callback URL (also the
//!   OIDC audience) and invoker service account, from `DEKKI_TIMER_*`
//!   environment variables (set by `infra/modules/app`, see
//!   `infra/modules/app/tasks.tf`).
//! * [`CloudTask`] — the Cloud Tasks create-task request for one
//!   deadline: a deterministic task name, an RFC 3339 `scheduleTime`,
//!   and an HTTP target carrying the [`TimerPayload`] (table, request
//!   ID, hand ID, authority epoch, turn token, due time) with an OIDC
//!   token minted for the invoker identity.
//! * [`TaskTransport`] / [`RestTaskTransport`] — the transport that
//!   creates the task. The REST transport posts to the Cloud Tasks API
//!   with a bearer access token; on Cloud Run that token comes from the
//!   metadata server ([`metadata_access_token`]). [`CloudTasksTimerScheduler`]
//!   implements [`TimerScheduler`] over any transport, so tests use a
//!   fake and the behaviour (naming, dedupe, payload) is transport-free.
//! * [`TaskOidcVerifier`] — verifies the OIDC token Cloud Tasks sends
//!   with the delivery: RS256, issuer `accounts.google.com`, audience
//!   the callback URL, `email` the invoker service account. Keys live
//!   in a shared [`KeyCache`] the [`JwksRefresher`] keeps current
//!   (background refresh plus a forced refresh on `UnknownKey`); the
//!   verifier itself never does I/O, matching the `dekki-auth`
//!   convention.
//!
//! [`JwksRefresher`]: crate::jwks_refresh::JwksRefresher
//! * [`timer_router`] — `POST /internal/timers/deliver`. It authenticates
//!   the delivery, decodes the payload and runs [`execute_timeout`],
//!   which mirrors `dekki_store::execute` around
//!   [`process_timeout`]: re-read the head, decide, commit conditioned
//!   on the version read, retry on conflict. A delivery that finds no
//!   active deadline, a moved turn, or a replayed receipt commits
//!   nothing and answers `applied: false`.
//!
//! `schedule` performs a blocking HTTPS call (the [`TimerScheduler`]
//! trait is synchronous), so call it from `spawn_blocking` or another
//! non-async context. Nothing schedules yet: the call sites that create
//! a deadline when a turn starts land with the #73 game-flow slice.
//! Until then [`TimeoutMachine`] for [`TableMachine`] reports no active
//! deadline, so the callback is live but inert — it authenticates and
//! decodes, then applies nothing.
//!
//! Presence timeouts are not in this PR: `spec/Timers.tla` models turn
//! deadlines only, and the service has no presence-deadline state yet.
//! The payload carries a `kind` (`"turn-deadline"`) so a presence kind
//! can be added when presence timeouts are modelled, without changing
//! the callback path.
//!
//! Computer-seat moves (#1564, `spec/ComputerSeats.tla` `ComputerMove`)
//! ride the same callback as a second kind, `"computer-move"`:
//! [`CloudTasksTimerScheduler::schedule_computer_move`] creates one
//! deterministically named task due a pacing delay after the computer
//! turn starts, and delivery runs [`execute_computer_move`], which
//! re-reads the head and applies [`TableCommand::ComputerAct`] under
//! [`system_principal`] only while that exact computer turn (hand and
//! token, authority epoch) is still live and due. Early, stale and
//! duplicate deliveries commit nothing. The call site after each
//! commit is [`Service::schedule_next_computer_move`]: a member
//! command, a computer-move delivery (chaining the next computer),
//! or a timeout that leaves a computer seat to act schedules that
//! move through [`ComputerMoveTaskScheduler`], which the binary
//! attaches exactly when it serves this callback.
//!
//! [`TimerScheduler`]: dekki_table::timer::TimerScheduler
//! [`process_timeout`]: dekki_table::timer::process_timeout
//! [`TimeoutMachine`]: dekki_table::timer::TimeoutMachine
//! [`TableMachine`]: crate::machine::TableMachine

use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::{
    Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header::AUTHORIZATION},
    response::{IntoResponse, Response},
    routing::post,
};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64_STANDARD};
use dekki_auth::{AuthError, CLOCK_SKEW_S, KeyCache, Principal, Verifier};
use dekki_store::{MAX_CONFLICT_RETRIES, Store, StoreError, TableId};
use dekki_table::{
    command::{
        CommandError, Commit, Context, Decision, Machine, PayloadDigest, Receipt, ReceiptKey,
        Request, RequestId, process,
    },
    timer::{TimeoutMachine, TimerScheduler, TurnDeadline, process_timeout},
};
use jsonwebtoken::{
    Algorithm, Validation, decode, decode_header, errors::ErrorKind as JwtErrorKind,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};

use crate::{
    Service,
    jwks_refresh::{JwksRefresher, RefreshableKeys},
    machine::{ComputerTurn, SessionState, TableCommand, TableEvent, TableMachine},
    service::ComputerMoveScheduler,
};

/// The timer callback path on the table service. The full URL is
/// configured via `DEKKI_TIMER_CALLBACK_URL` (Terraform builds it
/// from the environment's service URL, `infra/modules/app` — never
/// from the service resource's own URI, #289); it is also the OIDC
/// audience for delivery tokens.
pub const TIMER_CALLBACK_PATH: &str = "/internal/timers/deliver";

/// The payload kind for a turn deadline. Presence kinds join later.
pub const TIMER_PAYLOAD_KIND: &str = "turn-deadline";

/// The payload kind for a paced computer-seat move (#1564).
pub const COMPUTER_MOVE_PAYLOAD_KIND: &str = "computer-move";

/// Default pacing delay before a computer seat moves, so humans can
/// follow each play (`spec/ComputerSeats.tla` `ComputerMovesPaced`).
/// The scheduling call site may pass a different pace.
pub const COMPUTER_MOVE_PACE_MS: u64 = 900;

/// Current payload version.
pub const TIMER_PAYLOAD_VERSION: u32 = 1;

/// Issuers Google puts on Cloud Tasks OIDC tokens.
const TASK_OIDC_ISSUERS: [&str; 2] = ["https://accounts.google.com", "accounts.google.com"];

/// Default Cloud Tasks API base URL.
const CLOUD_TASKS_BASE_URL: &str = "https://cloudtasks.googleapis.com";

/// Metadata-server token endpoint for the runtime service account.
const METADATA_TOKEN_URL: &str =
    "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/token";

// ---------------------------------------------------------------- config

/// Where deadlines are scheduled and delivered.
///
/// The callback URL is the service's own URL plus
/// [`TIMER_CALLBACK_PATH`], configured via
/// `DEKKI_TIMER_CALLBACK_URL`; it is also the OIDC audience Cloud
/// Tasks mints the delivery token for, so the scheduler and the
/// verifier must agree on it exactly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimerConfig {
    /// GCP project holding the queue.
    pub project_id: String,
    /// Queue region (for example `us-central1`).
    pub location: String,
    /// Queue name (for example `dekki-timers-staging`).
    pub queue: String,
    /// Full callback URL (`https://<service>/internal/timers/deliver`).
    pub callback_url: String,
    /// Service account Cloud Tasks mints the OIDC token as.
    pub invoker_service_account: String,
}

impl TimerConfig {
    /// The queue's parent resource name.
    #[must_use]
    pub fn parent(&self) -> String {
        format!(
            "projects/{}/locations/{}/queues/{}",
            self.project_id, self.location, self.queue
        )
    }

    /// Read the config from the environment. Terraform sets every
    /// variable on the Cloud Run service (`infra/modules/app`).
    ///
    /// # Errors
    ///
    /// [`TimerConfigError::Missing`] naming the first unset variable.
    pub fn from_env() -> Result<Self, TimerConfigError> {
        Self::from_env_with(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
    }

    fn from_env_with(get: impl Fn(&str) -> Option<String>) -> Result<Self, TimerConfigError> {
        let get = |name: &'static str| get(name).ok_or(TimerConfigError::Missing(name));
        Ok(Self {
            project_id: get("DEKKI_TIMER_PROJECT_ID")?,
            location: get("DEKKI_TIMER_LOCATION")?,
            queue: get("DEKKI_TIMER_QUEUE")?,
            callback_url: get("DEKKI_TIMER_CALLBACK_URL")?,
            invoker_service_account: get("DEKKI_TIMER_INVOKER_EMAIL")?,
        })
    }
}

/// A missing timer environment variable.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TimerConfigError {
    /// The named `DEKKI_TIMER_*` variable is unset or empty.
    #[error("missing timer env var: {0}")]
    Missing(&'static str),
}

// ------------------------------------------------------- payload + naming

/// The JSON body a timer task delivers to the callback.
///
/// `hand_id` is a decimal string for a turn deadline (JSON numbers
/// cannot hold a `u128`) and the hand's string ID for a computer move.
/// `request_id` is a UUID string, the same form `ApplyCommand` uses.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimerPayload {
    /// Payload version ([`TIMER_PAYLOAD_VERSION`]).
    pub v: u32,
    /// Delivery kind ([`TIMER_PAYLOAD_KIND`]).
    pub kind: String,
    /// The table the deadline belongs to.
    pub table: String,
    /// The system command receipt key's request ID, as a UUID.
    pub request_id: String,
    /// The authority epoch at scheduling time.
    pub authority_epoch: u64,
    /// The hand, as a decimal `u128`.
    pub hand_id: String,
    /// The turn token the deadline may advance.
    pub token: u64,
    /// Earliest delivery time, in Unix milliseconds.
    pub due_at_ms: u64,
}

/// Why a delivered payload cannot become a [`TurnDeadline`].
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TimerPayloadError {
    /// `v` is not [`TIMER_PAYLOAD_VERSION`].
    #[error("unsupported timer payload version: {0}")]
    Version(u32),
    /// `kind` is neither [`TIMER_PAYLOAD_KIND`] nor
    /// [`COMPUTER_MOVE_PAYLOAD_KIND`], or does not match the reader.
    #[error("unsupported timer payload kind: {0}")]
    Kind(String),
    /// `request_id` is not a UUID.
    #[error("invalid timer payload request_id")]
    RequestId,
    /// `hand_id` is not a decimal `u128`.
    #[error("invalid timer payload hand_id")]
    HandId,
    /// `token` is 0 (a real turn token is never 0).
    #[error("invalid timer payload token")]
    Token,
    /// A computer-move `hand_id` is empty.
    #[error("invalid timer payload hand_id")]
    EmptyHandId,
}

/// One delivered computer-move payload, checked: the turn the delivery
/// may advance, and the earliest time it may do so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputerMoveDelivery {
    /// The system command receipt key's request ID, derived
    /// deterministically from the turn (see
    /// [`computer_move_request_id`]).
    pub request_id: RequestId,
    /// The authority epoch at scheduling time.
    pub authority_epoch: u64,
    /// The hand the computer seat is to move in.
    pub hand_id: String,
    /// The turn token the delivery must still find live.
    pub token: u64,
    /// Earliest delivery time, in Unix milliseconds.
    pub due_at_ms: u64,
}

impl TimerPayload {
    /// Build the payload for one scheduled deadline.
    #[must_use]
    pub fn from_deadline(table: &TableId, deadline: &TurnDeadline) -> Self {
        Self {
            v: TIMER_PAYLOAD_VERSION,
            kind: TIMER_PAYLOAD_KIND.to_owned(),
            table: table.0.clone(),
            request_id: uuid_string(deadline.request_id),
            authority_epoch: deadline.turn.authority_epoch,
            hand_id: deadline.turn.hand_id.to_string(),
            token: deadline.turn.token.get(),
            due_at_ms: deadline.due_at_ms,
        }
    }

    /// Recover the deadline, checking version, kind and every field.
    ///
    /// # Errors
    ///
    /// [`TimerPayloadError`] for the first field that does not check out.
    pub fn to_deadline(&self) -> Result<TurnDeadline, TimerPayloadError> {
        if self.v != TIMER_PAYLOAD_VERSION {
            return Err(TimerPayloadError::Version(self.v));
        }
        if self.kind != TIMER_PAYLOAD_KIND {
            return Err(TimerPayloadError::Kind(self.kind.clone()));
        }
        let request_id = parse_request_id(&self.request_id).ok_or(TimerPayloadError::RequestId)?;
        let hand_id = self
            .hand_id
            .parse::<u128>()
            .map_err(|_| TimerPayloadError::HandId)?;
        let token = NonZeroU64::new(self.token).ok_or(TimerPayloadError::Token)?;
        Ok(TurnDeadline {
            request_id,
            turn: dekki_table::timer::TurnIdentity {
                authority_epoch: self.authority_epoch,
                hand_id,
                token,
            },
            due_at_ms: self.due_at_ms,
        })
    }

    /// Build the payload for one paced computer move (#1564). The
    /// request ID is derived from the turn, so rescheduling the same
    /// computer turn derives the same payload identity and a duplicate
    /// delivery replays or finds the turn already moved.
    #[must_use]
    pub fn from_computer_move(
        table: &TableId,
        turn: &ComputerTurn,
        authority_epoch: u64,
        due_at_ms: u64,
    ) -> Self {
        Self {
            v: TIMER_PAYLOAD_VERSION,
            kind: COMPUTER_MOVE_PAYLOAD_KIND.to_owned(),
            table: table.0.clone(),
            request_id: uuid_string(computer_move_request_id(
                table,
                &turn.hand_id,
                turn.token,
                authority_epoch,
            )),
            authority_epoch,
            hand_id: turn.hand_id.clone(),
            token: turn.token,
            due_at_ms,
        }
    }

    /// Recover the computer-move delivery, checking version, kind and
    /// every field.
    ///
    /// # Errors
    ///
    /// [`TimerPayloadError`] for the first field that does not check out.
    pub fn to_computer_move(&self) -> Result<ComputerMoveDelivery, TimerPayloadError> {
        if self.v != TIMER_PAYLOAD_VERSION {
            return Err(TimerPayloadError::Version(self.v));
        }
        if self.kind != COMPUTER_MOVE_PAYLOAD_KIND {
            return Err(TimerPayloadError::Kind(self.kind.clone()));
        }
        let request_id = parse_request_id(&self.request_id).ok_or(TimerPayloadError::RequestId)?;
        if self.hand_id.is_empty() {
            return Err(TimerPayloadError::EmptyHandId);
        }
        if self.token == 0 {
            return Err(TimerPayloadError::Token);
        }
        Ok(ComputerMoveDelivery {
            request_id,
            authority_epoch: self.authority_epoch,
            hand_id: self.hand_id.clone(),
            token: self.token,
            due_at_ms: self.due_at_ms,
        })
    }
}

/// Hash the fields that identify one computer turn. Shared by the
/// deterministic request and task IDs, under different domain labels.
fn computer_turn_digest(
    label: &[u8],
    table: &TableId,
    hand_id: &str,
    token: u64,
    authority_epoch: u64,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(label);
    hasher.update([0]);
    hasher.update(table.0.as_bytes());
    hasher.update([0]);
    hasher.update(authority_epoch.to_be_bytes());
    hasher.update(hand_id.as_bytes());
    hasher.update([0]);
    hasher.update(token.to_be_bytes());
    hasher.finalize().into()
}

/// The deterministic request ID for one computer turn: rescheduling or
/// redelivering the same turn reuses it, so the receipt rules admit at
/// most one computer move per turn token.
#[must_use]
pub fn computer_move_request_id(
    table: &TableId,
    hand_id: &str,
    token: u64,
    authority_epoch: u64,
) -> RequestId {
    let digest = computer_turn_digest(
        b"dekki:computer-move-request:v1",
        table,
        hand_id,
        token,
        authority_epoch,
    );
    RequestId(u128::from_be_bytes(
        digest[..16].try_into().expect("16 digest bytes"),
    ))
}

/// The deterministic task ID for one computer turn: `dekki-computer-`
/// plus the first 32 hex chars of the turn hash. The due time is not
/// hashed, so rescheduling the same turn dedupes to the first task
/// (and its pacing) instead of queueing a second delivery.
#[must_use]
pub fn computer_move_task_id(
    table: &TableId,
    hand_id: &str,
    token: u64,
    authority_epoch: u64,
) -> String {
    let digest = computer_turn_digest(
        b"dekki:computer-move-task:v1",
        table,
        hand_id,
        token,
        authority_epoch,
    );
    let mut id = String::from("dekki-computer-");
    for byte in digest.iter().take(16) {
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

/// The full task resource name for one computer turn.
#[must_use]
pub fn computer_move_task_name(
    config: &TimerConfig,
    table: &TableId,
    hand_id: &str,
    token: u64,
    authority_epoch: u64,
) -> String {
    format!(
        "{}/tasks/{}",
        config.parent(),
        computer_move_task_id(table, hand_id, token, authority_epoch)
    )
}

/// A request ID as a hyphenated UUID string.
fn uuid_string(id: RequestId) -> String {
    let hex = format!("{:032x}", id.0);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Parse a hyphenated UUID string into its 128-bit value.
fn parse_request_id(raw: &str) -> Option<RequestId> {
    let hex: String = raw.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u128::from_str_radix(&hex, 16).ok().map(RequestId)
}

/// The deterministic task ID for one deadline: `dekki-timer-` plus the
/// first 32 hex chars of the SHA-256 over the table and every field
/// that identifies the turn. Rescheduling the same deadline derives
/// the same ID, so Cloud Tasks answers `ALREADY_EXISTS` and the
/// scheduler treats it as success; a new turn, hand, epoch or request
/// ID derives a different ID.
#[must_use]
pub fn task_id_for(table: &TableId, deadline: &TurnDeadline) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:timer:v1");
    hasher.update([0]);
    hasher.update(table.0.as_bytes());
    hasher.update([0]);
    hasher.update(deadline.turn.authority_epoch.to_be_bytes());
    hasher.update(deadline.turn.hand_id.to_be_bytes());
    hasher.update(deadline.turn.token.get().to_be_bytes());
    hasher.update(deadline.request_id.0.to_be_bytes());
    let digest = hasher.finalize();
    let mut id = String::from("dekki-timer-");
    for byte in digest.iter().take(16) {
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

/// The full task resource name for one deadline.
#[must_use]
pub fn task_name_for(config: &TimerConfig, table: &TableId, deadline: &TurnDeadline) -> String {
    format!("{}/tasks/{}", config.parent(), task_id_for(table, deadline))
}

/// An RFC 3339 timestamp (`2023-11-14T22:13:20.000Z`) for Unix
/// milliseconds, for Cloud Tasks `scheduleTime`. The civil-date math
/// is Howard Hinnant's days-from-civil algorithm, inverted.
#[must_use]
pub fn rfc3339_from_ms(ms: u64) -> String {
    let secs = ms / 1_000;
    let millis = ms % 1_000;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z",
        rem / 3_600,
        (rem % 3_600) / 60,
        rem % 60,
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ------------------------------------------------------------- task build

/// One Cloud Tasks create-task request, serialized exactly as the
/// `v2/{parent}/tasks` REST endpoint expects. `parent` travels in
/// the URL path, not the body, so it is skipped on serialization.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CloudTask {
    /// Full task resource name (deterministic; see [`task_name_for`]).
    pub name: String,
    /// RFC 3339 earliest delivery time.
    #[serde(rename = "scheduleTime")]
    pub schedule_time: String,
    /// The HTTP delivery: POST the payload to the callback with an
    /// OIDC token minted for the invoker identity.
    #[serde(rename = "httpRequest")]
    pub http_request: CloudTaskHttpRequest,
    /// Queue parent resource name; the transport puts it in the URL.
    #[serde(skip)]
    pub parent: String,
}

/// The HTTP target of a [`CloudTask`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CloudTaskHttpRequest {
    /// Always `POST`.
    #[serde(rename = "httpMethod")]
    pub http_method: &'static str,
    /// The callback URL.
    pub url: String,
    /// The OIDC token Cloud Tasks mints for the delivery.
    #[serde(rename = "oidcToken")]
    pub oidc_token: CloudTaskOidcToken,
    /// `Content-Type: application/json`.
    pub headers: BTreeMap<String, String>,
    /// The [`TimerPayload`] JSON, base64-encoded.
    pub body: String,
}

/// The OIDC token Cloud Tasks attaches to the delivery.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CloudTaskOidcToken {
    /// The service account the token is minted as.
    #[serde(rename = "serviceAccountEmail")]
    pub service_account_email: String,
    /// The token audience: the callback URL.
    pub audience: String,
}

/// Why a [`CloudTask`] could not be built.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SchedulerError {
    /// The transport failed to create the task.
    #[error("cloud task transport failed: {0}")]
    Transport(#[from] TransportError),
    /// The timer payload could not be encoded.
    #[error("could not encode the timer payload: {0}")]
    Encode(String),
}

impl CloudTask {
    /// Build the create-task request for one deadline.
    ///
    /// # Errors
    ///
    /// [`SchedulerError::Encode`] if the payload cannot be encoded
    /// (unreachable for this struct's fields, but not assumed).
    pub fn for_deadline(
        config: &TimerConfig,
        table: &TableId,
        deadline: &TurnDeadline,
    ) -> Result<Self, SchedulerError> {
        let payload = TimerPayload::from_deadline(table, deadline);
        Self::for_payload(
            config,
            task_name_for(config, table, deadline),
            deadline.due_at_ms,
            &payload,
        )
    }

    /// Build the create-task request for one paced computer move
    /// (#1564), due at `due_at_ms`.
    ///
    /// # Errors
    ///
    /// [`SchedulerError::Encode`] if the payload cannot be encoded.
    pub fn for_computer_move(
        config: &TimerConfig,
        table: &TableId,
        turn: &ComputerTurn,
        authority_epoch: u64,
        due_at_ms: u64,
    ) -> Result<Self, SchedulerError> {
        let payload = TimerPayload::from_computer_move(table, turn, authority_epoch, due_at_ms);
        Self::for_payload(
            config,
            computer_move_task_name(config, table, &turn.hand_id, turn.token, authority_epoch),
            due_at_ms,
            &payload,
        )
    }

    fn for_payload(
        config: &TimerConfig,
        name: String,
        due_at_ms: u64,
        payload: &TimerPayload,
    ) -> Result<Self, SchedulerError> {
        let body_json =
            serde_json::to_vec(payload).map_err(|e| SchedulerError::Encode(e.to_string()))?;
        Ok(Self {
            name,
            schedule_time: rfc3339_from_ms(due_at_ms),
            http_request: CloudTaskHttpRequest {
                http_method: "POST",
                url: config.callback_url.clone(),
                oidc_token: CloudTaskOidcToken {
                    service_account_email: config.invoker_service_account.clone(),
                    audience: config.callback_url.clone(),
                },
                headers: BTreeMap::from([(
                    "Content-Type".to_owned(),
                    "application/json".to_owned(),
                )]),
                body: BASE64_STANDARD.encode(body_json),
            },
            parent: config.parent(),
        })
    }
}

// -------------------------------------------------------------- transport

/// Whether the task was created now or already existed under its
/// deterministic name. Both mean the deadline is scheduled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskCreated {
    /// Cloud Tasks accepted the create.
    Created,
    /// The task already exists under this name; the deadline is
    /// already scheduled, so this is success, not an error.
    AlreadyExists,
}

/// Why a task could not be created.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum TransportError {
    /// The HTTP call itself failed (connection, timeout, TLS).
    #[error("task transport HTTP error: {0}")]
    Http(String),
    /// The API answered with an unexpected status.
    #[error("task transport rejected the request (HTTP {0})")]
    Status(u16),
    /// The request could not be encoded.
    #[error("task transport could not encode the request: {0}")]
    Encode(String),
    /// The access-token fetch failed.
    #[error("metadata server token fetch failed: {0}")]
    Token(String),
}

/// Creates Cloud Tasks. The scheduler depends on this trait, not on
/// the REST client, so tests substitute a fake and the naming, dedupe
/// and payload behaviour is transport-free.
pub trait TaskTransport: Send {
    /// Create `task` in its queue. Return [`TaskCreated::AlreadyExists`]
    /// when the API answers 409: the deterministic name means the
    /// deadline is already scheduled.
    ///
    /// # Errors
    ///
    /// [`TransportError`] when the task cannot be created.
    fn create_task(&mut self, task: &CloudTask) -> Result<TaskCreated, TransportError>;
}

/// The access-token supplier for [`RestTaskTransport`].
pub type TokenSupplier = Box<dyn FnMut() -> Result<String, TransportError> + Send>;

/// The Cloud Tasks REST transport: `POST /v2/{parent}/tasks` with a
/// bearer access token. Synchronous, like the [`TimerScheduler`] trait
/// it serves: [`CloudTasksTimerScheduler::schedule`] performs one
/// blocking HTTPS call, so call it from `spawn_blocking` or another
/// non-async context.
pub struct RestTaskTransport {
    client: reqwest::blocking::Client,
    base_url: String,
    token: TokenSupplier,
}

impl RestTaskTransport {
    /// Build a transport over `client`, posting to `base_url` (default
    /// [`CLOUD_TASKS_BASE_URL`]) with tokens from `token`.
    #[must_use]
    pub fn new(client: reqwest::blocking::Client, base_url: String, token: TokenSupplier) -> Self {
        Self {
            client,
            base_url,
            token,
        }
    }

    /// The production transport: the public Cloud Tasks API, with
    /// access tokens from the metadata server for the runtime service
    /// account.
    ///
    /// # Errors
    ///
    /// [`TransportError::Http`] when the HTTP client cannot be built.
    pub fn cloud_tasks() -> Result<Self, TransportError> {
        let client = default_client()?;
        let metadata_client = client.clone();
        Ok(Self::new(
            client,
            CLOUD_TASKS_BASE_URL.to_owned(),
            Box::new(move || metadata_access_token(&metadata_client)),
        ))
    }
}

impl TaskTransport for RestTaskTransport {
    fn create_task(&mut self, task: &CloudTask) -> Result<TaskCreated, TransportError> {
        let token = (self.token)()?;
        let url = format!(
            "{}/v2/{}/tasks",
            self.base_url.trim_end_matches('/'),
            task.parent
        );
        let response = self
            .client
            .post(&url)
            .bearer_auth(&token)
            .json(task)
            .send()
            .map_err(|error| TransportError::Http(error.to_string()))?;
        match response.status() {
            reqwest::StatusCode::OK => Ok(TaskCreated::Created),
            reqwest::StatusCode::CONFLICT => Ok(TaskCreated::AlreadyExists),
            status => Err(TransportError::Status(status.as_u16())),
        }
    }
}

/// A blocking HTTP client with a 30-second total timeout, for the
/// Cloud Tasks API and the metadata server.
fn default_client() -> Result<reqwest::blocking::Client, TransportError> {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| TransportError::Http(error.to_string()))
}

/// Fetch an access token for the runtime service account from the
/// metadata server (Cloud Run only). The token authorizes Cloud Tasks
/// API calls; it is never logged.
fn metadata_access_token(client: &reqwest::blocking::Client) -> Result<String, TransportError> {
    #[derive(Deserialize)]
    struct TokenResponse {
        access_token: String,
    }
    let response = client
        .get(METADATA_TOKEN_URL)
        .header("Metadata-Flavor", "Google")
        .send()
        .map_err(|error| TransportError::Token(error.to_string()))?;
    if !response.status().is_success() {
        return Err(TransportError::Token(format!(
            "metadata server returned HTTP {}",
            response.status()
        )));
    }
    let token: TokenResponse = response
        .json()
        .map_err(|error| TransportError::Token(error.to_string()))?;
    Ok(token.access_token)
}

// -------------------------------------------------------------- scheduler

/// The Cloud Tasks [`TimerScheduler`]: one deadline becomes one
/// deterministically named task. Scheduling the same deadline twice
/// is a no-op success (the second create answers `ALREADY_EXISTS`).
///
/// `schedule` performs a blocking HTTPS call; call it from
/// `spawn_blocking` or another non-async context.
pub struct CloudTasksTimerScheduler<T> {
    config: TimerConfig,
    transport: T,
}

impl<T> CloudTasksTimerScheduler<T> {
    /// Build a scheduler over `transport`.
    #[must_use]
    pub const fn new(config: TimerConfig, transport: T) -> Self {
        Self { config, transport }
    }
}

impl<T: TaskTransport> CloudTasksTimerScheduler<T> {
    /// Schedule one paced computer move (#1564): a deterministically
    /// named task due `pace_ms` after `now_ms`, delivering `turn` to
    /// the authenticated callback. Scheduling the same turn twice is a
    /// no-op success (the second create answers `ALREADY_EXISTS`), so
    /// the first pacing stands.
    ///
    /// Performs a blocking HTTPS call with the REST transport; call it
    /// from `spawn_blocking` or another non-async context.
    ///
    /// # Errors
    ///
    /// [`SchedulerError`] when the task cannot be built or created.
    pub fn schedule_computer_move(
        &mut self,
        table: &TableId,
        turn: &ComputerTurn,
        authority_epoch: u64,
        now_ms: u64,
        pace_ms: u64,
    ) -> Result<(), SchedulerError> {
        let due_at_ms = now_ms.saturating_add(pace_ms);
        let task =
            CloudTask::for_computer_move(&self.config, table, turn, authority_epoch, due_at_ms)?;
        match self.transport.create_task(&task)? {
            TaskCreated::Created | TaskCreated::AlreadyExists => Ok(()),
        }
    }
}

impl<T: TaskTransport> TimerScheduler<TableId> for CloudTasksTimerScheduler<T> {
    type Error = SchedulerError;

    fn schedule(&mut self, table: TableId, deadline: TurnDeadline) -> Result<(), Self::Error> {
        let task = CloudTask::for_deadline(&self.config, &table, &deadline)?;
        match self.transport.create_task(&task)? {
            TaskCreated::Created | TaskCreated::AlreadyExists => Ok(()),
        }
    }
}

/// The [`ComputerMoveScheduler`] the binary attaches to the service
/// (#1564): the Cloud Tasks scheduler behind a mutex, because the
/// service shares it across request threads while scheduling takes
/// `&mut`. Each call stamps `now` and the default pace, so the move
/// is due [`COMPUTER_MOVE_PACE_MS`] after the turn starts. The lock
/// is held across one blocking HTTPS create; computer turns are
/// paced seconds apart per table, so contention is negligible, and
/// the deterministic task name makes a raced duplicate a no-op.
pub struct ComputerMoveTaskScheduler<T> {
    inner: std::sync::Mutex<CloudTasksTimerScheduler<T>>,
}

impl<T> ComputerMoveTaskScheduler<T> {
    /// Build the scheduler over `transport` for `config`'s queue.
    #[must_use]
    pub fn new(config: TimerConfig, transport: T) -> Self {
        Self {
            inner: std::sync::Mutex::new(CloudTasksTimerScheduler::new(config, transport)),
        }
    }
}

impl ComputerMoveTaskScheduler<RestTaskTransport> {
    /// The production scheduler: the public Cloud Tasks API with
    /// metadata-server tokens for the runtime service account.
    ///
    /// # Errors
    ///
    /// [`TransportError::Http`] when the HTTP client cannot be built.
    pub fn cloud_tasks(config: TimerConfig) -> Result<Self, TransportError> {
        Ok(Self::new(config, RestTaskTransport::cloud_tasks()?))
    }
}

impl<T: TaskTransport> ComputerMoveScheduler for ComputerMoveTaskScheduler<T> {
    fn schedule_computer_move(
        &self,
        table: &TableId,
        turn: &ComputerTurn,
        authority_epoch: u64,
    ) -> Result<(), String> {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let mut scheduler = self
            .inner
            .lock()
            .map_err(|_| "computer-move scheduler lock poisoned".to_owned())?;
        scheduler
            .schedule_computer_move(table, turn, authority_epoch, now_ms, COMPUTER_MOVE_PACE_MS)
            .map_err(|error| error.to_string())
    }
}

// -------------------------------------------------------- OIDC verification

/// Verifies the OIDC token Cloud Tasks attaches to a delivery.
///
/// A delivery token is a Google RS256 JWT: `iss` is
/// `https://accounts.google.com` (or `accounts.google.com`), `aud` is
/// the callback URL, `sub` is the invoker service account's unique ID
/// and `email` is its address. This verifier checks the signature
/// against the cached keys, the issuer, the audience, the expiry
/// against the injected clock, and that `email` is exactly the
/// invoker service account from Terraform. Keys live in a shared
/// [`KeyCache`] the [`JwksRefresher`] keeps current; the verifier
/// never does I/O itself, matching the `dekki-auth` convention — the
/// caller fetches Google's certs and refreshes them.
///
/// Cloning shares the key cache, so the router and the refresher
/// observe the same keys.
///
/// [`JwksRefresher`]: crate::jwks_refresh::JwksRefresher
#[derive(Clone)]
pub struct TaskOidcVerifier {
    audience: String,
    service_account: String,
    keys: Arc<RwLock<KeyCache>>,
}

impl std::fmt::Debug for TaskOidcVerifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kids: Vec<String> = self
            .keys
            .read()
            .map(|keys| keys.key_ids().map(str::to_owned).collect())
            .unwrap_or_default();
        f.debug_struct("TaskOidcVerifier")
            .field("audience", &self.audience)
            .field("service_account", &self.service_account)
            .field("kids", &kids)
            .finish()
    }
}

impl TaskOidcVerifier {
    /// A verifier for deliveries to `audience` (the callback URL)
    /// minted as `service_account`. No keys are loaded yet: every
    /// token fails with [`AuthError::UnknownKey`] until
    /// [`TaskOidcVerifier::replace_keys`] runs.
    #[must_use]
    pub fn new(audience: impl Into<String>, service_account: impl Into<String>) -> Self {
        Self {
            audience: audience.into(),
            service_account: service_account.into(),
            keys: Arc::new(RwLock::new(KeyCache::default())),
        }
    }

    /// The audience tokens must carry (the callback URL).
    #[must_use]
    pub fn audience(&self) -> &str {
        &self.audience
    }

    /// The service account email tokens must carry.
    #[must_use]
    pub fn service_account(&self) -> &str {
        &self.service_account
    }

    /// Replace the signing keys with a freshly fetched JWKS document
    /// (Google's OIDC certs at
    /// `https://www.googleapis.com/oauth2/v3/certs`). A bad set
    /// leaves the last good keys in place. `cache_control` is the
    /// response's `Cache-Control` header, if any.
    ///
    /// # Errors
    ///
    /// [`AuthError::InvalidKey`] when the document does not parse or
    /// holds no RSA key.
    pub fn replace_keys(
        &self,
        jwks_json: &str,
        cache_control: Option<&str>,
    ) -> Result<(), AuthError> {
        self.keys
            .write()
            .map_err(|_| AuthError::InvalidKey)?
            .replace(jwks_json, cache_control, now_s())
    }

    /// Whether the cached set is past its `max-age` and should be refetched.
    #[must_use]
    pub fn is_stale(&self, now_s: u64) -> bool {
        self.keys
            .read()
            .map(|keys| keys.is_stale(now_s))
            .unwrap_or(true)
    }

    /// The tick the cached set goes stale, for scheduling the next
    /// background refresh. `0` when nothing has ever loaded.
    #[must_use]
    pub fn expires_at_s(&self) -> u64 {
        self.keys
            .read()
            .map(|keys| keys.expires_at_s())
            .unwrap_or(0)
    }

    /// After [`AuthError::UnknownKey`]: whether to force one refresh now.
    /// See [`KeyCache::allow_forced_refresh`].
    pub fn allow_forced_refresh(&self, now_s: u64) -> bool {
        self.keys
            .write()
            .map(|mut keys| keys.allow_forced_refresh(now_s))
            .unwrap_or(false)
    }

    /// Whether any key set has ever loaded.
    #[must_use]
    pub fn ever_loaded(&self) -> bool {
        self.keys
            .read()
            .map(|keys| keys.ever_loaded())
            .unwrap_or(false)
    }
    /// Verify `token` at time `now_s` (seconds since the Unix epoch).
    ///
    /// # Errors
    ///
    /// [`AuthError::Missing`] for an empty token, [`AuthError::Malformed`]
    /// for a non-JWT, [`AuthError::WrongAlgorithm`] unless RS256,
    /// [`AuthError::UnknownKey`] for an unknown `kid`,
    /// [`AuthError::BadSignature`], [`AuthError::Expired`] /
    /// [`AuthError::NotYetValid`] for the time claims,
    /// [`AuthError::WrongAudience`] / [`AuthError::WrongIssuer`] for
    /// `aud` / `iss`, and [`AuthError::InvalidSubject`] when `email`
    /// is not the invoker service account (or is unverified).
    pub fn verify(&self, token: &str, now_s: u64) -> Result<(), AuthError> {
        if token.is_empty() {
            return Err(AuthError::Missing);
        }
        let header = decode_header(token).map_err(|_| AuthError::Malformed)?;
        if header.alg != Algorithm::RS256 {
            return Err(AuthError::WrongAlgorithm);
        }
        let kid = header.kid.ok_or(AuthError::UnknownKey)?;
        let key = self
            .keys
            .read()
            .ok()
            .and_then(|keys| keys.key(&kid))
            .ok_or(AuthError::UnknownKey)?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[&self.audience]);
        validation.set_issuer(&TASK_OIDC_ISSUERS);
        validation.set_required_spec_claims(&["exp", "iat", "sub", "aud", "iss"]);
        // Times are checked against the injected clock below, not the system clock.
        validation.validate_exp = false;
        validation.validate_nbf = false;
        let data = decode::<TaskClaims>(token, &key, &validation).map_err(|e| map_jwt_error(&e))?;
        let claims = data.claims;
        check_times(now_s, claims.exp, claims.iat)?;
        if claims.email != self.service_account
            || claims.email_verified.is_some_and(|verified| !verified)
        {
            return Err(AuthError::InvalidSubject);
        }
        Ok(())
    }
}

impl RefreshableKeys for TaskOidcVerifier {
    fn refresh(
        &self,
        jwks_json: &str,
        cache_control: Option<&str>,
        now_s: u64,
    ) -> Result<(), AuthError> {
        self.keys
            .write()
            .map_err(|_| AuthError::InvalidKey)?
            .replace(jwks_json, cache_control, now_s)
    }

    fn is_stale(&self, now_s: u64) -> bool {
        TaskOidcVerifier::is_stale(self, now_s)
    }

    fn expires_at_s(&self) -> u64 {
        TaskOidcVerifier::expires_at_s(self)
    }

    fn allow_forced_refresh(&self, now_s: u64) -> bool {
        TaskOidcVerifier::allow_forced_refresh(self, now_s)
    }

    fn ever_loaded(&self) -> bool {
        TaskOidcVerifier::ever_loaded(self)
    }
}

/// The claims a Cloud Tasks OIDC token carries.
#[derive(Deserialize)]
struct TaskClaims {
    #[allow(dead_code)]
    sub: String,
    email: String,
    #[serde(default)]
    email_verified: Option<bool>,
    exp: u64,
    iat: u64,
}

/// The current Unix time in seconds; `0` when the clock is unreadable.
fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Check the time claims against `now_s`, allowing [`CLOCK_SKEW_S`].
/// (Mirrors `dekki_auth`'s check; that helper is crate-private.)
fn check_times(now_s: u64, exp: u64, iat: u64) -> Result<(), AuthError> {
    if now_s >= exp.saturating_add(CLOCK_SKEW_S) {
        return Err(AuthError::Expired);
    }
    if iat > now_s.saturating_add(CLOCK_SKEW_S) {
        return Err(AuthError::NotYetValid);
    }
    Ok(())
}

/// Map a `jsonwebtoken` decode error to an [`AuthError`] without
/// leaking detail. (Mirrors `dekki_auth`'s mapping; that helper is
/// crate-private.)
fn map_jwt_error(error: &jsonwebtoken::errors::Error) -> AuthError {
    match error.kind() {
        JwtErrorKind::InvalidSignature => AuthError::BadSignature,
        JwtErrorKind::InvalidAlgorithm | JwtErrorKind::InvalidAlgorithmName => {
            AuthError::WrongAlgorithm
        }
        JwtErrorKind::InvalidAudience => AuthError::WrongAudience,
        JwtErrorKind::InvalidIssuer => AuthError::WrongIssuer,
        JwtErrorKind::InvalidSubject => AuthError::InvalidSubject,
        JwtErrorKind::ExpiredSignature => AuthError::Expired,
        JwtErrorKind::ImmatureSignature => AuthError::NotYetValid,
        JwtErrorKind::InvalidKeyFormat
        | JwtErrorKind::InvalidRsaKey(_)
        | JwtErrorKind::InvalidEcdsaKey => AuthError::InvalidKey,
        _ => AuthError::Malformed,
    }
}

// ------------------------------------------------------------- delivery

/// The stable principal system commands commit under, defined with
/// the machine that authorizes it (`ComputerAct` refuses every other
/// principal) and re-exported here for the timer delivery path.
pub use crate::machine::system_principal;

/// The timeout behaviour of the table service's machine, until the
/// #73 game-flow slice stores deadlines and per-game fallbacks:
/// no hand state exists yet, so no deadline is ever active and no
/// automatic action is ever chosen. The callback then authenticates
/// and decodes, and applies nothing. When the flow slice lands, this
/// impl reads the stored deadline and the module fallback instead.
impl TimeoutMachine for TableMachine {
    fn active_deadline(&self, _state: &SessionState) -> Option<TurnDeadline> {
        None
    }

    fn automatic_action(&self, _state: &SessionState) -> Option<(TableCommand, PayloadDigest)> {
        None
    }
}

/// What one timer delivery did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimeoutOutcome<S, E, P, Err> {
    /// The delivery was early, stale, actionless, or for a turn that
    /// already moved: nothing was written.
    NoAction,
    /// The timeout command committed.
    Committed(Commit<S, E, P>),
    /// The delivery repeated a committed timeout: its receipt replays.
    Replayed(Receipt<P>),
    /// The processor refused the timeout; nothing was written.
    Refused(CommandError<Err>),
}

/// What [`execute_timeout`] returns for machine `M`.
pub type TimeoutResult<M> = Result<
    TimeoutOutcome<
        <M as Machine>::State,
        <M as Machine>::Event,
        <M as Machine>::Principal,
        <M as Machine>::Error,
    >,
    StoreError,
>;

/// Run one timer delivery against the store: the timeout analogue of
/// `dekki_store::execute`. Re-reads the head, decides with
/// [`process_timeout`] (which re-checks the turn token, the stored
/// deadline, the authority epoch and the receipt), and commits
/// conditioned on the version read, retrying on conflict. A late or
/// duplicate delivery therefore has no effect, as modelled.
///
/// # Errors
///
/// [`StoreError::NotFound`] for an unknown table,
/// [`StoreError::Conflict`] after [`MAX_CONFLICT_RETRIES`] contended
/// attempts, or [`StoreError::Unavailable`] when the outcome is
/// unknown (the delivery retries with the same payload).
pub fn execute_timeout<M, St>(
    store: &St,
    machine: &M,
    table: &TableId,
    system: M::Principal,
    delivery: TurnDeadline,
    ctx: &Context,
) -> TimeoutResult<M>
where
    M: TimeoutMachine,
    M::Principal: Clone + PartialEq,
    St: Store<M::State, M::Event, M::Principal>,
{
    for _ in 0..=MAX_CONFLICT_RETRIES {
        let head = store.head(table)?;
        let existing = store.receipt(
            table,
            &ReceiptKey {
                principal: system.clone(),
                request_id: delivery.request_id,
            },
        )?;
        match process_timeout(
            machine,
            &head,
            existing.as_ref(),
            system.clone(),
            delivery,
            ctx,
        ) {
            None => return Ok(TimeoutOutcome::NoAction),
            Some(Decision::Replay(receipt)) => return Ok(TimeoutOutcome::Replayed(receipt)),
            Some(Decision::Refused(error)) => return Ok(TimeoutOutcome::Refused(error)),
            Some(Decision::Commit(commit)) => match store.commit(table, head.version, &commit) {
                Ok(()) => return Ok(TimeoutOutcome::Committed(commit)),
                Err(StoreError::Conflict) => {}
                Err(other) => return Err(other),
            },
        }
    }
    Err(StoreError::Conflict)
}

/// What one computer-move delivery did: the same outcomes as a timer
/// delivery.
pub type ComputerMoveOutcome =
    TimeoutOutcome<SessionState, TableEvent, Principal, crate::machine::TableError>;

/// Run one computer-move delivery against the store (#1564,
/// `spec/ComputerSeats.tla` `ComputerMove`). Re-reads the head on
/// every attempt and applies [`TableCommand::ComputerAct`] under
/// [`system_principal`] through [`process`], with the payload token as
/// the expected turn token and the deterministic request ID as the
/// receipt key, only while all of these hold:
///
/// * the pacing due time has passed (`ctx.now_ms >= due_at_ms`) —
///   an early delivery never moves a computer seat unpaced;
/// * the head is still at the scheduled authority epoch;
/// * the live computer turn is exactly the payload's hand and token.
///
/// Otherwise nothing is written ([`TimeoutOutcome::NoAction`]), so a
/// stale, early or duplicate delivery has no effect and Cloud Tasks
/// need not retry it. A version conflict re-reads and re-gates, so
/// two racing deliveries admit at most one move per token.
///
/// # Errors
///
/// [`StoreError::NotFound`] for an unknown table,
/// [`StoreError::Conflict`] after [`MAX_CONFLICT_RETRIES`] contended
/// attempts, or [`StoreError::Unavailable`] when the outcome is
/// unknown (the delivery retries with the same payload).
pub fn execute_computer_move<St>(
    store: &St,
    machine: &TableMachine,
    table: &TableId,
    delivery: &ComputerMoveDelivery,
    ctx: &Context,
) -> Result<ComputerMoveOutcome, StoreError>
where
    St: Store<SessionState, TableEvent, Principal>,
{
    if ctx.now_ms < delivery.due_at_ms {
        return Ok(TimeoutOutcome::NoAction);
    }
    let system = system_principal();
    for _ in 0..=MAX_CONFLICT_RETRIES {
        let head = store.head(table)?;
        if head.authority_epoch != delivery.authority_epoch {
            return Ok(TimeoutOutcome::NoAction);
        }
        let live = machine.computer_turn(&head.state);
        if live
            .as_ref()
            .is_none_or(|turn| turn.hand_id != delivery.hand_id || turn.token != delivery.token)
        {
            return Ok(TimeoutOutcome::NoAction);
        }
        let existing = store.receipt(
            table,
            &ReceiptKey {
                principal: system.clone(),
                request_id: delivery.request_id,
            },
        )?;
        let request = Request {
            key: ReceiptKey {
                principal: system.clone(),
                request_id: delivery.request_id,
            },
            digest: computer_act_digest(&delivery.hand_id),
            expected_version: head.version,
            expected_turn_token: delivery.token,
            authority_epoch: delivery.authority_epoch,
            command: TableCommand::ComputerAct {
                hand_id: delivery.hand_id.clone(),
            },
        };
        match process(machine, &head, existing.as_ref(), &request, ctx) {
            Decision::Replay(receipt) => return Ok(TimeoutOutcome::Replayed(receipt)),
            Decision::Refused(error) => return Ok(TimeoutOutcome::Refused(error)),
            Decision::Commit(commit) => match store.commit(table, head.version, &commit) {
                Ok(()) => return Ok(TimeoutOutcome::Committed(commit)),
                Err(StoreError::Conflict) => {}
                Err(other) => return Err(other),
            },
        }
    }
    Err(StoreError::Conflict)
}

/// The receipt digest for a computer move: the command is fully named
/// by its hand (the move itself is chosen inside the machine), so the
/// digest binds exactly that.
fn computer_act_digest(hand_id: &str) -> PayloadDigest {
    let mut hasher = Sha256::new();
    hasher.update(b"dekki:computer-act:v1");
    hasher.update([0]);
    hasher.update(hand_id.as_bytes());
    PayloadDigest(hasher.finalize().into())
}

// --------------------------------------------------------------- callback

/// State for the timer callback route: the table service (for its
/// store and machine), the OIDC verifier for delivery tokens, and the
/// refresher that keeps its keys current (absent in tests that load
/// keys directly).
struct TimerCallback<St, V> {
    service: Service<St, V>,
    verifier: Arc<TaskOidcVerifier>,
    refresher: Option<Arc<JwksRefresher>>,
}

impl<St, V> Clone for TimerCallback<St, V> {
    fn clone(&self) -> Self {
        Self {
            service: self.service.clone(),
            verifier: Arc::clone(&self.verifier),
            refresher: self.refresher.clone(),
        }
    }
}

/// The timer callback router: `POST /internal/timers/deliver`.
///
/// Turn-deadline and computer-move (#1564) payloads both deliver here.
///
/// The route is NOT part of the Connect API and carries no CORS
/// layer: only Cloud Tasks calls it, with an OIDC bearer token.
/// Unauthenticated calls answer 401; malformed payloads 400; an
/// unknown table 404; a refused timeout 409; store contention or
/// unavailability 503. A delivery that applies nothing (early, stale,
/// duplicate, or no active deadline) answers 200 with
/// `applied: false`, so Cloud Tasks does not retry a delivery the
/// transaction rules already settled.
///
/// A delivery token with an unknown `kid` triggers one forced key
/// refresh (when `refresher` is present) and a single retry, so a
/// Google key rotation does not fail deliveries until the next
/// background refresh.
pub fn timer_router<St, V>(
    service: Service<St, V>,
    verifier: TaskOidcVerifier,
    refresher: Option<Arc<JwksRefresher>>,
) -> Router
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    Router::new()
        .route(TIMER_CALLBACK_PATH, post(deliver_timer::<St, V>))
        .layer(DefaultBodyLimit::max(4096))
        .with_state(TimerCallback {
            service,
            verifier: Arc::new(verifier),
            refresher,
        })
}

async fn deliver_timer<St, V>(
    State(state): State<TimerCallback<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    use crate::service::log_rpc;

    let started = SystemTime::now();
    let elapsed_ms = || started.elapsed().map(|d| d.as_millis()).unwrap_or(0);
    let fail = |status: StatusCode, code: &'static str, message: String| {
        (
            status,
            axum::Json(json!({"code": code, "message": message})),
        )
            .into_response()
    };

    let now_s = now_s();
    let credential = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "));
    let token = match credential {
        Some(token) => token,
        None => {
            log_rpc("TimerDeliver", None, "unauthenticated", elapsed_ms());
            return fail(
                StatusCode::UNAUTHORIZED,
                "unauthenticated",
                "missing bearer token".to_owned(),
            );
        }
    };
    let mut verified = state.verifier.verify(token, now_s);
    if let Err(AuthError::UnknownKey) = verified {
        // Google rotated its keys: one forced refresh, then retry once.
        if let Some(refresher) = &state.refresher {
            refresher.refresh_now().await;
            verified = state.verifier.verify(token, now_s);
        }
    }
    if let Err(error) = verified {
        log_rpc("TimerDeliver", None, "unauthenticated", elapsed_ms());
        return fail(
            StatusCode::UNAUTHORIZED,
            "unauthenticated",
            error.to_string(),
        );
    }

    let payload: TimerPayload = match serde_json::from_slice(&body) {
        Ok(payload) => payload,
        Err(_) => {
            log_rpc("TimerDeliver", None, "invalid_argument", elapsed_ms());
            return fail(
                StatusCode::BAD_REQUEST,
                "invalid_argument",
                "timer payload is not valid JSON".to_owned(),
            );
        }
    };
    let table_hash = Some(payload.table.as_str());
    // Two kinds ride this callback: a turn deadline and a paced
    // computer move (#1564). Each reader checks the version, its own
    // kind and every field; an unknown kind is a 400 either way.
    enum Delivery {
        Deadline(TurnDeadline),
        ComputerMove(ComputerMoveDelivery),
    }
    let delivery = match payload.kind.as_str() {
        TIMER_PAYLOAD_KIND => payload.to_deadline().map(Delivery::Deadline),
        COMPUTER_MOVE_PAYLOAD_KIND => payload.to_computer_move().map(Delivery::ComputerMove),
        _ => Err(TimerPayloadError::Kind(payload.kind.clone())),
    };
    let delivery = match delivery {
        Ok(delivery) => delivery,
        Err(error) => {
            log_rpc("TimerDeliver", table_hash, "invalid_argument", elapsed_ms());
            return fail(
                StatusCode::BAD_REQUEST,
                "invalid_argument",
                error.to_string(),
            );
        }
    };

    let table = TableId(payload.table.clone());
    let outcome = tokio::task::spawn_blocking(move || {
        let (store, machine) = state.service.timer_parts();
        let ctx = delivery_context();
        let outcome = match &delivery {
            Delivery::Deadline(deadline) => {
                execute_timeout(store, machine, &table, system_principal(), *deadline, &ctx)
            }
            Delivery::ComputerMove(computer) => {
                execute_computer_move(store, machine, &table, computer, &ctx)
            }
        };
        // A committed delivery can leave the next computer seat to
        // act (consecutive computers, or a human timeout passing the
        // turn to one): schedule its paced move (#1564). A replay
        // re-attempts the same deterministic schedule, recovering a
        // schedule lost after the original commit.
        if matches!(
            outcome,
            Ok(TimeoutOutcome::Committed(_) | TimeoutOutcome::Replayed(_))
        ) {
            state.service.schedule_next_computer_move(&table);
        }
        outcome
    })
    .await;
    let outcome = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            crate::logging::log_blocking_worker_failure("timer_callback", &error);
            log_rpc("TimerDeliver", table_hash, "unavailable", elapsed_ms());
            return fail(
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable",
                "timer worker failed".to_owned(),
            );
        }
    };
    match outcome {
        Ok(TimeoutOutcome::NoAction) => {
            log_rpc("TimerDeliver", table_hash, "no_action", elapsed_ms());
            (StatusCode::OK, axum::Json(json!({"applied": false}))).into_response()
        }
        Ok(TimeoutOutcome::Committed(commit)) => {
            log_rpc("TimerDeliver", table_hash, "ok", elapsed_ms());
            (
                StatusCode::OK,
                axum::Json(
                    json!({"applied": true, "committed_state_version": commit.receipt.committed_version}),
                ),
            )
                .into_response()
        }
        Ok(TimeoutOutcome::Replayed(receipt)) => {
            log_rpc("TimerDeliver", table_hash, "duplicate", elapsed_ms());
            (
                StatusCode::OK,
                axum::Json(json!({
                    "applied": false,
                    "duplicate": true,
                    "committed_state_version": receipt.committed_version,
                })),
            )
                .into_response()
        }
        Ok(TimeoutOutcome::Refused(error)) => {
            log_rpc("TimerDeliver", table_hash, "refused", elapsed_ms());
            let (status, code) = match &error {
                CommandError::RequestReused => (StatusCode::CONFLICT, "already_exists"),
                CommandError::RequestExpired => (StatusCode::BAD_REQUEST, "failed_precondition"),
                CommandError::Overflow => (StatusCode::BAD_REQUEST, "out_of_range"),
                _ => (StatusCode::CONFLICT, "aborted"),
            };
            fail(status, code, error.to_string())
        }
        Err(StoreError::NotFound) => {
            log_rpc("TimerDeliver", table_hash, "not_found", elapsed_ms());
            fail(
                StatusCode::NOT_FOUND,
                "not_found",
                "unknown table".to_owned(),
            )
        }
        Err(error) => {
            log_rpc("TimerDeliver", table_hash, "unavailable", elapsed_ms());
            fail(
                StatusCode::SERVICE_UNAVAILABLE,
                "unavailable",
                error.to_string(),
            )
        }
    }
}

/// A fresh per-delivery context: wall-clock time and delivery entropy.
fn delivery_context() -> Context {
    use rand::RngCore;
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let mut seed = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut seed);
    Context { now_ms, seed }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dekki_table::timer::TurnIdentity;

    fn config() -> TimerConfig {
        TimerConfig {
            project_id: "dekki-staging".to_owned(),
            location: "us-central1".to_owned(),
            queue: "dekki-timers-staging".to_owned(),
            callback_url: "https://dekki-table-service-abc-uc.a.run.app/internal/timers/deliver"
                .to_owned(),
            invoker_service_account: "dekki-invoker-staging@dekki-staging.iam.gserviceaccount.com"
                .to_owned(),
        }
    }

    fn deadline(request: u128, hand: u128, token: u64, due_at_ms: u64) -> TurnDeadline {
        TurnDeadline {
            request_id: RequestId(request),
            turn: TurnIdentity {
                authority_epoch: 1,
                hand_id: hand,
                token: NonZeroU64::new(token).unwrap(),
            },
            due_at_ms,
        }
    }

    #[test]
    fn task_names_are_deterministic_and_turn_specific() {
        let config = config();
        let table = TableId("table-1".to_owned());
        let first = deadline(1, 1, 1, 1_700_000_000_000);
        assert_eq!(
            task_name_for(&config, &table, &first),
            task_name_for(&config, &table, &first),
            "rescheduling the same deadline derives the same name"
        );
        let other_table = TableId("table-2".to_owned());
        assert_ne!(
            task_name_for(&config, &table, &first),
            task_name_for(&config, &other_table, &first)
        );
        assert_ne!(
            task_name_for(&config, &table, &first),
            task_name_for(&config, &table, &deadline(2, 1, 1, 1_700_000_000_000)),
            "a new request ID is a new task"
        );
        assert_ne!(
            task_name_for(&config, &table, &first),
            task_name_for(&config, &table, &deadline(1, 2, 1, 1_700_000_000_000)),
            "a new hand is a new task"
        );
        assert_ne!(
            task_name_for(&config, &table, &first),
            task_name_for(&config, &table, &deadline(1, 1, 2, 1_700_000_000_000)),
            "a new turn is a new task"
        );
        assert!(
            task_name_for(&config, &table, &first).starts_with(
                "projects/dekki-staging/locations/us-central1/queues/dekki-timers-staging/tasks/dekki-timer-"
            )
        );
    }

    #[test]
    fn payload_round_trips_through_json() {
        let table = TableId("table-1".to_owned());
        let first = deadline(
            0x123e4567_e89b_12d3_a456_426614174000,
            1,
            1,
            1_700_000_000_000,
        );
        let payload = TimerPayload::from_deadline(&table, &first);
        assert_eq!(payload.request_id, "123e4567-e89b-12d3-a456-426614174000");
        assert_eq!(payload.hand_id, "1");
        let back: TimerPayload =
            serde_json::from_slice(&serde_json::to_vec(&payload).unwrap()).unwrap();
        assert_eq!(back, payload);
        assert_eq!(back.to_deadline().unwrap(), first);
    }

    #[test]
    fn payload_rejects_bad_versions_kinds_and_fields() {
        let table = TableId("table-1".to_owned());
        let first = deadline(1, 1, 1, 100);
        let mut payload = TimerPayload::from_deadline(&table, &first);
        payload.v = 2;
        assert_eq!(payload.to_deadline(), Err(TimerPayloadError::Version(2)));
        payload.v = 1;
        payload.kind = "presence".to_owned();
        assert_eq!(
            payload.to_deadline(),
            Err(TimerPayloadError::Kind("presence".to_owned()))
        );
        payload.kind = TIMER_PAYLOAD_KIND.to_owned();
        payload.request_id = "not-a-uuid".to_owned();
        assert_eq!(payload.to_deadline(), Err(TimerPayloadError::RequestId));
        payload.request_id = uuid_string(first.request_id);
        payload.hand_id = "1x".to_owned();
        assert_eq!(payload.to_deadline(), Err(TimerPayloadError::HandId));
        payload.hand_id = "1".to_owned();
        payload.token = 0;
        assert_eq!(payload.to_deadline(), Err(TimerPayloadError::Token));
    }

    #[test]
    fn schedule_times_are_rfc3339_utc() {
        assert_eq!(rfc3339_from_ms(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(rfc3339_from_ms(1), "1970-01-01T00:00:00.001Z");
        assert_eq!(
            rfc3339_from_ms(1_700_000_000_000),
            "2023-11-14T22:13:20.000Z"
        );
        assert_eq!(
            rfc3339_from_ms(1_800_000_000_123),
            "2027-01-15T08:00:00.123Z"
        );
        assert_eq!(
            rfc3339_from_ms(951_782_400_000),
            "2000-02-29T00:00:00.000Z",
            "leap day"
        );
    }

    #[test]
    fn create_task_request_carries_the_callback_and_oidc_target() {
        let config = config();
        let table = TableId("table-1".to_owned());
        let task = CloudTask::for_deadline(&config, &table, &deadline(1, 1, 1, 1_700_000_000_000))
            .unwrap();
        assert_eq!(task.parent, config.parent());
        assert_eq!(task.schedule_time, "2023-11-14T22:13:20.000Z");
        assert_eq!(task.http_request.http_method, "POST");
        assert_eq!(task.http_request.url, config.callback_url);
        assert_eq!(
            task.http_request.oidc_token.service_account_email,
            config.invoker_service_account
        );
        assert_eq!(task.http_request.oidc_token.audience, config.callback_url);
        let body: TimerPayload =
            serde_json::from_slice(&BASE64_STANDARD.decode(&task.http_request.body).unwrap())
                .unwrap();
        assert_eq!(body.table, "table-1");
        assert_eq!(
            body.to_deadline().unwrap(),
            deadline(1, 1, 1, 1_700_000_000_000)
        );
        // The parent travels in the URL path, not the body.
        let serialized = serde_json::to_value(&task).unwrap();
        assert!(serialized.get("parent").is_none());
        assert_eq!(
            serialized["httpRequest"]["url"],
            serde_json::Value::String(config.callback_url)
        );
    }

    /// A recording fake transport: the scheduler's behaviour without HTTP.
    #[derive(Default)]
    struct FakeTransport {
        created: Vec<CloudTask>,
        /// What the next create answers with.
        next: Option<TaskCreated>,
    }

    impl TaskTransport for FakeTransport {
        fn create_task(&mut self, task: &CloudTask) -> Result<TaskCreated, TransportError> {
            self.created.push(task.clone());
            Ok(self.next.take().unwrap_or(TaskCreated::Created))
        }
    }

    #[test]
    fn scheduler_dedupes_by_deterministic_name() {
        let config = config();
        let table = TableId("table-1".to_owned());
        let first = deadline(1, 1, 1, 1_700_000_000_000);
        let mut scheduler = CloudTasksTimerScheduler::new(config, FakeTransport::default());
        scheduler.schedule(table.clone(), first).unwrap();
        // Rescheduling the same deadline: Cloud Tasks answers 409 for
        // the deterministic name, and that is success.
        scheduler.transport.next = Some(TaskCreated::AlreadyExists);
        scheduler.schedule(table.clone(), first).unwrap();
        assert_eq!(scheduler.transport.created.len(), 2);
        assert_eq!(
            scheduler.transport.created[0].name, scheduler.transport.created[1].name,
            "the same deadline derives the same task name"
        );
        // A new turn is a new task.
        scheduler
            .schedule(table, deadline(2, 1, 2, 1_700_000_100_000))
            .unwrap();
        assert_eq!(scheduler.transport.created.len(), 3);
        assert_ne!(
            scheduler.transport.created[0].name,
            scheduler.transport.created[2].name
        );
    }

    #[test]
    fn transport_failures_surface_from_schedule() {
        struct Failing;
        impl TaskTransport for Failing {
            fn create_task(&mut self, _: &CloudTask) -> Result<TaskCreated, TransportError> {
                Err(TransportError::Status(500))
            }
        }
        let mut scheduler = CloudTasksTimerScheduler::new(config(), Failing);
        let error = scheduler
            .schedule(TableId("t".to_owned()), deadline(1, 1, 1, 100))
            .unwrap_err();
        assert_eq!(
            error,
            SchedulerError::Transport(TransportError::Status(500))
        );
    }

    fn computer_turn(hand_id: &str, token: u64) -> ComputerTurn {
        ComputerTurn {
            hand_id: hand_id.to_owned(),
            seat: dekki_rules_core::Seat(2),
            token,
        }
    }

    #[test]
    fn computer_move_payload_round_trips_and_ids_are_turn_specific() {
        let table = TableId("table-1".to_owned());
        let turn = computer_turn("hand-1", 7);
        let payload = TimerPayload::from_computer_move(&table, &turn, 1, 1_700_000_000_900);
        assert_eq!(payload.kind, COMPUTER_MOVE_PAYLOAD_KIND);
        let back: TimerPayload =
            serde_json::from_slice(&serde_json::to_vec(&payload).unwrap()).unwrap();
        assert_eq!(back, payload);
        let delivery = back.to_computer_move().unwrap();
        assert_eq!(delivery.hand_id, "hand-1");
        assert_eq!(delivery.token, 7);
        assert_eq!(delivery.authority_epoch, 1);
        assert_eq!(delivery.due_at_ms, 1_700_000_000_900);
        assert_eq!(
            delivery.request_id,
            computer_move_request_id(&table, "hand-1", 7, 1),
            "the request ID derives from the turn"
        );
        // The deadline reader refuses a computer-move payload, and the
        // computer reader refuses bad fields.
        assert_eq!(
            payload.to_deadline(),
            Err(TimerPayloadError::Kind(
                COMPUTER_MOVE_PAYLOAD_KIND.to_owned()
            ))
        );
        let mut bad = payload.clone();
        bad.token = 0;
        assert_eq!(bad.to_computer_move(), Err(TimerPayloadError::Token));
        bad.token = 7;
        bad.hand_id = String::new();
        assert_eq!(bad.to_computer_move(), Err(TimerPayloadError::EmptyHandId));

        // Same turn, same task; a new token, hand, epoch or table is a
        // new task. The due time is not hashed: rescheduling dedupes.
        let name = computer_move_task_name(&config(), &table, "hand-1", 7, 1);
        assert_eq!(
            name,
            computer_move_task_name(&config(), &table, "hand-1", 7, 1)
        );
        assert!(name.contains("/tasks/dekki-computer-"));
        for other in [
            computer_move_task_name(&config(), &table, "hand-1", 8, 1),
            computer_move_task_name(&config(), &table, "hand-2", 7, 1),
            computer_move_task_name(&config(), &table, "hand-1", 7, 2),
            computer_move_task_name(&config(), &TableId("table-2".to_owned()), "hand-1", 7, 1),
        ] {
            assert_ne!(name, other);
        }
    }

    #[test]
    fn scheduler_schedules_a_computer_move_due_after_the_pace() {
        let table = TableId("table-1".to_owned());
        let turn = computer_turn("hand-1", 7);
        let mut scheduler = CloudTasksTimerScheduler::new(config(), FakeTransport::default());
        scheduler
            .schedule_computer_move(&table, &turn, 1, 1_700_000_000_000, COMPUTER_MOVE_PACE_MS)
            .unwrap();
        // Rescheduling the same turn: AlreadyExists is success.
        scheduler.transport.next = Some(TaskCreated::AlreadyExists);
        scheduler
            .schedule_computer_move(&table, &turn, 1, 1_700_000_005_000, COMPUTER_MOVE_PACE_MS)
            .unwrap();
        assert_eq!(scheduler.transport.created.len(), 2);
        let task = &scheduler.transport.created[0];
        assert_eq!(
            task.name, scheduler.transport.created[1].name,
            "the same turn derives the same task name"
        );
        assert_eq!(task.schedule_time, "2023-11-14T22:13:20.900Z");
        let body: TimerPayload =
            serde_json::from_slice(&BASE64_STANDARD.decode(&task.http_request.body).unwrap())
                .unwrap();
        assert_eq!(body.kind, COMPUTER_MOVE_PAYLOAD_KIND);
        assert_eq!(body.due_at_ms, 1_700_000_000_000 + COMPUTER_MOVE_PACE_MS);
        assert_eq!(body.to_computer_move().unwrap().token, 7);
    }

    /// A solo Big Two hand (owner plus three computers) driven to the
    /// first computer turn, as the machine tests build it.
    fn solo_computer_turn() -> (TableMachine, SessionState, ComputerTurn) {
        use dekki_auth::PrincipalKind;
        use dekki_proto::v1::{
            BigTwoRules, Game as ProtoGame, GameRules, game_rules::Settings as WireSettings,
        };
        use dekki_rules_core::Seat;

        let machine = TableMachine::default();
        let owner = Principal {
            issuer: "dekki-test".to_owned(),
            subject: "owner".to_owned(),
            kind: PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        };
        let ctx = Context {
            now_ms: 1_000,
            seed: [7; 32],
        };
        let mut state = SessionState::create(
            "Solo game".to_owned(),
            owner.clone(),
            "Owner".to_owned(),
            "table-1".to_owned(),
        );
        state = machine
            .apply(
                &state,
                &owner,
                &TableCommand::SelectGame {
                    rules: GameRules {
                        game: ProtoGame::BigTwo as i32,
                        rules_version: "1".to_owned(),
                        settings: Some(WireSettings::BigTwo(BigTwoRules {
                            three_diamonds_every_hand: false,
                            stop_on_first_out: false,
                        })),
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
                &owner,
                &TableCommand::BeginHand {
                    hand_id: "hand-1".to_owned(),
                },
                &ctx,
            )
            .expect("the owner and three computers start a hand")
            .state;
        // Drive the human until a computer seat is to act.
        while machine.computer_turn(&state).is_none() {
            let (_seat, action) = state
                .flow
                .as_ref()
                .expect("a flow exists")
                .run
                .computer_action(&[Seat(1)])
                .expect("the human has a move");
            state = machine
                .apply(
                    &state,
                    &owner,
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
        (machine, state, turn)
    }

    #[test]
    fn execute_computer_move_gates_then_applies_once() {
        use dekki_store::MemoryStore;
        use dekki_table::command::Head;

        let (machine, state, turn) = solo_computer_turn();
        let table = TableId("table-1".to_owned());
        let store = MemoryStore::<SessionState, TableEvent, Principal>::default();
        store.create(&table, Head::new(state, 1)).unwrap();
        let delivery = TimerPayload::from_computer_move(&table, &turn, 1, 2_000)
            .to_computer_move()
            .unwrap();
        let at = |now_ms| Context {
            now_ms,
            seed: [7; 32],
        };
        let version = |store: &MemoryStore<SessionState, TableEvent, Principal>| {
            store.head(&table).unwrap().version
        };

        // Early: the pacing delay has not elapsed.
        assert_eq!(
            execute_computer_move(&store, &machine, &table, &delivery, &at(1_999)).unwrap(),
            TimeoutOutcome::NoAction
        );
        // Stale token and wrong epoch find no live turn to advance.
        let mut stale = delivery.clone();
        stale.token += 99;
        assert_eq!(
            execute_computer_move(&store, &machine, &table, &stale, &at(2_000)).unwrap(),
            TimeoutOutcome::NoAction
        );
        let mut wrong_epoch = delivery.clone();
        wrong_epoch.authority_epoch = 2;
        assert_eq!(
            execute_computer_move(&store, &machine, &table, &wrong_epoch, &at(2_000)).unwrap(),
            TimeoutOutcome::NoAction
        );
        assert_eq!(version(&store), 0, "gated deliveries write nothing");

        // Due and live: the computer move commits exactly once.
        let outcome =
            execute_computer_move(&store, &machine, &table, &delivery, &at(2_000)).unwrap();
        assert!(
            matches!(outcome, TimeoutOutcome::Committed(_)),
            "the due delivery commits: {outcome:?}"
        );
        assert_eq!(version(&store), 1);
        assert_eq!(
            execute_computer_move(&store, &machine, &table, &delivery, &at(2_100)).unwrap(),
            TimeoutOutcome::NoAction,
            "a duplicate delivery finds the turn already moved"
        );
        assert_eq!(version(&store), 1, "the duplicate writes nothing");
    }

    #[test]
    fn config_requires_every_env_var() {
        assert_eq!(
            TimerConfig::from_env_with(|_| None),
            Err(TimerConfigError::Missing("DEKKI_TIMER_PROJECT_ID"))
        );
        let partial = |name: &str| match name {
            "DEKKI_TIMER_PROJECT_ID" => Some("dekki-staging".to_owned()),
            _ => None,
        };
        assert_eq!(
            TimerConfig::from_env_with(partial),
            Err(TimerConfigError::Missing("DEKKI_TIMER_LOCATION"))
        );
        let full = |name: &str| match name {
            "DEKKI_TIMER_PROJECT_ID" => Some("dekki-staging".to_owned()),
            "DEKKI_TIMER_LOCATION" => Some("us-central1".to_owned()),
            "DEKKI_TIMER_QUEUE" => Some("dekki-timers-staging".to_owned()),
            "DEKKI_TIMER_CALLBACK_URL" => {
                Some("https://example.com/internal/timers/deliver".to_owned())
            }
            "DEKKI_TIMER_INVOKER_EMAIL" => Some("invoker@example.com".to_owned()),
            _ => None,
        };
        assert_eq!(
            TimerConfig::from_env_with(full).unwrap(),
            TimerConfig {
                project_id: "dekki-staging".to_owned(),
                location: "us-central1".to_owned(),
                queue: "dekki-timers-staging".to_owned(),
                callback_url: "https://example.com/internal/timers/deliver".to_owned(),
                invoker_service_account: "invoker@example.com".to_owned(),
            }
        );
    }
}
