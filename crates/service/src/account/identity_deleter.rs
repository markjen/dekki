//! The real [`IdentityDeleter`] (#97): Identity Toolkit admin
//! `accounts:delete`, authorized with a metadata-server access token
//! for the runtime service account, like the Cloud Tasks transport in
//! `timer_gcp`.
//!
//! The call is `POST
//! https://identitytoolkit.googleapis.com/v1/projects/{project}/accounts:delete`
//! with `{"localId": subject}`. It needs the `firebaseauth.users.delete`
//! permission on the runtime identity (#787, operator/IAM — not code):
//! until that grant lands the API answers 403, this deleter reports
//! [`IdentityDeleteError::Unavailable`], and the drive stays `Retired`
//! and retry-safe — the exact `DeleteAccount` retry re-attempts the
//! identity step. A user who is already gone (`USER_NOT_FOUND`) is
//! [`IdentityDeleteError::NotFound`], which the driver treats as
//! success, so a retry after a crash between the delete and the
//! response is safe.
//!
//! `delete_user` performs blocking HTTPS calls (the trait is
//! synchronous), so call it from `spawn_blocking` or another non-async
//! context, as with `timer_gcp`'s scheduler. The access token and the
//! subject are never put in error messages: errors carry only the HTTP
//! status or a fixed description.

use serde::Deserialize;

use super::deletion::{IdentityDeleteError, IdentityDeleter};

/// Default Identity Toolkit API base URL.
const IDENTITY_TOOLKIT_BASE_URL: &str = "https://identitytoolkit.googleapis.com";

/// Metadata-server token endpoint for the runtime service account.
const METADATA_TOKEN_URL: &str =
    "http://metadata.google.internal/computeMetadata/v1/instance/service-accounts/default/token";

/// The access-token supplier for [`IdentityToolkitDeleter`]. Errors are
/// already mapped to [`IdentityDeleteError::Unavailable`]: without a
/// token the outcome is unknown and the caller must retry.
pub type TokenSupplier = Box<dyn Fn() -> Result<String, IdentityDeleteError> + Send + Sync>;

/// Deletes Identity Platform users through the Identity Toolkit admin
/// API. See the module docs for the endpoint, the permission it needs
/// (#787), and the retry contract.
pub struct IdentityToolkitDeleter {
    client: reqwest::blocking::Client,
    base_url: String,
    project_id: String,
    token: TokenSupplier,
}

impl IdentityToolkitDeleter {
    /// Build a deleter over `client`, posting to `base_url` (default
    /// [`IDENTITY_TOOLKIT_BASE_URL`]) for `project_id`, with tokens
    /// from `token`. Tests point `base_url` at a stub server and supply
    /// a fixed token.
    #[must_use]
    pub fn new(
        client: reqwest::blocking::Client,
        base_url: String,
        project_id: String,
        token: TokenSupplier,
    ) -> Self {
        Self {
            client,
            base_url,
            project_id,
            token,
        }
    }

    /// The production deleter: the public Identity Toolkit API for
    /// `project_id` (the same project the verifier checks tokens
    /// against), with access tokens from the metadata server for the
    /// runtime service account. `client` is the caller's blocking
    /// client, built before entering any async runtime: building a
    /// blocking client inside a runtime panics (#306), so this
    /// constructor never builds one itself.
    #[must_use]
    pub fn identity_platform(client: reqwest::blocking::Client, project_id: &str) -> Self {
        let metadata_client = client.clone();
        Self::new(
            client,
            IDENTITY_TOOLKIT_BASE_URL.to_owned(),
            project_id.to_owned(),
            Box::new(move || metadata_access_token(&metadata_client)),
        )
    }

    /// The `accounts:delete` URL for this deleter's project. The
    /// project ID is percent-encoded as one path segment, so a
    /// misconfigured value cannot reshape the path.
    fn delete_url(&self) -> String {
        format!(
            "{}/v1/projects/{}/accounts:delete",
            self.base_url.trim_end_matches('/'),
            percent_encode_segment(&self.project_id),
        )
    }
}

impl IdentityDeleter for IdentityToolkitDeleter {
    fn delete_user(&self, subject: &str) -> Result<(), IdentityDeleteError> {
        let token = (self.token)()?;
        let response = self
            .client
            .post(self.delete_url())
            .bearer_auth(&token)
            .json(&serde_json::json!({ "localId": subject }))
            .send()
            .map_err(|_| {
                IdentityDeleteError::Unavailable("identity service request failed".to_owned())
            })?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        // The error body names the failure (`USER_NOT_FOUND` for an
        // already-deleted user); anything else — including a 403 while
        // the #787 grant is missing — is retryable `Unavailable`. Only
        // the status reaches the error message, never the body, the
        // subject, or the token.
        let body = response.text().unwrap_or_default();
        if is_user_not_found(&body) {
            return Err(IdentityDeleteError::NotFound);
        }
        Err(IdentityDeleteError::Unavailable(format!(
            "identity service returned HTTP {}",
            status.as_u16()
        )))
    }
}

/// Whether an error response means the user is already gone: only the
/// Identity Toolkit `USER_NOT_FOUND` message counts. A bare 404 (wrong
/// project or endpoint) must stay retryable, never a faked success.
fn is_user_not_found(body: &str) -> bool {
    #[derive(Deserialize)]
    struct ErrorBody {
        error: ErrorDetail,
    }
    #[derive(Deserialize)]
    struct ErrorDetail {
        message: String,
    }
    serde_json::from_str::<ErrorBody>(body)
        .is_ok_and(|parsed| parsed.error.message == "USER_NOT_FOUND")
}

/// Percent-encode one URL path segment: everything outside the
/// unreserved set becomes `%XX`.
fn percent_encode_segment(segment: &str) -> String {
    let mut encoded = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(byte as char);
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// Fetch an access token for the runtime service account from the
/// metadata server (Cloud Run only). The token authorizes Identity
/// Toolkit admin calls; it is never logged or put in an error.
fn metadata_access_token(
    client: &reqwest::blocking::Client,
) -> Result<String, IdentityDeleteError> {
    #[derive(Deserialize)]
    struct TokenResponse {
        access_token: String,
    }
    let unavailable = |detail: &str| {
        IdentityDeleteError::Unavailable(format!("metadata server token unavailable: {detail}"))
    };
    let response = client
        .get(METADATA_TOKEN_URL)
        .header("Metadata-Flavor", "Google")
        .send()
        .map_err(|_| unavailable("request failed"))?;
    if !response.status().is_success() {
        return Err(unavailable(&format!("HTTP {}", response.status().as_u16())));
    }
    let token: TokenResponse = response
        .json()
        .map_err(|_| unavailable("unreadable response"))?;
    Ok(token.access_token)
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::*;

    /// One canned stub-server response: status line code and body.
    struct StubResponse {
        status: u16,
        body: &'static str,
    }

    /// Serve one HTTP request on a loopback stub, capturing the raw
    /// request text, and answer with `response`. Returns the base URL
    /// and the captured request (filled once the deleter calls).
    fn stub_server(response: StubResponse) -> (String, Arc<Mutex<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("stub binds");
        let address = listener.local_addr().expect("stub address");
        let captured = Arc::new(Mutex::new(String::new()));
        let captured_writer = Arc::clone(&captured);
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("stub accepts");
            // Read until the headers and the JSON body have arrived:
            // the request is small and sent in one write by reqwest,
            // but loop until the body parses as complete by length.
            let mut raw = Vec::new();
            let mut buffer = [0_u8; 4096];
            loop {
                let read = stream.read(&mut buffer).expect("stub reads");
                if read == 0 {
                    break;
                }
                raw.extend_from_slice(&buffer[..read]);
                let text = String::from_utf8_lossy(&raw);
                if let Some((headers, body)) = text.split_once("\r\n\r\n") {
                    let content_length = headers
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|value| value.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if body.len() >= content_length {
                        break;
                    }
                }
            }
            *captured_writer.lock().expect("capture is not poisoned") =
                String::from_utf8_lossy(&raw).into_owned();
            let reply = format!(
                "HTTP/1.1 {} Stub\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                response.status,
                response.body.len(),
                response.body
            );
            stream.write_all(reply.as_bytes()).expect("stub writes");
        });
        (format!("http://{address}"), captured)
    }

    fn deleter(base_url: String) -> IdentityToolkitDeleter {
        IdentityToolkitDeleter::new(
            reqwest::blocking::Client::builder()
                .timeout(Duration::from_secs(10))
                .build()
                .expect("client builds"),
            base_url,
            "dekki-staging".to_owned(),
            Box::new(|| Ok("test-token".to_owned())),
        )
    }

    #[test]
    fn delete_user_posts_local_id_with_bearer_token() {
        let (base_url, captured) = stub_server(StubResponse {
            status: 200,
            body: "{}",
        });
        deleter(base_url)
            .delete_user("user-123")
            .expect("a 200 deletes");
        let request = captured.lock().expect("capture is not poisoned").clone();
        assert!(
            request.starts_with("POST /v1/projects/dekki-staging/accounts:delete "),
            "admin endpoint for the project: {request}"
        );
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-token"),
            "metadata token authorizes the call: {request}"
        );
        assert!(
            request.contains(r#"{"localId":"user-123"}"#),
            "subject rides as localId: {request}"
        );
    }

    #[test]
    fn delete_user_maps_user_not_found_to_not_found() {
        let (base_url, _captured) = stub_server(StubResponse {
            status: 400,
            body: r#"{"error":{"code":400,"message":"USER_NOT_FOUND","status":"INVALID_ARGUMENT"}}"#,
        });
        let error = deleter(base_url)
            .delete_user("gone-user")
            .expect_err("already gone is NotFound, treated as success upstream");
        assert_eq!(error, IdentityDeleteError::NotFound);
    }

    #[test]
    fn delete_user_maps_bare_not_found_to_unavailable() {
        // A 404 without USER_NOT_FOUND is a wrong project or endpoint,
        // not a deleted user: it must stay retryable.
        let (base_url, _captured) = stub_server(StubResponse {
            status: 404,
            body: r#"{"error":{"code":404,"message":"NOT_FOUND"}}"#,
        });
        let error = deleter(base_url)
            .delete_user("user-123")
            .expect_err("bare 404 is retryable");
        assert!(matches!(error, IdentityDeleteError::Unavailable(_)));
    }

    #[test]
    fn delete_user_maps_permission_denied_to_unavailable_without_leaks() {
        // The #787 shape: no firebaseauth.users.delete grant yet, so
        // the API answers 403 and the drive must stay Retired and
        // retryable — never a faked success.
        let (base_url, _captured) = stub_server(StubResponse {
            status: 403,
            body: r#"{"error":{"code":403,"message":"PERMISSION_DENIED","status":"PERMISSION_DENIED"}}"#,
        });
        let error = deleter(base_url)
            .delete_user("secret-subject")
            .expect_err("403 is retryable");
        let IdentityDeleteError::Unavailable(message) = &error else {
            panic!("403 maps to Unavailable: {error:?}");
        };
        assert!(message.contains("403"), "status is named: {message}");
        assert!(
            !message.contains("secret-subject") && !message.contains("test-token"),
            "neither subject nor token leaks: {message}"
        );
    }

    #[test]
    fn delete_user_without_a_token_is_unavailable_and_calls_nothing() {
        let deleter = IdentityToolkitDeleter::new(
            reqwest::blocking::Client::new(),
            "http://127.0.0.1:9".to_owned(),
            "dekki-staging".to_owned(),
            Box::new(|| {
                Err(IdentityDeleteError::Unavailable(
                    "metadata server token unavailable: request failed".to_owned(),
                ))
            }),
        );
        let error = deleter
            .delete_user("user-123")
            .expect_err("no token, no call, retry later");
        assert!(matches!(error, IdentityDeleteError::Unavailable(_)));
    }

    #[test]
    fn delete_url_encodes_the_project_segment() {
        let deleter = IdentityToolkitDeleter::new(
            reqwest::blocking::Client::new(),
            "https://identitytoolkit.googleapis.com/".to_owned(),
            "a/b c".to_owned(),
            Box::new(|| Ok("test-token".to_owned())),
        );
        assert_eq!(
            deleter.delete_url(),
            "https://identitytoolkit.googleapis.com/v1/projects/a%2Fb%20c/accounts:delete"
        );
    }
}
