//! Hand-result oracle for the Big Two module.
//!
//! The scoring oracle checks [`HandResult::winner`] and the standings
//! tally over hand-built results, and the finish oracle checks folding
//! a completed hand into a run — but neither isolates [`hand_result`]
//! itself, the projection the table reads a completed hand's result
//! through, over the restored states a persisted payload can name.
//! This oracle derives that projection independently from
//! `docs/rules/big-two.md` and the completed-hand contract: a result
//! exists exactly when the hand is complete and every leg of a legal
//! completion holds —
//!
//! * the opening play happened, under an opening rule naming a real
//!   leader who actually played (the 3♦ is among the played cards
//!   under the 3♦ rule; the previous winner holds fewer than the 13
//!   cards dealt under theirs);
//! * the table is cleared: no current play, owner, passed seat, or
//!   card left in the Trick, and every card of the deck sits in a
//!   seat's hand or the Discard — never undealt, parked in another
//!   game's zone, or in a non-seat's hand;
//! * the finish order is a permutation of the four seats, no seat
//!   holds more than the 13 cards it was dealt, the turn still names
//!   the seat whose play ended the hand (the winner under
//!   stop-on-first-out, the third finisher otherwise), and the cards
//!   left match the selected ending (standard: first three finishers
//!   empty-handed, last seat still holding cards; stop-on-first-out:
//!   winner empty-handed, the rest holding cards ranked by fewest
//!   left, ties by lower seat).
//!
//! Genuinely played hands under every opening rule and both endings
//! are checked at every step (no result before completion, the exact
//! result at completion). Completed hands are then mutated one leg at
//! a time — state fields through their serialized form, card zones
//! through moves — including mutations that stay consistent (a
//! finish-order permutation the cards left still fit, an opening rule
//! swapped for another leader who played), and sole-cause counters
//! prove each refusal leg was exercised in isolation, so no leg can
//! silently drop out of the projection.

use std::collections::BTreeMap;

use dekki_game_bigtwo::{
    BigTwo, BigTwoConfig, BigTwoState, HandResult, OpeningRule, hand_result, opening_card,
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, HandCards, Seat, Zone};
use serde_json::{Value, json};

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

fn is_seat(seat: Seat) -> bool {
    SEATS.contains(&seat)
}

fn cards_left(cards: &HandCards) -> [u8; 4] {
    SEATS.map(|seat| {
        u8::try_from(cards.cards_in(Zone::Hand(seat)).len()).expect("a hand fits in u8")
    })
}

fn left(cards_left: &[u8; 4], seat: Seat) -> u8 {
    cards_left[usize::from(seat.0 - 1)]
}

/// Every leg of a legal completion that `state`/`cards` break, named.
/// An empty list on a complete hand means a result exists. Legs that
/// cannot be judged once an earlier leg breaks (the ending pattern
/// needs a finish-order permutation to index) are skipped, so a
/// single-leg mutation reports exactly that leg.
fn broken_legs(state: &BigTwoState, cards: &HandCards) -> Vec<&'static str> {
    let mut legs = Vec::new();
    // The one state field with no accessor: whether the opening play
    // happened, read from the serialized payload a restore carries.
    let payload = serde_json::to_value(state).expect("state value");
    let opening_done = payload["opening_done"].as_bool().expect("opening_done");
    if !state.is_complete() {
        legs.push("not_complete");
    }
    if !opening_done {
        legs.push("opening_not_done");
    }
    let leader = match state.opening() {
        OpeningRule::ThreeOfDiamonds => None,
        OpeningRule::PreviousWinnerLeads(winner) => Some(winner),
    };
    if leader.is_some_and(|winner| !is_seat(winner)) {
        legs.push("opening_leader_not_seat");
    }
    let misplaced = Card::standard_deck()
        .iter()
        .any(|card| match cards.zone_of(*card) {
            Some(Zone::Hand(seat)) => !is_seat(seat),
            Some(Zone::Trick | Zone::Discard) => false,
            _ => true,
        });
    if misplaced {
        legs.push("card_misplaced");
    }
    if opening_done
        && leader.is_none()
        && !matches!(
            cards.zone_of(opening_card()),
            Some(Zone::Trick | Zone::Discard)
        )
    {
        legs.push("opening_card_not_played");
    }
    if !cards.cards_in(Zone::Trick).is_empty() {
        legs.push("trick_not_empty");
    }
    if !state.current_play().is_empty() {
        legs.push("current_play_present");
    }
    if state.current_owner().is_some() {
        legs.push("current_owner_present");
    }
    if SEATS.iter().any(|seat| state.has_passed(*seat)) {
        legs.push("passed_present");
    }
    let order = state.finish_order();
    let mut sorted: Vec<u8> = order.iter().map(|seat| seat.0).collect();
    sorted.sort_unstable();
    let permutation = sorted == [1, 2, 3, 4];
    if !permutation {
        legs.push("finish_order_not_permutation");
    }
    let left_counts = cards_left(cards);
    if left_counts.iter().any(|count| *count > 13) {
        legs.push("cards_left_over_13");
    }
    if opening_done
        && let Some(winner) = leader
        && is_seat(winner)
        && left(&left_counts, winner) >= 13
    {
        legs.push("opening_leader_never_played");
    }
    if permutation {
        let (ending_turn, pattern_holds) = if state.stop_on_first_out() {
            let ranked = order[1..].windows(2).all(|pair| {
                (left(&left_counts, pair[0]), pair[0].0) < (left(&left_counts, pair[1]), pair[1].0)
            });
            (
                order[0],
                left(&left_counts, order[0]) == 0
                    && order[1..].iter().all(|seat| left(&left_counts, *seat) > 0)
                    && ranked,
            )
        } else {
            (
                order[2],
                order[..3].iter().all(|seat| left(&left_counts, *seat) == 0)
                    && left(&left_counts, order[3]) > 0,
            )
        };
        if state.turn() != ending_turn {
            legs.push("turn_not_ending_seat");
        }
        if !pattern_holds {
            legs.push("ending_pattern");
        }
    }
    legs
}

/// The result the rules name for `state`/`cards`, or `None`.
fn expected_result(state: &BigTwoState, cards: &HandCards) -> Option<HandResult> {
    if broken_legs(state, cards).is_empty() {
        Some(HandResult {
            finish_order: state.finish_order().to_vec(),
            cards_left: cards_left(cards),
        })
    } else {
        None
    }
}

/// Check `hand_result` against the oracle; returns the broken legs.
fn check(state: &BigTwoState, cards: &HandCards, label: &str) -> Vec<&'static str> {
    let expected = expected_result(state, cards);
    let actual = hand_result(state, cards);
    assert_eq!(actual, expected, "{label}");
    if let Some(result) = &actual {
        assert_eq!(
            result.winner(),
            result.finish_order.first().copied(),
            "{label}: a produced result names its winner"
        );
    }
    broken_legs(state, cards)
}

/// Every config a hand can be dealt under: each opening rule crossed
/// with both endings, plus the 3♦-every-hand override of a carried
/// previous winner under both endings.
fn configs() -> Vec<BigTwoConfig> {
    let mut configs = Vec::new();
    let mut openings = vec![OpeningRule::ThreeOfDiamonds];
    openings.extend(SEATS.map(OpeningRule::PreviousWinnerLeads));
    for opening in openings {
        for stop_on_first_out in [false, true] {
            configs.push(BigTwoConfig {
                opening,
                three_diamonds_every_hand: false,
                stop_on_first_out,
            });
        }
    }
    for stop_on_first_out in [false, true] {
        configs.push(BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
            three_diamonds_every_hand: true,
            stop_on_first_out,
        });
    }
    configs
}

/// Play one hand out with the timeout fallback, checking the oracle
/// at every step. Returns the completed state and cards.
fn play_out(config: &BigTwoConfig, seed: u64, label: &str) -> (BigTwoState, HandCards) {
    let dealt = BigTwo
        .deal(config, 4, &mut DeterministicEntropy::new(seed))
        .unwrap_or_else(|error| panic!("{label}: deal: {error}"));
    let mut state = dealt.transition.state;
    let mut cards = dealt.transition.cards;
    let mut steps = 0;
    loop {
        let legs = check(&state, &cards, &format!("{label} step {steps}"));
        if state.is_complete() {
            assert!(
                legs.is_empty(),
                "{label}: a genuine completion breaks no leg"
            );
            return (state, cards);
        }
        assert!(
            legs.contains(&"not_complete"),
            "{label} step {steps}: incompletion withholds the result"
        );
        let turn = state.turn();
        let action = BigTwo
            .automatic_action(&state, &cards, turn)
            .unwrap_or_else(|| panic!("{label} step {steps}: fallback exists"));
        let next = BigTwo
            .apply(&state, &cards, turn, &action)
            .unwrap_or_else(|error| panic!("{label} step {steps}: fallback refused: {error}"));
        state = next.state;
        cards = next.cards;
        steps += 1;
        assert!(steps <= 500, "{label}: hand did not finish");
    }
}

#[test]
fn hand_result_matches_oracle_at_every_step_of_genuine_hands() {
    let mut endings = [0usize; 2];
    for (variant, config) in configs().iter().enumerate() {
        for seed in 0..3u64 {
            let label = format!("variant {variant} seed {seed}");
            let (state, cards) = play_out(
                config,
                seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add(variant as u64 + 1),
                &label,
            );
            endings[usize::from(state.stop_on_first_out())] += 1;
            let result = hand_result(&state, &cards).expect("completed hand has a result");
            assert_eq!(result.finish_order, state.finish_order(), "{label}");
            assert_eq!(result.cards_left, cards_left(&cards), "{label}");
        }
    }
    assert!(endings[0] > 0 && endings[1] > 0, "both endings played");
}

/// A genuine completed state with one field mutated through its
/// serialized form, as a restored payload could carry it.
fn mutated(state: &BigTwoState, mutate: impl FnOnce(&mut Value)) -> BigTwoState {
    let mut payload = serde_json::to_value(state).expect("state value");
    mutate(&mut payload);
    serde_json::from_value(payload).expect("mutated state decodes")
}

/// `cards` with `card` moved from wherever it sits to `to`.
fn moved(cards: &HandCards, card: Card, to: Zone) -> HandCards {
    let mut cards = cards.clone();
    let from = cards.zone_of(card).expect("card is placed");
    if from != to {
        cards
            .move_card(card, from, to)
            .unwrap_or_else(|error| panic!("move {card:?} to {to:?}: {error}"));
    }
    cards
}

/// Discard cards other than the opening card, for zone mutations that
/// must not disturb the opening-card leg.
fn spare_discard(cards: &HandCards) -> Vec<Card> {
    cards
        .cards_in(Zone::Discard)
        .into_iter()
        .filter(|card| *card != opening_card())
        .collect()
}

#[test]
fn restored_completed_states_match_oracle_leg_by_leg() {
    // One genuine completion per opening kind crossed with ending.
    let bases: Vec<(String, BigTwoState, HandCards)> = [
        ("3d standard", OpeningRule::ThreeOfDiamonds, false),
        ("3d stop", OpeningRule::ThreeOfDiamonds, true),
        (
            "prev standard",
            OpeningRule::PreviousWinnerLeads(Seat(2)),
            false,
        ),
        ("prev stop", OpeningRule::PreviousWinnerLeads(Seat(2)), true),
    ]
    .into_iter()
    .map(|(label, opening, stop_on_first_out)| {
        let config = BigTwoConfig {
            opening,
            three_diamonds_every_hand: false,
            stop_on_first_out,
        };
        let (state, cards) = play_out(&config, 42, label);
        (label.to_string(), state, cards)
    })
    .collect();

    let mut sole_cause: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut accepted = 0usize;
    let mut record = |legs: Vec<&'static str>| {
        if legs.is_empty() {
            accepted += 1;
        } else if legs.len() == 1 {
            *sole_cause.entry(legs[0]).or_default() += 1;
        }
    };

    for (label, state, cards) in &bases {
        let order = state.finish_order().to_vec();
        record(check(state, cards, &format!("{label}: control")));

        // State-field mutations, one at a time.
        let mut state_cases: Vec<(String, BigTwoState)> = vec![
            (
                "phase playing".into(),
                mutated(state, |p| p["phase"] = json!("Playing")),
            ),
            (
                "opening not done".into(),
                mutated(state, |p| p["opening_done"] = json!(false)),
            ),
            (
                "ending flipped".into(),
                mutated(state, |p| {
                    p["stop_on_first_out"] = json!(!state.stop_on_first_out());
                }),
            ),
            (
                "owner present".into(),
                mutated(state, |p| p["current_owner"] = json!(order[0].0)),
            ),
            (
                "current play present".into(),
                mutated(state, |p| {
                    p["current_play"] =
                        json!([serde_json::to_value(opening_card()).expect("card")]);
                }),
            ),
        ];
        for seat in SEATS.into_iter().chain([Seat(0), Seat(5)]) {
            state_cases.push((
                format!("turn {seat:?}"),
                mutated(state, |p| p["turn"] = json!(seat.0)),
            ));
            state_cases.push((
                format!("opening prev winner {seat:?}"),
                mutated(state, |p| {
                    p["opening"] = json!({ "PreviousWinnerLeads": seat.0 });
                }),
            ));
        }
        state_cases.push((
            "opening 3d".into(),
            mutated(state, |p| p["opening"] = json!("ThreeOfDiamonds")),
        ));
        for index in 0..4 {
            state_cases.push((
                format!("passed[{index}]"),
                mutated(state, |p| p["passed"][index] = json!(true)),
            ));
        }
        // Every finish-order permutation (some stay consistent), plus
        // malformed orders.
        let mut permutations: Vec<Vec<Seat>> = Vec::new();
        fn permute(prefix: &mut Vec<Seat>, rest: &mut Vec<Seat>, out: &mut Vec<Vec<Seat>>) {
            if rest.is_empty() {
                out.push(prefix.clone());
                return;
            }
            for index in 0..rest.len() {
                let seat = rest.remove(index);
                prefix.push(seat);
                permute(prefix, rest, out);
                prefix.pop();
                rest.insert(index, seat);
            }
        }
        permute(&mut Vec::new(), &mut SEATS.to_vec(), &mut permutations);
        assert_eq!(permutations.len(), 24);
        for permutation in permutations {
            let seats: Vec<u8> = permutation.iter().map(|seat| seat.0).collect();
            state_cases.push((
                format!("finish order {seats:?}"),
                mutated(state, |p| p["finish_order"] = json!(seats)),
            ));
        }
        for malformed in [
            vec![],
            vec![order[0].0],
            vec![order[0].0, order[1].0, order[2].0],
            vec![order[0].0, order[0].0, order[1].0, order[2].0],
            vec![0, order[1].0, order[2].0, order[3].0],
            vec![5, order[1].0, order[2].0, order[3].0],
            vec![order[0].0, order[1].0, order[2].0, order[3].0, order[0].0],
        ] {
            state_cases.push((
                format!("malformed finish order {malformed:?}"),
                mutated(state, |p| p["finish_order"] = json!(malformed)),
            ));
        }
        for (case, mutated_state) in &state_cases {
            record(check(mutated_state, cards, &format!("{label}: {case}")));
        }

        // Card-zone mutations: one spare discard card parked in every
        // zone a payload could name, and the opening card likewise.
        let spare = spare_discard(cards)[0];
        for zone in [
            Zone::Burn,
            Zone::Board,
            Zone::Kitty,
            Zone::Public,
            Zone::Trick,
            Zone::Discard,
            Zone::Hand(Seat(0)),
            Zone::Hand(Seat(5)),
        ]
        .into_iter()
        .chain(SEATS.map(Zone::Hand))
        {
            record(check(
                state,
                &moved(cards, spare, zone),
                &format!("{label}: spare discard card to {zone:?}"),
            ));
            record(check(
                state,
                &moved(cards, opening_card(), zone),
                &format!("{label}: opening card to {zone:?}"),
            ));
        }
        // Every card still held, sent to the discard one at a time.
        for seat in SEATS {
            for card in cards.cards_in(Zone::Hand(seat)) {
                record(check(
                    state,
                    &moved(cards, card, Zone::Discard),
                    &format!("{label}: held {card:?} discarded"),
                ));
            }
        }
    }

    // Sole-cause constructions the generic mutations cannot isolate.
    let (_, state, cards) = &bases[0]; // 3♦, standard ending.
    let order = state.finish_order().to_vec();
    let last = order[3];
    // Opening card back in the last seat's hand: only the
    // opening-card leg breaks (the pattern still fits).
    if cards_left(cards)[usize::from(last.0 - 1)] < 13 {
        record(check(
            state,
            &moved(cards, opening_card(), Zone::Hand(last)),
            "sole: opening card unplayed",
        ));
    }
    // Last seat holding 14: only the 13-card cap breaks.
    let mut overfull = cards.clone();
    let needed = 14 - usize::from(cards_left(cards)[usize::from(last.0 - 1)]);
    for card in spare_discard(cards).into_iter().take(needed) {
        overfull = moved(&overfull, card, Zone::Hand(last));
    }
    record(check(state, &overfull, "sole: last seat overfull"));
    // Previous winner named as the last seat, restored to a full 13:
    // only the leader-played leg breaks.
    let mut full = cards.clone();
    let needed = 13 - usize::from(cards_left(cards)[usize::from(last.0 - 1)]);
    for card in spare_discard(cards).into_iter().take(needed) {
        full = moved(&full, card, Zone::Hand(last));
    }
    let leader_state = mutated(state, |p| {
        p["opening"] = json!({ "PreviousWinnerLeads": last.0 });
    });
    record(check(&leader_state, &full, "sole: leader never played"));

    assert!(accepted > 0, "consistent mutations still produce results");
    for leg in [
        "not_complete",
        "opening_not_done",
        "opening_leader_not_seat",
        "card_misplaced",
        "opening_card_not_played",
        "trick_not_empty",
        "current_play_present",
        "current_owner_present",
        "passed_present",
        "finish_order_not_permutation",
        "cards_left_over_13",
        "opening_leader_never_played",
        "turn_not_ending_seat",
        "ending_pattern",
    ] {
        assert!(
            sole_cause.get(leg).copied().unwrap_or(0) > 0,
            "leg {leg} exercised in isolation (sole-cause counts: {sole_cause:?})"
        );
    }
}
