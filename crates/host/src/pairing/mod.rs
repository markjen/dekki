//! Local principal issuance: the pairing endpoint (#95).
//!
//! A client that discovers the host over mDNS pairs with it by
//! presenting the local code its owner shows. The daemon checks the
//! code (constant-time, against the persisted code) and issues a
//! signed reconnect credential: an EdDSA JWT (`iss =
//! dekki-host:<fingerprint>`, `aud = dekki-local`, `sub = <local
//! principal ID>`) from [`dekki_auth::LocalCredentialIssuer`]. The
//! client keeps it in secure storage and presents it as a bearer
//! token on reconnect; the service verifies it with
//! [`dekki_auth::LocalHostVerifier`].
//!
//! The code is the pairing secret, so wrong guesses are rate-limited
//! in memory: ten failures in a rolling hour locks pairing for an
//! hour, mirroring the invite limits in `docs/architecture.md`. The
//! lock is per-process and resets on restart, which is acceptable for
//! a pairing secret with 40 bits of entropy: the window still bounds
//! an online guessing run against one daemon lifetime.
//!
//! The pairing routes live on the same HTTPS listener as the table
//! service, behind the same CORS origin. They are not part of the
//! Connect API: `POST /local/v1/pair` takes JSON and answers JSON.
//!
//! Pairing trust (#103) has two paths, both documented in
//! `docs/local-host.md`: the QR payload ([`qr::QrPayload`], endpoint
//! plus fingerprint plus code) and the short authentication string
//! ([`sas::short_auth_string`], compared on both screens). The local
//! code alone never authenticates the host.

pub mod qr;
pub mod sas;

pub use qr::{QrPayload, lan_endpoint, qr_host};
pub use sas::{sas_matches, short_auth_string};

use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::{
    Json, Router,
    http::{HeaderValue, Method, StatusCode, header::AUTHORIZATION},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use dekki_auth::{AuthError, LocalCredentialIssuer};
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower_http::cors::CorsLayer;

use crate::code::LocalCode;
use crate::key::HostKey;

/// How long a reconnect credential stays valid: 30 days.
pub const CREDENTIAL_TTL_S: u64 = 30 * 24 * 60 * 60;

/// Failed pairing guesses that lock the endpoint, per rolling hour.
pub const MAX_PAIR_FAILURES: u32 = 10;

/// How long a pairing lockout lasts.
pub const PAIR_LOCKOUT: Duration = Duration::from_secs(60 * 60);

/// State for the pairing routes: the host identity and the failure
/// guard. Cheap to clone: the key and code are small, the guard is one
/// mutex.
#[derive(Clone)]
pub struct Pairing {
    key: HostKey,
    code: LocalCode,
    guard: std::sync::Arc<Mutex<PairGuard>>,
}

impl Pairing {
    /// Build pairing state for `key` and `code`.
    #[must_use]
    pub fn new(key: HostKey, code: LocalCode) -> Self {
        Self {
            key,
            code,
            guard: std::sync::Arc::new(Mutex::new(PairGuard::new())),
        }
    }

    /// The host fingerprint, for the info endpoint.
    #[must_use]
    pub fn fingerprint(&self) -> String {
        self.key.fingerprint()
    }

    /// The short authentication string for this host: what the host
    /// owner shows and the client compares before pairing (#103).
    #[must_use]
    pub fn sas(&self) -> String {
        sas::short_auth_string(&self.key.fingerprint())
            .expect("the fingerprint is always 64 lowercase hex")
    }

    /// The QR payload for this host on `host:port` (#103).
    ///
    /// # Errors
    ///
    /// [`HostError`] when the payload cannot be built from the host
    /// identity (unreachable for a loaded key and code).
    pub fn qr_payload(&self, host: &str) -> Result<QrPayload, crate::error::HostError> {
        QrPayload::new(host, &self.key.fingerprint(), &self.code.for_sharing())
    }

    /// Issue a reconnect credential for local principal `subject`.
    ///
    /// # Errors
    ///
    /// [`AuthError::InvalidSubject`] for an empty or oversized subject,
    /// or [`AuthError::InvalidKey`] when signing fails.
    pub fn issue_credential(&self, subject: &str, ttl_s: u64) -> Result<String, AuthError> {
        let now_s = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        self.key.issuer().issue(subject, now_s, ttl_s)
    }
}

/// The pairing failure window: timestamps of recent failures plus the
/// lockout deadline. All state is process-local.
#[derive(Debug)]
struct PairGuard {
    failures: Vec<Instant>,
    locked_until: Option<Instant>,
}

impl PairGuard {
    fn new() -> Self {
        Self {
            failures: Vec::new(),
            locked_until: None,
        }
    }

    /// Whether pairing is locked right now.
    fn locked(&mut self) -> bool {
        let now = Instant::now();
        if let Some(until) = self.locked_until
            && now < until
        {
            return true;
        }
        self.locked_until = None;
        self.failures
            .retain(|at| now.duration_since(*at) < Duration::from_secs(3_600));
        false
    }

    /// Record a failed guess; lock when the window is full.
    fn record_failure(&mut self) {
        let now = Instant::now();
        self.failures
            .retain(|at| now.duration_since(*at) < Duration::from_secs(3_600));
        self.failures.push(now);
        if self.failures.len() >= MAX_PAIR_FAILURES as usize {
            self.locked_until = Some(now + PAIR_LOCKOUT);
            self.failures.clear();
        }
    }
}

/// The pairing router: `POST /local/v1/pair` and `GET /local/v1/info`,
/// behind the same CORS origin as the table service. The handlers close
/// over the [`Pairing`] state instead of using axum `State`, so this
/// router stays stateless and merges with the service router.
pub fn pairing_router(pairing: Pairing, origin: HeaderValue) -> Router {
    let pair_state = pairing.clone();
    let info_state = pairing;
    Router::new()
        .route(
            "/local/v1/pair",
            post(|Json(request): Json<PairRequest>| pair(pair_state, request)),
        )
        .route("/local/v1/info", get(|| info(info_state)))
        .layer(
            CorsLayer::new()
                .allow_origin(origin)
                .allow_methods([Method::POST, Method::GET])
                .allow_headers([AUTHORIZATION, axum::http::header::CONTENT_TYPE]),
        )
}

/// The pairing request: the local code and the principal ID the client
/// wants credentials for.
#[derive(Deserialize)]
struct PairRequest {
    code: String,
    subject: String,
}

/// The pairing response: the reconnect credential and its lifetime.
#[derive(Serialize)]
struct PairResponse {
    credential: String,
    expires_in_s: u64,
}

/// The info response: the host fingerprint, for clients confirming the
/// host they paired with. The local code is never served.
#[derive(Serialize)]
struct InfoResponse {
    fingerprint: String,
    service: &'static str,
}

async fn pair(pairing: Pairing, request: PairRequest) -> Response {
    let locked = pairing
        .guard
        .lock()
        .map(|mut guard| guard.locked())
        .unwrap_or(false);
    if locked {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(
                json!({"code": "resource_exhausted", "message": "pairing locked; try again later"}),
            ),
        )
            .into_response();
    }
    if !pairing.code.matches(&request.code) {
        if let Ok(mut guard) = pairing.guard.lock() {
            guard.record_failure();
        }
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"code": "unauthenticated", "message": "wrong local code"})),
        )
            .into_response();
    }
    match pairing.issue_credential(&request.subject, CREDENTIAL_TTL_S) {
        Ok(credential) => (
            StatusCode::OK,
            Json(PairResponse {
                credential,
                expires_in_s: CREDENTIAL_TTL_S,
            }),
        )
            .into_response(),
        Err(AuthError::InvalidSubject) => (
            StatusCode::BAD_REQUEST,
            Json(json!({"code": "invalid_argument", "message": "subject must be non-empty and at most 128 bytes"})),
        )
            .into_response(),
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({"code": "internal", "message": "could not issue a credential"})),
        )
            .into_response(),
    }
}

async fn info(pairing: Pairing) -> Response {
    (
        StatusCode::OK,
        Json(InfoResponse {
            fingerprint: pairing.fingerprint(),
            service: "dekki-host",
        }),
    )
        .into_response()
}

/// Issue a credential directly from a host key, for the operator CLI:
/// the same issuer the pairing endpoint uses, without the code check.
/// The operator holds the data directory, so no code is needed.
///
/// # Errors
///
/// [`AuthError`] for an empty or oversized subject, or when signing fails.
pub fn issue_for_operator(
    key: &HostKey,
    subject: &str,
    now_s: u64,
    ttl_s: u64,
) -> Result<String, AuthError> {
    LocalCredentialIssuer::new(key.pkcs8_der(), key.public_key()).issue(subject, now_s, ttl_s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    use axum::body::Body;
    use axum::http::Request;
    use dekki_auth::{LocalHostVerifier, Verifier};
    use tower::ServiceExt;

    fn pairing() -> Pairing {
        Pairing::new(
            HostKey::generate().expect("key generation"),
            LocalCode::generate().expect("code generation"),
        )
    }

    fn origin() -> HeaderValue {
        HeaderValue::from_static("http://localhost:8081")
    }

    #[tokio::test]
    async fn pair_issues_a_verifiable_credential() {
        let state = pairing();
        let code = state.code.for_sharing();
        let app = pairing_router(state.clone(), origin());
        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/local/v1/pair")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_vec(&json!({"code": code, "subject": "alice"})).unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap(),
        )
        .unwrap();
        let credential = body["credential"].as_str().expect("credential");
        assert_eq!(body["expires_in_s"], CREDENTIAL_TTL_S);
        let verifier = LocalHostVerifier::new(state.key.public_key());
        let now_s = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_secs();
        let principal = verifier.verify(credential, now_s).expect("verify");
        assert_eq!(principal.subject, "alice");
        assert_eq!(
            principal.issuer,
            format!("dekki-host:{}", state.key.fingerprint())
        );
    }

    #[tokio::test]
    async fn wrong_code_is_unauthenticated_and_locks_after_ten() {
        let state = pairing();
        let app = pairing_router(state.clone(), origin());
        for _ in 0..MAX_PAIR_FAILURES {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(Method::POST)
                        .uri("/local/v1/pair")
                        .header("content-type", "application/json")
                        .body(Body::from(
                            serde_json::to_vec(&json!({"code": "0000-0000", "subject": "alice"}))
                                .unwrap(),
                        ))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        }
        // The eleventh attempt — even with the right code — is locked.
        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/local/v1/pair")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::to_vec(
                            &json!({"code": state.code.for_sharing(), "subject": "alice"}),
                        )
                        .unwrap(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn info_serves_the_fingerprint_but_never_the_code() {
        let state = pairing();
        let code = state.code.for_sharing();
        let app = pairing_router(state.clone(), origin());
        let response = app
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/local/v1/info")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body: serde_json::Value = serde_json::from_slice(
            &axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap(),
        )
        .unwrap();
        assert_eq!(body["fingerprint"], state.key.fingerprint());
        assert!(
            !body.to_string().contains(&code),
            "the code is never served"
        );
    }
}
