//! Schema-driven ProtoJSON for the generated Dekki messages.

use std::sync::LazyLock;

use prost::Message;
use prost_reflect::{DescriptorPool, DynamicMessage, MessageDescriptor};

static SCHEMA: LazyLock<DescriptorPool> = LazyLock::new(|| {
    DescriptorPool::decode(include_bytes!("../schema/dekki.card.v1.bin").as_slice())
        .expect("checked-in Dekki descriptor set is valid")
});

/// Failure to convert a protobuf message to or from ProtoJSON.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The requested message name is absent from the Dekki descriptor set.
    #[error("unknown Dekki protobuf message: {0}")]
    UnknownMessage(String),
    /// The JSON input or output is invalid for this message.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// The generated message and descriptor could not exchange protobuf bytes.
    #[error(transparent)]
    Binary(#[from] prost::DecodeError),
}

fn descriptor(name: &str) -> Result<MessageDescriptor, Error> {
    SCHEMA
        .get_message_by_name(name)
        .ok_or_else(|| Error::UnknownMessage(name.to_owned()))
}

/// Serialize a generated message using its fully qualified protobuf name.
///
/// # Errors
///
/// Returns an error if the descriptor or message cannot be encoded.
pub fn encode(name: &str, message: &impl Message) -> Result<Vec<u8>, Error> {
    let mut reflected = DynamicMessage::new(descriptor(name)?);
    reflected.transcode_from(message)?;
    Ok(serde_json::to_vec(&reflected)?)
}

/// Parse ProtoJSON using the descriptor matching the generated message type.
///
/// # Errors
///
/// Returns an error for unknown fields, malformed JSON, trailing input, or
/// failures to decode the generated type.
pub fn decode<M: Message + Default>(name: &str, input: &[u8]) -> Result<M, Error> {
    let mut parser = serde_json::Deserializer::from_slice(input);
    let reflected = DynamicMessage::deserialize(descriptor(name)?, &mut parser)?;
    parser.end()?;
    Ok(reflected.transcode_to()?)
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::v1::{Game, GameRules, GetRuleCatalogRequest, HoldEmRules, game_rules::Settings};

    proptest! {
        #[test]
        fn rules_round_trip_through_protojson(
            small_blind in 1..=u64::MAX,
            big_blind in any::<u64>(),
            game in prop_oneof![Just(Game::TexasHoldEm as i32), any::<i32>()],
            rules_version in any::<String>(),
        ) {
            let message = GameRules {
                game,
                rules_version,
                settings: Some(Settings::HoldEm(HoldEmRules { small_blind, big_blind })),
            };
            let binary = message.encode_to_vec();
            let from_binary = GameRules::decode(binary.as_slice()).unwrap();
            let json = encode("dekki.card.v1.GameRules", &from_binary).unwrap();
            let fields: serde_json::Value = serde_json::from_slice(&json).unwrap();
            let decimal_small_blind = small_blind.to_string();
            prop_assert_eq!(fields["holdEm"]["smallBlind"].as_str(), Some(decimal_small_blind.as_str()));
            if game == Game::TexasHoldEm as i32 {
                prop_assert_eq!(fields["game"].as_str(), Some(Game::TexasHoldEm.as_str_name()));
            } else if Game::try_from(game).is_err() {
                prop_assert_eq!(fields["game"].as_i64(), Some(i64::from(game)));
            }
            let restored: GameRules = decode("dekki.card.v1.GameRules", &json).unwrap();
            prop_assert_eq!(restored, message);
        }
    }

    #[test]
    fn empty_catalog_request_rejects_unknown_fields_and_trailing_input() {
        const REQUEST: &str = "dekki.card.v1.GetRuleCatalogRequest";
        assert_eq!(
            decode::<GetRuleCatalogRequest>(REQUEST, b"{ } ").unwrap(),
            GetRuleCatalogRequest {}
        );
        assert!(decode::<GetRuleCatalogRequest>(REQUEST, br#"{"unknown":true}"#).is_err());
        assert!(decode::<GetRuleCatalogRequest>(REQUEST, b"{} {}").is_err());
    }
}
