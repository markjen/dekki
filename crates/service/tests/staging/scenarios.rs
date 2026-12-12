//! The live scenarios: each runs against the configured endpoint over
//! Connect and returns `Ok(detail)` on pass or a [`report::Outcome`]
//! on any other ending. Tables are fresh per run (request IDs are
//! unique), so repeated runs never collide; nothing here deletes or
//! mutates another run's tables.

use std::time::Duration;

use dekki_proto::v1::{
    ApplyCommandRequest, CreateSessionRequest, GetSessionRequest, JoinSessionRequest,
    ReadEventsRequest, SetReady, apply_command_request,
};

use crate::auth;
use crate::client::{Client, RpcError};
use crate::config::{Config, RestartPhase, new_request_id, now_ms};
use crate::cost::{self, MetricsFile};
use crate::report::Outcome;
use crate::report::Outcome::{Blocked, Failed, Pending};

type SResult = Result<String, Outcome>;

fn failed(detail: String) -> Outcome {
    Failed(detail)
}

/// A fresh table owned by `owner`. Scenarios derive every expected
/// version and cursor from the create response instead of assuming a
/// starting version: the invite-mint commit means a fresh table is
/// already past version 0, and that offset is the service's business,
/// not the suite's.
struct CreatedTable {
    session_id: String,
    state_version: u64,
    event_cursor: u64,
    join_code: String,
}

async fn create_table(client: &Client, owner: &str) -> Result<CreatedTable, Outcome> {
    let created = client
        .create_session(
            owner,
            &CreateSessionRequest {
                request_id: new_request_id(),
                title: "staging verify".to_owned(),
                display_name: "Staging Owner".to_owned(),
            },
        )
        .await
        .map_err(|error| failed(format!("CreateSession failed: {error}")))?;
    let session = created
        .session
        .ok_or_else(|| failed("CreateSession returned no session".to_owned()))?;
    // The owner view carries the join code; the response field is the
    // fallback for a service that only sets it there.
    let join_code = session
        .join_code
        .clone()
        .filter(|code| !code.is_empty())
        .unwrap_or(created.join_code);
    Ok(CreatedTable {
        session_id: session.session_id,
        state_version: session.state_version,
        event_cursor: session.event_cursor,
        join_code,
    })
}

fn set_ready(
    session_id: &str,
    request_id: String,
    expected_version: u64,
    ready: bool,
) -> ApplyCommandRequest {
    ApplyCommandRequest {
        session_id: session_id.to_owned(),
        request_id,
        expected_state_version: expected_version,
        authority_epoch: 0,
        expected_turn_token: 0,
        command: Some(apply_command_request::Command::SetReady(SetReady { ready })),
    }
}

fn expect_error(
    result: Result<(), RpcError>,
    status: u16,
    code: &str,
    what: &str,
) -> Result<(), Outcome> {
    match result {
        Ok(()) => Err(failed(format!("{what} unexpectedly succeeded"))),
        Err(error) if error.status == status && error.code == code => Ok(()),
        Err(error) => Err(failed(format!(
            "{what} returned HTTP {} {} (expected HTTP {status} {code})",
            error.status, error.code
        ))),
    }
}

/// The endpoint answers health and serves the table-service catalog:
/// it is the real service, not the pre-#93 hello skeleton.
pub async fn smoke(cfg: &Config) -> SResult {
    let client = Client::new(&cfg.base_url);
    match client.health_status().await {
        Ok(200) => {}
        Ok(status) => {
            return Err(Blocked(format!(
                "staging service is not up: /health returned HTTP {status}; \
                 if the service still runs the pre-#93 hello image, the deploy pipeline (#93) \
                 has not landed yet"
            )));
        }
        Err(error) => {
            return Err(Blocked(format!(
                "staging service did not answer /health: {error}; \
                 check DEKKI_STAGING_URL and whether the deploy pipeline (#93) has landed"
            )));
        }
    }
    let body = client.catalog_body().await.map_err(|error| {
        Blocked(format!(
            "GetRuleCatalog failed: {error}; the endpoint is not serving the table service yet (#93)"
        ))
    })?;
    if !body.windows(10).any(|w| w == b"interop-v1") {
        return Err(Blocked(
            "GetRuleCatalog did not return the interop-v1 fixture; the endpoint is not the table service yet (#93)"
                .to_owned(),
        ));
    }
    Ok(
        "endpoint is the table service: /health 200, GetRuleCatalog returns the interop-v1 fixture"
            .to_owned(),
    )
}

/// Two concurrent applies at the same expected version: exactly one
/// commits, the other is refused `aborted`, and the log holds exactly
/// one new event.
pub async fn competing_writes(cfg: &Config) -> SResult {
    let client = Client::new(&cfg.base_url);
    let http = reqwest::Client::new();
    let owner = auth::identities(cfg, &http).await.map_err(failed)?.owner;
    let table = create_table(&client, &owner).await?;
    let session_id = table.session_id.clone();
    let base = table.state_version;
    let client_a = client.clone();
    let client_b = client.clone();
    let session_a = session_id.clone();
    let session_b = session_id.clone();
    let owner_a = owner.clone();
    let owner_b = owner.clone();
    let apply_a = set_ready(&session_a, new_request_id(), base, true);
    let apply_b = set_ready(&session_b, new_request_id(), base, false);
    let (first, second) = tokio::join!(
        client_a.apply_command(&owner_a, &apply_a),
        client_b.apply_command(&owner_b, &apply_b),
    );
    let (winner, loser) = match (first, second) {
        (Ok(winner), Err(loser)) | (Err(loser), Ok(winner)) => (winner, loser),
        (Ok(_), Ok(_)) => {
            return Err(failed(
                "both competing applies committed; expected exactly one commit per version"
                    .to_owned(),
            ));
        }
        (Err(a), Err(b)) => {
            return Err(failed(format!(
                "both competing applies failed ({a}; {b}); expected exactly one commit"
            )));
        }
    };
    if loser.status != 409 || loser.code != "aborted" {
        return Err(failed(format!(
            "losing apply returned HTTP {} {} (expected HTTP 409 aborted)",
            loser.status, loser.code
        )));
    }
    if winner.committed_state_version != base + 1 {
        return Err(failed(format!(
            "winning apply committed version {} (expected {})",
            winner.committed_state_version,
            base + 1
        )));
    }
    let view = client
        .get_session(
            Some(&owner),
            &GetSessionRequest {
                session_id: session_id.clone(),
            },
        )
        .await
        .map_err(|error| failed(format!("GetSession after race failed: {error}")))?;
    let session = view
        .session
        .ok_or_else(|| failed("GetSession after race returned no session".to_owned()))?;
    if session.state_version != base + 1 {
        return Err(failed(format!(
            "head version is {} after the race (expected {})",
            session.state_version,
            base + 1
        )));
    }
    let events = client
        .read_events(
            &owner,
            &ReadEventsRequest {
                session_id: session_id.clone(),
                after_cursor: table.event_cursor,
                limit: 100,
            },
        )
        .await
        .map_err(|error| failed(format!("ReadEvents after race failed: {error}")))?;
    if events.events.len() != 1 {
        return Err(failed(format!(
            "event log holds {} new events after the race (expected exactly 1)",
            events.events.len()
        )));
    }
    Ok(format!(
        "exactly one commit per version: winner committed v{} (ready={}), loser refused HTTP 409 aborted, log holds 1 new event",
        base + 1,
        session.members.first().map(|m| m.ready).unwrap_or(false)
    ))
}

/// A lost response is recovered by retrying the exact request: the
/// receipt replays with no new version, and reusing the request ID with
/// a different command is refused.
pub async fn lost_response(cfg: &Config) -> SResult {
    let client = Client::new(&cfg.base_url);
    let http = reqwest::Client::new();
    let owner = auth::identities(cfg, &http).await.map_err(failed)?.owner;
    let table = create_table(&client, &owner).await?;
    let session_id = table.session_id.clone();
    let base = table.state_version;
    let request_id = new_request_id();
    let apply = set_ready(&session_id, request_id.clone(), base, true);
    let committed = client
        .apply_command(&owner, &apply)
        .await
        .map_err(|error| failed(format!("first apply failed: {error}")))?;
    if committed.committed_state_version != base + 1 {
        return Err(failed(format!(
            "first apply committed version {} (expected {})",
            committed.committed_state_version,
            base + 1
        )));
    }
    // The retry: same request ID, same preconditions, same command.
    let replayed = client
        .apply_command(&owner, &apply)
        .await
        .map_err(|error| failed(format!("replay of the lost response failed: {error}")))?;
    if replayed.committed_state_version != base + 1 {
        return Err(failed(format!(
            "replay committed version {} (expected the original receipt at {})",
            replayed.committed_state_version,
            base + 1
        )));
    }
    if replayed.committed_event_cursor != committed.committed_event_cursor {
        return Err(failed(
            "replay returned a different event cursor than the original receipt".to_owned(),
        ));
    }
    let view = client
        .get_session(
            Some(&owner),
            &GetSessionRequest {
                session_id: session_id.clone(),
            },
        )
        .await
        .map_err(|error| failed(format!("GetSession after replay failed: {error}")))?;
    if view.session.map(|s| s.state_version).unwrap_or(0) != base + 1 {
        return Err(failed(
            "replaying the receipt advanced the version; the command applied twice".to_owned(),
        ));
    }
    // Same request ID, different command: refused as a reuse.
    let reused = set_ready(&session_id, request_id, base + 1, false);
    expect_error(
        client.apply_command(&owner, &reused).await.map(|_| ()),
        409,
        "already_exists",
        "reusing the request ID with a different command",
    )?;
    // Retrying the create returns the same session, not a duplicate.
    let create_id = new_request_id();
    let first_create = client
        .create_session(
            &owner,
            &CreateSessionRequest {
                request_id: create_id.clone(),
                title: "staging verify".to_owned(),
                display_name: "Staging Owner".to_owned(),
            },
        )
        .await
        .map_err(|error| failed(format!("create for the retry check failed: {error}")))?;
    let second_create = client
        .create_session(
            &owner,
            &CreateSessionRequest {
                request_id: create_id,
                title: "staging verify".to_owned(),
                display_name: "Staging Owner".to_owned(),
            },
        )
        .await
        .map_err(|error| failed(format!("create retry failed: {error}")))?;
    let first_id = first_create
        .session
        .map(|s| s.session_id)
        .unwrap_or_default();
    let second_id = second_create
        .session
        .map(|s| s.session_id)
        .unwrap_or_default();
    if first_id.is_empty() || first_id != second_id {
        return Err(failed(
            "retrying CreateSession with the same request ID returned a different session"
                .to_owned(),
        ));
    }
    Ok(format!(
        "lost response recovered: replay returned the original receipt at v{}, reuse refused already_exists, create retry returned the same session",
        base + 1
    ))
}

/// The receipt probe: what `plant` records so `recheck` can replay it
/// after the 24-hour retention.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct ReceiptProbe {
    session_id: String,
    request_id: String,
    expected_state_version: u64,
    committed_state_version: u64,
    committed_at_ms: u64,
}

/// Receipt expiry: a retry after `RECEIPT_RETENTION_MS` (24h) is refused
/// and the client reconciles with a fresh request ID. Two-phase: this run
/// plants the probe and rechecks any probe a previous run left behind.
pub async fn receipt_expiry(cfg: &Config) -> SResult {
    // Recheck first: a probe from a previous run may already be expired.
    if cfg.receipt_probe_path.exists() {
        let probe: ReceiptProbe = serde_json::from_str(
            &std::fs::read_to_string(&cfg.receipt_probe_path)
                .map_err(|error| failed(format!("receipt probe unreadable: {error}")))?,
        )
        .map_err(|error| failed(format!("receipt probe unparsable: {error}")))?;
        let age_ms = now_ms().saturating_sub(probe.committed_at_ms);
        if age_ms > 24 * 60 * 60 * 1000 {
            return recheck_receipt(cfg, &probe).await;
        }
        // Probe not yet expired: leave it alone so it can age past 24h
        // by the next daily run. Re-planting here would reset the clock
        // every run and the recheck could never fire on schedule.
        return Err(Pending(format!(
            "receipt probe still aging: the probe is {}h old and expires in {}h; recheck runs once a probe is older than 24h",
            age_ms / 3_600_000,
            (24 * 3_600_000 - age_ms) / 3_600_000
        )));
    }
    plant_receipt(cfg).await?;
    Err(Pending(
        "receipt probe planted (committed a command and recorded its request ID); \
         the expiry recheck runs once the probe is older than 24h"
            .to_owned(),
    ))
}

async fn plant_receipt(cfg: &Config) -> Result<(), Outcome> {
    let client = Client::new(&cfg.base_url);
    let http = reqwest::Client::new();
    let owner = auth::identities(cfg, &http).await.map_err(failed)?.owner;
    let table = create_table(&client, &owner).await?;
    let session_id = table.session_id.clone();
    let request_id = new_request_id();
    let committed = client
        .apply_command(
            &owner,
            &set_ready(&session_id, request_id.clone(), table.state_version, true),
        )
        .await
        .map_err(|error| failed(format!("probe apply failed: {error}")))?;
    let probe = ReceiptProbe {
        session_id,
        request_id,
        expected_state_version: table.state_version,
        committed_state_version: committed.committed_state_version,
        committed_at_ms: now_ms(),
    };
    std::fs::write(
        &cfg.receipt_probe_path,
        serde_json::to_string_pretty(&probe).expect("probe serializes"),
    )
    .map_err(|error| failed(format!("receipt probe unwritable: {error}")))?;
    Ok(())
}

async fn recheck_receipt(cfg: &Config, probe: &ReceiptProbe) -> SResult {
    let client = Client::new(&cfg.base_url);
    let http = reqwest::Client::new();
    let owner = auth::reauthenticate_owner(cfg, &http)
        .await
        .map_err(Pending)?;
    // The late retry: same request ID, same preconditions, same command.
    let replay = set_ready(
        &probe.session_id,
        probe.request_id.clone(),
        probe.expected_state_version,
        true,
    );
    expect_error(
        client.apply_command(&owner, &replay).await.map(|_| ()),
        400,
        "failed_precondition",
        "replaying an expired receipt",
    )?;
    // Reconcile: refetch the table and act with a fresh request ID.
    let view = client
        .get_session(
            Some(&owner),
            &GetSessionRequest {
                session_id: probe.session_id.clone(),
            },
        )
        .await
        .map_err(|error| failed(format!("reconcile GetSession failed: {error}")))?;
    let session = view
        .session
        .ok_or_else(|| failed("reconcile GetSession returned no session".to_owned()))?;
    if session.state_version != probe.committed_state_version {
        return Err(failed(format!(
            "reconcile found version {} (expected the probe's {})",
            session.state_version, probe.committed_state_version
        )));
    }
    let fresh = client
        .apply_command(
            &owner,
            &set_ready(
                &probe.session_id,
                new_request_id(),
                session.state_version,
                false,
            ),
        )
        .await
        .map_err(|error| failed(format!("fresh apply after reconcile failed: {error}")))?;
    if fresh.committed_state_version != session.state_version + 1 {
        return Err(failed(format!(
            "fresh apply after reconcile committed version {} (expected {})",
            fresh.committed_state_version,
            session.state_version + 1
        )));
    }
    // Plant a fresh probe so the plant -> age -> recheck cycle repeats
    // on the next daily runs instead of rechecking this stale receipt
    // forever.
    plant_receipt(cfg).await?;
    Ok(format!(
        "expired receipt refused (HTTP 400 failed_precondition); client reconciled at v{} and committed a fresh request at v{}; fresh receipt probe planted for the next cycle",
        session.state_version, fresh.committed_state_version
    ))
}

/// Authorization: non-members, wrong principals and retired members are
/// refused; missing credentials are unauthenticated.
pub async fn authorization(cfg: &Config) -> SResult {
    let client = Client::new(&cfg.base_url);
    let http = reqwest::Client::new();
    let ids = auth::identities(cfg, &http).await.map_err(failed)?;
    let table = create_table(&client, &ids.owner).await?;
    let session_id = table.session_id.clone();
    let get = GetSessionRequest {
        session_id: session_id.clone(),
    };
    // A non-member cannot read, command or page events.
    expect_error(
        client
            .get_session(Some(&ids.stranger), &get)
            .await
            .map(|_| ()),
        403,
        "permission_denied",
        "non-member GetSession",
    )?;
    expect_error(
        client
            .apply_command(
                &ids.stranger,
                &set_ready(&session_id, new_request_id(), table.state_version, true),
            )
            .await
            .map(|_| ()),
        403,
        "permission_denied",
        "non-member ApplyCommand",
    )?;
    expect_error(
        client
            .read_events(
                &ids.stranger,
                &ReadEventsRequest {
                    session_id: session_id.clone(),
                    after_cursor: 0,
                    limit: 10,
                },
            )
            .await
            .map(|_| ()),
        403,
        "permission_denied",
        "non-member ReadEvents",
    )?;
    // A guest principal that never joined is a wrong principal too.
    expect_error(
        client.get_session(Some(&ids.guest), &get).await.map(|_| ()),
        403,
        "permission_denied",
        "guest GetSession on a table it never joined",
    )?;
    // Missing credentials are unauthenticated, not merely forbidden.
    expect_error(
        client.get_session(None, &get).await.map(|_| ()),
        401,
        "unauthenticated",
        "GetSession without credentials",
    )?;
    // The retired-member check lives in its own scenario
    // (`retired_member`): a guest joins with the invite code, leaves,
    // and loses live access.
    Ok("authorization holds: non-member, guest refused permission_denied; missing credentials unauthenticated".to_owned())
}

/// A retired member loses live views: a guest joins with the invite
/// code (`JoinSession`, #73), reads the table as a member, leaves
/// while idle (retiring at once), and is then refused the live view,
/// the event log and commands — while the owner keeps access. The
/// owner cannot leave their own table, so the guest is the member who
/// retires. History access for a retired member is a separate,
/// deliberate allowance (#86) and is not asserted here.
pub async fn retired_member(cfg: &Config) -> SResult {
    let client = Client::new(&cfg.base_url);
    let http = reqwest::Client::new();
    let ids = auth::identities(cfg, &http).await.map_err(failed)?;
    let table = create_table(&client, &ids.owner).await?;
    if table.join_code.is_empty() {
        return Err(failed(
            "CreateSession returned no join code for the owner; the guest cannot join".to_owned(),
        ));
    }
    let session_id = table.session_id.clone();
    let get = GetSessionRequest {
        session_id: session_id.clone(),
    };
    // The guest joins under the invite code and can read as a member.
    let joined = client
        .join_session(
            &ids.guest,
            &JoinSessionRequest {
                request_id: new_request_id(),
                join_code: table.join_code.clone(),
                display_name: "Staging Guest".to_owned(),
            },
        )
        .await
        .map_err(|error| failed(format!("guest JoinSession failed: {error}")))?;
    let joined_view = joined
        .session
        .ok_or_else(|| failed("JoinSession returned no session".to_owned()))?;
    if joined_view.session_id != session_id {
        return Err(failed(
            "JoinSession returned a different session than the invite named".to_owned(),
        ));
    }
    client
        .get_session(Some(&ids.guest), &get)
        .await
        .map_err(|error| failed(format!("joined guest GetSession failed: {error}")))?;
    // The guest leaves while idle, expecting the joined head version.
    let leave = ApplyCommandRequest {
        session_id: session_id.clone(),
        request_id: new_request_id(),
        expected_state_version: joined_view.state_version,
        authority_epoch: 0,
        expected_turn_token: 0,
        command: Some(apply_command_request::Command::LeaveSession(
            dekki_proto::v1::Empty {},
        )),
    };
    let left = client
        .apply_command(&ids.guest, &leave)
        .await
        .map_err(|error| failed(format!("guest LeaveSession failed: {error}")))?;
    // Retired: no live view, no event log, no commands.
    expect_error(
        client.get_session(Some(&ids.guest), &get).await.map(|_| ()),
        403,
        "permission_denied",
        "retired member GetSession",
    )?;
    expect_error(
        client
            .read_events(
                &ids.guest,
                &ReadEventsRequest {
                    session_id: session_id.clone(),
                    after_cursor: 0,
                    limit: 10,
                },
            )
            .await
            .map(|_| ()),
        403,
        "permission_denied",
        "retired member ReadEvents",
    )?;
    expect_error(
        client
            .apply_command(
                &ids.guest,
                &set_ready(
                    &session_id,
                    new_request_id(),
                    left.committed_state_version,
                    true,
                ),
            )
            .await
            .map(|_| ()),
        403,
        "permission_denied",
        "retired member ApplyCommand",
    )?;
    // The owner is unaffected.
    client
        .get_session(Some(&ids.owner), &get)
        .await
        .map_err(|error| failed(format!("owner GetSession after guest left failed: {error}")))?;
    Ok(
        "retired member refused permission_denied on GetSession, ReadEvents and ApplyCommand after join -> leave; owner kept access"
            .to_owned(),
    )
}

/// The restart state: what `before` records so `after` can compare.
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct RestartState {
    session_id: String,
    state_version: u64,
    event_cursor: u64,
}

/// Two signed-in clients recover a table after a forced Cloud Run
/// restart. Two-phase: `before` (default) records the table; the
/// workflow restarts the service; `after` (`DEKKI_STAGING_RESTARTED=1`)
/// requires both clients to read the same version and commit on it.
/// Both phases authenticate the same owner principal, so the check
/// needs a re-authenticatable owner (test tokens, a pre-provisioned ID
/// token, or the email/password test user) — anonymous principals cannot
/// re-authenticate, and the `before` phase says so instead of running a
/// restart the `after` phase could never verify.
pub async fn restart(cfg: &Config) -> SResult {
    match cfg.restart_phase {
        RestartPhase::Before => {
            let client = Client::new(&cfg.base_url);
            let http = reqwest::Client::new();
            let owner = auth::identities(cfg, &http).await.map_err(failed)?.owner;
            let table = create_table(&client, &owner).await?;
            let session_id = table.session_id.clone();
            // Two commands, so recovery has a version and a cursor to match.
            for (version, ready) in [
                (table.state_version, true),
                (table.state_version + 1, false),
            ] {
                client
                    .apply_command(
                        &owner,
                        &set_ready(&session_id, new_request_id(), version, ready),
                    )
                    .await
                    .map_err(|error| {
                        failed(format!("restart setup apply at v{version} failed: {error}"))
                    })?;
            }
            let view = client
                .get_session(
                    Some(&owner),
                    &GetSessionRequest {
                        session_id: session_id.clone(),
                    },
                )
                .await
                .map_err(|error| failed(format!("restart setup GetSession failed: {error}")))?
                .session
                .ok_or_else(|| failed("restart setup GetSession returned no session".to_owned()))?;
            let state = RestartState {
                session_id,
                state_version: view.state_version,
                event_cursor: view.event_cursor,
            };
            std::fs::write(
                &cfg.restart_state_path,
                serde_json::to_string_pretty(&state).expect("restart state serializes"),
            )
            .map_err(|error| failed(format!("restart state unwritable: {error}")))?;
            // The after-phase must authenticate the SAME principal. An
            // anonymous principal cannot do that, so check now rather
            // than after the restart has already happened.
            if let Err(reason) = auth::reauthenticate_owner(cfg, &http).await {
                return Err(Pending(format!(
                    "restart state recorded (table at v{}, cursor {}), but the after-phase cannot re-authenticate the same owner: {reason}",
                    state.state_version, state.event_cursor
                )));
            }
            Err(Pending(format!(
                "restart state recorded (table at v{}, cursor {}); restart the service, then rerun with DEKKI_STAGING_RESTART_PHASE=after and DEKKI_STAGING_RESTARTED=1",
                state.state_version, state.event_cursor
            )))
        }
        RestartPhase::After => {
            if !cfg.restarted {
                return Err(Pending(
                    "restart after-phase needs DEKKI_STAGING_RESTARTED=1 (the workflow sets it once the new revision serves)"
                        .to_owned(),
                ));
            }
            let state: RestartState = serde_json::from_str(
                &std::fs::read_to_string(&cfg.restart_state_path)
                    .map_err(|error| failed(format!("restart state unreadable: {error}")))?,
            )
            .map_err(|error| failed(format!("restart state unparsable: {error}")))?;
            let client_a = Client::new(&cfg.base_url);
            let client_b = Client::new(&cfg.base_url);
            let http = reqwest::Client::new();
            // The same owner principal, re-authenticated: a fresh
            // anonymous principal would be a different non-member.
            let owner = auth::reauthenticate_owner(cfg, &http)
                .await
                .map_err(Pending)?;
            let get = GetSessionRequest {
                session_id: state.session_id.clone(),
            };
            // Two signed-in clients (two connections, one account) read
            // the table back.
            let (first, second) = tokio::join!(
                client_a.get_session(Some(&owner), &get),
                client_b.get_session(Some(&owner), &get),
            );
            let first = first.map_err(|error| {
                failed(format!(
                    "first client could not read the table after restart: {error}; \
                     if the table is gone, check that the deployed dekki-server runs with DEKKI_STORE=firestore:<project> (#290) rather than an in-memory store"
                ))
            })?;
            let second = second.map_err(|error| {
                failed(format!(
                    "second client could not read the table after restart: {error}"
                ))
            })?;
            let v1 = first.session.map(|s| s.state_version).unwrap_or(0);
            let v2 = second.session.map(|s| s.state_version).unwrap_or(0);
            if v1 != state.state_version || v2 != state.state_version {
                return Err(failed(format!(
                    "clients disagree after restart (v{v1}, v{v2}, expected v{})",
                    state.state_version
                )));
            }
            let events = client_a
                .read_events(
                    &owner,
                    &ReadEventsRequest {
                        session_id: state.session_id.clone(),
                        after_cursor: state.event_cursor,
                        limit: 100,
                    },
                )
                .await
                .map_err(|error| failed(format!("ReadEvents after restart failed: {error}")))?;
            if events.has_more {
                return Err(failed(
                    "ReadEvents after restart reports more events past the recorded cursor"
                        .to_owned(),
                ));
            }
            let committed = client_a
                .apply_command(
                    &owner,
                    &set_ready(
                        &state.session_id,
                        new_request_id(),
                        state.state_version,
                        true,
                    ),
                )
                .await
                .map_err(|error| failed(format!("fresh command after restart failed: {error}")))?;
            if committed.committed_state_version != state.state_version + 1 {
                return Err(failed(format!(
                    "fresh command after restart committed v{} (expected v{})",
                    committed.committed_state_version,
                    state.state_version + 1
                )));
            }
            Ok(format!(
                "two signed-in clients recovered the table after restart at v{}, read the same head, and committed v{}",
                state.state_version, committed.committed_state_version
            ))
        }
    }
}

/// The cost measurement: a measured workload plus, when the workflow
/// supplies Cloud Monitoring deltas, the dollars per 1,000 hands and
/// per idle table-hour.
///
/// Two modes: without a metrics file this runs the live workload (30
/// commands, one hand's worth, plus a timed idle poll window), records
/// the workload measurements for the workflow to merge with the
/// Monitoring deltas, and reports `pending`. With a metrics file (the
/// workflow's second pass) it computes the dollar figures from the
/// measured inputs and passes. The dollar figures are never computed
/// from all-zero deltas: those mean Monitoring has not ingested the
/// window yet, and the scenario stays pending instead of reporting $0.
pub async fn cost(cfg: &Config) -> SResult {
    if let Some(metrics_path) = &cfg.cost_metrics_path {
        let metrics: MetricsFile = serde_json::from_str(
            &std::fs::read_to_string(metrics_path)
                .map_err(|error| failed(format!("cost metrics unreadable: {error}")))?,
        )
        .map_err(|error| failed(format!("cost metrics unparsable: {error}")))?;
        if metrics.usage.firestore_reads == 0
            && metrics.usage.firestore_writes == 0
            && metrics.usage.run_billable_instance_seconds == 0.0
        {
            return Err(Pending(
                "cost metrics file has all-zero deltas; Cloud Monitoring has not ingested the window yet"
                    .to_owned(),
            ));
        }
        let rates = metrics.rates();
        let report = cost::estimate(&metrics.usage, &rates);
        let per_hand = report
            .cost_per_1000_hands_usd
            .map(|v| format!("${v:.4}"))
            .unwrap_or_else(|| "n/a".to_owned());
        return Ok(format!(
            "measured: {} commands ({:.1} hands), {} polls in {:.0}s; \
             {per_hand} per 1,000 hands vs ${:.4} architecture estimate (Firestore only, rates as of {}); \
             ${:.4} per idle table-hour extrapolated from the {:.0}s measured window (idle window {:.0}s; window cost and elapsed time include the 30-command workload)",
            metrics.usage.commands,
            report.hands_measured,
            metrics.usage.polls,
            metrics.usage.elapsed_secs,
            report.estimate_per_1000_hands_usd,
            report.rates.as_of,
            report.cost_per_idle_table_hour_usd,
            metrics.usage.elapsed_secs,
            cfg.idle_seconds
        ));
    }
    let client = Client::new(&cfg.base_url);
    let http = reqwest::Client::new();
    let owner = auth::identities(cfg, &http).await.map_err(failed)?.owner;
    let table = create_table(&client, &owner).await?;
    let session_id = table.session_id.clone();
    let started = std::time::Instant::now();
    let mut polls = 0u64;
    // One hand's worth of commands (30), alternating ready, each a
    // committed version.
    let mut version = table.state_version;
    for step in 0..30 {
        let committed = client
            .apply_command(
                &owner,
                &set_ready(&session_id, new_request_id(), version, step % 2 == 0),
            )
            .await
            .map_err(|error| failed(format!("cost workload apply {step} failed: {error}")))?;
        version = committed.committed_state_version;
    }
    // Idle window: lobby-rate polling (one poll per second here, scaled
    // to the 10-second lobby interval in the report).
    let idle_end = started + Duration::from_secs(cfg.idle_seconds.max(1));
    while std::time::Instant::now() < idle_end {
        client
            .get_session(
                Some(&owner),
                &GetSessionRequest {
                    session_id: session_id.clone(),
                },
            )
            .await
            .map_err(|error| failed(format!("cost idle poll failed: {error}")))?;
        polls += 1;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    let elapsed = started.elapsed().as_secs_f64();
    std::fs::write(
        &cfg.cost_workload_path,
        serde_json::to_string(&serde_json::json!({
            "commands": 30,
            "polls": polls,
            "elapsed_secs": elapsed,
        }))
        .expect("workload serializes"),
    )
    .map_err(|error| failed(format!("cost workload unwritable: {error}")))?;
    Err(Pending(format!(
        "workload ran (30 commands, {polls} polls in {elapsed:.0}s); dollar figures need the Cloud Monitoring deltas — rerun with DEKKI_STAGING_COST_METRICS set"
    )))
}
