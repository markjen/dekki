//! Criterion throughput benchmarks for `dekki-holdem-eval`.

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use dekki_holdem_eval::{Card, evaluate, evaluate_5_unchecked, evaluate_7_unchecked};

/// Deterministic LCG-generated corpus of distinct 7-card hands so benchmark
/// measurements are reproducible across runs.
fn sample_7_card_hands(count: usize) -> Vec<[Card; 7]> {
    let mut state: u64 = 0x5EED_CAFE_1234_5678;
    let mut next_u64 = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        state
    };

    let mut deck = [Card::from_index(0).unwrap(); 52];
    for (i, slot) in deck.iter_mut().enumerate() {
        *slot = Card::from_index(i as u8).unwrap();
    }

    let mut hands = Vec::with_capacity(count);
    for _ in 0..count {
        // Partial Fisher-Yates for 7 distinct cards.
        for i in 0..7 {
            let j = i + ((next_u64() as usize) % (52 - i));
            deck.swap(i, j);
        }
        hands.push([
            deck[0], deck[1], deck[2], deck[3], deck[4], deck[5], deck[6],
        ]);
    }
    hands
}

fn bench_holdem_eval(c: &mut Criterion) {
    const BATCH: usize = 10_000;
    let hands_7 = sample_7_card_hands(BATCH);
    let hands_5: Vec<[Card; 5]> = hands_7
        .iter()
        .map(|h| [h[0], h[1], h[2], h[3], h[4]])
        .collect();

    let mut group = c.benchmark_group("holdem_eval");
    group.throughput(Throughput::Elements(BATCH as u64));

    group.bench_function("eval_7_unchecked", |b| {
        b.iter(|| {
            let mut acc: u64 = 0;
            for &hand in &hands_7 {
                acc = acc.wrapping_add(u64::from(evaluate_7_unchecked(black_box(hand)).raw()));
            }
            black_box(acc)
        });
    });

    group.bench_function("eval_7_validated", |b| {
        b.iter(|| {
            let mut acc: u64 = 0;
            for hand in &hands_7 {
                acc = acc.wrapping_add(u64::from(
                    evaluate(black_box(hand.as_slice())).unwrap().raw(),
                ));
            }
            black_box(acc)
        });
    });

    group.bench_function("eval_5_unchecked", |b| {
        b.iter(|| {
            let mut acc: u64 = 0;
            for &hand in &hands_5 {
                acc = acc.wrapping_add(u64::from(evaluate_5_unchecked(black_box(hand)).raw()));
            }
            black_box(acc)
        });
    });

    group.finish();
}

criterion_group!(benches, bench_holdem_eval);
criterion_main!(benches);
