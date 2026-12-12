//! A minimal Connect unary client for the table service.
//!
//! Requests are `application/proto` with `connect-protocol-version: 1`;
//! successes decode as protobuf, failures arrive as the Connect JSON
//! error envelope (`{"code": ..., "message": ...}`) with the mapped HTTP
//! status. The client never logs a token: `Authorization` headers are
//! set per call and never printed.

use dekki_proto::{
    prost::Message,
    v1::{
        ApplyCommandRequest, ApplyCommandResponse, CreateSessionRequest, CreateSessionResponse,
        GetSessionRequest, GetSessionResponse, JoinSessionRequest, JoinSessionResponse,
        ReadEventsRequest, ReadEventsResponse, ResolveInviteRequest, ResolveInviteResponse,
    },
};
use serde_json::Value;

const PATH_PREFIX: &str = "/dekki.card.v1.CardTableService";

/// A failed RPC: the HTTP status and the Connect error code/message.
#[derive(Clone, Debug)]
pub struct RpcError {
    /// HTTP status; 0 means the request never reached the service.
    pub status: u16,
    /// Connect code, e.g. `aborted`, `permission_denied`, `unimplemented`.
    pub code: String,
    /// The service's message (never a credential).
    pub message: String,
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP {} {}: {}", self.status, self.code, self.message)
    }
}

impl std::error::Error for RpcError {}

/// The HTTP client for one endpoint.
#[derive(Clone)]
pub struct Client {
    base_url: String,
    http: reqwest::Client,
}

impl Client {
    #[must_use]
    pub fn new(base_url: &str) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_owned(),
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .expect("reqwest client builds"),
        }
    }

    /// Liveness probe status, or a transport error.
    pub async fn health_status(&self) -> Result<u16, RpcError> {
        let response = self
            .http
            .get(format!("{}/health", self.base_url))
            .send()
            .await
            .map_err(transport)?;
        Ok(response.status().as_u16())
    }

    /// The raw `GetRuleCatalog` body: the smoke test checks it carries
    /// the interop fixture, which the pre-#93 hello image does not serve.
    pub async fn catalog_body(&self) -> Result<Vec<u8>, RpcError> {
        let response = self
            .http
            .post(format!(
                "{base}{PATH_PREFIX}/GetRuleCatalog",
                base = self.base_url
            ))
            .header("Content-Type", "application/json")
            .header("connect-protocol-version", "1")
            .body("{}")
            .send()
            .await
            .map_err(transport)?;
        let status = response.status().as_u16();
        let bytes = response.bytes().await.map_err(transport)?.to_vec();
        if (200..300).contains(&status) {
            Ok(bytes)
        } else {
            Err(parse_error(status, &bytes))
        }
    }

    /// One unary call. `token` is `None` for the unauthenticated probe.
    async fn call<Req, Resp>(
        &self,
        method: &str,
        token: Option<&str>,
        request: &Req,
    ) -> Result<Resp, RpcError>
    where
        Req: Message,
        Resp: Message + Default,
    {
        let mut call = self
            .http
            .post(format!(
                "{base}{PATH_PREFIX}/{method}",
                base = self.base_url
            ))
            .header("Content-Type", "application/proto")
            .header("connect-protocol-version", "1")
            .body(request.encode_to_vec());
        if let Some(token) = token {
            call = call.header("Authorization", format!("Bearer {token}"));
        }
        let response = call.send().await.map_err(transport)?;
        let status = response.status().as_u16();
        let bytes = response.bytes().await.map_err(transport)?.to_vec();
        if (200..300).contains(&status) {
            Resp::decode(bytes.as_slice()).map_err(|error| RpcError {
                status,
                code: "decode".to_owned(),
                message: format!("response did not decode as {method} response: {error}"),
            })
        } else {
            Err(parse_error(status, &bytes))
        }
    }

    pub async fn create_session(
        &self,
        token: &str,
        request: &CreateSessionRequest,
    ) -> Result<CreateSessionResponse, RpcError> {
        self.call("CreateSession", Some(token), request).await
    }

    pub async fn get_session(
        &self,
        token: Option<&str>,
        request: &GetSessionRequest,
    ) -> Result<GetSessionResponse, RpcError> {
        self.call("GetSession", token, request).await
    }

    pub async fn apply_command(
        &self,
        token: &str,
        request: &ApplyCommandRequest,
    ) -> Result<ApplyCommandResponse, RpcError> {
        self.call("ApplyCommand", Some(token), request).await
    }

    pub async fn read_events(
        &self,
        token: &str,
        request: &ReadEventsRequest,
    ) -> Result<ReadEventsResponse, RpcError> {
        self.call("ReadEvents", Some(token), request).await
    }

    pub async fn join_session(
        &self,
        token: &str,
        request: &JoinSessionRequest,
    ) -> Result<JoinSessionResponse, RpcError> {
        self.call("JoinSession", Some(token), request).await
    }

    pub async fn resolve_invite(
        &self,
        token: &str,
        request: &ResolveInviteRequest,
    ) -> Result<ResolveInviteResponse, RpcError> {
        self.call("ResolveInvite", Some(token), request).await
    }
}

fn transport(error: reqwest::Error) -> RpcError {
    RpcError {
        status: 0,
        code: "transport".to_owned(),
        message: format!("request failed before the service answered: {error}"),
    }
}

fn parse_error(status: u16, body: &[u8]) -> RpcError {
    match serde_json::from_slice::<Value>(body) {
        Ok(value) => RpcError {
            status,
            code: value
                .get("code")
                .and_then(Value::as_str)
                .unwrap_or("unknown")
                .to_owned(),
            message: value
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned(),
        },
        Err(_) => RpcError {
            status,
            code: "unparsable-error".to_owned(),
            message: format!("non-JSON error body ({} bytes)", body.len()),
        },
    }
}
