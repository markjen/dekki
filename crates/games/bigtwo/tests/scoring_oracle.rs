//! Scoring oracle for the Big Two module.
//!
//! The unit tests pin a few hand-built results (a bogus winner, one
//! standard ending, one stop-on-first-out ending) and the random walks
//! only ever score results legal play produced, so nothing checked
//! [`HandResult::winner`] and [`tally_wins`] against the whole space a
//! restored or hand-built result can name. This oracle derives the
//! winner independently from `docs/rules/big-two.md` — the finishing
//! order is a permutation of the four seats, no seat holds more than
//! the 13 cards it was dealt, and the cards left fit one of the two
//! endings (standard: the first three finishers empty-handed and the
//! last seat still holding cards; stop-on-first-out: the winner
//! empty-handed and the other three ranked by fewest cards left, ties
//! by lower seat) — then compares exhaustively over every permutation
//! crossed with cards-left tuples around the 0/13 boundaries, over
//! malformed finish orders, and over mixed genuine/bogus result
//! sequences fed to the standings tally.

use dekki_game_bigtwo::{HandResult, tally_wins};
use dekki_rules_core::Seat;

/// Cards left of `seat` (a real seat, `Seat(1)..=Seat(4)`).
fn left(cards_left: &[u8; 4], seat: Seat) -> u8 {
    cards_left[(seat.0 - 1) as usize]
}

/// Whether the cards left fit the standard ending for `order` (a
/// permutation): the first three finishers emptied their hands and the
/// last seat still holds cards, at most the 13 it was dealt.
fn standard_ending(order: &[Seat], cards_left: &[u8; 4]) -> bool {
    order[..3].iter().all(|seat| left(cards_left, *seat) == 0)
        && (1..=13).contains(&left(cards_left, order[3]))
}

/// Whether the cards left fit the stop-on-first-out ending for
/// `order` (a permutation): the winner emptied their hand, the other
/// three still hold cards (at most 13 each), and places 2–4 are
/// exactly those seats sorted by fewest cards left, ties by lower
/// seat.
fn stop_on_first_out_ending(order: &[Seat], cards_left: &[u8; 4]) -> bool {
    if left(cards_left, order[0]) != 0
        || !order[1..]
            .iter()
            .all(|seat| (1..=13).contains(&left(cards_left, *seat)))
    {
        return false;
    }
    let mut ranked: Vec<Seat> = order[1..].to_vec();
    ranked.sort_by_key(|seat| (left(cards_left, *seat), seat.0));
    ranked == order[1..]
}

/// The winner the rules name for a result, or `None` when no legal
/// hand could have produced it.
fn oracle_winner(result: &HandResult) -> Option<Seat> {
    let mut sorted: Vec<u8> = result.finish_order.iter().map(|seat| seat.0).collect();
    sorted.sort_unstable();
    if sorted != [1, 2, 3, 4] {
        return None;
    }
    let order = &result.finish_order;
    if standard_ending(order, &result.cards_left)
        || stop_on_first_out_ending(order, &result.cards_left)
    {
        Some(order[0])
    } else {
        None
    }
}

/// Every permutation of the four seats.
fn permutations() -> Vec<Vec<Seat>> {
    let mut out = Vec::new();
    for a in 1..=4_u8 {
        for b in 1..=4_u8 {
            for c in 1..=4_u8 {
                for d in 1..=4_u8 {
                    let order = vec![Seat(a), Seat(b), Seat(c), Seat(d)];
                    let mut sorted = [a, b, c, d];
                    sorted.sort_unstable();
                    if sorted == [1, 2, 3, 4] {
                        out.push(order);
                    }
                }
            }
        }
    }
    out
}

#[test]
fn winner_matches_oracle_for_every_permutation_and_boundary_cards_left() {
    let orders = permutations();
    assert_eq!(orders.len(), 24, "four seats have 24 finish orders");
    // Around every boundary the endings turn on: empty-handed, small
    // counts that tie and rank, the 13-card deal, and counts no dealt
    // hand can hold.
    let values = [0_u8, 1, 2, 3, 12, 13, 14, 255];
    let mut standard = 0_u32;
    let mut stop_on_first_out = 0_u32;
    let mut none = 0_u32;
    let mut wins = [0_u32; 4];
    for order in &orders {
        for a in values {
            for b in values {
                for c in values {
                    for d in values {
                        let result = HandResult {
                            finish_order: order.clone(),
                            cards_left: [a, b, c, d],
                        };
                        let expected = oracle_winner(&result);
                        assert_eq!(
                            result.winner(),
                            expected,
                            "order {order:?} cards_left {:?}",
                            result.cards_left
                        );
                        // The two endings are disjoint (places 2–3 are
                        // empty-handed in one, still holding cards in
                        // the other), so each legal result counts once.
                        if standard_ending(order, &result.cards_left) {
                            standard += 1;
                        } else if stop_on_first_out_ending(order, &result.cards_left) {
                            stop_on_first_out += 1;
                        } else {
                            none += 1;
                        }
                        if let Some(winner) = expected {
                            wins[(winner.0 - 1) as usize] += 1;
                        }
                    }
                }
            }
        }
    }
    // Exact counts over the 24 × 8^4 space, so a vacuous oracle (or a
    // winner check that quietly accepts or refuses everything) fails
    // here even if the two agreed: standard endings need the first
    // three seats at exactly 0 and the last in {1, 2, 3, 12, 13}
    // (24 × 5); stop-on-first-out endings are symmetric in the winner.
    assert_eq!(standard, 120, "standard-ending results in the space");
    assert_eq!(stop_on_first_out, 500, "stop-on-first-out results");
    assert_eq!(none, 97_684, "results no legal hand could produce");
    assert_eq!(wins, [155, 155, 155, 155], "each seat wins equally often");
}

#[test]
fn winner_matches_oracle_for_malformed_finish_orders() {
    // Every sequence of length 0–5 over real seats, the seats just
    // outside the table, and a far-off seat: short, long, duplicated
    // and non-seat orders included.
    let seats = [0_u8, 1, 2, 3, 4, 5, 9];
    // Cards-left patterns that are legal for some real order, so a
    // malformed order cannot hide behind illegal cards.
    let patterns = [
        [0_u8, 0, 0, 5],
        [0, 1, 2, 3],
        [0, 3, 2, 1],
        [0, 1, 1, 13],
        [0, 0, 0, 0],
        [1, 1, 1, 1],
        [13, 13, 13, 13],
    ];
    let mut checked = 0_u32;
    let mut malformed = 0_u32;
    for len in 0..=5_usize {
        for mut code in 0..seats.len().pow(u32::try_from(len).expect("small length")) {
            let mut order = Vec::with_capacity(len);
            for _ in 0..len {
                order.push(Seat(seats[code % seats.len()]));
                code /= seats.len();
            }
            let mut sorted: Vec<u8> = order.iter().map(|seat| seat.0).collect();
            sorted.sort_unstable();
            let is_permutation = sorted == [1, 2, 3, 4];
            for cards_left in patterns {
                let result = HandResult {
                    finish_order: order.clone(),
                    cards_left,
                };
                assert_eq!(
                    result.winner(),
                    oracle_winner(&result),
                    "order {order:?} cards_left {cards_left:?}"
                );
                if !is_permutation {
                    assert_eq!(
                        result.winner(),
                        None,
                        "malformed order {order:?} names no winner"
                    );
                    malformed += 1;
                }
                checked += 1;
            }
        }
    }
    assert_eq!(
        checked,
        19_608 * 7,
        "every order crossed with every pattern"
    );
    assert!(malformed > 0, "the space includes malformed orders");
}

/// A genuine standard-ending result won by `winner`: the first three
/// finishers empty-handed, the last seat holding cards.
fn standard_result(winner: u8) -> HandResult {
    let mut order = vec![Seat(winner)];
    order.extend((1..=4_u8).filter(|seat| *seat != winner).map(Seat));
    let mut cards_left = [0_u8; 4];
    cards_left[(order[3].0 - 1) as usize] = 7;
    HandResult {
        finish_order: order,
        cards_left,
    }
}

/// A genuine stop-on-first-out result won by `winner`: the winner
/// empty-handed, the rest holding cards ranked fewest-first (seat
/// order here, with strictly increasing counts).
fn stop_on_first_out_result(winner: u8) -> HandResult {
    let mut order = vec![Seat(winner)];
    order.extend((1..=4_u8).filter(|seat| *seat != winner).map(Seat));
    let mut cards_left = [0_u8; 4];
    for (place, seat) in order[1..].iter().enumerate() {
        cards_left[(seat.0 - 1) as usize] = u8::try_from(place + 1).expect("small count");
    }
    HandResult {
        finish_order: order,
        cards_left,
    }
}

#[test]
fn tally_wins_matches_oracle_over_mixed_result_sequences() {
    let mut pool: Vec<HandResult> = Vec::new();
    for winner in 1..=4_u8 {
        pool.push(standard_result(winner));
        pool.push(stop_on_first_out_result(winner));
    }
    // Bogus results of each kind: duplicated seat, short order,
    // non-seat winner, standard order whose last seat is also empty,
    // stop-on-first-out places ranked most-cards-first, a seat holding
    // more than it was dealt, and an all-empty result.
    pool.extend([
        HandResult {
            finish_order: vec![Seat(1), Seat(1), Seat(2), Seat(3)],
            cards_left: [0, 0, 0, 5],
        },
        HandResult {
            finish_order: vec![Seat(2), Seat(1), Seat(3)],
            cards_left: [0, 0, 0, 5],
        },
        HandResult {
            finish_order: vec![Seat(9), Seat(1), Seat(2), Seat(3)],
            cards_left: [0, 0, 0, 5],
        },
        HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 0],
        },
        HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 3, 2, 1],
        },
        HandResult {
            finish_order: vec![Seat(1), Seat(2), Seat(3), Seat(4)],
            cards_left: [0, 0, 0, 14],
        },
        HandResult {
            finish_order: vec![Seat(4), Seat(3), Seat(2), Seat(1)],
            cards_left: [0, 0, 0, 0],
        },
    ]);
    // The pool itself: eight genuine results (each seat winning under
    // each ending) and seven that count for nobody.
    let genuine = pool.iter().filter(|r| oracle_winner(r).is_some()).count();
    assert_eq!(genuine, 8, "pool holds eight genuine results");
    for winner in 1..=4_u8 {
        assert_eq!(
            pool.iter()
                .filter(|r| oracle_winner(r) == Some(Seat(winner)))
                .count(),
            2,
            "seat {winner} wins once under each ending"
        );
    }

    // Every sequence of up to three results from the pool, tallied
    // against the oracle: bogus results count for nobody and genuine
    // wins accumulate per seat.
    let mut checked = 0_u32;
    for len in 0..=3_usize {
        for mut code in 0..pool.len().pow(u32::try_from(len).expect("small length")) {
            let mut sequence = Vec::with_capacity(len);
            for _ in 0..len {
                sequence.push(pool[code % pool.len()].clone());
                code /= pool.len();
            }
            let mut expected = [0_u32; 4];
            for result in &sequence {
                if let Some(winner) = oracle_winner(result) {
                    expected[(winner.0 - 1) as usize] += 1;
                }
            }
            assert_eq!(tally_wins(&sequence), expected, "sequence {sequence:?}");
            assert_eq!(
                tally_wins(&sequence).iter().sum::<u32>(),
                u32::try_from(
                    sequence
                        .iter()
                        .filter(|r| oracle_winner(r).is_some())
                        .count()
                )
                .expect("small count"),
                "standings count exactly the genuine results in {sequence:?}"
            );
            checked += 1;
        }
    }
    assert_eq!(
        checked,
        1 + 15 + 225 + 3_375,
        "every short sequence checked"
    );

    // A longer run: the whole pool repeated, so each seat's two
    // genuine wins accumulate and the bogus results still add nothing.
    let long: Vec<HandResult> = pool.iter().cycle().take(pool.len() * 10).cloned().collect();
    assert_eq!(tally_wins(&long), [20, 20, 20, 20]);
    assert_eq!(tally_wins(&[]), [0, 0, 0, 0], "no hands, no wins");
}
