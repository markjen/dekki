//! Offered-actions oracle for the Big Two module.
//!
//! The random-walk subset oracle checks `legal_actions` and
//! `automatic_action` against an independent subset enumeration, but
//! it sorts both sides before comparing and only ever visits states
//! legal play produced — so the order a client is offered the
//! actions in, and what a restored state no legal hand could have
//! produced offers, are unpinned. This oracle pins both:
//!
//! * the exact ordered `legal_actions` list at every step of
//!   genuinely played hands under every opening rule and both
//!   endings: plays ordered by (card count, highest card in Big Two
//!   order, then the play's cards in Big Two order), each play's
//!   cards sorted ascending, no duplicates, and a pass offered
//!   exactly once, last, exactly when following a combination —
//!   never on a fresh lead; nobody but the seat to act is offered
//!   anything, and a completed hand offers nothing;
//! * the exact `automatic_action` timeout fallback over the same
//!   steps: the lowest legal play by (five-card category,
//!   combination key, cards in Big Two order), else the pass, else
//!   `None`;
//! * restored states mutated one field at a time from genuine ones
//!   into shapes no legal hand could produce — an illegal,
//!   duplicated, ownerless or mislocated current play, a fresh lead
//!   naming an owner or a passed seat, an owner who is on turn, has
//!   passed, or is not a seat, a seat to act who already passed, a
//!   non-seat turn, a hand marked done without a finishing order —
//!   offer no legal action and no fallback to any seat, so a client
//!   rendering the offered actions can never present a move the
//!   engine would refuse. Unmutated controls offer actions, so the
//!   refusals cannot pass vacuously.

use dekki_game_bigtwo::{
    Action, BigTwo, BigTwoConfig, BigTwoState, OpeningRule, beats, card_key, classify, opening_card,
};
use dekki_rules_core::{Card, DeterministicEntropy, GameModule, HandCards, Rank, Seat, Suit, Zone};
use serde_json::{Value, json};

const SEATS: [Seat; 4] = [Seat(1), Seat(2), Seat(3), Seat(4)];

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

fn card(rank: Rank, suit: Suit) -> Card {
    Card::new(rank, suit)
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

/// The offered order of a play: card count, then its highest card,
/// then its cards, all in Big Two order.
fn offer_key(cards: &[Card]) -> (usize, u8, Vec<u8>) {
    let keys: Vec<u8> = cards.iter().map(|card| card_key(*card)).collect();
    (cards.len(), keys.iter().copied().max().unwrap_or(0), keys)
}

/// Every legal action for `seat` in offered order, derived by subset
/// enumeration over the seat's hand: on a fresh lead every legal
/// combination (containing 3♦ while the opening card is required),
/// when following every same-count combination that beats the table
/// plus the pass last. Nobody but the seat to act in an unfinished
/// hand is offered anything.
fn expected_offered(state: &BigTwoState, cards: &HandCards, seat: Seat) -> Vec<Action> {
    if state.is_complete() || state.turn() != seat {
        return Vec::new();
    }
    let hand = cards.cards_in(Zone::Hand(seat));
    let current = state.current_play();
    let sizes: &[usize] = if current.is_empty() {
        &[1, 2, 3, 5]
    } else {
        &[current.len()]
    };
    let mut plays: Vec<Vec<Card>> = Vec::new();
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
                    let mut play = subset;
                    play.sort_by_key(|card| card_key(*card));
                    plays.push(play);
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
    plays.sort_by_key(|play| offer_key(play));
    let mut actions: Vec<Action> = plays.into_iter().map(Action::Play).collect();
    if !current.is_empty() {
        actions.push(Action::Pass);
    }
    actions
}

/// The timeout fallback over the offered list: the lowest legal play
/// by (five-card category, combination key, cards in Big Two order),
/// else the pass when one is offered, else `None`.
fn expected_fallback(offered: &[Action]) -> Option<Action> {
    let lowest_play = offered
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
        offered
            .iter()
            .find(|action| matches!(action, Action::Pass))
            .cloned()
    })
}

/// Coverage counters, so the oracle cannot pass on a narrow slice of
/// the state space.
#[derive(Default)]
struct Coverage {
    fresh_lead: usize,
    following: usize,
    opening_required: usize,
    pass_offered: usize,
    five_card_offered: usize,
    order_tie: usize,
    fallback_play: usize,
    fallback_pass: usize,
    completed: usize,
}

#[test]
fn offered_actions_match_oracle_in_exact_order_over_full_hands() {
    let mut coverage = Coverage::default();
    for (variant, config) in configs().iter().enumerate() {
        for seed in 0..3u64 {
            let dealt = BigTwo
                .deal(
                    config,
                    4,
                    &mut DeterministicEntropy::new(
                        seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
                            .wrapping_add(variant as u64 + 1),
                    ),
                )
                .unwrap_or_else(|error| panic!("variant {variant} seed {seed}: deal: {error}"));
            let mut state = dealt.transition.state;
            let mut cards = dealt.transition.cards;
            let mut rng = Rng(seed.wrapping_add(0x1656_6679_19E3_779D));
            let mut steps = 0;
            loop {
                for seat in SEATS.into_iter().chain([Seat(0), Seat(5)]) {
                    let offered = BigTwo.legal_actions(&state, &cards, seat);
                    let expected = expected_offered(&state, &cards, seat);
                    assert_eq!(
                        offered, expected,
                        "variant {variant} seed {seed} step {steps}: \
                         offered actions for seat {seat:?} in exact order"
                    );
                    assert_eq!(
                        BigTwo.automatic_action(&state, &cards, seat),
                        expected_fallback(&expected),
                        "variant {variant} seed {seed} step {steps}: \
                         fallback for seat {seat:?}"
                    );
                }
                if state.is_complete() {
                    coverage.completed += 1;
                    break;
                }
                let turn = state.turn();
                let offered = BigTwo.legal_actions(&state, &cards, turn);
                assert!(
                    !offered.is_empty(),
                    "variant {variant} seed {seed} step {steps}: seat to act is offered a move"
                );
                if state.current_play().is_empty() {
                    coverage.fresh_lead += 1;
                    assert!(!offered.contains(&Action::Pass), "no pass on a fresh lead");
                } else {
                    coverage.following += 1;
                    assert_eq!(
                        offered.last(),
                        Some(&Action::Pass),
                        "the pass is offered last when following"
                    );
                    assert_eq!(
                        offered
                            .iter()
                            .filter(|action| matches!(action, Action::Pass))
                            .count(),
                        1,
                        "exactly one pass is offered"
                    );
                    coverage.pass_offered += 1;
                }
                if state.opening_card_required() {
                    coverage.opening_required += 1;
                }
                if offered
                    .iter()
                    .any(|action| matches!(action, Action::Play(play) if play.len() == 5))
                {
                    coverage.five_card_offered += 1;
                }
                // An order tie — two plays of the same count sharing
                // a highest card — proves the card-list tie-break in
                // the offered order was actually exercised.
                let keys: Vec<(usize, u8, Vec<u8>)> = offered
                    .iter()
                    .filter_map(|action| match action {
                        Action::Play(play) => Some(offer_key(play)),
                        Action::Pass => None,
                    })
                    .collect();
                if keys
                    .windows(2)
                    .any(|pair| pair[0].0 == pair[1].0 && pair[0].1 == pair[1].1)
                {
                    coverage.order_tie += 1;
                }
                match BigTwo.automatic_action(&state, &cards, turn) {
                    Some(Action::Play(_)) => coverage.fallback_play += 1,
                    Some(Action::Pass) => coverage.fallback_pass += 1,
                    None => panic!("the seat to act always has a fallback"),
                }
                // Three policies across seeds: random legal, first
                // offered, and the timeout fallback itself.
                let action = match seed % 3 {
                    0 => offered[rng.below(offered.len())].clone(),
                    1 => offered[0].clone(),
                    _ => BigTwo
                        .automatic_action(&state, &cards, turn)
                        .expect("fallback for the seat to act"),
                };
                let next = BigTwo
                    .apply(&state, &cards, turn, &action)
                    .unwrap_or_else(|error| {
                        panic!("variant {variant} seed {seed}: offered action refused: {error}")
                    });
                state = next.state;
                cards = next.cards;
                steps += 1;
                assert!(steps <= 500, "hand did not finish");
            }
            assert!(steps > 0, "variant {variant} seed {seed}: no steps");
        }
    }
    assert!(coverage.fresh_lead > 0, "fresh leads exercised");
    assert!(coverage.following > 0, "following exercised");
    assert!(
        coverage.opening_required > 0,
        "opening requirement exercised"
    );
    assert!(coverage.pass_offered > 0, "pass offered");
    assert!(coverage.five_card_offered > 0, "five-card plays offered");
    assert!(coverage.order_tie > 0, "offered-order ties exercised");
    assert!(coverage.fallback_play > 0, "fallback plays exercised");
    assert!(coverage.fallback_pass > 0, "fallback passes exercised");
    assert!(coverage.completed > 0, "completed hands exercised");
}

/// A genuine state with one field mutated through its serialized
/// form, as a restored payload could carry it.
fn mutated(state: &BigTwoState, mutate: impl FnOnce(&mut Value)) -> BigTwoState {
    let mut payload = serde_json::to_value(state).expect("state value");
    mutate(&mut payload);
    serde_json::from_value(payload).expect("mutated state decodes")
}

/// No seat — real or not — is offered an action or a fallback.
fn assert_offers_nothing(state: &BigTwoState, cards: &HandCards, label: &str) {
    for seat in SEATS.into_iter().chain([Seat(0), Seat(5), Seat(255)]) {
        assert_eq!(
            BigTwo.legal_actions(state, cards, seat),
            Vec::<Action>::new(),
            "{label}: seat {seat:?} is offered nothing"
        );
        assert_eq!(
            BigTwo.automatic_action(state, cards, seat),
            None,
            "{label}: seat {seat:?} has no fallback"
        );
    }
}

#[test]
fn restored_states_no_legal_hand_could_produce_offer_nothing() {
    let config = BigTwoConfig::default();
    let dealt = BigTwo
        .deal(&config, 4, &mut DeterministicEntropy::new(42))
        .expect("deal");
    let opening = dealt.transition.state;
    let opening_cards = dealt.transition.cards;
    let opener = opening.turn();
    // Control: the genuine opening offers the opener a move.
    assert!(
        !BigTwo
            .legal_actions(&opening, &opening_cards, opener)
            .is_empty(),
        "control: genuine opening offers actions"
    );

    // Fresh-lead mutations: the table is clear, so naming an owner or
    // a passed seat, or recording a finisher before any card is
    // played, breaks the lead-reset invariant.
    let other = SEATS
        .into_iter()
        .find(|seat| *seat != opener)
        .expect("another seat");
    for (label, state) in [
        (
            "fresh lead naming an owner",
            mutated(&opening, |payload| {
                payload["current_owner"] = json!(other.0);
            }),
        ),
        (
            "fresh lead with a passed seat",
            mutated(&opening, |payload| {
                payload["passed"][usize::from(other.0 - 1)] = json!(true);
            }),
        ),
        (
            "finisher before any card is played",
            mutated(&opening, |payload| {
                payload["finish_order"] = json!([other.0]);
            }),
        ),
        (
            "current play no card zone holds",
            mutated(&opening, |payload| {
                payload["current_play"] =
                    json!([serde_json::to_value(card(Rank::Two, Suit::Spades)).expect("card")]);
                payload["current_owner"] = json!(other.0);
                payload["opening_done"] = json!(true);
            }),
        ),
        (
            "non-seat turn",
            mutated(&opening, |payload| {
                payload["turn"] = json!(0);
            }),
        ),
        (
            "turn past the last seat",
            mutated(&opening, |payload| {
                payload["turn"] = json!(5);
            }),
        ),
        (
            "done without a finishing order",
            mutated(&opening, |payload| {
                payload["phase"] = json!("Done");
            }),
        ),
    ] {
        assert_offers_nothing(&state, &opening_cards, label);
    }

    // Occupied-table mutations, from the state after the opening
    // play: the combination on the table must be one a legal play
    // could have left there, owned by an active seat who is not on
    // turn and has not passed on it.
    let first = BigTwo.legal_actions(&opening, &opening_cards, opener)[0].clone();
    let played = BigTwo
        .apply(&opening, &opening_cards, opener, &first)
        .expect("opening play applies");
    let occupied = played.state;
    let occupied_cards = played.cards;
    let turn = occupied.turn();
    assert_eq!(occupied.current_owner(), Some(opener));
    assert!(
        !BigTwo
            .legal_actions(&occupied, &occupied_cards, turn)
            .is_empty(),
        "control: genuine occupied table offers actions"
    );
    let card_value = |card: Card| serde_json::to_value(card).expect("card value");
    for (label, state) in [
        (
            "ownerless current play",
            mutated(&occupied, |payload| {
                payload["current_owner"] = Value::Null;
            }),
        ),
        (
            "owner is the seat to act",
            mutated(&occupied, |payload| {
                payload["current_owner"] = json!(turn.0);
            }),
        ),
        (
            "owner is not a seat",
            mutated(&occupied, |payload| {
                payload["current_owner"] = json!(9);
            }),
        ),
        (
            "owner passed on their own play",
            mutated(&occupied, |payload| {
                payload["passed"][usize::from(opener.0 - 1)] = json!(true);
            }),
        ),
        (
            "seat to act already passed",
            mutated(&occupied, |payload| {
                payload["passed"][usize::from(turn.0 - 1)] = json!(true);
            }),
        ),
        (
            "duplicated current play",
            mutated(&occupied, |payload| {
                let three = card_value(card(Rank::Three, Suit::Diamonds));
                payload["current_play"] = json!([three.clone(), three]);
            }),
        ),
        (
            "four-card current play",
            mutated(&occupied, |payload| {
                payload["current_play"] = json!([
                    card_value(card(Rank::Three, Suit::Diamonds)),
                    card_value(card(Rank::Three, Suit::Clubs)),
                    card_value(card(Rank::Three, Suit::Hearts)),
                    card_value(card(Rank::Three, Suit::Spades)),
                ]);
            }),
        ),
        (
            "mismatched pair on the table",
            mutated(&occupied, |payload| {
                payload["current_play"] = json!([
                    card_value(card(Rank::Three, Suit::Diamonds)),
                    card_value(card(Rank::Four, Suit::Diamonds)),
                ]);
            }),
        ),
        (
            "done mid-hand",
            mutated(&occupied, |payload| {
                payload["phase"] = json!("Done");
            }),
        ),
    ] {
        assert_offers_nothing(&state, &occupied_cards, label);
    }

    // A genuinely completed hand offers nothing, and marking it
    // still in play does not resurrect it: the full finishing order
    // cannot match the seats still holding cards.
    let mut state = opening;
    let mut cards = opening_cards;
    while !state.is_complete() {
        let seat = state.turn();
        let action = BigTwo
            .automatic_action(&state, &cards, seat)
            .expect("fallback while playing");
        let next = BigTwo
            .apply(&state, &cards, seat, &action)
            .expect("fallback applies");
        state = next.state;
        cards = next.cards;
    }
    assert_offers_nothing(&state, &cards, "completed hand");
    let resurrected = mutated(&state, |payload| {
        payload["phase"] = json!("Playing");
    });
    assert_offers_nothing(&resurrected, &cards, "completed hand marked in play");
}
