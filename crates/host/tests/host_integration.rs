//! End-to-end tests for the local host daemon (#95).
//!
//! The real `dekki-host` binary is spawned with a temporary data
//! directory, and two clients talk to it over HTTPS with reconnect
//! credentials from the pairing endpoint — the same path a LAN client
//! takes. The script covers the lobby: create, select a game, fund the
//! table, ready up, and read the event log. A paired client that has
//! not joined cannot read the table. Then the mini-game is played:
//! the second client resolves the invite and joins, both members are
//! funded and seated, a heads-up Hold'em hand is dealt, the player to
//! act folds through `Act`, the owner settles the hand, and the chips
//! are conserved.
//!
//! The kill/restart resume test is `#[ignore]`d: it needs the SQLite
//! store, which is blocked on #72 (serde for `SessionState`,
//! `TableEvent`, `Principal`). Un-ignore it when the binary switches
//! stores.

use std::net::TcpListener;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use dekki_proto::prost::Message;
use dekki_proto::v1::{
    AdjustKind, AdjustStack, ApplyCommandRequest, ApplyCommandResponse, CreateSessionRequest,
    CreateSessionResponse, Empty, Game, GameRules, GetSessionRequest, GetSessionResponse,
    HoldEmCommand, JoinSessionRequest, JoinSessionResponse, Phase, ReadEventsRequest,
    ReadEventsResponse, ResolveInviteRequest, ResolveInviteResponse, SeatChange, SessionView,
    TurnCommand, apply_command_request, hold_em_command, turn_command,
};
use reqwest::StatusCode;
use ring::signature::{EcdsaKeyPair, KeyPair};
use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_dekki-host");

/// A running daemon: the child process, its HTTPS base URL, its local
/// code (read from the temp dir it owns) and its fingerprint.
struct Daemon {
    child: Child,
    base: String,
    code: String,
    fingerprint: String,
}

impl Daemon {
    fn start(data_dir: &Path) -> Self {
        Self::start_on(data_dir, None)
    }

    fn start_on(data_dir: &Path, port: Option<u16>) -> Self {
        let port = port.unwrap_or_else(free_port);
        let mut child = Command::new(BIN)
            .arg("run")
            .arg("--data-dir")
            .arg(data_dir)
            .arg("--addr")
            .arg(format!("127.0.0.1:{port}"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("dekki-host starts");
        let base = format!("https://127.0.0.1:{port}");
        let client = insecure_client();
        let mut last_error = String::new();
        for _ in 0..100 {
            match client.get(format!("{base}/health")).send() {
                Ok(response) if response.status().is_success() => break,
                Ok(response) => last_error = format!("health: {}", response.status()),
                Err(error) => last_error = error.to_string(),
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !health_ok(&client, &base) {
            let _ = child.kill();
            panic!("daemon did not become healthy: {last_error}");
        }
        let code = read_code(data_dir);
        let fingerprint = read_fingerprint(data_dir);
        Self {
            child,
            base,
            code,
            fingerprint,
        }
    }

    fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn health_ok(client: &reqwest::blocking::Client, base: &str) -> bool {
    client
        .get(format!("{base}/health"))
        .send()
        .is_ok_and(|response| response.status().is_success())
}

/// A free loopback port, picked by binding `:0` and releasing it.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .expect("bind for a free port")
        .local_addr()
        .expect("port")
        .port()
}

/// A test-only HTTPS client: the daemon's certificate is self-signed,
/// so the test accepts it and pins the host by the fingerprint it
/// reads from the data directory instead.
fn insecure_client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .danger_accept_invalid_certs(true)
        .timeout(Duration::from_secs(10))
        .build()
        .expect("test client")
}

/// The local code the daemon persisted.
fn read_code(data_dir: &Path) -> String {
    let text = std::fs::read_to_string(data_dir.join("host.json")).expect("host.json");
    serde_json::from_str::<Value>(&text).expect("host.json parses")["code"]
        .as_str()
        .expect("code")
        .to_owned()
}

/// The host fingerprint, from the persisted private key.
fn read_fingerprint(data_dir: &Path) -> String {
    let der = std::fs::read(data_dir.join("host-key.der")).expect("host-key.der");
    let rng = ring::rand::SystemRandom::new();
    let pair = EcdsaKeyPair::from_pkcs8(
        &ring::signature::ECDSA_P256_SHA256_FIXED_SIGNING,
        &der,
        &rng,
    )
    .expect("host key parses");
    dekki_auth::host_fingerprint(pair.public_key().as_ref())
}

/// Pair with `code` and return the reconnect credential.
fn pair(client: &reqwest::blocking::Client, daemon: &Daemon) -> String {
    let response = client
        .post(format!("{}/local/v1/pair", daemon.base))
        .json(&serde_json::json!({"code": daemon.code}))
        .send()
        .expect("pair request");
    assert_eq!(response.status(), StatusCode::OK, "pairing succeeds");
    let body: Value = response.json().expect("pair body");
    body["credential"].as_str().expect("credential").to_owned()
}

/// One Connect unary call: binary protobuf in, binary protobuf or a
/// Connect JSON error out.
fn rpc<Req: Message, Resp: Message + Default>(
    client: &reqwest::blocking::Client,
    daemon: &Daemon,
    credential: &str,
    method: &str,
    request: &Req,
) -> Result<Resp, (StatusCode, Value)> {
    let response = client
        .post(format!(
            "{}/dekki.card.v1.CardTableService/{method}",
            daemon.base
        ))
        .header("content-type", "application/proto")
        .header("connect-protocol-version", "1")
        .header("authorization", format!("Bearer {credential}"))
        .body(request.encode_to_vec())
        .send()
        .expect("rpc request");
    let status = response.status();
    let bytes = response.bytes().expect("rpc body").to_vec();
    if status.is_success() {
        Ok(Resp::decode(bytes.as_slice()).expect("rpc response decodes"))
    } else {
        Err((
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        ))
    }
}

fn request_id(n: u128) -> String {
    let hex = format!("{n:032x}");
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn holdem_rules() -> GameRules {
    GameRules {
        game: Game::TexasHoldEm as i32,
        rules_version: "1".to_owned(),
        settings: None,
    }
}

#[test]
fn two_clients_play_the_lobby_script_through_the_daemon() {
    let dir = tempfile::tempdir().expect("temp dir");
    let daemon = Daemon::start(dir.path());
    let client = insecure_client();

    // The info endpoint serves the fingerprint the key file implies —
    // the certificate and the pairing identity are the same host.
    let info: Value = client
        .get(format!("{}/local/v1/info", daemon.base))
        .send()
        .expect("info request")
        .json()
        .expect("info body");
    assert_eq!(info["fingerprint"], daemon.fingerprint);
    assert_eq!(info["service"], "dekki-host");

    // A wrong code does not pair.
    let refused = client
        .post(format!("{}/local/v1/pair", daemon.base))
        .json(&serde_json::json!({"code": "0000-0000"}))
        .send()
        .expect("bad pair request");
    assert_eq!(refused.status(), StatusCode::UNAUTHORIZED);

    // Client A pairs and creates the table.
    let alice = pair(&client, &daemon);
    let created: CreateSessionResponse = rpc(
        &client,
        &daemon,
        &alice,
        "CreateSession",
        &CreateSessionRequest {
            request_id: request_id(1),
            title: "Friday".to_owned(),
            display_name: "Alice".to_owned(),
        },
    )
    .expect("create succeeds");
    let session = created.session.expect("session view");
    let session_id = session.session_id.clone();
    assert_eq!(session.title, "Friday");
    assert_eq!(session.members.len(), 1);
    assert_eq!(session.members[0].display_name, "Alice");
    // The fresh session is version 1 at cursor 1: the mint commit
    // lands with the create.
    assert_eq!(session.state_version, 1);
    assert_eq!(session.event_cursor, 1);

    // Client B pairs, but it is not a member: it has not joined with
    // the invite code, so the table stays closed to it.
    let bob = pair(&client, &daemon);
    let refused = rpc::<GetSessionRequest, GetSessionResponse>(
        &client,
        &daemon,
        &bob,
        "GetSession",
        &GetSessionRequest {
            session_id: session_id.clone(),
        },
    );
    let (status, error) = refused.expect_err("a non-member cannot read the table");
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(error["code"], "permission_denied");

    // The lobby script, as Alice: select the game, fund the table,
    // ready up. Each commit advances the version and the cursor.
    let mut version = session.state_version;
    let mut cursor = session.event_cursor;
    let mut apply = |n: u128, command: apply_command_request::Command| {
        let response: ApplyCommandResponse = rpc(
            &client,
            &daemon,
            &alice,
            "ApplyCommand",
            &ApplyCommandRequest {
                session_id: session_id.clone(),
                request_id: request_id(n),
                expected_state_version: version,
                authority_epoch: 0,
                expected_turn_token: 0,
                command: Some(command),
            },
        )
        .unwrap_or_else(|error| panic!("apply {n} succeeds: {error:?}"));
        assert_eq!(response.committed_state_version, version + 1);
        assert_eq!(response.committed_event_cursor, cursor + 1);
        version = response.committed_state_version;
        cursor = response.committed_event_cursor;
    };
    apply(
        2,
        apply_command_request::Command::SelectGame(holdem_rules()),
    );
    apply(3, apply_command_request::Command::SetDefaultStack(1_000));
    apply(
        4,
        apply_command_request::Command::AdjustStack(AdjustStack {
            member_id: "1".to_owned(),
            kind: AdjustKind::Grant as i32,
            delta: 1_000,
            reason: "starting stack".to_owned(),
        }),
    );
    apply(
        5,
        apply_command_request::Command::SetReady(dekki_proto::v1::SetReady { ready: true }),
    );

    // One member cannot start a hand: the seat check refuses it.
    let refused = rpc::<ApplyCommandRequest, ApplyCommandResponse>(
        &client,
        &daemon,
        &alice,
        "ApplyCommand",
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: request_id(6),
            expected_state_version: version,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::StartHand(Empty {})),
        },
    );
    let (status, error) = refused.expect_err("one member cannot start a hand");
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["code"], "failed_precondition");

    // The event log replays the script in order, with monotonic
    // cursors; a retry of a committed command replays its receipt
    // instead of committing twice.
    let events: ReadEventsResponse = rpc(
        &client,
        &daemon,
        &alice,
        "ReadEvents",
        &ReadEventsRequest {
            session_id: session_id.clone(),
            after_cursor: 0,
            limit: 100,
        },
    )
    .expect("read events succeeds");
    assert_eq!(
        events.events.len(),
        5,
        "the mint plus one event per committed command"
    );
    let cursors: Vec<u64> = events.events.iter().map(|event| event.cursor).collect();
    assert_eq!(cursors, vec![1, 2, 3, 4, 5]);
    assert_eq!(events.next_cursor, 5);
    assert!(!events.has_more);

    let replayed: ApplyCommandResponse = rpc(
        &client,
        &daemon,
        &alice,
        "ApplyCommand",
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: request_id(5),
            expected_state_version: 4,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetReady(
                dekki_proto::v1::SetReady { ready: true },
            )),
        },
    )
    .expect("retry replays the receipt");
    assert_eq!(replayed.committed_state_version, 5);
    assert_eq!(replayed.committed_event_cursor, 5);

    // A stale write is a conflict, not a silent overwrite.
    let stale = rpc::<ApplyCommandRequest, ApplyCommandResponse>(
        &client,
        &daemon,
        &alice,
        "ApplyCommand",
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: request_id(7),
            expected_state_version: 0,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetReady(
                dekki_proto::v1::SetReady { ready: false },
            )),
        },
    );
    let (status, error) = stale.expect_err("a stale write conflicts");
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(error["code"], "aborted");

    // The mini-game: Bob resolves Alice's invite and joins, both are
    // funded and seated, Alice starts a heads-up hand, the player to
    // act folds, and Alice settles it. Every step reads the current
    // version first, so either client can send it.
    let code = session.join_code.clone().expect("the owner sees the code");
    let resolved: ResolveInviteResponse = rpc(
        &client,
        &daemon,
        &bob,
        "ResolveInvite",
        &ResolveInviteRequest {
            join_code: code.clone(),
        },
    )
    .expect("resolve succeeds");
    assert_eq!(resolved.title, "Friday");
    let joined: JoinSessionResponse = rpc(
        &client,
        &daemon,
        &bob,
        "JoinSession",
        &JoinSessionRequest {
            request_id: request_id(101),
            join_code: code,
            display_name: "Bob".to_owned(),
        },
    )
    .expect("join succeeds");
    let joined = joined.session.expect("join returns the session");
    assert_eq!(joined.members.len(), 2);
    let bob_member = joined
        .members
        .iter()
        .find(|member| member.display_name == "Bob")
        .expect("Bob is a member")
        .member_id
        .clone();

    let view = |credential: &str| -> SessionView {
        let response: GetSessionResponse = rpc(
            &client,
            &daemon,
            credential,
            "GetSession",
            &GetSessionRequest {
                session_id: session_id.clone(),
            },
        )
        .expect("a member reads the table");
        response.session.expect("session view")
    };
    let send = |credential: &str, n: u128, command: apply_command_request::Command| {
        let response: ApplyCommandResponse = rpc(
            &client,
            &daemon,
            credential,
            "ApplyCommand",
            &ApplyCommandRequest {
                session_id: session_id.clone(),
                request_id: request_id(n),
                expected_state_version: view(credential).state_version,
                authority_epoch: 0,
                expected_turn_token: 0,
                command: Some(command),
            },
        )
        .unwrap_or_else(|error| panic!("command {n} succeeds: {error:?}"));
        response.session.expect("the command returns the session")
    };
    send(
        &alice,
        102,
        apply_command_request::Command::AdjustStack(AdjustStack {
            member_id: bob_member.clone(),
            kind: AdjustKind::Grant as i32,
            delta: 1_000,
            reason: "starting stack".to_owned(),
        }),
    );
    send(
        &alice,
        103,
        apply_command_request::Command::SetSeat(SeatChange {
            member_id: bob_member.clone(),
            seat_number: Some(2),
        }),
    );
    send(
        &bob,
        104,
        apply_command_request::Command::SetReady(dekki_proto::v1::SetReady { ready: true }),
    );
    let started = send(
        &alice,
        105,
        apply_command_request::Command::StartHand(Empty {}),
    );
    let hand = started.active_hand.expect("the hand is dealt");
    let acting = hand.acting_member_id.clone().expect("someone acts first");
    let actor = if acting == bob_member { &bob } else { &alice };
    let folded = send(
        actor,
        106,
        apply_command_request::Command::Act(TurnCommand {
            hand_id: hand.hand_id.clone(),
            action: Some(turn_command::Action::HoldEm(HoldEmCommand {
                action: Some(hold_em_command::Action::Fold(Empty {})),
            })),
        }),
    );
    // A fold heads-up ends the hand: nobody is left to act.
    assert!(
        folded
            .active_hand
            .as_ref()
            .and_then(|hand| hand.acting_member_id.as_ref())
            .is_none(),
        "the fold ends the hand: {:?}",
        folded.active_hand
    );
    send(
        &alice,
        107,
        apply_command_request::Command::EndHand(Empty {}),
    );
    // Chips are conserved across the settled hand: the blinds moved to
    // the winner, and the table still holds both starting stacks.
    for credential in [&alice, &bob] {
        let settled = view(credential);
        assert_eq!(
            settled.phase,
            Phase::BetweenHands as i32,
            "the hand is settled"
        );
        let total: u64 = settled.members.iter().map(|member| member.stack).sum();
        assert_eq!(total, 2_000, "chips are conserved: {:?}", settled.members);
    }

    daemon.stop();
}

/// The startup line carries the pairing display values (#103): the
/// SAS the host owner shows and the QR payload a client scans. The
/// QR decodes to the same fingerprint and code the data directory
/// holds, and its endpoint is the bound loopback address.
#[test]
fn startup_line_advertises_sas_and_pairing_qr() {
    use std::io::{BufRead, BufReader};

    use dekki_host::pairing::{QrPayload, short_auth_string};

    let dir = tempfile::tempdir().expect("temp dir");
    let port = free_port();
    let mut child = Command::new(BIN)
        .arg("run")
        .arg("--data-dir")
        .arg(dir.path())
        .arg("--addr")
        .arg(format!("127.0.0.1:{port}"))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("dekki-host starts");
    let stdout = child.stdout.take().expect("piped stdout");
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stdout);
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        let _ = sender.send(line);
    });
    let line = receiver
        .recv_timeout(Duration::from_secs(10))
        .expect("startup line");
    let _ = child.kill();
    let _ = child.wait();
    let started: Value = serde_json::from_str(&line).expect("startup line is JSON");
    assert_eq!(started["event"], "host_started");
    let fingerprint = read_fingerprint(dir.path());
    let code = read_code(dir.path());
    assert_eq!(started["fingerprint"], fingerprint);
    assert_eq!(started["local_code"], code);
    assert_eq!(
        started["sas"],
        short_auth_string(&fingerprint).expect("sas"),
        "the SAS is derived from the fingerprint"
    );
    let payload = QrPayload::decode(started["pairing_qr"].as_str().expect("pairing_qr"))
        .expect("pairing_qr decodes");
    assert_eq!(payload.fingerprint(), fingerprint);
    assert_eq!(payload.code(), code);
    assert_eq!(payload.endpoint(), format!("https://127.0.0.1:{port}"));
}

/// Kill and restart the daemon: both clients resume from committed
/// state (per #43: recovery reloads strictly from the durable log).
/// Ignored until the binary runs on the SQLite store — the memory
/// store forgets every table on restart, so this fails today. The
/// remainder is #72 (serde for the service types) plus the one-line
/// store switch in the binary.
#[test]
#[ignore = "needs the SQLite store (#72 serde + #95 remainder)"]
fn restart_resumes_from_committed_state() {
    let dir = tempfile::tempdir().expect("temp dir");
    let daemon = Daemon::start(dir.path());
    let client = insecure_client();
    let alice = pair(&client, &daemon);
    let created: CreateSessionResponse = rpc(
        &client,
        &daemon,
        &alice,
        "CreateSession",
        &CreateSessionRequest {
            request_id: request_id(1),
            title: "Friday".to_owned(),
            display_name: "Alice".to_owned(),
        },
    )
    .expect("create succeeds");
    let session_id = created.session.expect("view").session_id;
    let port = daemon.base.rsplit(':').next().expect("port").to_owned();
    daemon.stop();

    // Same data directory, same port: the host identity and the table
    // both survive the restart.
    let data_dir = dir.path().to_path_buf();
    let restarted = Daemon::start_on(&data_dir, Some(port.parse().expect("port")));
    assert_eq!(restarted.fingerprint, read_fingerprint(&data_dir));
    assert_eq!(
        restarted.base,
        format!("https://127.0.0.1:{port}"),
        "the test restarts on the same port"
    );
    let resumed: GetSessionResponse = rpc(
        &client,
        &restarted,
        &alice,
        "GetSession",
        &GetSessionRequest {
            session_id: session_id.clone(),
        },
    )
    .expect("the session resumes after restart");
    let view = resumed.session.expect("view");
    assert_eq!(view.session_id, session_id);
    assert_eq!(view.title, "Friday");
    // The mint commit landed with the create, so the fresh session is
    // version 1 — and it stays version 1 across the restart.
    assert_eq!(view.state_version, 1);
    restarted.stop();
}
