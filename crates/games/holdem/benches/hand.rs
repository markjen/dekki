//! Criterion throughput benchmarks for `dekki-game-holdem`: full-hand play
//! and settlement.
//!
//! Full hands are played with a deterministic policy (check/call mostly,
//! sometimes raise to the minimum or go all-in) over pre-generated seeds,
//! so measurements are reproducible across runs. Settlement benches the
//! pure pot decomposition + payout path over random contribution vectors.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use dekki_game_holdem::pots::{self, Pot};
use dekki_game_holdem::{Action, Config, Holdem, State};
use dekki_holdem_eval::{Card as EvalCard, HandRank, evaluate_7};
use dekki_rules_core::{DeterministicEntropy, GameModule, HandCards, Seat};

/// Play one hand to completion with the deterministic policy from the
/// module tests: check 40%, raise 15%, all-in 5%, fold 15% when facing a
/// bet, otherwise call.
fn play_one_hand(seed: u64, seats: u8, stacks: &[u64], button: Seat) -> State {
    let config = Config {
        small_blind: 1,
        big_blind: 2,
        starting_stack: 100,
    };
    let mut entropy = DeterministicEntropy::new(seed);
    let dealt = Holdem
        .deal_with_button(&config, seats, button, stacks, &mut entropy)
        .expect("deal");
    let mut state = dealt.transition.state;
    let mut cards = dealt.transition.cards;
    let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut next_rand = move || {
        rng = rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        rng
    };
    for _ in 0..500 {
        if Holdem.is_complete(&state) {
            break;
        }
        let seat = state.turn.expect("live hand has a turn");
        let options = Holdem.legal_options(&state, seat);
        let roll = next_rand() % 100;
        let action = if options.check && roll < 40 {
            Action::Check
        } else if let Some((min_target, max_target)) = options.wager
            && roll < 55
        {
            let span = max_target - min_target;
            let extra = if span == 0 {
                0
            } else {
                next_rand() % (span + 1)
            };
            Action::WagerTo(min_target + extra)
        } else if options.all_in_total.is_some() && roll < 60 {
            Action::AllIn
        } else if options.fold && roll >= 85 {
            Action::Fold
        } else if options.call_amount.is_some() {
            Action::Call
        } else if options.fold {
            Action::Fold
        } else if options.check {
            Action::Check
        } else {
            panic!("turn seat has no legal action");
        };
        let transition = Holdem
            .apply(&state, &cards, seat, &action)
            .expect("legal action applies");
        state = transition.state;
        cards = transition.cards;
    }
    state
}

fn bench_full_hand(c: &mut Criterion) {
    const HANDS: usize = 200;
    // Pre-generated hand setups: 2..=6 seats, stacks 10..=200.
    let mut setups: Vec<(u8, Vec<u64>, Seat)> = Vec::with_capacity(HANDS);
    let mut rng: u64 = 0x5EED_CAFE_1234_5678;
    let mut next_rand = || {
        rng = rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        rng
    };
    for _ in 0..HANDS {
        let seats = 2 + (next_rand() % 5) as u8;
        let stacks: Vec<u64> = (0..seats).map(|_| 10 + (next_rand() % 191)).collect();
        let button = Seat(1 + (next_rand() % u64::from(seats)) as u8);
        setups.push((seats, stacks, button));
    }

    let mut group = c.benchmark_group("holdem_hand");
    group.throughput(Throughput::Elements(HANDS as u64));
    group.bench_function("full_hand", |b| {
        b.iter(|| {
            let mut acc: u64 = 0;
            for (i, (seats, stacks, button)) in setups.iter().enumerate() {
                let state = play_one_hand(black_box(1000 + i as u64), *seats, stacks, *button);
                acc = acc.wrapping_add(state.stacks.iter().sum::<u64>());
            }
            black_box(acc)
        });
    });
}

fn canned_rank(cards: &str) -> HandRank {
    let parsed: Vec<EvalCard> = cards
        .split_whitespace()
        .map(|tok| tok.parse().expect("valid card"))
        .collect();
    let seven: [EvalCard; 7] = parsed.try_into().expect("seven cards");
    evaluate_7(seven).expect("valid hand")
}

fn bench_settlement(c: &mut Criterion) {
    const CASES: usize = 10_000;
    let ranks = [
        canned_rank("As Kd Qc Jh 9d 4c 2s"),
        canned_rank("As Ad Kh Qc Jd 3s 2c"),
        canned_rank("As Ad Ks Kd Qh 3s 2c"),
        canned_rank("As Kd Qc Jh Td 2c 3s"),
        canned_rank("Ah Jh 9h 5h 2h Kc Qd"),
    ];
    // Random contribution vectors for 2..=6 seats, plus a folded subset
    // and a rank per seat.
    type SettlementCase = (Vec<(Seat, u64)>, Vec<Seat>, Vec<(Seat, HandRank)>, Seat, u8);
    let mut cases: Vec<SettlementCase> = Vec::with_capacity(CASES);
    let mut rng: u64 = 0x1234_5678_9ABC_DEF0;
    let mut next_rand = || {
        rng = rng
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        rng
    };
    for _ in 0..CASES {
        let seat_count = 2 + (next_rand() % 5) as u8;
        let contributions: Vec<(Seat, u64)> = (1..=seat_count)
            .map(|n| (Seat(n), next_rand() % 500))
            .collect();
        let folded: Vec<Seat> = (1..=seat_count)
            .map(Seat)
            .filter(|_| next_rand() % 4 == 0)
            .collect();
        let rank_list: Vec<(Seat, HandRank)> = (1..=seat_count)
            .map(|n| (Seat(n), ranks[(next_rand() % 5) as usize]))
            .collect();
        let button = Seat(1 + (next_rand() % u64::from(seat_count)) as u8);
        cases.push((contributions, folded, rank_list, button, seat_count));
    }

    let mut group = c.benchmark_group("holdem_settlement");
    group.throughput(Throughput::Elements(CASES as u64));
    group.bench_function("settle", |b| {
        b.iter(|| {
            let mut acc: u64 = 0;
            for (contributions, folded, ranks, button, seat_count) in &cases {
                let awards = pots::settle(contributions, folded, ranks, *button, *seat_count)
                    .expect("in-range contributions");
                acc = acc.wrapping_add(awards.iter().map(|(_, amount)| amount).sum::<u64>());
            }
            black_box(acc)
        });
    });
    // Keep `Pot` in scope for the doc link above.
    let _ = black_box(std::mem::size_of::<Pot>());
    let _ = black_box(std::mem::size_of::<HandCards>());
}

criterion_group!(benches, bench_full_hand, bench_settlement);
criterion_main!(benches);
