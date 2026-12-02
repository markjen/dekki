//! `dekki`: a command-line test client for any Dekki endpoint (#85).
//!
//! It speaks the same Connect unary HTTP mapping as the app (#54): `POST
//! /dekki.card.v1.CardTableService/<Method>` with ProtoJSON bodies, the
//! `connect-protocol-version: 1` header, and an `Authorization: Bearer` token.
//! The token is whatever the endpoint's verifier accepts: a test principal
//! (`test:alice`) against a test server, a local host's reconnect credential,
//! or a Firebase ID token for cloud endpoints.
//!
//! Agents use [`Client`] for smoke tests, and `dekki --script` drives several
//! players through a hand.

pub mod cli;

use dekki_proto::prost::{Message, Name};
use dekki_proto::protojson;
use rand::RngCore;

/// The Connect path prefix for the table service.
pub const SERVICE: &str = "/dekki.card.v1.CardTableService";

/// Why a call failed.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// The endpoint could not be reached, or the response was not readable.
    #[error("transport: {0}")]
    Transport(String),
    /// The server answered with a Connect error.
    #[error("{code} (HTTP {status}): {message}")]
    Rpc {
        /// The HTTP status.
        status: u16,
        /// The Connect error code, for example `failed_precondition`.
        code: String,
        /// The server's message.
        message: String,
    },
    /// A message could not be encoded or decoded as ProtoJSON.
    #[error("protojson: {0}")]
    Encoding(String),
    /// The command line or script was invalid.
    #[error("usage: {0}")]
    Usage(String),
}

impl From<protojson::Error> for CliError {
    fn from(error: protojson::Error) -> Self {
        Self::Encoding(error.to_string())
    }
}

/// A client for one endpoint and one principal.
pub struct Client {
    endpoint: String,
    token: Option<String>,
    http: reqwest::blocking::Client,
}

impl Client {
    /// A client for `endpoint` (for example `http://127.0.0.1:8080`),
    /// authenticated as `token` when given.
    #[must_use]
    pub fn new(endpoint: impl Into<String>, token: Option<String>) -> Self {
        Self {
            endpoint: endpoint.into().trim_end_matches('/').to_owned(),
            token,
            http: reqwest::blocking::Client::new(),
        }
    }

    /// The same endpoint, as another principal.
    #[must_use]
    pub fn as_principal(&self, token: impl Into<String>) -> Self {
        Self {
            endpoint: self.endpoint.clone(),
            token: Some(token.into()),
            http: self.http.clone(),
        }
    }

    /// Call `method` on the table service.
    ///
    /// # Errors
    ///
    /// [`CliError::Rpc`] for a Connect error, [`CliError::Transport`] when the
    /// endpoint is unreachable, or [`CliError::Encoding`].
    pub fn call<Req, Resp>(&self, method: &str, request: &Req) -> Result<Resp, CliError>
    where
        Req: Message + Name,
        Resp: Message + Name + Default,
    {
        let body = protojson::encode(request)?;
        let mut builder = self
            .http
            .post(format!("{}{SERVICE}/{method}", self.endpoint))
            .header("content-type", "application/json")
            .header("connect-protocol-version", "1")
            .body(body);
        if let Some(token) = &self.token {
            builder = builder.bearer_auth(token);
        }
        let response = builder
            .send()
            .map_err(|e| CliError::Transport(e.to_string()))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .map_err(|e| CliError::Transport(e.to_string()))?;
        if status.is_success() {
            return Ok(protojson::decode(&bytes)?);
        }
        let error: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
        Err(CliError::Rpc {
            status: status.as_u16(),
            code: error["code"].as_str().unwrap_or("unknown").to_owned(),
            message: error["message"].as_str().unwrap_or_default().to_owned(),
        })
    }
}

use dekki_proto::v1::{
    ApplyCommandRequest, ApplyCommandResponse, CardList, CreateSessionRequest,
    CreateSessionResponse, Game, GameRules, GetHandRequest, GetHandResponse, GetSessionRequest,
    GetSessionResponse, HeartsCommand, JoinSessionRequest, JoinSessionResponse, ReadEventsRequest,
    ReadEventsResponse, SessionView, TurnCommand, apply_command_request, hearts_command,
    legal_action, turn_command,
};

impl Client {
    /// `CreateSession`: a new table owned by this principal.
    ///
    /// # Errors
    ///
    /// As [`Client::call`].
    pub fn create(
        &self,
        title: &str,
        display_name: &str,
    ) -> Result<CreateSessionResponse, CliError> {
        self.call(
            "CreateSession",
            &CreateSessionRequest {
                request_id: request_id(),
                title: title.to_owned(),
                display_name: display_name.to_owned(),
            },
        )
    }

    /// `JoinSession` with an invite code.
    ///
    /// # Errors
    ///
    /// As [`Client::call`]. Endpoints without invites yet answer
    /// `unimplemented`.
    pub fn join(&self, code: &str, display_name: &str) -> Result<JoinSessionResponse, CliError> {
        self.call(
            "JoinSession",
            &JoinSessionRequest {
                request_id: request_id(),
                join_code: code.to_owned(),
                display_name: display_name.to_owned(),
            },
        )
    }

    /// `GetSession`: this principal's view of a table.
    ///
    /// # Errors
    ///
    /// As [`Client::call`], or [`CliError::Transport`] if the response has no session.
    pub fn session(&self, session_id: &str) -> Result<SessionView, CliError> {
        let response: GetSessionResponse = self.call(
            "GetSession",
            &GetSessionRequest {
                session_id: session_id.to_owned(),
            },
        )?;
        response
            .session
            .ok_or_else(|| CliError::Transport("GetSession returned no session".into()))
    }

    /// `ReadEvents` after `after_cursor`.
    ///
    /// # Errors
    ///
    /// As [`Client::call`].
    pub fn events(
        &self,
        session_id: &str,
        after_cursor: u64,
        limit: u32,
    ) -> Result<ReadEventsResponse, CliError> {
        self.call(
            "ReadEvents",
            &ReadEventsRequest {
                session_id: session_id.to_owned(),
                after_cursor,
                limit,
            },
        )
    }

    /// `GetHand`: a finished hand's replay.
    ///
    /// # Errors
    ///
    /// As [`Client::call`].
    pub fn hand(&self, session_id: &str, hand_id: &str) -> Result<GetHandResponse, CliError> {
        self.call(
            "GetHand",
            &GetHandRequest {
                session_id: session_id.to_owned(),
                hand_id: hand_id.to_owned(),
                ..GetHandRequest::default()
            },
        )
    }

    /// `ApplyCommand` with a fresh request ID, stamped from `view` (its state
    /// version and authority epoch). Player moves send turn token 0: the
    /// version check and the acting-member rule guard them, and turn tokens
    /// are for system timeout actions (`commands.proto`).
    ///
    /// # Errors
    ///
    /// As [`Client::call`].
    pub fn apply(
        &self,
        view: &SessionView,
        command: apply_command_request::Command,
    ) -> Result<ApplyCommandResponse, CliError> {
        self.call(
            "ApplyCommand",
            &ApplyCommandRequest {
                session_id: view.session_id.clone(),
                request_id: request_id(),
                expected_state_version: view.state_version,
                authority_epoch: view.authority_epoch,
                expected_turn_token: 0,
                command: Some(command),
            },
        )
    }

    /// `ApplyCommand` from a ProtoJSON `command` object, for example
    /// `{"startHand": {}}` or `{"act": {"handId": "hand-8", "hearts": {...}}}`.
    /// The session, request ID, version and epoch come from a fresh view.
    ///
    /// # Errors
    ///
    /// [`CliError::Usage`] if `command` is not a JSON object naming one
    /// command, or as [`Client::apply`].
    pub fn apply_json(
        &self,
        session_id: &str,
        command: &serde_json::Value,
    ) -> Result<ApplyCommandResponse, CliError> {
        let view = self.session(session_id)?;
        let command = parse_command(command)?;
        self.apply(&view, command)
    }

    /// Play this principal's automatic move: the first legal action, if it is
    /// this principal's turn. Returns `None` when it is not.
    ///
    /// # Errors
    ///
    /// [`CliError::Usage`] for a game `auto` does not cover yet, or as
    /// [`Client::apply`].
    pub fn play_auto(&self, session_id: &str) -> Result<Option<ApplyCommandResponse>, CliError> {
        let view = self.session(session_id)?;
        let Some(command) = auto_command(&view)? else {
            return Ok(None);
        };
        self.apply(&view, command).map(Some)
    }
}

/// Decode a ProtoJSON `command` object into the `ApplyCommandRequest` oneof.
///
/// # Errors
///
/// [`CliError::Usage`] if it is not one command.
pub fn parse_command(
    command: &serde_json::Value,
) -> Result<apply_command_request::Command, CliError> {
    if !command.is_object() {
        return Err(CliError::Usage(
            "a command is a JSON object such as {\"startHand\": {}}".into(),
        ));
    }
    let request: ApplyCommandRequest = protojson::decode(command.to_string().as_bytes())
        .map_err(|e| CliError::Usage(e.to_string()))?;
    request
        .command
        .ok_or_else(|| CliError::Usage("the object names no command".into()))
}

/// The first legal action for the viewer, as a command, when the viewer is to
/// act. Hearts is covered; other games answer [`CliError::Usage`] until their
/// mapping is added (use `play` with an explicit command).
///
/// # Errors
///
/// [`CliError::Usage`] for an uncovered game.
pub fn auto_command(
    view: &SessionView,
) -> Result<Option<apply_command_request::Command>, CliError> {
    let Some(hand) = &view.active_hand else {
        return Ok(None);
    };
    // Card actions such as `PlayCards` are shared by several games, so the
    // hand's game decides the translation, not the action's shape.
    if hand.rules.as_ref().map(GameRules::game) != Some(Game::Hearts) {
        return Err(CliError::Usage(
            "auto covers Hearts only; send this game's move with `play`".into(),
        ));
    }
    if hand.acting_member_id.as_deref() != Some(view.viewer_member_id.as_str()) {
        return Ok(None);
    }
    let Some(action) = hand
        .legal_actions
        .iter()
        .find_map(|legal| legal.action.as_ref())
    else {
        return Ok(None);
    };
    let hearts = match action {
        legal_action::Action::PassCards(selection) => {
            let count = usize::try_from(selection.min_cards.max(1)).unwrap_or(1);
            hearts_command::Action::PassCards(CardList {
                cards: selection
                    .eligible_cards
                    .iter()
                    .take(count)
                    .cloned()
                    .collect(),
            })
        }
        legal_action::Action::PlayCards(selection) => {
            let card = selection
                .eligible_cards
                .first()
                .cloned()
                .ok_or_else(|| CliError::Usage("no eligible card to play".into()))?;
            hearts_command::Action::PlayCard(card)
        }
        _ => {
            return Err(CliError::Usage(
                "auto has no Hearts move for this legal action; use `play`".into(),
            ));
        }
    };
    Ok(Some(apply_command_request::Command::Act(TurnCommand {
        hand_id: hand.hand_id.clone(),
        action: Some(turn_command::Action::Hearts(HeartsCommand {
            action: Some(hearts),
        })),
    })))
}

/// A fresh request ID: a random UUID v4, as the service expects.
#[must_use]
pub fn request_id() -> String {
    let mut bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

#[cfg(test)]
mod tests {
    use super::{CliError, auto_command, request_id};
    use dekki_proto::v1::{
        Card, CardSelection, Game, GameRules, HandView, LegalAction, SessionView, legal_action,
    };

    fn view(game: Game) -> SessionView {
        SessionView {
            viewer_member_id: "1".into(),
            active_hand: Some(HandView {
                hand_id: "hand-1".into(),
                rules: Some(GameRules {
                    game: game.into(),
                    ..GameRules::default()
                }),
                acting_member_id: Some("1".into()),
                legal_actions: vec![LegalAction {
                    action: Some(legal_action::Action::PlayCards(CardSelection {
                        eligible_cards: vec![Card::default()],
                        min_cards: 1,
                        max_cards: 1,
                    })),
                }],
                ..HandView::default()
            }),
            ..SessionView::default()
        }
    }

    #[test]
    fn auto_plays_hearts_cards_only() {
        assert!(matches!(auto_command(&view(Game::Hearts)), Ok(Some(_))));
        for game in [Game::Euchre, Game::BigTwo] {
            assert!(
                matches!(auto_command(&view(game)), Err(CliError::Usage(_))),
                "{game:?} PlayCards must not become a Hearts command"
            );
        }
    }

    #[test]
    fn request_ids_are_uuid_v4() {
        let id = request_id();
        assert_eq!(id.len(), 36);
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(
            parts.iter().map(|p| p.len()).collect::<Vec<_>>(),
            [8, 4, 4, 4, 12]
        );
        assert!(parts[2].starts_with('4'), "version 4");
        assert!(
            matches!(&parts[3][..1], "8" | "9" | "a" | "b"),
            "RFC 4122 variant"
        );
        assert_ne!(request_id(), id, "fresh each time");
    }
}
