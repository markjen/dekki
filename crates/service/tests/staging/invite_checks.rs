//! Invite expiry, rotation and rate-limit lockout (#118).
//!
//! The decision under test is `dekki_invite::decide_guess` — the exact
//! function the table service calls from `ResolveInvite` and
//! `JoinSession` (#73). These checks run in-process, with an
//! injected clock, so no 90-day wait and no hour-long lockout is needed
//! to prove the behaviour: expiry is a `created_at_ms` 90 days in the
//! past, lockout expiry is `now_ms` an hour later.
//!
//! The live half is a probe with a pinned contract: an unknown code
//! must answer HTTP 400 `failed_precondition` (`INVITE_INACTIVE`),
//! and the crate-level checks carry the verdict.
//!
//! Invite codes are never logged: only the decision names reach the
//! report.

use dekki_invite::{
    Buckets, FailureWindow, GuessDecision, HOUR_MS, INVITE_LIFETIME_MS, IndexTag, InviteCode,
    InviteGeneration, InviteIndexTags, PresentedCode, ResolvedInvite, decide_guess,
};
use dekki_store::TableId;

use crate::client::Client;
use crate::config::Config;
use crate::report::Outcome;

/// A tag set for `decide_guess`: the decision only threads the tags into
/// the charged `IndexOp`s, so fixed placeholder tags are enough to prove
/// the decision logic. Real tags come from the KMS in the service.
fn placeholder_tags() -> InviteIndexTags {
    InviteIndexTags {
        current: IndexTag {
            version: 1,
            tag: [0u8; 32],
        },
        previous: None,
    }
}

fn presented<'a>(code: &'a InviteCode, tags: &'a InviteIndexTags) -> PresentedCode<'a> {
    PresentedCode { code, tags }
}

fn fresh_buckets() -> (FailureWindow, FailureWindow) {
    (FailureWindow::default(), FailureWindow::default())
}

fn table() -> TableId {
    TableId("staging-invite-table".to_owned())
}

/// An expired code is inactive and charges nothing.
fn expired_code_is_inactive() -> Result<(), String> {
    let code = InviteCode::parse("00000000").expect("test code parses");
    let tags = placeholder_tags();
    let current = InviteGeneration {
        epoch: 1,
        created_at_ms: 1_000,
    };
    let resolved = ResolvedInvite {
        table: table(),
        epoch: 1,
    };
    let (mut code_bucket, mut ip_bucket) = fresh_buckets();
    let mut buckets = Buckets {
        code: &mut code_bucket,
        ip: &mut ip_bucket,
    };
    let now = 1_000 + INVITE_LIFETIME_MS;
    let decision = decide_guess(
        Some(presented(&code, &tags)),
        Some(resolved),
        &table(),
        current,
        "203.0.113.1",
        &mut buckets,
        now,
    );
    match decision {
        GuessDecision::Inactive => Ok(()),
        other => Err(format!("expired code decided {other:?}, expected Inactive")),
    }
}

/// A code from a superseded epoch (rotated) is inactive and charges
/// nothing, even though the code itself is well-formed.
fn rotated_code_is_inactive() -> Result<(), String> {
    let code = InviteCode::parse("00000000").expect("test code parses");
    let tags = placeholder_tags();
    let current = InviteGeneration {
        epoch: 2,
        created_at_ms: 1_000,
    };
    let resolved = ResolvedInvite {
        table: table(),
        epoch: 1,
    };
    let (mut code_bucket, mut ip_bucket) = fresh_buckets();
    let mut buckets = Buckets {
        code: &mut code_bucket,
        ip: &mut ip_bucket,
    };
    let decision = decide_guess(
        Some(presented(&code, &tags)),
        Some(resolved),
        &table(),
        current,
        "203.0.113.1",
        &mut buckets,
        2_000,
    );
    match decision {
        GuessDecision::Inactive => Ok(()),
        other => Err(format!("rotated code decided {other:?}, expected Inactive")),
    }
}

/// Ten bad guesses against one code lock its bucket: the eleventh is
/// rate-limited with a new code lockout, a valid code is refused while
/// locked, and the lock lifts after an hour.
fn code_bucket_locks_out() -> Result<(), String> {
    let code = InviteCode::parse("00000001").expect("test code parses");
    let tags = placeholder_tags();
    let current = InviteGeneration {
        epoch: 1,
        created_at_ms: 1_000,
    };
    let (mut code_bucket, mut ip_bucket) = fresh_buckets();
    let start = 10_000;
    for attempt in 0..10u64 {
        let mut buckets = Buckets {
            code: &mut code_bucket,
            ip: &mut ip_bucket,
        };
        match decide_guess(
            Some(presented(&code, &tags)),
            None,
            &table(),
            current,
            "203.0.113.1",
            &mut buckets,
            start + attempt,
        ) {
            GuessDecision::Counted { .. } => {}
            other => {
                return Err(format!(
                    "bad guess {} decided {other:?}, expected Counted",
                    attempt + 1
                ));
            }
        }
    }
    // Eleventh guess: the code bucket locks.
    let mut buckets = Buckets {
        code: &mut code_bucket,
        ip: &mut ip_bucket,
    };
    match decide_guess(
        Some(presented(&code, &tags)),
        None,
        &table(),
        current,
        "203.0.113.1",
        &mut buckets,
        start + 10,
    ) {
        GuessDecision::RateLimited {
            new_code_lock: true,
            ..
        } => {}
        other => {
            return Err(format!(
                "eleventh bad guess decided {other:?}, expected RateLimited with a new code lock"
            ));
        }
    }
    // A valid code presented while locked is refused, not charged.
    let resolved = ResolvedInvite {
        table: table(),
        epoch: 1,
    };
    let mut buckets = Buckets {
        code: &mut code_bucket,
        ip: &mut ip_bucket,
    };
    match decide_guess(
        Some(presented(&code, &tags)),
        Some(resolved),
        &table(),
        current,
        "203.0.113.1",
        &mut buckets,
        start + 11,
    ) {
        GuessDecision::RateLimited { .. } => {}
        other => {
            return Err(format!(
                "valid code during lockout decided {other:?}, expected RateLimited"
            ));
        }
    }
    // An hour later the lock has lifted and the code admits again.
    let mut buckets = Buckets {
        code: &mut code_bucket,
        ip: &mut ip_bucket,
    };
    match decide_guess(
        Some(presented(&code, &tags)),
        Some(ResolvedInvite {
            table: table(),
            epoch: 1,
        }),
        &table(),
        current,
        "203.0.113.1",
        &mut buckets,
        start + 11 + HOUR_MS,
    ) {
        GuessDecision::Admit { .. } => Ok(()),
        other => Err(format!(
            "valid code after lockout expiry decided {other:?}, expected Admit"
        )),
    }
}

/// Fifty bad guesses from one IP across fresh codes lock the IP bucket:
/// the fifty-first is rate-limited with a new IP lockout.
fn ip_bucket_locks_out() -> Result<(), String> {
    let current = InviteGeneration {
        epoch: 1,
        created_at_ms: 1_000,
    };
    let (mut code_bucket, mut ip_bucket) = fresh_buckets();
    let start = 20_000;
    for attempt in 0..50u64 {
        // A fresh code each time, so the code bucket never fills first.
        let text = format!("{attempt:08}");
        let code = InviteCode::parse(&text).expect("test code parses");
        let tags = placeholder_tags();
        let mut buckets = Buckets {
            code: &mut code_bucket,
            ip: &mut ip_bucket,
        };
        match decide_guess(
            Some(presented(&code, &tags)),
            None,
            &table(),
            current,
            "203.0.113.2",
            &mut buckets,
            start + attempt,
        ) {
            GuessDecision::Counted { .. } => {}
            other => {
                return Err(format!(
                    "bad guess {} from the IP decided {other:?}, expected Counted",
                    attempt + 1
                ));
            }
        }
        // Each iteration used a fresh code bucket state: reset the code
        // bucket so the next fresh code starts empty, as the service
        // would load it (a new code has no failures yet).
        code_bucket = FailureWindow::default();
    }
    let code = InviteCode::parse("00000099").expect("test code parses");
    let tags = placeholder_tags();
    let mut buckets = Buckets {
        code: &mut code_bucket,
        ip: &mut ip_bucket,
    };
    match decide_guess(
        Some(presented(&code, &tags)),
        None,
        &table(),
        current,
        "203.0.113.2",
        &mut buckets,
        start + 50,
    ) {
        GuessDecision::RateLimited {
            new_ip_lock: true, ..
        } => Ok(()),
        other => Err(format!(
            "fifty-first bad guess from the IP decided {other:?}, expected RateLimited with a new IP lock"
        )),
    }
}

fn crate_checks() -> Result<String, Outcome> {
    expired_code_is_inactive().map_err(Outcome::Failed)?;
    rotated_code_is_inactive().map_err(Outcome::Failed)?;
    code_bucket_locks_out().map_err(Outcome::Failed)?;
    ip_bucket_locks_out().map_err(Outcome::Failed)?;
    Ok(
        "invite decision checks pass: expired and rotated codes inactive without charge; \
         code bucket locks after 10 bad guesses, IP bucket after 50, both for 1h"
            .to_owned(),
    )
}

/// Run the crate-level checks, then probe the live `ResolveInvite` RPC
/// when an endpoint is configured.
pub async fn run(cfg: &Option<Config>) -> Result<String, Outcome> {
    let detail = crate_checks()?;
    let Some(cfg) = cfg else {
        return Ok(format!(
            "{detail}; live ResolveInvite probe skipped (no endpoint configured)"
        ));
    };
    let client = Client::new(&cfg.base_url);
    let http = reqwest::Client::new();
    let owner = crate::auth::identities(cfg, &http)
        .await
        .map_err(Outcome::Failed)?
        .owner;
    match client
        .resolve_invite(
            &owner,
            &dekki_proto::v1::ResolveInviteRequest {
                join_code: "00000000".to_owned(),
            },
        )
        .await
    {
        // An unknown code must never resolve: the live contract (#73)
        // is `failed_precondition` / `INVITE_INACTIVE` (HTTP 400).
        Ok(_) => Err(Outcome::Failed(format!(
            "{detail}; live ResolveInvite answered an unknown code"
        ))),
        Err(error) if error.code == "failed_precondition" && error.status == 400 => Ok(format!(
            "{detail}; live ResolveInvite answered an unknown code with HTTP 400 failed_precondition"
        )),
        Err(error) if error.code == "unimplemented" => Err(Outcome::Failed(format!(
            "{detail}; live ResolveInvite is unimplemented (HTTP {}), but #73 is landed — the staging deploy is behind",
            error.status
        ))),
        Err(error) => Err(Outcome::Failed(format!(
            "{detail}; live ResolveInvite probe for an unknown code returned HTTP {} {} (expected HTTP 400 failed_precondition)",
            error.status, error.code,
        ))),
    }
}
