//! One join attempt's decision: admission, inactive refusal, or rate limit
//! (`spec/InviteLimits.tla`).
//!
//! The caller resolves the presented code through the HMAC index, reads the
//! session's current generation, loads both rolling buckets, and calls
//! [`decide_guess`]. The decision carries the [`IndexOp`](dekki_store::IndexOp)s
//! the caller must commit with the session head, so the buckets and the
//! membership change land atomically:
//!
//! * [`GuessDecision::Admit`] -- the code is the session's current,
//!   unexpired invite and neither bucket is locked. No failure is charged.
//! * [`GuessDecision::Inactive`] -- the code is malformed, or it resolved
//!   to this session under a superseded epoch, or it is past its 90-day
//!   expiry. Nothing is charged: a rotated or expired code is dead, and
//!   its bucket is unreachable. (The model's `Guess` refuses a stale draft
//!   the same way.)
//! * [`GuessDecision::Counted`] -- a well-formed guess that does not admit:
//!   an unknown code, or a code that belongs to another table. Both buckets
//!   are charged, with `Count` backstops and `Put`s for the updated windows.
//!   The client still sees `INVITE_INACTIVE`: a guesser is never told the
//!   guess was charged.
//! * [`GuessDecision::RateLimited`] -- a bucket refused the guess. When a
//!   lockout newly starts, the decision carries the `Put`s that persist it;
//!   the caller emits the alert flags only after that write commits. When
//!   the guess arrives during an existing lockout there is nothing new to
//!   persist and no alert to raise.
//!
//! A lockout is checked before the code: a valid code presented while its
//! code bucket or the client IP is locked is refused, not charged.
//! Buckets are always freshly loaded for the attempt: after a refused
//! commit the caller re-reads them and decides again, so a lockout the
//! first attempt started is derived again from the durable state instead
//! of being lost with the discarded in-memory windows.

use dekki_store::{IndexOp, TableId};

use crate::{
    FailureWindow, InviteCode, InviteGeneration, InviteIndexTags,
    index::{count_ops, persist_ops},
    limits::{FailureOutcome, record_failure},
};

/// The two rolling buckets for one attempt, freshly loaded from durable
/// state. The caller passes them to [`decide_guess`] and persists the
/// returned operations; it never reuses them after a refused commit, but
/// re-loads them and decides again.
pub struct Buckets<'a> {
    /// Failed guesses against the presented code.
    pub code: &'a mut FailureWindow,
    /// Failed guesses from the client IP across all codes.
    pub ip: &'a mut FailureWindow,
}

/// The code as presented, with the HMAC tags the caller computed for the
/// index lookup.
#[derive(Clone, Copy, Debug)]
pub struct PresentedCode<'a> {
    /// The normalized code.
    pub code: &'a InviteCode,
    /// Its tags under the current and previous key versions.
    pub tags: &'a InviteIndexTags,
}

/// A code the HMAC index resolved to a table, with the epoch it was
/// issued under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedInvite {
    /// The table holding the code.
    pub table: TableId,
    /// The invite epoch the code was issued under.
    pub epoch: u64,
}

/// The outcome of one join attempt. The `ops` are the index operations
/// the caller commits with the session head; a decision without `ops`
/// needs no index write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuessDecision {
    /// Admit the joiner under the table's active invite.
    Admit {
        /// The session being joined.
        table: TableId,
        /// The invite epoch the presented code resolved to.
        epoch: u64,
    },
    /// The code is not the session's active invite. No buckets charged.
    Inactive,
    /// A failed guess, charged to both buckets.
    Counted {
        /// `Count` backstops and `Put`s for the updated windows.
        ops: Vec<IndexOp>,
    },
    /// A bucket refused the guess.
    RateLimited {
        /// Emit a code-lockout alert once if this flag is set, and only
        /// after the lockout write commits.
        new_code_lock: bool,
        /// Emit an IP-lockout alert once if this flag is set, and only
        /// after the lockout write commits.
        new_ip_lock: bool,
        /// `Put`s persisting a newly started lockout, or empty when the
        /// guess arrived during an existing lockout.
        ops: Vec<IndexOp>,
    },
}

impl GuessDecision {
    /// The wire reason for a refused attempt, if the attempt was refused.
    /// A counted failure still presents as inactive: the guesser is not
    /// told the guess was charged.
    #[must_use]
    pub const fn reason_name(&self) -> Option<&'static str> {
        match self {
            Self::Admit { .. } => None,
            Self::Inactive | Self::Counted { .. } => Some("ERROR_REASON_INVITE_INACTIVE"),
            Self::RateLimited { .. } => Some("ERROR_REASON_RATE_LIMITED"),
        }
    }
}

/// Decide one join attempt against the session's current generation and
/// the freshly loaded rolling buckets.
///
/// `presented` is [`None`] when the input did not parse as a code.
/// `resolved` is the index lookup for the presented code, if it resolved
/// anywhere. `current` is the session's generation from its head.
/// `client_ip` keys the IP bucket and counter. The buckets are mutated by
/// the decision: the caller persists them through the returned `ops`, and
/// re-loads them before deciding again after a refused commit.
#[must_use]
pub fn decide_guess(
    presented: Option<PresentedCode<'_>>,
    resolved: Option<ResolvedInvite>,
    session: &TableId,
    current: InviteGeneration,
    client_ip: &str,
    buckets: &mut Buckets<'_>,
    now_ms: u64,
) -> GuessDecision {
    let Some(presented) = presented else {
        return GuessDecision::Inactive;
    };
    if let Some(resolved) = &resolved
        && resolved.table == *session
    {
        if current.admits(resolved.epoch, now_ms) {
            if buckets.code.is_locked(now_ms) || buckets.ip.is_locked(now_ms) {
                return GuessDecision::RateLimited {
                    new_code_lock: false,
                    new_ip_lock: false,
                    ops: Vec::new(),
                };
            }
            return GuessDecision::Admit {
                table: session.clone(),
                epoch: resolved.epoch,
            };
        }
        // Rotated or expired for this session: dead code, no charge.
        return GuessDecision::Inactive;
    }
    // A well-formed guess that does not admit: charge both buckets.
    match record_failure(buckets.code, buckets.ip, now_ms) {
        FailureOutcome::Counted => {
            let mut ops = count_ops(presented.tags, client_ip, now_ms);
            ops.extend(persist_ops(
                presented.tags,
                buckets.code,
                client_ip,
                buckets.ip,
            ));
            GuessDecision::Counted { ops }
        }
        FailureOutcome::RateLimited {
            new_code_lock,
            new_ip_lock,
        } => {
            let ops = if new_code_lock || new_ip_lock {
                persist_ops(presented.tags, buckets.code, client_ip, buckets.ip)
            } else {
                Vec::new()
            };
            GuessDecision::RateLimited {
                new_code_lock,
                new_ip_lock,
                ops,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CODE_FAILURE_LIMIT, IP_FAILURE_LIMIT, LocalKms};
    use zeroize::Zeroizing;

    fn kms() -> LocalKms {
        LocalKms::new(
            [(1, Zeroizing::new([1; 32])), (2, Zeroizing::new([2; 32]))],
            Zeroizing::new([3; 32]),
        )
        .unwrap()
    }

    fn setup() -> (LocalKms, InviteCode, InviteIndexTags) {
        let kms = kms();
        let code = InviteCode::parse("ABCD-EFGH").unwrap();
        let tags = InviteIndexTags::compute(&kms, &code, 1, None).unwrap();
        (kms, code, tags)
    }

    fn decide(
        presented: Option<PresentedCode<'_>>,
        resolved: Option<ResolvedInvite>,
        session: &TableId,
        current: InviteGeneration,
        client_ip: &str,
        buckets: &mut Buckets<'_>,
        now_ms: u64,
    ) -> GuessDecision {
        decide_guess(
            presented, resolved, session, current, client_ip, buckets, now_ms,
        )
    }

    fn session() -> TableId {
        TableId("table-a".to_owned())
    }

    fn generation(epoch: u64, created_at_ms: u64) -> InviteGeneration {
        InviteGeneration {
            epoch,
            created_at_ms,
        }
    }

    #[test]
    fn reason_names_match_the_wire_enum() {
        use dekki_proto::v1::ErrorReason;
        assert_eq!(
            GuessDecision::Inactive.reason_name(),
            Some(ErrorReason::InviteInactive.as_str_name())
        );
        assert_eq!(
            GuessDecision::Counted { ops: Vec::new() }.reason_name(),
            Some(ErrorReason::InviteInactive.as_str_name())
        );
        assert_eq!(
            GuessDecision::RateLimited {
                new_code_lock: true,
                new_ip_lock: false,
                ops: Vec::new(),
            }
            .reason_name(),
            Some(ErrorReason::RateLimited.as_str_name())
        );
        assert_eq!(
            GuessDecision::Admit {
                table: session(),
                epoch: 1,
            }
            .reason_name(),
            None
        );
    }

    #[test]
    fn admits_the_current_code_without_charging() {
        let (_kms, code, tags) = setup();
        let (mut code_window, mut ip_window) = (FailureWindow::default(), FailureWindow::default());
        let decision = decide(
            Some(PresentedCode {
                code: &code,
                tags: &tags,
            }),
            Some(ResolvedInvite {
                table: session(),
                epoch: 1,
            }),
            &session(),
            generation(1, 0),
            "203.0.113.7",
            &mut Buckets {
                code: &mut code_window,
                ip: &mut ip_window,
            },
            1_000,
        );
        assert_eq!(
            decision,
            GuessDecision::Admit {
                table: session(),
                epoch: 1,
            }
        );
        assert_eq!(code_window, FailureWindow::default());
        assert_eq!(ip_window, FailureWindow::default());
    }

    #[test]
    fn unknown_and_wrong_table_codes_are_counted_as_inactive() {
        let (_kms, code, tags) = setup();
        let other = TableId("table-b".to_owned());
        for resolved in [
            None,
            Some(ResolvedInvite {
                table: other,
                epoch: 1,
            }),
        ] {
            let (mut code_window, mut ip_window) =
                (FailureWindow::default(), FailureWindow::default());
            let GuessDecision::Counted { ops } = decide(
                Some(PresentedCode {
                    code: &code,
                    tags: &tags,
                }),
                resolved,
                &session(),
                generation(1, 0),
                "203.0.113.7",
                &mut Buckets {
                    code: &mut code_window,
                    ip: &mut ip_window,
                },
                1_000,
            ) else {
                panic!("a guess that does not admit is counted");
            };
            // Two Count backstops and two Put ops for the updated windows.
            assert_eq!(ops.len(), 4);
            assert!(matches!(ops[0], IndexOp::Count { .. }));
            assert!(matches!(ops[1], IndexOp::Count { .. }));
            assert!(matches!(ops[2], IndexOp::Put { .. }));
            assert!(matches!(ops[3], IndexOp::Put { .. }));
            assert_eq!(
                GuessDecision::Counted { ops }.reason_name(),
                Some("ERROR_REASON_INVITE_INACTIVE")
            );
            // The charge landed in both buckets.
            assert!(!code_window.is_locked(1_000));
            assert_eq!(
                FailureWindow::decode(&code_window.encode()).unwrap(),
                code_window
            );
        }
    }

    #[test]
    fn malformed_input_is_inactive_without_charging() {
        let (mut code_window, mut ip_window) = (FailureWindow::default(), FailureWindow::default());
        let decision = decide(
            None,
            None,
            &session(),
            generation(1, 0),
            "203.0.113.7",
            &mut Buckets {
                code: &mut code_window,
                ip: &mut ip_window,
            },
            1_000,
        );
        assert_eq!(decision, GuessDecision::Inactive);
        assert_eq!(code_window, FailureWindow::default());
        assert_eq!(ip_window, FailureWindow::default());
    }

    #[test]
    fn stale_epoch_and_expiry_are_inactive_without_charging() {
        let (_kms, code, tags) = setup();
        for (resolved, current) in [
            (
                ResolvedInvite {
                    table: session(),
                    epoch: 1,
                },
                generation(2, 100),
            ),
            (
                ResolvedInvite {
                    table: session(),
                    epoch: 1,
                },
                generation(1, 0),
            ),
        ] {
            let (mut code_window, mut ip_window) =
                (FailureWindow::default(), FailureWindow::default());
            // The second case is expired: created at 0, now at the lifetime.
            let now = if current.epoch == 2 {
                200
            } else {
                crate::INVITE_LIFETIME_MS
            };
            let decision = decide(
                Some(PresentedCode {
                    code: &code,
                    tags: &tags,
                }),
                Some(resolved),
                &session(),
                current,
                "203.0.113.7",
                &mut Buckets {
                    code: &mut code_window,
                    ip: &mut ip_window,
                },
                now,
            );
            assert_eq!(decision, GuessDecision::Inactive);
            assert_eq!(code_window, FailureWindow::default());
            assert_eq!(ip_window, FailureWindow::default());
        }
    }

    #[test]
    fn code_lockout_alerts_once_and_blocks_a_valid_code() {
        let (_kms, code, tags) = setup();
        let (mut code_window, mut ip_window) = (FailureWindow::default(), FailureWindow::default());
        for _ in 0..CODE_FAILURE_LIMIT {
            assert!(matches!(
                decide(
                    Some(PresentedCode {
                        code: &code,
                        tags: &tags
                    }),
                    None,
                    &session(),
                    generation(1, 0),
                    "203.0.113.7",
                    &mut Buckets {
                        code: &mut code_window,
                        ip: &mut ip_window,
                    },
                    1_000,
                ),
                GuessDecision::Counted { .. }
            ));
        }
        // The eleventh guess fills nothing: it starts the lockout and
        // carries only the Put ops that persist it.
        let GuessDecision::RateLimited {
            new_code_lock,
            new_ip_lock,
            ops,
        } = decide(
            Some(PresentedCode {
                code: &code,
                tags: &tags,
            }),
            None,
            &session(),
            generation(1, 0),
            "203.0.113.7",
            &mut Buckets {
                code: &mut code_window,
                ip: &mut ip_window,
            },
            1_000,
        )
        else {
            panic!("the eleventh guess is rate limited");
        };
        assert!(new_code_lock);
        assert!(!new_ip_lock);
        assert_eq!(ops.len(), 2);
        assert!(ops.iter().all(|op| matches!(op, IndexOp::Put { .. })));
        // A further guess during the lockout raises no new alert and
        // persists nothing.
        assert_eq!(
            decide(
                Some(PresentedCode {
                    code: &code,
                    tags: &tags
                }),
                None,
                &session(),
                generation(1, 0),
                "203.0.113.7",
                &mut Buckets {
                    code: &mut code_window,
                    ip: &mut ip_window,
                },
                1_000,
            ),
            GuessDecision::RateLimited {
                new_code_lock: false,
                new_ip_lock: false,
                ops: Vec::new(),
            }
        );
        // The lockout blocks even the valid code, without charging it.
        assert_eq!(
            decide(
                Some(PresentedCode {
                    code: &code,
                    tags: &tags
                }),
                Some(ResolvedInvite {
                    table: session(),
                    epoch: 1,
                }),
                &session(),
                generation(1, 0),
                "203.0.113.7",
                &mut Buckets {
                    code: &mut code_window,
                    ip: &mut ip_window,
                },
                1_000,
            ),
            GuessDecision::RateLimited {
                new_code_lock: false,
                new_ip_lock: false,
                ops: Vec::new(),
            }
        );
        // The lockout expires after an hour and the code admits again.
        assert_eq!(
            decide(
                Some(PresentedCode {
                    code: &code,
                    tags: &tags
                }),
                Some(ResolvedInvite {
                    table: session(),
                    epoch: 1,
                }),
                &session(),
                generation(1, 0),
                "203.0.113.7",
                &mut Buckets {
                    code: &mut code_window,
                    ip: &mut ip_window,
                },
                1_000 + crate::HOUR_MS + 1,
            ),
            GuessDecision::Admit {
                table: session(),
                epoch: 1,
            }
        );
    }

    #[test]
    fn ip_lockout_spans_codes_and_blocks_a_valid_code() {
        let (_kms, code, tags) = setup();
        let (mut code_window, mut ip_window) = (FailureWindow::default(), FailureWindow::default());
        for _ in 0..IP_FAILURE_LIMIT {
            // Each failure is a fresh code bucket, so only the IP bucket
            // accumulates.
            let mut other_code = FailureWindow::default();
            assert!(matches!(
                decide(
                    Some(PresentedCode {
                        code: &code,
                        tags: &tags
                    }),
                    None,
                    &session(),
                    generation(1, 0),
                    "203.0.113.7",
                    &mut Buckets {
                        code: &mut other_code,
                        ip: &mut ip_window,
                    },
                    1_000,
                ),
                GuessDecision::Counted { .. }
            ));
        }
        let GuessDecision::RateLimited {
            new_code_lock,
            new_ip_lock,
            ops,
        } = decide(
            Some(PresentedCode {
                code: &code,
                tags: &tags,
            }),
            None,
            &session(),
            generation(1, 0),
            "203.0.113.7",
            &mut Buckets {
                code: &mut code_window,
                ip: &mut ip_window,
            },
            1_000,
        )
        else {
            panic!("the fifty-first guess is rate limited");
        };
        assert!(!new_code_lock);
        assert!(new_ip_lock);
        assert_eq!(ops.len(), 2);
        // The valid code is refused while the IP is locked.
        assert_eq!(
            decide(
                Some(PresentedCode {
                    code: &code,
                    tags: &tags
                }),
                Some(ResolvedInvite {
                    table: session(),
                    epoch: 1,
                }),
                &session(),
                generation(1, 0),
                "203.0.113.7",
                &mut Buckets {
                    code: &mut code_window,
                    ip: &mut ip_window,
                },
                1_000,
            ),
            GuessDecision::RateLimited {
                new_code_lock: false,
                new_ip_lock: false,
                ops: Vec::new(),
            }
        );
    }
}
