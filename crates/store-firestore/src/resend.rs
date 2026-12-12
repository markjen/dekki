//! Re-sending a transactional write after a transient `UNAVAILABLE` (#758).
//!
//! Firestore answers a transaction commit that fails with `UNAVAILABLE`
//! without saying whether it applied, and the `firestore` crate clears
//! `retry_possible` on it for that reason. Surfacing it at once makes the
//! service answer 503 for a single blip. Re-sending is safe here because
//! every write transaction checks the live state before writing: a
//! commit compares the head version it read, a create refuses an existing
//! head, and an index write refuses a key another table holds. So a
//! re-send that commits proves the first attempt did not, and a re-send
//! the store refuses may have been refused by the first attempt's own
//! write. Only a committed re-send is trusted. Any refusal, or running
//! out of re-sends, returns the first attempt's unknown outcome
//! (`StoreError::Unavailable`), which the client resolves by retrying the
//! exact request, the path `spec/CommandProtocol.tla` already models
//! (`Handle` with a lost acknowledgement, then the same key again).

use std::future::Future;
use std::time::Duration;

use dekki_store::StoreError;

/// Re-sends after the first attempt, at most.
pub(crate) const RESENDS: u32 = 2;

/// The wait before the first re-send; each later wait doubles.
pub(crate) const FIRST_DELAY: Duration = Duration::from_millis(100);

/// How one attempt of a transactional write ended.
pub(crate) enum Attempt<T, X> {
    /// Firestore answered: the write committed (`Ok`) or the store
    /// refused it inside the transaction (`Err`).
    Answered(Result<T, StoreError>),
    /// A transient failure whose outcome is unknown, worth re-sending.
    Transient(X),
    /// Any other failure: surfaced at once, never re-sent.
    Failed(X),
}

/// Run `attempt`, re-sending it up to `resends` times after a transient
/// failure with a doubling wait from `delay`, under the rule in the
/// module doc. `unavailable` turns a failure into the caller's error.
pub(crate) async fn resend_after_unknown<T, X, F, Fut>(
    mut attempt: F,
    delay: Duration,
    resends: u32,
    unavailable: impl Fn(X) -> StoreError,
) -> Result<T, StoreError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Attempt<T, X>>,
{
    let first = match attempt().await {
        Attempt::Answered(result) => return result,
        Attempt::Transient(error) => error,
        Attempt::Failed(error) => return Err(unavailable(error)),
    };
    let mut delay = delay;
    for _ in 0..resends {
        tokio::time::sleep(delay).await;
        delay = delay.saturating_mul(2);
        match attempt().await {
            Attempt::Answered(Ok(value)) => return Ok(value),
            Attempt::Transient(_) => {}
            // A refusal may be the first attempt's own write seen from
            // the other side (a moved head, an existing table, a held
            // key); a hard failure says nothing either. Neither resolves
            // the first outcome.
            Attempt::Answered(Err(_)) | Attempt::Failed(_) => break,
        }
    }
    Err(unavailable(first))
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use dekki_store::StoreError;

    use super::{Attempt, resend_after_unknown};
    use crate::{block_on, runtime_handle};

    /// Run the policy over a scripted sequence of attempts, returning the
    /// result and how many attempts were made.
    fn run(script: Vec<Attempt<u32, &'static str>>) -> (Result<u32, StoreError>, usize) {
        let script = Mutex::new(VecDeque::from(script));
        let calls = AtomicUsize::new(0);
        let result = block_on(
            &runtime_handle(),
            resend_after_unknown(
                || {
                    calls.fetch_add(1, Ordering::SeqCst);
                    let next = script
                        .lock()
                        .unwrap()
                        .pop_front()
                        .expect("scripted attempt");
                    async move { next }
                },
                Duration::ZERO,
                2,
                |error| StoreError::Unavailable(error.to_owned()),
            ),
        );
        (result, calls.load(Ordering::SeqCst))
    }

    fn unavailable(result: &Result<u32, StoreError>) -> Option<&str> {
        match result {
            Err(StoreError::Unavailable(message)) => Some(message),
            _ => None,
        }
    }

    #[test]
    fn an_answer_on_the_first_attempt_is_returned_as_is() {
        let (result, calls) = run(vec![Attempt::Answered(Ok(7))]);
        assert_eq!(result.ok(), Some(7));
        assert_eq!(calls, 1);

        let (result, calls) = run(vec![Attempt::Answered(Err(StoreError::Conflict))]);
        assert!(matches!(result, Err(StoreError::Conflict)));
        assert_eq!(calls, 1);
    }

    #[test]
    fn a_hard_failure_is_never_resent() {
        let (result, calls) = run(vec![Attempt::Failed("permission denied")]);
        assert_eq!(unavailable(&result), Some("permission denied"));
        assert_eq!(calls, 1);
    }

    #[test]
    fn a_committed_resend_after_a_blip_succeeds() {
        let (result, calls) = run(vec![
            Attempt::Transient("blip"),
            Attempt::Transient("blip again"),
            Attempt::Answered(Ok(3)),
        ]);
        assert_eq!(result.ok(), Some(3));
        assert_eq!(calls, 3);
    }

    #[test]
    fn a_refused_resend_keeps_the_first_outcome_unknown() {
        // The first attempt may have committed: the re-send then sees its
        // own head and is refused. That refusal must not be reported as
        // "nothing was written".
        for refusal in [
            StoreError::Conflict,
            StoreError::AlreadyExists,
            StoreError::IndexConflict {
                index: "invites".into(),
                key: "code".into(),
            },
        ] {
            let (result, calls) = run(vec![
                Attempt::Transient("first"),
                Attempt::Answered(Err(refusal)),
            ]);
            assert_eq!(unavailable(&result), Some("first"));
            assert_eq!(calls, 2);
        }
    }

    #[test]
    fn a_failed_resend_keeps_the_first_outcome_unknown() {
        let (result, calls) = run(vec![Attempt::Transient("first"), Attempt::Failed("other")]);
        assert_eq!(unavailable(&result), Some("first"));
        assert_eq!(calls, 2);
    }

    #[test]
    fn resends_stop_at_the_limit() {
        let (result, calls) = run(vec![
            Attempt::Transient("first"),
            Attempt::Transient("second"),
            Attempt::Transient("third"),
        ]);
        assert_eq!(unavailable(&result), Some("first"));
        assert_eq!(calls, 3, "one attempt plus two re-sends");
    }
}
