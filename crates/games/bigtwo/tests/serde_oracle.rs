//! Serde persistence oracle for the Big Two module.
//!
//! The table persists a hand as the [`BigTwoState`] plus its
//! `HandCards`, under a pinned [`BigTwoConfig`], and restores it by
//! deserializing — but nothing checked that persistence surface: the
//! unit tests build restored states as struct literals, and the
//! random walks never serialize. This oracle pins the whole contract
//! a restore depends on:
//!
//! * every variant config (each opening rule crossed with both
//!   variant flags) and every state and card layout along full hands
//!   in those configs round-trips through JSON exactly — by string
//!   and by value, re-serializing to the identical bytes — and the
//!   restored pair behaves identically: legal actions, the timeout
//!   fallback, every seat's view, the hand result, and the exact
//!   transition (state, cards, events) of the next action;
//! * legacy payloads that predate the `#[serde(default)]` variant
//!   flags decode with those flags at their official defaults
//!   (`false`), and a missing `current_owner` decodes as `None`
//!   (serde's `Option` default), while every other field is
//!   required — dropping any one of them is refused;
//! * structurally malformed payloads (wrong types, unknown variants,
//!   out-of-range numbers, a `passed` array of the wrong length, a
//!   duplicated field, truncated or trailing-garbage JSON) are
//!   refused at decode;
//! * values that decode but no legal hand could produce (a non-seat
//!   turn or previous winner, a card id past the deck, a duplicated
//!   finisher) are refused by the engine, not the decoder — decoding
//!   is not validation, and the restored-state invariant checks in
//!   `apply`/`deal` are what keep such a payload from being played.

use std::collections::BTreeSet;
use std::fmt::Debug;

use dekki_game_bigtwo::{
    Action, BigTwo, BigTwoConfig, BigTwoError, BigTwoState, OpeningRule, Phase, hand_result,
};
use dekki_rules_core::{DeterministicEntropy, GameModule, HandCards, Seat};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

/// Round-trip `value` through JSON by string and by value, requiring
/// exact equality and byte-identical re-serialization. Returns the
/// serialized form.
fn round_trip<T>(value: &T, label: &str) -> String
where
    T: serde::Serialize + DeserializeOwned + PartialEq + Debug,
{
    let text = serde_json::to_string(value).expect("serialize");
    let restored: T = serde_json::from_str(&text).expect("deserialize from string");
    assert_eq!(&restored, value, "{label}: string round-trip changed it");
    assert_eq!(
        serde_json::to_string(&restored).expect("re-serialize"),
        text,
        "{label}: re-serialization is not byte-identical"
    );
    let as_value = serde_json::to_value(value).expect("to value");
    let restored: T = serde_json::from_value(as_value).expect("deserialize from value");
    assert_eq!(&restored, value, "{label}: value round-trip changed it");
    text
}

/// The object keys of a serialized struct, sorted.
fn keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .expect("struct serializes as an object")
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

/// Every opening rule a config can name for a real hand: 3♦, or any
/// of the four seats as the previous winner.
fn openings() -> Vec<OpeningRule> {
    let mut openings = vec![OpeningRule::ThreeOfDiamonds];
    openings.extend(SEATS.map(OpeningRule::PreviousWinnerLeads));
    openings
}

/// Every variant config: each opening crossed with both flags.
fn configs() -> Vec<BigTwoConfig> {
    let mut configs = Vec::new();
    for opening in openings() {
        for three_diamonds_every_hand in [false, true] {
            for stop_on_first_out in [false, true] {
                configs.push(BigTwoConfig {
                    opening,
                    three_diamonds_every_hand,
                    stop_on_first_out,
                });
            }
        }
    }
    configs
}

#[test]
fn config_opening_and_phase_round_trip_every_variant() {
    // The exact wire shapes a stored payload carries.
    assert_eq!(
        round_trip(&OpeningRule::ThreeOfDiamonds, "opening 3d"),
        "\"ThreeOfDiamonds\""
    );
    assert_eq!(
        round_trip(&OpeningRule::PreviousWinnerLeads(Seat(2)), "opening pw2"),
        "{\"PreviousWinnerLeads\":2}"
    );
    assert_eq!(
        round_trip(&BigTwoConfig::default(), "default config"),
        "{\"opening\":\"ThreeOfDiamonds\",\"three_diamonds_every_hand\":false,\
         \"stop_on_first_out\":false}"
    );
    assert_eq!(round_trip(&Phase::Playing, "phase playing"), "\"Playing\"");
    assert_eq!(round_trip(&Phase::Done, "phase done"), "\"Done\"");

    // The decoder accepts any seat byte for a previous winner, even a
    // non-seat: validation is the engine's job (checked below).
    for seat in 0..=u8::MAX {
        round_trip(
            &OpeningRule::PreviousWinnerLeads(Seat(seat)),
            "opening any seat byte",
        );
    }
    assert_eq!(OpeningRule::default(), OpeningRule::ThreeOfDiamonds);

    let configs = configs();
    assert_eq!(configs.len(), 20);
    for config in &configs {
        round_trip(config, "config");
        assert_eq!(
            keys(&serde_json::to_value(config).expect("config value")),
            ["opening", "stop_on_first_out", "three_diamonds_every_hand"],
            "config wire keys drifted for {config:?}"
        );
    }
}

/// What the full-hand walk must have seen, so the round-trips cannot
/// silently cover only fresh deals.
#[derive(Default)]
struct Coverage {
    steps: usize,
    opening_required: bool,
    table_occupied: bool,
    someone_passed: bool,
    someone_finished: bool,
    completed: bool,
    stop_on_first_out_completed: bool,
    previous_winner_opened: bool,
}

#[test]
fn state_and_cards_round_trip_along_full_hands_in_every_config() {
    let mut coverage = Coverage::default();
    for config in configs() {
        round_trip(&config, "walk config");
        for seed in [11_u64, 977] {
            let mut entropy = DeterministicEntropy::new(seed);
            let dealt = BigTwo
                .deal(&config, 4, &mut entropy)
                .expect("every variant config deals");
            let mut state = dealt.transition.state;
            let mut cards = dealt.transition.cards;
            if matches!(state.opening(), OpeningRule::PreviousWinnerLeads(_)) {
                coverage.previous_winner_opened = true;
            }
            // A hand always terminates: passes are locked out per
            // round and every lead play sheds cards. The cap turns a
            // regression into a failure instead of a hang.
            for step in 0..1_000_usize {
                coverage.steps += 1;
                coverage.opening_required |= state.opening_card_required();
                coverage.table_occupied |= !state.current_play().is_empty();
                coverage.someone_passed |= SEATS.iter().any(|seat| state.has_passed(*seat));
                coverage.someone_finished |= !state.finish_order().is_empty();

                let state_text = round_trip(&state, "state");
                round_trip(&cards, "cards");
                assert_eq!(
                    keys(&serde_json::from_str::<Value>(&state_text).expect("state json")),
                    [
                        "current_owner",
                        "current_play",
                        "finish_order",
                        "opening",
                        "opening_done",
                        "passed",
                        "phase",
                        "stop_on_first_out",
                        "turn",
                    ],
                    "state wire keys drifted at step {step} of {config:?} seed {seed}"
                );

                // The restored pair behaves identically to the live one.
                let restored_state: BigTwoState =
                    serde_json::from_str(&state_text).expect("restore state");
                let restored_cards: HandCards =
                    serde_json::from_str(&serde_json::to_string(&cards).expect("serialize cards"))
                        .expect("restore cards");
                assert_eq!(restored_state.is_complete(), state.is_complete());
                assert_eq!(
                    hand_result(&restored_state, &restored_cards),
                    hand_result(&state, &cards),
                    "hand result differs after restore at step {step}"
                );
                for seat in SEATS {
                    assert_eq!(
                        BigTwo.legal_actions(&restored_state, &restored_cards, seat),
                        BigTwo.legal_actions(&state, &cards, seat),
                        "legal actions for {seat:?} differ after restore at step {step}"
                    );
                    assert_eq!(
                        BigTwo.automatic_action(&restored_state, &restored_cards, seat),
                        BigTwo.automatic_action(&state, &cards, seat),
                        "timeout fallback for {seat:?} differs after restore at step {step}"
                    );
                    assert_eq!(
                        restored_state.view(&restored_cards, seat),
                        state.view(&cards, seat),
                        "view for {seat:?} differs after restore at step {step}"
                    );
                }

                if state.is_complete() {
                    coverage.completed = true;
                    coverage.stop_on_first_out_completed |= state.stop_on_first_out();
                    assert!(
                        hand_result(&state, &cards).is_some(),
                        "a completed hand has a result"
                    );
                    break;
                }
                assert!(
                    step < 999,
                    "hand did not terminate for {config:?} seed {seed}"
                );

                // Pick the next action deterministically, passing
                // regularly so pass/lockout states are restored too.
                let turn = state.turn();
                let legal = BigTwo.legal_actions(&state, &cards, turn);
                assert!(!legal.is_empty(), "the turn seat always has a move");
                let action = if step % 4 == 3 && legal.contains(&Action::Pass) {
                    Action::Pass
                } else {
                    legal[(step * 7 + 3) % legal.len()].clone()
                };
                // Applying it to the restored pair yields the exact
                // same transition: state, cards, and events.
                let expected = BigTwo
                    .apply(&state, &cards, turn, &action)
                    .expect("a legal action applies");
                let restored = BigTwo
                    .apply(&restored_state, &restored_cards, turn, &action)
                    .expect("a legal action applies after restore");
                assert_eq!(
                    restored, expected,
                    "transition differs after restore at step {step} of {config:?} seed {seed}"
                );
                state = expected.state;
                cards = expected.cards;
            }
        }
    }
    assert!(coverage.steps > 1_000, "walk too short: {}", coverage.steps);
    assert!(
        coverage.opening_required,
        "never saw the opening-card state"
    );
    assert!(coverage.table_occupied, "never saw an occupied table");
    assert!(coverage.someone_passed, "never saw a pass");
    assert!(coverage.someone_finished, "never saw a finisher");
    assert!(coverage.completed, "never completed a hand");
    assert!(
        coverage.stop_on_first_out_completed,
        "never completed a stop-on-first-out hand"
    );
    assert!(
        coverage.previous_winner_opened,
        "never saw a previous-winner opening"
    );
}

/// A dealt state (default config) as JSON, plus its cards, for the
/// payload-mutation tests.
fn dealt_payload() -> (Value, HandCards) {
    let mut entropy = DeterministicEntropy::new(42);
    let dealt = BigTwo
        .deal(&BigTwoConfig::default(), 4, &mut entropy)
        .expect("default config deals");
    (
        serde_json::to_value(&dealt.transition.state).expect("state value"),
        dealt.transition.cards,
    )
}

#[test]
fn legacy_payloads_missing_defaulted_flags_decode_to_official_defaults() {
    // Config: each variant flag may be absent (a payload from before
    // the flag existed) and decodes to the official default, false,
    // with the other fields preserved exactly.
    let full = BigTwoConfig {
        opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
        three_diamonds_every_hand: true,
        stop_on_first_out: true,
    };
    for (dropped, expected) in [
        (
            vec!["three_diamonds_every_hand"],
            BigTwoConfig {
                three_diamonds_every_hand: false,
                ..full
            },
        ),
        (
            vec!["stop_on_first_out"],
            BigTwoConfig {
                stop_on_first_out: false,
                ..full
            },
        ),
        (
            vec!["three_diamonds_every_hand", "stop_on_first_out"],
            BigTwoConfig {
                three_diamonds_every_hand: false,
                stop_on_first_out: false,
                ..full
            },
        ),
    ] {
        let mut payload = serde_json::to_value(full).expect("config value");
        for field in &dropped {
            payload
                .as_object_mut()
                .expect("config object")
                .remove(*field);
        }
        let decoded: BigTwoConfig = serde_json::from_value(payload).expect("legacy config decodes");
        assert_eq!(decoded, expected, "dropping {dropped:?}");
    }
    // The opening rule itself is not defaulted at the field level: a
    // payload naming no opening is refused, however old it is.
    assert_eq!(
        serde_json::from_str::<BigTwoConfig>("{\"opening\":\"ThreeOfDiamonds\"}")
            .expect("opening-only config decodes"),
        BigTwoConfig::default()
    );
    for payload in ["{}", "{\"stop_on_first_out\":true}"] {
        assert!(
            serde_json::from_str::<BigTwoConfig>(payload).is_err(),
            "config without an opening must be refused: {payload}"
        );
    }

    // State: `stop_on_first_out` is defaulted by attribute and
    // `current_owner` by being an `Option`. Dropping the flag from a
    // stop-on-first-out hand restores the official default and
    // leaves every other field untouched; dropping any other field
    // is refused.
    let config = BigTwoConfig {
        stop_on_first_out: true,
        ..BigTwoConfig::default()
    };
    let mut entropy = DeterministicEntropy::new(42);
    let dealt = BigTwo.deal(&config, 4, &mut entropy).expect("deals");
    let state = dealt.transition.state;
    assert!(state.stop_on_first_out());
    let payload = serde_json::to_value(&state).expect("state value");
    let field_names: BTreeSet<&str> = keys(&payload).into_iter().collect();
    for field in field_names {
        let mut legacy = payload.clone();
        legacy.as_object_mut().expect("state object").remove(field);
        let decoded = serde_json::from_value::<BigTwoState>(legacy);
        if field == "stop_on_first_out" {
            let decoded = decoded.expect("legacy state without the flag decodes");
            assert!(!decoded.stop_on_first_out(), "official default is false");
            assert_eq!(decoded.turn(), state.turn());
            assert_eq!(decoded.opening(), state.opening());
            assert_eq!(decoded.current_play(), state.current_play());
            assert_eq!(decoded.current_owner(), state.current_owner());
            assert_eq!(decoded.finish_order(), state.finish_order());
            assert_eq!(decoded.is_complete(), state.is_complete());
            assert_eq!(
                decoded.opening_card_required(),
                state.opening_card_required()
            );
            // And it re-serializes as the same payload with the flag
            // written back at its default.
            let mut expected = payload.clone();
            expected["stop_on_first_out"] = json!(false);
            assert_eq!(
                serde_json::to_value(&decoded).expect("re-serialize legacy state"),
                expected
            );
        } else if field == "current_owner" {
            // An `Option` field defaults to `None` when absent, even
            // with no `#[serde(default)]` attribute.
            let decoded = decoded.expect("legacy state without an owner decodes");
            assert_eq!(decoded.current_owner(), None);
            assert_eq!(decoded.turn(), state.turn());
            assert_eq!(decoded.stop_on_first_out(), state.stop_on_first_out());
        } else {
            assert!(
                decoded.is_err(),
                "state without required field {field} must be refused"
            );
        }
    }

    // That `Option` default also applies mid-round: dropping the
    // owner of an occupied table decodes as ownerless (and the
    // engine then refuses the restored state, as the
    // decoded-but-impossible test pins for other invariant breaks).
    let (base, cards) = dealt_payload();
    let dealt_state: BigTwoState = serde_json::from_value(base).expect("dealt payload decodes");
    let turn = dealt_state.turn();
    let legal = BigTwo.legal_actions(&dealt_state, &cards, turn);
    let played = BigTwo
        .apply(&dealt_state, &cards, turn, &legal[0])
        .expect("opening play applies");
    assert_eq!(played.state.current_owner(), Some(turn));
    let mut payload = serde_json::to_value(&played.state).expect("played state value");
    payload
        .as_object_mut()
        .expect("state object")
        .remove("current_owner");
    let decoded: BigTwoState =
        serde_json::from_value(payload).expect("ownerless occupied table decodes");
    assert_eq!(decoded.current_owner(), None);
    assert_eq!(decoded.current_play(), played.state.current_play());
    assert!(
        BigTwo
            .apply(&decoded, &played.cards, decoded.turn(), &Action::Pass)
            .is_err(),
        "an ownerless occupied table must not be playable"
    );

    // Unknown fields are ignored, so a payload written by a newer
    // version still restores under this one.
    let mut payload = serde_json::to_value(full).expect("config value");
    payload["future_variant_flag"] = json!(true);
    assert_eq!(
        serde_json::from_value::<BigTwoConfig>(payload).expect("unknown config field ignored"),
        full
    );
    let (mut payload, _cards) = dealt_payload();
    payload["future_state_field"] = json!({"nested": [1, 2, 3]});
    assert!(
        serde_json::from_value::<BigTwoState>(payload).is_ok(),
        "unknown state field ignored"
    );
}

#[test]
fn malformed_payloads_are_refused_at_decode() {
    let (base, _cards) = dealt_payload();
    let mutate = |field: &str, value: Value| {
        let mut payload = base.clone();
        payload[field] = value;
        payload
    };
    // Each payload breaks exactly one structural rule of the state
    // schema: a wrong type, an unknown variant, a number outside
    // its field's range, or a fixed-size array of the wrong length.
    let malformed_states: Vec<(&str, Value)> = vec![
        ("turn as string", mutate("turn", json!("1"))),
        ("turn past u8", mutate("turn", json!(256))),
        ("turn negative", mutate("turn", json!(-1))),
        ("turn fractional", mutate("turn", json!(1.5))),
        ("turn null", mutate("turn", Value::Null)),
        (
            "passed too short",
            mutate("passed", json!([false, false, false])),
        ),
        (
            "passed too long",
            mutate("passed", json!([false, false, false, false, false])),
        ),
        (
            "passed non-bool",
            mutate("passed", json!([false, 0, false, false])),
        ),
        ("passed not array", mutate("passed", json!(false))),
        (
            "current_play card past u8",
            mutate("current_play", json!([256])),
        ),
        (
            "current_play negative card",
            mutate("current_play", json!([-1])),
        ),
        (
            "current_play card as string",
            mutate("current_play", json!(["3d"])),
        ),
        ("current_play not array", mutate("current_play", json!(14))),
        (
            "current_owner as string",
            mutate("current_owner", json!("1")),
        ),
        ("current_owner past u8", mutate("current_owner", json!(256))),
        (
            "finish_order seat past u8",
            mutate("finish_order", json!([1, 256])),
        ),
        (
            "finish_order seat as string",
            mutate("finish_order", json!(["1"])),
        ),
        ("phase lowercase", mutate("phase", json!("playing"))),
        ("phase unknown", mutate("phase", json!("Finished"))),
        ("phase as object", mutate("phase", json!({"Playing": 1}))),
        (
            "opening unknown",
            mutate("opening", json!("PreviousWinner")),
        ),
        (
            "opening winner as string",
            mutate("opening", json!({"PreviousWinnerLeads": "2"})),
        ),
        (
            "opening winner past u8",
            mutate("opening", json!({"PreviousWinnerLeads": 256})),
        ),
        (
            "opening unit variant with payload",
            mutate("opening", json!({"ThreeOfDiamonds": 1})),
        ),
        (
            "opening_done as string",
            mutate("opening_done", json!("false")),
        ),
        ("opening_done as number", mutate("opening_done", json!(0))),
        (
            "stop flag as string",
            mutate("stop_on_first_out", json!("true")),
        ),
    ];
    for (label, payload) in malformed_states {
        assert!(
            serde_json::from_value::<BigTwoState>(payload).is_err(),
            "malformed state must be refused: {label}"
        );
    }
    // A state is an object, never a bare scalar or array.
    for payload in ["null", "[]", "\"Playing\"", "1", "true"] {
        assert!(
            serde_json::from_str::<BigTwoState>(payload).is_err(),
            "non-object state must be refused: {payload}"
        );
    }
    // Truncated JSON, trailing garbage, and a duplicated field.
    let text = serde_json::to_string(&base).expect("state text");
    assert!(serde_json::from_str::<BigTwoState>(&text[..text.len() - 1]).is_err());
    assert!(serde_json::from_str::<BigTwoState>(&format!("{text} garbage")).is_err());
    assert!(
        serde_json::from_str::<BigTwoState>(
            "{\"opening\":\"ThreeOfDiamonds\",\"turn\":1,\"turn\":2,\"current_play\":[],\
         \"current_owner\":null,\"passed\":[false,false,false,false],\"finish_order\":[],\
         \"phase\":\"Playing\",\"opening_done\":false}"
        )
        .is_err()
    );

    // The same structural rules bind the config, opening, and phase.
    for payload in [
        "{\"opening\":\"PreviousWinner\",\"three_diamonds_every_hand\":false,\
         \"stop_on_first_out\":false}",
        "{\"opening\":{\"PreviousWinnerLeads\":256}}",
        "{\"opening\":\"ThreeOfDiamonds\",\"three_diamonds_every_hand\":\"yes\"}",
        "{\"opening\":\"ThreeOfDiamonds\",\"stop_on_first_out\":1}",
        "null",
        "[]",
    ] {
        assert!(
            serde_json::from_str::<BigTwoConfig>(payload).is_err(),
            "malformed config must be refused: {payload}"
        );
    }
    for payload in [
        "\"PreviousWinner\"",
        "{\"PreviousWinnerLeads\":-1}",
        "2",
        "null",
    ] {
        assert!(
            serde_json::from_str::<OpeningRule>(payload).is_err(),
            "malformed opening must be refused: {payload}"
        );
    }
    for payload in ["\"playing\"", "\"Finished\"", "0", "null"] {
        assert!(
            serde_json::from_str::<Phase>(payload).is_err(),
            "malformed phase must be refused: {payload}"
        );
    }
}

#[test]
fn decoded_but_impossible_values_are_refused_by_the_engine() {
    let (base, cards) = dealt_payload();

    // A non-seat turn decodes (a seat is just a byte on the wire) but
    // offers no legal actions and refuses every action.
    for turn in [0_u8, 5, 255] {
        let mut payload = base.clone();
        payload["turn"] = json!(turn);
        let state: BigTwoState =
            serde_json::from_value(payload).expect("a non-seat turn still decodes");
        assert_eq!(state.turn(), Seat(turn));
        assert!(BigTwo.legal_actions(&state, &cards, Seat(turn)).is_empty());
        assert_eq!(
            BigTwo.apply(&state, &cards, Seat(turn), &Action::Pass),
            Err(BigTwoError::IllegalCombination),
            "non-seat turn {turn}"
        );
    }

    // A card id past the 52-card deck on the table, a non-seat table
    // owner, and a duplicated finisher all decode, and all refuse.
    for (label, edits) in [
        (
            "card past the deck",
            vec![("current_play", json!([52])), ("current_owner", json!(1))],
        ),
        (
            "largest card byte",
            vec![("current_play", json!([255])), ("current_owner", json!(1))],
        ),
        ("non-seat owner", vec![("current_owner", json!(9))]),
        ("duplicated finisher", vec![("finish_order", json!([1, 1]))]),
    ] {
        let mut payload = base.clone();
        for (field, value) in edits {
            payload[field] = value;
        }
        payload["opening_done"] = json!(true);
        let state: BigTwoState =
            serde_json::from_value(payload).unwrap_or_else(|_| panic!("{label} decodes"));
        let turn = state.turn();
        assert_eq!(
            BigTwo.apply(&state, &cards, turn, &Action::Pass),
            Err(BigTwoError::IllegalCombination),
            "{label}"
        );
    }

    // A hand marked done with no finishing order decodes as complete
    // but yields no result and no moves.
    let mut payload = base.clone();
    payload["phase"] = json!("Done");
    let state: BigTwoState = serde_json::from_value(payload).expect("done-without-order decodes");
    assert!(state.is_complete());
    assert_eq!(hand_result(&state, &cards), None);
    for seat in SEATS {
        assert!(BigTwo.legal_actions(&state, &cards, seat).is_empty());
    }

    // A previous winner who is not a seat decodes in the config, and
    // the deal refuses it — unless 3♦ opens every hand, which
    // overrides the carried winner entirely.
    for winner in [0_u8, 5, 255] {
        let config: BigTwoConfig = serde_json::from_value(json!({
            "opening": {"PreviousWinnerLeads": winner},
            "three_diamonds_every_hand": false,
            "stop_on_first_out": false,
        }))
        .expect("a non-seat previous winner still decodes");
        let mut entropy = DeterministicEntropy::new(7);
        assert_eq!(
            BigTwo.deal(&config, 4, &mut entropy).map(|_| ()),
            Err(BigTwoError::SeatCount(winner)),
            "previous winner {winner}"
        );
        let overridden = BigTwoConfig {
            three_diamonds_every_hand: true,
            ..config
        };
        let mut entropy = DeterministicEntropy::new(7);
        let dealt = BigTwo
            .deal(&overridden, 4, &mut entropy)
            .expect("3d-every-hand overrides the carried winner");
        assert_eq!(
            dealt.transition.state.opening(),
            OpeningRule::ThreeOfDiamonds
        );
    }
}
