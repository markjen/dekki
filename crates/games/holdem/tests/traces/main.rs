//! Complete Hold'em hands with fixed deals and hand-calculated settlements.
//! Cargo discovers this target in the regular workspace test suite.

use dekki_game_holdem::{Action, Config, Event, Holdem, Outcome, State, Street};
use dekki_rules_core::{DeterministicEntropy, GameModule, Seat, Transition};

fn assert_conservation(state: &State) {
    let stacks: u64 = state.stacks.iter().sum();
    let escrow: u64 = state.contribution.iter().sum();
    assert_eq!(stacks + escrow, state.issued);
    if Holdem.is_complete(state) {
        assert_eq!(escrow, 0, "settlement must empty escrow");
        assert_eq!(state.turn, None);
    }
}

fn deal(seed: u64, button: u8, stacks: &[u64]) -> Transition<State, Event> {
    let mut entropy = DeterministicEntropy::new(seed);
    let hand = Holdem
        .deal_with_button(
            &Config::default(),
            u8::try_from(stacks.len()).unwrap(),
            Seat(button),
            stacks,
            &mut entropy,
        )
        .expect("scripted hand deals")
        .transition;
    assert_eq!(hand.state.issued, stacks.iter().sum::<u64>());
    assert_conservation(&hand.state);
    hand
}

fn play(hand: &mut Transition<State, Event>, actions: &[(u8, Action)]) {
    for &(seat, action) in actions {
        let seat = Seat(seat);
        assert_eq!(hand.state.turn, Some(seat), "taking {action:?}");
        *hand = Holdem
            .apply(&hand.state, &hand.cards, seat, &action)
            .unwrap_or_else(|error| panic!("seat {seat:?} could not take {action:?}: {error}"));
        assert_conservation(&hand.state);
    }
}

#[test]
fn four_way_shove_pays_three_different_winners() {
    use Action::{AllIn, Call};

    let mut hand = deal(2, 4, &[40, 80, 120, 120]);
    play(&mut hand, &[(3, AllIn), (4, Call), (1, Call), (2, Call)]);

    // The paired eights board gives seat 1 trips, seat 2 two pair,
    // and seat 3 the ace kicker over seat 4.
    let Some(Outcome::Showdown(showdown)) = &hand.state.outcome else {
        panic!("four all-ins should run out to showdown");
    };
    let pots = &showdown.pots;
    assert_eq!(pots.len(), 3);
    assert_eq!(pots[0].amount, 160);
    assert_eq!(pots[0].eligible, [Seat(1), Seat(2), Seat(3), Seat(4)]);
    assert_eq!(pots[0].winners, [Seat(1)]);
    assert_eq!(pots[1].amount, 120);
    assert_eq!(pots[1].eligible, [Seat(2), Seat(3), Seat(4)]);
    assert_eq!(pots[1].winners, [Seat(2)]);
    assert_eq!(pots[2].amount, 80);
    assert_eq!(pots[2].eligible, [Seat(3), Seat(4)]);
    assert_eq!(pots[2].winners, [Seat(3)]);
    assert_eq!(
        showdown.awards,
        [(Seat(1), 160), (Seat(2), 120), (Seat(3), 80)]
    );
    assert_eq!(hand.state.stacks[..4], [160, 120, 80, 0]);
}

#[test]
fn folded_blind_leaves_an_odd_chip_for_first_tied_seat_after_button() {
    use Action::{Call, Check, Fold};

    let mut hand = deal(16, 1, &[100, 100, 100]);
    play(&mut hand, &[(1, Call), (2, Fold), (3, Check)]);
    for street in [Street::Flop, Street::Turn, Street::River] {
        assert_eq!(hand.state.street, street);
        play(&mut hand, &[(3, Check), (1, Check)]);
    }

    // Both contenders play three deuces with ace-king kickers. The
    // small blind's dead chip makes the first layer 3, then the next is 2.
    let Some(Outcome::Showdown(showdown)) = &hand.state.outcome else {
        panic!("checked-down hand should reach showdown");
    };
    assert_eq!(showdown.pots.len(), 2);
    assert_eq!(showdown.pots[0].amount, 3);
    assert_eq!(showdown.pots[1].amount, 2);
    for pot in &showdown.pots {
        assert_eq!(pot.eligible, [Seat(1), Seat(3)]);
        assert_eq!(pot.winners, [Seat(3), Seat(1)]);
    }
    assert_eq!(showdown.awards, [(Seat(1), 2), (Seat(3), 3)]);
    assert_eq!(hand.state.stacks[..3], [100, 99, 101]);
}

#[test]
fn short_all_in_leaves_original_raiser_with_call_or_fold() {
    use Action::{AllIn, Call, Check, WagerTo};

    let mut hand = deal(17, 3, &[8, 100, 100]);
    play(&mut hand, &[(3, WagerTo(6)), (1, AllIn)]);
    assert!(hand.events.contains(&Event::Wagered {
        seat: Seat(1),
        amount: 7,
        street_total: 8,
        full_raise: false,
        all_in: true,
    }));
    play(&mut hand, &[(2, Call)]);
    let response = Holdem.legal_options(&hand.state, Seat(3));
    assert_eq!(response.call_amount, Some(2));
    assert!(response.fold);
    assert_eq!(response.wager, None);
    assert_eq!(response.all_in_total, None);
    play(&mut hand, &[(3, Call)]);
    for street in [Street::Flop, Street::Turn, Street::River] {
        assert_eq!(hand.state.street, street);
        play(&mut hand, &[(2, Check), (3, Check)]);
    }

    // Seat 3's ace-jack makes two pair against a pair of queens.
    let Some(Outcome::Showdown(showdown)) = &hand.state.outcome else {
        panic!("checked-down hand should reach showdown");
    };
    assert_eq!(showdown.awards, [(Seat(3), 24)]);
    assert_eq!(hand.state.stacks[..3], [0, 92, 116]);
}

#[test]
fn heads_up_button_posts_small_blind_and_acts_last_after_flop() {
    use Action::{Call, Check, Fold, WagerTo};

    let mut hand = deal(7, 2, &[100, 100]);
    assert_eq!(hand.state.street_bet[..2], [2, 1]);
    play(&mut hand, &[(2, Call), (1, Check)]);
    assert_eq!(hand.state.street, Street::Flop);
    play(&mut hand, &[(1, Check), (2, WagerTo(4)), (1, Call)]);
    assert_eq!(hand.state.street, Street::Turn);
    play(&mut hand, &[(1, Check), (2, Check)]);
    assert_eq!(hand.state.street, Street::River);
    play(&mut hand, &[(1, WagerTo(6)), (2, Fold)]);

    // The river bet was uncalled, leaving only the two blinds and flop bets.
    assert!(hand.events.contains(&Event::StreetClosed {
        street: Street::River,
        uncalled_return: Some((Seat(1), 6)),
    }));
    assert_eq!(
        hand.state.outcome,
        Some(Outcome::FoldWin {
            winner: Seat(1),
            amount: 12
        })
    );
    assert_eq!(hand.state.stacks[..2], [106, 94]);
}
