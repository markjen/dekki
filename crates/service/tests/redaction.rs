//! Redaction test (#101): run a hand, then grep the emitted logs and
//! crash payloads for card and code patterns — and for the raw session
//! ID, which is the table ID and may appear only as a truncated hash.
//!
//! The service's only free-text log field is the report `detail`, and
//! the only card-bearing values in the process are the dealt cards
//! themselves. This test drives both through the paths that could leak
//! them:
//!
//! * the HTTP lobby flow (create, select, seat, ready, a refused hand
//!   start, an unauthenticated call, a bad bearer token), with a report
//!   whose detail carries real card faces, a real invite-code shape, a
//!   bearer token and a JWT — then greps every captured log line;
//! * a real mini-game hand played through the table flow with a fixed
//!   seed, whose revealed cards are formatted the way a careless logger
//!   would (`Debug` of the hand events) and packed into a synthetic
//!   crash payload alongside an invite code and a token — then scrubbed,
//!   and greps the scrubbed output.
//!
//! The detectors below are written independently of
//! [`dekki_service::logging::scrub_text`]: they re-derive the card and
//! code shapes from the card and invite types, so a bug in the scrubber
//! cannot hide behind a shared helper. A passing test means no dealt
//! card, no invite code and no token appears anywhere the service
//! emits.

use std::collections::BTreeMap;

use axum::{
    Router,
    body::Body,
    http::{HeaderValue, Request, StatusCode, header::CONTENT_TYPE},
};
use dekki_auth::TestVerifier;
use dekki_proto::{
    prost::Message,
    v1::{
        ApplyCommandRequest, ApplyCommandResponse, CreateSessionRequest, CreateSessionResponse,
        Game, GameRules, GetSessionRequest, ReportNameRequest, ReportNameResponse, ReportReason,
        apply_command_request,
    },
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, Rank, Seat, Suit};
use dekki_service::{
    Service,
    http::{catalog_router, health_router, service_router},
    logging::{capture_logs, scrub_text},
};
use dekki_store::MemoryStore;
use dekki_table::{
    flow::{FlowAction as A, FlowPhase, GameFlow, MAX_SEATS},
    testgame::{Config, TestGame, winner},
};
use serde_json::Value;
use tower::ServiceExt;

const ORIGIN: &str = "http://localhost:8081";
const OWNER: &str = "test:owner";

fn router() -> Router {
    let service = Service::new(MemoryStore::default(), TestVerifier);
    catalog_router(HeaderValue::from_static(ORIGIN))
        .merge(service_router(
            service.clone(),
            HeaderValue::from_static(ORIGIN),
        ))
        .merge(health_router(service))
}

async fn call(
    router: Router,
    path: &str,
    token: Option<&str>,
    content_type: &str,
    body: Vec<u8>,
) -> (StatusCode, Vec<u8>) {
    let mut request = Request::builder()
        .method("POST")
        .uri(path)
        .header(CONTENT_TYPE, content_type)
        .header("connect-protocol-version", "1")
        .body(Body::from(body))
        .expect("request builds");
    if let Some(token) = token {
        request.headers_mut().insert(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {token}").parse().expect("token header"),
        );
    }
    let response = router.oneshot(request).await.expect("router responds");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads")
        .to_vec();
    (status, bytes)
}

async fn proto<Req: Message, Resp: Message + Default>(
    router: Router,
    path: &str,
    token: Option<&str>,
    request: &Req,
) -> (StatusCode, Resp) {
    let (status, bytes) = call(
        router,
        path,
        token,
        "application/proto",
        request.encode_to_vec(),
    )
    .await;
    (status, Resp::decode(bytes.as_slice()).unwrap_or_default())
}

fn apply(
    session_id: &str,
    request_id: &str,
    version: u64,
    command: apply_command_request::Command,
) -> ApplyCommandRequest {
    ApplyCommandRequest {
        session_id: session_id.to_owned(),
        request_id: request_id.to_owned(),
        expected_state_version: version,
        authority_epoch: 0,
        expected_turn_token: 0,
        command: Some(command),
    }
}

/// Every card face, in the forms a log line could carry it: the unicode
/// `Display` (`Q♠`) and the ASCII shorthand (`QS`, `10H`).
fn all_card_faces() -> Vec<String> {
    let mut faces = Vec::with_capacity(104);
    for suit in Suit::ALL {
        for rank in Rank::ALL {
            let card = Card::new(rank, suit);
            faces.push(card.to_string());
            let ascii_suit = match suit {
                Suit::Clubs => 'C',
                Suit::Diamonds => 'D',
                Suit::Hearts => 'H',
                Suit::Spades => 'S',
            };
            let ascii_rank = match rank {
                Rank::Two => "2",
                Rank::Three => "3",
                Rank::Four => "4",
                Rank::Five => "5",
                Rank::Six => "6",
                Rank::Seven => "7",
                Rank::Eight => "8",
                Rank::Nine => "9",
                Rank::Ten => "10",
                Rank::Jack => "J",
                Rank::Queen => "Q",
                Rank::King => "K",
                Rank::Ace => "A",
            };
            faces.push(format!("{ascii_rank}{ascii_suit}"));
        }
    }
    faces
}

/// A card face in `line`, unicode or ASCII. ASCII faces need word
/// boundaries, so the `AS` inside `CreateSession` does not count — the
/// same rule the scrubber applies.
fn contains_card_face(line: &str) -> bool {
    for face in all_card_faces() {
        if face.chars().any(|c| matches!(c, '♣' | '♦' | '♥' | '♠')) {
            if line.contains(&face) {
                return true;
            }
        } else {
            // ASCII: check each occurrence for word boundaries.
            let mut start = 0;
            while let Some(found) = line[start..].find(&face) {
                let at = start + found;
                let before_ok = at == 0 || !line.as_bytes()[at - 1].is_ascii_alphanumeric();
                let after = at + face.len();
                let after_ok =
                    after >= line.len() || !line.as_bytes()[after].is_ascii_alphanumeric();
                if before_ok && after_ok {
                    return true;
                }
                start = at + 1;
            }
        }
    }
    false
}

/// An invite code in `line`: the hyphenated `XXXX-XXXX` share form, or
/// the bare eight-character Crockford form containing a digit.
fn contains_invite_code(line: &str) -> bool {
    fn is_crockford(byte: u8) -> bool {
        matches!(byte,
            b'0'..=b'9' | b'A'..=b'H' | b'J' | b'K' | b'M' | b'N'
            | b'P'..=b'T' | b'V'..=b'Z' | b'a'..=b'h' | b'j' | b'k' | b'm' | b'n'
            | b'p'..=b't' | b'v'..=b'z')
    }
    let bytes = line.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !bytes[index].is_ascii_alphanumeric() && bytes[index] != b'-' {
            index += 1;
            continue;
        }
        let start = index;
        while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'-')
        {
            index += 1;
        }
        let token = &bytes[start..index];
        let code = if token.len() == 9 && token[4] == b'-' {
            token[..4].iter().all(|b| is_crockford(*b))
                && token[5..].iter().all(|b| is_crockford(*b))
        } else if token.len() == 8 {
            token.iter().all(|b| is_crockford(*b)) && token.iter().any(u8::is_ascii_digit)
        } else {
            false
        };
        if code {
            return true;
        }
    }
    false
}

/// A bearer token or JWT in `line`. A redacted `Bearer [redacted]` is
/// fine; any other token after `Bearer ` is a leak.
fn contains_token(line: &str) -> bool {
    if line.contains("eyJ") {
        return true;
    }
    let mut start = 0;
    while let Some(found) = line[start..].find("Bearer ") {
        let at = start + found + "Bearer ".len();
        let rest = &line[at..];
        let token: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
        if !token.is_empty() && token != "[redacted]" {
            return true;
        }
        start = at;
    }
    false
}

/// Play one full mini-game hand from a fixed seed and return the two
/// revealed cards: real dealt cards from a real shuffle, not fixtures.
fn play_hand(seed: u64) -> (Card, Card) {
    const MODULE: TestGame = TestGame;
    let mut entropy = DeterministicEntropy::new(seed);
    let flow = GameFlow::new(Config, [0; MAX_SEATS]);
    let stacks: BTreeMap<Seat, u64> = (1..=2).map(|n| (Seat(n), 100)).collect();
    let started = flow
        .apply(
            &MODULE,
            A::StartHand {
                seat_count: 2,
                starting_stacks: stacks,
            },
            &mut entropy,
        )
        .expect("StartHand");
    assert_eq!(started.state.phase(), FlowPhase::Dealing);
    let dealt = started
        .state
        .apply(&MODULE, A::Deal, &mut entropy)
        .expect("Deal");
    assert_eq!(dealt.state.phase(), FlowPhase::Playing);
    assert!(dealt.audit.is_some(), "a deal returns its audit record");
    let mut current = dealt.state;
    let mut events = dealt.events;
    for seat in [Seat(1), Seat(2)] {
        let outcome = current
            .apply(
                &MODULE,
                A::Game {
                    seat,
                    action: dekki_table::testgame::Action::Reveal,
                },
                &mut entropy,
            )
            .unwrap_or_else(|e| panic!("Reveal by {seat:?}: {e}"));
        events.extend(outcome.events);
        current = outcome.state;
    }
    let hand = current.hand().expect("a hand is pinned");
    let game_state = hand.game_state().expect("the hand is dealt");
    assert!(MODULE.is_complete(game_state));
    // The reveal events carry the cards the way a careless logger would
    // print them: scrub them and prove nothing survives.
    let debug = format!("{events:?}");
    assert!(
        events
            .iter()
            .any(|event| format!("{event:?}").contains('♠')),
        "the hand events carry real cards: {debug}"
    );
    let scrubbed = scrub_text(&debug);
    assert!(
        !contains_card_face(&scrubbed),
        "scrubbed hand events still carry a card: {scrubbed}"
    );
    let won = winner(game_state).expect("both cards are revealed");
    let settled = current
        .apply(&MODULE, A::Settle { winner: won }, &mut entropy)
        .expect("Settle");
    assert_eq!(settled.state.phase(), FlowPhase::Settled);
    let shown = game_state.shown;
    (
        shown[0].expect("seat 1 revealed"),
        shown[1].expect("seat 2 revealed"),
    )
}

#[tokio::test]
async fn emitted_logs_and_crash_payloads_carry_no_cards_or_codes() {
    // The detectors themselves must fire on the raw shapes, or the
    // grep below would be vacuous.
    assert!(contains_card_face("hole cards A♠ K♦"));
    assert!(contains_card_face("played QS and 10H"));
    assert!(!contains_card_face("Friday game"));
    assert!(!contains_card_face("CreateSession ok"));
    assert!(contains_invite_code("join with 011Z-2ABY"));
    assert!(contains_invite_code("bare 011Z2ABY here"));
    assert!(!contains_invite_code("DARKNESS falls"));
    assert!(contains_token("Authorization: Bearer hunter2"));
    assert!(!contains_token("Authorization: Bearer [redacted]"));

    let capture = capture_logs();

    // The lobby flow: create, select Hold'em, seat, ready, and a
    // refused hand start (one member cannot start a hand). The fresh
    // session is version 1: the mint commit lands with the create.
    let app = router();
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &CreateSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
            title: "Friday game".to_owned(),
            display_name: "Owner".to_owned(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;

    let (status, _) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &apply(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174001",
            1,
            apply_command_request::Command::SelectGame(GameRules {
                game: Game::TexasHoldEm as i32,
                rules_version: "1".to_owned(),
                settings: None,
            }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    for (request_id, version, command) in [
        (
            "123e4567-e89b-12d3-a456-426614174002",
            2,
            apply_command_request::Command::SetSeat(dekki_proto::v1::SeatChange {
                member_id: "1".to_owned(),
                seat_number: Some(2),
            }),
        ),
        (
            "123e4567-e89b-12d3-a456-426614174003",
            3,
            apply_command_request::Command::SetReady(dekki_proto::v1::SetReady { ready: true }),
        ),
        (
            "123e4567-e89b-12d3-a456-426614174004",
            4,
            apply_command_request::Command::StartHand(dekki_proto::v1::Empty {}),
        ),
    ] {
        let (status, _) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
            app.clone(),
            "/dekki.card.v1.CardTableService/ApplyCommand",
            Some(OWNER),
            &apply(&session_id, request_id, version, command),
        )
        .await;
        if request_id.ends_with("004") {
            // One member cannot start a hand — refused, but logged.
            assert_ne!(status, StatusCode::OK);
        } else {
            assert_eq!(status, StatusCode::OK, "{request_id}");
        }
    }

    // A report whose free-text detail carries cards, a code, a bearer
    // token and a JWT. The log line must carry none of them raw.
    let detail = "He kept showing A♠ K♦ 10♥ and said the code is 011Z-2ABY, \
        auth Bearer hunter2token, jwt eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";
    let (status, _) = proto::<ReportNameRequest, ReportNameResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ReportName",
        Some(OWNER),
        &ReportNameRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174005".to_owned(),
            session_id: session_id.clone(),
            reported_member_id: "1".to_owned(),
            reason: ReportReason::OffensiveName as i32,
            detail: detail.to_owned(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // Unauthenticated and bad-token calls: the token must not reach a log.
    let (status, _) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/GetSession",
        None,
        "application/proto",
        GetSessionRequest {
            session_id: session_id.clone(),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/GetSession",
        Some("not-a-real-token"),
        "application/proto",
        GetSessionRequest {
            session_id: session_id.clone(),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    // A real hand, and a synthetic crash payload built from its real
    // dealt cards: the shapes a client crash report would carry.
    let (card_one, card_two) = play_hand(7);
    let crash_payload = format!(
        "error at table {session_id}: seat 1 showed {card_one}, seat 2 showed {card_two}; \
         invite 011Z-2ABY; Authorization: Bearer hunter2token"
    );
    let scrubbed = scrub_text(&crash_payload);
    assert!(
        !contains_card_face(&scrubbed),
        "scrubbed payload: {scrubbed}"
    );
    assert!(
        !contains_invite_code(&scrubbed),
        "scrubbed payload: {scrubbed}"
    );
    assert!(!contains_token(&scrubbed), "scrubbed payload: {scrubbed}");

    // Grep every emitted line. The report line must exist (so the
    // scrubbed detail is actually exercised) and must carry the
    // redaction markers instead of the raw shapes.
    let lines = capture.lines();
    assert!(
        lines
            .iter()
            .any(|line| line.contains("\"event\":\"report_filed\"")),
        "no report line captured: {lines:?}"
    );
    assert!(
        lines.iter().any(|line| line.contains("\"event\":\"rpc\"")),
        "no rpc lines captured: {lines:?}"
    );
    for line in &lines {
        assert!(!contains_card_face(line), "card face in log line: {line}");
        assert!(
            !contains_invite_code(line),
            "invite code in log line: {line}"
        );
        assert!(!contains_token(line), "token in log line: {line}");
        assert!(
            !line.contains(&card_one.to_string()),
            "dealt card {card_one} in log line: {line}"
        );
        assert!(
            !line.contains(&card_two.to_string()),
            "dealt card {card_two} in log line: {line}"
        );
        assert!(!line.contains("011Z"), "invite code in log line: {line}");
        assert!(!line.contains("hunter2token"), "token in log line: {line}");
        assert!(!line.contains("eyJhbGciOi"), "JWT in log line: {line}");
    }
    // The raw session ID is the table ID, and table IDs appear only
    // as truncated hashes: no captured line may carry it raw.
    for line in &lines {
        assert!(
            !line.contains(&session_id),
            "raw session id in log line: {line}"
        );
    }
    let report_line = lines
        .iter()
        .find(|line| line.contains("\"event\":\"report_filed\""))
        .expect("report line");
    let report: Value = serde_json::from_str(report_line).expect("report line is JSON");
    assert!(
        report.get("session_id").is_none(),
        "report line carries a raw session id: {report_line}"
    );
    let table_hash = report["table"].as_str().expect("table hash is a string");
    assert_eq!(
        table_hash.len(),
        12,
        "table hash is truncated: {table_hash}"
    );
    assert_ne!(table_hash, session_id, "table hash is the raw id");
    let logged_detail = report["detail"].as_str().expect("detail is a string");
    assert!(
        logged_detail.contains("[redacted-card]"),
        "detail was not scrubbed: {logged_detail}"
    );
    assert!(logged_detail.contains("[redacted-invite-code]"));
    assert!(logged_detail.contains("Bearer [redacted]"));
    assert!(logged_detail.contains("[redacted-jwt]"));
}
