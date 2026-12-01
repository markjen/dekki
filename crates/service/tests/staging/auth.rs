//! Principals for the staging run.
//!
//! Test mode uses the local server's test verifier with static tokens.
//! Identity Platform mode mints fresh anonymous principals per run
//! through the Identity Toolkit REST API (no stored test passwords), or
//! uses pre-provisioned ID tokens when the workflow supplies them. An
//! anonymous principal cannot re-authenticate after its token expires,
//! so the receipt-expiry recheck needs the email/password test user when
//! it runs in idp mode; `reauthenticate_owner` is that path and fails
//! closed with the reason when it is unavailable.

use crate::config::{AuthMode, Config};

/// The three principals the scenarios need: the table owner, a
/// non-member, and a guest. Tokens are never logged.
pub struct Identities {
    pub owner: String,
    pub stranger: String,
    pub guest: String,
}

async fn anonymous_sign_up(http: &reqwest::Client, api_key: &str) -> Result<String, String> {
    let response = http
        .post(format!(
            "https://identitytoolkit.googleapis.com/v1/accounts:signUp?key={api_key}"
        ))
        .json(&serde_json::json!({ "returnSecureToken": true }))
        .send()
        .await
        .map_err(|error| format!("anonymous sign-up request failed: {error}"))?;
    let status = response.status();
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|error| format!("anonymous sign-up response did not parse: {error}"))?;
    if !status.is_success() {
        return Err(format!(
            "anonymous sign-up refused (HTTP {}): {}",
            status,
            body.get("error")
                .and_then(|e| e.get("message"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown error")
        ));
    }
    body.get("idToken")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "anonymous sign-up returned no idToken".to_owned())
}

async fn sign_in_password(
    http: &reqwest::Client,
    api_key: &str,
    email: &str,
    password: &str,
) -> Result<String, String> {
    let response = http
        .post(format!(
            "https://identitytoolkit.googleapis.com/v1/accounts:signInWithPassword?key={api_key}"
        ))
        .json(&serde_json::json!({
            "email": email,
            "password": password,
            "returnSecureToken": true,
        }))
        .send()
        .await
        .map_err(|error| format!("password sign-in request failed: {error}"))?;
    let status = response.status();
    let body: serde_json::Value = response
        .json()
        .await
        .map_err(|error| format!("password sign-in response did not parse: {error}"))?;
    if !status.is_success() {
        return Err(format!(
            "password sign-in refused (HTTP {}): {}",
            status,
            body.get("error")
                .and_then(|e| e.get("message"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("unknown error")
        ));
    }
    body.get("idToken")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| "password sign-in returned no idToken".to_owned())
}

/// Mint (or take from the environment) the run's principals.
pub async fn identities(cfg: &Config, http: &reqwest::Client) -> Result<Identities, String> {
    match cfg.auth_mode {
        AuthMode::Test => Ok(Identities {
            owner: cfg.test_owner_token.clone(),
            stranger: cfg.test_stranger_token.clone(),
            guest: cfg.test_guest_token.clone(),
        }),
        AuthMode::Idp => {
            if let (Some(owner), Some(stranger), Some(guest)) = (
                cfg.id_token_owner.clone(),
                cfg.id_token_stranger.clone(),
                cfg.id_token_guest.clone(),
            ) {
                return Ok(Identities {
                    owner,
                    stranger,
                    guest,
                });
            }
            let api_key = cfg.idp_api_key.clone().ok_or_else(|| {
                "idp mode needs DEKKI_IDP_API_KEY (anonymous sign-up) or DEKKI_ID_TOKEN_OWNER/STRANGER/GUEST".to_owned()
            })?;
            let owner = if let (Some(email), Some(password)) = (
                cfg.idp_test_email_owner.clone(),
                cfg.idp_test_password_owner.clone(),
            ) {
                sign_in_password(http, &api_key, &email, &password).await?
            } else {
                anonymous_sign_up(http, &api_key).await?
            };
            let stranger = anonymous_sign_up(http, &api_key).await?;
            let guest = anonymous_sign_up(http, &api_key).await?;
            Ok(Identities {
                owner,
                stranger,
                guest,
            })
        }
    }
}

/// A fresh token for the same owner principal, for the receipt-expiry
/// recheck a day later. Test tokens are static; the email/password test
/// user signs in again. Anonymous principals cannot do this, and the
/// error says so instead of silently minting a different principal.
pub async fn reauthenticate_owner(cfg: &Config, http: &reqwest::Client) -> Result<String, String> {
    match cfg.auth_mode {
        AuthMode::Test => Ok(cfg.test_owner_token.clone()),
        AuthMode::Idp => {
            if let Some(token) = cfg.id_token_owner.clone() {
                return Ok(token);
            }
            match (
                cfg.idp_api_key.clone(),
                cfg.idp_test_email_owner.clone(),
                cfg.idp_test_password_owner.clone(),
            ) {
                (Some(api_key), Some(email), Some(password)) => {
                    sign_in_password(http, &api_key, &email, &password).await
                }
                _ => Err(
                    "receipt recheck needs the same principal a day later, but the owner was \
                     anonymous: set DEKKI_IDP_TEST_EMAIL_OWNER/DEKKI_IDP_TEST_PASSWORD_OWNER \
                     (or DEKKI_ID_TOKEN_OWNER) to make the recheck possible"
                        .to_owned(),
                ),
            }
        }
    }
}
