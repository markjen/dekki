//! Apply transition oracle for the Big Two hand engine.
//!
//! The random walks check the `spec/BigTwo.tla` invariants after every
//! step and that the event stream matches the action and the resulting
//! state, and the error oracle (#974) pins which refusal wins when
//! several apply — but nothing independently predicted the successor
//! of a legal action: the exact next turn, current play and owner,
//! pass lockouts, finish order, phase, opening-card requirement, card
//! zones, and event sequence. This oracle derives that successor
//! directly from `docs/rules/big-two.md`:
//!
//! * a play moves the previous table combination to the discard and
//!   the played cards to the table, records a finish when the seat
//!   empties its hand, and then either ends the hand (stop-on-first-
//!   out ranking the rest by fewest cards left, ties by lower seat;
//!   the standard ending appending the last active seat), resets the
//!   lead when every other active seat already passed, or advances
//!   the turn clockwise to the next active seat that has not passed;
//! * a pass records the lockout and either resets the lead — to the
//!   combination's owner, or to the next active seat clockwise when
//!   the owner went out on that combination — or advances the turn
//!   the same way;
//! * the opening play clears the 3♦ requirement, a hand that ends
//!   clears the table and every lockout, and a refusal-free successor
//!   never disturbs the state and cards it was applied to.
//!
//! Hands are genuinely dealt under every opening rule and both
//! endings and played to completion with three action policies
//! (random legal, first legal, pass-preferring). At every step
//! the chosen action and a play submitted in reverse card order
//! are applied to clones and checked against the oracle, and
//! every third step a sample of the other legal actions is
//! branch-checked the same way, so branches the main line does
//! not take are still predicted exactly. Counters assert every
//! successor branch was exercised.

use dekki_game_bigtwo::{
    Action, BigTwo, BigTwoConfig, BigTwoState, CombinationKind, Event, OpeningRule, SEATS,
    rank_value, sort_cards,
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, HandCards, Seat, Zone};

const SEAT_LIST: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

/// SplitMix64: picks actions deterministically; deals use
/// [`DeterministicEntropy`].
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

fn seat_index(seat: Seat) -> usize {
    usize::from(seat.0 - 1)
}

fn sorted(mut cards: Vec<Card>) -> Vec<Card> {
    sort_cards(&mut cards);
    cards
}

/// The combination kind from the rules table alone: size, then for
/// five cards the straight/flush/full-house/four shape. A straight is
/// five distinct consecutive ranks with no 2 (rank value 12), so
/// J-Q-K-A-2 is not one.
fn oracle_kind(cards: &[Card]) -> CombinationKind {
    match cards.len() {
        1 => CombinationKind::Single,
        2 => CombinationKind::Pair,
        3 => CombinationKind::Triple,
        5 => {
            let flush = cards.iter().all(|card| card.suit() == cards[0].suit());
            let mut values: Vec<u8> = cards.iter().map(|card| rank_value(card.rank())).collect();
            values.sort_unstable();
            values.dedup();
            // The 2 is rank value 12 and cannot appear in a straight.
            let straight = values.len() == 5 && values[4] - values[0] == 4 && values[4] < 12;
            let mut counts: Vec<usize> = Vec::new();
            for value in &values {
                counts.push(
                    cards
                        .iter()
                        .filter(|card| rank_value(card.rank()) == *value)
                        .count(),
                );
            }
            counts.sort_unstable();
            match (straight, flush, counts.as_slice()) {
                (true, true, _) => CombinationKind::StraightFlush,
                (true, false, _) => CombinationKind::Straight,
                (false, true, _) => CombinationKind::Flush,
                (_, _, [2, 3]) => CombinationKind::FullHouse,
                (_, _, [1, 4]) => CombinationKind::FourOfAKind,
                _ => panic!("legal five-card play has a kind: {cards:?}"),
            }
        }
        other => panic!("legal play has 1, 2, 3 or 5 cards, got {other}"),
    }
}

/// Which successor branch a prediction took, for coverage counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Branch {
    PlayAdvances,
    PlayResetsLead,
    PlayEndsHand,
    PassAdvances,
    PassResetsLead,
}

/// The oracle's copy of a hand in progress, in rules terms only.
#[derive(Clone)]
struct Model {
    hands: [Vec<Card>; 4],
    trick: Vec<Card>,
    discard: Vec<Card>,
    turn: Seat,
    current: Option<(Seat, Vec<Card>)>,
    passed: [bool; 4],
    finish_order: Vec<Seat>,
    done: bool,
    opening_required: bool,
    stop_on_first_out: bool,
}

impl Model {
    fn from_dealt(state: &BigTwoState, cards: &HandCards) -> Self {
        Self {
            hands: std::array::from_fn(|index| {
                sorted(cards.cards_in(Zone::Hand(SEAT_LIST[index])))
            }),
            trick: sorted(cards.cards_in(Zone::Trick)),
            discard: sorted(cards.cards_in(Zone::Discard)),
            turn: state.turn(),
            current: state
                .current_owner()
                .map(|owner| (owner, state.current_play().to_vec())),
            passed: std::array::from_fn(|index| state.has_passed(SEAT_LIST[index])),
            finish_order: state.finish_order().to_vec(),
            done: state.is_complete(),
            opening_required: state.opening_card_required(),
            stop_on_first_out: state.stop_on_first_out(),
        }
    }

    fn active(&self) -> [bool; 4] {
        std::array::from_fn(|index| !self.hands[index].is_empty())
    }

    fn cards_left(&self) -> [u8; 4] {
        std::array::from_fn(|index| u8::try_from(self.hands[index].len()).expect("hand fits"))
    }

    /// The next seat clockwise from `from` among `eligible`.
    fn next_clockwise(from: Seat, eligible: [bool; 4]) -> Seat {
        (1..=4)
            .map(|step| SEAT_LIST[(seat_index(from) + step) % 4])
            .find(|seat| eligible[seat_index(*seat)])
            .expect("an eligible seat exists")
    }

    /// Predict the successor of a legal `action` by `seat`, with the
    /// exact event sequence and the branch taken. Also reports
    /// whether a lead reset handed the lead past a seat that went
    /// out, which the rules call out separately.
    fn successor(&self, seat: Seat, action: &Action) -> (Self, Vec<Event>, Branch, bool) {
        let mut next = self.clone();
        match action {
            Action::Play(play) => {
                let played = sorted(play.clone());
                next.discard.append(&mut next.trick);
                next.hands[seat_index(seat)].retain(|card| !played.contains(card));
                next.trick = played.clone();
                next.opening_required = false;
                let mut events = vec![Event::Played {
                    seat,
                    cards: played.clone(),
                    kind: oracle_kind(&played),
                }];
                let active = next.active();
                let went_out = !active[seat_index(seat)];
                if went_out {
                    next.finish_order.push(seat);
                    events.push(Event::Finished {
                        seat,
                        position: u8::try_from(next.finish_order.len()).expect("position fits"),
                    });
                }
                let active_count = active.iter().filter(|seat| **seat).count();
                let hand_ends = if next.stop_on_first_out {
                    went_out
                } else {
                    active_count <= 1
                };
                if hand_ends {
                    if next.stop_on_first_out {
                        let mut remaining: Vec<Seat> = SEAT_LIST
                            .iter()
                            .copied()
                            .filter(|other| active[seat_index(*other)])
                            .collect();
                        remaining
                            .sort_by_key(|other| (next.hands[seat_index(*other)].len(), other.0));
                        next.finish_order.extend(remaining);
                    } else if let Some(last) = SEAT_LIST
                        .iter()
                        .copied()
                        .find(|other| active[seat_index(*other)])
                    {
                        next.finish_order.push(last);
                    }
                    next.discard.append(&mut next.trick);
                    next.current = None;
                    next.passed = [false; 4];
                    next.done = true;
                    events.push(Event::HandComplete {
                        finish_order: next.finish_order.clone(),
                        cards_left: next.cards_left(),
                    });
                    (next, events, Branch::PlayEndsHand, false)
                } else {
                    // Lockouts of seats that have finished clear with
                    // the play; the rest hold for the round.
                    for (index, passed) in next.passed.iter_mut().enumerate() {
                        *passed = *passed && active[index];
                    }
                    let eligible: [bool; 4] = std::array::from_fn(|index| {
                        active[index] && SEAT_LIST[index] != seat && !next.passed[index]
                    });
                    if eligible.contains(&true) {
                        next.current = Some((seat, played));
                        next.turn = Self::next_clockwise(seat, eligible);
                        (next, events, Branch::PlayAdvances, false)
                    } else {
                        next.discard.append(&mut next.trick);
                        let leader = if active[seat_index(seat)] {
                            seat
                        } else {
                            Self::next_clockwise(seat, active)
                        };
                        next.current = None;
                        next.passed = [false; 4];
                        next.turn = leader;
                        events.push(Event::LeadReset { leader });
                        (next, events, Branch::PlayResetsLead, went_out)
                    }
                }
            }
            Action::Pass => {
                let (owner, _) = self.current.clone().expect("pass follows a play");
                next.passed[seat_index(seat)] = true;
                let active = next.active();
                let eligible: [bool; 4] = std::array::from_fn(|index| {
                    active[index] && SEAT_LIST[index] != owner && !next.passed[index]
                });
                let mut events = vec![Event::Passed { seat }];
                if eligible.contains(&true) {
                    next.turn = Self::next_clockwise(seat, eligible);
                    (next, events, Branch::PassAdvances, false)
                } else {
                    next.discard.append(&mut next.trick);
                    let owner_out = !active[seat_index(owner)];
                    let leader = if owner_out {
                        Self::next_clockwise(owner, active)
                    } else {
                        owner
                    };
                    next.current = None;
                    next.passed = [false; 4];
                    next.turn = leader;
                    events.push(Event::LeadReset { leader });
                    (next, events, Branch::PassResetsLead, owner_out)
                }
            }
        }
    }
}

/// Assert a transition lands exactly where the model says: every
/// public state projection, every card's zone, and the events.
fn assert_matches(
    model: &Model,
    state: &BigTwoState,
    cards: &HandCards,
    events: &[Event],
    expected_events: &[Event],
    context: &str,
) {
    assert_eq!(state.turn(), model.turn, "{context}: turn");
    assert_eq!(
        state.current_owner(),
        model.current.as_ref().map(|(owner, _)| *owner),
        "{context}: current owner"
    );
    assert_eq!(
        state.current_play(),
        model
            .current
            .as_ref()
            .map_or(&[][..], |(_, play)| play.as_slice()),
        "{context}: current play"
    );
    for seat in SEAT_LIST {
        assert_eq!(
            state.has_passed(seat),
            model.passed[seat_index(seat)],
            "{context}: passed {seat:?}"
        );
        assert_eq!(
            sorted(cards.cards_in(Zone::Hand(seat))),
            model.hands[seat_index(seat)],
            "{context}: hand {seat:?}"
        );
    }
    assert_eq!(
        state.finish_order(),
        model.finish_order.as_slice(),
        "{context}: finish order"
    );
    assert_eq!(state.is_complete(), model.done, "{context}: complete");
    assert_eq!(
        state.opening_card_required(),
        model.opening_required,
        "{context}: opening card required"
    );
    assert_eq!(
        sorted(cards.cards_in(Zone::Trick)),
        sorted(model.trick.clone()),
        "{context}: trick"
    );
    assert_eq!(
        sorted(cards.cards_in(Zone::Discard)),
        sorted(model.discard.clone()),
        "{context}: discard"
    );
    assert!(
        cards.cards_in(Zone::Stock).is_empty(),
        "{context}: stock empty"
    );
    for card in Card::standard_deck() {
        let expected = if model.trick.contains(&card) {
            Zone::Trick
        } else if model.discard.contains(&card) {
            Zone::Discard
        } else {
            let seat = SEAT_LIST
                .iter()
                .copied()
                .find(|seat| model.hands[seat_index(*seat)].contains(&card))
                .expect("every card is somewhere in the model");
            Zone::Hand(seat)
        };
        assert_eq!(
            cards.zone_of(card),
            Some(expected),
            "{context}: zone {card}"
        );
    }
    assert_eq!(events, expected_events, "{context}: events");
}

#[derive(Default)]
struct Counters {
    play_advances: usize,
    play_resets: usize,
    play_ends_standard: usize,
    play_ends_stop_first: usize,
    pass_advances: usize,
    pass_resets: usize,
    reset_past_went_out: usize,
    went_out_continues: usize,
    opening_plays: usize,
    fresh_lead_plays: usize,
    beat_plays: usize,
    reversed_plays: usize,
    branches_checked: usize,
}

impl Counters {
    fn record(
        &mut self,
        model: &Model,
        action: &Action,
        branch: Branch,
        reset_past_went_out: bool,
        reversed: bool,
    ) {
        self.branches_checked += 1;
        match branch {
            Branch::PlayAdvances => self.play_advances += 1,
            Branch::PlayResetsLead => self.play_resets += 1,
            Branch::PlayEndsHand => {
                if model.stop_on_first_out {
                    self.play_ends_stop_first += 1;
                } else {
                    self.play_ends_standard += 1;
                }
            }
            Branch::PassAdvances => self.pass_advances += 1,
            Branch::PassResetsLead => self.pass_resets += 1,
        }
        if reset_past_went_out {
            self.reset_past_went_out += 1;
        }
        if reversed {
            self.reversed_plays += 1;
        }
        if let Action::Play(_) = action {
            if model.opening_required {
                self.opening_plays += 1;
            }
            if model.current.is_none() {
                self.fresh_lead_plays += 1;
            } else {
                self.beat_plays += 1;
            }
        }
    }
}

/// One position to branch-check legal actions from.
struct Position<'a> {
    model: &'a Model,
    state: &'a BigTwoState,
    cards: &'a HandCards,
    seat: Seat,
    context: &'a str,
}

/// Apply one legal action to clones, check the successor against the
/// oracle, and confirm the inputs were not disturbed.
fn check_branch(
    module: &BigTwo,
    position: &Position<'_>,
    action: &Action,
    reversed: bool,
    counters: &mut Counters,
) {
    let Position {
        model,
        state,
        cards,
        seat,
        context,
    } = *position;
    let (expected, events, branch, reset_past_went_out) = model.successor(seat, action);
    let state_before = state.clone();
    let cards_before = cards.clone();
    let transition = module
        .apply(state, cards, seat, action)
        .unwrap_or_else(|error| panic!("{context}: legal action refused: {error}"));
    assert_eq!(*state, state_before, "{context}: input state disturbed");
    assert_eq!(*cards, cards_before, "{context}: input cards disturbed");
    assert_matches(
        &expected,
        &transition.state,
        &transition.cards,
        &transition.events,
        &events,
        context,
    );
    if branch != Branch::PlayEndsHand
        && matches!(action, Action::Play(_))
        && expected.finish_order.len() > model.finish_order.len()
    {
        counters.went_out_continues += 1;
    }
    counters.record(model, action, branch, reset_past_went_out, reversed);
}

#[test]
fn apply_successors_match_rules_oracle_across_configs_and_policies() {
    let module = BigTwo;
    let mut counters = Counters::default();
    let openings = [
        OpeningRule::ThreeOfDiamonds,
        OpeningRule::PreviousWinnerLeads(Seat(2)),
    ];
    for opening in openings {
        for three_diamonds_every_hand in [false, true] {
            for stop_on_first_out in [false, true] {
                let config = BigTwoConfig {
                    opening,
                    three_diamonds_every_hand,
                    stop_on_first_out,
                };
                for seed in 0..3u64 {
                    let context = format!(
                        "opening {opening:?} every-hand {three_diamonds_every_hand} \
                         stop-first {stop_on_first_out} seed {seed}"
                    );
                    let mut entropy = DeterministicEntropy::new(seed * 31 + 7);
                    let dealt = module
                        .deal(&config, SEATS, &mut entropy)
                        .expect("deal succeeds");
                    let mut state = dealt.transition.state;
                    let mut cards = dealt.transition.cards;
                    let mut model = Model::from_dealt(&state, &cards);
                    let mut rng = Rng(seed ^ 0xB167_0000);
                    let policy = seed % 3;
                    let mut steps = 0usize;
                    while !state.is_complete() {
                        steps += 1;
                        assert!(steps <= 400, "{context}: hand terminates");
                        let seat = state.turn();
                        let legal = module.legal_actions(&state, &cards, seat);
                        assert!(!legal.is_empty(), "{context}: seat to act has actions");
                        // Branch-check a sample of the legal actions
                        // the main line may not take, every third step;
                        // the main line itself is checked every step.
                        let mut sample: Vec<usize> = vec![0, legal.len() / 2, legal.len() - 1];
                        sample.sort_unstable();
                        sample.dedup();
                        for index in if steps % 3 == 1 { sample } else { Vec::new() } {
                            check_branch(
                                &module,
                                &Position {
                                    model: &model,
                                    state: &state,
                                    cards: &cards,
                                    seat,
                                    context: &context,
                                },
                                &legal[index],
                                false,
                                &mut counters,
                            );
                        }
                        // A play submitted in reverse card order
                        // lands exactly as its sorted form.
                        if let Some(Action::Play(play)) = legal
                            .iter()
                            .find(|action| matches!(action, Action::Play(_)))
                        {
                            let mut reversed = play.clone();
                            reversed.reverse();
                            check_branch(
                                &module,
                                &Position {
                                    model: &model,
                                    state: &state,
                                    cards: &cards,
                                    seat,
                                    context: &context,
                                },
                                &Action::Play(reversed),
                                true,
                                &mut counters,
                            );
                        }
                        let action = match policy {
                            0 => legal[rng.below(legal.len())].clone(),
                            1 => legal[0].clone(),
                            _ => legal
                                .iter()
                                .find(|action| matches!(action, Action::Pass))
                                .cloned()
                                .unwrap_or_else(|| legal[0].clone()),
                        };
                        let (expected, events, _, _) = model.successor(seat, &action);
                        let transition = module
                            .apply(&state, &cards, seat, &action)
                            .expect("chosen legal action applies");
                        assert_matches(
                            &expected,
                            &transition.state,
                            &transition.cards,
                            &transition.events,
                            &events,
                            &context,
                        );
                        state = transition.state;
                        cards = transition.cards;
                        model = expected;
                    }
                    assert_eq!(model.finish_order.len(), 4, "{context}: full order");
                }
            }
        }
    }
    // Every successor branch the rules name was predicted and checked.
    assert!(counters.branches_checked > 500, "{counters:?}");
    assert!(counters.play_advances > 0, "{counters:?}");
    assert!(counters.play_resets > 0, "{counters:?}");
    assert!(counters.play_ends_standard > 0, "{counters:?}");
    assert!(counters.play_ends_stop_first > 0, "{counters:?}");
    assert!(counters.pass_advances > 0, "{counters:?}");
    assert!(counters.pass_resets > 0, "{counters:?}");
    assert!(counters.reset_past_went_out > 0, "{counters:?}");
    assert!(counters.went_out_continues > 0, "{counters:?}");
    assert!(counters.opening_plays > 0, "{counters:?}");
    assert!(counters.fresh_lead_plays > 0, "{counters:?}");
    assert!(counters.beat_plays > 0, "{counters:?}");
    assert!(counters.reversed_plays > 0, "{counters:?}");
}

impl std::fmt::Debug for Counters {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "branches {} play-adv {} play-reset {} end-std {} end-stop {} \
             pass-adv {} pass-reset {} reset-past-out {} out-continues {} \
             opening {} fresh {} beat {} reversed {}",
            self.branches_checked,
            self.play_advances,
            self.play_resets,
            self.play_ends_standard,
            self.play_ends_stop_first,
            self.pass_advances,
            self.pass_resets,
            self.reset_past_went_out,
            self.went_out_continues,
            self.opening_plays,
            self.fresh_lead_plays,
            self.beat_plays,
            self.reversed_plays,
        )
    }
}
