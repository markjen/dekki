//! Seeded random walks over full Big Two hands and whole runs.
//!
//! Deals a hand, then plays random legal actions until it completes;
//! the run walks chain several such hands through `BigTwoRun`,
//! checking the `spec/BigTwo.tla` invariants after every step:
//! `CardConservation`, `LeadResetExact`, `FinishingOrderValid`, the opening
//! play containing 3♦, every play beating the current combination (or being
//! a fresh lead), `automatic_action` being a legal action or `None`, and the
//! typed event stream of every transition (deal, play, pass, finish, lead
//! reset, hand completion) matching the action and the resulting state.
//! A further walk probes illegal actions at every step and checks each
//! is refused with the right error, leaving state and cards untouched.
//! A dedicated walk also checks `legal_actions` and `automatic_action`
//! against an independent subset oracle at every step, another
//! checks the per-viewer `view` data for every seat at every step,
//! another checks `hand_result` is `None` at every in-play step
//! and exact at completion, with `tally_wins` over the accumulated
//! results matching an independent win count, and another checks
//! the rank-pattern groups of every seat's hand at every step
//! against an oracle derived from the hand's rank counts.
//! The seed is printed on failure, so a failing walk replays exactly.

use dekki_game_bigtwo::{
    Action, BigTwo, BigTwoConfig, BigTwoError, BigTwoRun, BigTwoViewData, CombinationKind, Event,
    HandResult, OpeningRule, PatternGroup, PatternKind, beats, card_key, classify,
    classify_selection, group_patterns, hand_result, opening_card, rank_value, straight_low_rank,
    tally_wins,
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, HandCards, Rank, Seat, Zone};

/// SplitMix64: a small deterministic generator for choosing actions in the
/// walk. Deals use [`DeterministicEntropy`]; this only picks actions.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn active_seats(cards: &HandCards) -> [bool; 4] {
    std::array::from_fn(|index| !cards.cards_in(Zone::Hand(Seat(index as u8 + 1))).is_empty())
}

/// The `BigTwo.tla` invariants, checked after every step of the walk.
fn check_invariants(state: &dekki_game_bigtwo::BigTwoState, cards: &HandCards, seed: u64) {
    // CardConservation: every card is in exactly one zone.
    for card in Card::standard_deck() {
        assert!(
            cards.zone_of(card).is_some(),
            "seed {seed}: {card} has no zone"
        );
    }
    let mut total = 0;
    for zone in [
        Zone::Stock,
        Zone::Burn,
        Zone::Board,
        Zone::Trick,
        Zone::Discard,
        Zone::Kitty,
        Zone::Public,
    ] {
        total += cards.cards_in(zone).len();
    }
    for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
        total += cards.cards_in(Zone::Hand(seat)).len();
    }
    assert_eq!(total, 52, "seed {seed}: card conservation");

    // The trick holds exactly the current play.
    let mut trick = cards.cards_in(Zone::Trick);
    trick.sort();
    let mut current = state.current_play().to_vec();
    current.sort();
    assert_eq!(trick, current, "seed {seed}: trick is not the current play");

    // LeadResetExact: the table is clear exactly when there is no owner,
    // and a clear table means nobody has passed.
    assert_eq!(
        state.current_play().is_empty(),
        state.current_owner().is_none(),
        "seed {seed}: lead-reset exactness (play/owner)"
    );
    if state.current_play().is_empty() {
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            assert!(
                !state.has_passed(seat),
                "seed {seed}: a pass survives a lead reset"
            );
        }
    } else {
        let owner = state.current_owner().expect("a current play has an owner");
        let active = active_seats(cards);
        let mut passed_subset = true;
        let mut all_others_passed = true;
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            if seat == owner {
                assert!(
                    !state.has_passed(seat),
                    "seed {seed}: the owner passed on its own play"
                );
                continue;
            }
            if !active[(seat.0 - 1) as usize] {
                assert!(
                    !state.has_passed(seat),
                    "seed {seed}: a finished seat is marked passed"
                );
                continue;
            }
            if state.has_passed(seat) {
                // Passed seats are active non-owners: fine.
            } else {
                all_others_passed = false;
            }
            if state.has_passed(seat) && !active[(seat.0 - 1) as usize] {
                passed_subset = false;
            }
        }
        assert!(
            passed_subset,
            "seed {seed}: passed is not a subset of active"
        );
        assert!(
            !all_others_passed,
            "seed {seed}: everyone passed but the lead did not reset"
        );
    }

    // FinishingOrderValid: no duplicates; while playing, the finished set
    // is exactly the seats with empty hands (and empty when stop_on_first_out
    // is set); once done, all four seats appear and under stop_on_first_out
    // the 1st-place seat holds 0 cards and seats 2..4 are sorted by
    // (cards_left, seat).
    let order = state.finish_order();
    let mut seen = [false; 4];
    for (index, seat) in order.iter().enumerate() {
        assert!(
            !seen[(seat.0 - 1) as usize],
            "seed {seed}: {seat:?} finishes twice"
        );
        seen[(seat.0 - 1) as usize] = true;
        if !state.stop_on_first_out() {
            // The last finisher keeps its cards: the hand ends when three seats
            // have emptied theirs, and the last remaining seat is 4th.
            let is_last_and_done = state.is_complete() && index == order.len() - 1;
            if !is_last_and_done {
                assert!(
                    cards.cards_in(Zone::Hand(*seat)).is_empty(),
                    "seed {seed}: finished seat {seat:?} still holds cards"
                );
            }
        }
    }
    if !state.is_complete() {
        if state.stop_on_first_out() {
            assert!(
                order.is_empty(),
                "seed {seed}: stop_on_first_out hand still playing after a seat finished"
            );
        }
        for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
            let empty = cards.cards_in(Zone::Hand(seat)).is_empty();
            assert_eq!(
                empty,
                seen[(seat.0 - 1) as usize],
                "seed {seed}: finish order does not match empty hands"
            );
        }
        // While playing, the turn belongs to an active seat.
        let turn = state.turn();
        assert!(
            !cards.cards_in(Zone::Hand(turn)).is_empty(),
            "seed {seed}: turn belongs to a finished seat"
        );
        if let Some(owner) = state.current_owner() {
            assert_ne!(turn, owner, "seed {seed}: the owner is to act");
        }
    } else {
        assert_eq!(order.len(), 4, "seed {seed}: complete hand has 4 finishers");
        assert!(
            state.current_play().is_empty(),
            "seed {seed}: the table is not clear at the end"
        );
        if state.stop_on_first_out() {
            assert!(
                cards.cards_in(Zone::Hand(order[0])).is_empty(),
                "seed {seed}: stop_on_first_out winner still holds cards"
            );
            for pair in order[1..].windows(2) {
                let left_a = cards.cards_in(Zone::Hand(pair[0])).len();
                let left_b = cards.cards_in(Zone::Hand(pair[1])).len();
                assert!(
                    left_a > 0 && left_b > 0,
                    "seed {seed}: non-winner has 0 cards under stop_on_first_out"
                );
                assert!(
                    (left_a, pair[0].0) < (left_b, pair[1].0),
                    "seed {seed}: remaining seats not ordered by (cards_left, seat)"
                );
            }
        }
    }
}

/// The exact event stream one transition must emit, derived from the
/// action and the resulting state and cards — not from the engine's
/// event construction. A play reports the combination as played
/// (sorted, with its kind), then a finish when the seat emptied its
/// hand (at its place in the finishing order), then either the hand
/// completion or, when the table cleared, the lead reset to the seat
/// now to act. A pass reports the pass and any lead reset it caused.
/// Until now only the `Dealt` event was asserted anywhere; the rest
/// of the stream was unchecked over full hands.
fn expected_events(
    seat: Seat,
    action: &Action,
    state: &dekki_game_bigtwo::BigTwoState,
    cards: &HandCards,
    seed: u64,
) -> Vec<Event> {
    let mut events = match action {
        Action::Play(play) => {
            let combination = dekki_game_bigtwo::classify(play)
                .unwrap_or_else(|| panic!("seed {seed}: legal play does not classify"));
            let mut events = vec![Event::Played {
                seat,
                cards: combination.cards,
                kind: combination.kind,
            }];
            if cards.cards_in(Zone::Hand(seat)).is_empty() {
                let position = state
                    .finish_order()
                    .iter()
                    .position(|finisher| *finisher == seat)
                    .unwrap_or_else(|| {
                        panic!("seed {seed}: seat {seat:?} went out but is not in the finish order")
                    });
                events.push(Event::Finished {
                    seat,
                    position: (position + 1) as u8,
                });
            }
            events
        }
        Action::Pass => vec![Event::Passed { seat }],
    };
    if state.is_complete() {
        events.push(Event::HandComplete {
            finish_order: state.finish_order().to_vec(),
            cards_left: std::array::from_fn(|index| {
                cards.cards_in(Zone::Hand(Seat(index as u8 + 1))).len() as u8
            }),
        });
    } else if state.current_play().is_empty() {
        events.push(Event::LeadReset {
            leader: state.turn(),
        });
    }
    events
}

/// The event stream of a whole hand, accumulated across transitions,
/// checked at completion: the played cards are exactly the discard
/// (each card played at most once), the finish events name the seats
/// that emptied their hands in order — the first three finishers
/// under the standard ending, only the winner under
/// stop-on-first-out, since the remaining places are ranked, not
/// played out — and exactly one hand completion closes the stream.
#[derive(Default)]
struct EventLog {
    played: Vec<Card>,
    finished: Vec<Seat>,
    hand_completes: usize,
    last_was_hand_complete: bool,
}

impl EventLog {
    fn observe(&mut self, events: &[Event]) {
        for event in events {
            self.last_was_hand_complete = matches!(event, Event::HandComplete { .. });
            match event {
                Event::Played { cards, .. } => self.played.extend(cards.iter().copied()),
                Event::Finished { seat, .. } => self.finished.push(*seat),
                Event::HandComplete { .. } => self.hand_completes += 1,
                Event::Dealt { .. } | Event::Passed { .. } | Event::LeadReset { .. } => {}
            }
        }
    }

    fn check_complete(&self, state: &dekki_game_bigtwo::BigTwoState, cards: &HandCards, seed: u64) {
        assert_eq!(self.hand_completes, 1, "seed {seed}: hand completions");
        assert!(
            self.last_was_hand_complete,
            "seed {seed}: the hand completion does not close the event stream"
        );
        let played_out = if state.stop_on_first_out() { 1 } else { 3 };
        assert_eq!(
            self.finished,
            state.finish_order()[..played_out],
            "seed {seed}: finish events"
        );
        let mut played = self.played.clone();
        played.sort();
        let mut discard = cards.cards_in(Zone::Discard);
        discard.sort();
        assert_eq!(played, discard, "seed {seed}: played cards are the discard");
    }
}

fn run_walk(config: BigTwoConfig, require_opening_card: bool) {
    let module = BigTwo;
    for seed in 0..100u64 {
        let mut entropy =
            DeterministicEntropy::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(1));
        let dealt = module
            .deal(&config, 4, &mut entropy)
            .unwrap_or_else(|error| panic!("seed {seed}: deal failed: {error}"));
        assert_eq!(
            dealt.transition.events,
            vec![Event::Dealt {
                leader: dealt.transition.state.turn()
            }],
            "seed {seed}: deal events"
        );
        let mut state = dealt.transition.state;
        let mut cards = dealt.transition.cards;
        let mut event_log = EventLog::default();
        let mut rng = Rng(seed.wrapping_add(0xD1B5_5A5A_5A5A_5A5A));
        let mut first_play: Option<Vec<Card>> = None;
        let mut steps = 0;
        while !module.is_complete(&state) {
            steps += 1;
            assert!(steps <= 500, "seed {seed}: hand did not finish");
            let seat = state.turn();
            let legal = module.legal_actions(&state, &cards, seat);
            assert!(
                !legal.is_empty(),
                "seed {seed}: seat {seat:?} has no legal action"
            );
            if let Some(auto) = module.automatic_action(&state, &cards, seat) {
                assert!(
                    legal.contains(&auto),
                    "seed {seed}: automatic action is not legal"
                );
            }
            let action = legal[rng.below(legal.len())].clone();
            let previous_play = state.current_play().to_vec();
            if let Action::Play(play) = &action {
                if first_play.is_none() {
                    first_play = Some(play.clone());
                }
                if previous_play.is_empty() {
                    assert!(
                        dekki_game_bigtwo::classify(play).is_some(),
                        "seed {seed}: fresh lead is not a legal combination"
                    );
                } else {
                    assert_eq!(
                        play.len(),
                        previous_play.len(),
                        "seed {seed}: play has the wrong card count"
                    );
                    assert!(
                        dekki_game_bigtwo::beats(play, &previous_play),
                        "seed {seed}: play does not beat the current combination"
                    );
                }
            }
            let next = module
                .apply(&state, &cards, seat, &action)
                .unwrap_or_else(|error| panic!("seed {seed}: legal action refused: {error}"));
            assert_eq!(
                next.events,
                expected_events(seat, &action, &next.state, &next.cards, seed),
                "seed {seed}: transition events"
            );
            event_log.observe(&next.events);
            state = next.state;
            cards = next.cards;
            check_invariants(&state, &cards, seed);
        }
        event_log.check_complete(&state, &cards, seed);
        let first = first_play.expect("seed {seed}: no play happened");
        if require_opening_card {
            assert!(
                first.contains(&opening_card()),
                "seed {seed}: the opening play misses 3♦"
            );
        }
        assert_eq!(state.finish_order().len(), 4);
        assert!(steps > 0);
    }
}

#[test]
fn random_walk_full_hands() {
    run_walk(BigTwoConfig::default(), true);
}

#[test]
fn random_walk_stop_on_first_out() {
    run_walk(
        BigTwoConfig {
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
        true,
    );
}

#[test]
fn random_walk_previous_winner_leads() {
    run_walk(
        BigTwoConfig {
            opening: dekki_game_bigtwo::OpeningRule::PreviousWinnerLeads(Seat(2)),
            ..BigTwoConfig::default()
        },
        false,
    );
}

#[test]
fn random_walk_previous_winner_leads_and_stop_on_first_out() {
    run_walk(
        BigTwoConfig {
            opening: dekki_game_bigtwo::OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
        false,
    );
}

#[test]
fn random_walk_three_diamonds_every_hand_overrides_previous_winner() {
    // The leader-selectable alternative (`docs/rules/big-two.md`):
    // with `three_diamonds_every_hand` set, 3♦ opens the hand even
    // when the config still carries the previous hand's winner, so
    // the walk requires the opening play to contain 3♦ exactly as
    // in hand 1. No earlier walk sets the toggle, so the override
    // in `deal` was only exercised by unit tests, never over full
    // hands.
    run_walk(
        BigTwoConfig {
            opening: dekki_game_bigtwo::OpeningRule::PreviousWinnerLeads(Seat(2)),
            three_diamonds_every_hand: true,
            ..BigTwoConfig::default()
        },
        true,
    );
}

#[test]
fn random_walk_three_diamonds_every_hand_and_stop_on_first_out() {
    run_walk(
        BigTwoConfig {
            opening: dekki_game_bigtwo::OpeningRule::PreviousWinnerLeads(Seat(2)),
            three_diamonds_every_hand: true,
            stop_on_first_out: true,
        },
        true,
    );
}

/// Play one dealt hand to completion with random legal actions,
/// checking the invariants after every step. Returns the completed
/// state and cards plus the seat and cards of the opening play.
fn play_random_hand(
    mut state: dekki_game_bigtwo::BigTwoState,
    mut cards: HandCards,
    rng: &mut Rng,
    seed: u64,
) -> (dekki_game_bigtwo::BigTwoState, HandCards, Seat, Vec<Card>) {
    let module = BigTwo;
    let mut first_play: Option<(Seat, Vec<Card>)> = None;
    let mut event_log = EventLog::default();
    let mut steps = 0;
    while !module.is_complete(&state) {
        steps += 1;
        assert!(steps <= 500, "seed {seed}: hand did not finish");
        let seat = state.turn();
        let legal = module.legal_actions(&state, &cards, seat);
        assert!(
            !legal.is_empty(),
            "seed {seed}: seat {seat:?} has no legal action"
        );
        let action = legal[rng.below(legal.len())].clone();
        if first_play.is_none() {
            match &action {
                Action::Play(play) => first_play = Some((seat, play.clone())),
                Action::Pass => panic!("seed {seed}: the opening action is a pass"),
            }
        }
        let next = module
            .apply(&state, &cards, seat, &action)
            .unwrap_or_else(|error| panic!("seed {seed}: legal action refused: {error}"));
        assert_eq!(
            next.events,
            expected_events(seat, &action, &next.state, &next.cards, seed),
            "seed {seed}: transition events"
        );
        event_log.observe(&next.events);
        state = next.state;
        cards = next.cards;
        check_invariants(&state, &cards, seed);
    }
    event_log.check_complete(&state, &cards, seed);
    let (first_seat, first_cards) =
        first_play.unwrap_or_else(|| panic!("seed {seed}: no play happened"));
    (state, cards, first_seat, first_cards)
}

/// Walk a whole run: chain several randomly played hands through
/// [`BigTwoRun`], checking after every hand that the numbering, the
/// recorded results, the standings, and the next hand's leader all
/// agree with the hands actually played. The single-hand walks above
/// never fold a hand back into a run, so the chaining itself — hand 1
/// opening with 3♦, later hands led by the previous winner (or by 3♦
/// again under `three_diamonds_every_hand`) — was only exercised by
/// scripted unit tests, never over randomly played hands.
fn run_walk_run(three_diamonds_every_hand: bool, stop_on_first_out: bool) {
    const HANDS: u32 = 6;
    for seed in 0..20u64 {
        let mut run = BigTwoRun::with_options(three_diamonds_every_hand, stop_on_first_out);
        let mut rng = Rng(seed.wrapping_add(0xA076_1D64_78BD_642F));
        let mut wins = [0u32; 4];
        for hand in 1..=HANDS {
            assert_eq!(run.hand_number, hand, "seed {seed}: hand numbering");
            assert_eq!(
                run.results.len(),
                (hand - 1) as usize,
                "seed {seed}: recorded results before hand {hand}"
            );
            let previous_winner = run.previous_winner();
            let expected_opening = if three_diamonds_every_hand || hand == 1 {
                OpeningRule::ThreeOfDiamonds
            } else {
                OpeningRule::PreviousWinnerLeads(
                    previous_winner.expect("a later hand has a previous winner"),
                )
            };
            assert_eq!(
                run.next_config().opening,
                expected_opening,
                "seed {seed}: opening rule for hand {hand}"
            );
            let mut entropy = DeterministicEntropy::new(
                seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add(u64::from(hand)),
            );
            let dealt = run
                .start_hand(&mut entropy)
                .unwrap_or_else(|error| panic!("seed {seed}: start_hand failed: {error}"));
            assert_eq!(
                dealt.transition.events,
                vec![Event::Dealt {
                    leader: dealt.transition.state.turn()
                }],
                "seed {seed}: deal events for hand {hand}"
            );
            let state = dealt.transition.state;
            let cards = dealt.transition.cards;
            assert_eq!(
                state.opening(),
                expected_opening,
                "seed {seed}: dealt opening rule for hand {hand}"
            );
            let leader = state.turn();
            match expected_opening {
                OpeningRule::ThreeOfDiamonds => assert!(
                    cards.cards_in(Zone::Hand(leader)).contains(&opening_card()),
                    "seed {seed}: hand {hand} leader does not hold 3♦"
                ),
                OpeningRule::PreviousWinnerLeads(winner) => assert_eq!(
                    leader, winner,
                    "seed {seed}: hand {hand} is not led by the previous winner"
                ),
            }
            let (state, cards, first_seat, first_cards) =
                play_random_hand(state, cards, &mut rng, seed);
            assert_eq!(
                first_seat, leader,
                "seed {seed}: hand {hand} opening play is not by the leader"
            );
            if expected_opening == OpeningRule::ThreeOfDiamonds {
                assert!(
                    first_cards.contains(&opening_card()),
                    "seed {seed}: hand {hand} opening play misses 3♦"
                );
            }
            let result = run
                .finish_hand(&state, &cards)
                .unwrap_or_else(|error| panic!("seed {seed}: finish_hand failed: {error}"));
            let winner = result.winner().expect("a completed hand has a winner");
            assert_eq!(
                Some(winner),
                state.finish_order().first().copied(),
                "seed {seed}: recorded winner for hand {hand}"
            );
            assert_eq!(
                run.previous_winner(),
                Some(winner),
                "seed {seed}: previous winner after hand {hand}"
            );
            wins[(winner.0 - 1) as usize] += 1;
            assert_eq!(
                run.standings(),
                wins,
                "seed {seed}: standings after hand {hand}"
            );
            assert_eq!(
                run.standings().iter().sum::<u32>(),
                hand,
                "seed {seed}: standings total after hand {hand}"
            );
        }
        assert_eq!(run.hand_number, HANDS + 1, "seed {seed}: final numbering");
        assert_eq!(
            run.results.len(),
            HANDS as usize,
            "seed {seed}: final results"
        );
    }
}

#[test]
fn random_walk_run_chains_hands_by_previous_winner() {
    run_walk_run(false, false);
}

#[test]
fn random_walk_run_three_diamonds_every_hand() {
    run_walk_run(true, false);
}

#[test]
fn random_walk_run_stop_on_first_out() {
    run_walk_run(false, true);
}

#[test]
fn random_walk_run_three_diamonds_every_hand_and_stop_on_first_out() {
    run_walk_run(true, true);
}

/// Canonical form of an action for set comparison: a play is its cards'
/// keys in ascending order, a pass sorts after every play.
fn canonical(action: &Action) -> (u8, Vec<u8>) {
    match action {
        Action::Play(cards) => {
            let mut keys: Vec<u8> = cards.iter().map(|card| card_key(*card)).collect();
            keys.sort_unstable();
            (0, keys)
        }
        Action::Pass => (1, Vec::new()),
    }
}

/// Every legal action for `seat`, derived independently of the engine's
/// combination enumeration: every 1-, 2-, 3- and 5-card subset of the
/// seat's hand that classifies, filtered by the opening-card rule on a
/// fresh lead or by same-count-and-beats when following, plus a pass
/// exactly when following. Nobody but the seat to act in an unfinished
/// hand has any legal action. The walks above only ever pick from
/// `legal_actions`, so a legal play the engine failed to offer — a
/// missing pair, triple or five-card combination, a duplicate, a pass
/// on a fresh lead — would never be noticed without this oracle.
fn expected_legal_actions(
    state: &dekki_game_bigtwo::BigTwoState,
    cards: &HandCards,
    seat: Seat,
) -> Vec<Action> {
    if state.is_complete() || state.turn() != seat {
        return Vec::new();
    }
    let hand = cards.cards_in(Zone::Hand(seat));
    let current = state.current_play();
    // Following, only subsets of the current combination's size can be
    // legal; on a fresh lead every legal size is in play.
    let sizes: &[usize] = if current.is_empty() {
        &[1, 2, 3, 5]
    } else {
        &[current.len()]
    };
    let mut actions = Vec::new();
    for &size in sizes {
        if size > hand.len() {
            continue;
        }
        let mut indices: Vec<usize> = (0..size).collect();
        loop {
            let subset: Vec<Card> = indices.iter().map(|index| hand[*index]).collect();
            if classify(&subset).is_some() {
                let legal = if current.is_empty() {
                    !state.opening_card_required() || subset.contains(&opening_card())
                } else {
                    beats(&subset, current)
                };
                if legal {
                    actions.push(Action::Play(subset));
                }
            }
            // Advance to the next combination in lexicographic order.
            let mut position = size;
            let mut advanced = false;
            while position > 0 {
                position -= 1;
                if indices[position] < hand.len() - size + position {
                    indices[position] += 1;
                    for next in position + 1..size {
                        indices[next] = indices[next - 1] + 1;
                    }
                    advanced = true;
                    break;
                }
            }
            if !advanced {
                break;
            }
        }
    }
    if !current.is_empty() {
        actions.push(Action::Pass);
    }
    actions
}

/// The timeout fallback over the oracle's legal set: the lowest legal
/// play by (five-card category, combination key, card keys), or a pass
/// when no play is legal but passing is, or `None` when the seat has
/// no legal action at all.
fn expected_automatic_action(legal: &[Action]) -> Option<Action> {
    let lowest_play = legal
        .iter()
        .filter_map(|action| match action {
            Action::Play(play) => classify(play).map(|combination| {
                (
                    combination.kind.category(),
                    combination.key(),
                    combination
                        .cards
                        .iter()
                        .map(|card| card_key(*card))
                        .collect::<Vec<u8>>(),
                    action.clone(),
                )
            }),
            Action::Pass => None,
        })
        .min_by(|first, second| (first.0, first.1, &first.2).cmp(&(second.0, second.1, &second.2)))
        .map(|(_, _, _, action)| action);
    lowest_play.or_else(|| {
        legal
            .iter()
            .find(|action| matches!(action, Action::Pass))
            .cloned()
    })
}

/// At every step of randomly played hands across the opening and
/// ending variants, `legal_actions` for every seat and
/// `automatic_action` for every seat match the subset oracle exactly
/// — no omitted or duplicated plays, no pass on a fresh lead, nothing
/// offered out of turn or after the hand completes, and the timeout
/// fallback is the lowest play in the true legal set.
#[test]
fn random_walk_legal_and_automatic_actions_match_subset_oracle() {
    let module = BigTwo;
    let configs = [
        BigTwoConfig::default(),
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
            three_diamonds_every_hand: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            three_diamonds_every_hand: true,
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
    ];
    for (variant, config) in configs.iter().enumerate() {
        for seed in 0..6u64 {
            let mut entropy = DeterministicEntropy::new(
                seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add(variant as u64 + 1),
            );
            let dealt = module
                .deal(config, 4, &mut entropy)
                .unwrap_or_else(|error| panic!("variant {variant} seed {seed}: deal: {error}"));
            let mut state = dealt.transition.state;
            let mut cards = dealt.transition.cards;
            let mut rng = Rng(seed.wrapping_add(0x1656_6679_19E3_779D));
            let mut steps = 0;
            loop {
                for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                    let mut offered: Vec<(u8, Vec<u8>)> = module
                        .legal_actions(&state, &cards, seat)
                        .iter()
                        .map(canonical)
                        .collect();
                    offered.sort();
                    let expected_actions = expected_legal_actions(&state, &cards, seat);
                    let mut expected: Vec<(u8, Vec<u8>)> =
                        expected_actions.iter().map(canonical).collect();
                    expected.sort();
                    assert_eq!(
                        offered, expected,
                        "variant {variant} seed {seed} step {steps}: \
                         legal actions for seat {seat:?}"
                    );
                    assert_eq!(
                        module
                            .automatic_action(&state, &cards, seat)
                            .as_ref()
                            .map(canonical),
                        expected_automatic_action(&expected_actions)
                            .as_ref()
                            .map(canonical),
                        "variant {variant} seed {seed} step {steps}: \
                         automatic action for seat {seat:?}"
                    );
                }
                if module.is_complete(&state) {
                    break;
                }
                steps += 1;
                assert!(
                    steps <= 500,
                    "variant {variant} seed {seed}: hand did not finish"
                );
                let seat = state.turn();
                let legal = module.legal_actions(&state, &cards, seat);
                let action = legal[rng.below(legal.len())].clone();
                let next = module
                    .apply(&state, &cards, seat, &action)
                    .unwrap_or_else(|error| {
                        panic!("variant {variant} seed {seed}: legal action refused: {error}")
                    });
                state = next.state;
                cards = next.cards;
            }
            assert!(steps > 0, "variant {variant} seed {seed}: no steps");
        }
    }
}

/// The view data one seat must see, derived from the state accessors
/// and the card zones — not from `view`'s own construction. The
/// opening card is required exactly while a 3♦-opening hand has seen
/// no play yet (all 52 cards are still in hands), and the pattern groups
/// come from the viewer's own hand and no one else's.
fn expected_view(
    state: &dekki_game_bigtwo::BigTwoState,
    cards: &HandCards,
    viewer: Seat,
) -> BigTwoViewData {
    BigTwoViewData {
        current_play: state.current_play().to_vec(),
        current_owner: state.current_owner(),
        passed: [Seat(1), Seat(2), Seat(3), Seat(4)]
            .into_iter()
            .filter(|seat| state.has_passed(*seat))
            .collect(),
        turn: state.turn(),
        finish_order: state.finish_order().to_vec(),
        cards_left: std::array::from_fn(|index| {
            cards.cards_in(Zone::Hand(Seat(index as u8 + 1))).len() as u8
        }),
        hand_complete: state.is_complete(),
        pattern_groups: group_patterns(&cards.cards_in(Zone::Hand(viewer))),
        opening_card_required: state.opening() == OpeningRule::ThreeOfDiamonds
            && [Seat(1), Seat(2), Seat(3), Seat(4)]
                .iter()
                .map(|seat| cards.cards_in(Zone::Hand(*seat)).len())
                .sum::<usize>()
                == 52,
    }
}

/// At every step of randomly played hands across the opening and
/// ending variants, `view` for every seat matches the derived view
/// exactly — table, owner, passed seats, turn, finish order, cards
/// left, completion and the opening-card flag — and no pattern
/// option names a card outside the viewer's own hand, so one seat's
/// view never leaks another seat's cards. Until now `view` was only
/// asserted once, on the initial state for one seat; a stale passed
/// list, a wrong cards-left count, or groups built from the wrong
/// hand mid-game would never be noticed.
#[test]
fn random_walk_views_match_derived_view_for_every_seat() {
    let module = BigTwo;
    let configs = [
        BigTwoConfig::default(),
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
            three_diamonds_every_hand: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            three_diamonds_every_hand: true,
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
    ];
    for (variant, config) in configs.iter().enumerate() {
        for seed in 0..6u64 {
            let mut entropy = DeterministicEntropy::new(
                seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add(variant as u64 + 1),
            );
            let dealt = module
                .deal(config, 4, &mut entropy)
                .unwrap_or_else(|error| panic!("variant {variant} seed {seed}: deal: {error}"));
            let mut state = dealt.transition.state;
            let mut cards = dealt.transition.cards;
            let mut rng = Rng(seed.wrapping_add(0x9FB2_1C65_1E98_DF25));
            let mut steps = 0;
            loop {
                for viewer in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                    let view = state.view(&cards, viewer);
                    assert_eq!(
                        view,
                        expected_view(&state, &cards, viewer),
                        "variant {variant} seed {seed} step {steps}: \
                         view for seat {viewer:?}"
                    );
                    let own_hand = cards.cards_in(Zone::Hand(viewer));
                    for group in &view.pattern_groups {
                        for option in &group.options {
                            for card in option {
                                assert!(
                                    own_hand.contains(card),
                                    "variant {variant} seed {seed} step {steps}: \
                                     view for seat {viewer:?} groups {card}, \
                                     which is not in its hand"
                                );
                            }
                        }
                    }
                }
                if module.is_complete(&state) {
                    break;
                }
                steps += 1;
                assert!(
                    steps <= 500,
                    "variant {variant} seed {seed}: hand did not finish"
                );
                let seat = state.turn();
                let legal = module.legal_actions(&state, &cards, seat);
                let action = legal[rng.below(legal.len())].clone();
                let next = module
                    .apply(&state, &cards, seat, &action)
                    .unwrap_or_else(|error| {
                        panic!("variant {variant} seed {seed}: legal action refused: {error}")
                    });
                state = next.state;
                cards = next.cards;
            }
            assert!(steps > 0, "variant {variant} seed {seed}: no steps");
        }
    }
}

/// The first `size`-card subset of `hand` satisfying `pred`, in index
/// order, or `None` when no subset does.
fn first_subset(hand: &[Card], size: usize, pred: impl Fn(&[Card]) -> bool) -> Option<Vec<Card>> {
    if size == 0 || size > hand.len() {
        return None;
    }
    let mut indices: Vec<usize> = (0..size).collect();
    loop {
        let subset: Vec<Card> = indices.iter().map(|index| hand[*index]).collect();
        if pred(&subset) {
            return Some(subset);
        }
        let mut position = size;
        let mut advanced = false;
        while position > 0 {
            position -= 1;
            if indices[position] < hand.len() - size + position {
                indices[position] += 1;
                for next in position + 1..size {
                    indices[next] = indices[next - 1] + 1;
                }
                advanced = true;
                break;
            }
        }
        if !advanced {
            return None;
        }
    }
}

/// At every step of randomly played hands across the opening and
/// ending variants, illegal actions are refused with the specific
/// error the rules pin for them, and a refusal leaves the state and
/// the cards exactly as they were: acting out of turn or after the
/// hand completes, an empty, duplicated, four-card or non-combination
/// play, a card the seat does not hold, an opening play without 3♦,
/// passing on a fresh lead, and — when following — a play of the
/// wrong card count or one that does not beat the table. The walks
/// above only ever apply legal actions, so a refusal path that
/// accepted an illegal action, named the wrong error, or mutated
/// state on the way out would never be noticed. Every error kind
/// probed here must actually occur at least once across the walks,
/// so a probe that silently stops finding its case fails the test
/// instead of passing vacuously.
#[test]
fn random_walk_illegal_actions_are_refused_with_the_right_error() {
    let module = BigTwo;
    let configs = [
        BigTwoConfig::default(),
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
            three_diamonds_every_hand: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            three_diamonds_every_hand: true,
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
    ];
    // One counter per probed error kind, in declaration order below.
    let mut seen = [0u32; 8];
    let probe = |state: &dekki_game_bigtwo::BigTwoState,
                 cards: &HandCards,
                 seat: Seat,
                 action: &Action,
                 expected: BigTwoError,
                 seen: &mut [u32; 8],
                 context: &str| {
        let result = module.apply(state, cards, seat, action);
        assert_eq!(
            result.map(|_| ()),
            Err(expected),
            "{context}: seat {seat:?} action {action:?}"
        );
        let slot = match expected {
            BigTwoError::HandComplete => 0,
            BigTwoError::NotYourTurn(_) => 1,
            BigTwoError::IllegalCombination => 2,
            BigTwoError::CardNotInHand(_) => 3,
            BigTwoError::MissingOpeningCard => 4,
            BigTwoError::WrongCardCount => 5,
            BigTwoError::DoesNotBeatCurrent => 6,
            BigTwoError::CannotPassOnLead => 7,
            other => panic!("unprobed error kind {other:?}"),
        };
        seen[slot] += 1;
    };
    for (variant, config) in configs.iter().enumerate() {
        for seed in 0..6u64 {
            let mut entropy = DeterministicEntropy::new(
                seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add(variant as u64 + 1),
            );
            let dealt = module
                .deal(config, 4, &mut entropy)
                .unwrap_or_else(|error| panic!("variant {variant} seed {seed}: deal: {error}"));
            let mut state = dealt.transition.state;
            let mut cards = dealt.transition.cards;
            let mut rng = Rng(seed.wrapping_add(0x27D4_EB2F_1656_67C5));
            let mut steps = 0;
            loop {
                let context = format!("variant {variant} seed {seed} step {steps}");
                let state_before = state.clone();
                let cards_before = cards.clone();
                if module.is_complete(&state) {
                    for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                        probe(
                            &state,
                            &cards,
                            seat,
                            &Action::Pass,
                            BigTwoError::HandComplete,
                            &mut seen,
                            &context,
                        );
                        probe(
                            &state,
                            &cards,
                            seat,
                            &Action::Play(Vec::new()),
                            BigTwoError::HandComplete,
                            &mut seen,
                            &context,
                        );
                    }
                } else {
                    let turn = state.turn();
                    for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                        if seat == turn {
                            continue;
                        }
                        probe(
                            &state,
                            &cards,
                            seat,
                            &Action::Pass,
                            BigTwoError::NotYourTurn(seat.0),
                            &mut seen,
                            &context,
                        );
                        probe(
                            &state,
                            &cards,
                            seat,
                            &Action::Play(Vec::new()),
                            BigTwoError::NotYourTurn(seat.0),
                            &mut seen,
                            &context,
                        );
                    }
                    let hand = cards.cards_in(Zone::Hand(turn));
                    assert!(!hand.is_empty(), "{context}: seat to act holds no cards");
                    probe(
                        &state,
                        &cards,
                        turn,
                        &Action::Play(Vec::new()),
                        BigTwoError::IllegalCombination,
                        &mut seen,
                        &context,
                    );
                    probe(
                        &state,
                        &cards,
                        turn,
                        &Action::Play(vec![hand[0], hand[0]]),
                        BigTwoError::IllegalCombination,
                        &mut seen,
                        &context,
                    );
                    if hand.len() >= 4 {
                        probe(
                            &state,
                            &cards,
                            turn,
                            &Action::Play(hand[..4].to_vec()),
                            BigTwoError::IllegalCombination,
                            &mut seen,
                            &context,
                        );
                    }
                    if let Some(pair) = first_subset(&hand, 2, |subset| classify(subset).is_none())
                    {
                        probe(
                            &state,
                            &cards,
                            turn,
                            &Action::Play(pair),
                            BigTwoError::IllegalCombination,
                            &mut seen,
                            &context,
                        );
                    }
                    let foreign = Card::standard_deck()
                        .into_iter()
                        .find(|card| !hand.contains(card))
                        .expect("a 13-card hand cannot hold the whole deck");
                    probe(
                        &state,
                        &cards,
                        turn,
                        &Action::Play(vec![foreign]),
                        BigTwoError::CardNotInHand(foreign),
                        &mut seen,
                        &context,
                    );
                    let current = state.current_play().to_vec();
                    if state.opening_card_required() {
                        let without_opening = hand
                            .iter()
                            .copied()
                            .find(|card| *card != opening_card())
                            .expect("the opening hand holds cards besides 3♦");
                        probe(
                            &state,
                            &cards,
                            turn,
                            &Action::Play(vec![without_opening]),
                            BigTwoError::MissingOpeningCard,
                            &mut seen,
                            &context,
                        );
                    }
                    if current.is_empty() {
                        probe(
                            &state,
                            &cards,
                            turn,
                            &Action::Pass,
                            BigTwoError::CannotPassOnLead,
                            &mut seen,
                            &context,
                        );
                    } else {
                        if let Some(play) = [1usize, 2, 3, 5]
                            .into_iter()
                            .filter(|size| *size != current.len())
                            .find_map(|size| {
                                first_subset(&hand, size, |subset| classify(subset).is_some())
                            })
                        {
                            probe(
                                &state,
                                &cards,
                                turn,
                                &Action::Play(play),
                                BigTwoError::WrongCardCount,
                                &mut seen,
                                &context,
                            );
                        }
                        if let Some(play) = first_subset(&hand, current.len(), |subset| {
                            classify(subset).is_some() && !beats(subset, &current)
                        }) {
                            probe(
                                &state,
                                &cards,
                                turn,
                                &Action::Play(play),
                                BigTwoError::DoesNotBeatCurrent,
                                &mut seen,
                                &context,
                            );
                        }
                    }
                }
                assert_eq!(
                    state, state_before,
                    "{context}: a refusal changed the state"
                );
                assert_eq!(
                    cards, cards_before,
                    "{context}: a refusal changed the cards"
                );
                if module.is_complete(&state) {
                    break;
                }
                steps += 1;
                assert!(
                    steps <= 500,
                    "variant {variant} seed {seed}: hand did not finish"
                );
                let seat = state.turn();
                let legal = module.legal_actions(&state, &cards, seat);
                let action = legal[rng.below(legal.len())].clone();
                let next = module
                    .apply(&state, &cards, seat, &action)
                    .unwrap_or_else(|error| {
                        panic!("variant {variant} seed {seed}: legal action refused: {error}")
                    });
                state = next.state;
                cards = next.cards;
            }
            assert!(steps > 0, "variant {variant} seed {seed}: no steps");
        }
    }
    let kinds = [
        "HandComplete",
        "NotYourTurn",
        "IllegalCombination",
        "CardNotInHand",
        "MissingOpeningCard",
        "WrongCardCount",
        "DoesNotBeatCurrent",
        "CannotPassOnLead",
    ];
    for (kind, count) in kinds.iter().zip(seen) {
        assert!(count > 0, "error kind {kind} was never probed");
    }
}

/// At every step of randomly played hands across the opening and
/// ending variants, `hand_result` is `None` while the hand is in
/// play — including after seats have finished but before the hand
/// completes — and at completion it is exactly the state's finish
/// order with the cards each seat still holds, its winner is the
/// first finisher, and the cards left fit the ending that produced
/// them (standard: first three empty-handed, last still holding;
/// stop-on-first-out: winner empty-handed, the rest still holding,
/// ranked by fewest left, ties by lower seat). `tally_wins` over
/// the results accumulated across all the walks matches an
/// independent win count after every hand. Until now `hand_result`
/// was only asserted on scripted and hand-built restored states; a
/// result that appeared early, named the wrong winner, or counted
/// cards left in the wrong seat order over real play would never
/// be noticed. Both endings must actually occur, so the walk
/// cannot pass vacuously on one variant.
#[test]
fn random_walk_hand_result_lifecycle_and_tally() {
    let module = BigTwo;
    let configs = [
        BigTwoConfig::default(),
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
            three_diamonds_every_hand: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            three_diamonds_every_hand: true,
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
    ];
    assert_eq!(tally_wins(&[]), [0; 4], "no results, no wins");
    let mut results: Vec<HandResult> = Vec::new();
    let mut wins = [0u32; 4];
    let mut endings_seen = [false; 2];
    for (variant, config) in configs.iter().enumerate() {
        for seed in 0..8u64 {
            let mut entropy = DeterministicEntropy::new(
                seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add(variant as u64 + 1),
            );
            let dealt = module
                .deal(config, 4, &mut entropy)
                .unwrap_or_else(|error| panic!("variant {variant} seed {seed}: deal: {error}"));
            let mut state = dealt.transition.state;
            let mut cards = dealt.transition.cards;
            let mut rng = Rng(seed.wrapping_add(0x8CB9_2C1D_5F4A_7E03));
            let mut steps = 0;
            while !module.is_complete(&state) {
                assert_eq!(
                    hand_result(&state, &cards),
                    None,
                    "variant {variant} seed {seed} step {steps}: \
                     a result exists before the hand completes"
                );
                steps += 1;
                assert!(
                    steps <= 500,
                    "variant {variant} seed {seed}: hand did not finish"
                );
                let seat = state.turn();
                let legal = module.legal_actions(&state, &cards, seat);
                let action = legal[rng.below(legal.len())].clone();
                let next = module
                    .apply(&state, &cards, seat, &action)
                    .unwrap_or_else(|error| {
                        panic!("variant {variant} seed {seed}: legal action refused: {error}")
                    });
                state = next.state;
                cards = next.cards;
            }
            assert!(steps > 0, "variant {variant} seed {seed}: no steps");
            let cards_left: [u8; 4] = std::array::from_fn(|index| {
                cards.cards_in(Zone::Hand(Seat(index as u8 + 1))).len() as u8
            });
            let result = hand_result(&state, &cards).unwrap_or_else(|| {
                panic!("variant {variant} seed {seed}: completed hand has no result")
            });
            assert_eq!(
                result,
                HandResult {
                    finish_order: state.finish_order().to_vec(),
                    cards_left,
                },
                "variant {variant} seed {seed}: hand result"
            );
            let winner = result
                .winner()
                .unwrap_or_else(|| panic!("variant {variant} seed {seed}: result has no winner"));
            assert_eq!(
                winner, result.finish_order[0],
                "variant {variant} seed {seed}: winner is the first finisher"
            );
            let left = |seat: Seat| result.cards_left[(seat.0 - 1) as usize];
            if state.stop_on_first_out() {
                endings_seen[1] = true;
                assert_eq!(
                    left(result.finish_order[0]),
                    0,
                    "variant {variant} seed {seed}: stop-on-first-out winner holds cards"
                );
                for pair in result.finish_order[1..].windows(2) {
                    assert!(
                        left(pair[0]) > 0 && left(pair[1]) > 0,
                        "variant {variant} seed {seed}: \
                         non-winner empty-handed under stop-on-first-out"
                    );
                    assert!(
                        (left(pair[0]), pair[0].0) < (left(pair[1]), pair[1].0),
                        "variant {variant} seed {seed}: \
                         remaining seats not ranked by (cards left, seat)"
                    );
                }
            } else {
                endings_seen[0] = true;
                for seat in &result.finish_order[..3] {
                    assert_eq!(
                        left(*seat),
                        0,
                        "variant {variant} seed {seed}: finisher {seat:?} holds cards"
                    );
                }
                assert!(
                    left(result.finish_order[3]) > 0,
                    "variant {variant} seed {seed}: last seat holds no cards"
                );
            }
            wins[(winner.0 - 1) as usize] += 1;
            results.push(result);
            assert_eq!(
                tally_wins(&results),
                wins,
                "variant {variant} seed {seed}: tally after {} hands",
                results.len()
            );
            assert_eq!(
                tally_wins(&results).iter().sum::<u32>(),
                results.len() as u32,
                "variant {variant} seed {seed}: every hand counts exactly one win"
            );
        }
    }
    assert_eq!(
        endings_seen,
        [true, true],
        "both endings must occur across the walks"
    );
}

/// Ranks by Big Two rank value: 3 is 0, …, A is 11, 2 is 12.
const RANK_BY_VALUE: [Rank; 13] = [
    Rank::Three,
    Rank::Four,
    Rank::Five,
    Rank::Six,
    Rank::Seven,
    Rank::Eight,
    Rank::Nine,
    Rank::Ten,
    Rank::Jack,
    Rank::Queen,
    Rank::King,
    Rank::Ace,
    Rank::Two,
];

/// The rank-pattern groups a hand must offer, derived from its rank
/// counts alone — not from `group_patterns`' own construction: a
/// pair, triple or four for every rank held exactly two, three or
/// four times (pairs, then triples, then fours, each by rank
/// ascending), then a straight for every five-rank window from
/// 3-4-5-6-7 through 10-J-Q-K-A whose ranks are all held, its
/// options every concrete card set realizing the window. A rank
/// held once groups nothing, the 2 never joins a straight, and a
/// flush is a suit pattern, not a rank pattern, so it groups
/// nothing either. Duplicate listings of one physical card count
/// once.
fn expected_pattern_groups(hand: &[Card]) -> Vec<PatternGroup> {
    let mut by_rank: [Vec<Card>; 13] = std::array::from_fn(|_| Vec::new());
    for card in hand {
        let held = &mut by_rank[rank_value(card.rank()) as usize];
        if !held.contains(card) {
            held.push(*card);
        }
    }
    for held in &mut by_rank {
        held.sort_by_key(|card| card_key(*card));
    }
    let mut groups = Vec::new();
    for (kind, count) in [
        (PatternKind::Pair, 2),
        (PatternKind::Triple, 3),
        (PatternKind::FourOfAKind, 4),
    ] {
        for held in &by_rank {
            if held.len() == count {
                groups.push(PatternGroup {
                    kind,
                    options: vec![held.clone()],
                });
            }
        }
    }
    for low in 0..=7usize {
        if (low..low + 5).any(|value| by_rank[value].is_empty()) {
            continue;
        }
        let mut options: Vec<Vec<Card>> = vec![Vec::new()];
        for held in &by_rank[low..low + 5] {
            let mut next = Vec::with_capacity(options.len() * held.len());
            for prefix in &options {
                for card in held {
                    let mut option = prefix.clone();
                    option.push(*card);
                    next.push(option);
                }
            }
            options = next;
        }
        groups.push(PatternGroup {
            kind: PatternKind::Straight,
            options,
        });
    }
    groups
}

/// At every step of randomly played hands across the opening and
/// ending variants, the rank-pattern groups of every seat's hand
/// match the rank-count oracle exactly — no missing or phantom
/// pair, triple, four or straight, no duplicated or unsorted
/// option, groups in display order — and each group agrees with
/// the helpers the hand screen reads beside it: `straight_low_rank`
/// names a straight group's low rank and is `None` for the rest,
/// and every option plays as the combination kind its pattern
/// maps to (a four needs a kicker, so it plays as nothing yet; a
/// suited straight option plays as a straight flush). Grouping is
/// also a function of the card set alone: permuting the hand or
/// listing a card twice changes nothing. Until now the walks only
/// checked that a view's groups came from the viewer's own hand —
/// the same `group_patterns` call on both sides — so a grouping
/// bug over real hands would never be noticed; the unit tests pin
/// only scripted hands, the mockup's included. Every pattern kind
/// and a multi-option straight must actually occur, so the walk
/// cannot pass vacuously on hands without patterns.
#[test]
fn random_walk_pattern_groups_match_rank_count_oracle() {
    let module = BigTwo;
    let configs = [
        BigTwoConfig::default(),
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(2)),
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            opening: OpeningRule::PreviousWinnerLeads(Seat(3)),
            three_diamonds_every_hand: true,
            ..BigTwoConfig::default()
        },
        BigTwoConfig {
            three_diamonds_every_hand: true,
            stop_on_first_out: true,
            ..BigTwoConfig::default()
        },
    ];
    // One counter per pattern kind, in display order, plus a
    // multi-option straight and an empty hand.
    let mut seen = [0u32; 6];
    for (variant, config) in configs.iter().enumerate() {
        for seed in 0..12u64 {
            let mut entropy = DeterministicEntropy::new(
                seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    .wrapping_add(variant as u64 + 1),
            );
            let dealt = module
                .deal(config, 4, &mut entropy)
                .unwrap_or_else(|error| panic!("variant {variant} seed {seed}: deal: {error}"));
            let mut state = dealt.transition.state;
            let mut cards = dealt.transition.cards;
            let mut rng = Rng(seed.wrapping_add(0x51ED_270B_9E37_79B9));
            let mut steps = 0;
            loop {
                for seat in [Seat(1), Seat(2), Seat(3), Seat(4)] {
                    let context =
                        format!("variant {variant} seed {seed} step {steps} seat {seat:?}");
                    let hand = cards.cards_in(Zone::Hand(seat));
                    let groups = group_patterns(&hand);
                    assert_eq!(
                        groups,
                        expected_pattern_groups(&hand),
                        "{context}: pattern groups for {hand:?}"
                    );
                    let mut permuted = hand.clone();
                    permuted.reverse();
                    assert_eq!(
                        group_patterns(&permuted),
                        groups,
                        "{context}: grouping depends on hand order"
                    );
                    if hand.is_empty() {
                        seen[5] += 1;
                        assert!(groups.is_empty(), "{context}: empty hand has groups");
                    } else {
                        let mut duplicated = hand.clone();
                        duplicated.push(hand[0]);
                        assert_eq!(
                            group_patterns(&duplicated),
                            groups,
                            "{context}: a duplicated card changes the groups"
                        );
                    }
                    for group in &groups {
                        let slot = match group.kind {
                            PatternKind::Pair => 0,
                            PatternKind::Triple => 1,
                            PatternKind::FourOfAKind => 2,
                            PatternKind::Straight => 3,
                        };
                        seen[slot] += 1;
                        if group.kind == PatternKind::Straight && group.options.len() > 1 {
                            seen[4] += 1;
                        }
                        let expected_low = match group.kind {
                            PatternKind::Straight => Some(
                                RANK_BY_VALUE[group.options[0]
                                    .iter()
                                    .map(|card| rank_value(card.rank()))
                                    .min()
                                    .expect("a straight option holds five cards")
                                    as usize],
                            ),
                            _ => None,
                        };
                        assert_eq!(
                            straight_low_rank(group),
                            expected_low,
                            "{context}: straight low rank for {group:?}"
                        );
                        for option in &group.options {
                            assert!(
                                option
                                    .windows(2)
                                    .all(|pair| card_key(pair[0]) < card_key(pair[1])),
                                "{context}: option {option:?} is not sorted and distinct"
                            );
                            assert!(
                                option.iter().all(|card| hand.contains(card)),
                                "{context}: option {option:?} names a card not held"
                            );
                            let expected_kind = match group.kind {
                                PatternKind::Pair => Some(CombinationKind::Pair),
                                PatternKind::Triple => Some(CombinationKind::Triple),
                                // A four plays only with a kicker added.
                                PatternKind::FourOfAKind => None,
                                PatternKind::Straight => Some(
                                    if option.iter().all(|card| card.suit() == option[0].suit()) {
                                        CombinationKind::StraightFlush
                                    } else {
                                        CombinationKind::Straight
                                    },
                                ),
                            };
                            assert_eq!(
                                classify_selection(option),
                                expected_kind,
                                "{context}: option {option:?} plays as the wrong kind"
                            );
                            assert_eq!(
                                PatternGroup::combination_kind(group.kind),
                                match group.kind {
                                    PatternKind::Straight => Some(CombinationKind::Straight),
                                    _ => expected_kind,
                                },
                                "{context}: pattern kind mapping for {group:?}"
                            );
                        }
                    }
                }
                if module.is_complete(&state) {
                    break;
                }
                steps += 1;
                assert!(
                    steps <= 500,
                    "variant {variant} seed {seed}: hand did not finish"
                );
                let seat = state.turn();
                let legal = module.legal_actions(&state, &cards, seat);
                let action = legal[rng.below(legal.len())].clone();
                let next = module
                    .apply(&state, &cards, seat, &action)
                    .unwrap_or_else(|error| {
                        panic!("variant {variant} seed {seed}: legal action refused: {error}")
                    });
                state = next.state;
                cards = next.cards;
            }
            assert!(steps > 0, "variant {variant} seed {seed}: no steps");
        }
    }
    let kinds = [
        "Pair",
        "Triple",
        "FourOfAKind",
        "Straight",
        "multi-option straight",
        "empty hand",
    ];
    for (kind, count) in kinds.iter().zip(seen) {
        assert!(count > 0, "{kind} never occurred across the walks");
    }
}
