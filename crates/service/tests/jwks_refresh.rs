//! Integration tests for in-process JWKS refresh (`#291`): the service
//! retries authentication once after a forced refresh serves a rotated
//! key set, and readiness reports unready until keys have ever loaded.
//!
//! The fetcher is injected, so no test touches the network: the
//! "rotated" JWKS is a second RSA key generated at test time.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use dekki_auth::{AuthError, IdentityPlatformVerifier, TestVerifier, Verifier};
use dekki_service::{
    Service, ServiceError,
    jwks_refresh::{FetchFn, FetchedJwks, JwksRefresher},
};
use dekki_store::MemoryStore;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::traits::PublicKeyParts;
use serde_json::{Value, json};

const PROJECT: &str = "dekki-test-project";
const KID: &str = "test-kid-1";
const ROTATED_KID: &str = "test-kid-2";

/// Real wall time: `Service::authenticate` verifies against the system
/// clock, so the test tokens must be minted around now, not a fixed
/// test instant.
fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

struct Rsa {
    pem: String,
    jwks: String,
}

/// One 2048-bit RSA key per test binary (keygen takes a few seconds).
fn rsa_key() -> &'static Rsa {
    static KEY: OnceLock<Rsa> = OnceLock::new();
    KEY.get_or_init(|| make_key(KID))
}

fn rsa_key_rotated() -> &'static Rsa {
    static KEY: OnceLock<Rsa> = OnceLock::new();
    KEY.get_or_init(|| make_key(ROTATED_KID))
}

fn make_key(kid: &str) -> Rsa {
    let private = rsa::RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap();
    let public = private.to_public_key();
    let jwks = json!({"keys": [{
        "kty": "RSA", "alg": "RS256", "use": "sig", "kid": kid,
        "n": base64_url_nopad::encode(&public.n().to_bytes_be()),
        "e": base64_url_nopad::encode(&public.e().to_bytes_be()),
    }]})
    .to_string();
    Rsa {
        pem: private
            .to_pkcs1_pem(rsa::pkcs1::LineEnding::LF)
            .unwrap()
            .to_string(),
        jwks,
    }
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

fn claims() -> Value {
    let now = now_s();
    json!({
        "iss": format!("https://securetoken.google.com/{PROJECT}"),
        "aud": PROJECT,
        "sub": "uid-123",
        "iat": now - 10,
        "exp": now + 3_600,
        "auth_time": now - 10,
        "firebase": {"sign_in_provider": "google.com"},
    })
}

fn sign_with(key: &Rsa, kid: &str) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.to_owned());
    encode(
        &header,
        &claims(),
        &EncodingKey::from_rsa_pem(key.pem.as_bytes()).unwrap(),
    )
    .unwrap()
}

fn verifier_with_first_key() -> IdentityPlatformVerifier {
    let v = IdentityPlatformVerifier::new(PROJECT);
    v.refresh(&rsa_key().jwks, Some("public, max-age=600"), now_s())
        .unwrap();
    v
}

/// A refresher whose fetch serves the rotated key set, counting calls.
fn rotated_refresher(
    verifier: &IdentityPlatformVerifier,
    calls: &std::sync::Arc<AtomicUsize>,
) -> std::sync::Arc<JwksRefresher> {
    let rotated_jwks = rsa_key_rotated().jwks.clone();
    let seen = std::sync::Arc::clone(calls);
    let fetch: FetchFn = std::sync::Arc::new(move |_| {
        seen.fetch_add(1, Ordering::SeqCst);
        Ok(FetchedJwks {
            body: rotated_jwks.clone(),
            cache_control: Some("public, max-age=600".to_owned()),
        })
    });
    std::sync::Arc::new(JwksRefresher::new(
        "https://example.com/jwks",
        std::sync::Arc::new(verifier.clone()),
        fetch,
    ))
}

#[tokio::test]
async fn authenticate_retries_once_after_a_forced_refresh() {
    let verifier = verifier_with_first_key();
    let calls = std::sync::Arc::new(AtomicUsize::new(0));
    let refresher = rotated_refresher(&verifier, &calls);
    let service = Service::new(MemoryStore::default(), verifier)
        .with_key_refresher(std::sync::Arc::clone(&refresher));

    // A token signed by the rotated kid fails against the first set.
    let rotated = sign_with(rsa_key_rotated(), ROTATED_KID);
    assert_eq!(
        service.authenticate(Some(&rotated)),
        Err(ServiceError::Unauthenticated(AuthError::UnknownKey))
    );

    // With the refresher attached, the same request forces one
    // refresh and retries: it verifies with no restart.
    let principal = service
        .authenticate_with_refresh(Some(&rotated))
        .await
        .expect("rotated token verifies after one forced refresh");
    assert_eq!(principal.subject, "uid-123");
    assert_eq!(calls.load(Ordering::SeqCst), 1, "exactly one fetch");

    // A second unknown kid inside the spacing window does not fetch
    // again: the forced refresh is refused, the retry fails.
    let unknown = sign_with(rsa_key_rotated(), "test-kid-3");
    assert_eq!(
        service.authenticate_with_refresh(Some(&unknown)).await,
        Err(ServiceError::Unauthenticated(AuthError::UnknownKey))
    );
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "no second fetch inside the spacing window"
    );
}

#[tokio::test]
async fn authenticate_without_a_refresher_fails_on_unknown_kid() {
    let verifier = verifier_with_first_key();
    let service = Service::new(MemoryStore::default(), verifier);
    let rotated = sign_with(rsa_key_rotated(), ROTATED_KID);
    assert_eq!(
        service.authenticate_with_refresh(Some(&rotated)).await,
        Err(ServiceError::Unauthenticated(AuthError::UnknownKey)),
        "no refresher attached, so no forced refresh runs"
    );
}

#[test]
fn readiness_reports_unready_until_keys_have_ever_loaded() {
    let verifier = IdentityPlatformVerifier::new(PROJECT);
    let service = Service::new(MemoryStore::default(), verifier);
    assert!(
        matches!(service.ready(), Err(ServiceError::Unavailable(_))),
        "no keys have ever loaded"
    );

    let verifier = verifier_with_first_key();
    let service = Service::new(MemoryStore::default(), verifier);
    assert!(service.ready().is_ok(), "keys loaded: ready");

    // The test verifier is always ready: it has fixed keys.
    let service = Service::new(MemoryStore::default(), TestVerifier);
    assert!(service.ready().is_ok());
}

#[test]
fn every_verifier_reports_keys_ready_through_the_trait() {
    assert!(TestVerifier.keys_ready());
    assert!(!IdentityPlatformVerifier::new(PROJECT).keys_ready());
    assert!(verifier_with_first_key().keys_ready());
}
