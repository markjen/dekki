//! Connect unary interoperability spike for the rules catalog, and the
//! table-service HTTP routes (`#73`).
//!
//! The catalog route keeps the `#54` interop fixture exactly: the Connect
//! interop CI asserts on its `interop-v1` Hold'em entry, so it stays until
//! the game modules land (`#76`–`#79`) and the catalog switches to
//! [`dekki_table::flow::Catalog::production`].
//!
//! Service routes authenticate every request first (`Authorization:
//! Bearer <token>`), then run the RPC against the store through
//! [`crate::Service`]. Errors carry a Connect JSON envelope with an
//! `ErrorInfo` detail. Structured access logs go to stdout; table IDs are
//! hashed, and tokens, codes and cards are never logged.

use std::time::Instant;

use axum::{
    Json, Router,
    body::Bytes,
    extract::{DefaultBodyLimit, State},
    http::{
        HeaderMap, HeaderName, HeaderValue, Method, StatusCode,
        header::{AUTHORIZATION, CONTENT_TYPE},
    },
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use dekki_auth::{Principal, Verifier};
use dekki_proto::{
    prost::Message,
    protojson,
    v1::{
        ApplyCommandRequest, ApplyCommandResponse, BeginAccountLinkRequest,
        BeginAccountLinkResponse, BlockMemberRequest, BlockMemberResponse, CreateSessionRequest,
        CreateSessionResponse, DeleteAccountRequest, DeleteAccountResponse, ErrorInfo, ErrorReason,
        Game, GameRules, GetAccountDeletionStatusRequest, GetAccountDeletionStatusResponse,
        GetAccountLinkStatusRequest, GetAccountLinkStatusResponse, GetHandRequest, GetHandResponse,
        GetRuleCatalogRequest, GetRuleCatalogResponse, GetSessionRequest, GetSessionResponse,
        HoldEmRules, JoinSessionRequest, JoinSessionResponse, ListChipEntriesRequest,
        ListChipEntriesResponse, ListHandsRequest, ListHandsResponse, ListMySessionsRequest,
        ListMySessionsResponse, ReadEventsRequest, ReadEventsResponse, ReportNameRequest,
        ReportNameResponse, ResolveAccountLinkConflictRequest, ResolveAccountLinkConflictResponse,
        ResolveInviteRequest, ResolveInviteResponse, RuleOption, UnblockMemberRequest,
        UnblockMemberResponse, game_rules::Settings,
    },
};
use dekki_store::Store;
use serde_json::json;
use tower_http::cors::CorsLayer;

use crate::{
    Service, ServiceError,
    machine::{SessionState, TableEvent},
};

const PATH_PREFIX: &str = "/dekki.card.v1.CardTableService";
const ACCOUNT_DELETION_PREFIX: &str = "/dekki.card.v1.AccountDeletionService";
const ACCOUNT_LINK_PREFIX: &str = "/dekki.card.v1.AccountLinkService";
const CATALOG_PATH: &str = "/dekki.card.v1.CardTableService/GetRuleCatalog";
const PROTOCOL_VERSION: HeaderName = HeaderName::from_static("connect-protocol-version");
const FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");

/// The catalog-only Connect router with one explicitly allowed browser origin.
///
/// Kept for the `#54` interop spike; the binary serves it alongside the
/// service routes.
pub fn catalog_router(origin: HeaderValue) -> Router {
    Router::new()
        .route(CATALOG_PATH, post(catalog))
        .layer(DefaultBodyLimit::max(1024))
        .layer(
            CorsLayer::new()
                .allow_origin(origin)
                .allow_methods([Method::POST])
                .allow_headers([AUTHORIZATION, CONTENT_TYPE, PROTOCOL_VERSION]),
        )
}

/// The table-service routes: every `CardTableService` RPC except
/// `GetRuleCatalog`, which stays on the interop fixture above.
pub fn service_router<St, V>(service: Service<St, V>, origin: HeaderValue) -> Router
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
    Service<St, V>: Clone + Send + Sync + 'static,
{
    Router::new()
        .route(
            &format!("{PATH_PREFIX}/CreateSession"),
            post(create_session::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/ResolveInvite"),
            post(resolve_invite::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/JoinSession"),
            post(join_session::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/GetSession"),
            post(get_session::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/ApplyCommand"),
            post(apply_command::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/ReadEvents"),
            post(read_events::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/ReportName"),
            post(report_name::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/BlockMember"),
            post(block_member::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/UnblockMember"),
            post(unblock_member::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/ListMySessions"),
            post(list_my_sessions::<St, V>),
        )
        .route(
            &format!("{PATH_PREFIX}/ListHands"),
            post(list_hands::<St, V>),
        )
        .route(&format!("{PATH_PREFIX}/GetHand"), post(get_hand::<St, V>))
        .route(
            &format!("{PATH_PREFIX}/ListChipEntries"),
            post(list_chip_entries::<St, V>),
        )
        .route(
            &format!("{ACCOUNT_DELETION_PREFIX}/DeleteAccount"),
            post(delete_account::<St, V>),
        )
        .route(
            &format!("{ACCOUNT_DELETION_PREFIX}/GetAccountDeletionStatus"),
            post(get_account_deletion_status::<St, V>),
        )
        .route(
            &format!("{ACCOUNT_LINK_PREFIX}/BeginAccountLink"),
            post(begin_account_link::<St, V>),
        )
        .route(
            &format!("{ACCOUNT_LINK_PREFIX}/ResolveAccountLinkConflict"),
            post(resolve_account_link_conflict::<St, V>),
        )
        .route(
            &format!("{ACCOUNT_LINK_PREFIX}/GetAccountLinkStatus"),
            post(get_account_link_status::<St, V>),
        )
        .layer(DefaultBodyLimit::max(64 * 1024))
        .layer(
            CorsLayer::new()
                .allow_origin(origin)
                .allow_methods([Method::POST])
                .allow_headers([AUTHORIZATION, CONTENT_TYPE, PROTOCOL_VERSION]),
        )
        .with_state(service)
}

/// Liveness and readiness probes. `/health` and `/healthz` are liveness:
/// the process answers. On Cloud Run only `/health` is reachable: the
/// frontend reserves `/healthz` and answers its own 404 (#809), so
/// monitors and docs name `/health`. `/healthz` stays for the local
/// server and the LAN host. `/readyz` is readiness: the store answers a
/// probe read and the verifier's signing keys have loaded
/// ([`Service::ready`]), so a backend outage — or a server whose keys
/// never loaded — fails it with 503 while liveness still answers.
pub fn health_router<St, V>(service: Service<St, V>) -> Router
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
    Service<St, V>: Clone + Send + Sync + 'static,
{
    Router::new()
        .route("/health", get(|| async { Json(json!({"status": "ok"})) }))
        .route("/healthz", get(|| async { Json(json!({"status": "ok"})) }))
        .route("/readyz", get(ready::<St, V>))
        .with_state(service)
}

/// The readiness probe: 200 when the store answers and the verifier's
/// signing keys have loaded, 503 when either has not.
async fn ready<St, V>(State(service): State<Service<St, V>>) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    match run_service_call(move || service.ready()).await {
        Ok(()) => (StatusCode::OK, Json(json!({"status": "ok"}))).into_response(),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "unavailable"})),
        )
            .into_response(),
    }
}

async fn catalog(headers: HeaderMap, body: Bytes) -> Response {
    let started = Instant::now();
    let response = catalog_inner(headers, body).await;
    let code = match response.status() {
        StatusCode::OK => "ok",
        StatusCode::INTERNAL_SERVER_ERROR => "internal",
        _ => "invalid_argument",
    };
    crate::service::log_rpc_with_request(
        "GetRuleCatalog",
        None,
        None,
        code,
        started.elapsed().as_millis(),
    );
    response
}

async fn catalog_inner(headers: HeaderMap, body: Bytes) -> Response {
    if headers
        .get(PROTOCOL_VERSION)
        .is_some_and(|version| version != "1")
    {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_argument",
            "expected Connect protocol version 1",
            Some(error_info("GetRuleCatalog")),
        );
    }
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok());
    match content_type
        .and_then(|value| value.split(';').next())
        .map(str::trim)
    {
        Some("application/proto") => {
            if GetRuleCatalogRequest::decode(body).is_err() {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_argument",
                    "invalid binary request",
                    Some(error_info("GetRuleCatalog")),
                );
            }
            (
                [(CONTENT_TYPE, "application/proto")],
                fixture().encode_to_vec(),
            )
                .into_response()
        }
        Some("application/json") => {
            if protojson::decode::<GetRuleCatalogRequest>(&body).is_err() {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_argument",
                    "invalid JSON request",
                    Some(error_info("GetRuleCatalog")),
                );
            }
            match protojson::encode(&fixture()) {
                Ok(body) => ([(CONTENT_TYPE, "application/json")], body).into_response(),
                Err(_) => error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal",
                    "could not encode catalog response",
                    Some(error_info("GetRuleCatalog")),
                ),
            }
        }
        _ => error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "invalid_argument",
            "expected application/proto or application/json",
            Some(error_info("GetRuleCatalog")),
        ),
    }
}

fn fixture() -> GetRuleCatalogResponse {
    GetRuleCatalogResponse {
        options: vec![RuleOption {
            defaults: Some(GameRules {
                game: Game::TexasHoldEm as i32,
                rules_version: "interop-v1".into(),
                settings: Some(Settings::HoldEm(HoldEmRules {
                    small_blind: 1,
                    big_blind: 2,
                    starting_stack: 100,
                    max_seats: 10,
                })),
            }),
            min_players: 2,
            max_players: 10,
            uses_betting: true,
        }],
    }
}

/// One Connect unary call: protocol-version and content-type checks, decode,
/// auth, the RPC, encode. `call` runs the service method and returns the
/// response or a [`ServiceError`]. `table_id` names the request's table for
/// the access log, if it has one; `request_id` names the client's request
/// ID, if the request carries one.
async fn unary<St, V, Req, Resp>(
    State(service): State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
    method: &'static str,
    table_id: impl FnOnce(&Req) -> Option<String>,
    request_id: impl FnOnce(&Req) -> Option<String>,
    call: impl FnOnce(&Service<St, V>, &Principal, &Req) -> Result<Resp, ServiceError> + Send + 'static,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
    Req: Message + Default + dekki_proto::prost::Name + 'static,
    Resp: Message + dekki_proto::prost::Name + 'static,
{
    let started = Instant::now();
    let respond =
        |result: Result<Resp, ServiceError>, table_id: Option<&str>, request_id: Option<&str>| {
            let response = match &result {
                Ok(message) => encode_response(&headers, message, method),
                Err(error) => service_error_response(error, method),
            };
            let code = match &result {
                Ok(_) => "ok",
                Err(error) => error.wire().code,
            };
            crate::service::log_rpc_with_request(
                method,
                table_id,
                request_id,
                code,
                started.elapsed().as_millis(),
            );
            response
        };
    // Request-level failures have no decoded request to name a table or
    // request ID from, but they still get a log line: the RPC, the code
    // and the latency.
    let request_error = |code: &'static str| {
        crate::service::log_rpc_with_request(
            method,
            None,
            None,
            code,
            started.elapsed().as_millis(),
        );
    };

    if headers
        .get(PROTOCOL_VERSION)
        .is_some_and(|version| version != "1")
    {
        request_error("invalid_argument");
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_argument",
            "expected Connect protocol version 1",
            Some(error_info(method)),
        );
    }
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok());
    let request: Req = match content_type
        .and_then(|value| value.split(';').next())
        .map(str::trim)
    {
        Some("application/proto") => match Req::decode(body) {
            Ok(request) => request,
            Err(_) => {
                request_error("invalid_argument");
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_argument",
                    "invalid binary request",
                    Some(error_info(method)),
                );
            }
        },
        Some("application/json") => match protojson::decode::<Req>(&body) {
            Ok(request) => request,
            Err(_) => {
                request_error("invalid_argument");
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_argument",
                    "invalid JSON request",
                    Some(error_info(method)),
                );
            }
        },
        _ => {
            request_error("invalid_argument");
            return error(
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "invalid_argument",
                "expected application/proto or application/json",
                Some(error_info(method)),
            );
        }
    };
    let id = table_id(&request);
    let request_id = request_id(&request);
    let credential = bearer(&headers);
    let principal = match service.authenticate_with_refresh(credential).await {
        Ok(principal) => principal,
        Err(error) => {
            return respond(Err(error), id.as_deref(), request_id.as_deref());
        }
    };
    let result = run_service_call(move || call(&service, &principal, &request)).await;
    respond(result, id.as_deref(), request_id.as_deref())
}

// Store adapters can block. Keep service calls off the async executor,
// including when the server runs on a single worker.
async fn run_service_call<T: Send + 'static>(
    call: impl FnOnce() -> Result<T, ServiceError> + Send + 'static,
) -> Result<T, ServiceError> {
    tokio::task::spawn_blocking(call).await.map_err(|error| {
        crate::logging::log_blocking_worker_failure("http_service", &error);
        ServiceError::Unavailable("service worker failed".into())
    })?
}

async fn create_session<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, CreateSessionRequest, CreateSessionResponse>(
        state,
        headers,
        body,
        "CreateSession",
        |_| None,
        |request| Some(request.request_id.clone()),
        |service, principal, request| service.create_session(principal, request),
    )
    .await
}

async fn resolve_invite<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, ResolveInviteRequest, ResolveInviteResponse>(
        state,
        headers,
        body,
        "ResolveInvite",
        |_| None,
        |_| None,
        |service, principal, request| service.resolve_invite(principal, request),
    )
    .await
}

async fn join_session<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    // The guess buckets are per client IP (see `client_ip`); read the
    // header before `unary` takes the headers.
    let client_ip = client_ip(&headers);
    unary::<St, V, JoinSessionRequest, JoinSessionResponse>(
        state,
        headers,
        body,
        "JoinSession",
        |_| None,
        |request| Some(request.request_id.clone()),
        move |service, principal, request| service.join_session(principal, request, &client_ip),
    )
    .await
}

/// The client IP for the invite guess buckets (#73): the last entry
/// of `X-Forwarded-For`, else `"unknown"`. Cloud Run appends the
/// connecting IP to the end of the header, so the last entry is the
/// IP as seen by Cloud Run; a client can only prepend entries, never
/// forge or remove the trailing one — taking the first entry would
/// let an attacker pick a fresh bucket per guess (security.md F-02).
/// A header-less client shares the `"unknown"` bucket. Never logged.
fn client_ip(headers: &HeaderMap) -> String {
    headers
        .get(FORWARDED_FOR)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.rsplit(',').next())
        .map(str::trim)
        .filter(|last| !last.is_empty())
        .unwrap_or("unknown")
        .to_owned()
}

async fn get_session<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, GetSessionRequest, GetSessionResponse>(
        state,
        headers,
        body,
        "GetSession",
        |request| Some(request.session_id.clone()),
        |_| None,
        |service, principal, request| service.get_session(principal, request),
    )
    .await
}

async fn apply_command<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, ApplyCommandRequest, ApplyCommandResponse>(
        state,
        headers,
        body,
        "ApplyCommand",
        |request| Some(request.session_id.clone()),
        |request| Some(request.request_id.clone()),
        |service, principal, request| service.apply_command(principal, request),
    )
    .await
}

async fn read_events<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, ReadEventsRequest, ReadEventsResponse>(
        state,
        headers,
        body,
        "ReadEvents",
        |request| Some(request.session_id.clone()),
        |_| None,
        |service, principal, request| service.read_events(principal, request),
    )
    .await
}

async fn report_name<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, ReportNameRequest, ReportNameResponse>(
        state,
        headers,
        body,
        "ReportName",
        |request| Some(request.session_id.clone()),
        |request| Some(request.request_id.clone()),
        |service, principal, request| service.report_name(principal, request),
    )
    .await
}

async fn block_member<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, BlockMemberRequest, BlockMemberResponse>(
        state,
        headers,
        body,
        "BlockMember",
        |request| Some(request.session_id.clone()),
        |request| Some(request.request_id.clone()),
        |service, principal, request| service.block_member(principal, request),
    )
    .await
}

async fn unblock_member<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, UnblockMemberRequest, UnblockMemberResponse>(
        state,
        headers,
        body,
        "UnblockMember",
        |request| Some(request.session_id.clone()),
        |request| Some(request.request_id.clone()),
        |service, principal, request| service.unblock_member(principal, request),
    )
    .await
}

async fn list_my_sessions<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, ListMySessionsRequest, ListMySessionsResponse>(
        state,
        headers,
        body,
        "ListMySessions",
        |_| None,
        |_| None,
        |service, principal, request| service.list_my_sessions(principal, request),
    )
    .await
}

async fn list_hands<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, ListHandsRequest, ListHandsResponse>(
        state,
        headers,
        body,
        "ListHands",
        |request| Some(request.session_id.clone()),
        |_| None,
        |service, principal, request| service.list_hands(principal, request),
    )
    .await
}

async fn get_hand<St, V>(state: State<Service<St, V>>, headers: HeaderMap, body: Bytes) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, GetHandRequest, GetHandResponse>(
        state,
        headers,
        body,
        "GetHand",
        |request| Some(request.session_id.clone()),
        |_| None,
        |service, principal, request| service.get_hand(principal, request),
    )
    .await
}

async fn list_chip_entries<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, ListChipEntriesRequest, ListChipEntriesResponse>(
        state,
        headers,
        body,
        "ListChipEntries",
        |request| Some(request.session_id.clone()),
        |_| None,
        |service, principal, request| service.list_chip_entries(principal, request),
    )
    .await
}

async fn delete_account<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, DeleteAccountRequest, DeleteAccountResponse>(
        state,
        headers,
        body,
        "DeleteAccount",
        |_| None,
        |request| Some(request.request_id.clone()),
        |service, principal, request| service.delete_account(principal, request),
    )
    .await
}

async fn get_account_deletion_status<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, GetAccountDeletionStatusRequest, GetAccountDeletionStatusResponse>(
        state,
        headers,
        body,
        "GetAccountDeletionStatus",
        |_| None,
        |_| None,
        |service, principal, request| service.get_account_deletion_status(principal, request),
    )
    .await
}

async fn begin_account_link<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, BeginAccountLinkRequest, BeginAccountLinkResponse>(
        state,
        headers,
        body,
        "BeginAccountLink",
        |_| None,
        |request| Some(request.request_id.clone()),
        |service, principal, request| service.begin_account_link(principal, request),
    )
    .await
}

async fn resolve_account_link_conflict<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, ResolveAccountLinkConflictRequest, ResolveAccountLinkConflictResponse>(
        state,
        headers,
        body,
        "ResolveAccountLinkConflict",
        |request| Some(request.session_id.clone()),
        |request| Some(request.request_id.clone()),
        |service, principal, request| service.resolve_account_link_conflict(principal, request),
    )
    .await
}

async fn get_account_link_status<St, V>(
    state: State<Service<St, V>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response
where
    St: Store<SessionState, TableEvent, Principal> + Send + Sync + 'static,
    V: Verifier + Send + Sync + 'static,
{
    unary::<St, V, GetAccountLinkStatusRequest, GetAccountLinkStatusResponse>(
        state,
        headers,
        body,
        "GetAccountLinkStatus",
        |_| None,
        |_| None,
        |service, principal, request| service.get_account_link_status(principal, request),
    )
    .await
}

/// The `Authorization: Bearer <token>` credential, if present and well-formed.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    value.strip_prefix("Bearer ")
}

/// Encode a response in the request's content type.
fn encode_response<Resp: Message + dekki_proto::prost::Name>(
    headers: &HeaderMap,
    message: &Resp,
    method: &'static str,
) -> Response {
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(str::trim);
    match content_type {
        Some("application/json") => match protojson::encode(message) {
            Ok(body) => ([(CONTENT_TYPE, "application/json")], body).into_response(),
            Err(_) => error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
                "could not encode response",
                Some(error_info(method)),
            ),
        },
        _ => (
            [(CONTENT_TYPE, "application/proto")],
            message.encode_to_vec(),
        )
            .into_response(),
    }
}

/// The Connect JSON error envelope for a service failure.
fn service_error_response(service_error: &ServiceError, method: &'static str) -> Response {
    let wire = service_error.wire();
    let status =
        StatusCode::from_u16(wire.http_status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    error(
        status,
        wire.code,
        &service_error.to_string(),
        Some(service_error.error_info(method)),
    )
}

/// The `ErrorInfo` detail for a request-level failure on `method` (bad
/// protocol version, undecodable body, unsupported media type, unencodable
/// response). Same shape as [`ServiceError::error_info`]: domain
/// `dekki.card.v1`, reason unspecified, `method` in the metadata — this is
/// what the catalog route attached before the service routes generalized
/// `error` to take an optional detail.
fn error_info(method: &'static str) -> ErrorInfo {
    ErrorInfo {
        reason: ErrorReason::Unspecified as i32,
        domain: "dekki.card.v1".to_owned(),
        metadata: [("method".to_owned(), method.to_owned())].into(),
    }
}

fn error(
    status: StatusCode,
    code: &'static str,
    message: &str,
    info: Option<ErrorInfo>,
) -> Response {
    let mut details = vec![];
    if let Some(info) = info {
        details.push(json!({
            "type": "dekki.card.v1.ErrorInfo",
            "value": STANDARD_NO_PAD.encode(info.encode_to_vec()),
        }));
    }
    (
        status,
        Json(json!({"code": code, "message": message, "details": details})),
    )
        .into_response()
}
