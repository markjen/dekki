//! The single-writer command processor, ported from `spec/CommandProtocol.tla`.
//!
//! Every mutation of a table goes through [`process`]. It is pure: given the
//! table [`Head`], the [`Receipt`] the store found for the request's key (if
//! any), the [`Request`] and a pre-drawn [`Context`], it returns a
//! [`Decision`]. The store then performs one atomic write for a
//! [`Decision::Commit`]: the new head, its events and the receipt, conditioned
//! on the head version it read (#65). Nothing is written for a replay or a
//! refusal.
//!
//! The checks run in the order the architecture requires
//! (`docs/architecture.md`, commands):
//!
//! 1. **Receipt first.** A request ID already committed by this principal
//!    returns its original receipt when the payload digest **and every
//!    precondition** (expected version, expected turn token, authority
//!    epoch) match ([`Decision::Replay`], the model's `committed` on a
//!    retry). Any difference under that ID is refused with `ALREADY_EXISTS`. A receipt older than [`RECEIPT_RETENTION_MS`] is
//!    refused so the client reconciles and sends a fresh intent.
//! 2. **Authority epoch, state version and turn token.** A mismatch is
//!    `ABORTED` with no effect (the model's `stale`). The client refetches,
//!    revalidates and, if it still wants to act, sends a new request ID.
//! 3. **The machine's own rules**: membership, role, phase and legality,
//!    with the machine's status class.
//!
//! Retries of the store transaction reuse the same [`Context`] (time and
//! entropy), so they produce the same decision.
//!
//! | TLA+ | Rust |
//! | --- | --- |
//! | `head`, `journal` | [`Head::version`], committed events (store) |
//! | `receipt[key]` | [`Receipt`] keyed by [`ReceiptKey`] |
//! | `Begin(c, id, amount)` | a client builds a [`Request`] with `expected_version` from its view |
//! | `Handle(c, ack)` | [`process`], then the store's atomic write (`ack` = whether the response arrives) |
//! | `Read`, `Snapshot` | cursor reads and snapshots in the store (#65) |
//! | `Restart` | no in-memory state: the processor is pure |

/// How long a receipt is kept. After this a client must reconcile: fetch the
/// table, and if it still wants to act, send a new request ID. A late retry
/// with the old ID cannot apply twice, because its expected version is stale.
pub const RECEIPT_RETENTION_MS: u64 = 24 * 60 * 60 * 1000;

/// A client-generated request identifier (for example a UUID).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RequestId(pub u128);

/// A digest of the request's canonical payload: the encoded command (the
/// `oneof` inside `ApplyCommandRequest`) only.
///
/// The preconditions (`expected_state_version`, `expected_turn_token` and
/// `authority_epoch`) are **not** part of the digest. They travel as
/// [`Request`] fields, are stored on the [`Receipt`], and [`process`]
/// compares each of them itself, so the replay contract does not depend on
/// how a caller builds the digest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PayloadDigest(pub [u8; 32]);

/// Request IDs are scoped to the authenticated principal on this table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ReceiptKey<P> {
    /// Who sent the request.
    pub principal: P,
    /// Their request ID.
    pub request_id: RequestId,
}

/// The authoritative head of one table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Head<S> {
    /// The machine state.
    pub state: S,
    /// The monotonic state version: the number of committed commands.
    pub version: u64,
    /// The cursor the next event receives.
    pub next_cursor: u64,
    /// The authority epoch. It changes only if authority moves, which is
    /// fenced and outside the MVP (`docs/architecture.md`, local tables).
    pub authority_epoch: u64,
}

impl<S> Head<S> {
    /// A new table head at version 0.
    pub const fn new(state: S, authority_epoch: u64) -> Self {
        Self {
            state,
            version: 0,
            next_cursor: 1,
            authority_epoch,
        }
    }
}

/// One authenticated command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request<P, C> {
    /// The authenticated principal and their request ID.
    pub key: ReceiptKey<P>,
    /// Digest of the canonical payload.
    pub digest: PayloadDigest,
    /// The head version the client built the command from.
    pub expected_version: u64,
    /// The turn token the client saw, or 0 when no turn check applies.
    pub expected_turn_token: u64,
    /// The authority epoch the client is talking to.
    pub authority_epoch: u64,
    /// The command itself.
    pub command: C,
}

/// Inputs drawn once per request, before the store transaction, and reused
/// on every retry of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Context {
    /// Server time in milliseconds since the Unix epoch.
    pub now_ms: u64,
    /// Entropy for the machine (shuffles, random leader choice).
    pub seed: [u8; 32],
}

/// The record that makes a retry return the original result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt<P> {
    /// Principal and request ID.
    pub key: ReceiptKey<P>,
    /// The digest the request committed with.
    pub digest: PayloadDigest,
    /// The expected version it committed with.
    pub expected_version: u64,
    /// The expected turn token it committed with (0 for none).
    pub expected_turn_token: u64,
    /// The authority epoch it committed with.
    pub authority_epoch: u64,
    /// The head version after the commit.
    pub committed_version: u64,
    /// Cursors of the events it produced: `first_cursor..end_cursor`.
    pub first_cursor: u64,
    /// One past the last event's cursor.
    pub end_cursor: u64,
    /// When it committed.
    pub committed_at_ms: u64,
}

/// An event with its cursor and the version it committed at.
///
/// The version is the head version after the commit that produced this
/// event (#387): every event from one commit shares that commit's
/// version, so a read reports the documented `state_version` for each
/// event instead of the head version at read time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sequenced<E> {
    /// Monotonic per-table cursor.
    pub cursor: u64,
    /// The head version after the commit that produced this event.
    pub version: u64,
    /// The event.
    pub event: E,
}

/// What the store writes for a committed command, in one transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit<S, E, P> {
    /// The new head. Write it only if the stored head is still at `head.version - 1`.
    pub head: Head<S>,
    /// The events in order.
    pub events: Vec<Sequenced<E>>,
    /// The receipt to store under `receipt.key`.
    pub receipt: Receipt<P>,
}

/// Why a command was refused. A refused command has no effect.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CommandError<E> {
    /// The table moved past the version the client saw.
    #[error("the table changed (now at version {current})")]
    StaleVersion {
        /// The head's current version.
        current: u64,
    },
    /// The turn the client acted on is over.
    #[error("the turn changed")]
    StaleTurn,
    /// The client is talking to a different authority epoch.
    #[error("the table's authority changed")]
    AuthorityChanged,
    /// The request ID was committed with a different payload.
    #[error("request ID reused with a different payload")]
    RequestReused,
    /// The request's receipt is past retention; reconcile and send a new ID.
    #[error("the request expired; refresh and try again")]
    RequestExpired,
    /// A counter would overflow.
    #[error("a table counter would overflow")]
    Overflow,
    /// The machine refused the command.
    #[error(transparent)]
    Domain(E),
}

impl<E> CommandError<E> {
    /// The wire status, using `domain` for the machine's own errors.
    pub fn status(&self, domain: impl FnOnce(&E) -> crate::StatusClass) -> crate::StatusClass {
        use crate::StatusClass as S;
        match self {
            Self::StaleVersion { .. } | Self::StaleTurn | Self::AuthorityChanged => S::Aborted,
            Self::RequestReused => S::AlreadyExists,
            Self::RequestExpired => S::FailedPrecondition,
            Self::Overflow => S::OutOfRange,
            Self::Domain(e) => domain(e),
        }
    }
}

/// The outcome of [`process`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision<S, E, P, Err> {
    /// Write this atomically.
    Commit(Commit<S, E, P>),
    /// A retry of a committed request: return this receipt, write nothing.
    Replay(Receipt<P>),
    /// Refused, write nothing.
    Refused(CommandError<Err>),
}

/// What a machine returns for an accepted command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Applied<S, E> {
    /// The next state.
    pub state: S,
    /// The events, in order.
    pub events: Vec<E>,
}

/// A table state machine the processor drives: the lifecycle, the ledger
/// and each game module, through the table.
pub trait Machine {
    /// The authoritative state.
    type State: Clone;
    /// The authenticated principal type.
    type Principal;
    /// A command.
    type Command;
    /// An event.
    type Event;
    /// A domain refusal.
    type Error;

    /// The current turn token (a per-hand sequence starting at 1), if a
    /// turn is in progress.
    fn turn_token(&self, state: &Self::State) -> Option<u64>;

    /// Apply `command` from `principal`: membership, role, phase and
    /// legality checks, then the new state and its events.
    ///
    /// # Errors
    ///
    /// The machine's refusal; the state is unchanged.
    fn apply(
        &self,
        state: &Self::State,
        principal: &Self::Principal,
        command: &Self::Command,
        ctx: &Context,
    ) -> Result<Applied<Self::State, Self::Event>, Self::Error>;
}

/// Decide what one request does. See the module docs for the check order.
pub fn process<M>(
    machine: &M,
    head: &Head<M::State>,
    existing: Option<&Receipt<M::Principal>>,
    request: &Request<M::Principal, M::Command>,
    ctx: &Context,
) -> Decision<M::State, M::Event, M::Principal, M::Error>
where
    M: Machine,
    M::Principal: Clone + PartialEq,
{
    if let Some(receipt) = existing.filter(|r| r.key == request.key) {
        if ctx.now_ms.saturating_sub(receipt.committed_at_ms) > RECEIPT_RETENTION_MS {
            return Decision::Refused(CommandError::RequestExpired);
        }
        return if receipt.digest == request.digest
            && receipt.expected_version == request.expected_version
            && receipt.expected_turn_token == request.expected_turn_token
            && receipt.authority_epoch == request.authority_epoch
        {
            Decision::Replay(receipt.clone())
        } else {
            Decision::Refused(CommandError::RequestReused)
        };
    }
    if request.authority_epoch != head.authority_epoch {
        return Decision::Refused(CommandError::AuthorityChanged);
    }
    if request.expected_version != head.version {
        return Decision::Refused(CommandError::StaleVersion {
            current: head.version,
        });
    }
    if request.expected_turn_token != 0
        && machine.turn_token(&head.state) != Some(request.expected_turn_token)
    {
        return Decision::Refused(CommandError::StaleTurn);
    }
    let Applied { state, events } =
        match machine.apply(&head.state, &request.key.principal, &request.command, ctx) {
            Ok(next) => next,
            Err(e) => return Decision::Refused(CommandError::Domain(e)),
        };
    let Some(version) = head.version.checked_add(1) else {
        return Decision::Refused(CommandError::Overflow);
    };
    let first_cursor = head.next_cursor;
    let mut cursor = first_cursor;
    let mut sequenced = Vec::with_capacity(events.len());
    for event in events {
        sequenced.push(Sequenced {
            cursor,
            version,
            event,
        });
        let Some(next) = cursor.checked_add(1) else {
            return Decision::Refused(CommandError::Overflow);
        };
        cursor = next;
    }
    Decision::Commit(Commit {
        head: Head {
            state,
            version,
            next_cursor: cursor,
            authority_epoch: head.authority_epoch,
        },
        events: sequenced,
        receipt: Receipt {
            key: request.key.clone(),
            digest: request.digest,
            expected_version: request.expected_version,
            expected_turn_token: request.expected_turn_token,
            authority_epoch: request.authority_epoch,
            committed_version: version,
            first_cursor,
            end_cursor: cursor,
            committed_at_ms: ctx.now_ms,
        },
    })
}
