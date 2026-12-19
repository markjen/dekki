//! Seeded simulations of the Big Two AI (#1564).
//!
//! - **AI vs baseline:** the AI plays against three copies of the trivial
//!   baseline, the engine's `automatic_action`: the lowest legal play, or
//!   pass. That is the same policy as the staging E2E bot
//!   (`clients/ts/src/bigtwo-bot.ts`). The AI's seat rotates every hand,
//!   and the test checks it finishes first materially more often than the
//!   25% baseline and last materially less often.
//! - **AI self-play:** all four seats are AI. Every chosen action must be
//!   one of `legal_actions`, and every hand must finish.
//! - **Seat view:** at every step of a hand, every seat's `SeatView` holds
//!   exactly that seat's own hand zone and none of another seat's cards,
//!   and its public fields match `BigTwoState::view`.
//!
//! Each hand is dealt from `DeterministicEntropy` with a fixed seed, and
//! the AI has no randomness, so a failing hand replays exactly. The seed
//! is printed on failure.

use dekki_game_bigtwo::{
    Action, BigTwo, BigTwoConfig, BigTwoState, SeatView, choose_action, sort_cards,
};
use dekki_rules_core::{DeterministicEntropy, GameModule, HandCards, Seat, Zone};

/// How many hands the AI-vs-baseline batch deals.
const HANDS: u64 = 1_000;
/// Steps after which a hand counts as stalled.
const MAX_STEPS: usize = 500;

fn seed_for(hand: u64) -> u64 {
    hand.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(0x5EED)
}

/// Plays one hand to completion. `is_ai(seat)` picks the AI for that
/// seat, otherwise the baseline. Returns the finishing order.
fn play_hand(seed: u64, is_ai: impl Fn(Seat) -> bool) -> Vec<Seat> {
    let module = BigTwo;
    let mut entropy = DeterministicEntropy::new(seed);
    let dealt = module
        .deal(&BigTwoConfig::default(), 4, &mut entropy)
        .unwrap_or_else(|error| panic!("seed {seed}: deal failed: {error}"));
    let mut state = dealt.transition.state;
    let mut cards = dealt.transition.cards;
    let mut steps = 0;
    while !module.is_complete(&state) {
        steps += 1;
        assert!(steps <= MAX_STEPS, "seed {seed}: hand stalled");
        let seat = state.turn();
        let legal = module.legal_actions(&state, &cards, seat);
        assert!(
            !legal.is_empty(),
            "seed {seed}: {seat:?} has no legal action"
        );
        let action = if is_ai(seat) {
            let chosen = choose_action(&SeatView::new(&state, &cards, seat), &legal)
                .unwrap_or_else(|| panic!("seed {seed}: AI chose nothing"));
            assert!(
                legal.contains(&chosen),
                "seed {seed}: AI chose an illegal action {chosen:?}"
            );
            chosen
        } else {
            module
                .automatic_action(&state, &cards, seat)
                .unwrap_or_else(|| panic!("seed {seed}: baseline chose nothing"))
        };
        let next = module
            .apply(&state, &cards, seat, &action)
            .unwrap_or_else(|error| panic!("seed {seed}: {action:?} refused: {error}"));
        state = next.state;
        cards = next.cards;
    }
    state.finish_order().to_vec()
}

#[test]
fn ai_beats_three_baseline_bots_over_a_seeded_batch() {
    let mut first = 0u64;
    let mut last = 0u64;
    for hand in 0..HANDS {
        let ai = Seat(u8::try_from(hand % 4).expect("seat") + 1);
        let order = play_hand(seed_for(hand), |seat| seat == ai);
        assert_eq!(order.len(), 4, "hand {hand}: incomplete finishing order");
        let position = order
            .iter()
            .position(|seat| *seat == ai)
            .expect("AI finished");
        if position == 0 {
            first += 1;
        }
        if position == 3 {
            last += 1;
        }
    }
    let first_rate = first as f64 / HANDS as f64;
    let last_rate = last as f64 / HANDS as f64;
    println!(
        "AI vs 3 baseline over {HANDS} hands: first {first} ({:.1}%), last {last} ({:.1}%)",
        first_rate * 100.0,
        last_rate * 100.0
    );
    assert!(
        first_rate >= 0.35,
        "AI finished first in only {first} of {HANDS} hands"
    );
    assert!(
        last_rate <= 0.18,
        "AI finished last in {last} of {HANDS} hands"
    );
}

#[test]
fn ai_self_play_finishes_every_hand_with_legal_moves() {
    for hand in 0..200 {
        let order = play_hand(seed_for(hand) ^ 0xA11_A11, |_| true);
        assert_eq!(order.len(), 4, "hand {hand}: incomplete finishing order");
    }
}

#[test]
fn ai_choices_replay_identically() {
    for hand in 0..20 {
        let seed = seed_for(hand);
        assert_eq!(play_hand(seed, |_| true), play_hand(seed, |_| true));
    }
}

/// Checks `SeatView::new` for every seat against the table: the hand is
/// exactly that seat's own hand zone, sorted, and holds none of another
/// seat's cards; the public fields match `BigTwoState::view`.
fn assert_seat_views(state: &BigTwoState, cards: &HandCards, seed: u64, step: usize) {
    for seat in (1..=4).map(Seat) {
        let view = SeatView::new(state, cards, seat);
        let mut own = cards.cards_in(Zone::Hand(seat));
        sort_cards(&mut own);
        assert_eq!(view.seat, seat, "seed {seed} step {step}: seat");
        assert_eq!(view.hand, own, "seed {seed} step {step}: {seat:?} hand");
        for other in (1..=4).map(Seat).filter(|other| *other != seat) {
            for card in cards.cards_in(Zone::Hand(other)) {
                assert!(
                    !view.hand.contains(&card),
                    "seed {seed} step {step}: {seat:?} sees {other:?}'s {card}"
                );
            }
        }
        let public = state.view(cards, seat);
        assert_eq!(
            view.current_play,
            state.current_play(),
            "seed {seed} step {step}"
        );
        assert_eq!(
            view.current_owner, public.current_owner,
            "seed {seed} step {step}"
        );
        assert_eq!(
            view.cards_left, public.cards_left,
            "seed {seed} step {step}"
        );
        assert_eq!(
            view.finish_order,
            state.finish_order(),
            "seed {seed} step {step}"
        );
        assert_eq!(
            view.opening_card_required, public.opening_card_required,
            "seed {seed} step {step}"
        );
        assert_eq!(
            usize::from(view.cards_left[usize::from(seat.0 - 1)]),
            view.hand.len(),
            "seed {seed} step {step}: {seat:?} cards left"
        );
    }
}

#[test]
fn seat_view_holds_only_the_seats_own_hand_and_the_public_table() {
    let module = BigTwo;
    for hand in 0..20 {
        let seed = seed_for(hand);
        let mut entropy = DeterministicEntropy::new(seed);
        let dealt = module
            .deal(&BigTwoConfig::default(), 4, &mut entropy)
            .expect("deal");
        let mut state = dealt.transition.state;
        let mut cards = dealt.transition.cards;
        assert_seat_views(&state, &cards, seed, 0);
        let mut step = 0;
        while !module.is_complete(&state) {
            step += 1;
            assert!(step <= MAX_STEPS, "seed {seed}: hand stalled");
            let seat = state.turn();
            let legal = module.legal_actions(&state, &cards, seat);
            let action =
                choose_action(&SeatView::new(&state, &cards, seat), &legal).expect("AI action");
            let next = module.apply(&state, &cards, seat, &action).expect("apply");
            state = next.state;
            cards = next.cards;
            assert_seat_views(&state, &cards, seed, step);
        }
    }
}

#[test]
fn ai_never_passes_on_a_lead() {
    // A lead has no pass in `legal_actions`; `choose_action` only ever
    // returns an element of `legal`, so it must play.
    let legal = vec![Action::Play(vec![dekki_rules_core::Card::new(
        dekki_rules_core::Rank::Three,
        dekki_rules_core::Suit::Diamonds,
    )])];
    let module = BigTwo;
    let mut entropy = DeterministicEntropy::new(7);
    let dealt = module
        .deal(&BigTwoConfig::default(), 4, &mut entropy)
        .expect("deal");
    let seat = dealt.transition.state.turn();
    let view = SeatView::new(&dealt.transition.state, &dealt.transition.cards, seat);
    assert_eq!(choose_action(&view, &legal), Some(legal[0].clone()));
}
