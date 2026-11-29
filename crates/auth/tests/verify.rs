//! End-to-end verifier tests with keys generated at test time (no private
//! key material is committed).

use std::sync::OnceLock;

use dekki_auth::{
    AuthError, IdentityPlatformVerifier, KeyCache, LocalCredentialIssuer, LocalHostVerifier,
    PrincipalKind, TestVerifier, host_fingerprint,
};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use proptest::prelude::*;
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::traits::PublicKeyParts;
use serde_json::json;

const PROJECT: &str = "dekki-test-project";
const KID: &str = "test-kid-1";
const NOW: u64 = 1_800_000_000;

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

fn cache() -> KeyCache {
    let mut c = KeyCache::default();
    c.replace(&rsa_key().jwks, Some("public, max-age=600"), NOW)
        .unwrap();
    c
}

fn claims() -> serde_json::Value {
    json!({
        "iss": format!("https://securetoken.google.com/{PROJECT}"),
        "aud": PROJECT,
        "sub": "uid-123",
        "iat": NOW - 10,
        "exp": NOW + 3_600,
        "auth_time": NOW - 10,
        "firebase": {"sign_in_provider": "google.com"},
    })
}

fn sign(claims: &serde_json::Value, kid: Option<&str>) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = kid.map(str::to_owned);
    encode(
        &header,
        claims,
        &EncodingKey::from_rsa_pem(rsa_key().pem.as_bytes()).unwrap(),
    )
    .unwrap()
}

fn verifier() -> IdentityPlatformVerifier {
    IdentityPlatformVerifier::new(PROJECT)
}

#[test]
fn a_valid_account_token_verifies() {
    let p = verifier()
        .verify(&sign(&claims(), Some(KID)), &cache(), NOW)
        .unwrap();
    assert_eq!(p.subject, "uid-123");
    assert_eq!(
        p.issuer,
        "https://securetoken.google.com/dekki-test-project"
    );
    assert_eq!(
        p.kind,
        PrincipalKind::Account {
            provider: "google.com".into()
        }
    );
    assert_eq!(verifier().audience(), PROJECT);
}

#[test]
fn an_anonymous_token_is_a_guest() {
    let mut c = claims();
    c["firebase"]["sign_in_provider"] = json!("anonymous");
    let p = verifier()
        .verify(&sign(&c, Some(KID)), &cache(), NOW)
        .unwrap();
    assert_eq!(p.kind, PrincipalKind::Guest);
}

#[test]
fn each_claim_check_rejects() {
    let v = verifier();
    let k = cache();
    let with = |key: &str, value: serde_json::Value| {
        let mut c = claims();
        c[key] = value;
        sign(&c, Some(KID))
    };
    let cases = [
        (with("exp", json!(NOW - 61)), AuthError::Expired),
        (with("iat", json!(NOW + 61)), AuthError::NotYetValid),
        (with("auth_time", json!(NOW + 61)), AuthError::NotYetValid),
        (with("aud", json!("someone-else")), AuthError::WrongAudience),
        (
            with("iss", json!("https://securetoken.google.com/other")),
            AuthError::WrongIssuer,
        ),
        (with("sub", json!("")), AuthError::InvalidSubject),
        (
            with("sub", json!("x".repeat(129))),
            AuthError::InvalidSubject,
        ),
    ];
    for (token, want) in cases {
        assert_eq!(v.verify(&token, &k, NOW), Err(want.clone()), "{want:?}");
    }
    assert!(
        v.verify(&with("exp", json!(NOW - 59)), &k, NOW).is_ok(),
        "within skew"
    );
}

#[test]
fn keys_algorithms_and_signatures_are_enforced() {
    let v = verifier();
    let k = cache();
    assert_eq!(v.verify("", &k, NOW), Err(AuthError::Missing));
    assert_eq!(v.verify("not.a.jwt", &k, NOW), Err(AuthError::Malformed));
    assert_eq!(
        v.verify(&sign(&claims(), Some("rotated-kid")), &k, NOW),
        Err(AuthError::UnknownKey)
    );
    assert_eq!(
        v.verify(&sign(&claims(), None), &k, NOW),
        Err(AuthError::UnknownKey)
    );
    let hs = encode(
        &Header::new(Algorithm::HS256),
        &claims(),
        &EncodingKey::from_secret(b"guessable"),
    )
    .unwrap();
    assert_eq!(v.verify(&hs, &k, NOW), Err(AuthError::WrongAlgorithm));
    let token = sign(&claims(), Some(KID));
    let (head, sig) = token.rsplit_once('.').unwrap();
    let flipped = if sig.starts_with('A') { "B" } else { "A" };
    let tampered = format!("{head}.{flipped}{}", &sig[1..]);
    assert_eq!(v.verify(&tampered, &k, NOW), Err(AuthError::BadSignature));
}

#[test]
fn the_key_cache_follows_max_age() {
    let k = cache();
    assert!(!k.is_stale(NOW + 599));
    assert!(k.is_stale(NOW + 600));
    let mut default_age = KeyCache::default();
    default_age.replace(&rsa_key().jwks, None, NOW).unwrap();
    assert!(!default_age.is_stale(NOW + 3_599));
    assert!(default_age.is_stale(NOW + 3_600));
}

#[test]
fn errors_never_echo_the_credential() {
    let token = sign(&claims(), Some("rotated-kid"));
    let err = verifier().verify(&token, &cache(), NOW).unwrap_err();
    let shown = format!("{err} {err:?} {:?}", cache());
    assert!(
        !shown.contains(&token) && !shown.contains("uid-123"),
        "{shown}"
    );
}

fn ed25519() -> (Vec<u8>, Vec<u8>) {
    use ring::signature::KeyPair;
    let rng = ring::rand::SystemRandom::new();
    let pkcs8 = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng).unwrap();
    let pair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).unwrap();
    (pkcs8.as_ref().to_vec(), pair.public_key().as_ref().to_vec())
}

#[test]
fn local_credentials_round_trip_and_pin_the_host() {
    let (private, public) = ed25519();
    let issuer = LocalCredentialIssuer::new(&private, &public);
    let verifier = LocalHostVerifier::new(&public);
    let token = issuer.issue("local-7", NOW, 86_400).unwrap();
    let p = verifier.verify(&token, NOW + 10).unwrap();
    assert_eq!(
        (p.subject.as_str(), &p.kind),
        ("local-7", &PrincipalKind::LocalMember)
    );
    assert_eq!(
        verifier.issuer(),
        format!("dekki-host:{}", host_fingerprint(&public))
    );
    assert_eq!(host_fingerprint(&public).len(), 64);

    assert_eq!(
        verifier.verify(&token, NOW + 86_400 + 60),
        Err(AuthError::Expired)
    );
    let (_, other_public) = ed25519();
    let impostor = LocalHostVerifier::new(&other_public);
    assert!(
        matches!(
            impostor.verify(&token, NOW),
            Err(AuthError::WrongIssuer | AuthError::BadSignature)
        ),
        "another host's verifier must refuse"
    );
    assert_eq!(issuer.issue("", NOW, 1), Err(AuthError::InvalidSubject));
    assert!(!format!("{issuer:?} {verifier:?}").contains("PRIVATE"));
}

#[test]
fn test_principals_parse() {
    let v = TestVerifier;
    assert_eq!(
        v.verify("test-guest:g1").unwrap().kind,
        PrincipalKind::Guest
    );
    assert!(matches!(
        v.verify("test:alice").unwrap().kind,
        PrincipalKind::Account { .. }
    ));
    assert_eq!(v.verify("bearer xyz"), Err(AuthError::Malformed));
    assert_eq!(v.verify("test:"), Err(AuthError::InvalidSubject));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn arbitrary_input_never_panics_or_verifies(token in ".{0,300}") {
        let k = cache();
        prop_assert!(verifier().verify(&token, &k, NOW).is_err());
        let (_, public) = ed25519();
        prop_assert!(LocalHostVerifier::new(&public).verify(&token, NOW).is_err());
    }
}
