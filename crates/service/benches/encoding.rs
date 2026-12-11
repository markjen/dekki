//! Response encoding size and time (#109).
//!
//! Encodes the responses the service returns most often, with `prost`,
//! exactly as the HTTP layer does, and reports the median encode time per
//! response plus the encoded size in bytes:
//!
//! * `apply_command_response`: the hot path — a committed command plus a
//!   fresh authorized `SessionView` (4 members, selected rules, active hand).
//! * `get_hand_response`: a hand summary with a page of 20 events.
//! * `read_events_response`: a page of 100 events plus the head view.
//! * `get_rule_catalog_response`: the rule catalog (one Hearts entry),
//!   assembled from the registered modules like the service does.
//!
//! Sizes are deterministic for these fixed fixtures; times are noisy, so
//! CI warns on timing regressions and never fails on them
//! (`docs/development.md#performance`). Runs repeated samples and reports
//! the median. A full run (`DEKKI_BENCH=1`) takes 7 samples; without it
//! the benches run a small smoke workload so `cargo test --all-targets`
//! stays fast. Results are printed as `DEKKI_BENCH_JSON` lines for the CI
//! comparison job in `.github/workflows/bench.yml`.

use std::env;
use std::hint::black_box;
use std::time::Instant;

use dekki_proto::prost::Message;
use dekki_proto::v1::{
    ApplyCommandResponse, Authority, Card, CardsDealt, Game, GameRules, GetHandResponse,
    GetRuleCatalogResponse, HandOutcome, HandSummary, HandView, MemberView, Phase, Rank,
    ReadEventsResponse, SessionView, Suit, event_view,
};
use dekki_table::flow::catalog::{Catalog, ModuleInfo};

/// Full measurement when `DEKKI_BENCH=1`; a small smoke workload otherwise.
fn full_run() -> bool {
    env::var_os("DEKKI_BENCH").is_some_and(|value| value == "1")
}

fn sample_count() -> usize {
    if full_run() { 7 } else { 1 }
}

/// Median of `samples` (odd counts only, so this is the middle element).
fn median_u128(samples: &mut [u128]) -> u128 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// Median of `samples` (odd counts only, so this is the middle element).
fn median_usize(samples: &mut [usize]) -> usize {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

/// One machine-readable result line for the CI comparison job.
fn emit_timing(metric: &str, median_ns: u128, bytes: usize, workload: &str, samples: usize) {
    println!(
        "DEKKI_BENCH_JSON {{\"bench\":\"encoding\",\"metric\":\"{metric}\",\"kind\":\"timing\",\"gate\":\"warn\",\"unit\":\"ns/encode\",\"median\":{median_ns},\"bytes\":{bytes},\"workload\":\"{workload}\",\"samples\":{samples}}}"
    );
}

/// One machine-readable result line for the CI comparison job.
fn emit_size(metric: &str, bytes: usize, workload: &str, samples: usize) {
    println!(
        "DEKKI_BENCH_JSON {{\"bench\":\"encoding\",\"metric\":\"{metric}\",\"kind\":\"size\",\"gate\":\"warn\",\"unit\":\"bytes\",\"median\":{bytes},\"workload\":\"{workload}\",\"samples\":{samples}}}"
    );
}

fn card(rank: Rank, suit: Suit) -> Card {
    Card {
        rank: rank as i32,
        suit: suit as i32,
    }
}

fn rules() -> GameRules {
    GameRules {
        game: Game::TexasHoldEm as i32,
        rules_version: "1".to_owned(),
        settings: None,
    }
}

fn hand_view() -> HandView {
    HandView {
        hand_id: "hand_7".to_owned(),
        rules: Some(rules()),
        stage: "flop".to_owned(),
        acting_member_id: Some("member_2".to_owned()),
        own_cards: vec![
            card(Rank::Ace, Suit::Spades),
            card(Rank::King, Suit::Spades),
        ],
        board: vec![
            card(Rank::Queen, Suit::Spades),
            card(Rank::Jack, Suit::Spades),
            card(Rank::Ten, Suit::Hearts),
        ],
        ..Default::default()
    }
}

fn session_view(member_count: usize) -> SessionView {
    SessionView {
        session_id: "sess_bench_01".to_owned(),
        title: "Friday Hold'em".to_owned(),
        state_version: 42,
        event_cursor: 137,
        authority_epoch: 1,
        authority: Authority::Local as i32,
        phase: Phase::Playing as i32,
        owner_member_id: "member_1".to_owned(),
        viewer_member_id: "member_2".to_owned(),
        members: (1..=member_count)
            .map(|n| MemberView {
                member_id: format!("member_{n}"),
                display_name: format!("Player {n}"),
                seat_number: Some(n as u32),
                stack: 1_000,
                ready: true,
                blocked_by_viewer: false,
                away: false,
            })
            .collect(),
        selected_rules: Some(rules()),
        active_hand: Some(hand_view()),
        default_stack: 1_000,
        ..Default::default()
    }
}

fn apply_command_response() -> ApplyCommandResponse {
    ApplyCommandResponse {
        committed_state_version: 42,
        committed_event_cursor: 137,
        session: Some(session_view(4)),
    }
}

fn event_view(cursor: u64) -> dekki_proto::v1::EventView {
    dekki_proto::v1::EventView {
        cursor,
        state_version: cursor,
        hand_id: Some("hand_7".to_owned()),
        event: Some(event_view::Event::CardsDealt(CardsDealt {
            member_id: "member_2".to_owned(),
            count: 2,
            visible_cards: Vec::new(),
        })),
    }
}

fn get_hand_response() -> GetHandResponse {
    GetHandResponse {
        hand: Some(HandSummary {
            hand_id: "hand_7".to_owned(),
            hand_number: 7,
            rules: Some(rules()),
            outcome: HandOutcome::Played as i32,
            game_run_id: "run_3".to_owned(),
            completed_at_unix_ms: 1_764_000_000_000,
            ..Default::default()
        }),
        events: (1..=20).map(event_view).collect(),
        ..Default::default()
    }
}

fn read_events_response() -> ReadEventsResponse {
    ReadEventsResponse {
        events: (1..=100).map(event_view).collect(),
        next_cursor: 101,
        has_more: false,
        head_view: Some(session_view(2)),
        ..Default::default()
    }
}

fn get_rule_catalog_response() -> GetRuleCatalogResponse {
    Catalog::new()
        .register(ModuleInfo {
            name: "hearts",
            rules_version: 3,
            min_players: 4,
            max_players: 4,
            uses_betting: false,
            proto_game: Some(Game::Hearts),
        })
        .to_response()
}

/// Time `encodes_per_sample` encodes of `response` per sample; report the
/// median nanoseconds per encode and the encoded size in bytes.
fn bench_response<M: Message + Default>(metric: &str, response: &M) {
    let encodes_per_sample: u64 = if full_run() { 20_000 } else { 200 };
    let n_samples = sample_count();
    let mut per_encode_ns = Vec::with_capacity(n_samples);
    let mut sizes = Vec::with_capacity(n_samples);
    for _ in 0..n_samples {
        let start = Instant::now();
        let mut size = 0;
        for _ in 0..encodes_per_sample {
            let bytes = response.encode_to_vec();
            size = bytes.len();
            black_box(&bytes);
        }
        per_encode_ns.push(start.elapsed().as_nanos() / u128::from(encodes_per_sample));
        sizes.push(size);
    }
    // The size is deterministic for a fixed fixture; the encode must agree
    // with `encoded_len` as well.
    let size = median_usize(&mut sizes);
    assert_eq!(
        size,
        response.encoded_len(),
        "encoded_len agrees with the bytes"
    );
    let median = median_u128(&mut per_encode_ns);
    let workload = format!("{encodes_per_sample} encodes/sample");
    emit_timing(metric, median, size, &workload, n_samples);
    emit_size(metric, size, &workload, n_samples);
    println!("{metric}: median {median} ns/encode, {size} bytes over {n_samples} samples");
}

#[test]
fn apply_command_response_encoding() {
    bench_response("apply_command_response", &apply_command_response());
}

#[test]
fn get_hand_response_encoding() {
    bench_response("get_hand_response", &get_hand_response());
}

#[test]
fn read_events_response_encoding() {
    bench_response("read_events_response", &read_events_response());
}

#[test]
fn get_rule_catalog_response_encoding() {
    bench_response("get_rule_catalog_response", &get_rule_catalog_response());
}
