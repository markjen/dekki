//! Visibility oracle for the Big Two module.
//!
//! The view oracle checks what `BigTwoState::view` projects, but no Big
//! Two test exercised [`GameModule::card_visible`] — the one function
//! projections and replays (#55) use to decide whether a viewer may see
//! a card's face. The engine relied on the trait default, which shows
//! everyone the face-up zones (`Board`, `Trick`, `Public`) and shows a
//! hand zone to whoever it names. Big Two never produces `Board` or
//! `Public`, and its seats are `Seat(1)..=Seat(4)`, so a restored
//! layout that parked a card in another game's zone or in a non-seat's
//! hand would reveal that card — exactly the leak `view` was fixed
//! against for non-seat hand zones.
//!
//! The contract, from the engine docs: a seat sees its own hand and
//! everyone sees the current combination. Derived here independently
//! of the implementation, a card is visible exactly when it is in the
//! `Trick` (the current combination), or in the hand of one of the
//! four real seats and the viewer is that seat. Everything else —
//! cleared combinations in the `Discard`, the `Stock`, another game's
//! zones, a non-seat's hand (even to that non-seat), and a card that
//! is not in the deck at all — stays hidden from every viewer,
//! including the rail.
//!
//! Genuine hands anchor the boundary at every step; restored layouts
//! then park cards in every zone the payload can name, with counters
//! proving each foreign-zone leg was exercised.

use dekki_game_bigtwo::{BigTwo, BigTwoConfig, BigTwoState, OpeningRule};
use dekki_rules_core::commitment::Salt;
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, HandCards, Seat, Viewer, Zone};

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];
const VIEWERS: [Viewer; 8] = [
    Viewer::Rail,
    Viewer::Seat(Seat(0)),
    Viewer::Seat(Seat(1)),
    Viewer::Seat(Seat(2)),
    Viewer::Seat(Seat(3)),
    Viewer::Seat(Seat(4)),
    Viewer::Seat(Seat(5)),
    Viewer::Seat(Seat(255)),
];

/// The visibility contract, derived from the zone alone: the current
/// combination for everyone, a real seat's hand for that seat only.
fn expected_visible(cards: &HandCards, card: Card, viewer: Viewer) -> bool {
    match cards.zone_of(card) {
        Some(Zone::Trick) => true,
        Some(Zone::Hand(owner)) => SEATS.contains(&owner) && viewer == Viewer::Seat(owner),
        _ => false,
    }
}

/// Check every card in the deck against the oracle for every viewer.
fn check(state: &BigTwoState, cards: &HandCards, label: &str) {
    for card in Card::standard_deck() {
        for viewer in VIEWERS {
            assert_eq!(
                BigTwo.card_visible(state, cards, card, viewer),
                expected_visible(cards, card, viewer),
                "{label}: {card} in {:?} for {viewer:?}",
                cards.zone_of(card),
            );
        }
    }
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
/// the oracle at every step. Returns the dealt pair as an anchor.
fn play_out(config: &BigTwoConfig, seed: u64, label: &str) -> (BigTwoState, HandCards) {
    let dealt = BigTwo
        .deal(config, 4, &mut DeterministicEntropy::new(seed))
        .unwrap_or_else(|error| panic!("{label}: deal: {error}"));
    let anchor = (
        dealt.transition.state.clone(),
        dealt.transition.cards.clone(),
    );
    let mut state = dealt.transition.state;
    let mut cards = dealt.transition.cards;
    let mut steps = 0;
    loop {
        check(&state, &cards, &format!("{label} step {steps}"));
        if state.is_complete() {
            return anchor;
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
fn visibility_matches_oracle_at_every_step_of_genuine_hands() {
    let configs = [
        BigTwoConfig::default(),
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
            ..BigTwoConfig::default()
        },
    ];
    for (variant, config) in configs.iter().enumerate() {
        for seed in 0..2u64 {
            play_out(config, seed, &format!("variant {variant} seed {seed}"));
        }
    }
}

#[test]
fn restored_layouts_hide_foreign_and_non_seat_zones() {
    let (state, dealt_cards) = play_out(&BigTwoConfig::default(), 7, "anchor");

    // Park one distinct card in every zone a restored layout can name
    // that Big Two itself never produces, plus the Trick and Discard
    // it does. Each parked card must follow the oracle, and the
    // counters prove every leg actually ran.
    let foreign = [
        Zone::Board,
        Zone::Public,
        Zone::Burn,
        Zone::Kitty,
        Zone::Hand(Seat(0)),
        Zone::Hand(Seat(5)),
        Zone::Hand(Seat(255)),
    ];
    let mut legs = std::collections::BTreeMap::new();
    let mut cards = dealt_cards.clone();
    let mut pool = Card::standard_deck().into_iter();
    for zone in foreign.into_iter().chain([Zone::Trick, Zone::Discard]) {
        let card = pool.next().expect("deck has cards to park");
        park(&mut cards, card, zone, "restored layout");
        assert_eq!(cards.zone_of(card), Some(zone));
        *legs.entry(format!("{zone:?}")).or_insert(0usize) += 1;
        check(&state, &cards, &format!("restored layout with {zone:?}"));
    }
    assert_eq!(legs.len(), foreign.len() + 2, "every zone leg exercised");

    // A card still in the Stock (a layout that never dealt it) and a
    // card that is not in the deck at all stay hidden from everyone.
    let deck = Card::standard_deck();
    let (stock_cards, _) =
        HandCards::from_order(deck.clone(), Salt([0; 32])).expect("valid deck order");
    check(&state, &stock_cards, "undealt stock");
    let (partial, _) =
        HandCards::from_order(deck[..13].to_vec(), Salt([0; 32])).expect("valid partial deck");
    for card in &deck[13..] {
        assert_eq!(partial.zone_of(*card), None);
        for viewer in VIEWERS {
            assert!(
                !BigTwo.card_visible(&state, &partial, *card, viewer),
                "card outside the deck visible to {viewer:?}"
            );
        }
    }
}
