//! Identity and official-defaults oracle for the Big Two module.
//!
//! The other oracles check behavior given a config, but none pinned
//! the literals the rest of the system keys on: the table catalog
//! stores [`GameModule::NAME`] and [`GameModule::RULES_VERSION`] with
//! every hand, so silently renaming the module or bumping the version
//! without a rule change would orphan stored hands — and flow tests
//! that compare the constants to themselves cannot catch either. The
//! same holds for the shape constants ([`SEATS`], [`HAND_SIZE`]) and
//! the official defaults in `docs/rules/big-two.md`: a default that
//! drifted (an opening rule, a variant flag, a fresh run's first
//! hand) would change every new table's rules without any behavior
//! test noticing, because they all pass explicit configs.
//!
//! `HAND_SIZE` was also unreachable from outside the crate: `pub` in
//! the private `engine` module and missing from the `lib.rs`
//! re-exports, unlike `SEATS`. This oracle imports it from the crate
//! root, so dropping the export fails to compile here.
//!
//! The contract, from `docs/rules/big-two.md` and the module docs:
//! four seats, 13 cards each from the full 52-card deck, 3♦ opens
//! hand 1, both variant flags default off, and a fresh run has no
//! results, no previous winner, zero standings, and hand 1 next
//! under the official-default config.

use std::collections::BTreeSet;

use dekki_game_bigtwo::{
    BigTwo, BigTwoConfig, BigTwoRun, HAND_SIZE, OpeningRule, SEATS, opening_card,
};
use dekki_rules_core::{Card, GameModule, Rank, Seat, Suit};

#[test]
fn module_identity_is_pinned() {
    assert_eq!(BigTwo::NAME, "bigtwo");
    assert_eq!(BigTwo::RULES_VERSION, 1);
}

#[test]
fn shape_constants_match_the_rules() {
    assert_eq!(SEATS, 4);
    assert_eq!(HAND_SIZE, 13);
    // The whole deck is dealt evenly: no stock, no burn cards.
    assert_eq!(usize::from(SEATS) * HAND_SIZE, 52);
    assert_eq!(opening_card(), Card::new(Rank::Three, Suit::Diamonds));
}

#[test]
fn composition_is_the_full_deck_under_every_config() {
    let deck: BTreeSet<Card> = Card::standard_deck().into_iter().collect();
    assert_eq!(deck.len(), 52);
    for opening in [
        OpeningRule::ThreeOfDiamonds,
        OpeningRule::PreviousWinnerLeads(Seat(1)),
    ] {
        for three_diamonds_every_hand in [false, true] {
            for stop_on_first_out in [false, true] {
                let config = BigTwoConfig {
                    opening,
                    three_diamonds_every_hand,
                    stop_on_first_out,
                };
                let composition = BigTwo.composition(&config);
                assert_eq!(composition.len(), 52, "{config:?}");
                let unique: BTreeSet<Card> = composition.into_iter().collect();
                assert_eq!(unique, deck, "{config:?}");
            }
        }
    }
}

#[test]
fn official_defaults_are_pinned() {
    assert_eq!(OpeningRule::default(), OpeningRule::ThreeOfDiamonds);
    let config = BigTwoConfig::default();
    assert_eq!(config.opening, OpeningRule::ThreeOfDiamonds);
    assert!(!config.three_diamonds_every_hand);
    assert!(!config.stop_on_first_out);
}

#[test]
fn fresh_run_projects_the_official_defaults() {
    for run in [BigTwoRun::new(), BigTwoRun::default()] {
        assert!(run.results.is_empty());
        assert_eq!(run.hand_number, 1);
        assert!(!run.three_diamonds_every_hand);
        assert!(!run.stop_on_first_out);
        assert_eq!(run.previous_winner(), None);
        assert_eq!(run.standings(), [0; SEATS as usize]);
        assert_eq!(run.next_config(), BigTwoConfig::default());
    }
}

#[test]
fn fresh_run_with_options_carries_them_into_hand_one() {
    let run = BigTwoRun::with_options(true, true);
    assert!(run.results.is_empty());
    assert_eq!(run.hand_number, 1);
    assert!(run.three_diamonds_every_hand);
    assert!(run.stop_on_first_out);
    assert_eq!(run.previous_winner(), None);
    assert_eq!(run.standings(), [0; SEATS as usize]);
    // Hand 1 still opens with 3♦; the flags ride along in the config.
    assert_eq!(
        run.next_config(),
        BigTwoConfig {
            opening: OpeningRule::ThreeOfDiamonds,
            three_diamonds_every_hand: true,
            stop_on_first_out: true,
        }
    );
}
