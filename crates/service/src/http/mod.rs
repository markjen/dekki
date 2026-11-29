//! Connect unary interoperability spike for the rules catalog.

use axum::{
    Json, Router,
    body::Bytes,
    extract::DefaultBodyLimit,
    http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, header::CONTENT_TYPE},
    response::{IntoResponse, Response},
    routing::post,
};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use dekki_proto::{
    prost::Message,
    v1::{
        ErrorInfo, Game, GameRules, GetRuleCatalogRequest, GetRuleCatalogResponse, HoldEmRules,
        RuleOption, game_rules::Settings,
    },
};
use serde_json::{Value, json};
use tower_http::cors::CorsLayer;

const PATH: &str = "/dekki.card.v1.CardTableService/GetRuleCatalog";
const PROTOCOL_VERSION: HeaderName = HeaderName::from_static("connect-protocol-version");

/// The catalog-only Connect router with one explicitly allowed browser origin.
pub fn catalog_router(origin: HeaderValue) -> Router {
    Router::new()
        .route(PATH, post(catalog))
        .layer(DefaultBodyLimit::max(1024))
        .layer(
            CorsLayer::new()
                .allow_origin(origin)
                .allow_methods([Method::POST])
                .allow_headers([CONTENT_TYPE, PROTOCOL_VERSION]),
        )
}

async fn catalog(headers: HeaderMap, body: Bytes) -> Response {
    if headers
        .get(PROTOCOL_VERSION)
        .is_some_and(|version| version != "1")
    {
        return error(
            StatusCode::BAD_REQUEST,
            "invalid_argument",
            "expected Connect protocol version 1",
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
                );
            }
            (
                [(CONTENT_TYPE, "application/proto")],
                fixture().encode_to_vec(),
            )
                .into_response()
        }
        Some("application/json") => {
            if !matches!(serde_json::from_slice::<Value>(&body), Ok(Value::Object(fields)) if fields.is_empty())
            {
                return error(
                    StatusCode::BAD_REQUEST,
                    "invalid_argument",
                    "expected an empty JSON object",
                );
            }
            Json(fixture_json()).into_response()
        }
        _ => error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "invalid_argument",
            "expected application/proto or application/json",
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
                })),
            }),
            min_players: 2,
            max_players: 10,
            uses_betting: true,
        }],
    }
}

fn fixture_json() -> Value {
    let catalog = fixture();
    let option = &catalog.options[0];
    let rules = option
        .defaults
        .as_ref()
        .expect("catalog fixture has defaults");
    let Some(Settings::HoldEm(blinds)) = &rules.settings else {
        unreachable!("catalog fixture has Hold'em settings");
    };
    json!({"options": [{
        "defaults": {
            "game": Game::TexasHoldEm.as_str_name(),
            "rulesVersion": rules.rules_version,
            "holdEm": {
                "smallBlind": blinds.small_blind.to_string(),
                "bigBlind": blinds.big_blind.to_string(),
            },
        },
        "minPlayers": option.min_players,
        "maxPlayers": option.max_players,
        "usesBetting": option.uses_betting,
    }]})
}

fn error(status: StatusCode, code: &'static str, message: &'static str) -> Response {
    let info = ErrorInfo {
        domain: "dekki.card.v1".into(),
        metadata: [("method".into(), "GetRuleCatalog".into())].into(),
        ..ErrorInfo::default()
    };
    let details = json!([{
        "type": "dekki.card.v1.ErrorInfo",
        "value": STANDARD_NO_PAD.encode(info.encode_to_vec()),
    }]);
    (
        status,
        Json(json!({"code": code, "message": message, "details": details})),
    )
        .into_response()
}
