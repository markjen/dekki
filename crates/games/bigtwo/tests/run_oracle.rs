//! Run-projection oracle for the Big Two module.
//!
//! The unit tests pin a few hand-built runs and the random walks only
//! ever chain runs that legal play produced, so nothing checked the
//! run projections — who won the previous hand, who leads the next
//! one, the standings, and whether the next hand may be dealt —
//! against the whole space a restored or hand-built [`BigTwoRun`]
//! can name through its public fields. This oracle derives those
//! projections independently from `docs/rules/big-two.md` and the
//! run contract:
//!
//! * numbering is consistent exactly when `hand_number` is one past
//!   the recorded results;
//! * a recorded result is genuine exactly when a legal hand could
//!   have produced it under either ending (the pool below is built
//!   with known genuine/bogus classification; [`HandResult::winner`]
//!   itself is checked exhaustively by the scoring oracle);
//! * the previous winner is the last recorded winner, but only for
//!   a consistently numbered run whose every recorded result is
//!   genuine — a bogus result anywhere disowns the leader;
//! * standings count genuine wins only, and a numbering-inconsistent
//!   run counts nothing at all (note the asymmetry: a bogus result
//!   does not zero the standings, it just does not count);
//! * the next hand opens with 3♦ on hand 1, on every hand of a
//!   `three_diamonds_every_hand` run, and whenever no previous
//!   winner may lead; otherwise the previous winner leads;
//! * dealing the next hand is refused, consuming no entropy,
//!   exactly when the numbering is inconsistent or a recorded
//!   result is bogus.
//!
//! The cross product is every recorded-result sequence of length
//! 0–3 over the pool, crossed with hand numbers around (and far
//! from) the consistent one and both variant flags.

use std::collections::BTreeSet;

use dekki_game_bigtwo::{
    BigTwo, BigTwoConfig, BigTwoError, BigTwoRun, HandResult, OpeningRule, SEATS, opening_card,
};
use dekki_rules_core::{DeterministicEntropy, GameModule, Seat, Zone};

/// One pool entry: a recorded result and the winner a legal hand
/// names for it, or `None` when no legal hand could produce it.
struct PoolEntry {
    result: HandResult,
    winner: Option<Seat>,
}

fn result(finish_order: &[u8], cards_left: [u8; 4]) -> HandResult {
    HandResult {
        finish_order: finish_order.iter().copied().map(Seat).collect(),
        cards_left,
    }
}

/// Genuine standard ending won by `winner`: the first three
/// finishers emptied their hands, the last seat still holds cards.
fn standard_win(winner: u8) -> PoolEntry {
    let mut order = vec![winner];
    order.extend((1..=4).filter(|seat| *seat != winner));
    let mut cards_left = [0; 4];
    cards_left[(order[3] - 1) as usize] = 5;
    PoolEntry {
        result: result(&order, cards_left),
        winner: Some(Seat(winner)),
    }
}

/// Genuine stop-on-first-out ending won by `winner`: only the
/// winner emptied their hand and the rest are ranked by fewest
/// cards left (here 1, 2, 3 in seat order).
fn stop_win(winner: u8) -> PoolEntry {
    let mut order = vec![winner];
    order.extend((1..=4).filter(|seat| *seat != winner));
    let mut cards_left = [0; 4];
    for (place, seat) in order[1..].iter().enumerate() {
        cards_left[(seat - 1) as usize] = u8::try_from(place + 1).expect("place fits");
    }
    PoolEntry {
        result: result(&order, cards_left),
        winner: Some(Seat(winner)),
    }
}

fn bogus(finish_order: &[u8], cards_left: [u8; 4]) -> PoolEntry {
    PoolEntry {
        result: result(finish_order, cards_left),
        winner: None,
    }
}

/// Genuine wins for every seat across both endings, plus one bogus
/// result per way a recorded result can be impossible: a repeated
/// seat, a non-seat in the order, an empty order, everybody
/// empty-handed, a seat holding more than it was dealt, and a
/// stop-on-first-out ranking that is not by cards left.
fn pool() -> Vec<PoolEntry> {
    vec![
        standard_win(1),
        standard_win(2),
        stop_win(3),
        stop_win(4),
        bogus(&[1, 1, 2, 3], [0, 0, 0, 5]),
        bogus(&[5, 1, 2, 3], [0, 0, 0, 5]),
        bogus(&[], [0, 0, 0, 0]),
        bogus(&[1, 2, 3, 4], [0, 0, 0, 0]),
        bogus(&[1, 2, 3, 4], [0, 0, 0, 14]),
        bogus(&[1, 2, 3, 4], [0, 3, 1, 2]),
    ]
}

/// Every sequence of pool indices of length 0..=max_len.
fn sequences(pool_len: usize, max_len: usize) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new()];
    let mut frontier = vec![Vec::new()];
    for _ in 0..max_len {
        let mut next = Vec::new();
        for seq in &frontier {
            for index in 0..pool_len {
                let mut extended = seq.clone();
                extended.push(index);
                next.push(extended);
            }
        }
        out.extend(next.iter().cloned());
        frontier = next;
    }
    out
}

/// The oracle projections for one hand-built run.
struct Oracle {
    consistent: bool,
    all_genuine: bool,
    previous_winner: Option<Seat>,
    standings: [u32; 4],
    opening: OpeningRule,
}

fn oracle(entries: &[&PoolEntry], hand_number: u32, three_diamonds_every_hand: bool) -> Oracle {
    let consistent = usize::try_from(hand_number).is_ok_and(|n| n == entries.len() + 1);
    let all_genuine = entries.iter().all(|entry| entry.winner.is_some());
    let previous_winner = if consistent && all_genuine {
        entries.last().and_then(|entry| entry.winner)
    } else {
        None
    };
    let mut standings = [0; 4];
    if consistent {
        for entry in entries {
            if let Some(winner) = entry.winner {
                standings[(winner.0 - 1) as usize] += 1;
            }
        }
    }
    let opening = if three_diamonds_every_hand || hand_number <= 1 {
        OpeningRule::ThreeOfDiamonds
    } else {
        match previous_winner {
            Some(winner) => OpeningRule::PreviousWinnerLeads(winner),
            None => OpeningRule::ThreeOfDiamonds,
        }
    };
    Oracle {
        consistent,
        all_genuine,
        previous_winner,
        standings,
        opening,
    }
}

fn build_run(
    entries: &[&PoolEntry],
    hand_number: u32,
    three_diamonds_every_hand: bool,
    stop_on_first_out: bool,
) -> BigTwoRun {
    let mut run = BigTwoRun::with_options(three_diamonds_every_hand, stop_on_first_out);
    run.results = entries.iter().map(|entry| entry.result.clone()).collect();
    run.hand_number = hand_number;
    run
}

const HAND_NUMBERS: [u32; 7] = [0, 1, 2, 3, 4, 5, u32::MAX];

#[test]
fn run_projections_match_oracle_over_hand_built_runs() {
    let pool = pool();
    let mut consistent_seen = false;
    let mut inconsistent_seen = false;
    let mut bogus_disowns_leader_seen = false;
    let mut bogus_filtered_from_standings_seen = false;
    let mut previous_winners_seen: BTreeSet<u8> = BTreeSet::new();
    let mut openings_seen: BTreeSet<String> = BTreeSet::new();

    for seq in sequences(pool.len(), 3) {
        let entries: Vec<&PoolEntry> = seq.iter().map(|index| &pool[*index]).collect();
        for hand_number in HAND_NUMBERS {
            for three_diamonds_every_hand in [false, true] {
                for stop_on_first_out in [false, true] {
                    let run = build_run(
                        &entries,
                        hand_number,
                        three_diamonds_every_hand,
                        stop_on_first_out,
                    );
                    let expected = oracle(&entries, hand_number, three_diamonds_every_hand);
                    let context = format!(
                        "seq {seq:?} hand_number {hand_number} \
                         three_diamonds_every_hand {three_diamonds_every_hand} \
                         stop_on_first_out {stop_on_first_out}"
                    );
                    assert_eq!(
                        run.previous_winner(),
                        expected.previous_winner,
                        "{context}: previous winner"
                    );
                    assert_eq!(run.standings(), expected.standings, "{context}: standings");
                    assert_eq!(
                        run.next_config(),
                        BigTwoConfig {
                            opening: expected.opening,
                            three_diamonds_every_hand,
                            stop_on_first_out,
                        },
                        "{context}: next config"
                    );

                    consistent_seen |= expected.consistent;
                    inconsistent_seen |= !expected.consistent;
                    if expected.consistent && !expected.all_genuine {
                        bogus_disowns_leader_seen |= expected.previous_winner.is_none()
                            && entries.last().is_some_and(|entry| entry.winner.is_some());
                        bogus_filtered_from_standings_seen |=
                            expected.standings.iter().sum::<u32>() > 0;
                    }
                    if let Some(winner) = expected.previous_winner {
                        previous_winners_seen.insert(winner.0);
                    }
                    openings_seen.insert(format!("{:?}", expected.opening));
                }
            }
        }
    }

    assert!(
        consistent_seen && inconsistent_seen,
        "both numberings occur"
    );
    assert!(
        bogus_disowns_leader_seen,
        "a bogus result before a genuine last result disowns the leader"
    );
    assert!(
        bogus_filtered_from_standings_seen,
        "genuine wins still count beside a bogus result"
    );
    assert_eq!(
        previous_winners_seen,
        BTreeSet::from([1, 2, 3, 4]),
        "every seat leads as previous winner"
    );
    assert_eq!(
        openings_seen.len(),
        5,
        "3♦ plus each previous-winner opening occur: {openings_seen:?}"
    );
}

#[test]
fn start_hand_matches_oracle_over_hand_built_runs() {
    let pool = pool();
    let mut dealt_seen = false;
    let mut refused_seen = false;

    for seq in sequences(pool.len(), 2) {
        let entries: Vec<&PoolEntry> = seq.iter().map(|index| &pool[*index]).collect();
        for hand_number in HAND_NUMBERS {
            for three_diamonds_every_hand in [false, true] {
                for stop_on_first_out in [false, true] {
                    let run = build_run(
                        &entries,
                        hand_number,
                        three_diamonds_every_hand,
                        stop_on_first_out,
                    );
                    let expected = oracle(&entries, hand_number, three_diamonds_every_hand);
                    let context = format!(
                        "seq {seq:?} hand_number {hand_number} \
                         three_diamonds_every_hand {three_diamonds_every_hand} \
                         stop_on_first_out {stop_on_first_out}"
                    );
                    let mut entropy = DeterministicEntropy::new(77);
                    match run.start_hand(&mut entropy) {
                        Ok(dealt) => {
                            dealt_seen = true;
                            assert!(
                                expected.consistent && expected.all_genuine,
                                "{context}: dealt a run the oracle refuses"
                            );
                            let state = &dealt.transition.state;
                            let cards = &dealt.transition.cards;
                            assert_eq!(state.opening(), expected.opening, "{context}: opening");
                            assert_eq!(
                                state.stop_on_first_out(),
                                stop_on_first_out,
                                "{context}: ending"
                            );
                            assert_eq!(
                                state.opening_card_required(),
                                expected.opening == OpeningRule::ThreeOfDiamonds,
                                "{context}: opening card required"
                            );
                            let leader = match expected.opening {
                                OpeningRule::ThreeOfDiamonds => (1..=SEATS)
                                    .map(Seat)
                                    .find(|seat| {
                                        cards.cards_in(Zone::Hand(*seat)).contains(&opening_card())
                                    })
                                    .expect("some seat holds the opening card"),
                                OpeningRule::PreviousWinnerLeads(winner) => winner,
                            };
                            assert_eq!(state.turn(), leader, "{context}: leader");
                        }
                        Err(error) => {
                            refused_seen = true;
                            assert_eq!(error, BigTwoError::HandIncomplete, "{context}: error");
                            assert!(
                                !expected.consistent || !expected.all_genuine,
                                "{context}: refused a run the oracle deals"
                            );
                            // A refused deal consumes no entropy: dealing
                            // from the same entropy now matches a fresh
                            // entropy at the same seed.
                            let config = BigTwoConfig::default();
                            let after_refusal = BigTwo
                                .deal(&config, SEATS, &mut entropy)
                                .expect("plain deal after refusal");
                            let mut fresh = DeterministicEntropy::new(77);
                            let fresh_deal = BigTwo
                                .deal(&config, SEATS, &mut fresh)
                                .expect("plain deal from fresh entropy");
                            assert_eq!(
                                after_refusal.record.order, fresh_deal.record.order,
                                "{context}: refusal consumed entropy"
                            );
                        }
                    }
                }
            }
        }
    }

    assert!(dealt_seen && refused_seen, "both deal outcomes occur");
}

#[test]
fn fresh_runs_project_hand_one() {
    for three_diamonds_every_hand in [false, true] {
        for stop_on_first_out in [false, true] {
            let run = BigTwoRun::with_options(three_diamonds_every_hand, stop_on_first_out);
            assert_eq!(run.hand_number, 1);
            assert!(run.results.is_empty());
            assert_eq!(run.previous_winner(), None);
            assert_eq!(run.standings(), [0; 4]);
            assert_eq!(
                run.next_config(),
                BigTwoConfig {
                    opening: OpeningRule::ThreeOfDiamonds,
                    three_diamonds_every_hand,
                    stop_on_first_out,
                }
            );
        }
    }
    assert_eq!(BigTwoRun::new(), BigTwoRun::default());
    assert_eq!(BigTwoRun::new(), BigTwoRun::with_options(false, false));
}
