//! Schema-driven ProtoJSON for the generated Dekki messages.

use std::sync::LazyLock;

use prost::{Message, Name};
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

fn descriptor<M: Name>() -> Result<MessageDescriptor, Error> {
    let name = M::full_name();
    SCHEMA
        .get_message_by_name(&name)
        .ok_or(Error::UnknownMessage(name))
}

/// Serialize a generated message using its fully qualified protobuf name.
///
/// # Errors
///
/// Returns an error if the descriptor or message cannot be encoded.
pub fn encode<M: Message + Name>(message: &M) -> Result<Vec<u8>, Error> {
    let mut reflected = DynamicMessage::new(descriptor::<M>()?);
    reflected.transcode_from(message)?;
    Ok(serde_json::to_vec(&reflected)?)
}

/// Parse ProtoJSON using the descriptor matching the generated message type.
///
/// # Errors
///
/// Returns an error for unknown fields, malformed JSON, trailing input, or
/// failures to decode the generated type.
pub fn decode<M: Message + Name + Default>(input: &[u8]) -> Result<M, Error> {
    let mut parser = serde_json::Deserializer::from_slice(input);
    let reflected = DynamicMessage::deserialize(descriptor::<M>()?, &mut parser)?;
    parser.end()?;
    Ok(reflected.transcode_to()?)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;
    use prost_reflect::{Kind, MapKey, Value};

    use super::*;
    use crate::v1;
    use crate::v1::{Game, GameRules, GetRuleCatalogRequest, HoldEmRules, game_rules::Settings};

    fn sample_value(kind: Kind, seed: u8, depth: u8) -> Value {
        match kind {
            Kind::Bool => Value::Bool(seed.is_multiple_of(2)),
            Kind::Int32 | Kind::Sint32 | Kind::Sfixed32 => Value::I32(-i32::from(seed)),
            Kind::Int64 | Kind::Sint64 | Kind::Sfixed64 => Value::I64(i64::MIN + i64::from(seed)),
            Kind::Uint32 | Kind::Fixed32 => Value::U32(u32::from(seed)),
            Kind::Uint64 | Kind::Fixed64 => Value::U64(u64::MAX - u64::from(seed)),
            Kind::Float => Value::F32(f32::from(seed) / 3.0),
            Kind::Double => Value::F64(f64::from(seed) / 3.0),
            Kind::String => Value::String(format!("sample-{seed}")),
            Kind::Bytes => Value::Bytes(vec![seed, 0, 255].into()),
            Kind::Enum(descriptor) => {
                let number = if seed.is_multiple_of(2) {
                    descriptor
                        .values()
                        .nth(usize::from(seed) % descriptor.values().len())
                        .unwrap()
                        .number()
                } else {
                    i32::MAX - i32::from(seed)
                };
                Value::EnumNumber(number)
            }
            Kind::Message(descriptor) => Value::Message(sample_message(descriptor, seed, depth)),
        }
    }

    fn sample_message(descriptor: MessageDescriptor, seed: u8, depth: u8) -> DynamicMessage {
        let mut message = DynamicMessage::new(descriptor.clone());
        if depth == 0 {
            return message;
        }
        for field in descriptor.fields() {
            if let Some(group) = field.containing_oneof() {
                let index = usize::from(seed) % group.fields().len();
                if group.fields().nth(index).as_ref() != Some(&field) {
                    continue;
                }
            }
            let kind = field.kind();
            let value = if field.is_map() {
                let Kind::Message(entry) = kind else {
                    unreachable!()
                };
                let Kind::String = entry.map_entry_key_field().kind() else {
                    panic!("only string map keys are used by the Dekki schema")
                };
                let key = MapKey::String(format!("key-{seed}"));
                let item = sample_value(entry.map_entry_value_field().kind(), seed, depth - 1);
                Value::Map([(key, item)].into())
            } else {
                let item = sample_value(kind, seed, depth - 1);
                if field.is_list() {
                    Value::List(vec![item])
                } else {
                    item
                }
            };
            message.set_field(&field, value);
        }
        message
    }

    fn assert_rpc_round_trip<M: Message + Name + Default + PartialEq>(seed: u8) -> String {
        let reflected = sample_message(descriptor::<M>().unwrap(), seed, 6);
        let original: M = reflected.transcode_to().unwrap();
        let binary = original.encode_to_vec();
        let from_binary = M::decode(binary.as_slice()).unwrap();
        let json = encode(&from_binary).unwrap();
        assert_eq!(decode::<M>(&json).unwrap(), original, "{}", M::full_name());
        M::full_name()
    }

    proptest! {
        #[test]
        fn every_rpc_payload_round_trips_through_protojson(seed in any::<u8>()) {
            let tested: BTreeSet<_> = [
                assert_rpc_round_trip::<v1::CreateSessionRequest>(seed),
                assert_rpc_round_trip::<v1::CreateSessionResponse>(seed),
                assert_rpc_round_trip::<v1::ResolveInviteRequest>(seed),
                assert_rpc_round_trip::<v1::ResolveInviteResponse>(seed),
                assert_rpc_round_trip::<v1::JoinSessionRequest>(seed),
                assert_rpc_round_trip::<v1::JoinSessionResponse>(seed),
                assert_rpc_round_trip::<v1::GetRuleCatalogRequest>(seed),
                assert_rpc_round_trip::<v1::GetRuleCatalogResponse>(seed),
                assert_rpc_round_trip::<v1::GetSessionRequest>(seed),
                assert_rpc_round_trip::<v1::GetSessionResponse>(seed),
                assert_rpc_round_trip::<v1::ApplyCommandRequest>(seed),
                assert_rpc_round_trip::<v1::ApplyCommandResponse>(seed),
                assert_rpc_round_trip::<v1::ReadEventsRequest>(seed),
                assert_rpc_round_trip::<v1::ReadEventsResponse>(seed),
                assert_rpc_round_trip::<v1::ReportNameRequest>(seed),
                assert_rpc_round_trip::<v1::ReportNameResponse>(seed),
                assert_rpc_round_trip::<v1::BlockMemberRequest>(seed),
                assert_rpc_round_trip::<v1::BlockMemberResponse>(seed),
                assert_rpc_round_trip::<v1::UnblockMemberRequest>(seed),
                assert_rpc_round_trip::<v1::UnblockMemberResponse>(seed),
                assert_rpc_round_trip::<v1::ListMySessionsRequest>(seed),
                assert_rpc_round_trip::<v1::ListMySessionsResponse>(seed),
                assert_rpc_round_trip::<v1::ListHandsRequest>(seed),
                assert_rpc_round_trip::<v1::ListHandsResponse>(seed),
                assert_rpc_round_trip::<v1::GetHandRequest>(seed),
                assert_rpc_round_trip::<v1::GetHandResponse>(seed),
                assert_rpc_round_trip::<v1::ListChipEntriesRequest>(seed),
                assert_rpc_round_trip::<v1::ListChipEntriesResponse>(seed),
                assert_rpc_round_trip::<v1::BeginAccountLinkRequest>(seed),
                assert_rpc_round_trip::<v1::BeginAccountLinkResponse>(seed),
                assert_rpc_round_trip::<v1::ResolveAccountLinkConflictRequest>(seed),
                assert_rpc_round_trip::<v1::ResolveAccountLinkConflictResponse>(seed),
                assert_rpc_round_trip::<v1::GetAccountLinkStatusRequest>(seed),
                assert_rpc_round_trip::<v1::GetAccountLinkStatusResponse>(seed),
                assert_rpc_round_trip::<v1::DeleteAccountRequest>(seed),
                assert_rpc_round_trip::<v1::DeleteAccountResponse>(seed),
                assert_rpc_round_trip::<v1::GetAccountDeletionStatusRequest>(seed),
                assert_rpc_round_trip::<v1::GetAccountDeletionStatusResponse>(seed),
            ].into_iter().collect();
            let expected: BTreeSet<_> = SCHEMA.services()
                .flat_map(|service| service.methods().collect::<Vec<_>>())
                .flat_map(|method| {
                    [method.input().full_name().to_owned(), method.output().full_name().to_owned()]
                })
                .collect();
            prop_assert_eq!(tested, expected);
        }

        #[test]
        fn rules_round_trip_through_protojson(
            small_blind in 1..=u64::MAX,
            big_blind in any::<u64>(),
            starting_stack in any::<u64>(),
            max_seats in any::<u32>(),
            game in prop_oneof![Just(Game::TexasHoldEm as i32), any::<i32>()],
            rules_version in any::<String>(),
        ) {
            let message = GameRules {
                game,
                rules_version,
                settings: Some(Settings::HoldEm(HoldEmRules {
                    small_blind,
                    big_blind,
                    starting_stack,
                    max_seats,
                })),
            };
            let binary = message.encode_to_vec();
            let from_binary = GameRules::decode(binary.as_slice()).unwrap();
            let json = encode(&from_binary).unwrap();
            let fields: serde_json::Value = serde_json::from_slice(&json).unwrap();
            let decimal_small_blind = small_blind.to_string();
            prop_assert_eq!(fields["holdEm"]["smallBlind"].as_str(), Some(decimal_small_blind.as_str()));
            // A zero starting stack is the proto3 default and is omitted
            // from the JSON; any other value encodes as a decimal string.
            if starting_stack == 0 {
                prop_assert!(fields["holdEm"]["startingStack"].is_null());
            } else {
                let decimal_starting_stack = starting_stack.to_string();
                prop_assert_eq!(fields["holdEm"]["startingStack"].as_str(), Some(decimal_starting_stack.as_str()));
            }
            // Same for the seat count: 0 (unset, the 10-seat default) is
            // omitted; any other value encodes as a JSON number.
            if max_seats == 0 {
                prop_assert!(fields["holdEm"]["maxSeats"].is_null());
            } else {
                prop_assert_eq!(fields["holdEm"]["maxSeats"].as_u64(), Some(u64::from(max_seats)));
            }
            if game == Game::TexasHoldEm as i32 {
                prop_assert_eq!(fields["game"].as_str(), Some(Game::TexasHoldEm.as_str_name()));
            } else if Game::try_from(game).is_err() {
                prop_assert_eq!(fields["game"].as_i64(), Some(i64::from(game)));
            }
            let restored: GameRules = decode(&json).unwrap();
            prop_assert_eq!(restored, message);
        }
    }

    #[test]
    fn empty_catalog_request_rejects_unknown_fields_and_trailing_input() {
        assert_eq!(
            decode::<GetRuleCatalogRequest>(b"{ } ").unwrap(),
            GetRuleCatalogRequest {}
        );
        assert!(decode::<GetRuleCatalogRequest>(br#"{"unknown":true}"#).is_err());
        assert!(decode::<GetRuleCatalogRequest>(b"{} {}").is_err());
    }
}
