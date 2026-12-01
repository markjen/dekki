//! Generated protobuf types for `dekki.card.v1`.
//!
//! Types in [`v1`] are generated via `buf generate api` (see `buf.gen.yaml`)
//! and checked in so the Rust workspace builds without a local `protoc`
//! installation.

pub use prost;

pub mod protojson;

/// Generated Rust (`prost`) types for the `dekki.card.v1` protobuf package.
#[allow(clippy::all, missing_docs)]
pub mod v1 {
    include!("gen/dekki.card.v1.rs");
}

/// Generated protobuf types for the local Nearby wire envelope.
#[allow(clippy::all, missing_docs)]
pub mod nearby {
    include!("gen/dekki.nearby.v1.rs");
}

/// Returns the crate identifier for smoke verification.
///
/// ```
/// assert_eq!(dekki_proto::crate_name(), "dekki-proto");
/// ```
#[must_use]
pub const fn crate_name() -> &'static str {
    "dekki-proto"
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use prost::Message;

    use super::{crate_name, v1};

    #[test]
    fn placeholder_smoke() {
        assert_eq!(crate_name(), "dekki-proto");
    }

    #[test]
    fn error_info_roundtrip() {
        let mut metadata = HashMap::new();
        metadata.insert("expected_version".to_owned(), "4".to_owned());
        metadata.insert("actual_version".to_owned(), "5".to_owned());

        let original = v1::ErrorInfo {
            reason: v1::ErrorReason::StaleVersion as i32,
            domain: "dekki.card.v1".to_owned(),
            metadata,
        };

        let bytes = original.encode_to_vec();
        let decoded = v1::ErrorInfo::decode(bytes.as_slice()).expect("decode ErrorInfo");
        assert_eq!(decoded, original);
        assert_eq!(decoded.reason(), v1::ErrorReason::StaleVersion);
    }

    #[test]
    fn turn_deadline_unix_ms_roundtrip() {
        // #231: the optional deadline survives the wire, and absence stays
        // absent (no timer) instead of decoding as a zero deadline.
        let with_deadline = v1::HandView {
            hand_id: "hand_1".to_owned(),
            acting_member_id: Some("member_1".to_owned()),
            turn_deadline_unix_ms: Some(1_800_000_000_000),
            ..Default::default()
        };
        let bytes = with_deadline.encode_to_vec();
        let decoded = v1::HandView::decode(bytes.as_slice()).expect("decode HandView");
        assert_eq!(decoded, with_deadline);
        assert_eq!(decoded.turn_deadline_unix_ms, Some(1_800_000_000_000));

        let without_deadline = v1::HandView {
            hand_id: "hand_1".to_owned(),
            acting_member_id: Some("member_1".to_owned()),
            ..Default::default()
        };
        let bytes = without_deadline.encode_to_vec();
        let decoded = v1::HandView::decode(bytes.as_slice()).expect("decode HandView");
        assert_eq!(decoded, without_deadline);
        assert_eq!(decoded.turn_deadline_unix_ms, None);
    }

    #[test]
    fn turn_command_per_game_slots_roundtrip() {
        let card = v1::Card {
            rank: v1::Rank::Two as i32,
            suit: v1::Suit::Clubs as i32,
        };
        let req = v1::ApplyCommandRequest {
            session_id: "sess_1".to_owned(),
            request_id: "req_1".to_owned(),
            expected_state_version: 3,
            authority_epoch: 1,
            expected_turn_token: 2,
            command: Some(v1::apply_command_request::Command::Act(v1::TurnCommand {
                hand_id: "hand_1".to_owned(),
                action: Some(v1::turn_command::Action::Hearts(v1::HeartsCommand {
                    action: Some(v1::hearts_command::Action::PlayCard(card)),
                })),
            })),
        };

        let bytes = req.encode_to_vec();
        let decoded =
            v1::ApplyCommandRequest::decode(bytes.as_slice()).expect("decode ApplyCommandRequest");
        assert_eq!(decoded, req);
    }
}
