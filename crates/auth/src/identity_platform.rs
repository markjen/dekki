//! Identity Platform (Firebase Auth) ID token verification.
//!
//! Tokens are RS256 JWTs signed by Google's rotating `securetoken` keys,
//! published as a JWK set at
//! `https://www.googleapis.com/service_accounts/v1/jwk/securetoken@system.gserviceaccount.com`
//! with a `Cache-Control: max-age` header. The service fetches that set and
//! hands it to [`KeyCache::replace`]; this module never does I/O.

use std::collections::BTreeMap;

use jsonwebtoken::jwk::JwkSet;
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header};
use serde::Deserialize;

use crate::{
    AuthError, Principal, PrincipalKind, Verifier, check_subject, check_times, map_jwt_error,
};

/// Default lifetime for a key set fetched without a usable `max-age`.
const DEFAULT_MAX_AGE_S: u64 = 60 * 60;
/// Minimum spacing between forced refreshes for unknown `kid`s.
const FORCED_REFRESH_SPACING_S: u64 = 60;

/// Google's current RS256 signing keys, by `kid`, with their expiry.
#[derive(Clone, Default)]
pub struct KeyCache {
    keys: BTreeMap<String, DecodingKey>,
    expires_at_s: u64,
    last_forced_refresh_s: Option<u64>,
}

impl std::fmt::Debug for KeyCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("KeyCache")
            .field("kids", &self.keys.keys().collect::<Vec<_>>())
            .field("expires_at_s", &self.expires_at_s)
            .finish()
    }
}

impl KeyCache {
    /// Replace the cached keys with a freshly fetched JWK set.
    ///
    /// `cache_control` is the response's `Cache-Control` header, if any.
    ///
    /// # Errors
    ///
    /// [`AuthError::InvalidKey`] when the set does not parse or holds no RSA key.
    pub fn replace(
        &mut self,
        jwks_json: &str,
        cache_control: Option<&str>,
        now_s: u64,
    ) -> Result<(), AuthError> {
        let set: JwkSet = serde_json::from_str(jwks_json).map_err(|_| AuthError::InvalidKey)?;
        let mut keys = BTreeMap::new();
        for jwk in &set.keys {
            let Some(kid) = jwk.common.key_id.clone() else {
                continue;
            };
            if let Ok(key) = DecodingKey::from_jwk(jwk) {
                keys.insert(kid, key);
            }
        }
        if keys.is_empty() {
            return Err(AuthError::InvalidKey);
        }
        let max_age = cache_control
            .and_then(parse_max_age)
            .unwrap_or(DEFAULT_MAX_AGE_S);
        self.keys = keys;
        self.expires_at_s = now_s.saturating_add(max_age);
        Ok(())
    }

    /// Whether the cached set is past its `max-age` and should be refetched.
    #[must_use]
    pub const fn is_stale(&self, now_s: u64) -> bool {
        now_s >= self.expires_at_s
    }

    /// After [`AuthError::UnknownKey`]: whether to force one refresh now.
    /// Forced refreshes are spaced at least a minute apart, so a flood of
    /// tokens with made-up `kid`s cannot turn into a flood of key fetches.
    pub fn allow_forced_refresh(&mut self, now_s: u64) -> bool {
        let allowed = self
            .last_forced_refresh_s
            .is_none_or(|t| now_s >= t.saturating_add(FORCED_REFRESH_SPACING_S));
        if allowed {
            self.last_forced_refresh_s = Some(now_s);
        }
        allowed
    }

    fn get(&self, kid: &str) -> Option<&DecodingKey> {
        self.keys.get(kid)
    }
}

/// The `max-age` directive of a `Cache-Control` header, in seconds.
#[must_use]
pub fn parse_max_age(cache_control: &str) -> Option<u64> {
    cache_control.split(',').find_map(|directive| {
        let (name, value) = directive.trim().split_once('=')?;
        if name.trim().eq_ignore_ascii_case("max-age") {
            value.trim().trim_matches('"').parse().ok()
        } else {
            None
        }
    })
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    exp: u64,
    iat: u64,
    auth_time: Option<u64>,
    firebase: Option<FirebaseClaims>,
}

#[derive(Deserialize)]
struct FirebaseClaims {
    sign_in_provider: Option<String>,
}

/// Verifies Identity Platform ID tokens for one Google Cloud project,
/// against the signing keys in its [`KeyCache`].
#[derive(Clone, Debug)]
pub struct IdentityPlatformVerifier {
    project_id: String,
    issuer: String,
    keys: KeyCache,
}

impl IdentityPlatformVerifier {
    /// A verifier for tokens issued to `project_id` (for example `dekki-prod`).
    #[must_use]
    pub fn new(project_id: &str) -> Self {
        Self {
            project_id: project_id.to_owned(),
            issuer: format!("https://securetoken.google.com/{project_id}"),
            keys: KeyCache::default(),
        }
    }

    /// The cached signing keys.
    #[must_use]
    pub const fn keys(&self) -> &KeyCache {
        &self.keys
    }

    /// The cached signing keys, to refresh when stale or after
    /// [`AuthError::UnknownKey`]. The service guards the verifier with a
    /// lock and refetches outside it.
    pub const fn keys_mut(&mut self) -> &mut KeyCache {
        &mut self.keys
    }

    /// The `iss` value tokens must carry.
    #[must_use]
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// The `aud` value tokens must carry (the project ID).
    #[must_use]
    pub fn audience(&self) -> &str {
        &self.project_id
    }
}

impl Verifier for IdentityPlatformVerifier {
    /// Verify `token` against the cached keys at time `now_s`. On
    /// [`AuthError::UnknownKey`] the caller may refresh the keys once (see
    /// [`KeyCache::allow_forced_refresh`]) and retry.
    fn verify(&self, token: &str, now_s: u64) -> Result<Principal, AuthError> {
        if token.is_empty() {
            return Err(AuthError::Missing);
        }
        let header = decode_header(token).map_err(|_| AuthError::Malformed)?;
        if header.alg != Algorithm::RS256 {
            return Err(AuthError::WrongAlgorithm);
        }
        let kid = header.kid.ok_or(AuthError::UnknownKey)?;
        let key = self.keys.get(&kid).ok_or(AuthError::UnknownKey)?;
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_audience(&[&self.project_id]);
        validation.set_issuer(&[&self.issuer]);
        validation.set_required_spec_claims(&["exp", "iat", "sub", "aud", "iss"]);
        // Times are checked against the injected clock below, not the system clock.
        validation.validate_exp = false;
        validation.validate_nbf = false;
        let data = decode::<Claims>(token, key, &validation).map_err(|e| map_jwt_error(&e))?;
        let claims = data.claims;
        check_times(now_s, claims.exp, claims.iat, claims.auth_time)?;
        check_subject(&claims.sub)?;
        let provider = claims
            .firebase
            .and_then(|f| f.sign_in_provider)
            .unwrap_or_default();
        let kind = if provider == "anonymous" {
            PrincipalKind::Guest
        } else {
            PrincipalKind::Account { provider }
        };
        Ok(Principal {
            issuer: self.issuer.clone(),
            subject: claims.sub,
            kind,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_age_parsing() {
        assert_eq!(
            parse_max_age("public, max-age=19800, must-revalidate"),
            Some(19_800)
        );
        assert_eq!(parse_max_age("MAX-AGE=5"), Some(5));
        assert_eq!(parse_max_age("no-cache"), None);
        assert_eq!(parse_max_age("max-age=abc"), None);
    }

    #[test]
    fn forced_refreshes_are_spaced() {
        let mut cache = KeyCache::default();
        assert!(cache.allow_forced_refresh(1_000));
        assert!(!cache.allow_forced_refresh(1_030));
        assert!(cache.allow_forced_refresh(1_060));
    }

    #[test]
    fn an_empty_or_bad_set_is_rejected() {
        let mut cache = KeyCache::default();
        assert_eq!(cache.replace("{}", None, 0), Err(AuthError::InvalidKey));
        assert_eq!(
            cache.replace(r#"{"keys":[]}"#, None, 0),
            Err(AuthError::InvalidKey)
        );
        assert_eq!(cache.replace("nope", None, 0), Err(AuthError::InvalidKey));
        assert!(cache.is_stale(0));
    }
}
