//! Status classes for the protobuf error mapping in `docs/architecture.md`
//! (commands, synchronization and audit). Every refusal in this crate maps
//! to exactly one class; the service turns the class into a gRPC/Connect code.

/// The wire status a refusal maps to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusClass {
    /// `INVALID_ARGUMENT`: a malformed command, illegal card or out-of-range wager.
    InvalidArgument,
    /// `FAILED_PRECONDITION`: not legal in the current phase or state.
    FailedPrecondition,
    /// `NOT_FOUND`: an unknown session, hand or member.
    NotFound,
    /// `PERMISSION_DENIED`: non-member or missing capability.
    PermissionDenied,
    /// `ABORTED`: a version, turn or authority conflict. Refetch, then retry
    /// the exact request (to recover a lost receipt) or send a new intent.
    Aborted,
    /// `ALREADY_EXISTS`: a duplicate membership or link, or a request ID
    /// reused with a different payload.
    AlreadyExists,
    /// `UNAVAILABLE`: the table's authority cannot commit right now.
    Unavailable,
    /// `OUT_OF_RANGE`: a counter limit.
    OutOfRange,
}
