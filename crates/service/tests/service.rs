//! End-to-end HTTP tests for the table service: Connect unary calls over
//! the real router with the test verifier and the memory store.

use axum::{
    Router,
    body::Body,
    http::{HeaderValue, Request, StatusCode, header::CONTENT_TYPE},
};
use dekki_auth::{Principal, PrincipalKind, TestVerifier};
use dekki_proto::{
    prost::Message,
    v1::{
        ApplyCommandRequest, ApplyCommandResponse, CreateSessionRequest, CreateSessionResponse,
        ErrorInfo, ErrorReason, EventView, Game, GameRules, GetSessionRequest, GetSessionResponse,
        JoinSessionRequest, JoinSessionResponse, ReadEventsRequest, ReadEventsResponse,
        ReportNameRequest, ReportNameResponse, ReportReason, ResolveInviteRequest,
        ResolveInviteResponse, apply_command_request, event_view,
    },
};
use dekki_service::{
    Service,
    http::{catalog_router, health_router, service_router},
    machine::{SessionState, TableCommand, TableEvent, TableMachine},
};
use dekki_store::{IndexOp, IndexPage, MemoryStore, Page, Store, StoreError, TableId};
use dekki_table::command::{
    Commit, Context, Head, PayloadDigest, Receipt, ReceiptKey, Request as CommandRequest, RequestId,
};
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;

const ORIGIN: &str = "http://localhost:8081";
const OWNER: &str = "test:owner";
const GUEST: &str = "test:guest";

fn router() -> Router {
    let service = Service::new(MemoryStore::default(), TestVerifier);
    catalog_router(HeaderValue::from_static(ORIGIN))
        .merge(service_router(
            service.clone(),
            HeaderValue::from_static(ORIGIN),
        ))
        .merge(health_router(service))
}

/// A memory store with an injectable counter read for readiness tests.
struct ProbeStore<F>(MemoryStore<SessionState, TableEvent, Principal>, F);

impl<F: Fn() -> Result<u32, StoreError>> Store<SessionState, TableEvent, Principal>
    for ProbeStore<F>
{
    fn create(&self, table: &TableId, head: Head<SessionState>) -> Result<(), StoreError> {
        self.0.create(table, head)
    }

    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<SessionState>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.0.create_indexed(table, head, ops)
    }

    fn head(&self, table: &TableId) -> Result<Head<SessionState>, StoreError> {
        self.0.head(table)
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<Principal>,
    ) -> Result<Option<Receipt<Principal>>, StoreError> {
        self.0.receipt(table, key)
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<SessionState, TableEvent, Principal>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.0.commit_indexed(table, read_version, commit, ops)
    }

    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        self.0.index_owner(index, key)
    }

    fn count(&self, _counter: &str, _window: u64) -> Result<u32, StoreError> {
        self.1()
    }

    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.entry(index, key)
    }

    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.0.put_entry(index, key, value)
    }

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        self.0.delete_entry(index, key)
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        self.0.list_entries(index, prefix, after, limit)
    }

    fn events_after(
        &self,
        table: &TableId,
        after: u64,
        limit: u32,
    ) -> Result<Page<TableEvent>, StoreError> {
        self.0.events_after(table, after, limit)
    }
}

fn failing_router() -> Router {
    let store = ProbeStore(MemoryStore::default(), || {
        Err(StoreError::Unavailable("injected probe failure".to_owned()))
    });
    let service = Service::new(store, TestVerifier);
    catalog_router(HeaderValue::from_static(ORIGIN))
        .merge(service_router(
            service.clone(),
            HeaderValue::from_static(ORIGIN),
        ))
        .merge(health_router(service))
}

/// A store that shares one memory store with the test, so the test can
/// join guests straight through the machine (there is no Join wire
/// command yet — invites are the open #73 remainder) and then drive
/// the hand over HTTP.
#[derive(Clone)]
struct SharedStore(Arc<MemoryStore<SessionState, TableEvent, Principal>>);

impl Store<SessionState, TableEvent, Principal> for SharedStore {
    fn create(&self, table: &TableId, head: Head<SessionState>) -> Result<(), StoreError> {
        self.0.create(table, head)
    }

    fn create_indexed(
        &self,
        table: &TableId,
        head: Head<SessionState>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.0.create_indexed(table, head, ops)
    }

    fn head(&self, table: &TableId) -> Result<Head<SessionState>, StoreError> {
        self.0.head(table)
    }

    fn receipt(
        &self,
        table: &TableId,
        key: &ReceiptKey<Principal>,
    ) -> Result<Option<Receipt<Principal>>, StoreError> {
        self.0.receipt(table, key)
    }

    fn commit_indexed(
        &self,
        table: &TableId,
        read_version: u64,
        commit: &Commit<SessionState, TableEvent, Principal>,
        ops: &[IndexOp],
    ) -> Result<(), StoreError> {
        self.0.commit_indexed(table, read_version, commit, ops)
    }

    fn index_owner(&self, index: &str, key: &str) -> Result<Option<TableId>, StoreError> {
        self.0.index_owner(index, key)
    }

    fn count(&self, counter: &str, window: u64) -> Result<u32, StoreError> {
        self.0.count(counter, window)
    }

    fn entry(&self, index: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        self.0.entry(index, key)
    }

    fn put_entry(&self, index: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        self.0.put_entry(index, key, value)
    }

    fn delete_entry(&self, index: &str, key: &str) -> Result<(), StoreError> {
        self.0.delete_entry(index, key)
    }

    fn list_entries(
        &self,
        index: &str,
        prefix: &str,
        after: Option<&str>,
        limit: u32,
    ) -> Result<IndexPage, StoreError> {
        self.0.list_entries(index, prefix, after, limit)
    }

    fn events_after(
        &self,
        table: &TableId,
        after: u64,
        limit: u32,
    ) -> Result<Page<TableEvent>, StoreError> {
        self.0.events_after(table, after, limit)
    }
}

fn shared_router(store: SharedStore) -> Router {
    let service = Service::new(store, TestVerifier);
    catalog_router(HeaderValue::from_static(ORIGIN))
        .merge(service_router(
            service.clone(),
            HeaderValue::from_static(ORIGIN),
        ))
        .merge(health_router(service))
}

/// Join a principal straight through the store-backed machine, as the
/// service-level tests do.
fn join_principal(
    store: &MemoryStore<SessionState, TableEvent, Principal>,
    table: &TableId,
    who: Principal,
    display_name: &str,
    request_number: u128,
) {
    let head = store.head(table).expect("the table exists");
    let request = CommandRequest {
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
    let outcome = dekki_store::execute(
        store,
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
        matches!(outcome, dekki_store::Outcome::Committed(_)),
        "join commits: {outcome:?}"
    );
}

/// Join a guest straight through the store-backed machine, as the
/// service-level tests do.
fn join_guest(
    store: &MemoryStore<SessionState, TableEvent, Principal>,
    table: &TableId,
    subject: &str,
    display_name: &str,
    request_number: u128,
) {
    join_principal(
        store,
        table,
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: subject.to_owned(),
            kind: PrincipalKind::Account {
                provider: "test".to_owned(),
            },
        },
        display_name,
        request_number,
    );
}

/// Apply one wire command over HTTP and decode the response.
async fn apply(
    app: Router,
    token: &str,
    request: &ApplyCommandRequest,
) -> (StatusCode, ApplyCommandResponse) {
    proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app,
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(token),
        request,
    )
    .await
}

fn apply_request(
    session_id: &str,
    request_id: &str,
    version: u64,
    turn_token: u64,
    command: apply_command_request::Command,
) -> ApplyCommandRequest {
    ApplyCommandRequest {
        session_id: session_id.to_owned(),
        request_id: request_id.to_owned(),
        expected_state_version: version,
        authority_epoch: 0,
        expected_turn_token: turn_token,
        command: Some(command),
    }
}

/// The bearer token for a member ID: 1 is the owner, 2–4 the guests.
fn token_for(member_id: &str) -> &'static str {
    match member_id {
        "1" => OWNER,
        "2" => GUEST,
        "3" => "test:third",
        "4" => "test:fourth",
        _ => panic!("unknown member ID {member_id}"),
    }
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

fn create_request(request_id: &str) -> CreateSessionRequest {
    CreateSessionRequest {
        request_id: request_id.to_owned(),
        title: "Friday game".to_owned(),
        display_name: "Owner".to_owned(),
    }
}

async fn get(router: Router, path: &str) -> (StatusCode, Vec<u8>) {
    let request = Request::builder()
        .method("GET")
        .uri(path)
        .body(Body::empty())
        .expect("request builds");
    let response = router.oneshot(request).await.expect("router responds");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads")
        .to_vec();
    (status, bytes)
}

#[tokio::test]
async fn create_get_select_read_round_trip() {
    let app = router();
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = created.session.expect("create returns a session");
    assert_eq!(session.title, "Friday game");
    assert_eq!(session.owner_member_id, "1");
    assert_eq!(session.viewer_member_id, "1");
    // The projection carries the current leader (#570): the owner
    // leads a fresh table.
    assert_eq!(session.leader_member_id.as_deref(), Some("1"));
    assert_eq!(session.state_version, 1);
    let session_id = session.session_id.clone();

    // Retrying the same create returns the same session.
    let (_, retried) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    assert_eq!(
        retried.session.expect("retry returns a session").session_id,
        session_id
    );

    // A non-member cannot read the session.
    let (status, _) = proto::<GetSessionRequest, GetSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/GetSession",
        Some(GUEST),
        &GetSessionRequest {
            session_id: session_id.clone(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // The owner selects Hold'em.
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
            expected_state_version: 1,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SelectGame(GameRules {
                game: Game::TexasHoldEm as i32,
                rules_version: "1".to_owned(),
                settings: None,
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applied.committed_state_version, 2);
    let session = applied.session.expect("apply returns a session");
    assert_eq!(session.state_version, 2);
    assert!(session.selected_rules.is_some());

    // Replaying the same apply returns the original receipt, no new version.
    let (status, replayed) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
            expected_state_version: 1,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SelectGame(GameRules {
                game: Game::TexasHoldEm as i32,
                rules_version: "1".to_owned(),
                settings: None,
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replayed.committed_state_version, 2);

    // A stale expected version is refused with ABORTED.
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        "application/proto",
        ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174002".to_owned(),
            expected_state_version: 0,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::RotateInvite(
                dekki_proto::v1::Empty {},
            )),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "aborted");

    // Read the events back; the page reaches the head.
    let (status, events) = proto::<ReadEventsRequest, ReadEventsResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ReadEvents",
        Some(OWNER),
        &ReadEventsRequest {
            session_id: session_id.clone(),
            after_cursor: 0,
            limit: 100,
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(events.events.len(), 2);
    assert!(!events.has_more);
    assert!(events.head_view.is_some());
}

#[tokio::test]
async fn seat_and_ready_round_trip() {
    use dekki_proto::v1::{SeatChange, SetReady};

    let app = router();
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;

    // The owner selects Hold'em: seat one holds the owner, ten seats total.
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
            expected_state_version: 1,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SelectGame(GameRules {
                game: Game::TexasHoldEm as i32,
                rules_version: "1".to_owned(),
                settings: None,
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = applied.session.expect("apply returns a session");
    assert_eq!(session.members.len(), 1);
    assert_eq!(session.members[0].seat_number, Some(1));
    assert!(!session.members[0].ready);

    // The leader moves themselves to seat two.
    let seat_request = ApplyCommandRequest {
        session_id: session_id.clone(),
        request_id: "123e4567-e89b-12d3-a456-426614174002".to_owned(),
        expected_state_version: 2,
        authority_epoch: 0,
        expected_turn_token: 0,
        command: Some(apply_command_request::Command::SetSeat(SeatChange {
            member_id: "1".to_owned(),
            seat_number: Some(2),
        })),
    };
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &seat_request,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applied.committed_state_version, 3);
    let session = applied.session.expect("apply returns a session");
    assert_eq!(session.members[0].seat_number, Some(2));

    // Replaying the same seat change returns the original receipt.
    let (status, replayed) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &seat_request,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replayed.committed_state_version, 3);

    // The owner marks themselves ready.
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174003".to_owned(),
            expected_state_version: 3,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetReady(SetReady {
                ready: true,
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applied.committed_state_version, 4);
    let session = applied.session.expect("apply returns a session");
    assert!(session.members[0].ready);

    // A non-numeric member ID is malformed.
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        "application/proto",
        ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174004".to_owned(),
            expected_state_version: 4,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetSeat(SeatChange {
                member_id: "owner".to_owned(),
                seat_number: Some(2),
            })),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "invalid_argument");

    // Seat eleven does not exist on a ten-seat Hold'em map.
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        "application/proto",
        ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174005".to_owned(),
            expected_state_version: 4,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetSeat(SeatChange {
                member_id: "1".to_owned(),
                seat_number: Some(11),
            })),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "invalid_argument");

    // A non-member cannot move seats.
    let (status, _) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(GUEST),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174006".to_owned(),
            expected_state_version: 4,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetSeat(SeatChange {
                member_id: "1".to_owned(),
                seat_number: Some(3),
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // GetSession shows the seat and the ready flag.
    let (status, fetched) = proto::<GetSessionRequest, GetSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/GetSession",
        Some(OWNER),
        &GetSessionRequest {
            session_id: session_id.clone(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = fetched.session.expect("get returns a session");
    assert_eq!(session.members[0].seat_number, Some(2));
    assert!(session.members[0].ready);
}

#[tokio::test]
async fn select_game_max_seats_narrows_the_seat_map() {
    use dekki_proto::v1::{HoldEmRules, SeatChange, game_rules::Settings};

    let app = router();
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174100"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;

    // The owner selects Hold'em with a 6-seat table: seat one holds the
    // owner, six seats total.
    let rules = GameRules {
        game: Game::TexasHoldEm as i32,
        rules_version: "1".to_owned(),
        settings: Some(Settings::HoldEm(HoldEmRules {
            small_blind: 10,
            big_blind: 20,
            starting_stack: 1000,
            max_seats: 6,
        })),
    };
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174101".to_owned(),
            expected_state_version: 1,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SelectGame(rules)),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = applied.session.expect("apply returns a session");
    assert_eq!(session.members[0].seat_number, Some(1));

    // Seat six exists on a six-seat map.
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174102".to_owned(),
            expected_state_version: 2,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetSeat(SeatChange {
                member_id: "1".to_owned(),
                seat_number: Some(6),
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = applied.session.expect("apply returns a session");
    assert_eq!(session.members[0].seat_number, Some(6));

    // Seat seven does not exist on a six-seat map.
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        "application/proto",
        ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174103".to_owned(),
            expected_state_version: 3,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetSeat(SeatChange {
                member_id: "1".to_owned(),
                seat_number: Some(7),
            })),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "invalid_argument");

    // An unsupported seat count (8 is not 6, 9 or 10) refuses the
    // selection itself. Re-selecting on this table cannot show that:
    // the lifecycle refuses a second SelectGame while Hold'em is
    // already selected, so the refusal is checked on a fresh table.
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174105"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let fresh_session_id = created
        .session
        .expect("create returns a session")
        .session_id;
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        "application/proto",
        ApplyCommandRequest {
            session_id: fresh_session_id,
            request_id: "123e4567-e89b-12d3-a456-426614174106".to_owned(),
            expected_state_version: 1,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SelectGame(GameRules {
                game: Game::TexasHoldEm as i32,
                rules_version: "1".to_owned(),
                settings: Some(Settings::HoldEm(HoldEmRules {
                    small_blind: 10,
                    big_blind: 20,
                    starting_stack: 1000,
                    max_seats: 8,
                })),
            })),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "invalid_argument");
}

#[tokio::test]
async fn missing_credentials_are_unauthenticated() {
    let app = router();
    let (status, body) = call(
        app,
        "/dekki.card.v1.CardTableService/CreateSession",
        None,
        "application/proto",
        create_request("123e4567-e89b-12d3-a456-426614174000").encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "unauthenticated");
}

#[tokio::test]
async fn json_round_trip_and_health() {
    let app = router();
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        "application/json",
        serde_json::to_vec(&serde_json::json!({
            "requestId": "123e4567-e89b-12d3-a456-426614174000",
            "title": "JSON table",
            "displayName": "Owner",
        }))
        .expect("json encodes"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let response: Value = serde_json::from_slice(&body).expect("response is JSON");
    assert_eq!(response["session"]["title"], "JSON table");

    let health = Request::builder()
        .method("GET")
        .uri("/health")
        .body(Body::empty())
        .expect("request builds");
    let response = app.clone().oneshot(health).await.expect("router responds");
    assert_eq!(response.status(), StatusCode::OK);
    let ready = Request::builder()
        .method("GET")
        .uri("/healthz")
        .body(Body::empty())
        .expect("request builds");
    let response = app.oneshot(ready).await.expect("router responds");
    assert_eq!(response.status(), StatusCode::OK);
}

/// ResolveInvite answers a real failure for an unknown code (#73):
/// the route is live, and a code that resolves nowhere is inactive
/// (400 `failed_precondition` / `INVITE_INACTIVE`), not unimplemented.
#[tokio::test]
async fn resolve_invite_answers_inactive_for_unknown_codes() {
    use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};

    let app = router();
    let (status, body) = call(
        app,
        "/dekki.card.v1.CardTableService/ResolveInvite",
        Some(OWNER),
        "application/proto",
        dekki_proto::v1::ResolveInviteRequest {
            join_code: "ABCD-EFGH".to_owned(),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "failed_precondition");
    // The reason rides in the single ErrorInfo detail.
    let details = error["details"].as_array().expect("details array");
    assert_eq!(details.len(), 1, "one ErrorInfo detail");
    let value = details[0]["value"].as_str().expect("detail value");
    let bytes = STANDARD_NO_PAD.decode(value).expect("detail is base64");
    let info = ErrorInfo::decode(bytes.as_slice()).expect("detail decodes");
    assert_eq!(info.reason, ErrorReason::InviteInactive as i32);
}

/// A raw call with an `X-Forwarded-For` header, so join tests can
/// pin the per-client-IP guess buckets (#73).
async fn call_with_ip(
    router: Router,
    path: &str,
    token: Option<&str>,
    content_type: &str,
    body: Vec<u8>,
    forwarded_for: &str,
) -> (StatusCode, Vec<u8>) {
    let mut request = Request::builder()
        .method("POST")
        .uri(path)
        .header(CONTENT_TYPE, content_type)
        .header("connect-protocol-version", "1")
        .header("x-forwarded-for", forwarded_for)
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

/// A proto call with an `X-Forwarded-For` header, so join tests can
/// pin the per-client-IP guess buckets (#73).
async fn proto_with_ip<Req: Message, Resp: Message + Default>(
    router: Router,
    path: &str,
    token: Option<&str>,
    forwarded_for: &str,
    request: &Req,
) -> (StatusCode, Resp) {
    let (status, bytes) = call_with_ip(
        router,
        path,
        token,
        "application/proto",
        request.encode_to_vec(),
        forwarded_for,
    )
    .await;
    (status, Resp::decode(bytes.as_slice()).unwrap_or_default())
}

/// The invite round trip over HTTP (#73): create mints a code, any
/// authenticated caller resolves it, a guest joins with it, and the
/// owner — only the owner — reads the code back.
#[tokio::test]
async fn invite_create_resolve_join_round_trip() {
    let app = router();
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session = created.session.expect("create returns a session");
    let session_id = session.session_id.clone();
    let code = session.join_code.expect("the owner sees the code");

    // Any authenticated caller resolves the code to the title.
    let (status, resolved) = proto::<ResolveInviteRequest, ResolveInviteResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ResolveInvite",
        Some(GUEST),
        &ResolveInviteRequest {
            join_code: code.clone(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(resolved.title, "Friday game");
    assert_eq!(resolved.authority, 1, "cloud authority");

    // The guest joins with the code.
    let join = JoinSessionRequest {
        request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
        join_code: code.clone(),
        display_name: "Guest".to_owned(),
    };
    let (status, joined) = proto::<JoinSessionRequest, JoinSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        Some(GUEST),
        &join,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let view = joined.session.expect("join returns a session");
    assert_eq!(view.session_id, session_id);
    assert_eq!(view.members.len(), 2);
    assert_eq!(view.join_code, None, "a member never sees the code");
    // A non-owner viewer sees the projected leader (#570), not
    // themselves: the owner leads while connected.
    assert_eq!(
        view.leader_member_id.as_deref(),
        Some(view.owner_member_id.as_str())
    );
    assert_ne!(
        view.leader_member_id.as_deref(),
        Some(view.viewer_member_id.as_str())
    );

    // Retrying the join replays: same session, no duplicate member.
    let (status, replayed) = proto::<JoinSessionRequest, JoinSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        Some(GUEST),
        &join,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let view = replayed.session.expect("a retry returns a session");
    assert_eq!(view.members.len(), 2);

    // The owner reads the code back; the guest does not.
    let (status, fetched) = proto::<GetSessionRequest, GetSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/GetSession",
        Some(OWNER),
        &GetSessionRequest {
            session_id: session_id.clone(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        fetched.session.expect("view").join_code.as_deref(),
        Some(code.as_str())
    );
    let (status, fetched) = proto::<GetSessionRequest, GetSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/GetSession",
        Some(GUEST),
        &GetSessionRequest { session_id },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(fetched.session.expect("view").join_code, None);

    // Joining without a credential is 401, and a wrong code is 400.
    let (status, _) = proto::<JoinSessionRequest, JoinSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        None,
        &JoinSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174002".to_owned(),
            join_code: code.clone(),
            display_name: "Guest".to_owned(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        Some(GUEST),
        "application/proto",
        JoinSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174003".to_owned(),
            join_code: "ABCD-EFGH".to_owned(),
            display_name: "Guest".to_owned(),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "failed_precondition");
}

/// Unknown-code guesses over HTTP rate-limit per code (#73): ten bad
/// guesses from one IP answer 400, the eleventh 429 — and the code
/// lockout does not block a different, live code from the same IP.
#[tokio::test]
async fn join_session_rate_limits_unknown_guesses_over_http() {
    let app = router();
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let code = created
        .session
        .expect("create returns a session")
        .join_code
        .expect("the owner sees the code");

    for n in 0..10u32 {
        let (status, _) = proto_with_ip::<JoinSessionRequest, JoinSessionResponse>(
            app.clone(),
            "/dekki.card.v1.CardTableService/JoinSession",
            Some(GUEST),
            "203.0.113.7",
            &JoinSessionRequest {
                request_id: format!("123e4567-e89b-12d3-a456-{n:012}"),
                join_code: "ABCD-EFGH".to_owned(),
                display_name: "Guest".to_owned(),
            },
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "guess {n} is inactive");
    }
    let (status, body) = call_with_ip(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        Some(GUEST),
        "application/proto",
        JoinSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-000000000010".to_owned(),
            join_code: "ABCD-EFGH".to_owned(),
            display_name: "Guest".to_owned(),
        }
        .encode_to_vec(),
        "203.0.113.7",
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "resource_exhausted");

    // The live code still admits from the same IP: the lockout is per
    // code, and this IP is nowhere near its fifty-guess limit.
    let (status, _) = proto_with_ip::<JoinSessionRequest, JoinSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        Some(GUEST),
        "203.0.113.7",
        &JoinSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-000000000011".to_owned(),
            join_code: code,
            display_name: "Guest".to_owned(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

/// The IP bucket keys on the last `X-Forwarded-For` entry (#73,
/// security.md F-02): Cloud Run appends the connecting IP, so a
/// client can only prepend entries. Fifty bad guesses from one
/// trailing IP lock that IP even when the leading entry changes, and
/// a different trailing IP is unaffected.
#[tokio::test]
async fn join_session_uses_the_last_forwarded_ip() {
    let app = router();
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let code = created
        .session
        .expect("create returns a session")
        .join_code
        .expect("the owner sees the code");

    // Fifty bad guesses, each with a fresh code so only the IP bucket
    // accumulates, all from the trailing IP 203.0.113.7 behind a
    // varying leading entry.
    for n in 0..50u32 {
        let (status, _) = proto_with_ip::<JoinSessionRequest, JoinSessionResponse>(
            app.clone(),
            "/dekki.card.v1.CardTableService/JoinSession",
            Some(GUEST),
            "198.51.100.1, 203.0.113.7",
            &JoinSessionRequest {
                request_id: format!("123e4567-e89b-12d3-a456-{n:012}"),
                join_code: format!("AAAA-{n:04}"),
                display_name: "Guest".to_owned(),
            },
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "guess {n} is inactive");
    }
    // The fifty-first bad guess starts the lockout for 203.0.113.7.
    let (status, _) = proto_with_ip::<JoinSessionRequest, JoinSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        Some(GUEST),
        "198.51.100.1, 203.0.113.7",
        &JoinSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-000000000050".to_owned(),
            join_code: "AAAA-0050".to_owned(),
            display_name: "Guest".to_owned(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);

    // The live code is refused from the same trailing IP even with a
    // different leading entry: the bucket followed the last entry.
    let (status, _) = proto_with_ip::<JoinSessionRequest, JoinSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        Some(GUEST),
        "198.51.100.9, 203.0.113.7",
        &JoinSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-000000000051".to_owned(),
            join_code: code.clone(),
            display_name: "Guest".to_owned(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);

    // A different trailing IP is unaffected.
    let (status, _) = proto_with_ip::<JoinSessionRequest, JoinSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/JoinSession",
        Some(GUEST),
        "198.51.100.9, 203.0.113.8",
        &JoinSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-000000000052".to_owned(),
            join_code: code,
            display_name: "Guest".to_owned(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}

/// The Connect error envelope carries one `ErrorInfo` detail naming the
/// method, for both the catalog fixture and the service routes. Regression
/// test for #214: generalizing `error` to an optional detail dropped the
/// catalog detail, which the Connect interop check asserts on.
#[tokio::test]
async fn malformed_requests_carry_error_info() {
    use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};

    fn error_info(body: &[u8]) -> ErrorInfo {
        let error: Value = serde_json::from_slice(body).expect("error is JSON");
        let details = error["details"].as_array().expect("details array");
        assert_eq!(details.len(), 1, "one ErrorInfo detail");
        assert_eq!(details[0]["type"], "dekki.card.v1.ErrorInfo");
        let value = details[0]["value"].as_str().expect("detail value");
        let bytes = STANDARD_NO_PAD.decode(value).expect("detail is base64");
        ErrorInfo::decode(bytes.as_slice()).expect("detail decodes")
    }

    let app = router();
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/GetRuleCatalog",
        None,
        "application/json",
        b"{".to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "invalid_argument");
    let info = error_info(&body);
    assert_eq!(info.domain, "dekki.card.v1");
    assert_eq!(
        info.metadata.get("method").map(String::as_str),
        Some("GetRuleCatalog")
    );

    let (status, body) = call(
        app,
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        "application/json",
        b"{".to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let info = error_info(&body);
    assert_eq!(info.domain, "dekki.card.v1");
    assert_eq!(
        info.metadata.get("method").map(String::as_str),
        Some("CreateSession")
    );
}

/// ReportName over HTTP (#71): a member reports the table title, the retry
/// returns the same report ID, a non-member is refused, and a rejected
/// name at create time carries the invalid-name ErrorInfo.
#[tokio::test]
async fn report_name_round_trip() {
    use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};

    fn error_info(body: &[u8]) -> ErrorInfo {
        let error: Value = serde_json::from_slice(body).expect("error is JSON");
        let details = error["details"].as_array().expect("details array");
        assert_eq!(details.len(), 1, "one ErrorInfo detail");
        let value = details[0]["value"].as_str().expect("detail value");
        let bytes = STANDARD_NO_PAD.decode(value).expect("detail is base64");
        ErrorInfo::decode(bytes.as_slice()).expect("detail decodes")
    }

    let app = router();
    let (_, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;

    let report = ReportNameRequest {
        request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
        session_id: session_id.clone(),
        reported_member_id: String::new(),
        reason: ReportReason::OffensiveName as i32,
        detail: "rude title".to_owned(),
    };
    let (status, filed) = proto::<ReportNameRequest, ReportNameResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ReportName",
        Some(OWNER),
        &report,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(!filed.report_id.is_empty());

    // Retry with the same request ID: same report ID.
    let (status, retried) = proto::<ReportNameRequest, ReportNameResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ReportName",
        Some(OWNER),
        &report,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(retried.report_id, filed.report_id);

    // A non-member cannot report.
    let (status, _) = proto::<ReportNameRequest, ReportNameResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ReportName",
        Some(GUEST),
        &report,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // A rejected name at create time: 400 with the invalid-name reason
    // and the name_kind / name_reason metadata.
    let (status, body) = call(
        app,
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        "application/proto",
        CreateSessionRequest {
            request_id: "123e4567-e89b-12d3-a456-426614174002".to_owned(),
            title: "Friday game".to_owned(),
            display_name: "fuck".to_owned(),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let info = error_info(&body);
    assert_eq!(info.reason, ErrorReason::InvalidName as i32);
    assert_eq!(
        info.metadata.get("name_kind").map(String::as_str),
        Some("display_name")
    );
    assert_eq!(
        info.metadata.get("name_reason").map(String::as_str),
        Some("blocked_word")
    );
}

/// A guest who upgrades to an account keeps their membership and their
/// receipts (#292): `test-guest:guest` and `test:guest` are the same
/// subject under different providers, so one principal. A command filed
/// as a guest replays under the account credential, and a fresh command
/// from the account credential is admitted as the same member.
#[tokio::test]
async fn provider_change_keeps_membership_and_receipts() {
    use dekki_proto::v1::SetReady;

    let store = Arc::new(MemoryStore::default());
    let app = shared_router(SharedStore(store.clone()));
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174040"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;
    let table = TableId(session_id.clone());

    // The guest joins as a guest principal (subject "guest").
    join_principal(
        &store,
        &table,
        Principal {
            issuer: "dekki-test".to_owned(),
            subject: "guest".to_owned(),
            kind: PrincipalKind::Guest,
        },
        "Guest",
        1,
    );

    // Marking ready as the guest commits at version 3.
    let ready = apply_command_request::Command::SetReady(SetReady { ready: true });
    let (status, first) = apply(
        app.clone(),
        "test-guest:guest",
        &apply_request(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174041",
            2,
            0,
            ready.clone(),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first.committed_state_version, 3);

    // The same user, now signed in with an account credential (same
    // subject, provider `test` instead of anonymous), retries the
    // identical request: the original receipt replays, no new version.
    let (status, replayed) = apply(
        app.clone(),
        "test:guest",
        &apply_request(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174041",
            2,
            0,
            ready,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replayed.committed_state_version, 3);

    // A fresh command from the account credential is admitted as the
    // same member.
    let (status, applied) = apply(
        app.clone(),
        "test:guest",
        &apply_request(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174042",
            3,
            0,
            apply_command_request::Command::SetReady(SetReady { ready: false }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applied.committed_state_version, 4);
}

#[tokio::test]
async fn host_chip_commands_round_trip() {
    use dekki_proto::v1::{AdjustKind, AdjustStack, BulkAdjustStack, event_view};

    let app = router();
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;

    // The owner selects Hold'em so the table is between hands.
    let (status, _) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
            expected_state_version: 1,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SelectGame(GameRules {
                game: Game::TexasHoldEm as i32,
                rules_version: "1".to_owned(),
                settings: None,
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);

    // The host grants themselves 500 chips.
    let grant = ApplyCommandRequest {
        session_id: session_id.clone(),
        request_id: "123e4567-e89b-12d3-a456-426614174002".to_owned(),
        expected_state_version: 2,
        authority_epoch: 0,
        expected_turn_token: 0,
        command: Some(apply_command_request::Command::AdjustStack(AdjustStack {
            member_id: "1".to_owned(),
            delta: 500,
            reason: "starting stack".to_owned(),
            kind: AdjustKind::Grant as i32,
        })),
    };
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &grant,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applied.committed_state_version, 3);
    let session = applied.session.expect("apply returns a session");
    assert_eq!(session.members[0].stack, 500);
    // The view mirrors the table's chip limits and issued total (#100).
    assert_eq!(
        session.chip_limits,
        Some(dekki_proto::v1::ChipLimits {
            table_maximum: dekki_ledger::AMOUNT_CEILING,
            ceiling: dekki_ledger::AMOUNT_CEILING,
            issued: 500,
        })
    );

    // Replaying the same grant returns the original receipt.
    let (status, replayed) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &grant,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replayed.committed_state_version, 3);

    // Setting the default stack moves no chips.
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174003".to_owned(),
            expected_state_version: 3,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SetDefaultStack(1_000)),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applied.committed_state_version, 4);
    let session = applied.session.expect("apply returns a session");
    assert_eq!(session.default_stack, 1_000);
    assert_eq!(session.members[0].stack, 500);

    // A bulk adjustment tops the stack up by 100.
    let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174004".to_owned(),
            expected_state_version: 4,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::BulkAdjustStack(
                BulkAdjustStack {
                    adjustments: vec![AdjustStack {
                        member_id: "1".to_owned(),
                        delta: 100,
                        reason: "top up".to_owned(),
                        kind: AdjustKind::Grant as i32,
                    }],
                },
            )),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(applied.committed_state_version, 5);
    let session = applied.session.expect("apply returns a session");
    assert_eq!(session.members[0].stack, 600);

    // ReadEvents carries one chip entry per adjustment, with the session.
    let (status, events) = proto::<ReadEventsRequest, ReadEventsResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ReadEvents",
        Some(OWNER),
        &ReadEventsRequest {
            session_id: session_id.clone(),
            after_cursor: 0,
            limit: 100,
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let chips: Vec<_> = events
        .events
        .iter()
        .filter_map(|view| match &view.event {
            Some(event_view::Event::ChipEntry(entry)) => Some(entry),
            _ => None,
        })
        .collect();
    assert_eq!(chips.len(), 2);
    assert_eq!(chips[0].session_id, session_id);
    assert_eq!(chips[0].member_id, "1");
    assert_eq!(chips[0].delta, 500);
    assert_eq!(chips[0].balance_after, 500);
    assert_eq!(chips[0].reason, "starting stack");
    assert_eq!(chips[1].delta, 100);
    assert_eq!(chips[1].balance_after, 600);

    // An unspecified kind is malformed.
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        "application/proto",
        ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174005".to_owned(),
            expected_state_version: 5,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::AdjustStack(AdjustStack {
                member_id: "1".to_owned(),
                delta: 100,
                reason: "top up".to_owned(),
                kind: AdjustKind::Unspecified as i32,
            })),
        }
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "invalid_argument");

    // A non-member cannot grant chips.
    let (status, _) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(GUEST),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174006".to_owned(),
            expected_state_version: 5,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::AdjustStack(AdjustStack {
                member_id: "1".to_owned(),
                delta: 100,
                reason: "top up".to_owned(),
                kind: AdjustKind::Grant as i32,
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn readiness_answers_from_the_store() {
    let (status, body) = get(router(), "/readyz").await;
    assert_eq!(status, StatusCode::OK);
    let json: Value = serde_json::from_slice(&body).expect("ready body is JSON");
    assert_eq!(json["status"], "ok");

    // The probe fails closed when the store cannot answer.
    let (status, body) = get(failing_router(), "/readyz").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    let json: Value = serde_json::from_slice(&body).expect("not-ready body is JSON");
    assert_eq!(json["status"], "unavailable");

    // Liveness still answers on the failing store: the process is up,
    // only its backend is down.
    let (status, _) = get(failing_router(), "/health").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test(flavor = "current_thread")]
async fn liveness_answers_while_readiness_waits_for_the_store() {
    let (started_tx, started_rx) = tokio::sync::oneshot::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let gate = std::sync::Mutex::new(Some((started_tx, release_rx)));
    let store = ProbeStore(MemoryStore::default(), move || {
        let (started, release) = gate.lock().unwrap().take().unwrap();
        started.send(()).unwrap();
        release
            .recv_timeout(std::time::Duration::from_secs(5))
            .map_err(|error| StoreError::Unavailable(error.to_string()))?;
        Ok(0)
    });
    let app = health_router(Service::new(store, TestVerifier));
    let ready = tokio::spawn(get(app.clone(), "/readyz"));

    started_rx.await.unwrap();
    assert_eq!(get(app, "/healthz").await.0, StatusCode::OK);
    release_tx.send(()).unwrap();
    assert_eq!(ready.await.unwrap().0, StatusCode::OK);
}

#[tokio::test]
async fn read_events_clamps_oversized_limits() {
    let app = router();
    let (_, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174000"),
    )
    .await;
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;

    // The mint, one game selection, plus 501 invite rotations: 503 events.
    let (status, _) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        &ApplyCommandRequest {
            session_id: session_id.clone(),
            request_id: "123e4567-e89b-12d3-a456-426614174001".to_owned(),
            expected_state_version: 1,
            authority_epoch: 0,
            expected_turn_token: 0,
            command: Some(apply_command_request::Command::SelectGame(GameRules {
                game: Game::TexasHoldEm as i32,
                rules_version: "1".to_owned(),
                settings: None,
            })),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    for i in 0..501u64 {
        let (status, applied) = proto::<ApplyCommandRequest, ApplyCommandResponse>(
            app.clone(),
            "/dekki.card.v1.CardTableService/ApplyCommand",
            Some(OWNER),
            &ApplyCommandRequest {
                session_id: session_id.clone(),
                request_id: format!("123e4567-e89b-12d3-a456-42661417{i:04}"),
                expected_state_version: 2 + i,
                authority_epoch: 0,
                expected_turn_token: 0,
                command: Some(apply_command_request::Command::RotateInvite(
                    dekki_proto::v1::Empty {},
                )),
            },
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(applied.committed_state_version, 3 + i);
    }

    // A limit above the 500 maximum is clamped to one full page.
    let (status, first) = proto::<ReadEventsRequest, ReadEventsResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ReadEvents",
        Some(OWNER),
        &ReadEventsRequest {
            session_id: session_id.clone(),
            after_cursor: 0,
            limit: 10_000,
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first.events.len(), 500);
    assert!(first.has_more);

    // The next page carries the remaining three events.
    let (status, rest) = proto::<ReadEventsRequest, ReadEventsResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/ReadEvents",
        Some(OWNER),
        &ReadEventsRequest {
            session_id: session_id.clone(),
            after_cursor: first.next_cursor,
            limit: 10_000,
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(rest.events.len(), 3);
    assert!(!rest.has_more);
}

#[tokio::test]
async fn act_round_trip_over_http() {
    use dekki_proto::v1::{
        CardList, Empty, HeartsCommand, SeatChange, TurnCommand, hearts_command, legal_action,
        turn_command,
    };

    let store = Arc::new(MemoryStore::default());
    let app = shared_router(SharedStore(store.clone()));
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174020"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;
    let table = TableId(session_id.clone());

    // Three guests join straight through the store; Hearts needs four.
    join_guest(&store, &table, "guest", "Guest", 1);
    join_guest(&store, &table, "third", "Third", 2);
    join_guest(&store, &table, "fourth", "Fourth", 3);

    // Select Hearts (version 4) and seat the three guests (5, 6, 7).
    let (status, applied) = apply(
        app.clone(),
        OWNER,
        &apply_request(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174021",
            4,
            0,
            apply_command_request::Command::SelectGame(GameRules {
                game: Game::Hearts as i32,
                rules_version: "1".to_owned(),
                settings: None,
            }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let mut version = applied.committed_state_version;
    for member in ["2", "3", "4"] {
        let seat = member.parse::<u32>().expect("a numeric seat");
        let (status, applied) = apply(
            app.clone(),
            OWNER,
            &apply_request(
                &session_id,
                &format!("123e4567-e89b-12d3-a456-42661417402{seat}"),
                version,
                0,
                apply_command_request::Command::SetSeat(SeatChange {
                    member_id: member.to_owned(),
                    seat_number: Some(seat),
                }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        version = applied.committed_state_version;
    }
    assert_eq!(version, 8);

    // Begin the hand: the view carries the dealt hand in the passing
    // phase, with the acting member holding thirteen cards.
    let (status, begun) = apply(
        app.clone(),
        OWNER,
        &apply_request(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174025",
            version,
            0,
            apply_command_request::Command::StartHand(Empty {}),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    version = begun.committed_state_version;
    assert_eq!(version, 9);
    let hand = begun
        .session
        .expect("begin returns a session")
        .active_hand
        .expect("a hand is dealt");
    assert_eq!(hand.hand_id, "hand-9");
    assert_eq!(hand.stage, "passing");
    let acting_id = hand.acting_member_id.expect("a member is to act");
    let actor = token_for(&acting_id);

    // The acting member reads their hand: thirteen cards and a pass.
    let (status, fetched) = proto::<GetSessionRequest, GetSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/GetSession",
        Some(actor),
        &GetSessionRequest {
            session_id: session_id.clone(),
        },
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let view = fetched
        .session
        .expect("get returns a session")
        .active_hand
        .expect("a hand is dealt");
    assert_eq!(view.own_cards.len(), 13);
    let pass = view
        .legal_actions
        .iter()
        .find_map(|legal| match &legal.action {
            Some(legal_action::Action::PassCards(selection)) => Some(selection.clone()),
            _ => None,
        })
        .expect("a pass is offered");
    assert_eq!(pass.eligible_cards.len(), 13);
    let picks: Vec<dekki_proto::v1::Card> = pass.eligible_cards.iter().take(3).cloned().collect();
    let act = apply_request(
        &session_id,
        "123e4567-e89b-12d3-a456-426614174026",
        version,
        1,
        apply_command_request::Command::Act(TurnCommand {
            hand_id: hand.hand_id.clone(),
            action: Some(turn_command::Action::Hearts(HeartsCommand {
                action: Some(hearts_command::Action::PassCards(CardList { cards: picks })),
            })),
        }),
    );

    // The pass applies and the turn moves on.
    let (status, acted) = apply(app.clone(), actor, &act).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(acted.committed_state_version, 10);
    let next = acted
        .session
        .expect("act returns a session")
        .active_hand
        .expect("the hand continues")
        .acting_member_id
        .expect("another member is to act");
    assert_ne!(next, acting_id);

    // Replaying the same pass returns the original receipt.
    let (status, replayed) = apply(app.clone(), actor, &act).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replayed.committed_state_version, 10);

    // The member who just passed cannot act again out of turn.
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(actor),
        "application/proto",
        apply_request(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174027",
            10,
            2,
            act.command.clone().expect("an act command"),
        )
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "failed_precondition");

    // A non-member cannot act.
    let (status, _) = apply(
        app.clone(),
        "test:stranger",
        &apply_request(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174028",
            10,
            2,
            act.command.clone().expect("an act command"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // An act without a hand ID is malformed.
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(actor),
        "application/proto",
        apply_request(
            &session_id,
            "123e4567-e89b-12d3-a456-426614174029",
            10,
            2,
            apply_command_request::Command::Act(TurnCommand {
                hand_id: String::new(),
                action: act.command.clone().and_then(|command| match command {
                    apply_command_request::Command::Act(turn) => turn.action,
                    _ => None,
                }),
            }),
        )
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "invalid_argument");

    // Acting with no hand in progress is refused.
    let (status, fresh) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174030"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let fresh_id = fresh.session.expect("create returns a session").session_id;
    let (status, body) = call(
        app.clone(),
        "/dekki.card.v1.CardTableService/ApplyCommand",
        Some(OWNER),
        "application/proto",
        apply_request(
            &fresh_id,
            "123e4567-e89b-12d3-a456-426614174031",
            1,
            0,
            act.command.clone().expect("an act command"),
        )
        .encode_to_vec(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let error: Value = serde_json::from_slice(&body).expect("error is JSON");
    assert_eq!(error["code"], "failed_precondition");
}

/// Every event after `after` that `token` may read, page by page.
async fn read_all(app: &Router, token: &str, session_id: &str, after: u64) -> Vec<EventView> {
    let mut events = Vec::new();
    let mut cursor = after;
    loop {
        let (status, page) = proto::<ReadEventsRequest, ReadEventsResponse>(
            app.clone(),
            "/dekki.card.v1.CardTableService/ReadEvents",
            Some(token),
            &ReadEventsRequest {
                session_id: session_id.to_owned(),
                after_cursor: cursor,
                limit: 0,
            },
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(page.reset_snapshot.is_none());
        events.extend(page.events);
        cursor = page.next_cursor;
        if !page.has_more {
            return events;
        }
    }
}

#[tokio::test]
async fn holdem_board_and_showdown_reach_every_reader_through_read_events() {
    // #452: a heads-up Hold'em hand checked down to a showdown. Both
    // members read the board and the shown hands live, in cursor order,
    // tagged with the hand. Before the showdown no event carries a hole
    // card, so each member reads only public faces and the other's
    // cards stay hidden.
    use dekki_proto::v1::{
        AdjustKind, AdjustStack, Card, Empty, HoldEmCommand, SeatChange, TurnCommand,
        hold_em_command, legal_action, turn_command,
    };

    let store = Arc::new(MemoryStore::default());
    let app = shared_router(SharedStore(store.clone()));
    let (status, created) = proto::<CreateSessionRequest, CreateSessionResponse>(
        app.clone(),
        "/dekki.card.v1.CardTableService/CreateSession",
        Some(OWNER),
        &create_request("123e4567-e89b-12d3-a456-426614174050"),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let session_id = created
        .session
        .expect("create returns a session")
        .session_id;
    join_guest(&store, &TableId(session_id.clone()), "guest", "Guest", 1);

    let mut version = 2;
    let mut request = 50u32;
    let mut setup = Vec::new();
    setup.push(apply_command_request::Command::SelectGame(GameRules {
        game: Game::TexasHoldEm as i32,
        rules_version: "1".to_owned(),
        settings: None,
    }));
    for member in ["1", "2"] {
        setup.push(apply_command_request::Command::AdjustStack(AdjustStack {
            member_id: member.to_owned(),
            delta: 200,
            reason: "starting stack".to_owned(),
            kind: AdjustKind::Grant as i32,
        }));
    }
    setup.push(apply_command_request::Command::SetSeat(SeatChange {
        member_id: "2".to_owned(),
        seat_number: Some(2),
    }));
    setup.push(apply_command_request::Command::StartHand(Empty {}));
    let mut hand = None;
    for command in setup {
        request += 1;
        let (status, applied) = apply(
            app.clone(),
            OWNER,
            &apply_request(
                &session_id,
                &format!("123e4567-e89b-12d3-a456-4266141740{request}"),
                version,
                0,
                command,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        version = applied.committed_state_version;
        hand = applied.session.and_then(|session| session.active_hand);
    }
    let hand_id = hand.expect("the hand is dealt").hand_id;
    let start = read_all(&app, OWNER, &session_id, 0)
        .await
        .last()
        .expect("the log has events")
        .cursor;

    // Each member's hole cards, from their own view.
    let mut holes = Vec::new();
    for token in [OWNER, GUEST] {
        let (status, fetched) = proto::<GetSessionRequest, GetSessionResponse>(
            app.clone(),
            "/dekki.card.v1.CardTableService/GetSession",
            Some(token),
            &GetSessionRequest {
                session_id: session_id.clone(),
            },
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let mut cards = fetched
            .session
            .and_then(|session| session.active_hand)
            .expect("a hand is dealt")
            .own_cards;
        cards.sort_by_key(|card| (card.suit, card.rank));
        holes.push(cards);
    }

    // Check when offered, call otherwise, until the hand completes.
    let mut turn_token = 1;
    loop {
        let (_, fetched) = proto::<GetSessionRequest, GetSessionResponse>(
            app.clone(),
            "/dekki.card.v1.CardTableService/GetSession",
            Some(OWNER),
            &GetSessionRequest {
                session_id: session_id.clone(),
            },
        )
        .await;
        let Some(acting) = fetched
            .session
            .and_then(|session| session.active_hand)
            .and_then(|hand| hand.acting_member_id)
        else {
            break;
        };
        let token = token_for(&acting);
        let (_, mine) = proto::<GetSessionRequest, GetSessionResponse>(
            app.clone(),
            "/dekki.card.v1.CardTableService/GetSession",
            Some(token),
            &GetSessionRequest {
                session_id: session_id.clone(),
            },
        )
        .await;
        let check = mine
            .session
            .and_then(|session| session.active_hand)
            .expect("a hand is in play")
            .legal_actions
            .iter()
            .any(|legal| matches!(legal.action, Some(legal_action::Action::Check(_))));
        let action = if check {
            hold_em_command::Action::Check(Empty {})
        } else {
            hold_em_command::Action::Call(Empty {})
        };
        request += 1;
        let (status, applied) = apply(
            app.clone(),
            token,
            &apply_request(
                &session_id,
                &format!("123e4567-e89b-12d3-a456-4266141740{request}"),
                version,
                turn_token,
                apply_command_request::Command::Act(TurnCommand {
                    hand_id: hand_id.clone(),
                    action: Some(turn_command::Action::HoldEm(HoldEmCommand {
                        action: Some(action),
                    })),
                }),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        version = applied.committed_state_version;
        turn_token += 1;
        assert!(turn_token < 40, "the hand completes");
    }

    let owner_events = read_all(&app, OWNER, &session_id, start).await;
    let guest_events = read_all(&app, GUEST, &session_id, start).await;
    assert_eq!(owner_events, guest_events, "both members read the same log");
    assert!(
        owner_events
            .windows(2)
            .all(|pair| pair[0].cursor < pair[1].cursor),
        "cursors increase"
    );

    let mut board = Vec::new();
    let mut flops = Vec::new();
    let mut shown: Vec<(String, Vec<Card>)> = Vec::new();
    for event in &owner_events {
        match &event.event {
            Some(event_view::Event::BoardRevealed(list)) => {
                assert_eq!(event.hand_id.as_deref(), Some(hand_id.as_str()));
                assert!(shown.is_empty(), "the board precedes the showdown");
                flops.push(list.cards.len());
                board.extend(list.cards.iter().cloned());
            }
            Some(event_view::Event::CardsRevealed(revealed)) => {
                assert_eq!(event.hand_id.as_deref(), Some(hand_id.as_str()));
                shown.push((revealed.member_id.clone(), revealed.cards.clone()));
            }
            Some(
                event_view::Event::CardsPlayed(_)
                | event_view::Event::CardsDealt(_)
                | event_view::Event::PrivateCardMove(_),
            ) => panic!("no other card event: {event:?}"),
            _ => {}
        }
    }
    assert_eq!(flops, vec![3, 1, 1], "flop, turn and river");
    let board_faces: std::collections::BTreeSet<(i32, i32)> =
        board.iter().map(|card| (card.suit, card.rank)).collect();
    assert_eq!(board_faces.len(), 5);
    // The showdown shows the first hand and any hand that ties or beats
    // it; a strictly worse hand is mucked. Each shown hand is its
    // owner's own hole cards, and a mucked hand's cards appear in no
    // event at all.
    assert!(!shown.is_empty(), "the showdown shows a hand");
    for (index, hole) in holes.iter().enumerate() {
        let member = (index + 1).to_string();
        if shown
            .iter()
            .all(|(shown_member, _)| *shown_member != member)
        {
            let leaked = owner_events.iter().any(|event| {
                let text = format!("{event:?}");
                hole.iter().all(|card| text.contains(&format!("{card:?}")))
            });
            assert!(!leaked, "member {member}'s mucked hand stays hidden");
        }
    }
    for (member, cards) in &shown {
        let mut cards = cards.clone();
        cards.sort_by_key(|card| (card.suit, card.rank));
        let index: usize = member.parse::<usize>().expect("a numeric member ID") - 1;
        assert_eq!(cards, holes[index], "member {member} shows their own hand");
        assert!(
            cards
                .iter()
                .all(|card| !board_faces.contains(&(card.suit, card.rank)))
        );
    }
}
