//! View-projection oracle for the Big Two module.
//!
//! The random walk checks `view` along genuinely played hands and the
//! serde oracle checks a restored pair views identically, but nothing
//! checked the projection itself over the restored states and card
//! layouts a persisted payload can name — a non-seat turn, owner or
//! finisher, an illegal or duplicated combination on the table, cards
//! parked in a non-seat's hand zone or piled into one seat — nor who
//! may ask for a view. This oracle derives the expected
//! [`BigTwoViewData`] independently from the serialized state payload
//! and the card zones, following the view contract in
//! `docs/rules/big-two.md` and `api/dekki/card/v1/big_two.proto`:
//!
//! * the public table fields (current play, owner, turn, finish
//!   order) project verbatim, whatever a restored payload names;
//! * passed seats are the four real seats in seat order whose passed
//!   flag is set — never a non-seat;
//! * cards left counts each real seat's hand zone only: cards parked
//!   in a non-seat hand, the Trick or the Discard count for nobody,
//!   and an oversized restored hand counts in full;
//! * hand-complete is exactly the `Done` phase, and the opening card
//!   is required exactly before the opening play of a 3♦ hand;
//! * pattern groups come from the viewer's own hand only (the
//!   grouping itself is checked by the grouping oracle). A viewer
//!   that is not one of the four seats has no hand to group: cards
//!   parked in its zone stay hidden, so no view ever groups a card
//!   outside the viewer's real hand.
//!
//! Genuine hands anchor the projection at every step for real and
//! non-seat viewers alike; completed and mid-hand states are then
//! mutated one field at a time through their serialized form, and
//! card layouts are mutated through zone moves, with sole-cause
//! counters proving each mutated leg was exercised.

use dekki_game_bigtwo::{
    BigTwo, BigTwoConfig, BigTwoState, BigTwoViewData, OpeningRule, group_patterns, opening_card,
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, HandCards, Rank, Seat, Suit, Zone};
use serde_json::{Value, json};

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];
const VIEWERS: [Seat; 7] = [
    Seat(0),
    Seat(1),
    Seat(2),
    Seat(3),
    Seat(4),
    Seat(5),
    Seat(255),
];

fn is_seat(seat: Seat) -> bool {
    SEATS.contains(&seat)
}

fn seat_of(value: &Value) -> Seat {
    Seat(u8::try_from(value.as_u64().expect("seat is a number")).expect("seat fits in u8"))
}

/// The view the contract names for `state`/`cards`/`viewer`, derived
/// from the serialized payload and the zones — not through the
/// state's accessors, so a projection that reads the wrong field
/// cannot agree with itself.
fn expected_view(state: &BigTwoState, cards: &HandCards, viewer: Seat) -> BigTwoViewData {
    let payload = serde_json::to_value(state).expect("state value");
    let current_play: Vec<Card> =
        serde_json::from_value(payload["current_play"].clone()).expect("current play decodes");
    let passed_flags = payload["passed"].as_array().expect("passed is an array");
    assert_eq!(passed_flags.len(), 4, "passed names the four seats");
    BigTwoViewData {
        current_play,
        current_owner: if payload["current_owner"].is_null() {
            None
        } else {
            Some(seat_of(&payload["current_owner"]))
        },
        passed: SEATS
            .into_iter()
            .filter(|seat| {
                passed_flags[usize::from(seat.0 - 1)]
                    .as_bool()
                    .expect("passed flag is a bool")
            })
            .collect(),
        turn: seat_of(&payload["turn"]),
        finish_order: payload["finish_order"]
            .as_array()
            .expect("finish order is an array")
            .iter()
            .map(seat_of)
            .collect(),
        cards_left: SEATS.map(|seat| {
            u8::try_from(cards.cards_in(Zone::Hand(seat)).len()).expect("a hand fits in u8")
        }),
        hand_complete: payload["phase"] == json!("Done"),
        pattern_groups: if is_seat(viewer) {
            group_patterns(&cards.cards_in(Zone::Hand(viewer)))
        } else {
            Vec::new()
        },
        opening_card_required: payload["opening"] == json!("ThreeOfDiamonds")
            && payload["opening_done"] == json!(false),
    }
}

/// Check `view` against the oracle for every viewer, plus the
/// hidden-card boundary directly: grouped cards are the viewer's own,
/// and a non-seat viewer groups nothing.
fn check(state: &BigTwoState, cards: &HandCards, label: &str) {
    for viewer in VIEWERS {
        let view = state.view(cards, viewer);
        assert_eq!(
            view,
            expected_view(state, cards, viewer),
            "{label}: view for {viewer:?}"
        );
        if is_seat(viewer) {
            let own_hand = cards.cards_in(Zone::Hand(viewer));
            for group in &view.pattern_groups {
                for option in &group.options {
                    for card in option {
                        assert!(
                            own_hand.contains(card),
                            "{label}: view for {viewer:?} groups {card}, \
                             which is not in its hand"
                        );
                    }
                }
            }
        } else {
            assert!(
                view.pattern_groups.is_empty(),
                "{label}: non-seat viewer {viewer:?} groups cards"
            );
        }
        assert!(
            view.passed.iter().all(|seat| is_seat(*seat)),
            "{label}: view for {viewer:?} names a non-seat as passed"
        );
    }
}

/// A state with one payload field mutated, restored the way the table
/// restores a persisted hand.
fn mutated(state: &BigTwoState, mutate: impl FnOnce(&mut Value)) -> BigTwoState {
    let mut payload = serde_json::to_value(state).expect("state value");
    mutate(&mut payload);
    serde_json::from_value(payload).expect("mutated state decodes")
}

/// Move `card` to `to` from wherever it sits.
fn park(cards: &mut HandCards, card: Card, to: Zone, label: &str) {
    let from = cards
        .zone_of(card)
        .unwrap_or_else(|| panic!("{label}: {card} has a zone"));
    cards
        .move_card(card, from, to)
        .unwrap_or_else(|error| panic!("{label}: park {card}: {error}"));
}

/// Deal one hand and play it out with the timeout fallback, checking
/// the oracle at every step. Returns the state and cards at the first
/// step with a combination on the table and a passed seat (a mid-hand
/// anchor), and the completed pair.
fn play_out(
    config: &BigTwoConfig,
    seed: u64,
    label: &str,
) -> ((BigTwoState, HandCards), (BigTwoState, HandCards)) {
    let dealt = BigTwo
        .deal(config, 4, &mut DeterministicEntropy::new(seed))
        .unwrap_or_else(|error| panic!("{label}: deal: {error}"));
    let mut state = dealt.transition.state;
    let mut cards = dealt.transition.cards;
    let mut mid_hand = None;
    let mut steps = 0;
    loop {
        check(&state, &cards, &format!("{label} step {steps}"));
        if mid_hand.is_none()
            && !state.current_play().is_empty()
            && SEATS.iter().any(|seat| state.has_passed(*seat))
        {
            mid_hand = Some((state.clone(), cards.clone()));
        }
        if state.is_complete() {
            let mid_hand = mid_hand.unwrap_or_else(|| (state.clone(), cards.clone()));
            return (mid_hand, (state, cards));
        }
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
fn view_matches_oracle_at_every_step_of_genuine_hands() {
    let configs = [
        BigTwoConfig::default(),
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
    ];
    for (variant, config) in configs.iter().enumerate() {
        for seed in 0..3u64 {
            play_out(config, seed, &format!("variant {variant} seed {seed}"));
        }
    }
}

#[test]
fn view_projects_mutated_restored_states_verbatim() {
    let ((mid_state, mid_cards), (done_state, done_cards)) =
        play_out(&BigTwoConfig::default(), 7, "anchor");
    let anchors = [(&mid_state, &mid_cards), (&done_state, &done_cards)];
    let mut legs = std::collections::BTreeMap::new();
    let mut count = |leg: &'static str| *legs.entry(leg).or_insert(0usize) += 1;

    for (anchor, (state, cards)) in anchors.iter().enumerate() {
        let label = format!("anchor {anchor}");
        check(state, cards, &label);

        // Every passed-flag combination, in seat order.
        for mask in 0..16u8 {
            let flags: Vec<bool> = (0..4).map(|index| mask & (1 << index) != 0).collect();
            let state = mutated(state, |payload| payload["passed"] = json!(flags));
            check(&state, cards, &format!("{label} passed {mask:04b}"));
            count("passed");
        }
        // Opening rule crossed with whether the opening play happened:
        // the opening card is required only for 3♦ before its play.
        for opening in [
            json!("ThreeOfDiamonds"),
            json!({ "PreviousWinnerLeads": 1 }),
            json!({ "PreviousWinnerLeads": 4 }),
            json!({ "PreviousWinnerLeads": 0 }),
            json!({ "PreviousWinnerLeads": 255 }),
        ] {
            for opening_done in [false, true] {
                let state = mutated(state, |payload| {
                    payload["opening"] = opening.clone();
                    payload["opening_done"] = json!(opening_done);
                });
                check(
                    &state,
                    cards,
                    &format!("{label} opening {opening} done {opening_done}"),
                );
                count("opening");
            }
        }
        // Phase, and the variant flag the view must ignore.
        for phase in ["Playing", "Done"] {
            for stop_on_first_out in [false, true] {
                let state = mutated(state, |payload| {
                    payload["phase"] = json!(phase);
                    payload["stop_on_first_out"] = json!(stop_on_first_out);
                });
                check(
                    &state,
                    cards,
                    &format!("{label} phase {phase} stop {stop_on_first_out}"),
                );
                count("phase");
            }
        }
        // Turn and owner project verbatim, non-seats included.
        for turn in [0u8, 1, 2, 3, 4, 5, 255] {
            let state = mutated(state, |payload| payload["turn"] = json!(turn));
            check(&state, cards, &format!("{label} turn {turn}"));
            count("turn");
        }
        for owner in [
            json!(null),
            json!(0),
            json!(1),
            json!(4),
            json!(5),
            json!(255),
        ] {
            let state = mutated(state, |payload| payload["current_owner"] = owner.clone());
            check(&state, cards, &format!("{label} owner {owner}"));
            count("owner");
        }
        // The combination on the table projects verbatim: empty, a
        // single, an illegal pair, a duplicated card, an unsorted
        // five, and more cards than any combination holds.
        let card = |rank, suit| serde_json::to_value(Card::new(rank, suit)).expect("card value");
        for play in [
            json!([]),
            json!([card(Rank::Two, Suit::Spades)]),
            json!([
                card(Rank::Three, Suit::Diamonds),
                card(Rank::Four, Suit::Clubs)
            ]),
            json!([card(Rank::Ace, Suit::Hearts), card(Rank::Ace, Suit::Hearts)]),
            json!([
                card(Rank::King, Suit::Spades),
                card(Rank::Three, Suit::Clubs),
                card(Rank::Queen, Suit::Hearts),
                card(Rank::Four, Suit::Diamonds),
                card(Rank::Jack, Suit::Clubs)
            ]),
            json!([
                card(Rank::Three, Suit::Clubs),
                card(Rank::Four, Suit::Clubs),
                card(Rank::Five, Suit::Clubs),
                card(Rank::Six, Suit::Clubs),
                card(Rank::Seven, Suit::Clubs),
                card(Rank::Eight, Suit::Clubs)
            ]),
        ] {
            let state = mutated(state, |payload| payload["current_play"] = play.clone());
            check(&state, cards, &format!("{label} current play {play}"));
            count("current_play");
        }
        // Finish order projects verbatim: empty, partial, a
        // permutation, duplicated, non-seats, over-long.
        for order in [
            json!([]),
            json!([2]),
            json!([4, 3, 2, 1]),
            json!([1, 1, 2, 3]),
            json!([0, 5, 255]),
            json!([1, 2, 3, 4, 1, 2]),
        ] {
            let state = mutated(state, |payload| payload["finish_order"] = order.clone());
            check(&state, cards, &format!("{label} finish order {order}"));
            count("finish_order");
        }
    }

    for leg in [
        "passed",
        "opening",
        "phase",
        "turn",
        "owner",
        "current_play",
        "finish_order",
    ] {
        assert!(
            legs.get(leg).copied().unwrap_or(0) > 0,
            "mutation leg {leg} was never exercised"
        );
    }
}

#[test]
fn view_counts_and_groups_only_real_hands() {
    let ((state, dealt_cards), _) = play_out(&BigTwoConfig::default(), 11, "layout anchor");
    check(&state, &dealt_cards, "layout anchor");

    // Cards parked in a non-seat's hand zone: a pair and straight
    // material that would group if the zone were a real hand. They
    // count for nobody, group for nobody — including a viewer naming
    // that non-seat — and never leak into a real seat's groups.
    let mut cards = dealt_cards.clone();
    for card in [
        Card::new(Rank::Nine, Suit::Clubs),
        Card::new(Rank::Nine, Suit::Spades),
        Card::new(Rank::Ten, Suit::Clubs),
        Card::new(Rank::Jack, Suit::Clubs),
        Card::new(Rank::Queen, Suit::Clubs),
        Card::new(Rank::King, Suit::Clubs),
    ] {
        park(&mut cards, card, Zone::Hand(Seat(9)), "parked pair");
    }
    park(
        &mut cards,
        opening_card(),
        Zone::Hand(Seat(0)),
        "parked opening card",
    );
    check(&state, &cards, "parked non-seat hands");
    assert!(
        state.view(&cards, Seat(9)).pattern_groups.is_empty(),
        "parked cards group for the non-seat naming their zone"
    );

    // The whole deck piled into one seat counts and groups in full;
    // the emptied seats count zero and group nothing.
    let mut cards = dealt_cards.clone();
    for card in Card::standard_deck() {
        if cards.zone_of(card) != Some(Zone::Hand(Seat(2))) {
            park(&mut cards, card, Zone::Hand(Seat(2)), "whole deck");
        }
    }
    check(&state, &cards, "whole deck in seat 2");
    assert_eq!(state.view(&cards, Seat(1)).cards_left, [0, 52, 0, 0]);

    // An oversized restored hand counts in full, past the 13 dealt.
    let mut cards = dealt_cards.clone();
    let mut moved = 0;
    for card in Card::standard_deck() {
        if moved == 7 {
            break;
        }
        if cards.zone_of(card) == Some(Zone::Hand(Seat(1))) {
            park(&mut cards, card, Zone::Hand(Seat(3)), "oversized hand");
            moved += 1;
        }
    }
    check(&state, &cards, "oversized hand");

    // Everything discarded or on the trick counts for nobody.
    for zone in [Zone::Discard, Zone::Trick] {
        let mut cards = dealt_cards.clone();
        for card in Card::standard_deck() {
            if cards.zone_of(card) != Some(zone) {
                park(&mut cards, card, zone, "all off hands");
            }
        }
        check(&state, &cards, &format!("all cards in {zone:?}"));
        assert_eq!(state.view(&cards, Seat(1)).cards_left, [0, 0, 0, 0]);
    }
}
