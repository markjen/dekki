//! Finish-hand oracle for the Big Two run.
//!
//! The run-projection oracle checks who won, who leads next, the
//! standings, and whether the next hand may be dealt over hand-built
//! runs, and the unit tests pin named `finish_hand` refusals — but
//! nothing checked folding a hand into a run against the whole space
//! a restored or hand-built [`BigTwoRun`] can name through its public
//! fields, crossed with the hands it might be handed. This oracle
//! derives the fold independently from `docs/rules/big-two.md` and
//! the run contract:
//!
//! * a hand folds exactly when the run's numbering is consistent
//!   (`hand_number` one past the recorded results), every recorded
//!   result is genuine under either ending, the hand was played
//!   under the ending the run currently selects, the hand opened
//!   under the rule the run deals its next hand with (3♦ on hand 1
//!   and on every hand of a `three_diamonds_every_hand` run, the
//!   previous winner otherwise), and the hand is complete;
//! * an accepted fold returns the hand's exact result (finishing
//!   order, cards left per seat), appends it to the recorded
//!   results, advances the hand number by one, keeps both variant
//!   flags, and leaves the winner leading the next hand with the
//!   standings counting the new win;
//! * every refusal is `HandIncomplete` and changes nothing;
//! * a hand already folded into the run never folds again, even
//!   after a later hand folds and even when it would still open
//!   the next hand the same way, and recorded results replaced,
//!   truncated, or extended after a fold disown the run: the next
//!   fold is refused and the projections name no winner or wins.
//!
//! The hands are genuinely played (timeout fallback for every seat)
//! under every opening rule and ending, so a completed hand's result
//! is known from its finishing order and the cards each seat still
//! holds, not from the engine's own result projection. The cross
//! product is every recorded-result sequence of length 0–2 over the
//! pool, crossed with hand numbers around (and far from) the
//! consistent one, both variant flags, and the played hands.

use dekki_game_bigtwo::{
    BigTwo, BigTwoConfig, BigTwoError, BigTwoRun, BigTwoState, HandResult, OpeningRule, SEATS,
};
use dekki_rules_core::{DeterministicEntropy, GameModule, HandCards, Seat, Zone};

const SEAT_LIST: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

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
/// cards left (here 1, 2, 3 in finish order).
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

/// Genuine wins for every seat across both endings, plus bogus
/// results no legal hand produces: a repeated seat, everybody
/// empty-handed, and a stop-on-first-out ranking that is not by
/// cards left. (`HandResult::winner` itself is checked exhaustively
/// by the scoring oracle; the pool is built with known
/// classification.)
fn pool() -> Vec<PoolEntry> {
    vec![
        standard_win(1),
        standard_win(2),
        stop_win(3),
        stop_win(4),
        bogus(&[1, 1, 2, 3], [0, 0, 0, 5]),
        bogus(&[1, 2, 3, 4], [0, 0, 0, 0]),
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

/// A genuinely played hand and what the oracle knows about it.
struct PlayedHand {
    state: BigTwoState,
    cards: HandCards,
    /// The exact result when complete: finishing order from the
    /// state, cards left counted from each seat's hand zone.
    expected: Option<HandResult>,
}

fn expected_result(state: &BigTwoState, cards: &HandCards) -> HandResult {
    let mut cards_left = [0; 4];
    for (index, seat) in SEAT_LIST.iter().enumerate() {
        cards_left[index] =
            u8::try_from(cards.cards_in(Zone::Hand(*seat)).len()).expect("hand fits");
    }
    HandResult {
        finish_order: state.finish_order().to_vec(),
        cards_left,
    }
}

/// Deal a hand under `opening`/`stop_on_first_out` and play it with
/// the timeout fallback for every seat, stopping after `max_steps`
/// actions (or at completion when `max_steps` is large).
fn play(opening: OpeningRule, stop_on_first_out: bool, seed: u64, max_steps: usize) -> PlayedHand {
    let config = BigTwoConfig {
        opening,
        three_diamonds_every_hand: false,
        stop_on_first_out,
    };
    let mut entropy = DeterministicEntropy::new(seed);
    let dealt = BigTwo
        .deal(&config, SEATS, &mut entropy)
        .expect("every opening and ending deals");
    let mut state = dealt.transition.state;
    let mut cards = dealt.transition.cards;
    for _ in 0..max_steps {
        if state.is_complete() {
            break;
        }
        let seat = state.turn();
        let action = BigTwo
            .automatic_action(&state, &cards, seat)
            .expect("the turn seat always has a fallback");
        let next = BigTwo
            .apply(&state, &cards, seat, &action)
            .expect("the fallback applies");
        state = next.state;
        cards = next.cards;
    }
    let expected = state.is_complete().then(|| expected_result(&state, &cards));
    if let Some(expected) = &expected {
        assert_eq!(expected.finish_order.len(), 4, "full finishing order");
        let mut seats = expected.finish_order.clone();
        seats.sort_by_key(|seat| seat.0);
        assert_eq!(seats, SEAT_LIST, "finishing order is a permutation");
    }
    PlayedHand {
        state,
        cards,
        expected,
    }
}

/// Completed hands under every opening rule and ending, plus
/// incomplete hands (freshly dealt and a few actions in) under both
/// endings.
fn played_hands() -> Vec<PlayedHand> {
    let mut hands = Vec::new();
    let mut openings = vec![OpeningRule::ThreeOfDiamonds];
    openings.extend(SEAT_LIST.map(OpeningRule::PreviousWinnerLeads));
    for opening in openings {
        for stop_on_first_out in [false, true] {
            for seed in [11_u64, 977] {
                let hand = play(opening, stop_on_first_out, seed, usize::MAX);
                assert!(hand.expected.is_some(), "played hand completes");
                hands.push(hand);
            }
        }
    }
    for stop_on_first_out in [false, true] {
        hands.push(play(OpeningRule::ThreeOfDiamonds, stop_on_first_out, 11, 0));
        hands.push(play(
            OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out,
            977,
            3,
        ));
    }
    hands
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

/// The opening rule the run deals its next hand with, per the rules
/// doc: 3♦ on hand 1, on every hand of a `three_diamonds_every_hand`
/// run, and whenever no previous winner may lead (numbering
/// inconsistent or a recorded result bogus); otherwise the previous
/// hand's winner leads.
fn oracle_opening(
    entries: &[&PoolEntry],
    hand_number: u32,
    three_diamonds_every_hand: bool,
) -> OpeningRule {
    let consistent = usize::try_from(hand_number).is_ok_and(|n| n == entries.len() + 1);
    let all_genuine = entries.iter().all(|entry| entry.winner.is_some());
    if three_diamonds_every_hand || hand_number <= 1 || !consistent || !all_genuine {
        return OpeningRule::ThreeOfDiamonds;
    }
    match entries.last().and_then(|entry| entry.winner) {
        Some(winner) => OpeningRule::PreviousWinnerLeads(winner),
        None => OpeningRule::ThreeOfDiamonds,
    }
}

const HAND_NUMBERS: [u32; 6] = [0, 1, 2, 3, 4, u32::MAX];

#[test]
#[allow(clippy::too_many_lines)]
fn finish_hand_matches_oracle_over_hand_built_runs_and_played_hands() {
    let pool = pool();
    let hands = played_hands();
    // Sole-cause counters: each refusal leg must bite on its own,
    // with every other leg satisfied, somewhere in the cross.
    let mut accepts = 0_usize;
    let mut sole_numbering = 0_usize;
    let mut sole_bogus = 0_usize;
    let mut sole_ending = 0_usize;
    let mut sole_opening = 0_usize;
    let mut sole_incomplete = 0_usize;
    let mut accepted_openings = std::collections::BTreeSet::new();
    let mut accepted_endings = std::collections::BTreeSet::new();

    for sequence in sequences(pool.len(), 2) {
        let entries: Vec<&PoolEntry> = sequence.iter().map(|index| &pool[*index]).collect();
        for hand_number in HAND_NUMBERS {
            for three_diamonds_every_hand in [false, true] {
                for stop_on_first_out in [false, true] {
                    let consistent =
                        usize::try_from(hand_number).is_ok_and(|n| n == entries.len() + 1);
                    let all_genuine = entries.iter().all(|entry| entry.winner.is_some());
                    let opening = oracle_opening(&entries, hand_number, three_diamonds_every_hand);
                    for hand in &hands {
                        let ending_matches = hand.state.stop_on_first_out() == stop_on_first_out;
                        let opening_matches = hand.state.opening() == opening;
                        let complete = hand.expected.is_some();
                        let legs = [
                            consistent,
                            all_genuine,
                            ending_matches,
                            opening_matches,
                            complete,
                        ];
                        let accept = legs.iter().all(|leg| *leg);
                        let label = format!(
                            "entries {sequence:?} hand_number {hand_number} \
                             three_diamonds {three_diamonds_every_hand} stop {stop_on_first_out} \
                             hand opening {:?} hand stop {} complete {complete}",
                            hand.state.opening(),
                            hand.state.stop_on_first_out(),
                        );
                        let mut run = build_run(
                            &entries,
                            hand_number,
                            three_diamonds_every_hand,
                            stop_on_first_out,
                        );
                        let before = run.clone();
                        let outcome = run.finish_hand(&hand.state, &hand.cards);
                        if accept {
                            accepts += 1;
                            accepted_openings.insert(format!("{:?}", hand.state.opening()));
                            accepted_endings.insert(stop_on_first_out);
                            let expected = hand.expected.clone().expect("complete hand");
                            assert_eq!(outcome, Ok(expected.clone()), "{label}: folded result");
                            let mut results: Vec<HandResult> =
                                entries.iter().map(|entry| entry.result.clone()).collect();
                            results.push(expected.clone());
                            assert_eq!(run.results, results, "{label}: recorded results");
                            assert_eq!(run.hand_number, hand_number + 1, "{label}: hand number");
                            assert_eq!(
                                run.three_diamonds_every_hand, three_diamonds_every_hand,
                                "{label}: three-diamonds flag kept"
                            );
                            assert_eq!(
                                run.stop_on_first_out, stop_on_first_out,
                                "{label}: ending flag kept"
                            );
                            let winner = expected.finish_order[0];
                            assert_eq!(
                                run.previous_winner(),
                                Some(winner),
                                "{label}: winner leads next"
                            );
                            let mut standings = [0; 4];
                            for entry in &entries {
                                if let Some(entry_winner) = entry.winner {
                                    standings[(entry_winner.0 - 1) as usize] += 1;
                                }
                            }
                            standings[(winner.0 - 1) as usize] += 1;
                            assert_eq!(run.standings(), standings, "{label}: standings");
                            let next = run.next_config();
                            let expected_opening = if three_diamonds_every_hand {
                                OpeningRule::ThreeOfDiamonds
                            } else {
                                OpeningRule::PreviousWinnerLeads(winner)
                            };
                            assert_eq!(next.opening, expected_opening, "{label}: next opening");
                            assert_eq!(
                                next.three_diamonds_every_hand, three_diamonds_every_hand,
                                "{label}: next config flag"
                            );
                            assert_eq!(
                                next.stop_on_first_out, stop_on_first_out,
                                "{label}: next config ending"
                            );
                        } else {
                            assert_eq!(
                                outcome,
                                Err(BigTwoError::HandIncomplete),
                                "{label}: refusal"
                            );
                            assert_eq!(run, before, "{label}: refusal changes nothing");
                            let failed: Vec<usize> = legs
                                .iter()
                                .enumerate()
                                .filter(|(_, leg)| !**leg)
                                .map(|(index, _)| index)
                                .collect();
                            if failed.len() == 1 {
                                match failed[0] {
                                    0 => sole_numbering += 1,
                                    1 => sole_bogus += 1,
                                    2 => sole_ending += 1,
                                    3 => sole_opening += 1,
                                    _ => sole_incomplete += 1,
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    assert!(accepts > 0, "no fold accepted");
    assert!(sole_numbering > 0, "numbering leg never sole cause");
    assert!(sole_bogus > 0, "bogus-result leg never sole cause");
    assert!(sole_ending > 0, "ending leg never sole cause");
    assert!(sole_opening > 0, "opening leg never sole cause");
    assert!(sole_incomplete > 0, "incomplete leg never sole cause");
    assert_eq!(
        accepted_openings.len(),
        5,
        "accepted folds must cover 3♦ and every previous winner: {accepted_openings:?}"
    );
    assert_eq!(accepted_endings.len(), 2, "both endings must fold");
}

#[test]
fn folded_hand_never_folds_again_and_post_fold_mutation_disowns_the_run() {
    // A three-diamonds-every-hand run: every hand opens the same
    // way, so only the folded-hand record can tell a re-delivery
    // from the next hand.
    let first = play(OpeningRule::ThreeOfDiamonds, false, 11, usize::MAX);
    let second = play(OpeningRule::ThreeOfDiamonds, false, 977, usize::MAX);
    let third = play(OpeningRule::ThreeOfDiamonds, false, 4242, usize::MAX);
    assert_ne!(
        (&first.state, &first.cards),
        (&second.state, &second.cards),
        "distinct hands for re-delivery"
    );

    let mut run = BigTwoRun::with_options(true, false);
    assert_eq!(
        run.finish_hand(&first.state, &first.cards),
        Ok(first.expected.clone().expect("complete"))
    );
    // Immediate re-delivery, then after a later hand folds.
    let before = run.clone();
    assert_eq!(
        run.finish_hand(&first.state, &first.cards),
        Err(BigTwoError::HandIncomplete),
        "immediate re-delivery refused"
    );
    assert_eq!(run, before, "re-delivery refusal changes nothing");
    assert_eq!(
        run.finish_hand(&second.state, &second.cards),
        Ok(second.expected.clone().expect("complete"))
    );
    for hand in [&first, &second] {
        let before = run.clone();
        assert_eq!(
            run.finish_hand(&hand.state, &hand.cards),
            Err(BigTwoError::HandIncomplete),
            "earlier hand re-delivered after a later fold refused"
        );
        assert_eq!(run, before, "re-delivery refusal changes nothing");
    }
    // Control: a genuinely new hand still folds.
    assert_eq!(
        run.finish_hand(&third.state, &third.cards),
        Ok(third.expected.clone().expect("complete")),
        "new hand folds after re-delivery refusals"
    );
    assert_eq!(run.hand_number, 4);
    assert_eq!(run.results.len(), 3);

    // Recorded results replaced, truncated, or extended after a
    // fold disown the run, even when the replacement is itself a
    // genuine result and the numbering still adds up.
    type Mutation = (&'static str, Box<dyn Fn(&mut BigTwoRun)>);
    let mutations: Vec<Mutation> = vec![
        (
            "folded result replaced",
            Box::new(|run: &mut BigTwoRun| run.results[0] = standard_win(1).result),
        ),
        (
            "results truncated",
            Box::new(|run: &mut BigTwoRun| {
                run.results.pop();
                run.hand_number -= 1;
            }),
        ),
        (
            "result appended without folding",
            Box::new(|run: &mut BigTwoRun| {
                run.results.push(standard_win(2).result);
                run.hand_number += 1;
            }),
        ),
        (
            "hand number moved",
            Box::new(|run: &mut BigTwoRun| run.hand_number += 1),
        ),
    ];
    for (label, mutate) in mutations {
        let mut run = BigTwoRun::with_options(true, false);
        run.finish_hand(&first.state, &first.cards)
            .expect("first hand folds");
        mutate(&mut run);
        let before = run.clone();
        assert_eq!(
            run.finish_hand(&second.state, &second.cards),
            Err(BigTwoError::HandIncomplete),
            "{label}: next fold refused"
        );
        assert_eq!(run, before, "{label}: refusal changes nothing");
        assert_eq!(run.previous_winner(), None, "{label}: no winner named");
        assert_eq!(run.standings(), [0; 4], "{label}: no wins counted");
        let mut entropy = DeterministicEntropy::new(7);
        assert_eq!(
            run.start_hand(&mut entropy).map(|_| ()),
            Err(BigTwoError::HandIncomplete),
            "{label}: next hand not dealt"
        );
    }

    // A restored run's recorded prefix is remembered exactly: it
    // counts while intact, and replacing a prefix result after the
    // first fold disowns the run.
    let mut run = BigTwoRun::with_options(true, false);
    run.results = vec![standard_win(2).result];
    run.hand_number = 2;
    run.finish_hand(&first.state, &first.cards)
        .expect("restored run folds its next hand");
    let winner = first.expected.clone().expect("complete").finish_order[0];
    let mut standings = [0; 4];
    standings[1] += 1;
    standings[(winner.0 - 1) as usize] += 1;
    assert_eq!(run.standings(), standings, "prefix win still counts");
    run.results[0] = standard_win(1).result;
    assert_eq!(
        run.previous_winner(),
        None,
        "replaced prefix names no winner"
    );
    assert_eq!(run.standings(), [0; 4], "replaced prefix counts no wins");
    let before = run.clone();
    assert_eq!(
        run.finish_hand(&second.state, &second.cards),
        Err(BigTwoError::HandIncomplete),
        "replaced prefix refuses the next fold"
    );
    assert_eq!(run, before, "refusal changes nothing");
}

#[test]
fn toggling_variant_flags_between_hands_folds_under_the_new_selection() {
    // The owner/leader may toggle both alternatives between hands;
    // changes apply to the next hand. A hand dealt under the new
    // selection folds, one dealt under the old selection does not.
    let first = play(OpeningRule::ThreeOfDiamonds, false, 11, usize::MAX);
    let winner = first.expected.clone().expect("complete").finish_order[0];

    let mut run = BigTwoRun::new();
    run.finish_hand(&first.state, &first.cards)
        .expect("hand 1 folds");
    assert_eq!(
        run.next_config().opening,
        OpeningRule::PreviousWinnerLeads(winner),
        "previous winner leads hand 2 by default"
    );

    // Toggle stop-on-first-out on: a standard-ending hand opened by
    // the winner is now the wrong ending, the stop ending folds.
    run.stop_on_first_out = true;
    let wrong_ending = play(
        OpeningRule::PreviousWinnerLeads(winner),
        false,
        977,
        usize::MAX,
    );
    let before = run.clone();
    assert_eq!(
        run.finish_hand(&wrong_ending.state, &wrong_ending.cards),
        Err(BigTwoError::HandIncomplete),
        "old ending refused after toggle"
    );
    assert_eq!(run, before, "refusal changes nothing");
    let stop_hand = play(
        OpeningRule::PreviousWinnerLeads(winner),
        true,
        977,
        usize::MAX,
    );
    assert_eq!(
        run.finish_hand(&stop_hand.state, &stop_hand.cards),
        Ok(stop_hand.expected.clone().expect("complete")),
        "new ending folds after toggle"
    );

    // Toggle three-diamonds-every-hand on (and the ending back
    // off): the previous winner no longer leads, 3♦ opens.
    run.three_diamonds_every_hand = true;
    run.stop_on_first_out = false;
    assert_eq!(
        run.next_config().opening,
        OpeningRule::ThreeOfDiamonds,
        "3♦ opens after toggle"
    );
    let stop_winner = stop_hand.expected.expect("complete").finish_order[0];
    let wrong_opening = play(
        OpeningRule::PreviousWinnerLeads(stop_winner),
        false,
        4242,
        usize::MAX,
    );
    let before = run.clone();
    assert_eq!(
        run.finish_hand(&wrong_opening.state, &wrong_opening.cards),
        Err(BigTwoError::HandIncomplete),
        "previous-winner opening refused after toggle"
    );
    assert_eq!(run, before, "refusal changes nothing");
    let three_diamonds = play(OpeningRule::ThreeOfDiamonds, false, 4242, usize::MAX);
    assert_eq!(
        run.finish_hand(&three_diamonds.state, &three_diamonds.cards),
        Ok(three_diamonds.expected.clone().expect("complete")),
        "3♦ opening folds after toggle"
    );
    assert_eq!(run.hand_number, 4);
    assert_eq!(run.results.len(), 3);
}
