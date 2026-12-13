//! Deal and composition oracle for the Big Two module.
//!
//! The random walks play dealt hands and the unit tests pin a few deals
//! at one seed, but nothing checked the deal itself against the shuffle
//! record the table stores for audit: that the composition is exactly
//! the standard deck for every config, that the recorded order is what
//! was dealt (round-robin, 13 per seat, nothing left anywhere else),
//! that the leader, initial state and `Dealt` event match the opening
//! rule, that the same entropy deals the identical hand (record
//! included), that the stacks/dealer entry points deal exactly as the
//! plain deal does (Big Two is score-only with no dealer seat), and
//! that a refused deal consumes no entropy.

use std::collections::BTreeSet;

use dekki_game_bigtwo::{
    BigTwo, BigTwoConfig, BigTwoError, Event, OpeningRule, SEATS, opening_card,
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, Seat, Zone};

fn configs() -> Vec<BigTwoConfig> {
    let mut out = Vec::new();
    for opening in [
        OpeningRule::ThreeOfDiamonds,
        OpeningRule::PreviousWinnerLeads(Seat(1)),
        OpeningRule::PreviousWinnerLeads(Seat(2)),
        OpeningRule::PreviousWinnerLeads(Seat(3)),
        OpeningRule::PreviousWinnerLeads(Seat(4)),
    ] {
        for three_diamonds_every_hand in [false, true] {
            for stop_on_first_out in [false, true] {
                out.push(BigTwoConfig {
                    opening,
                    three_diamonds_every_hand,
                    stop_on_first_out,
                });
            }
        }
    }
    out
}

/// The opening rule a deal actually plays under: `three_diamonds_every_hand`
/// overrides a carried previous winner.
fn effective_opening(config: &BigTwoConfig) -> OpeningRule {
    if config.three_diamonds_every_hand {
        OpeningRule::ThreeOfDiamonds
    } else {
        config.opening
    }
}

#[test]
fn composition_is_exactly_the_standard_deck_for_every_config() {
    let deck: BTreeSet<Card> = Card::standard_deck().into_iter().collect();
    assert_eq!(deck.len(), 52, "standard deck has 52 unique cards");
    for config in configs() {
        let composition = BigTwo.composition(&config);
        assert_eq!(composition.len(), 52, "config {config:?}");
        let unique: BTreeSet<Card> = composition.into_iter().collect();
        assert_eq!(unique, deck, "config {config:?}");
    }
}

#[test]
fn deal_matches_the_shuffle_record_round_robin_for_every_config() {
    let deck: BTreeSet<Card> = Card::standard_deck().into_iter().collect();
    let mut leaders_seen: BTreeSet<u8> = BTreeSet::new();
    let mut orders_seen: BTreeSet<Vec<Card>> = BTreeSet::new();
    for seed in 0..64_u64 {
        for config in configs() {
            let mut entropy = DeterministicEntropy::new(seed);
            let dealt = BigTwo
                .deal(&config, SEATS, &mut entropy)
                .unwrap_or_else(|e| panic!("seed {seed} config {config:?}: {e}"));
            let state = &dealt.transition.state;
            let cards = &dealt.transition.cards;
            let order = &dealt.record.order;

            // The record is a permutation of the composition, and every
            // card was drawn from the stock.
            assert_eq!(order.len(), 52, "seed {seed} config {config:?}");
            let recorded: BTreeSet<Card> = order.iter().copied().collect();
            assert_eq!(recorded, deck, "seed {seed} config {config:?}");
            assert_eq!(cards.drawn(), 52, "seed {seed} config {config:?}");
            orders_seen.insert(order.clone());

            // Round-robin: recorded card i goes to seat i % 4, 13 each,
            // and no card sits in any other zone.
            for seat in 1..=SEATS {
                let hand: BTreeSet<Card> =
                    cards.cards_in(Zone::Hand(Seat(seat))).into_iter().collect();
                let expected: BTreeSet<Card> = order
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| index % usize::from(SEATS) == usize::from(seat - 1))
                    .map(|(_, card)| *card)
                    .collect();
                assert_eq!(hand.len(), 13, "seed {seed} config {config:?} seat {seat}");
                assert_eq!(hand, expected, "seed {seed} config {config:?} seat {seat}");
            }
            for zone in [
                Zone::Stock,
                Zone::Burn,
                Zone::Board,
                Zone::Trick,
                Zone::Kitty,
                Zone::Discard,
            ] {
                assert!(
                    cards.cards_in(zone).is_empty(),
                    "seed {seed} config {config:?}: {zone:?} not empty after the deal"
                );
            }
            for card in Card::standard_deck() {
                assert!(
                    matches!(cards.zone_of(card), Some(Zone::Hand(_))),
                    "seed {seed} config {config:?}: {card} not in a hand"
                );
            }

            // Leader, initial state and the single Dealt event.
            let opening = effective_opening(&config);
            let leader = match opening {
                OpeningRule::ThreeOfDiamonds => (1..=SEATS)
                    .map(Seat)
                    .find(|seat| cards.cards_in(Zone::Hand(*seat)).contains(&opening_card()))
                    .expect("some seat holds the opening card"),
                OpeningRule::PreviousWinnerLeads(winner) => winner,
            };
            leaders_seen.insert(leader.0);
            assert_eq!(state.opening(), opening, "seed {seed} config {config:?}");
            assert_eq!(state.turn(), leader, "seed {seed} config {config:?}");
            assert_eq!(
                state.stop_on_first_out(),
                config.stop_on_first_out,
                "seed {seed} config {config:?}"
            );
            assert!(
                state.current_play().is_empty(),
                "seed {seed} config {config:?}"
            );
            assert_eq!(state.current_owner(), None, "seed {seed} config {config:?}");
            assert!(
                state.finish_order().is_empty(),
                "seed {seed} config {config:?}"
            );
            assert!(!state.is_complete(), "seed {seed} config {config:?}");
            for seat in 1..=SEATS {
                assert!(
                    !state.has_passed(Seat(seat)),
                    "seed {seed} config {config:?} seat {seat} passed before play"
                );
            }
            assert_eq!(
                state.opening_card_required(),
                matches!(opening, OpeningRule::ThreeOfDiamonds),
                "seed {seed} config {config:?}"
            );
            assert_eq!(
                dealt.transition.events,
                vec![Event::Dealt { leader }],
                "seed {seed} config {config:?}"
            );
        }
    }
    // The sweep really exercised every leader and many distinct shuffles.
    assert_eq!(leaders_seen, BTreeSet::from([1, 2, 3, 4]));
    assert!(
        orders_seen.len() > 32,
        "only {} distinct shuffle orders over 64 seeds",
        orders_seen.len()
    );
}

#[test]
fn same_entropy_deals_the_identical_hand_and_record() {
    for seed in [0_u64, 1, 7, 42, 1_000_000] {
        for config in configs() {
            let first = BigTwo
                .deal(&config, SEATS, &mut DeterministicEntropy::new(seed))
                .expect("deal");
            let second = BigTwo
                .deal(&config, SEATS, &mut DeterministicEntropy::new(seed))
                .expect("deal");
            assert_eq!(first, second, "seed {seed} config {config:?}");
        }
    }
}

#[test]
fn stacks_and_dealer_entry_points_deal_exactly_as_the_plain_deal() {
    // Big Two is score-only and has no dealer seat, so the table's
    // stacks/dealer deal paths must not change the hand, whatever
    // stacks or dealer they carry.
    for seed in [0_u64, 3, 99] {
        for config in configs() {
            let plain = BigTwo
                .deal(&config, SEATS, &mut DeterministicEntropy::new(seed))
                .expect("deal");
            for stacks in [&[][..], &[0, 0, 0, 0][..], &[10_000, 5, 0, 123][..]] {
                let with_stacks = BigTwo
                    .deal_with_stacks(&config, SEATS, stacks, &mut DeterministicEntropy::new(seed))
                    .expect("deal_with_stacks");
                assert_eq!(
                    with_stacks, plain,
                    "seed {seed} config {config:?} stacks {stacks:?}"
                );
                for dealer in [Seat(1), Seat(4)] {
                    let with_dealer = BigTwo
                        .deal_with_dealer(
                            &config,
                            SEATS,
                            stacks,
                            dealer,
                            &mut DeterministicEntropy::new(seed),
                        )
                        .expect("deal_with_dealer");
                    assert_eq!(
                        with_dealer, plain,
                        "seed {seed} config {config:?} stacks {stacks:?} dealer {dealer:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn refused_deals_consume_no_entropy() {
    let config = BigTwoConfig::default();
    for seats in [0_u8, 1, 2, 3, 5, 6, 255] {
        let mut entropy = DeterministicEntropy::new(11);
        let refused = BigTwo.deal(&config, seats, &mut entropy);
        assert_eq!(
            refused.map(|_| ()),
            Err(BigTwoError::SeatCount(seats)),
            "seats {seats}"
        );
        // The same entropy still deals the hand a fresh one would.
        let after = BigTwo
            .deal(&config, SEATS, &mut entropy)
            .expect("deal after refusal");
        let fresh = BigTwo
            .deal(&config, SEATS, &mut DeterministicEntropy::new(11))
            .expect("fresh deal");
        assert_eq!(after, fresh, "seats {seats}: refusal consumed entropy");
    }

    for winner in [Seat(0), Seat(5), Seat(255)] {
        let bad = BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(winner),
            ..BigTwoConfig::default()
        };
        let mut entropy = DeterministicEntropy::new(13);
        let refused = BigTwo.deal(&bad, SEATS, &mut entropy);
        assert_eq!(
            refused.map(|_| ()),
            Err(BigTwoError::SeatCount(winner.0)),
            "winner {winner:?}"
        );
        let after = BigTwo
            .deal(&config, SEATS, &mut entropy)
            .expect("deal after refusal");
        let fresh = BigTwo
            .deal(&config, SEATS, &mut DeterministicEntropy::new(13))
            .expect("fresh deal");
        assert_eq!(after, fresh, "winner {winner:?}: refusal consumed entropy");

        // With 3♦ opening every hand the carried winner is overridden,
        // so even a non-seat winner deals, as the 3♦ hand.
        let overridden = BigTwoConfig {
            three_diamonds_every_hand: true,
            ..bad
        };
        let dealt = BigTwo
            .deal(&overridden, SEATS, &mut DeterministicEntropy::new(13))
            .expect("overridden deal");
        assert_eq!(
            dealt.transition.state.opening(),
            OpeningRule::ThreeOfDiamonds
        );
        assert_eq!(
            dealt, fresh,
            "winner {winner:?}: override deals the plain 3♦ hand"
        );
    }
}
