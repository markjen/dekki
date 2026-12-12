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

#[test]
fn two_short_all_ins_cumulatively_reopen_betting_for_original_raiser() {
    use Action::{AllIn, Call, Fold, WagerTo};

    // Button seat 4; seat 1 posts the 1 small blind, seat 2 the 2 big
    // blind. Seat 3 raises to 6 (a full raise of 4). Seat 4 is all-in
    // for 8 and seat 1 all-in for 10: each is individually a short
    // all-in raise of 2, so neither changes the last full raise size.
    let mut hand = deal(0, 4, &[10, 100, 100, 8]);
    play(&mut hand, &[(3, WagerTo(6)), (4, AllIn)]);
    assert!(hand.events.contains(&Event::Wagered {
        seat: Seat(4),
        amount: 8,
        street_total: 8,
        full_raise: false,
        all_in: true,
    }));
    play(&mut hand, &[(1, AllIn)]);
    assert!(hand.events.contains(&Event::Wagered {
        seat: Seat(1),
        amount: 9,
        street_total: 10,
        full_raise: false,
        all_in: true,
    }));
    assert_eq!(hand.state.last_full_raise, 4);
    play(&mut hand, &[(2, Call)]);

    // Together the two short all-ins have raised the bet by 4 since
    // seat 3 last acted — a full raise's worth — so betting reopens
    // for seat 3, unlike the single short all-in trace above. The
    // minimum re-raise is sized from the current bet: 10 + 4 = 14.
    let response = Holdem.legal_options(&hand.state, Seat(3));
    assert_eq!(response.call_amount, Some(4));
    assert!(response.fold);
    assert_eq!(response.wager, Some((14, 100)));
    assert_eq!(response.all_in_total, Some(100));
    play(&mut hand, &[(3, WagerTo(14)), (2, Fold)]);

    // Seat 2's called 10 stays in as dead money; seat 3's extra 4 was
    // never called and returns. Final contributions are therefore
    // 10 / 10 (folded) / 10 / 8, slicing into a 32 main pot
    // (8 x 4, seats 1, 3 and 4 eligible) and a 6 side pot
    // (2 x 3, seats 1 and 3 eligible). The board
    // 2c 8c 9c Qc Ah gives seat 4 (Jc) the jack-high flush and
    // seat 3 (Tc) the ten-high flush, ahead of seat 1's pair of
    // nines, so seat 4 takes the main pot and seat 3 the side pot.
    assert!(hand.events.contains(&Event::StreetClosed {
        street: Street::Preflop,
        uncalled_return: Some((Seat(3), 4)),
    }));
    let Some(Outcome::Showdown(showdown)) = &hand.state.outcome else {
        panic!("all-in runout should reach showdown");
    };
    assert_eq!(showdown.pots.len(), 2);
    assert_eq!(showdown.pots[0].amount, 32);
    assert_eq!(showdown.pots[0].eligible, [Seat(1), Seat(3), Seat(4)]);
    assert_eq!(showdown.pots[0].winners, [Seat(4)]);
    assert_eq!(showdown.pots[1].amount, 6);
    assert_eq!(showdown.pots[1].eligible, [Seat(1), Seat(3)]);
    assert_eq!(showdown.pots[1].winners, [Seat(3)]);
    assert_eq!(showdown.awards, [(Seat(3), 6), (Seat(4), 32)]);
    assert_eq!(hand.state.stacks[..4], [0, 90, 96, 32]);
}

#[test]
fn short_all_in_call_for_less_leaves_deep_players_betting_a_side_pot() {
    use Action::{AllIn, Call, Check, WagerTo};

    // Button seat 1 raises to 20. Seat 2, the small blind, has only
    // 15 total, so its all-in is a call for less: it neither raises
    // the current bet nor reopens anything, and seat 3 still owes the
    // full 18 to call. Unlike the short all-in raises above, seat 2
    // can win only the layer it matched.
    let mut hand = deal(3, 1, &[100, 15, 100]);
    play(&mut hand, &[(1, WagerTo(20)), (2, AllIn)]);
    assert!(hand.events.contains(&Event::Called {
        seat: Seat(2),
        amount: 14,
        street_total: 15,
        all_in: true,
    }));
    assert_eq!(hand.state.current_bet, 20);
    let response = Holdem.legal_options(&hand.state, Seat(3));
    assert_eq!(response.call_amount, Some(18));
    play(&mut hand, &[(3, Call)]);

    // Seat 2 is all-in and skipped; the deep players keep betting
    // into a side pot seat 2 cannot win. Contributions finish at
    // 30 / 15 / 30, slicing into a 45 main pot (15 x 3, everyone
    // eligible) and a 30 side pot (15 x 2, seats 1 and 3 eligible).
    assert_eq!(hand.state.street, Street::Flop);
    play(&mut hand, &[(3, WagerTo(10)), (1, Call)]);
    for street in [Street::Turn, Street::River] {
        assert_eq!(hand.state.street, street);
        play(&mut hand, &[(3, Check), (1, Check)]);
    }

    // Board Qc 2h 4h Kh 7s: seat 2 (2d Ks) makes kings and deuces
    // for the main pot; seat 3 (4d Ts) has a pair of fours, ahead of
    // seat 1's king high, for the side pot.
    let Some(Outcome::Showdown(showdown)) = &hand.state.outcome else {
        panic!("side-pot hand should reach showdown");
    };
    assert_eq!(showdown.pots.len(), 2);
    assert_eq!(showdown.pots[0].amount, 45);
    assert_eq!(showdown.pots[0].eligible, [Seat(1), Seat(2), Seat(3)]);
    assert_eq!(showdown.pots[0].winners, [Seat(2)]);
    assert_eq!(showdown.pots[1].amount, 30);
    assert_eq!(showdown.pots[1].eligible, [Seat(1), Seat(3)]);
    assert_eq!(showdown.pots[1].winners, [Seat(3)]);
    assert_eq!(showdown.awards, [(Seat(2), 45), (Seat(3), 30)]);
    assert_eq!(hand.state.stacks[..3], [70, 45, 100]);
}
