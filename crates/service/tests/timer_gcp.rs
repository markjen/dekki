//! Integration tests for the Cloud Tasks timer scheduler (`#94`):
//! OIDC verification with minted tokens, the REST transport against a
//! stub server, the callback endpoint's auth behaviour, and the
//! deliver-twice-applies-once proof through the real store.
//!
//! The full staging proof — a timed-out Hold'em turn auto-folds once
//! even with duplicate delivery — is a follow-up: it needs the #73
//! game-flow slice (hand state, stored deadlines, per-game fallbacks)
//! and staging credentials. Until then the `Counter` machine below
//! stands in for the Hold'em fallback, and `TableMachine` reports no
//! active deadline, so the callback applies nothing at the HTTP level.

use std::num::NonZeroU64;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header::CONTENT_TYPE},
    routing::post,
};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64_STANDARD};
use dekki_auth::{AuthError, Principal, PrincipalKind, TestVerifier};
use dekki_proto::v1::CreateSessionRequest;
use dekki_service::{
    Service,
    jwks_refresh::{FetchFn, FetchedJwks, JwksRefresher},
    timer_gcp::{
        CloudTask, CloudTasksTimerScheduler, RestTaskTransport, TaskCreated, TaskOidcVerifier,
        TaskTransport, TimeoutOutcome, TimerConfig, TimerPayload, TransportError, execute_timeout,
        system_principal, timer_router,
    },
};
use dekki_store::{MemoryStore, Store, TableId};
use dekki_table::{
    command::{
        Applied, Context, Head, Machine, PayloadDigest, ReceiptKey, Request as StoreRequest,
        RequestId,
    },
    timer::{TimeoutMachine, TimerScheduler, TurnDeadline, TurnIdentity},
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::traits::PublicKeyParts;
use serde_json::{Value, json};
use tower::ServiceExt;

const CALLBACK_URL: &str = "https://dekki-table-service-abc-uc.a.run.app/internal/timers/deliver";
const INVOKER: &str = "dekki-invoker-staging@dekki-staging.iam.gserviceaccount.com";
const KID: &str = "test-kid-1";

fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn config() -> TimerConfig {
    TimerConfig {
        project_id: "dekki-staging".to_owned(),
        location: "us-central1".to_owned(),
        queue: "dekki-timers-staging".to_owned(),
        callback_url: CALLBACK_URL.to_owned(),
        invoker_service_account: INVOKER.to_owned(),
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

// ---------------------------------------------------------- minted tokens

struct Rsa {
    pem: String,
    jwks: String,
}

/// One 2048-bit RSA key per test binary (keygen takes a few seconds).
fn rsa_key() -> &'static Rsa {
    static KEY: OnceLock<Rsa> = OnceLock::new();
    KEY.get_or_init(|| {
        let private = rsa::RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap();
        let b64 = |bytes: Vec<u8>| base64_url_nopad::encode(&bytes);
        let public = private.to_public_key();
        let jwks = json!({"keys": [{
            "kty": "RSA", "alg": "RS256", "use": "sig", "kid": KID,
            "n": b64(public.n().to_bytes_be()),
            "e": b64(public.e().to_bytes_be()),
        }]})
        .to_string();
        Rsa {
            pem: private
                .to_pkcs1_pem(rsa::pkcs1::LineEnding::LF)
                .unwrap()
                .to_string(),
            jwks,
        }
    })
}

/// Minimal base64url without padding, so the tests need no extra crate.
mod base64_url_nopad {
    pub fn encode(bytes: &[u8]) -> String {
        const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..=chunk.len() {
                out.push(T[((n >> (18 - 6 * i)) & 63) as usize] as char);
            }
        }
        out
    }
}

fn task_claims() -> Value {
    let now = now_s();
    json!({
        "iss": "https://accounts.google.com",
        "aud": CALLBACK_URL,
        "sub": "12345",
        "email": INVOKER,
        "email_verified": true,
        "iat": now - 10,
        "exp": now + 3_600,
    })
}

fn sign(claims: &Value, kid: Option<&str>) -> String {
    sign_with(rsa_key(), claims, kid)
}

/// Sign with an explicit key, so a rotated key can mint tokens.
fn sign_with(key: &Rsa, claims: &Value, kid: Option<&str>) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = kid.map(str::to_owned);
    encode(
        &header,
        claims,
        &EncodingKey::from_rsa_pem(key.pem.as_bytes()).unwrap(),
    )
    .unwrap()
}

/// A second key, standing in for Google's rotated set.
fn rsa_key_rotated() -> &'static Rsa {
    static KEY: OnceLock<Rsa> = OnceLock::new();
    KEY.get_or_init(|| {
        let private = rsa::RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap();
        let b64 = |bytes: Vec<u8>| base64_url_nopad::encode(&bytes);
        let public = private.to_public_key();
        let jwks = json!({"keys": [{
            "kty": "RSA", "alg": "RS256", "use": "sig", "kid": "test-kid-2",
            "n": b64(public.n().to_bytes_be()),
            "e": b64(public.e().to_bytes_be()),
        }]})
        .to_string();
        Rsa {
            pem: private
                .to_pkcs1_pem(rsa::pkcs1::LineEnding::LF)
                .unwrap()
                .to_string(),
            jwks,
        }
    })
}

fn verifier() -> TaskOidcVerifier {
    let v = TaskOidcVerifier::new(CALLBACK_URL, INVOKER);
    v.replace_keys(&rsa_key().jwks, None).unwrap();
    v
}

// ------------------------------------------------------- OIDC verification

#[test]
fn a_valid_task_token_verifies() {
    assert!(
        verifier()
            .verify(&sign(&task_claims(), Some(KID)), now_s())
            .is_ok()
    );
}

#[test]
fn each_task_claim_check_rejects() {
    let v = verifier();
    let now = now_s();
    let with = |key: &str, value: Value| {
        let mut c = task_claims();
        c[key] = value;
        sign(&c, Some(KID))
    };
    let cases = [
        (with("exp", json!(now - 61)), AuthError::Expired),
        (with("iat", json!(now + 61)), AuthError::NotYetValid),
        (
            with("aud", json!("https://other.example.com/x")),
            AuthError::WrongAudience,
        ),
        (
            with("iss", json!("https://evil.example.com")),
            AuthError::WrongIssuer,
        ),
        (
            with(
                "email",
                json!("someone-else@dekki-staging.iam.gserviceaccount.com"),
            ),
            AuthError::InvalidSubject,
        ),
        (
            with("email_verified", json!(false)),
            AuthError::InvalidSubject,
        ),
    ];
    for (token, want) in cases {
        assert_eq!(v.verify(&token, now), Err(want.clone()), "{want:?}");
    }
    assert!(
        v.verify(&with("exp", json!(now - 59)), now).is_ok(),
        "within skew"
    );
    // The bare Google issuer is accepted too.
    let mut bare = task_claims();
    bare["iss"] = json!("accounts.google.com");
    assert!(v.verify(&sign(&bare, Some(KID)), now).is_ok());
}

#[test]
fn task_keys_algorithms_and_signatures_are_enforced() {
    let v = verifier();
    assert_eq!(v.verify("", now_s()), Err(AuthError::Missing));
    assert_eq!(v.verify("not.a.jwt", now_s()), Err(AuthError::Malformed));
    assert_eq!(
        v.verify(&sign(&task_claims(), Some("rotated-kid")), now_s()),
        Err(AuthError::UnknownKey)
    );
    assert_eq!(
        v.verify(&sign(&task_claims(), None), now_s()),
        Err(AuthError::UnknownKey)
    );
    let hs = encode(
        &Header::new(Algorithm::HS256),
        &task_claims(),
        &EncodingKey::from_secret(b"guessable"),
    )
    .unwrap();
    assert_eq!(v.verify(&hs, now_s()), Err(AuthError::WrongAlgorithm));
    let token = sign(&task_claims(), Some(KID));
    let (head, sig) = token.rsplit_once('.').unwrap();
    let flipped = if sig.starts_with('A') { "B" } else { "A" };
    let tampered = format!("{head}.{flipped}{}", &sig[1..]);
    assert_eq!(v.verify(&tampered, now_s()), Err(AuthError::BadSignature));
    assert_eq!(
        TaskOidcVerifier::new(CALLBACK_URL, INVOKER).replace_keys(r#"{"keys":[]}"#, None),
        Err(AuthError::InvalidKey),
        "a key set with no RSA keys is rejected"
    );
}

// ------------------------------------------------------------ REST transport

struct RecordedRequest {
    path: String,
    authorization: Option<String>,
    body: Value,
}

/// A stub Cloud Tasks API: first create 200s, second 409s (the
/// deterministic name already exists), third 500s.
fn stub_server() -> (
    String,
    Arc<Mutex<Vec<RecordedRequest>>>,
    std::thread::JoinHandle<()>,
) {
    let recorded: Arc<Mutex<Vec<RecordedRequest>>> = Arc::default();
    let seen = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let recorded_clone = Arc::clone(&recorded);
    let seen_clone = Arc::clone(&seen);
    let (addr_tx, addr_rx) = std::sync::mpsc::channel::<std::net::SocketAddr>();
    let handle = std::thread::spawn(move || {
        let app = Router::new().route(
            "/v2/{*path}",
            post(move |request: axum::http::Request<Body>| async move {
                let path = request.uri().path().to_owned();
                let authorization = request
                    .headers()
                    .get(axum::http::header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok())
                    .map(str::to_owned);
                let bytes = axum::body::to_bytes(request.into_body(), usize::MAX)
                    .await
                    .unwrap();
                let body: Value = serde_json::from_slice(&bytes).unwrap();
                recorded_clone.lock().unwrap().push(RecordedRequest {
                    path,
                    authorization,
                    body,
                });
                let n = seen_clone.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                match n {
                    0 => StatusCode::OK,
                    1 => StatusCode::CONFLICT,
                    _ => StatusCode::INTERNAL_SERVER_ERROR,
                }
            }),
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let listener = runtime
            .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
            .unwrap();
        let addr = listener.local_addr().unwrap();
        addr_tx.send(addr).unwrap();
        runtime
            .block_on(axum::serve(listener, app).into_future())
            .unwrap();
    });
    let addr = addr_rx.recv().unwrap();
    (format!("http://{addr}"), recorded, handle)
}

#[test]
fn rest_transport_posts_the_task_and_maps_statuses() {
    let (base_url, recorded, _handle) = stub_server();
    let client = reqwest::blocking::Client::builder().build().unwrap();
    let mut transport = RestTaskTransport::new(
        client,
        base_url,
        Box::new(|| Ok("test-access-token".to_owned())),
    );
    let table = TableId("table-1".to_owned());
    let task =
        CloudTask::for_deadline(&config(), &table, &deadline(1, 1, 1, 1_700_000_000_000)).unwrap();

    assert_eq!(transport.create_task(&task), Ok(TaskCreated::Created));
    assert_eq!(
        transport.create_task(&task),
        Ok(TaskCreated::AlreadyExists),
        "409 for the deterministic name is success, not an error"
    );
    assert_eq!(
        transport.create_task(&task),
        Err(TransportError::Status(500))
    );

    let recorded = recorded.lock().unwrap();
    assert_eq!(recorded.len(), 3);
    for request in recorded.iter() {
        assert_eq!(
            request.path,
            "/v2/projects/dekki-staging/locations/us-central1/queues/dekki-timers-staging/tasks"
        );
        assert_eq!(
            request.authorization.as_deref(),
            Some("Bearer test-access-token")
        );
        assert_eq!(request.body["name"], json!(task.name));
        assert_eq!(
            request.body["scheduleTime"],
            json!("2023-11-14T22:13:20.000Z")
        );
        assert_eq!(request.body["httpRequest"]["url"], json!(CALLBACK_URL));
        assert_eq!(
            request.body["httpRequest"]["oidcToken"]["serviceAccountEmail"],
            json!(INVOKER)
        );
        assert_eq!(
            request.body["httpRequest"]["oidcToken"]["audience"],
            json!(CALLBACK_URL)
        );
        let payload: TimerPayload = serde_json::from_slice(
            &BASE64_STANDARD
                .decode(request.body["httpRequest"]["body"].as_str().unwrap())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(payload.table, "table-1");
    }
}

// ------------------------------------------------------------ the callback

fn owner() -> Principal {
    Principal {
        issuer: "dekki-test".to_owned(),
        subject: "owner".to_owned(),
        kind: PrincipalKind::Account {
            provider: "test".to_owned(),
        },
    }
}

fn timer_app() -> (Router, String) {
    timer_app_with(verifier(), None)
}

fn timer_app_with(
    verifier: TaskOidcVerifier,
    refresher: Option<Arc<JwksRefresher>>,
) -> (Router, String) {
    let service = Service::new(MemoryStore::default(), TestVerifier);
    let created = service
        .create_session(
            &owner(),
            &CreateSessionRequest {
                request_id: "123e4567-e89b-12d3-a456-426614174000".to_owned(),
                title: "Friday game".to_owned(),
                display_name: "Owner".to_owned(),
            },
        )
        .expect("create succeeds");
    let session_id = created.session.expect("view").session_id;
    let router = timer_router(service, verifier, refresher);
    (router, session_id)
}

async fn deliver(router: Router, token: Option<&str>, body: Vec<u8>) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method("POST")
        .uri("/internal/timers/deliver")
        .header(CONTENT_TYPE, "application/json")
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
        .expect("body reads");
    let value: Value = serde_json::from_slice(&bytes).expect("response is JSON");
    (status, value)
}

fn payload_for(session_id: &str) -> Vec<u8> {
    let payload = TimerPayload::from_deadline(
        &TableId(session_id.to_owned()),
        &deadline(1, 1, 1, 1_700_000_000_000),
    );
    serde_json::to_vec(&payload).unwrap()
}

#[tokio::test]
async fn callback_rejects_unauthenticated_calls() {
    let (router, session_id) = timer_app();
    let body = payload_for(&session_id);

    let (status, error) = deliver(router.clone(), None, body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(error["code"], "unauthenticated");

    let (status, error) = deliver(router.clone(), Some("not.a.jwt"), body.clone()).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(error["code"], "unauthenticated");

    // A token minted for another audience is not a delivery token.
    let mut other_aud = task_claims();
    other_aud["aud"] = json!("https://other.example.com/x");
    let (status, error) = deliver(router.clone(), Some(&sign(&other_aud, Some(KID))), body).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(error["code"], "unauthenticated");
}

#[tokio::test]
async fn callback_refreshes_rotated_keys_and_retries_once() {
    // The verifier holds only the first key set; the refresher's fetch
    // serves the rotated set. A delivery signed by the new kid must
    // succeed with no restart: one forced refresh, then a retry.
    let rotated_jwks = rsa_key_rotated().jwks.clone();
    let fetch: FetchFn = Arc::new(move |_| {
        Ok(FetchedJwks {
            body: rotated_jwks.clone(),
            cache_control: None,
        })
    });
    let verifier = verifier();
    let refresher = Arc::new(JwksRefresher::new(
        "https://example.com/certs",
        Arc::new(verifier.clone()),
        fetch,
    ));
    let (router, session_id) = timer_app_with(verifier, Some(refresher));
    let token = sign_with(rsa_key_rotated(), &task_claims(), Some("test-kid-2"));
    let body = payload_for(&session_id);

    let (status, value) = deliver(router, Some(&token), body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["applied"], json!(false));
}

#[tokio::test]
async fn callback_applies_nothing_without_an_active_deadline() {
    // TableMachine reports no active deadline until the #73 flow slice
    // lands, so a well-formed, authenticated delivery is accepted and
    // applies nothing — and repeating it changes nothing either.
    let (router, session_id) = timer_app();
    let token = sign(&task_claims(), Some(KID));
    let body = payload_for(&session_id);

    let (status, value) = deliver(router.clone(), Some(&token), body.clone()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["applied"], json!(false));

    let (status, value) = deliver(router, Some(&token), body).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(value["applied"], json!(false));
}

#[tokio::test]
async fn callback_rejects_bad_payloads_and_unknown_tables() {
    let (router, session_id) = timer_app();
    let token = sign(&task_claims(), Some(KID));

    let (status, error) = deliver(router.clone(), Some(&token), b"{".to_vec()).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["code"], "invalid_argument");

    let mut bad_kind = TimerPayload::from_deadline(
        &TableId(session_id.clone()),
        &deadline(1, 1, 1, 1_700_000_000_000),
    );
    bad_kind.kind = "presence".to_owned();
    let (status, error) = deliver(
        router.clone(),
        Some(&token),
        serde_json::to_vec(&bad_kind).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(error["code"], "invalid_argument");

    let (status, error) = deliver(router, Some(&token), payload_for("no-such-table")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(error["code"], "not_found");
}

// ------------------------------------------- deliver twice, apply once

/// The timer tests' counter machine, with the service's principal
/// type: each timeout advances the turn by one, standing in for the
/// Hold'em auto-fold until the #73 flow slice wires the real one.
struct Counter;

impl Machine for Counter {
    type State = u64;
    type Principal = Principal;
    type Command = ();
    type Event = bool;
    type Error = ();

    fn turn_token(&self, state: &u64) -> Option<u64> {
        (*state <= 3).then_some(*state)
    }

    fn apply(
        &self,
        state: &u64,
        system: &Principal,
        (): &(),
        _ctx: &Context,
    ) -> Result<Applied<u64, bool>, ()> {
        Ok(Applied {
            state: state + 1,
            events: vec![*system == system_principal()],
        })
    }
}

impl TimeoutMachine for Counter {
    fn active_deadline(&self, state: &u64) -> Option<TurnDeadline> {
        self.turn_token(state)
            .map(|token| deadline(1, 1, token, 100))
    }

    fn automatic_action(&self, _state: &u64) -> Option<((), PayloadDigest)> {
        Some(((), PayloadDigest([1; 32])))
    }
}

fn ctx_at(now_ms: u64) -> Context {
    Context {
        now_ms,
        seed: [0; 32],
    }
}

#[test]
fn duplicate_delivery_applies_once_through_the_store() {
    let store: MemoryStore<u64, bool, Principal> = MemoryStore::default();
    let table = TableId("table-1".to_owned());
    store.create(&table, Head::new(1, 1)).unwrap();
    // The request ID is the one the turn allocated when it started:
    // it must match the stored deadline's, or the delivery cannot
    // apply (the Counter's active deadline carries request ID 1).
    let delivery = deadline(1, 1, 1, 100);

    // Early: nothing.
    assert!(matches!(
        execute_timeout(
            &store,
            &Counter,
            &table,
            system_principal(),
            delivery,
            &ctx_at(99)
        ),
        Ok(TimeoutOutcome::NoAction)
    ));

    // Due: commits once, advancing the turn.
    let committed = execute_timeout(
        &store,
        &Counter,
        &table,
        system_principal(),
        delivery,
        &ctx_at(100),
    )
    .unwrap();
    let TimeoutOutcome::Committed(commit) = committed else {
        panic!("the due delivery must commit, got {committed:?}")
    };
    assert_eq!(commit.head.state, 2);
    assert_eq!(commit.receipt.key.request_id, delivery.request_id);

    // The duplicate delivery is a no-op: the turn already advanced,
    // so the turn-token fence catches it before the receipt is even
    // consulted (the same shape as the timer module's own test, where
    // a redelivery after the commit returns None). The receipt replay
    // path stays as the exhaustive fallback for machines whose timeout
    // action leaves the turn token unchanged.
    assert!(matches!(
        execute_timeout(
            &store,
            &Counter,
            &table,
            system_principal(),
            delivery,
            &ctx_at(100)
        ),
        Ok(TimeoutOutcome::NoAction)
    ));
    assert_eq!(store.head(&table).unwrap().state, 2);
    assert_eq!(store.head(&table).unwrap().version, 1);
}

#[test]
fn delivery_after_a_player_move_is_a_no_op() {
    let store: MemoryStore<u64, bool, Principal> = MemoryStore::default();
    let table = TableId("table-1".to_owned());
    store.create(&table, Head::new(1, 1)).unwrap();

    // The player moves first (same turn the deadline was scheduled for).
    let player = Principal {
        issuer: "dekki-test".to_owned(),
        subject: "player".to_owned(),
        kind: PrincipalKind::Guest,
    };
    let request = StoreRequest {
        key: ReceiptKey {
            principal: player,
            request_id: RequestId(1),
        },
        digest: PayloadDigest([0; 32]),
        expected_version: 0,
        expected_turn_token: 1,
        authority_epoch: 1,
        command: (),
    };
    let outcome = dekki_store::execute(&store, &Counter, &table, &request, &ctx_at(100)).unwrap();
    assert!(matches!(outcome, dekki_store::Outcome::Committed(_)));

    // The late delivery for the old turn has no effect.
    assert!(matches!(
        execute_timeout(
            &store,
            &Counter,
            &table,
            system_principal(),
            deadline(1, 1, 1, 100),
            &ctx_at(100)
        ),
        Ok(TimeoutOutcome::NoAction)
    ));
    assert_eq!(store.head(&table).unwrap().state, 2);
}

#[test]
fn scheduler_and_callback_agree_on_the_payload() {
    // The scheduler's task body is exactly what the callback decodes:
    // schedule through the fake transport, then deliver the body.
    #[derive(Default, Clone)]
    struct FakeTransport {
        created: Arc<Mutex<Vec<CloudTask>>>,
    }
    impl TaskTransport for FakeTransport {
        fn create_task(&mut self, task: &CloudTask) -> Result<TaskCreated, TransportError> {
            self.created.lock().unwrap().push(task.clone());
            Ok(TaskCreated::Created)
        }
    }
    let transport = FakeTransport::default();
    let mut scheduler = CloudTasksTimerScheduler::new(config(), transport.clone());
    let table = TableId("table-1".to_owned());
    scheduler
        .schedule(table.clone(), deadline(7, 3, 2, 1_700_000_000_000))
        .unwrap();
    let created = transport.created.lock().unwrap();
    let task = &created[0];
    let payload: TimerPayload =
        serde_json::from_slice(&BASE64_STANDARD.decode(&task.http_request.body).unwrap()).unwrap();
    assert_eq!(payload.table, "table-1");
    assert_eq!(payload.hand_id, "3");
    assert_eq!(payload.token, 2);
    assert_eq!(
        payload.to_deadline().unwrap(),
        deadline(7, 3, 2, 1_700_000_000_000)
    );
}
