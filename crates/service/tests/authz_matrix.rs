//! Authorization matrix (role x RPC) over the real HTTP router (#122,
//! docs/security.md).
//!
//! Roles: owner (creator, also host until #60 lands), stranger (an
//! authenticated principal who is not a member), unauthenticated (no
//! credential), and retired (a member who left; history reads only).
//! Every member-only RPC must answer 401 without a credential and 403
//! for a stranger, and must never leak a hand-existence oracle: a
//! stranger asking for an unknown hand gets 403, not 404.
//!
//! The member-vs-host column is deliberately absent: until `JoinSession`
//! lands (#60) the only member is the owner, so no test can distinguish
//! a plain member from the host. Extend this matrix when the second
//! member exists.

use axum::{
    Router,
    body::Body,
    http::{HeaderValue, Request, StatusCode, header::CONTENT_TYPE},
};
use dekki_auth::TestVerifier;
use dekki_proto::{
    prost::Message,
    v1::{
        ApplyCommandRequest, BlockMemberRequest, GetHandRequest, GetRuleCatalogRequest,
        GetSessionRequest, JoinSessionRequest, ListChipEntriesRequest, ListHandsRequest,
        ListMySessionsRequest, ReadEventsRequest, ReportNameRequest, ReportReason,
        ResolveInviteRequest, UnblockMemberRequest, apply_command_request,
    },
};
use dekki_service::{
    Service,
    http::{catalog_router, health_router, service_router},
};
use dekki_store::MemoryStore;
use tower::ServiceExt;

const ORIGIN: &str = "http://localhost:8081";
const OWNER: &str = "test:owner";
const STRANGER: &str = "test:guest";

const PREFIX: &str = "/dekki.card.v1.CardTableService";

fn router() -> Router {
    let service = Service::new(MemoryStore::default(), TestVerifier);
    catalog_router(HeaderValue::from_static(ORIGIN))
        .merge(service_router(
            service.clone(),
            HeaderValue::from_static(ORIGIN),
        ))
        .merge(health_router(service))
}

async fn call(router: Router, path: &str, token: Option<&str>, body: Vec<u8>) -> StatusCode {
    let mut request = Request::builder()
        .method("POST")
        .uri(path)
        .header(CONTENT_TYPE, "application/proto")
        .header("connect-protocol-version", "1")
        .body(Body::from(body))
        .expect("request builds");
    if let Some(token) = token {
        request.headers_mut().insert(
            axum::http::header::AUTHORIZATION,
            format!("Bearer {token}").parse().expect("token header"),
        );
    }
    router
        .oneshot(request)
        .await
        .expect("router responds")
        .status()
}

async fn create_session(router: Router, request_id: &str) -> String {
    use dekki_proto::v1::{CreateSessionRequest, CreateSessionResponse};
    let mut request = Request::builder()
        .method("POST")
        .uri(format!("{PREFIX}/CreateSession"))
        .header(CONTENT_TYPE, "application/proto")
        .header("connect-protocol-version", "1")
        .body(Body::from(
            CreateSessionRequest {
                request_id: request_id.to_owned(),
                title: "Matrix game".to_owned(),
                display_name: "Owner".to_owned(),
            }
            .encode_to_vec(),
        ))
        .expect("request builds");
    request.headers_mut().insert(
        axum::http::header::AUTHORIZATION,
        format!("Bearer {OWNER}").parse().expect("token header"),
    );
    let response = router.oneshot(request).await.expect("router responds");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body reads")
        .to_vec();
    let created = CreateSessionResponse::decode(bytes.as_slice()).expect("response decodes");
    created
        .session
        .expect("create returns a session")
        .session_id
}

fn set_ready(session_id: &str, request_id: &str, version: u64) -> ApplyCommandRequest {
    ApplyCommandRequest {
        session_id: session_id.to_owned(),
        request_id: request_id.to_owned(),
        expected_state_version: version,
        authority_epoch: 0,
        expected_turn_token: 0,
        command: Some(apply_command_request::Command::SetReady(
            dekki_proto::v1::SetReady { ready: true },
        )),
    }
}

#[tokio::test]
async fn authz_matrix_member_rpcs() {
    let app = router();
    let session_id = create_session(app.clone(), "123e4567-e89b-12d3-a456-426614174000").await;

    // GetSession: owner reads, stranger is refused, no credential is 401.
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/GetSession"),
            Some(OWNER),
            GetSessionRequest {
                session_id: session_id.clone(),
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/GetSession"),
            Some(STRANGER),
            GetSessionRequest {
                session_id: session_id.clone(),
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/GetSession"),
            None,
            GetSessionRequest {
                session_id: session_id.clone(),
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::UNAUTHORIZED
    );

    // ApplyCommand: owner applies, stranger is refused before anything
    // commits, no credential is 401. The fresh session is version 1:
    // the mint commit lands with the create.
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/ApplyCommand"),
            Some(OWNER),
            set_ready(&session_id, "123e4567-e89b-12d3-a456-426614174001", 1,).encode_to_vec(),
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/ApplyCommand"),
            Some(STRANGER),
            set_ready(&session_id, "123e4567-e89b-12d3-a456-426614174002", 2,).encode_to_vec(),
        )
        .await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/ApplyCommand"),
            None,
            set_ready(&session_id, "123e4567-e89b-12d3-a456-426614174003", 2,).encode_to_vec(),
        )
        .await,
        StatusCode::UNAUTHORIZED
    );

    // ReadEvents: same shape as GetSession.
    for (token, expected) in [
        (Some(OWNER), StatusCode::OK),
        (Some(STRANGER), StatusCode::FORBIDDEN),
        (None, StatusCode::UNAUTHORIZED),
    ] {
        assert_eq!(
            call(
                app.clone(),
                &format!("{PREFIX}/ReadEvents"),
                token,
                ReadEventsRequest {
                    session_id: session_id.clone(),
                    after_cursor: 0,
                    limit: 10,
                }
                .encode_to_vec(),
            )
            .await,
            expected,
            "ReadEvents as {token:?}"
        );
    }

    // ReportName: owner files, stranger is refused, no credential is 401.
    for (token, expected) in [
        (Some(OWNER), StatusCode::OK),
        (Some(STRANGER), StatusCode::FORBIDDEN),
        (None, StatusCode::UNAUTHORIZED),
    ] {
        assert_eq!(
            call(
                app.clone(),
                &format!("{PREFIX}/ReportName"),
                token,
                ReportNameRequest {
                    session_id: session_id.clone(),
                    request_id: "123e4567-e89b-12d3-a456-426614174010".to_owned(),
                    reported_member_id: String::new(),
                    reason: ReportReason::OffensiveName as i32,
                    detail: "test report".to_owned(),
                }
                .encode_to_vec(),
            )
            .await,
            expected,
            "ReportName as {token:?}"
        );
    }

    // BlockMember / UnblockMember (#71): the caller must be an active
    // member before the target is even resolved, so a stranger gets
    // 403 and no credential 401; the owner naming a member who is not
    // on the table gets 400 (this matrix has no second member to
    // block — the service tests cover the success path).
    for (token, expected) in [
        (Some(OWNER), StatusCode::BAD_REQUEST),
        (Some(STRANGER), StatusCode::FORBIDDEN),
        (None, StatusCode::UNAUTHORIZED),
    ] {
        assert_eq!(
            call(
                app.clone(),
                &format!("{PREFIX}/BlockMember"),
                token,
                BlockMemberRequest {
                    session_id: session_id.clone(),
                    request_id: "123e4567-e89b-12d3-a456-426614174011".to_owned(),
                    member_id: "2".to_owned(),
                }
                .encode_to_vec(),
            )
            .await,
            expected,
            "BlockMember as {token:?}"
        );
        assert_eq!(
            call(
                app.clone(),
                &format!("{PREFIX}/UnblockMember"),
                token,
                UnblockMemberRequest {
                    session_id: session_id.clone(),
                    request_id: "123e4567-e89b-12d3-a456-426614174012".to_owned(),
                    member_id: "2".to_owned(),
                }
                .encode_to_vec(),
            )
            .await,
            expected,
            "UnblockMember as {token:?}"
        );
    }

    // History reads: owner reads, stranger is refused, no credential
    // is 401. GetHand for an unknown hand is 404 for the owner, never
    // a hand-existence oracle for the stranger.
    for (token, expected) in [
        (Some(OWNER), StatusCode::OK),
        (Some(STRANGER), StatusCode::FORBIDDEN),
        (None, StatusCode::UNAUTHORIZED),
    ] {
        assert_eq!(
            call(
                app.clone(),
                &format!("{PREFIX}/ListHands"),
                token,
                ListHandsRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 10,
                }
                .encode_to_vec(),
            )
            .await,
            expected,
            "ListHands as {token:?}"
        );
        assert_eq!(
            call(
                app.clone(),
                &format!("{PREFIX}/ListChipEntries"),
                token,
                ListChipEntriesRequest {
                    session_id: session_id.clone(),
                    page_token: String::new(),
                    page_size: 10,
                }
                .encode_to_vec(),
            )
            .await,
            expected,
            "ListChipEntries as {token:?}"
        );
    }
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/GetHand"),
            Some(OWNER),
            GetHandRequest {
                session_id: session_id.clone(),
                hand_id: "no-such-hand".to_owned(),
                page_token: String::new(),
                page_size: 10,
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/GetHand"),
            Some(STRANGER),
            GetHandRequest {
                session_id: session_id.clone(),
                hand_id: "no-such-hand".to_owned(),
                page_token: String::new(),
                page_size: 10,
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/GetHand"),
            None,
            GetHandRequest {
                session_id: session_id.clone(),
                hand_id: "no-such-hand".to_owned(),
                page_token: String::new(),
                page_size: 10,
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn authz_matrix_create_is_open_to_any_authenticated_principal() {
    // Creating a session creates an empty table owned by the caller, not
    // access to anyone else's, so any authenticated principal may do it.
    use dekki_proto::v1::CreateSessionRequest;
    let app = router();
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/CreateSession"),
            Some(STRANGER),
            CreateSessionRequest {
                request_id: "123e4567-e89b-12d3-a456-426614174020".to_owned(),
                title: "Stranger game".to_owned(),
                display_name: "Guest".to_owned(),
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/CreateSession"),
            None,
            CreateSessionRequest {
                request_id: "123e4567-e89b-12d3-a456-426614174021".to_owned(),
                title: "Anonymous game".to_owned(),
                display_name: "Nobody".to_owned(),
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn authz_matrix_invites_authenticate_before_answering() {
    // ResolveInvite and JoinSession are live (#73), but they still
    // authenticate first: 400 for an unknown code with any credential,
    // 401 without one. The 400 must not leak whether the code exists.
    let app = router();
    let _ = create_session(app.clone(), "123e4567-e89b-12d3-a456-426614174030").await;
    for (path, body) in [
        (
            format!("{PREFIX}/ResolveInvite"),
            ResolveInviteRequest {
                join_code: "ABCD-EFGH".to_owned(),
            }
            .encode_to_vec(),
        ),
        (
            format!("{PREFIX}/JoinSession"),
            JoinSessionRequest {
                request_id: "123e4567-e89b-12d3-a456-426614174031".to_owned(),
                join_code: "ABCD-EFGH".to_owned(),
                display_name: "Joiner".to_owned(),
            }
            .encode_to_vec(),
        ),
    ] {
        for (token, expected) in [
            (Some(OWNER), StatusCode::BAD_REQUEST),
            (Some(STRANGER), StatusCode::BAD_REQUEST),
            (None, StatusCode::UNAUTHORIZED),
        ] {
            assert_eq!(
                call(app.clone(), &path, token, body.clone()).await,
                expected,
                "{path} as {token:?}"
            );
        }
    }
}

#[tokio::test]
async fn authz_matrix_list_my_sessions_is_caller_scoped() {
    // ListMySessions takes no session ID: it lists the caller's own
    // tables, so any credential gets 200 (a stranger an empty list) and
    // no credential gets 401. Contents are covered by the service tests
    // in `crates/service/src/history/mod.rs`.
    let app = router();
    let _ = create_session(app.clone(), "123e4567-e89b-12d3-a456-426614174032").await;
    let body = ListMySessionsRequest {
        page_token: String::new(),
        page_size: 10,
    }
    .encode_to_vec();
    for (token, expected) in [
        (Some(OWNER), StatusCode::OK),
        (Some(STRANGER), StatusCode::OK),
        (None, StatusCode::UNAUTHORIZED),
    ] {
        assert_eq!(
            call(
                app.clone(),
                &format!("{PREFIX}/ListMySessions"),
                token,
                body.clone()
            )
            .await,
            expected,
            "ListMySessions as {token:?}"
        );
    }
}

#[tokio::test]
async fn authz_matrix_catalog_is_public_by_design() {
    // GetRuleCatalog is the one public RPC: the rules catalog carries no
    // table data and needs no credential.
    let app = router();
    for token in [Some(OWNER), Some(STRANGER), None] {
        assert_eq!(
            call(
                app.clone(),
                &format!("{PREFIX}/GetRuleCatalog"),
                token,
                GetRuleCatalogRequest {}.encode_to_vec(),
            )
            .await,
            StatusCode::OK,
            "GetRuleCatalog as {token:?}"
        );
    }
}

#[tokio::test]
async fn authz_matrix_owner_cannot_leave() {
    // The owner cannot leave their own table (`leave` refuses the owner
    // in `crates/table/src/lifecycle/membership.rs`), so no retired
    // member can be constructed over HTTP yet: the only member is the
    // owner. The retired column of the matrix is therefore covered one
    // layer down, by the service-layer unit test
    // `retired_member_keeps_history_access_but_not_live_access` in
    // `crates/service/src/history/mod.rs`, which joins and retires a
    // guest directly against the machine. This test pins the rule the
    // HTTP layer can reach: the owner's LeaveSession is refused, and
    // the owner keeps access afterwards.
    let app = router();
    let session_id = create_session(app.clone(), "123e4567-e89b-12d3-a456-426614174040").await;

    let leave = ApplyCommandRequest {
        session_id: session_id.clone(),
        request_id: "123e4567-e89b-12d3-a456-426614174041".to_owned(),
        // The fresh session is version 1: the mint commit lands with
        // the create.
        expected_state_version: 1,
        authority_epoch: 0,
        expected_turn_token: 0,
        command: Some(apply_command_request::Command::LeaveSession(
            dekki_proto::v1::Empty {},
        )),
    };
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/ApplyCommand"),
            Some(OWNER),
            leave.encode_to_vec(),
        )
        .await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(
            app.clone(),
            &format!("{PREFIX}/GetSession"),
            Some(OWNER),
            GetSessionRequest {
                session_id: session_id.clone(),
            }
            .encode_to_vec(),
        )
        .await,
        StatusCode::OK
    );
}
